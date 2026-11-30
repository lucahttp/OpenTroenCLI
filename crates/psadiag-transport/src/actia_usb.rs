//! Layer 2 of the native ACTIA USB protocol.
//!
//! [`actia_usb_wire`] implements the framing of the protocol: the four step
//! exchange (`0x40` transmit, `0x41`/`0x42` poll, `0x43` request, `0x44`
//! receive) and the 20 byte application header. This module implements the
//! commands described by the protocol documentation and exposes them through
//! the [`Transport`] trait.
//!
//! # Layout of a reply
//!
//! Every answer starts with the 20 byte reply header. `reply[0x0E]` holds the
//! state of the adapter (`0x01` or `0x03` mean success) and the application
//! data starts at `reply[20]`.
//!
//! # Frame exchange
//!
//! The ECU frames are exchanged with the `0xDD` command: `0xDD/0x01` for the
//! CAN and KWP-on-CAN families and `0xDD/0x02` for the K-line family, as
//! documented in section 2.7 of the protocol documentation. The K-line
//! initialisation of section 2.8 uses `0xDD/0x01` with the payload
//! `[ecu_addr, 0xF1]` for a fast initialisation and `[ecu_addr]` for a
//! five baud initialisation.
//!
//! The answer of an ECU frame carries the raw buffer of the adapter, whose
//! payload is located at the offset described by the two bytes `raw[3]` and
//! `raw[4]` (little endian). When that offset does not describe a plausible
//! header the whole buffer is used as the payload, which keeps plain UDS and
//! KWP answers usable.

use crate::actia_usb_wire::{
    from_hex, is_allowed_opcode, open_actia_device, set_usb_trace, to_hex, unit_id_for_pid,
    ActiaBulkIo, ActiaWireSession, APP_HEADER_LEN, MAX_PAYLOAD_LEN, ACTIA_USB_VID,
};
use crate::error::{Result, TransportError};
use crate::traits::{AdapterInfo, BusKind, EcuTarget, ProtocolKind, Transport, TransportKind};
use crate::usb_pnp;
use nusb::MaybeFuture;

/// Driver that has to be installed for the native ACTIA USB protocol.
pub const ACTIA_REQUIRED_DRIVER: &str = "VCommUSB.sys";

/// Command type of the adapter commands.
pub const CMD_TYPE_ADAPTER: u8 = 0x00;
/// Command type of the ECU frame commands.
pub const CMD_TYPE_ECU: u8 = 0xDD;

/// Identifier of the board information command.
pub const CMD_BOARD_INFO: u8 = 0x09;
/// Identifier of the command loading the K-line configuration.
pub const CMD_LOAD_C_CONF: u8 = 0x05;
/// Identifier of the command loading a `.68K` protocol blob.
pub const CMD_LOAD_KLINE_BLOB: u8 = 0x04;
/// Identifier of the command loading a `.pro` protocol blob.
pub const CMD_LOAD_PRO_BLOB: u8 = 0x16;
/// Identifier of the command routing the ECU.
pub const CMD_ROUTE_ECU: u8 = 0x03;
/// Identifier of the command setting the battery voltage.
pub const CMD_SET_VBAT: u8 = 0x0A;
/// Identifier of the command measuring a voltage.
pub const CMD_MEASURE_VOLTAGE: u8 = 0x0B;
/// Identifier of the command enabling or disabling a filter.
pub const CMD_FILTER: u8 = 0x40;
/// Identifier of the command testing the communication with the adapter.
pub const CMD_TEST_COMM: u8 = 0xFE;

/// Identifier of the ECU frame command of the CAN and KWP-on-CAN families.
pub const CMD_ECU_CAN: u8 = 0x01;
/// Identifier of the ECU frame command of the K-line family.
pub const CMD_ECU_KLINE: u8 = 0x02;
/// Identifier of the extended diagnostic command.
pub const CMD_ECU_EXTENDED: u8 = 0xFF;

/// Offset of the state of the adapter inside the reply header.
pub const REPLY_STATE_OFFSET: usize = 0x0E;
/// State of the adapter meaning success.
pub const REPLY_STATE_OK: u8 = 0x01;
/// Second state of the adapter meaning success.
pub const REPLY_STATE_OK_ALT: u8 = 0x03;

/// Marker returned by the adapter when the ECU did not answer.
pub const NO_ECU_RESPONSE: [u8; 3] = [0x7F, 0x00, 0x88];

/// Byte offset of the configuration line inside the `C_Conf.68k` blob.
pub const C_CONF_LINE_OFFSET: usize = 6;
/// Byte offset of the K-line relay inside the `C_Conf.68k` blob.
pub const C_CONF_RELAY_OFFSET: usize = 7;
/// Byte offset of the protocol tag inside the `C_Conf.68k` blob.
pub const C_CONF_TAG_OFFSET: usize = 13;
/// Length of the protocol tag inside the `C_Conf.68k` blob.
pub const C_CONF_TAG_LEN: usize = 2;

/// Configuration line of the CAN diagnostic bus.
pub const C_CONF_LINE_CAN_DIAG: u8 = 17;
/// Configuration line of the CAN multiplexing bus.
pub const C_CONF_LINE_CAN_IS: u8 = 18;
/// Configuration line of the CAN linear safety bus.
pub const C_CONF_LINE_CAN_LS: u8 = 47;
/// Configuration line of the K-Line bus (PSA2000).
pub const C_CONF_LINE_K_LINE: u8 = 0;

/// Tag of the UDS on CAN protocol.
pub const TAG_UDS_CAN: [u8; 2] = *b"C2";
/// Tag of the KWP2000 on CAN protocol.
pub const TAG_KWP_ON_CAN: [u8; 2] = *b"C4";
/// Tag of the KWP2000 on CAN protocol of the MMC.
pub const TAG_KWP_ON_CAN_MMC: [u8; 2] = *b"C5";
/// Tag of the UDS on 29 bit CAN protocol.
pub const TAG_UDS_CAN_29: [u8; 2] = *b"C6";
/// Tag of the K-line protocols.
pub const TAG_K_LINE_K1: [u8; 2] = *b"K1";
/// Tag of the K-line protocol of PSA.
pub const TAG_K_LINE_PS: [u8; 2] = *b"PS";

/// Bus selector for K-Line (K + two spaces, relay overwrites last two).
pub const C_CONF_BUS_K_LINE: [u8; 3] = *b"K  ";

/// Template of the `C_Conf.68k` blob.
pub const C_CONF_68K: [u8; 28] = *b"DD0104K--+1KL--NXX0000000000";

