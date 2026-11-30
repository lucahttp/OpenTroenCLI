use serde::{Deserialize, Serialize};

pub const KWP2000_PSA: i32 = 1;
pub const PSA2: i32 = 2;
pub const DIAG_ON_CAN: i32 = 3;
pub const KWP2000_FIAT: i32 = 6;
pub const KWP_ON_CAN_FIAT: i32 = 7;
pub const UDS_PSA: i32 = 11;

pub const LINE_CAN_DIAG: i32 = 17;
pub const LINE_CAN_IS: i32 = 18;
pub const LINE_CAN_PSA2000: i32 = 0;
pub const LINE_CAN_FIAT_LS6: i32 = 47;
pub const LINE_CAN_FIAT_LS3: i32 = 48;

pub fn status_to_str(code: i32) -> &'static str {
    match code {
        0 => "OK",
        1 => "Operation succeeded",
        -1 => "Unknown error",
        -2 => "Invalid parameter",
        -3 => "Not connected",
        -4 => "Timeout",
        -5 => "Buffer overflow",
        -6 => "Checksum error",
        -7 => "NACK received",
        -8 => "Protocol error",
        -9 => "ECU not responding",
        -10 => "Invalid response",
        -11 => "DLL not loaded",
        -12 => "Function not found",
        -13 => "Session already open",
        -14 => "Session not open",
        -15 => "Unsupported protocol",
        _ => "Unknown status code",
    }
}

pub fn protocol_descriptor(protocol: i32) -> Result<Vec<u8>, String> {
    match protocol {
        DIAG_ON_CAN => Ok(vec![0x03, 0x10, 0xE8]),
        KWP_ON_CAN_FIAT => Ok(vec![0x07]),
        KWP2000_PSA => Ok(vec![0x01, 0x00]),
        UDS_PSA => Ok(vec![0x0B]),
        _ => Err(format!("Unsupported protocol: {}", protocol)),
    }
}

pub fn build_ecu_descriptor(
    tx_h: Option<&str>,
    rx_h: Option<&str>,
    protocol: i32,
    kwp_id: Option<&str>,
) -> Result<Vec<u8>, String> {
    match protocol {
        DIAG_ON_CAN => {
            let rx = rx_h.ok_or("RX_H required for DIAG_ON_CAN")?;
            let tx = tx_h.ok_or("TX_H required for DIAG_ON_CAN")?;
            let mut desc = Vec::with_capacity(4);
            for ch in rx.chars() {
                desc.push(ch as u8);
            }
            for ch in tx.chars() {
                desc.push(ch as u8);
            }
            if desc.len() != 4 {
                return Err("RX_H + TX_H must be exactly 4 chars total".into());
            }
            Ok(desc)
        }
        KWP_ON_CAN_FIAT => {
            let rx = rx_h.ok_or("RX_H required for KWP_ON_CAN_FIAT")?;
            let tx = tx_h.ok_or("TX_H required for KWP_ON_CAN_FIAT")?;
            let kwp = kwp_id.ok_or("KWP_ID required for KWP_ON_CAN_FIAT")?;
            let mut desc = Vec::new();
            for ch in rx.chars() {
                desc.push(ch as u8);
            }
            for ch in tx.chars() {
                desc.push(ch as u8);
            }
            for ch in kwp.chars() {
                desc.push(ch as u8);
            }
            desc.push(0x00);
            Ok(desc)
        }
        PSA2 | KWP2000_PSA => {
            let kwp = kwp_id.ok_or("KWP_ID required for PSA2/KWP2000_PSA")?;
            if kwp.len() != 1 {
                return Err("KWP_ID must be exactly 1 char for PSA2/KWP2000_PSA".into());
            }
            Ok(vec![kwp.as_bytes()[0]])
        }
        _ => Err(format!("Unsupported protocol for ECU descriptor: {}", protocol)),
    }
}

pub fn normalize_bus_and_protocol(bus: &str, protocol: &str) -> (String, String) {
    let bus_map = [
        ("0", "0"),
        ("1", "1"),
        ("2", "2"),
        ("3", "3"),
        ("4", "4"),
    ];
    let proto_map = [
        ("0", "0"),
        ("1", "1"),
        ("2", "2"),
        ("3", "3"),
        ("4", "4"),
    ];
    let bus = bus_map
        .iter()
        .find(|(k, _)| *k == bus)
        .map(|(_, v)| v.to_string())
        .unwrap_or_else(|| bus.to_string());
    let protocol = proto_map
        .iter()
        .find(|(k, _)| *k == protocol)
        .map(|(_, v)| v.to_string())
        .unwrap_or_else(|| protocol.to_string());
    (bus, protocol)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BridgeCommand {
    pub command: String,
    pub params: serde_json::Value,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BridgeResponse {
    pub command: String,
    pub data: serde_json::Value,
}