//! Layer 1 of the native ACTIA (Lexia 3 / DiagBox) USB protocol.
//!
//! The adapter exposes a pair of USB bulk endpoints and exchanges framed
//! messages.  A logical message is a 20 byte application header followed by a
//! payload; the message is split into chunks of at most [`MAX_CHUNK_DATA`]
//! bytes and every chunk is sent as one wire frame:
//!
//! ```text
//! [cmd, unit_id, len, flags, data..., checksum]
//! ```
//!
//! `len` counts the payload plus one, `flags` carries the sequence number in
//! its low six bits plus the first/last markers, and `checksum` is the ones
//! complement of the sum of the preceding bytes.

use crate::error::{Result, TransportError};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use nusb::MaybeFuture;
use nusb::transfer::{Bulk, In, Out};

/// USB vendor identifier shared by every ACTIA adapter.
pub const ACTIA_USB_VID: u16 = 0x103A;
/// USB configuration number holding the diagnostic interface.
pub const ACTIA_USB_CONFIGURATION: u8 = 1;
/// Interface number of the diagnostic endpoints.
pub const ACTIA_USB_INTERFACE: u8 = 0;
/// Alternate setting used by the diagnostic endpoints.
pub const ACTIA_USB_ALT_SETTING: u8 = 0;
/// Bulk OUT endpoint address.
pub const ACTIA_USB_BULK_OUT: u8 = 0x06;
/// Bulk IN endpoint address.
pub const ACTIA_USB_BULK_IN: u8 = 0x85;
/// Maximum packet size of the bulk endpoints.
pub const ACTIA_USB_MAX_PACKET: usize = 64;

/// Size of the application header that prefixes every logical message.
pub const APP_HEADER_LEN: usize = 20;
/// Maximum number of payload bytes carried by a single wire frame.
pub const MAX_CHUNK_DATA: usize = 251;
/// Maximum payload size of a single logical message.
pub const MAX_PAYLOAD_LEN: usize = 0x1F4C;

/// Block flag of a message that fits into a single chunk.
pub const BLOCK_FLAG_SINGLE: u8 = 0xAA;
/// Block flag of a message that is split over several chunks.
pub const BLOCK_FLAG_CONT: u8 = 0x55;

/// Command used to transmit a chunk of the application message.
pub const CMD_TX: u8 = 0x40;
/// Command used to poll the adapter for a pending answer.
pub const CMD_POLL: u8 = 0x41;
/// Command carrying the status of a pending answer.
pub const CMD_STATUS: u8 = 0x42;
/// Command used to request the pending answer.
pub const CMD_REQUEST: u8 = 0x43;
/// Command carrying the answer.
pub const CMD_DATA: u8 = 0x44;
/// Acknowledgement frame.
pub const CMD_ACK: u8 = 0x06;
/// Negative acknowledgement frame.
pub const CMD_NAK: u8 = 0x15;

/// Flag marking the first chunk of a message.
pub const FLAG_FIRST: u8 = 0x80;
/// Flag marking the last chunk of a message.
pub const FLAG_LAST: u8 = 0x40;
/// Mask of the sequence number carried by the flags byte.
pub const SEQ_MASK: u8 = 0x3F;
/// Maximum number of retries after a negative acknowledgement.
pub const MAX_NAK_RETRIES: usize = 3;

/// Known product identifiers and the unit identifier they map to.
pub const ACTIA_USB_PID_UNIT_IDS: &[(u16, u8)] = &[
    (0xF000, 5),
    (0xF001, 6),
    (0xF002, 7),
    (0xF007, 8),
    (0xF008, 9),
];

static USB_TRACE: AtomicBool = AtomicBool::new(false);

/// Enables or disables the tracing of the USB traffic.
pub fn set_usb_trace(enabled: bool) {
    USB_TRACE.store(enabled, Ordering::Relaxed);
}

/// Reports whether the tracing of the USB traffic is enabled.
pub fn is_usb_trace_enabled() -> bool {
    USB_TRACE.load(Ordering::Relaxed)
}

/// Formats a byte slice as an upper case hexadecimal string.
pub fn to_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push_str(&format!("{byte:02X}"));
    }
    out
}