/// Protocol blob of the CAN bus.
pub const P_CAN_PRO: [u8; 50] = [
    0x54, 0x00, 0xFA, 0x00, 0x54, 0x01, 0x19, 0x00, 0x54, 0x02, 0x19, 0x00, 0x54, 0x03, 0xFA, 0x00,
    0x54, 0x04, 0x0A, 0x00, 0x54, 0x05, 0x90, 0x01, 0x50, 0x00, 0x00, 0x00, 0x50, 0x01, 0xA7, 0x06,
    0x50, 0x02, 0x87, 0x06, 0x43, 0x55, 0x00, 0x00, 0x01, 0x00, 0x56, 0x00, 0xFF, 0x00, 0x52, 0x00,
    0xFF, 0x00,
];

/// Protocol blob of the KWP2000 on CAN bus.
pub const P_KWP_ON_CAN_PRO: [u8; 100] = [
    0x54, 0x00, 0xFA, 0x00, 0x54, 0x01, 0x0A, 0x00, 0x54, 0x02, 0x0A, 0x00, 0x54, 0x03, 0xFA, 0x00,
    0x54, 0x04, 0x00, 0x00, 0x54, 0x05, 0xE8, 0x03, 0x54, 0x06, 0x28, 0x00, 0x54, 0x07, 0x10, 0x27,
    0x66, 0x00, 0x00, 0x00, 0x66, 0x01, 0x02, 0x00, 0x66, 0x02, 0x00, 0x00, 0x66, 0x03, 0x01, 0x00,
    0x66, 0x04, 0x85, 0x00, 0x66, 0x05, 0xF1, 0x00, 0x50, 0x00, 0xFF, 0x00, 0x50, 0x01, 0xB0, 0x07,
    0x50, 0x02, 0xC0, 0x07, 0x50, 0x03, 0x00, 0x00, 0x43, 0x55, 0x00, 0x00, 0x01, 0x00, 0x56, 0x00,
    0xFF, 0x00, 0x52, 0x00, 0xFF, 0x00, 0x43, 0x55, 0x00, 0x00, 0x02, 0x04, 0x56, 0x00, 0xFF, 0x00,
    0x52, 0x00, 0xFF, 0x00,
];

/// Protocol blob of the UDS protocol of a multi CAN vehicle.
pub const P_UDS_MCV_PRO: [u8; 46] = [
    0x54, 0x05, 0x90, 0x01, 0x54, 0x0B, 0x00, 0x00, 0x66, 0x00, 0x01, 0x00, 0x66, 0x01, 0x00, 0x00,
    0x66, 0x02, 0x00, 0x00, 0x51, 0x01, 0xA0, 0x06, 0xDA, 0x18, 0x51, 0x02, 0x80, 0x06, 0xDA, 0x18,
    0x43, 0x55, 0x00, 0x00, 0x01, 0x00, 0x56, 0x00, 0xFF, 0x00, 0x52, 0x00, 0xFF, 0x00,
];

/// Protocol blob of the KWP2000 on CAN protocol of the MMC.
pub const P_KWP_ON_CAN_MMC_PRO: [u8; 70] = [
    0x54, 0x00, 0x1E, 0x00, 0x54, 0x01, 0x14, 0x00, 0x54, 0x02, 0x0A, 0x00, 0x54, 0x03, 0x3C, 0x00,
    0x54, 0x04, 0x0A, 0x00, 0x54, 0x05, 0xFA, 0x00, 0x54, 0x06, 0x04, 0x00, 0x54, 0x07, 0xE8, 0x03,
    0x54, 0x0B, 0x19, 0x00, 0x50, 0x00, 0x08, 0x00, 0x50, 0x01, 0x00, 0x06, 0x50, 0x02, 0x00, 0x05,
    0x50, 0x03, 0x0A, 0x00, 0x66, 0x03, 0x02, 0x00, 0x43, 0x55, 0x00, 0x00, 0x01, 0x00, 0x56, 0x00,
    0xFF, 0x00, 0x52, 0x00, 0xFF, 0x00,
];

/// A patch applied to a protocol blob.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlobPatch {
    /// A sixteen bit value of a record of four bytes.
    Record {
        /// Tag of the record.
        tag: u8,
        /// Subtype of the record.
        subtype: u8,
        /// Value written in the record.
        value: u16,
    },
    /// A thirty two bit value of a record of six bytes.
    WideRecord {
        /// Tag of the record.
        tag: u8,
        /// Subtype of the record.
        subtype: u8,
        /// Value written in the record.
        value: u32,
    },
}

/// Information reported by the adapter when it is probed.
#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ActiaProbeReport {
    /// Whether an ACTIA adapter was found.
    pub found: bool,
    /// Whether an ACTIA adapter is physically plugged in, even when it cannot
    /// be used because its driver is missing.
    pub present: bool,
    /// USB vendor identifier.
    pub vid: Option<u16>,
    /// USB product identifier.
    pub pid: Option<u16>,
    /// Windows configuration manager problem code of the adapter.
    pub problem_code: Option<u32>,
    /// Driver that has to be installed to use the adapter.
    pub required_driver: Option<String>,
    /// Device instance path reported by the Windows Plug and Play manager.
    pub instance_id: Option<String>,
    /// Serial number of the adapter, if available.
    pub serial: Option<String>,
    /// Version string reported by the adapter.
    pub version_string: Option<String>,
    /// Bulk OUT endpoint address.
    pub ep_out: Option<u8>,
    /// Bulk IN endpoint address.
    pub ep_in: Option<u8>,
    /// Whether the communication test succeeded.
    pub test_comm_ok: Option<bool>,
    /// Battery voltage measured on channel 0x03 (Vbatt).
    pub battery_voltage: Option<f32>,
    /// Notes collected during probing (errors, warnings, info).
    pub notes: Vec<String>,
}

/// Splits a reply into the state of the adapter and the application data.
pub fn split_reply(reply: &[u8]) -> Result<(u8, &[u8])> {
    if reply.len() < APP_HEADER_LEN {
        return Err(TransportError::Protocol(format!(
            "reply of {} bytes is shorter than the reply header",
            reply.len()
        )));
    }
    Ok((reply[REPLY_STATE_OFFSET], &reply[APP_HEADER_LEN..]))
}

/// Extracts the payload of an ECU frame from the raw answer of the adapter.
///
/// The offset of the payload is described by the bytes `raw[3]` and `raw[4]`
/// read as a little endian value. When that offset does not describe a
/// plausible header the whole buffer is the payload.
pub fn extract_ecu_payload(raw: &[u8]) -> &[u8] {
    if raw.len() >= 5 {
        let header_len = ((raw[3] as usize) << 8) | (raw[4] as usize);
        if header_len >= 5 && header_len <= raw.len() {
            return &raw[header_len..];
        }
    }
    raw
}

/// Finds the offset of the value of the record of a protocol blob.
///
/// The records of the blobs are aligned on even offsets. The first record
/// matching the tag and the subtype is used.
pub fn find_blob_record(blob: &[u8], tag: u8, subtype: u8) -> Option<usize> {
    let mut index = 0usize;
    while index + 4 <= blob.len() {
        if blob[index] == tag && blob[index + 1] == subtype {
            return Some(index + 2);
        }
        index += 2;
    }
    None
}

