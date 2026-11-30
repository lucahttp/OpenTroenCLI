// Captura cruda de lo que devuelve la caja ACTIA para comandos que NO
// necesitan vehiculo (board_info / voltage / test_comm). Sirve para arbitrar
// el layout real del frame ACK: [0x06, unit_id, seq] (docs/06) frente a
// [0x06, eco, unit_id] (implementacion actual).
//
// Uso: cargo run -p psadiag-transport --example actia_raw_ack

use nusb::MaybeFuture;
use nusb::transfer::{Bulk, In, Out};
use psadiag_transport::actia_usb_wire::{
    actia_checksum, build_data_frame, ACTIA_USB_ALT_SETTING, ACTIA_USB_CONFIGURATION,
    ACTIA_USB_INTERFACE, ACTIA_USB_PID_UNIT_IDS, CMD_ACK, CMD_NAK, CMD_POLL, CMD_REQUEST,
    CMD_STATUS, CMD_TX, FLAG_FIRST, FLAG_LAST,
};
use std::time::{Duration, Instant};

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(" ")
}

fn main() {
    let devices = match nusb::list_devices().wait() {
        Ok(d) => d,
        Err(e) => {
            println!("enumeration failed: {e}");
            return;
        }
    };
    let Some(info) = devices
        .into_iter()
        .find(|device| device.vendor_id() == 0x103A)
    else {
        println!("no ACTIA adapter found");
        return;
    };
    let pid = info.product_id();
    let unit_id = ACTIA_USB_PID_UNIT_IDS
        .iter()
        .find(|(p, _)| *p == pid)
        .map(|(_, u)| *u)
        .unwrap_or(5);
    println!("device pid={pid:04X} unit_id={unit_id}");

    let device = match info.open().wait() {
        Ok(d) => d,
        Err(e) => {
            println!("open failed: {e}");
            println!("(si dice 'error 5', otro proceso tiene la caja abierta)");
            return;
        }
    };
    let active = device
        .active_configuration()
        .ok()
        .map(|c| c.configuration_value())
        .unwrap_or(0);
    if active != ACTIA_USB_CONFIGURATION {
        if let Err(e) = device
            .set_configuration(ACTIA_USB_CONFIGURATION)
            .wait()
        {
            println!("set_configuration failed: {e}");
        }
    }
    let interface = match device.claim_interface(ACTIA_USB_INTERFACE).wait() {
        Ok(i) => i,
        Err(e) => {
            println!("claim failed: {e}");
            return;
        }
    };
    if interface.get_alt_setting() != ACTIA_USB_ALT_SETTING {
        if let Err(e) = interface.set_alt_setting(ACTIA_USB_ALT_SETTING).wait() {
            println!("alt setting failed: {e}");
        }
    }

    let (mut out_addr, mut in_addr) = (None, None);
    for desc in interface.descriptors() {
        for ep in desc.endpoints() {
            if ep.transfer_type() != nusb::descriptors::TransferType::Bulk {
                continue;
            }
            let addr = ep.address();
            if addr & 0x80 != 0 {
                in_addr = Some(addr);
            } else {
                out_addr = Some(addr);
            }
        }
    }
    let (Some(out_addr), Some(in_addr)) = (out_addr, in_addr) else {
        println!("no bulk endpoints");
        return;
    };
    println!("bulk out={out_addr:02X} in={in_addr:02X}");

    let mut out = match interface.endpoint::<Bulk, Out>(out_addr) {
        Ok(e) => e,
        Err(e) => {
            println!("bulk out unavailable: {e}");
            return;
        }
    };
    let mut input = match interface.endpoint::<Bulk, In>(in_addr) {
        Ok(e) => e,
        Err(e) => {
            println!("bulk in unavailable: {e}");
            return;
        }
    };

    // Cabecera de aplicacion de 20 bytes segun docs/06 seccion 1.4.
    let mut header = vec![0u8; 20];
    header[0] = 0x14;
    header[1] = 0x00;
    header[2] = 0x11;
    header[3] = 0x28;
    header[4] = 0x8A;

    let payloads: [(&str, Vec<u8>); 3] = [
        ("board_info", vec![0x00, 0x09, 0x00, 0x00, 0x00, 0x00]),
        ("voltage", vec![0x00, 0x03, 0x00, 0x00, 0x00, 0x00]),
        ("test_comm", vec![0x00, 0x01, 0x00, 0x00, 0x00, 0x00]),
    ];

    for (label, body) in payloads {
        println!("\n=== {label} ===");
        for (step, cmd) in [CMD_TX, CMD_POLL, CMD_REQUEST].iter().enumerate() {
            let mut chunk = header.clone();
            chunk.extend_from_slice(&body);
            let flags = FLAG_FIRST | FLAG_LAST;
            let frame = build_data_frame(*cmd, unit_id, flags, &chunk).unwrap();
            println!("tx[{step}] cmd={cmd:02X} ({:>3} B): {}", frame.len(), hex(&frame));

            let buf = nusb::transfer::Buffer::from(frame.clone());
            out.submit(buf);
            if out.wait_next_complete(Duration::from_secs(2)).is_none() {
                println!("   write timeout");
                break;
            }

            let deadline = Instant::now() + Duration::from_millis(1500);
            let mut got_any = false;
            while Instant::now() < deadline {
                let buf = nusb::transfer::Buffer::new(64);
                input.submit(buf);
                match input.wait_next_complete(Duration::from_millis(300)) {
                    Some(completion) => {
                        let actual_len = completion.actual_len;
                        let buffer = match completion.into_result() {
                            Ok(b) => b,
                            Err(e) => {
                                println!("   rx error: {e}");
                                break;
                            }
                        };
                        let data = &buffer[..actual_len.min(buffer.len())];
                        got_any = true;
                        let tag = match data.first() {
                            Some(&CMD_ACK) => " <-- ACK",
                            Some(&CMD_NAK) => " <-- NAK",
                            Some(&CMD_STATUS) => " <-- STATUS",
                            _ => "",
                        };
                        println!(
                            "   rx ({:>3} B): {}{}",
                            data.len(),
                            hex(data),
                            tag
                        );
                    }
                    None => {
                        if got_any {
                            break;
                        }
                    }
                }
            }
            if !got_any {
                println!("   rx: <nada>");
            }
        }
    }
}