/// Parses a hexadecimal string, ignoring separators and spaces.
pub fn from_hex(text: &str) -> Result<Vec<u8>> {
    let digits: Vec<char> = text
        .chars()
        .filter(|c| c.is_ascii_hexdigit())
        .collect();
    if digits.len() % 2 != 0 {
        return Err(TransportError::InvalidConfig(format!(
            "odd number of hexadecimal digits: {text}"
        )));
    }
    let mut out = Vec::with_capacity(digits.len() / 2);
    for pair in digits.chunks(2) {
        let value = u8::from_str_radix(&format!("{}{}", pair[0], pair[1]), 16)
            .map_err(|e| TransportError::InvalidConfig(e.to_string()))?;
        out.push(value);
    }
    Ok(out)
}

fn trace(label: &str, bytes: &[u8]) {
    if is_usb_trace_enabled() {
        eprintln!("[actia-usb] {label}: {}", to_hex(bytes));
    }
}

/// Computes the checksum of a frame body.
pub fn actia_checksum(bytes: &[u8]) -> u8 {
    let sum = bytes
        .iter()
        .fold(0u8, |acc, byte| acc.wrapping_add(*byte));
    !sum
}

/// Validates the trailing checksum of a frame.
pub fn verify_checksum(frame: &[u8]) -> bool {
    if frame.len() < 2 {
        return false;
    }
    let (body, tail) = frame.split_at(frame.len() - 1);
    let sum = body
        .iter()
        .fold(0u8, |acc, byte| acc.wrapping_add(*byte))
        .wrapping_add(tail[0]);
    sum == 0xFF
}

/// Maps a USB product identifier to the unit identifier used on the wire.
pub fn unit_id_for_pid(pid: u16) -> Option<u8> {
    ACTIA_USB_PID_UNIT_IDS
        .iter()
        .find(|(known, _)| *known == pid)
        .map(|(_, unit)| *unit)
}

/// Reports whether a command may be sent to the adapter.
///
/// Only the commands described by the protocol documentation are allowed; any
/// other command is rejected before it reaches the adapter.
pub fn is_allowed_opcode(cmd_type: u8, cmd_id: u8) -> bool {
    match cmd_type {
        0x00 => matches!(
            cmd_id,
            0x03 | 0x04 | 0x05 | 0x09 | 0x0A | 0x0B | 0x16 | 0x40 | 0xFE
        ),
        0xDD => matches!(cmd_id, 0x01 | 0x02 | 0xFF),
        _ => false,
    }
}

/// Builds the 20 byte application header of a logical message.
pub fn build_app_header(
    cmd_type: u8,
    cmd_id: u8,
    payload_len: usize,
    block_flag: u8,
) -> [u8; APP_HEADER_LEN] {
    let mut header = [0u8; APP_HEADER_LEN];
    header[0] = cmd_type;
    header[1] = cmd_id;
    header[2] = (payload_len & 0xFF) as u8;
    header[3] = ((payload_len >> 8) & 0xFF) as u8;
    header[4] = block_flag;
    header
}

/// Builds a logical message: the application header followed by the payload.
pub fn build_application_message(
    cmd_type: u8,
    cmd_id: u8,
    payload: &[u8],
    block_flag: u8,
) -> Vec<u8> {
    let mut message = build_app_header(cmd_type, cmd_id, payload.len(), block_flag).to_vec();
    message.extend_from_slice(payload);
    message
}

/// Picks the block flag matching the number of chunks of a message.
pub fn block_flag_for_payload(payload_len: usize) -> u8 {
    if APP_HEADER_LEN + payload_len > MAX_CHUNK_DATA {
        BLOCK_FLAG_CONT
    } else {
        BLOCK_FLAG_SINGLE
    }
}

/// Builds a wire frame carrying a chunk of data.
pub fn build_data_frame(cmd: u8, unit_id: u8, flags: u8, data: &[u8]) -> Result<Vec<u8>> {
    if data.len() > MAX_CHUNK_DATA {
        return Err(TransportError::InvalidConfig(format!(
            "chunk of {} bytes exceeds the maximum of {MAX_CHUNK_DATA}",
            data.len()
        )));
    }
    let mut frame = Vec::with_capacity(data.len() + 5);
    frame.push(cmd);
    frame.push(unit_id);
    frame.push((data.len() + 1) as u8);
    frame.push(flags);
    frame.extend_from_slice(data);
    let checksum = actia_checksum(&frame);
    frame.push(checksum);
    Ok(frame)
}

/// Builds the control frame used to poll or to request an answer.
pub fn build_control_frame(cmd: u8, unit_id: u8) -> Vec<u8> {
    let mut frame = vec![cmd, unit_id, 0x01, FLAG_FIRST | FLAG_LAST];
    let checksum = actia_checksum(&frame);
    frame.push(checksum);
    frame
}