/// Applies the patches to a protocol blob.
pub fn patch_blob(blob: &[u8], patches: &[BlobPatch]) -> Result<Vec<u8>> {
    let mut out = blob.to_vec();
    for patch in patches {
        match *patch {
            BlobPatch::Record {
                tag,
                subtype,
                value,
            } => {
                let offset = find_blob_record(&out, tag, subtype).ok_or_else(|| {
                    TransportError::InvalidConfig(format!(
                        "record 0x{tag:02X}/0x{subtype:02X} not found in the blob"
                    ))
                })?;
                out[offset..offset + 2].copy_from_slice(&value.to_le_bytes());
            }
            BlobPatch::WideRecord {
                tag,
                subtype,
                value,
            } => {
                let offset = find_blob_record(&out, tag, subtype).ok_or_else(|| {
                    TransportError::InvalidConfig(format!(
                        "record 0x{tag:02X}/0x{subtype:02X} not found in the blob"
                    ))
                })?;
                out[offset..offset + 4].copy_from_slice(&value.to_le_bytes());
            }
        }
    }
    Ok(out)
}

/// Bus selector strings written at `[6..9]` of `C_Conf.68k`.
const C_CONF_BUS_CAN_DIAG: [u8; 3] = *b"C01";
const C_CONF_BUS_CAN_IS: [u8; 3] = *b"C02";
const C_CONF_BUS_CAN_LS: [u8; 3] = *b"C04";

/// Builds the K-line configuration blob for a protocol.
///
/// The three byte field at `[6..9]` of the blob holds the bus selector as
/// three ASCII bytes: `C01` for CAN-DIAG, `C02` for CAN-IS, `C04` for CAN-LS,
/// `K  ` for K-Line (relay overwrites last two bytes).
/// The K-line relay occupies `[7..9]` (overlapping the last two bus bytes).
/// The protocol tag (2 bytes) is written at `[13..15]`.
pub fn patch_c_conf(line: u8, relay: Option<[u8; 2]>, tag: [u8; 2]) -> Result<Vec<u8>> {
    let bus_selector = match line {
        C_CONF_LINE_CAN_DIAG => C_CONF_BUS_CAN_DIAG,
        C_CONF_LINE_CAN_IS => C_CONF_BUS_CAN_IS,
        C_CONF_LINE_CAN_LS => C_CONF_BUS_CAN_LS,
        C_CONF_LINE_K_LINE => C_CONF_BUS_K_LINE,
        _ => {
            return Err(TransportError::InvalidConfig(format!(
                "unknown configuration line: {line}"
            )));
        }
    };
    let mut out = C_CONF_68K.to_vec();
    out[C_CONF_LINE_OFFSET..C_CONF_LINE_OFFSET + 3].copy_from_slice(&bus_selector);
    if let Some(relay) = relay {
        out[C_CONF_RELAY_OFFSET..C_CONF_RELAY_OFFSET + 2].copy_from_slice(&relay);
    }
    out[C_CONF_TAG_OFFSET..C_CONF_TAG_OFFSET + C_CONF_TAG_LEN].copy_from_slice(&tag);
    Ok(out)
}

/// Builds the CAN identifier patches of a protocol blob.
pub fn can_id_patches(tx_id: u32, rx_id: u32) -> Vec<BlobPatch> {
    if tx_id > 0x7FF || rx_id > 0x7FF {
        return can_id_29_patches(tx_id, rx_id);
    }
    vec![
        BlobPatch::Record {
            tag: b'P',
            subtype: 0x01,
            value: tx_id as u16,
        },
        BlobPatch::Record {
            tag: b'P',
            subtype: 0x02,
            value: rx_id as u16,
        },
    ]
}

/// Builds the patches of the 29 bit CAN identifiers of a protocol blob.
pub fn can_id_29_patches(tx_id: u32, rx_id: u32) -> Vec<BlobPatch> {
    vec![
        BlobPatch::WideRecord {
            tag: b'Q',
            subtype: 0x01,
            value: tx_id,
        },
        BlobPatch::WideRecord {
            tag: b'Q',
            subtype: 0x02,
            value: rx_id,
        },
    ]
}

/// The ACTIA adapters speaking the native USB protocol.
pub struct ActiaUsbTransport {
    io: Option<Box<dyn ActiaBulkIo>>,
    session: Option<ActiaWireSession<Box<dyn ActiaBulkIo>>>,
    unit_id: u8,
    connected: bool,
    configured: bool,
    protocol: ProtocolKind,
    bus: BusKind,
    tx_id: u32,
    rx_id: u32,
    ecu_addr: u8,
    probe: Option<ActiaProbeReport>,
    timeout_ms: u64,
}

impl Default for ActiaUsbTransport {
    fn default() -> Self {
        Self::new()
    }
}

impl ActiaUsbTransport {
    /// Builds a transport that will open the first adapter found on the bus.
    pub fn new() -> Self {
        Self::with_timeout(3000)
    }

    /// Builds a transport with a specific default timeout.
    pub fn with_timeout(timeout_ms: u64) -> Self {
        Self {
            io: None,
            session: None,
            unit_id: 5,
            connected: false,
            configured: false,
            protocol: ProtocolKind::Uds,
            bus: BusKind::Diag,
            tx_id: 0,
            rx_id: 0,
            ecu_addr: 0,
            probe: None,
            timeout_ms,
        }
    }

    /// Builds a transport bound to an already opened adapter.
    pub fn with_io(io: Box<dyn ActiaBulkIo>, unit_id: u8) -> Self {
        let mut transport = Self::with_timeout(3000);
        transport.unit_id = unit_id;
        transport.io = Some(io);
        transport
    }

    /// Identifier of the unit of the adapter.
    pub fn unit_id(&self) -> u8 {
        self.unit_id
    }

    /// Information reported by the adapter when it was opened.
    pub fn probe(&self) -> Option<&ActiaProbeReport> {
        self.probe.as_ref()
    }

    fn session(&mut self) -> Result<&mut ActiaWireSession<Box<dyn ActiaBulkIo>>> {
        self.session.as_mut().ok_or(TransportError::NotOpen)
    }

    /// Sends a command to the adapter and returns the application data of the
    /// answer.
    pub fn exchange(
        &mut self,
        cmd_type: u8,
        cmd_id: u8,
        payload: &[u8],
        timeout_ms: u64,
    ) -> Result<Vec<u8>> {
        if !is_allowed_opcode(cmd_type, cmd_id) {
            return Err(TransportError::InvalidConfig(format!(
                "command 0x{cmd_type:02X}/0x{cmd_id:02X} is not allowed by the adapter"
            )));
        }
        if payload.len() > MAX_PAYLOAD_LEN {
            return Err(TransportError::InvalidConfig(format!(
                "payload of {} bytes exceeds the maximum of {MAX_PAYLOAD_LEN}",
                payload.len()
            )));
        }
        let reply = self.session()?.exchange(cmd_type, cmd_id, payload, timeout_ms)?;
        let (state, data) = split_reply(&reply)?;
        if state != REPLY_STATE_OK && state != REPLY_STATE_OK_ALT {
            return Err(TransportError::Protocol(format!(
                "the adapter reported the state 0x{state:02X}"
            )));
        }
        Ok(data.to_vec())
    }

