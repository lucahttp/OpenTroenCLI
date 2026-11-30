//! Diagnostic tool that dumps the raw bytes exchanged with the ACTIA box.
//!
//! The tool opens the first ACTIA adapter found on the bus (same path as
//! [`open_actia_device`]), checks that the device still answers control
//! transfers and writes the frames of the native protocol while dumping every
//! byte received from the IN endpoint in hexadecimal.  Nothing is parsed: the
//! tool exists to observe the wire behaviour of the real hardware.
//!
//! Usage:
//!
//! ```text
//! cargo run --manifest-path D:\CITROEN\psadiag\Cargo.toml \
//!     -p psadiag-transport --example actia_trace -- [mode]
//! ```
//!
//! Modes:
//!
//! * `probe` (default): liveness check, descriptors, TX frame and 3 s of read.
//! * `tx`: only the TX frame of step 1 and 3 s of read.
//! * `read`: 3 s of read without writing anything.
//! * `poll`: only the poll frame of step 2 and 3 s of read.
//! * `clear`: same as `tx` but the bulk endpoints are reset first
//!   (`clear_halt`, see docs/06 §4.3.1).
//!
//! Every mode is meant to be run in its own process: a cancelled transfer
//! leaves the endpoint in a state where the following writes are rejected.

use std::num::NonZeroU8;
use std::time::{Duration, Instant};

use nusb::MaybeFuture;
use nusb::transfer::{Bulk, In, Out};
use psadiag_transport::actia_usb_wire::{
    build_app_header, build_control_frame, build_data_frame, open_actia_device, to_hex,
    unit_id_for_pid, ActiaBulkIo, CMD_POLL, CMD_TX, FLAG_FIRST, FLAG_LAST,
};
use psadiag_transport::usb_pnp::list_actia_usb_devices;

/// Timeout used for the writes and for the reads.
const IO_TIMEOUT: Duration = Duration::from_secs(3);

/// Timeout selected on the command line.
static TIMEOUT: std::sync::OnceLock<Duration> = std::sync::OnceLock::new();

/// Timeout in use.
fn timeout() -> Duration {
    *TIMEOUT.get().unwrap_or(&IO_TIMEOUT)
}

fn main() {
    let mode = std::env::args().nth(1).unwrap_or_else(|| "probe".to_string());
    let timeout_value = std::env::args()
        .nth(2)
        .and_then(|value| value.parse::<u64>().ok())
        .map(Duration::from_secs)
        .unwrap_or(IO_TIMEOUT);
    let _ = TIMEOUT.set(timeout_value);
    println!("== ACTIA raw trace ({mode}, timeout {timeout_value:?}) ==");

    for device in list_actia_usb_devices() {
        println!(
            "pnp: {} vid={:04X} pid={:04X} problem={} driver_bound={} name={:?}",
            device.instance_id,
            device.vid,
            device.pid,
            device.problem_code,
            device.driver_bound,
            device.friendly_name
        );
    }

    if mode == "clear" {
        run_with_cleared_endpoints();
        return;
    }

    let handle = match open_actia_device() {
        Ok(handle) => handle,
        Err(err) => {
            println!("open failed: {err}");
            return;
        }
    };

    let (out, input) = handle.io.endpoints();
    println!(
        "device opened: pid={:04X} unit_id={:?} ep_out={:02X} ep_in={:02X} max_packet={}",
        handle.pid,
        unit_id_for_pid(handle.pid),
        out,
        input,
        handle.io.max_packet_size()
    );

    // Arbol de descriptores (cachado por el sistema, no prueba de vida).
    if let Some(config) = handle.device.active_configuration().ok() {
        println!("configuration value={}", config.configuration_value());
        for interface in config.interfaces() {
            for alt in interface.alt_settings() {
                println!(
                    "interface {} alt {} class={:02X} subclass={:02X} protocol={:02X}",
                    alt.interface_number(),
                    alt.alternate_setting(),
                    alt.class(),
                    alt.subclass(),
                    alt.protocol()
                );
                for endpoint in alt.endpoints() {
                    println!(
                        "    endpoint {:02X} dir={:?} type={:?} max_packet={}",
                        endpoint.address(),
                        endpoint.direction(),
                        endpoint.transfer_type(),
                        endpoint.max_packet_size()
                    );
                }
            }
        }
    }

    if mode == "probe" {
        // Prueba de vida: transferencias de control estandar al dispositivo.
        match handle.device.get_descriptor(1, 0, 0, timeout()).wait() {
            Ok(bytes) => println!("control GET_DESCRIPTOR(device): {} bytes", bytes.len()),
            Err(err) => println!("control GET_DESCRIPTOR(device) failed: {err:?}"),
        }
        match handle
            .device
            .get_string_descriptor(NonZeroU8::new(1).unwrap(), 0x0409, timeout())
            .wait()
        {
            Ok(text) => println!("control GET_DESCRIPTOR(string 1): {text:?}"),
            Err(err) => println!("control GET_DESCRIPTOR(string 1) failed: {err:?}"),
        }
    }

    let unit_id = unit_id_for_pid(handle.pid).unwrap_or(5);
    let mut io = handle.io;

    match mode.as_str() {
        "read" => {}
        "poll" => {
            let poll = build_control_frame(CMD_POLL, unit_id);
            try_write(&mut io, "poll", &poll);
        }
        _ => {
            // Paso 1 del protocolo: cabecera de aplicacion del comando
            // "board info" (cmd_type 0x00, cmd_id 0x09, payload 16 06).
            let mut chunk = build_app_header(0x00, 0x09, 2, 0xAA).to_vec();
            chunk.extend_from_slice(&[0x16, 0x06]);
            let frame = build_data_frame(CMD_TX, unit_id, FLAG_FIRST | FLAG_LAST, &chunk).unwrap();
            try_write(&mut io, "tx", &frame);
        }
    }

    drain(&mut io, "rx");

    println!("== end of trace ==");
}