/// Builds the acknowledgement frame of a chunk.
pub fn build_ack_frame(unit_id: u8, seq: u8) -> Vec<u8> {
    vec![CMD_ACK, unit_id, seq]
}

/// Builds the negative acknowledgement frame of a chunk.
pub fn build_nak_frame(unit_id: u8, seq: u8, err: u8) -> Vec<u8> {
    vec![CMD_NAK, unit_id, seq, err]
}

/// Length of the frame starting with the given bytes.
///
/// Frame layout: [cmd, unit_id, len, flags, data..., checksum]
/// where `len` counts payload + flags byte. Total length = `len + 4`.
pub fn expected_frame_len(prefix: &[u8]) -> Result<usize> {
    if prefix.len() < 3 {
        return Err(TransportError::Protocol(
            "frame shorter than its header".to_string(),
        ));
    }
    match prefix[0] {
        CMD_ACK => Ok(3),
        CMD_NAK => {
            if prefix.len() < 4 {
                return Err(TransportError::Protocol(
                    "frame shorter than its header".to_string(),
                ));
            }
            Ok(4)
        }
        _ => {
            if prefix.len() < 3 {
                return Err(TransportError::Protocol(
                    "frame shorter than its header".to_string(),
                ));
            }
            let len = prefix[2] as usize;
            if len > 0xFC {
                return Err(TransportError::Protocol(format!(
                    "invalid frame length field: 0x{len:02X}"
                )));
            }
            Ok(len + 4)
        }
    }
}

/// A frame received from the adapter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActiaFrame {
    /// Acknowledgement of a chunk.
    Ack { unit_id: u8, seq: u8 },
    /// Negative acknowledgement of a chunk.
    Nak { unit_id: u8, seq: u8, err: u8 },
    /// Status of a pending answer.
    Status { unit_id: u8, status: u8 },
    /// Control frame without payload.
    Control { cmd: u8, unit_id: u8, flags: u8 },
    /// Frame carrying a chunk of the answer.
    Data {
        cmd: u8,
        unit_id: u8,
        flags: u8,
        seq: u8,
        payload: Vec<u8>,
    },
}

impl ActiaFrame {
    /// Sequence number carried by the frame.
    pub fn seq(&self) -> u8 {
        match self {
            ActiaFrame::Ack { seq, .. } | ActiaFrame::Nak { seq, .. } => *seq,
            ActiaFrame::Data { seq, .. } => *seq,
            _ => 0,
        }
    }
}

/// Parses a complete wire frame from the device (IN endpoint).
///
/// Frame layout: [cmd, unit_id, len, flags, data..., checksum]
/// ACK: [CMD_ACK, unit_id, seq]
/// NAK: [CMD_NAK, unit_id, seq, err]
/// Status: [CMD_STATUS, unit_id, 0x01, status, checksum]
pub fn parse_frame(frame: &[u8]) -> Result<ActiaFrame> {
    if frame.len() < 3 {
        return Err(TransportError::Protocol(
            "frame shorter than its header".to_string(),
        ));
    }
    let cmd = frame[0];
    match cmd {
        CMD_ACK => {
            if frame.len() < 3 {
                return Err(TransportError::Protocol(format!(
                    "malformed acknowledgement of {} bytes",
                    frame.len()
                )));
            }
            Ok(ActiaFrame::Ack {
                unit_id: frame[1],
                seq: frame[2],
            })
        }
        CMD_NAK => {
            if frame.len() < 4 {
                return Err(TransportError::Protocol(format!(
                    "malformed negative acknowledgement of {} bytes",
                    frame.len()
                )));
            }
            Ok(ActiaFrame::Nak {
                unit_id: frame[1],
                seq: frame[2],
                err: frame[3],
            })
        }
        _ => {
            let total = expected_frame_len(frame)?;
            if frame.len() != total {
                return Err(TransportError::Protocol(format!(
                    "frame of {} bytes, expected {total}",
                    frame.len()
                )));
            }
            if !verify_checksum(frame) {
                return Err(TransportError::Protocol(
                    "invalid frame checksum".to_string(),
                ));
            }
            let unit_id = frame[1];
            let _len = frame[2];
            let flags = frame[3];
            match cmd {
                CMD_STATUS => Ok(ActiaFrame::Status {
                    unit_id,
                    status: flags,
                }),
                CMD_TX | CMD_REQUEST | CMD_POLL => Ok(ActiaFrame::Control { cmd, unit_id, flags }),
                _ => Ok(ActiaFrame::Data {
                    cmd,
                    unit_id,
                    flags,
                    seq: flags & SEQ_MASK,
                    payload: frame[4..total - 1].to_vec(),
                }),
            }
        }
    }
}