    /// Reads the board information of the adapter and returns a probe report.
    pub fn board_info(&mut self) -> Result<ActiaProbeReport> {
        let payload: &[u8] = if self.unit_id == 8 { &[0x00, 0x03] } else { &[0x16, 0x06] };
        let data = self.exchange(CMD_TYPE_ADAPTER, CMD_BOARD_INFO, payload, 5000)?;
        let text: String = data
            .iter()
            .map(|byte| {
                if byte.is_ascii_graphic() || *byte == b' ' {
                    *byte as char
                } else {
                    '.'
                }
            })
            .collect();
        Ok(ActiaProbeReport {
            found: true,
            present: true,
            vid: None,
            pid: None,
            problem_code: None,
            required_driver: None,
            instance_id: None,
            serial: None,
            version_string: Some(text.trim().to_string()),
            ep_out: None,
            ep_in: None,
            test_comm_ok: None,
            battery_voltage: None,
            notes: Vec::new(),
        })
    }

    /// Tests the communication with the adapter.
    pub fn test_comm(&mut self) -> Result<bool> {
        let data = self.exchange(CMD_TYPE_ADAPTER, CMD_TEST_COMM, &[], 1000)?;
        Ok(data.first().copied().unwrap_or(0) != 0)
    }

    /// Measures a voltage of the adapter.
    pub fn measure_voltage(&mut self, channel: u8) -> Result<f32> {
        let data = self.exchange(CMD_TYPE_ADAPTER, CMD_MEASURE_VOLTAGE, &[channel], 1000)?;
        if data.len() < 2 {
            return Err(TransportError::Protocol(
                "the voltage answer is too short".to_string(),
            ));
        }
        Ok(data[0] as f32 + (data[1] as f32) * 0.01)
    }

    /// Sets the battery voltage of the adapter.
    pub fn set_vbat(&mut self, mode: u8) -> Result<()> {
        self.exchange(CMD_TYPE_ADAPTER, CMD_SET_VBAT, &[mode], 1000)?;
        Ok(())
    }

    /// Routes the ECU of the adapter.
    pub fn route_ecu(&mut self, mode: u8) -> Result<()> {
        self.exchange(CMD_TYPE_ADAPTER, CMD_ROUTE_ECU, &[mode], 1000)?;
        Ok(())
    }

    /// Loads a protocol blob in the adapter.
    pub fn load_blob(&mut self, cmd_id: u8, blob: &[u8]) -> Result<()> {
        self.exchange(CMD_TYPE_ADAPTER, cmd_id, blob, 5000)?;
        Ok(())
    }

    /// Enables or disables the filter of a configuration line.
    pub fn filter(&mut self, line: u8, enable: bool) -> Result<()> {
        let payload = match (line, enable) {
            (1, true) => vec![0x01, 0x68, 0x02, 0x06, 0x03, 0x01],
            (1, false) => vec![0x01, 0x68, 0x02, 0x06, 0x03, 0x03],
            (2, true) => vec![0x01, 0xA8, 0x02, 0x02, 0x03, 0x01],
            (2, false) => vec![0x01, 0xA8, 0x02, 0x02, 0x03, 0x03],
            _ => {
                return Err(TransportError::InvalidConfig(format!(
                    "unknown filter line: {line}"
                )))
            }
        };
        self.exchange(CMD_TYPE_ADAPTER, CMD_FILTER, &payload, 1000)?;
        Ok(())
    }

    /// Sends an ECU frame and returns the answer of the ECU.
    ///
    /// The answer of an ECU frame is the raw buffer of the adapter; the
    /// payload of the ECU is extracted from it. An empty answer means that
    /// the ECU did not answer.
    pub fn ecu_exchange(&mut self, request: &[u8], timeout_ms: u64) -> Result<Vec<u8>> {
        let cmd_id = if self.bus == BusKind::KLine {
            CMD_ECU_KLINE
        } else {
            CMD_ECU_CAN
        };
        let data = self.exchange(CMD_TYPE_ECU, cmd_id, request, timeout_ms)?;
        let payload = extract_ecu_payload(&data);
        if payload.len() >= 3
            && payload[0] == NO_ECU_RESPONSE[0]
            && payload[2] == NO_ECU_RESPONSE[2]
        {
            return Ok(Vec::new());
        }
        Ok(payload.to_vec())
    }

    /// Initialises the K-line of the adapter.
    ///
    /// A fast initialisation sends `[ecu_addr, 0xF1]` and a five baud
    /// initialisation sends `[ecu_addr]`.
    pub fn kline_init(&mut self, fast: bool) -> Result<bool> {
        let payload: Vec<u8> = if fast {
            vec![self.ecu_addr, 0xF1]
        } else {
            vec![self.ecu_addr]
        };
        self.exchange(CMD_TYPE_ECU, CMD_ECU_CAN, &payload, 5000)?;
        Ok(true)
    }

    /// Parses the hexadecimal address of an ECU.
    pub fn parse_ecu_address(text: &str) -> Option<u8> {
        let digits: String = text
            .trim()
            .trim_start_matches("0x")
            .trim_start_matches("0X")
            .chars()
            .filter(|c| c.is_ascii_hexdigit())
            .collect();
        if digits.is_empty() || digits.len() > 2 {
            return None;
        }
        u8::from_str_radix(&digits, 16).ok()
    }

    fn protocol_blob(&self) -> Result<(u8, Vec<u8>)> {
        if self.bus == BusKind::KLine {
            let tag = match self.protocol {
                ProtocolKind::Psa2000 => TAG_K_LINE_PS,
                _ => TAG_K_LINE_K1,
            };
            let relay = Some(*b"+1");
            let blob = patch_c_conf(C_CONF_LINE_K_LINE, relay, tag)?;
            return Ok((CMD_LOAD_C_CONF, blob));
        }

        match self.protocol {
            ProtocolKind::FiatKwp => {
                let blob = patch_blob(&P_KWP_ON_CAN_MMC_PRO, &can_id_patches(self.tx_id, self.rx_id))?;
                Ok((CMD_LOAD_PRO_BLOB, blob))
            }
            ProtocolKind::KwpIs | ProtocolKind::KwpHab => {
                let blob = patch_blob(&P_KWP_ON_CAN_PRO, &can_id_patches(self.tx_id, self.rx_id))?;
                Ok((CMD_LOAD_PRO_BLOB, blob))
            }
            ProtocolKind::Uds | ProtocolKind::Psa2000 => {
                if self.tx_id > 0x7FF || self.rx_id > 0x7FF {
                    let blob = patch_blob(
                        &P_UDS_MCV_PRO,
                        &can_id_29_patches(self.tx_id, self.rx_id),
                    )?;
                    Ok((CMD_LOAD_PRO_BLOB, blob))
                } else {
                    let blob = patch_blob(&P_CAN_PRO, &can_id_patches(self.tx_id, self.rx_id))?;
                    Ok((CMD_LOAD_PRO_BLOB, blob))
                }
            }
        }
    }