/// Opens the device with nusb, resets the bulk pipes and sends the TX frame.
fn run_with_cleared_endpoints() {
    let devices = nusb::list_devices().wait().expect("usb enumeration failed");
    let info = devices
        .into_iter()
        .find(|device| device.vendor_id() == 0x103A)
        .expect("no ACTIA adapter found");
    let pid = info.product_id();
    let device = info.open().wait().expect("usb open failed");
    let interface = device.claim_interface(0).wait().expect("usb claim failed");

    let mut out = interface
        .endpoint::<Bulk, Out>(0x06)
        .expect("bulk OUT unavailable");
    let mut input = interface
        .endpoint::<Bulk, In>(0x85)
        .expect("bulk IN unavailable");

    println!("clear_halt out  : {:?}", out.clear_halt().wait());
    println!("clear_halt in   : {:?}", input.clear_halt().wait());

    let unit_id = unit_id_for_pid(pid).unwrap_or(5);
    let mut chunk = build_app_header(0x00, 0x09, 2, 0xAA).to_vec();
    chunk.extend_from_slice(&[0x16, 0x06]);
    let frame = build_data_frame(CMD_TX, unit_id, FLAG_FIRST | FLAG_LAST, &chunk).unwrap();

    println!("tx tx    : {}  ({} bytes)", to_hex(&frame), frame.len());
    let started = Instant::now();
    out.submit(nusb::transfer::Buffer::from(frame));
    match out.wait_next_complete(timeout()) {
        Some(completion) => println!(
            "   write completed in {:?}: {:?}",
            started.elapsed(),
            completion.into_result()
        ),
        None => {
            println!("   write timed out after {:?}", started.elapsed());
            out.cancel_all();
        }
    }

    let deadline = Instant::now() + timeout();
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            println!("rx rx    : <nothing received>");
            break;
        }
        input.submit(nusb::transfer::Buffer::new(64));
        match input.wait_next_complete(remaining) {
            Some(completion) => {
                let length = completion.actual_len;
                println!("rx rx    : {}", to_hex(&completion.buffer[..length]));
            }
            None => {
                println!("rx rx    : <nothing received>");
                input.cancel_all();
                break;
            }
        }
    }
    println!("== end of trace ==");
}

/// Writes a buffer to the OUT endpoint and reports the outcome.
fn try_write(io: &mut impl ActiaBulkIo, label: &str, data: &[u8]) {
    println!("tx {label:<6}: {}  ({} bytes)", to_hex(data), data.len());
    let started = Instant::now();
    match io.write_all(data, timeout()) {
        Ok(()) => println!("   write ok in {:?}", started.elapsed()),
        Err(err) => println!("   write failed after {:?}: {err}", started.elapsed()),
    }
}

/// Reads from the IN endpoint until the timeout and prints the raw bytes.
fn drain(io: &mut impl ActiaBulkIo, label: &str) {
    let deadline = Instant::now() + timeout();
    let mut packet = vec![0u8; io.max_packet_size()];
    let mut received = 0usize;
    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break;
        }
        match io.read_packet(&mut packet, remaining) {
            Ok(0) => {}
            Ok(len) => {
                received += len;
                println!("rx {label:<6}: {}  ({} bytes)", to_hex(&packet[..len]), len);
            }
            Err(err) => {
                println!("rx {label:<6}: error: {err}");
                break;
            }
        }
    }
    if received == 0 {
        println!("rx {label:<6}: <nothing received>");
    }
}