/// Byte level access to the bulk endpoints of the adapter.
pub trait ActiaBulkIo: Send {
    /// Writes every byte of `data` to the OUT endpoint.
    fn write_all(&mut self, data: &[u8], timeout: Duration) -> Result<()>;
    /// Reads one packet from the IN endpoint and returns its length.
    fn read_packet(&mut self, buf: &mut [u8], timeout: Duration) -> Result<usize>;
    /// Maximum packet size of the bulk endpoints.
    fn max_packet_size(&self) -> usize;
    /// Returns the (OUT, IN) endpoint addresses.
    fn endpoints(&self) -> (u8, u8);
}

impl<T: ActiaBulkIo + ?Sized> ActiaBulkIo for Box<T> {
    fn write_all(&mut self, data: &[u8], timeout: Duration) -> Result<()> {
        (**self).write_all(data, timeout)
    }

    fn read_packet(&mut self, buf: &mut [u8], timeout: Duration) -> Result<usize> {
        (**self).read_packet(buf, timeout)
    }

    fn max_packet_size(&self) -> usize {
        (**self).max_packet_size()
    }

    fn endpoints(&self) -> (u8, u8) {
        (**self).endpoints()
    }
}

/// The bulk endpoints of an ACTIA adapter.
pub struct NusbActiaIo {
    out: nusb::Endpoint<Bulk, Out>,
    input: nusb::Endpoint<Bulk, In>,
    max_packet: usize,
}

impl NusbActiaIo {
    /// Builds the I/O layer from the claimed endpoints.
    pub fn new(
        out: nusb::Endpoint<Bulk, Out>,
        input: nusb::Endpoint<Bulk, In>,
    ) -> Self {
        let max_packet = input.max_packet_size().max(1);
        Self {
            out,
            input,
            max_packet,
        }
    }

    /// Endpoint addresses of the adapter.
    pub fn endpoints(&self) -> (u8, u8) {
        (self.out.endpoint_address(), self.input.endpoint_address())
    }

    /// Best-effort recovery after a timeout: clear halt on both endpoints, drain IN.
    fn recover_from_timeout(&mut self) {
        let _ = self.out.clear_halt().wait();
        let _ = self.input.clear_halt().wait();
        for _ in 0..3 {
            let buffer = nusb::transfer::Buffer::new(self.max_packet);
            self.input.submit(buffer);
            let _ = self.input.wait_next_complete(Duration::from_millis(50));
        }
    }
}

impl ActiaBulkIo for NusbActiaIo {
    fn write_all(&mut self, data: &[u8], timeout: Duration) -> Result<()> {
        if data.is_empty() {
            return Ok(());
        }
        let buffer = nusb::transfer::Buffer::from(data.to_vec());
        self.out.submit(buffer);
        match self.out.wait_next_complete(timeout) {
            Some(completion) => {
                completion
                    .into_result()
                    .map_err(|err| TransportError::Io(format!("USB write failed: {err}")))?;
                Ok(())
            }
            None => {
                self.out.cancel_all();
                self.recover_from_timeout();
                Err(TransportError::Timeout)
            }
        }
    }

    fn read_packet(&mut self, buf: &mut [u8], timeout: Duration) -> Result<usize> {
        let capacity = self.max_packet;
        let buffer = nusb::transfer::Buffer::new(capacity);
        self.input.submit(buffer);
        let completion = match self.input.wait_next_complete(timeout) {
            Some(completion) => completion,
            None => {
                self.input.cancel_all();
                self.recover_from_timeout();
                return Err(TransportError::Timeout);
            }
        };
        let actual_len = completion.actual_len;
        let buffer = completion
            .into_result()
            .map_err(|err| TransportError::Io(format!("USB read failed: {err}")))?;
        let length = actual_len.min(buf.len()).min(buffer.len());
        buf[..length].copy_from_slice(&buffer[..length]);
        Ok(length)
    }

    fn max_packet_size(&self) -> usize {
        self.max_packet
    }

    fn endpoints(&self) -> (u8, u8) {
        self.endpoints()
    }
}