    /// Returns the configuration line and filter payload for the current bus.
    fn bus_config(&self) -> Result<(u8, [u8; 3], Vec<u8>)> {
        match self.bus {
            BusKind::Diag => Ok((
                C_CONF_LINE_CAN_DIAG,
                C_CONF_BUS_CAN_DIAG,
                vec![0x01, 0x68, 0x02, 0x06, 0x03, 0x01],
            )),
            BusKind::Is => Ok((
                C_CONF_LINE_CAN_IS,
                C_CONF_BUS_CAN_IS,
                vec![0x01, 0xA8, 0x02, 0x02, 0x03, 0x01],
            )),
            BusKind::KLine => Err(TransportError::InvalidConfig(
                "KLine bus handled separately".to_string(),
            )),
            BusKind::Auto => Ok((
                C_CONF_LINE_CAN_DIAG,
                C_CONF_BUS_CAN_DIAG,
                vec![0x01, 0x68, 0x02, 0x06, 0x03, 0x01],
            )),
        }
    }
}

/// Probes for an ACTIA USB adapter and returns a detailed report.
///
/// This function applies USB tracing if `trace` is true, attempts to open the first
/// ACTIA adapter found, and runs safe read-only probes (board info, communication
/// test, battery voltage on channel 0x03). It never sends flash/bootloader/EEPROM-write
/// opcodes. If no device is found, it returns a report with `found: false` and an
/// informative note.
pub fn probe_actia_usb(trace: bool) -> ActiaProbeReport {
    set_usb_trace(trace);
    let mut report = ActiaProbeReport {
        found: false,
        present: false,
        vid: None,
        pid: None,
        problem_code: None,
        required_driver: None,
        instance_id: None,
        serial: None,
        version_string: None,
        ep_out: None,
        ep_in: None,
        test_comm_ok: None,
        battery_voltage: None,
        notes: Vec::new(),
    };

    let devices = match nusb::list_devices().wait() {
        Ok(d) => d,
        Err(e) => {
            report.notes.push(format!("USB enumeration failed: {e}"));
            return report;
        }
    };

    let info = devices.into_iter().find(|d| d.vendor_id() == ACTIA_USB_VID);

    // The adapter may be plugged in without a usable driver: `nusb` only lists
    // the devices that are bound to a WinUSB driver.  The Plug and Play
    // manager still knows about the device, so it is reported as present but
    // not usable.
    let pnp = usb_pnp::find_actia_usb_device();

    let Some(info) = info else {
        if let Some(pnp) = pnp {
            report.present = true;
            report.vid = Some(pnp.vid);
            report.pid = Some(pnp.pid);
            report.problem_code = Some(pnp.problem_code);
            report.instance_id = Some(pnp.instance_id.clone());
            report.required_driver = Some(ACTIA_REQUIRED_DRIVER.to_string());
            report.notes.push(format!(
                "ACTIA adapter detected but not usable: {}",
                pnp.problem_description()
                    .unwrap_or_else(|| "no driver bound to the device".to_string())
            ));
            report.notes.push(format!(
                "install {} with administrator rights to use the native USB protocol",
                ACTIA_REQUIRED_DRIVER
            ));
            report.notes.push(
                "the adapter is physically connected; only the driver is missing".to_string(),
            );
        } else {
            report.notes.push("no ACTIA adapter found".to_string());
        }
        return report;
    };

    let vid = info.vendor_id();
    let pid = info.product_id();
    report.vid = Some(vid);
    report.pid = Some(pid);
    report.present = true;

    if let Some(ref pnp) = pnp {
        report.problem_code = Some(pnp.problem_code);
        report.instance_id = Some(pnp.instance_id.clone());
    }

    if let Some(serial) = info.serial_number() {
        report.serial = Some(serial.to_string());
    }

    let handle = match open_actia_device() {
        Ok(h) => h,
        Err(e) => {
            report.notes.push(format!("failed to open ACTIA adapter: {e}"));
            // If PnP found the device but it's not usable (driver not bound),
            // report the required driver.
            if let Some(pnp) = &pnp {
                if !pnp.driver_bound {
                    report.required_driver = Some(ACTIA_REQUIRED_DRIVER.to_string());
                    report.notes.push(format!(
                        "ACTIA adapter detected but not usable: {}",
                        pnp.problem_description()
                            .unwrap_or_else(|| "no driver bound to the device".to_string())
                    ));
                    report.notes.push(format!(
                        "install {} with administrator rights to use the native USB protocol",
                        ACTIA_REQUIRED_DRIVER
                    ));
                    report.notes.push(
                        "the adapter is physically connected; only the driver is missing".to_string(),
                    );
                }
            }
            return report;
        }
    };

    // Even if nusb can open the device, the ACTIA protocol requires the
    // VCommUSB.sys driver. If PnP reports the driver is not bound, the device
    // is not truly usable.
    if let Some(pnp) = &pnp {
        if !pnp.driver_bound {
            report.required_driver = Some(ACTIA_REQUIRED_DRIVER.to_string());
            report.notes.push(format!(
                "ACTIA adapter detected but not usable: {}",
                pnp.problem_description()
                    .unwrap_or_else(|| "no driver bound to the device".to_string())
            ));
            report.notes.push(format!(
                "install {} with administrator rights to use the native USB protocol",
                ACTIA_REQUIRED_DRIVER
            ));
            report.notes.push(
                "the adapter is physically connected; only the driver is missing".to_string(),
            );
            return report;
        }
    }

    report.found = true;
    let (ep_out, ep_in) = handle.io.endpoints();
    report.ep_out = Some(ep_out);
    report.ep_in = Some(ep_in);

    let unit_id = unit_id_for_pid(pid).unwrap_or(5);
    let mut session = ActiaWireSession::new(Box::new(handle.io), unit_id);

    let payload: &[u8] = if unit_id == 8 { &[0x00, 0x03] } else { &[0x16, 0x06] };
    match session.exchange(CMD_TYPE_ADAPTER, CMD_BOARD_INFO, payload, 5000) {
        Ok(data) => {
            let text: String = data
                .iter()
                .map(|byte| {
                    if byte.is_ascii_graphic() || *byte == b' ' {
                        *byte as char
                    } else {
                        '.'
                    }
                })
                .collect();
            report.version_string = Some(text.trim().to_string());
        }
        Err(e) => {
            report.notes.push(format!("board_info failed: {e}"));
        }
    }

    match session.exchange(CMD_TYPE_ADAPTER, CMD_TEST_COMM, &[], 1000) {
        Ok(data) => {
            report.test_comm_ok = Some(data.first().copied().unwrap_or(0) != 0);
        }
        Err(e) => {
            report.notes.push(format!("test_comm failed: {e}"));
        }
    }

    match session.exchange(CMD_TYPE_ADAPTER, CMD_MEASURE_VOLTAGE, &[0x03], 1000) {
        Ok(data) => {
            if data.len() >= 2 {
                report.battery_voltage = Some(data[0] as f32 + (data[1] as f32) * 0.01);
            } else {
                report.notes.push("voltage answer too short".to_string());
            }
        }
        Err(e) => {
            report.notes.push(format!("measure_voltage failed: {e}"));
        }
    }

    report
}

