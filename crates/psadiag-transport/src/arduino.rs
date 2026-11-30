use crate::error::{Result, TransportError};
use crate::traits::{AdapterInfo, EcuTarget, Transport, TransportKind};
use serialport::SerialPort;
use std::io::{BufRead, BufReader, Write};
use std::time::Duration;

pub struct ArduinoSerialTransport {
    port_name: String,
    baud: u32,
    timeout_ms: u64,
    port: Option<Box<dyn SerialPort>>,
    firmware_version: Option<String>,
    configured: bool,
}

impl ArduinoSerialTransport {
    pub fn new(port_name: String, baud: u32, timeout_ms: u64) -> Self {
        Self {
            port_name,
            baud,
            timeout_ms,
            port: None,
            firmware_version: None,
            configured: false,
        }
    }

    pub fn port_name(&self) -> &str {
        &self.port_name
    }

    fn send_cmd(port: &mut Box<dyn SerialPort>, reader: &mut BufReader<Box<dyn SerialPort>>, cmd: &str) -> Result<String> {
        port.write_all(format!("{cmd}\n").as_bytes())
            .map_err(|e| TransportError::Io(e.to_string()))?;
        port.flush().map_err(|e| TransportError::Io(e.to_string()))?;
        let mut line = String::new();
        reader
            .read_line(&mut line)
            .map_err(|e| TransportError::Io(e.to_string()))?;
        Ok(line.trim_end_matches(&['\r', '\n'][..]).to_string())
    }
}

impl Transport for ArduinoSerialTransport {
    fn open(&mut self) -> Result<()> {
        let port = serialport::new(&self.port_name, self.baud)
            .timeout(Duration::from_millis(self.timeout_ms))
            .open()
            .map_err(|e| TransportError::Io(e.to_string()))?;
        std::thread::sleep(Duration::from_millis(1500));
        let mut reader = BufReader::new(port.try_clone().map_err(|e| TransportError::Io(e.to_string()))?);
        let mut buf = String::new();
        let _ = reader.read_line(&mut buf);
        self.firmware_version = Some(buf.trim_end_matches(&['\r', '\n'][..]).to_string());
        self.port = Some(port);
        Ok(())
    }

    fn close(&mut self) -> Result<()> {
        self.port = None;
        self.configured = false;
        Ok(())
    }

    fn is_open(&self) -> bool {
        self.port.is_some()
    }

    fn configure(&mut self, target: &EcuTarget) -> Result<()> {
        let port = self.port.as_mut().ok_or(TransportError::NotOpen)?;
        let mut reader = BufReader::new(port.try_clone().map_err(|e| TransportError::Io(e.to_string()))?);

        let version = Self::send_cmd(port, &mut reader, "V")?;
        if !version.is_empty() {
            self.firmware_version = Some(version);
        }
        let _ = Self::send_cmd(port, &mut reader, "R")?;
        let resp = Self::send_cmd(port, &mut reader, &format!(">{}:{}", target.tx_id, target.rx_id))?;
        if resp.trim() != "OK" {
            return Err(TransportError::InvalidConfig(format!(
                "Arduino bridge rejected >{}:{}: {resp}",
                target.tx_id, target.rx_id
            )));
        }
        if let Some(lin) = target.lin_id.clone() {
            let resp = Self::send_cmd(port, &mut reader, &format!("L{lin}"))?;
            if resp.trim() != "OK" {
                return Err(TransportError::InvalidConfig(format!(
                    "LIN configuration failed: {resp}"
                )));
            }
        }
        self.configured = true;
        Ok(())
    }

    fn send_receive(&mut self, cmd_hex: &str, timeout_ms: u64) -> Result<String> {
        let port = self.port.as_mut().ok_or(TransportError::NotOpen)?;
        port.set_timeout(Duration::from_millis(timeout_ms))
            .map_err(|e| TransportError::Io(e.to_string()))?;
        let mut reader = BufReader::new(port.try_clone().map_err(|e| TransportError::Io(e.to_string()))?);

        let line = Self::send_cmd(port, &mut reader, cmd_hex)?;
        let line = line.trim();

        if line == "Timeout" || line.is_empty() {
            return Err(TransportError::Timeout);
        }
        Ok(line.to_string())
    }

    fn read_next(&mut self, timeout_ms: u64) -> Result<String> {
        let port = self.port.as_mut().ok_or(TransportError::NotOpen)?;
        port.set_timeout(Duration::from_millis(timeout_ms))
            .map_err(|e| TransportError::Io(e.to_string()))?;
        let mut reader = BufReader::new(port.try_clone().map_err(|e| TransportError::Io(e.to_string()))?);

        let mut line = String::new();
        reader
            .read_line(&mut line)
            .map_err(|e| TransportError::Io(e.to_string()))?;
        let line = line.trim_end_matches(&['\r', '\n'][..]);

        if line == "Timeout" || line.is_empty() {
            return Err(TransportError::Timeout);
        }
        Ok(line.to_string())
    }

    fn uses_select_line(&self) -> bool {
        true
    }

    fn adapter_info(&self) -> AdapterInfo {
        AdapterInfo {
            name: format!("Arduino PSA Diag ({})", self.port_name),
            kind: TransportKind::Serial,
            connected: self.port.is_some(),
            configured: self.configured,
            firmware: self.firmware_version.clone(),
            api_version: None,
            features: vec!["K-Line".to_string(), "LIN".to_string(), "UDS".to_string()],
        }
    }

    fn default_timeout(&self) -> u64 {
        self.timeout_ms
    }
}