/// An ACTIA adapter that has been opened and is ready to be used.
pub struct ActiaUsbHandle {
    /// The claimed USB device.
    pub device: nusb::Device,
    /// The claimed diagnostic interface.
    pub interface: nusb::Interface,
    /// The bulk endpoints of the interface.
    pub io: NusbActiaIo,
    /// Product identifier of the adapter.
    pub pid: u16,
}

/// Opens the first ACTIA adapter found on the bus.
pub fn open_actia_device() -> Result<ActiaUsbHandle> {
    let devices = nusb::list_devices()
        .wait()
        .map_err(|err| TransportError::Io(format!("USB enumeration failed: {err}")))?;
    let info = devices
        .into_iter()
        .find(|device| device.vendor_id() == ACTIA_USB_VID)
        .ok_or_else(|| TransportError::Io("no ACTIA USB adapter found".to_string()))?;
    let pid = info.product_id();
    let device = info
        .open()
        .wait()
        .map_err(|err| TransportError::Io(format!("USB open failed: {err}")))?;

    let active = device
        .active_configuration()
        .ok()
        .map(|config| config.configuration_value())
        .unwrap_or(0);
    if active != ACTIA_USB_CONFIGURATION {
        device
            .set_configuration(ACTIA_USB_CONFIGURATION)
            .wait()
            .map_err(|err| TransportError::Io(format!("USB configuration failed: {err}")))?;
    }

    let interface = device
        .claim_interface(ACTIA_USB_INTERFACE)
        .wait()
        .map_err(|err| TransportError::Io(format!("USB claim failed: {err}")))?;
    if interface.get_alt_setting() != ACTIA_USB_ALT_SETTING {
        interface
            .set_alt_setting(ACTIA_USB_ALT_SETTING)
            .wait()
            .map_err(|err| TransportError::Io(format!("USB alt setting failed: {err}")))?;
    }

    let (out_address, in_address) = bulk_endpoints(&interface);
    let out = interface
        .endpoint::<Bulk, Out>(out_address)
        .map_err(|err| TransportError::Io(format!("USB bulk OUT unavailable: {err}")))?;
    let input = interface
        .endpoint::<Bulk, In>(in_address)
        .map_err(|err| TransportError::Io(format!("USB bulk IN unavailable: {err}")))?;

    Ok(ActiaUsbHandle {
        device,
        interface,
        io: NusbActiaIo::new(out, input),
        pid,
    })
}

fn bulk_endpoints(interface: &nusb::Interface) -> (u8, u8) {
    let mut out = None;
    let mut input = None;
    for descriptor in interface.descriptors() {
        for endpoint in descriptor.endpoints() {
            if endpoint.transfer_type() != nusb::descriptors::TransferType::Bulk {
                continue;
            }
            let address = endpoint.address();
            if address & 0x80 != 0 {
                if input.is_none() {
                    input = Some(address);
                }
            } else if out.is_none() {
                out = Some(address);
            }
        }
    }
    (
        out.unwrap_or(ACTIA_USB_BULK_OUT),
        input.unwrap_or(ACTIA_USB_BULK_IN),
    )
}

/// A session running the four step exchange of the protocol.
pub struct ActiaWireSession<IO: ActiaBulkIo> {
    io: IO,
    unit_id: u8,
    seq: u8,
    rx: Vec<u8>,
}

impl<IO: ActiaBulkIo> ActiaWireSession<IO> {
    /// Builds a session bound to a unit of the adapter.
    pub fn new(io: IO, unit_id: u8) -> Self {
        Self {
            io,
            unit_id,
            seq: 0,
            rx: Vec::new(),
        }
    }

    /// Identifier of the unit addressed by the session.
    pub fn unit_id(&self) -> u8 {
        self.unit_id
    }

    /// Underlying byte level access.
    pub fn io(&mut self) -> &mut IO {
        &mut self.io
    }

    fn next_seq(&mut self) -> u8 {
        let seq = self.seq & SEQ_MASK;
        self.seq = self.seq.wrapping_add(1) & SEQ_MASK;
        seq
    }