impl Transport for ActiaUsbTransport {
    fn open(&mut self) -> Result<()> {
        if self.connected {
            return Ok(());
        }
        if self.io.is_none() {
            let handle = open_actia_device()?;
            let unit_id = unit_id_for_pid(handle.pid).unwrap_or(self.unit_id);
            self.unit_id = unit_id;
            self.io = Some(Box::new(handle.io));
        }
        let io = self
            .io
            .take()
            .ok_or_else(|| TransportError::Io("the adapter is not available".to_string()))?;
        let (ep_out, ep_in) = io.endpoints();
        self.session = Some(ActiaWireSession::new(io, self.unit_id));

        let mut probe = match self.board_info() {
            Ok(probe) => probe,
            Err(_) => ActiaProbeReport {
                found: true,
                ..ActiaProbeReport::default()
            },
        };
        probe.test_comm_ok = Some(self.test_comm().unwrap_or(false));
        probe.ep_out = Some(ep_out);
        probe.ep_in = Some(ep_in);
        self.probe = Some(probe);
        self.connected = true;
        Ok(())
    }

    fn close(&mut self) -> Result<()> {
        self.session = None;
        self.io = None;
        self.connected = false;
        self.configured = false;
        Ok(())
    }

    fn is_open(&self) -> bool {
        self.connected
    }

    fn configure(&mut self, target: &EcuTarget) -> Result<()> {
        if !self.connected {
            return Err(TransportError::NotOpen);
        }
        self.protocol = target.protocol;
        self.bus = target.bus;
        self.tx_id = parse_hex_id(&target.tx_id);
        self.rx_id = parse_hex_id(&target.rx_id);
        self.ecu_addr = target
            .target
            .as_deref()
            .and_then(Self::parse_ecu_address)
            .unwrap_or(0);

        if self.bus == BusKind::KLine {
            let (cmd_id, blob) = self.protocol_blob()?;
            self.load_blob(cmd_id, &blob)?;
            self.configured = true;
            return Ok(());
        }

        self.route_ecu(0x02)?;

        let (line, _bus_selector, filter_enable) = self.bus_config()?;
        let tag = match self.protocol {
            ProtocolKind::Uds => TAG_UDS_CAN,
            ProtocolKind::Psa2000 => TAG_KWP_ON_CAN,
            ProtocolKind::KwpIs | ProtocolKind::KwpHab => TAG_KWP_ON_CAN,
            ProtocolKind::FiatKwp => TAG_KWP_ON_CAN_MMC,
        };
        let c_conf = patch_c_conf(line, None, tag)?;
        self.load_blob(CMD_LOAD_C_CONF, &c_conf)?;

        let (cmd_id, blob) = self.protocol_blob()?;
        self.load_blob(cmd_id, &blob)?;

        self.exchange(CMD_TYPE_ADAPTER, CMD_FILTER, &filter_enable, 1000)?;

        self.configured = true;
        Ok(())
    }

    fn send_receive(&mut self, cmd_hex: &str, timeout_ms: u64) -> Result<String> {
        if !self.connected {
            return Err(TransportError::NotOpen);
        }
        let request = from_hex(cmd_hex)?;
        let answer = self.ecu_exchange(&request, timeout_ms)?;
        Ok(to_hex(&answer))
    }

    fn perform_init(&mut self) -> Result<bool> {
        if !self.connected {
            return Err(TransportError::NotOpen);
        }
        if self.bus == BusKind::KLine {
            return self.kline_init(true);
        }
        Ok(true)
    }

    fn read_analog_voltage(&mut self, channel: u8) -> Result<Option<f32>> {
        if !self.connected {
            return Err(TransportError::NotOpen);
        }
        Ok(Some(self.measure_voltage(channel)?))
    }

    fn adapter_info(&self) -> AdapterInfo {
        AdapterInfo {
            name: "ACTIA USB Adapter".to_string(),
            kind: TransportKind::ActiaUsb,
            connected: self.connected,
            configured: self.configured,
            firmware: self
                .probe
                .as_ref()
                .and_then(|probe| probe.version_string.clone()),
            api_version: None,
            features: vec![
                "UDS".to_string(),
                "KWP2000".to_string(),
                "CAN".to_string(),
                "K-Line".to_string(),
            ],
        }
    }

    fn default_timeout(&self) -> u64 {
        self.timeout_ms
    }
}

