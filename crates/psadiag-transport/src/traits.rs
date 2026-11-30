use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransportKind {
    Sim,
    Vci,
    Serial,
    Elm327,
    Slcan,
    WebSocket,
    ActiaUsb,
}

impl FromStr for TransportKind {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "sim" | "simulator" => Ok(TransportKind::Sim),
            "vci" | "lexia" | "actia" => Ok(TransportKind::Vci),
            "serial" | "arduino" => Ok(TransportKind::Serial),
            "elm327" | "elm" | "bluetooth" | "bt" => Ok(TransportKind::Elm327),
            "slcan" | "lawicel" => Ok(TransportKind::Slcan),
            "ws" | "websocket" => Ok(TransportKind::WebSocket),
            "actia-usb" | "actia_usb" | "lexia-usb" | "lexia_usb" | "usb" => Ok(TransportKind::ActiaUsb),
            _ => Err(format!("unknown transport kind: {s}")),
        }
    }
}

impl fmt::Display for TransportKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl TransportKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            TransportKind::Sim => "sim",
            TransportKind::Vci => "vci",
            TransportKind::Serial => "serial",
            TransportKind::Elm327 => "elm327",
            TransportKind::Slcan => "slcan",
            TransportKind::WebSocket => "websocket",
            TransportKind::ActiaUsb => "actia_usb",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProtocolKind {
    Uds,
    KwpIs,
    KwpHab,
    Psa2000,
    FiatKwp,
}

impl FromStr for ProtocolKind {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "uds" => Ok(ProtocolKind::Uds),
            "kwp_is" | "kwp-is" => Ok(ProtocolKind::KwpIs),
            "kwp_hab" | "kwp-hab" => Ok(ProtocolKind::KwpHab),
            "psa2000" | "kwp2000" => Ok(ProtocolKind::Psa2000),
            "fiat_kwp" | "fiat-kwp" => Ok(ProtocolKind::FiatKwp),
            _ => Err(format!("unknown protocol kind: {s}")),
        }
    }
}

impl ProtocolKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            ProtocolKind::Uds => "uds",
            ProtocolKind::KwpIs => "kwp_is",
            ProtocolKind::KwpHab => "kwp_hab",
            ProtocolKind::Psa2000 => "psa2000",
            ProtocolKind::FiatKwp => "fiat_kwp",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum BusKind {
    Diag,
    Is,
    KLine,
    Auto,
}

impl FromStr for BusKind {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.to_lowercase().as_str() {
            "diag" => Ok(BusKind::Diag),
            "is" | "i/s" => Ok(BusKind::Is),
            "kline" | "k-line" => Ok(BusKind::KLine),
            "auto" => Ok(BusKind::Auto),
            _ => Err(format!("unknown bus kind: {s}")),
        }
    }
}

impl BusKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            BusKind::Diag => "DIAG",
            BusKind::Is => "IS",
            BusKind::KLine => "KLINE",
            BusKind::Auto => "AUTO",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EcuTarget {
    pub tx_id: String,
    pub rx_id: String,
    pub protocol: ProtocolKind,
    pub bus: BusKind,
    pub lin_id: Option<String>,
    pub target: Option<String>,
    pub dialog_type: Option<String>,
}

impl EcuTarget {
    pub fn new(tx: impl Into<String>, rx: impl Into<String>, protocol: ProtocolKind, bus: BusKind) -> Self {
        Self {
            tx_id: tx.into(),
            rx_id: rx.into(),
            protocol,
            bus,
            lin_id: None,
            target: None,
            dialog_type: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransportConfig {
    pub kind: TransportKind,
    pub port: Option<String>,
    pub baud: u32,
    pub url: Option<String>,
    pub awroot: Option<String>,
    pub vci_dll: Option<String>,
    pub vci_bridge_bin: Option<String>,
    pub assets_dir: Option<String>,
    pub isotp_mode: Option<String>,
    pub timeout_ms: u64,
}

impl Default for TransportConfig {
    fn default() -> Self {
        Self {
            kind: TransportKind::Sim,
            port: None,
            baud: 115200,
            url: None,
            awroot: None,
            vci_dll: None,
            vci_bridge_bin: None,
            assets_dir: None,
            isotp_mode: None,
            timeout_ms: 3000,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdapterInfo {
    pub name: String,
    pub kind: TransportKind,
    pub connected: bool,
    pub configured: bool,
    pub firmware: Option<String>,
    pub api_version: Option<String>,
    pub features: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DetectedDevice {
    pub name: String,
    pub port: String,
    pub kind_hint: TransportKind,
    pub description: String,
    pub vid: Option<u16>,
    pub pid: Option<u16>,
    pub available: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CanFrame {
    pub can_id: u32,
    pub payload: Vec<u8>,
    pub timestamp_ms: f64,
}

pub trait Transport: Send {
    fn open(&mut self) -> crate::error::Result<()>;
    fn close(&mut self) -> crate::error::Result<()>;
    fn is_open(&self) -> bool;
    fn configure(&mut self, target: &EcuTarget) -> crate::error::Result<()>;
    fn send_receive(&mut self, cmd_hex: &str, timeout_ms: u64) -> crate::error::Result<String>;
    fn read_next(&mut self, _timeout_ms: u64) -> crate::error::Result<String> {
        Ok(String::new())
    }
    fn send_receive_multiple(
        &mut self,
        cmd_hex: &str,
        _responses: usize,
        timeout_ms: u64,
    ) -> crate::error::Result<String> {
        self.send_receive(cmd_hex, timeout_ms)
    }
    fn perform_init(&mut self) -> crate::error::Result<bool> {
        Ok(true)
    }
    fn read_analog_voltage(&mut self, _channel: u8) -> crate::error::Result<Option<f32>> {
        Ok(None)
    }
    fn uses_select_line(&self) -> bool {
        false
    }
    fn supports_zone_write_recovery(&self) -> bool {
        false
    }
    fn adapter_info(&self) -> AdapterInfo;
    fn default_timeout(&self) -> u64 {
        3000
    }
    fn sniff_frames(
        &mut self,
        _filter_ids: &[u16],
        _duration_ms: u64,
        _cancel: &std::sync::atomic::AtomicBool,
        _on_frame: &mut dyn FnMut(CanFrame),
    ) -> crate::error::Result<usize> {
        Err(crate::error::TransportError::Unsupported(
            "passive CAN sniffing not supported by this transport".into(),
        ))
    }
}