    /// Sends a logical message and returns the raw answer.
    pub fn exchange(
        &mut self,
        cmd_type: u8,
        cmd_id: u8,
        payload: &[u8],
        timeout_ms: u64,
    ) -> Result<Vec<u8>> {
        let deadline = Instant::now() + Duration::from_millis(timeout_ms);
        let message = build_application_message(
            cmd_type,
            cmd_id,
            payload,
            block_flag_for_payload(payload.len()),
        );
        let chunks: Vec<&[u8]> = message.chunks(MAX_CHUNK_DATA).collect();
        let last = chunks.len().saturating_sub(1);

        for (index, chunk) in chunks.iter().enumerate() {
            let seq = self.next_seq();
            let mut flags = seq;
            if index == 0 {
                flags |= FLAG_FIRST;
            }
            if index == last {
                flags |= FLAG_LAST;
            }
            let frame = build_data_frame(CMD_TX, self.unit_id, flags, chunk)?;
            self.send_chunk(&frame, seq, deadline)?;
        }

        self.wait_ready(deadline)?;
        let request = build_control_frame(CMD_REQUEST, self.unit_id);
        self.io.write_all(&request, remaining(deadline))?;
        trace("tx req", &request);

        let mut answer = Vec::new();
        loop {
            let frame = self.read_frame(deadline)?;
            match frame {
ActiaFrame::Data {
                     flags, seq, payload, ..
                 } => {
                     answer.extend_from_slice(&payload);
                     if answer.len() > MAX_PAYLOAD_LEN {
                         return Err(TransportError::Protocol(
                             "answer exceeds MAX_PAYLOAD_LEN".to_string(),
                         ));
                     }
                     let ack = build_ack_frame(self.unit_id, seq);
                    self.io.write_all(&ack, remaining(deadline))?;
                    trace("tx ack", &ack);
                    if flags & FLAG_LAST != 0 {
                        break;
                    }
                }
                other => {
                    return Err(TransportError::Protocol(format!(
                        "unexpected frame while reading the answer: {other:?}"
                    )));
                }
            }
        }

        Ok(answer)
    }

    fn send_chunk(&mut self, frame: &[u8], seq: u8, deadline: Instant) -> Result<()> {
        for attempt in 0..=MAX_NAK_RETRIES {
            self.io.write_all(frame, remaining(deadline))?;
            trace("tx", frame);
            let answer = self.read_frame(deadline)?;
            match answer {
                ActiaFrame::Ack { .. } => return Ok(()),
                ActiaFrame::Nak { err, .. } => {
                    trace("nak", &[CMD_NAK, self.unit_id, seq, err]);
                }
                other => {
                    return Err(TransportError::Protocol(format!(
                        "unexpected frame while waiting for an acknowledgement: {other:?}"
                    )));
                }
            }
            if attempt == MAX_NAK_RETRIES {
                return Err(TransportError::Protocol(format!(
                    "the adapter rejected the chunk {MAX_NAK_RETRIES} times"
                )));
            }
        }
        Ok(())
    }

    fn wait_ready(&mut self, deadline: Instant) -> Result<()> {
        loop {
            let poll = build_control_frame(CMD_POLL, self.unit_id);
            self.io.write_all(&poll, remaining(deadline))?;
            trace("tx poll", &poll);
            let frame = self.read_frame(deadline)?;
            match frame {
                ActiaFrame::Status { status, .. } if status == 0x00 => return Ok(()),
                ActiaFrame::Status { status, .. } => {
                    trace("busy", &[status]);
                }
                other => {
                    return Err(TransportError::Protocol(format!(
                        "unexpected frame while polling the adapter: {other:?}"
                    )));
                }
            }
        }
    }

    fn read_frame(&mut self, deadline: Instant) -> Result<ActiaFrame> {
        loop {
            if let Some(frame) = self.take_frame()? {
                return Ok(frame);
            }
            let capacity = self.io.max_packet_size();
            let mut packet = vec![0u8; capacity];
            let length = self.io.read_packet(&mut packet, remaining(deadline))?;
            if length == 0 {
                if Instant::now() >= deadline {
                    return Err(TransportError::Timeout);
                }
                continue;
            }
            trace("rx", &packet[..length]);
            self.rx.extend_from_slice(&packet[..length]);
        }
    }

    fn take_frame(&mut self) -> Result<Option<ActiaFrame>> {
        if self.rx.len() < 3 {
            return Ok(None);
        }
        let total = expected_frame_len(&self.rx)?;
        if self.rx.len() < total {
            return Ok(None);
        }
        let raw: Vec<u8> = self.rx.drain(..total).collect();
        parse_frame(&raw).map(Some)
    }
}

fn remaining(deadline: Instant) -> Duration {
    deadline
        .saturating_duration_since(Instant::now())
        .max(Duration::from_millis(1))
}