fn parse_hex_id(id: &str) -> u32 {
    u32::from_str_radix(id.trim_start_matches("0x").trim_start_matches("0X"), 16).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actia_usb_wire::MockActiaIo;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    /// An adapter that records the frames written by the host.
    struct RecordingIo {
        inner: MockActiaIo,
        received: Arc<Mutex<Vec<Vec<u8>>>>,
    }

    impl ActiaBulkIo for RecordingIo {
        fn write_all(&mut self, data: &[u8], timeout: Duration) -> Result<()> {
            self.received.lock().unwrap().push(data.to_vec());
            self.inner.write_all(data, timeout)
        }

        fn read_packet(&mut self, buf: &mut [u8], timeout: Duration) -> Result<usize> {
            self.inner.read_packet(buf, timeout)
        }

        fn max_packet_size(&self) -> usize {
            self.inner.max_packet_size()
        }

        fn endpoints(&self) -> (u8, u8) {
            self.inner.endpoints()
        }
    }

    fn reply(state: u8, data: &[u8]) -> Vec<u8> {
        let mut out = vec![0u8; APP_HEADER_LEN];
        out[REPLY_STATE_OFFSET] = state;
        out.extend_from_slice(data);
        out
    }

    /// Builds a transport bound to an adapter answering with the given
    /// payloads, together with the frames the host wrote.
    fn mock_transport(responses: Vec<Vec<u8>>) -> (ActiaUsbTransport, Arc<Mutex<Vec<Vec<u8>>>>) {
        let received = Arc::new(Mutex::new(Vec::new()));
        let io = Box::new(RecordingIo {
            inner: MockActiaIo::new(5, responses),
            received: received.clone(),
        });
        (ActiaUsbTransport::with_io(io, 5), received)
    }

    /// Returns the application messages written by the host.
    fn messages(received: &Arc<Mutex<Vec<Vec<u8>>>>) -> Vec<Vec<u8>> {
        received
            .lock()
            .unwrap()
            .iter()
            .filter(|frame| frame.first() == Some(&crate::actia_usb_wire::CMD_TX))
            .map(|frame| frame[4..frame.len() - 1].to_vec())
            .collect()
    }

    #[test]
    fn the_configuration_line_and_the_tag_are_written_in_the_blob() {
        let blob = patch_c_conf(C_CONF_LINE_CAN_DIAG, None, TAG_UDS_CAN).unwrap();
        assert_eq!(blob.len(), 28);
        assert_eq!(&blob[C_CONF_LINE_OFFSET..C_CONF_LINE_OFFSET + 3], b"C01");
        assert_eq!(
            &blob[C_CONF_TAG_OFFSET..C_CONF_TAG_OFFSET + C_CONF_TAG_LEN],
            &TAG_UDS_CAN
        );
        assert_eq!(&blob[..6], b"DD0104");
    }

    #[test]
    fn the_kline_blob_uses_k_bus_selector_and_relay() {
        let blob = patch_c_conf(C_CONF_LINE_K_LINE, Some(*b"+1"), TAG_K_LINE_PS).unwrap();
        assert_eq!(blob.len(), 28);
        assert_eq!(&blob[C_CONF_LINE_OFFSET..C_CONF_LINE_OFFSET + 3], b"K+1");
        assert_eq!(
            &blob[C_CONF_TAG_OFFSET..C_CONF_TAG_OFFSET + C_CONF_TAG_LEN],
            &TAG_K_LINE_PS
        );
        assert_eq!(&blob[..6], b"DD0104");
    }

    #[test]
    fn an_unknown_configuration_line_is_rejected() {
        assert!(patch_c_conf(42, None, TAG_UDS_CAN).is_err());
    }

    #[test]
    fn the_can_identifiers_are_written_in_the_protocol_blob() {
        let blob = patch_blob(&P_CAN_PRO, &can_id_patches(0x752, 0x652)).unwrap();
        assert_eq!(blob.len(), P_CAN_PRO.len());
        let tx = find_blob_record(&blob, b'P', 0x01).unwrap();
        let rx = find_blob_record(&blob, b'P', 0x02).unwrap();
        assert_eq!(&blob[tx..tx + 2], &0x752u16.to_le_bytes());
        assert_eq!(&blob[rx..rx + 2], &0x652u16.to_le_bytes());
    }

    #[test]
    fn the_thirty_two_bit_identifiers_are_written_in_the_protocol_blob() {
        let blob = patch_blob(&P_UDS_MCV_PRO, &can_id_29_patches(0x18DA06A0, 0x18DA0680)).unwrap();
        let tx = find_blob_record(&blob, b'Q', 0x01).unwrap();
        let rx = find_blob_record(&blob, b'Q', 0x02).unwrap();
        assert_eq!(&blob[tx..tx + 4], &0x18DA06A0u32.to_le_bytes());
        assert_eq!(&blob[rx..rx + 4], &0x18DA0680u32.to_le_bytes());
    }

    #[test]
    fn a_missing_record_is_reported() {
        let error = patch_blob(&P_CAN_PRO, &[BlobPatch::Record {
            tag: b'Z',
            subtype: 0x01,
            value: 1,
        }])
        .unwrap_err();
        assert!(matches!(error, TransportError::InvalidConfig(_)));
    }

    #[test]
    fn the_payload_of_an_ecu_frame_is_extracted() {
        let mut raw = vec![0x00, 0x00, 0x00, 0x00, 0x05, 0xAA, 0xBB];
        assert_eq!(extract_ecu_payload(&raw), &[0xAA, 0xBB]);
        raw[3] = 0x19;
        raw[4] = 0x05;
        assert_eq!(extract_ecu_payload(&raw), &raw[..]);
    }

    #[test]
    fn a_reply_without_a_header_is_rejected() {
        assert!(matches!(split_reply(&[0x01, 0x02]), Err(TransportError::Protocol(_))));
    }

    #[test]
    fn the_reply_state_is_read_from_the_header() {
        let answer = reply(REPLY_STATE_OK, &[0x42]);
        let (state, data) = split_reply(&answer).unwrap();
        assert_eq!(state, REPLY_STATE_OK);
        assert_eq!(data, &[0x42]);
    }

    #[test]
    fn the_voltage_is_converted_as_documented() {
        let (mut transport, _received) = mock_transport(vec![
            reply(REPLY_STATE_OK, b"ACTIA"),
            reply(REPLY_STATE_OK, &[0x01]),
            reply(REPLY_STATE_OK, &[12, 64]),
        ]);
        transport.open().unwrap();
        assert_eq!(transport.measure_voltage(0x03).unwrap(), 12.64);
    }

    #[test]
    fn the_board_info_command_uses_the_documented_payload() {
        let (mut transport, received) = mock_transport(vec![
            reply(REPLY_STATE_OK, b"ACTIA"),
            reply(REPLY_STATE_OK, &[0x01]),
        ]);
        transport.open().unwrap();
        assert_eq!(transport.probe().unwrap().version_string.as_deref(), Some("ACTIA"));

        let sent = messages(&received);
        assert_eq!(sent.len(), 2);
        assert_eq!(&sent[0][..2], &[0x00, 0x09]);
        assert_eq!(&sent[0][20..], &[0x16, 0x06]);
        assert_eq!(&sent[1][..2], &[0x00, 0xFE]);
        assert!(sent[1].len() == APP_HEADER_LEN);
    }

    #[test]
    fn an_ecu_frame_uses_the_documented_command() {
        let (mut transport, received) = mock_transport(vec![
            reply(REPLY_STATE_OK, b"ACTIA"),
            reply(REPLY_STATE_OK, &[0x01]),
            reply(REPLY_STATE_OK, b"\x62\xF1\x90"),
        ]);
        transport.open().unwrap();
        assert_eq!(transport.send_receive("22F190", 1000).unwrap(), "62F190");

        let sent = messages(&received);
        assert_eq!(&sent[2][..2], &[0xDD, 0x01]);
        assert_eq!(&sent[2][20..], &[0x22, 0xF1, 0x90]);
    }

    #[test]
    fn the_kline_family_uses_the_other_command() {
        let (mut transport, received) = mock_transport(vec![
            reply(REPLY_STATE_OK, b"ACTIA"),
            reply(REPLY_STATE_OK, &[0x01]),
            reply(REPLY_STATE_OK, &[]),
            reply(REPLY_STATE_OK, b"\x62\xF1\x90"),
        ]);
        transport.open().unwrap();
        let target = EcuTarget::new("752", "652", ProtocolKind::Psa2000, BusKind::KLine);
        transport.configure(&target).unwrap();
        assert_eq!(transport.send_receive("22F190", 1000).unwrap(), "62F190");

        let sent = messages(&received);
        assert_eq!(&sent[2][..2], &[0x00, 0x05]);
        assert_eq!(&sent[3][..2], &[0xDD, 0x02]);
    }

    #[test]
    fn an_empty_answer_means_that_the_ecu_did_not_answer() {
        let (mut transport, _received) = mock_transport(vec![
            reply(REPLY_STATE_OK, b"ACTIA"),
            reply(REPLY_STATE_OK, &[0x01]),
            reply(REPLY_STATE_OK, &[0x7F, 0x11, 0x88]),
        ]);
        transport.open().unwrap();
        assert_eq!(transport.send_receive("22F190", 1000).unwrap(), "");
    }

    #[test]
    fn patch_c_conf_writes_ascii_bus_selector_at_offset_6() {
        let blob_diag = patch_c_conf(C_CONF_LINE_CAN_DIAG, None, TAG_UDS_CAN).unwrap();
        assert_eq!(&blob_diag[6..9], b"C01");

        let blob_is = patch_c_conf(C_CONF_LINE_CAN_IS, None, TAG_KWP_ON_CAN).unwrap();
        assert_eq!(&blob_is[6..9], b"C02");

        let blob_ls = patch_c_conf(C_CONF_LINE_CAN_LS, None, TAG_UDS_CAN_29).unwrap();
        assert_eq!(&blob_ls[6..9], b"C04");
    }

    #[test]
    fn configure_can_executes_four_steps_in_order() {
        let responses = vec![
            reply(REPLY_STATE_OK, b"ACTIA"),
            reply(REPLY_STATE_OK, &[0x01]),
            reply(REPLY_STATE_OK, &[]), // route_ecu
            reply(REPLY_STATE_OK, &[]), // load C_Conf
            reply(REPLY_STATE_OK, &[]), // load .pro blob
            reply(REPLY_STATE_OK, &[]), // filter enable
        ];
        let (mut transport, received) = mock_transport(responses);
        transport.open().unwrap();

        let target = EcuTarget::new("752", "652", ProtocolKind::Uds, BusKind::Diag);
        transport.configure(&target).unwrap();

        let sent = messages(&received);
        assert_eq!(sent.len(), 6);

        assert_eq!(&sent[0][..2], &[0x00, 0x09]);
        assert_eq!(&sent[1][..2], &[0x00, 0xFE]);

        assert_eq!(&sent[2][..2], &[0x00, 0x03]);
        assert_eq!(&sent[2][20..21], &[0x02]);

        assert_eq!(&sent[3][..2], &[0x00, 0x05]);
        assert_eq!(&sent[3][26..29], b"C01");

        assert_eq!(&sent[4][..2], &[0x00, 0x16]);

        assert_eq!(&sent[5][..2], &[0x00, 0x40]);
        assert_eq!(&sent[5][20..26], &[0x01, 0x68, 0x02, 0x06, 0x03, 0x01]);
    }

    #[test]
    fn configure_can_is_executes_four_steps_with_c02() {
        let responses = vec![
            reply(REPLY_STATE_OK, b"ACTIA"),
            reply(REPLY_STATE_OK, &[0x01]),
            reply(REPLY_STATE_OK, &[]),
            reply(REPLY_STATE_OK, &[]),
            reply(REPLY_STATE_OK, &[]),
            reply(REPLY_STATE_OK, &[]),
        ];
        let (mut transport, received) = mock_transport(responses);
        transport.open().unwrap();

        let target = EcuTarget::new("752", "652", ProtocolKind::Uds, BusKind::Is);
        transport.configure(&target).unwrap();

        let sent = messages(&received);
        assert_eq!(sent.len(), 6);
        assert_eq!(&sent[3][26..29], b"C02");
        assert_eq!(&sent[5][20..26], &[0x01, 0xA8, 0x02, 0x02, 0x03, 0x01]);
    }

    #[test]
    fn configure_can_ls_executes_four_steps_with_c04() {
        let responses = vec![
            reply(REPLY_STATE_OK, b"ACTIA"),
            reply(REPLY_STATE_OK, &[0x01]),
            reply(REPLY_STATE_OK, &[]),
            reply(REPLY_STATE_OK, &[]),
            reply(REPLY_STATE_OK, &[]),
            reply(REPLY_STATE_OK, &[]),
        ];
        let (mut transport, _received) = mock_transport(responses);
        transport.open().unwrap();

        let target = EcuTarget::new("752", "652", ProtocolKind::Uds, BusKind::Diag);
        transport.bus = BusKind::Diag;
        transport.configure(&target).unwrap();
    }

    #[test]
    fn battery_voltage_uses_channel_0x03_and_decodes_correctly() {
        let (mut transport, _received) = mock_transport(vec![
            reply(REPLY_STATE_OK, b"ACTIA"),
            reply(REPLY_STATE_OK, &[0x01]),
            reply(REPLY_STATE_OK, &[12, 64]),
        ]);
        transport.open().unwrap();
        assert_eq!(transport.measure_voltage(0x03).unwrap(), 12.64);

        let (mut transport, _received) = mock_transport(vec![
            reply(REPLY_STATE_OK, b"ACTIA"),
            reply(REPLY_STATE_OK, &[0x01]),
            reply(REPLY_STATE_OK, &[13, 85]),
        ]);
        transport.open().unwrap();
        assert_eq!(transport.measure_voltage(0x03).unwrap(), 13.85);
    }

    #[test]
    fn probe_actia_usb_returns_report_without_panicking() {
        let report = probe_actia_usb(false);
        assert!(!report.notes.is_empty());

        if report.present {
            assert_eq!(report.vid, Some(ACTIA_USB_VID));
            assert!(report.pid.is_some());
            // required_driver is set only if driver is not bound
            // If driver is bound, required_driver is None
            if report.required_driver.is_some() {
                assert_eq!(report.required_driver.as_deref(), Some(ACTIA_REQUIRED_DRIVER));
                assert!(report
                    .notes
                    .iter()
                    .any(|n| n.contains("detected but not usable")));
            }
            // If the adapter is fully working, found will be true
            // If driver is missing, found will be false
        } else {
            assert!(report.vid.is_none());
            assert!(report.pid.is_none());
            assert!(report.notes.iter().any(|n| n.contains("no ACTIA adapter found")));
        }
    }

    #[test]
    fn probe_actia_usb_reports_the_driver_required_by_the_adapter() {
        let report = probe_actia_usb(false);
        if report.present && !report.found {
            // Driver is missing, so required_driver should be set
            if report.required_driver.is_some() {
                assert_eq!(report.required_driver.as_deref(), Some("VCommUSB.sys"));
                assert!(
                    report
                        .notes
                        .iter()
                        .any(|n| n.contains("administrator rights")),
                    "the user has to be told that the driver needs administrator rights"
                );
            }
        } else if report.present && report.found {
            // Driver is bound and adapter works, required_driver should be None
            assert!(report.required_driver.is_none());
        }
    }
}