/// An in memory adapter used by the tests.
pub struct MockActiaIo {
    /// Answers returned by the adapter, in order.
    pub responses: Vec<Vec<u8>>,
    /// Frames received from the host.
    pub received: Vec<Vec<u8>>,
    /// Number of negative acknowledgements injected before the next chunk.
    pub pending_naks: usize,
    /// Error code reported by the injected negative acknowledgements.
    pub nak_error: u8,
    /// Status reported while the adapter is busy.
    pub busy_status: u8,
    unit_id: u8,
    rx: Vec<u8>,
    seq: u8,
}

impl MockActiaIo {
    /// Builds an adapter answering with the given payloads.
    pub fn new(unit_id: u8, responses: Vec<Vec<u8>>) -> Self {
        Self {
            responses,
            received: Vec::new(),
            pending_naks: 0,
            nak_error: 0x01,
            busy_status: 0x00,
            unit_id,
            rx: Vec::new(),
            seq: 0,
        }
    }

    fn next_seq(&mut self) -> u8 {
        let seq = self.seq & SEQ_MASK;
        self.seq = self.seq.wrapping_add(1) & SEQ_MASK;
        seq
    }

    fn push(&mut self, bytes: &[u8]) {
        self.rx.extend_from_slice(bytes);
    }
}

impl ActiaBulkIo for MockActiaIo {
    fn write_all(&mut self, data: &[u8], _timeout: Duration) -> Result<()> {
        self.received.push(data.to_vec());
        let cmd = data[0];
        match cmd {
            CMD_TX => {
                let seq = data[3] & SEQ_MASK;
                if self.pending_naks > 0 {
                    self.pending_naks -= 1;
                    let nak = build_nak_frame(self.unit_id, seq, self.nak_error);
                    self.push(&nak);
                } else {
                    let ack = build_ack_frame(self.unit_id, seq);
                    self.push(&ack);
                }
            }
            CMD_POLL => {
                let mut frame = vec![CMD_STATUS, self.unit_id, 0x01, self.busy_status];
                let checksum = actia_checksum(&frame);
                frame.push(checksum);
                self.push(&frame);
            }
            CMD_REQUEST => {
                let payload = if self.responses.is_empty() {
                    Vec::new()
                } else {
                    self.responses.remove(0)
                };
                let chunks: Vec<&[u8]> = payload.chunks(MAX_CHUNK_DATA).collect();
                let last = chunks.len().saturating_sub(1);
                for (index, chunk) in chunks.iter().enumerate() {
                    let seq = self.next_seq();
                    let mut flags = seq;
                    if index == 0 {
                        flags |= FLAG_FIRST;
                    }
                    if index == last {
                        flags |= FLAG_LAST;
                    }
                    let frame = build_data_frame(CMD_DATA, self.unit_id, flags, chunk)?;
                    self.push(&frame);
                }
            }
            _ => {}
        }
        Ok(())
    }

    fn read_packet(&mut self, buf: &mut [u8], _timeout: Duration) -> Result<usize> {
        if self.rx.is_empty() {
            return Err(TransportError::Timeout);
        }
        let length = self.rx.len().min(buf.len());
        buf[..length].copy_from_slice(&self.rx[..length]);
        self.rx.drain(..length);
        Ok(length)
    }

    fn max_packet_size(&self) -> usize {
        ACTIA_USB_MAX_PACKET
    }

    fn endpoints(&self) -> (u8, u8) {
        (ACTIA_USB_BULK_OUT, ACTIA_USB_BULK_IN)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksum_is_the_ones_complement_of_the_sum() {
        assert_eq!(actia_checksum(&[0x40, 0x05, 0x01]), !0x46u8);
        let frame = build_data_frame(CMD_TX, 5, 0x80, &[0x01, 0x02]).unwrap();
        assert!(verify_checksum(&frame));
        assert_eq!(frame.len(), 7);
        assert_eq!(frame[2], 3);
    }

    #[test]
    fn a_broken_checksum_is_detected() {
        let mut frame = build_data_frame(CMD_TX, 5, 0x80, &[0x01, 0x02]).unwrap();
        let last = frame.len() - 1;
        frame[last] ^= 0xFF;
        assert!(!verify_checksum(&frame));
    }

    #[test]
    fn the_application_header_carries_the_command_and_the_length() {
        let header = build_app_header(0xDD, 0x01, 0x0123, BLOCK_FLAG_SINGLE);
        assert_eq!(header[0], 0xDD);
        assert_eq!(header[1], 0x01);
        assert_eq!(header[2], 0x23);
        assert_eq!(header[3], 0x01);
        assert_eq!(header[4], BLOCK_FLAG_SINGLE);
        assert_eq!(header.len(), APP_HEADER_LEN);
    }

    #[test]
    fn the_block_flag_depends_on_the_number_of_chunks() {
        assert_eq!(block_flag_for_payload(0), BLOCK_FLAG_SINGLE);
        assert_eq!(
            block_flag_for_payload(MAX_CHUNK_DATA - APP_HEADER_LEN),
            BLOCK_FLAG_SINGLE
        );
        assert_eq!(
            block_flag_for_payload(MAX_CHUNK_DATA - APP_HEADER_LEN + 1),
            BLOCK_FLAG_CONT
        );
    }

    #[test]
    fn product_identifiers_map_to_unit_identifiers() {
        assert_eq!(unit_id_for_pid(0xF000), Some(5));
        assert_eq!(unit_id_for_pid(0xF008), Some(9));
        assert_eq!(unit_id_for_pid(0x1234), None);
    }

    #[test]
    fn only_documented_commands_are_allowed() {
        assert!(is_allowed_opcode(0x00, 0x09));
        assert!(is_allowed_opcode(0xDD, 0x01));
        assert!(!is_allowed_opcode(0x00, 0x01));
        assert!(!is_allowed_opcode(0xDD, 0x03));
    }

    #[test]
    fn acknowledgements_are_parsed() {
        let ack = parse_frame(&[CMD_ACK, 5, 0x03]).unwrap();
        assert_eq!(ack, ActiaFrame::Ack { unit_id: 5, seq: 3 });

        let nak = parse_frame(&[CMD_NAK, 5, 0x03, 0x07]).unwrap();
        assert_eq!(
            nak,
            ActiaFrame::Nak {
                unit_id: 5,
                seq: 3,
                err: 0x07
            }
        );
    }

    #[test]
    fn data_frames_are_parsed() {
        let frame = build_data_frame(CMD_DATA, 7, FLAG_FIRST | 0x02, &[0xAA, 0xBB]).unwrap();
        match parse_frame(&frame).unwrap() {
            ActiaFrame::Data {
                cmd,
                unit_id,
                flags,
                seq,
                payload,
            } => {
                assert_eq!(cmd, CMD_DATA);
                assert_eq!(unit_id, 7);
                assert_eq!(flags, FLAG_FIRST | 0x02);
                assert_eq!(seq, 0x02);
                assert_eq!(payload, vec![0xAA, 0xBB]);
            }
            other => panic!("unexpected frame: {other:?}"),
        }
    }

    #[test]
    fn a_truncated_frame_is_rejected() {
        let frame = build_data_frame(CMD_DATA, 7, FLAG_LAST, &[0xAA, 0xBB]).unwrap();
        assert!(parse_frame(&frame[..frame.len() - 1]).is_err());
    }

    #[test]
    fn the_session_runs_the_four_step_exchange() {
        let io = MockActiaIo::new(5, vec![vec![0x01, 0x02, 0x03]]);
        let mut session = ActiaWireSession::new(io, 5);
        let answer = session.exchange(0x00, 0x09, &[0x16, 0x06], 1000).unwrap();
        assert_eq!(answer, vec![0x01, 0x02, 0x03]);
    }

    #[test]
    fn a_negative_acknowledgement_is_retried() {
        let mut io = MockActiaIo::new(5, vec![vec![0x42]]);
        io.pending_naks = 2;
        let mut session = ActiaWireSession::new(io, 5);
        let answer = session.exchange(0x00, 0x09, &[0x16, 0x06], 1000).unwrap();
        assert_eq!(answer, vec![0x42]);
    }

    #[test]
    fn too_many_negative_acknowledgements_fail_the_exchange() {
        let mut io = MockActiaIo::new(5, vec![vec![0x42]]);
        io.pending_naks = 10;
        let mut session = ActiaWireSession::new(io, 5);
        assert!(matches!(
            session.exchange(0x00, 0x09, &[0x16, 0x06], 1000),
            Err(TransportError::Protocol(_))
        ));
    }

    #[test]
    fn a_long_message_is_split_into_chunks() {
        let payload = vec![0xAA; MAX_CHUNK_DATA * 2];
        let io = MockActiaIo::new(5, vec![payload.clone()]);
        let mut session = ActiaWireSession::new(io, 5);
        let answer = session.exchange(0x00, 0x16, &payload, 1000).unwrap();
        assert_eq!(answer.len(), payload.len());
    }
}
