use crate::elm327_parse::{
    compute_can_filter_mask, detect_elm_error, parse_flow_control_hex, parse_monitor_can_line,
    parse_native_response, parse_voltage,
};
use crate::error::{Result, TransportError};
use crate::traits::{AdapterInfo, CanFrame, EcuTarget, ProtocolKind, Transport, TransportKind};
use serialport::SerialPort;
use std::io::{Read, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IsotpMode {
    Native,
    Raw,
}

pub struct Elm327Transport {
    port_name: String,
    baud: u32,
    isotp_mode: IsotpMode,
    timeout_ms: u64,
    port: Option<Box<dyn SerialPort>>,
    original_isotp_mode: IsotpMode,
    configured: bool,
    firmware_version: Option<String>,
}

impl Elm327Transport {
    pub fn new(port_name: String, baud: u32, isotp_mode: Option<&str>, timeout_ms: u64) -> Self {
        let mode = match isotp_mode.map(|m| m.trim().to_ascii_lowercase()) {
            Some(ref m) if m == "raw" => IsotpMode::Raw,
            _ => IsotpMode::Native,
        };
        Self {
            port_name,
            baud,
            isotp_mode: mode,
            timeout_ms,
            port: None,
            original_isotp_mode: mode,
            configured: false,
            firmware_version: None,
        }
    }

    pub fn isotp_mode(&self) -> IsotpMode {
        self.isotp_mode
    }

    fn write_line(&mut self, s: &str) -> Result<()> {
        if let Some(port) = &mut self.port {
            port.write_all(s.as_bytes())
                .map_err(|e| TransportError::Io(e.to_string()))?;
            port.write_all(b"\r").map_err(|e| TransportError::Io(e.to_string()))?;
            port.flush().map_err(|e| TransportError::Io(e.to_string()))?;
            Ok(())
        } else {
            Err(TransportError::NotOpen)
        }
    }

    fn read_until_prompt(&mut self, timeout_ms: u64) -> Result<String> {
        let mut buf = Vec::new();
        let mut temp = [0u8; 1];
        let deadline = Instant::now() + Duration::from_millis(timeout_ms);
        let port = self.port.as_mut().ok_or(TransportError::NotOpen)?;

        loop {
            if Instant::now() >= deadline {
                return Err(TransportError::Timeout);
            }
            match port.read(&mut temp) {
                Ok(0) => std::thread::sleep(Duration::from_millis(1)),
                Ok(_) => {
                    buf.push(temp[0]);
                    if buf.len() >= 2 && &buf[buf.len() - 2..] == b"> " {
                        break;
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::TimedOut => {}
                Err(e) => return Err(TransportError::from(e)),
            }
        }
        Ok(String::from_utf8_lossy(&buf).trim().to_string())
    }

    fn send_at(&mut self, cmd: &str, timeout_ms: u64) -> Result<String> {
        self.write_line(cmd)?;
        self.read_until_prompt(timeout_ms)
    }

    fn try_native_init(&mut self) -> Result<()> {
        self.send_at("AT CAF1", self.timeout_ms)?;
        self.send_at("AT SP 6", self.timeout_ms)?;
        self.send_at("AT AT1", self.timeout_ms)?;
        self.send_at("AT ST 40", self.timeout_ms)?;
        Ok(())
    }

    fn fallback_raw_init(&mut self) -> Result<()> {
        self.send_at("AT CAF0", self.timeout_ms)?;
        self.send_at("AT CFC0", self.timeout_ms)?;
        self.send_at("AT SP 6", self.timeout_ms)?;
        self.send_at("AT AT0", self.timeout_ms)?;
        self.send_at("AT ST 30", self.timeout_ms)?;
        Ok(())
    }
}

impl Transport for Elm327Transport {
    fn open(&mut self) -> Result<()> {
        let port = serialport::new(&self.port_name, self.baud)
            .timeout(Duration::from_millis(self.timeout_ms))
            .open()
            .map_err(|e| TransportError::Serial(e.to_string()))?;
        self.port = Some(port);

        let version = self.send_at("ATZ", self.timeout_ms)?;
        self.send_at("ATE0", self.timeout_ms)?;
        self.send_at("ATL0", self.timeout_ms)?;
        self.send_at("ATS0", self.timeout_ms)?;
        self.send_at("ATH0", self.timeout_ms)?;
        self.firmware_version = Some(version.trim().to_string());

        if self.isotp_mode == IsotpMode::Native {
            if self.try_native_init().is_err() {
                self.fallback_raw_init()?;
                self.isotp_mode = IsotpMode::Raw;
            }
        } else {
            self.fallback_raw_init()?;
        }
        self.original_isotp_mode = self.isotp_mode;
        Ok(())
    }

    fn close(&mut self) -> Result<()> {
        if let Some(mut port) = self.port.take() {
            let _ = port.write_all(b"ATZ\r");
            let _ = port.flush();
        }
        self.configured = false;
        Ok(())
    }

    fn is_open(&self) -> bool {
        self.port.is_some()
    }

    fn configure(&mut self, target: &EcuTarget) -> Result<()> {
        let sp = if matches!(target.protocol, ProtocolKind::Psa2000) { "B" } else { "6" };
        self.send_at(&format!("AT SP {sp}"), self.timeout_ms)?;
        self.send_at(&format!("AT SH {}", target.tx_id), self.timeout_ms)?;
        self.send_at(&format!("AT CRA {}", target.rx_id), self.timeout_ms)?;
        self.send_at(&format!("AT CF {}", target.rx_id), self.timeout_ms)?;
        self.send_at("AT CM 7FF", self.timeout_ms)?;

        if self.isotp_mode == IsotpMode::Native {
            let result: Result<()> = (|| {
                self.send_at(&format!("AT FC SH {}", target.tx_id), self.timeout_ms)?;
                self.send_at("AT FC SD 300000", self.timeout_ms)?;
                self.send_at("AT FC SM 1", self.timeout_ms)?;
                self.send_at("AT CFC1", self.timeout_ms)?;
                Ok(())
            })();
            if result.is_err() {
                self.fallback_raw_init()?;
                self.isotp_mode = IsotpMode::Raw;
            }
        }
        self.configured = true;
        Ok(())
    }

    fn supports_zone_write_recovery(&self) -> bool {
        true
    }

    fn read_analog_voltage(&mut self, _ch: u8) -> Result<Option<f32>> {
        let resp = self.send_at("ATRV", self.timeout_ms)?;
        Ok(parse_voltage(&resp))
    }

    fn send_receive(&mut self, cmd_hex: &str, timeout_ms: u64) -> Result<String> {
        let cmd = cmd_hex.trim();
        if cmd == "V"
            || cmd == "R"
            || cmd.starts_with(">TX:RX")
            || cmd.starts_with('L')
            || cmd.starts_with('K')
            || cmd == "S"
        {
            return self.send_at(cmd, timeout_ms);
        }

        let mut was_native = false;
        if self.isotp_mode == IsotpMode::Native && cmd.len() / 2 <= 7 {
            let resp = self.send_at(cmd, timeout_ms)?;
            if let Some(err) = detect_elm_error(&resp) {
                return Err(TransportError::Elm327(err));
            }
            return Ok(parse_native_response(&resp));
        }

        if self.isotp_mode == IsotpMode::Native {
            self.fallback_raw_init()?;
            self.isotp_mode = IsotpMode::Raw;
            was_native = true;
        }

        let data: Vec<u8> = (0..cmd.len())
            .step_by(2)
            .filter_map(|i| u8::from_str_radix(cmd.get(i..i + 2)?, 16).ok())
            .collect();

        let result = if data.len() <= 7 {
            let mut frame = Vec::with_capacity(8);
            frame.push(data.len() as u8);
            frame.extend(&data);
            while frame.len() < 8 {
                frame.push(0);
            }
            let hex = frame.iter().map(|b| format!("{b:02X}")).collect::<String>();
            let resp = self.send_at(&hex, timeout_ms)?;
            if let Some(err) = detect_elm_error(&resp) {
                return Err(TransportError::Elm327(err));
            }
            parse_native_response(&resp)
        } else {
            let len = data.len();
            let first = format!("1{:03X}", len);
            self.write_line(&first)?;
            let fc = self.read_until_prompt(timeout_ms)?;
            let (_bs, stmin_us) =
                parse_flow_control_hex(&fc).map_err(TransportError::Elm327)?;

            let mut seq: u8 = 1;
            for chunk in data.chunks(7) {
                let mut cf = Vec::with_capacity(8);
                cf.push(0x20 | seq);
                cf.extend(chunk);
                while cf.len() < 8 {
                    cf.push(0);
                }
                let hex = cf.iter().map(|b| format!("{b:02X}")).collect::<String>();
                self.write_line(&hex)?;
                if stmin_us > 0 {
                    std::thread::sleep(Duration::from_micros(stmin_us));
                }
                seq = seq.wrapping_add(1);
            }

            let resp = loop {
                let line = self.read_until_prompt(timeout_ms)?;
                if line.starts_with('>') || line.is_empty() {
                    continue;
                }
                break line;
            };
            if let Some(err) = detect_elm_error(&resp) {
                return Err(TransportError::Elm327(err));
            }
            parse_native_response(&resp)
        };

        if was_native {
            self.try_native_init()?;
            self.isotp_mode = IsotpMode::Native;
        }
        Ok(result)
    }

    fn sniff_frames(
        &mut self,
        filter_ids: &[u16],
        duration_ms: u64,
        cancel: &AtomicBool,
        on_frame: &mut dyn FnMut(CanFrame),
    ) -> Result<usize> {
        self.send_at("ATZ", self.timeout_ms)?;
        self.send_at("ATD", self.timeout_ms)?;
        self.send_at("ATE0", self.timeout_ms)?;
        self.send_at("AT CFC1", self.timeout_ms)?;
        self.send_at("ATH1", self.timeout_ms)?;
        self.send_at("AT SP 6", self.timeout_ms)?;
        self.send_at("AT D1", self.timeout_ms)?;
        self.send_at("ATH1", self.timeout_ms)?;
        self.send_at("AT AL", self.timeout_ms)?;
        self.send_at("AT CAF0", self.timeout_ms)?;

        let (flt, mask) = compute_can_filter_mask(filter_ids);
        self.send_at(&format!("AT CF{flt:03X}"), self.timeout_ms)?;
        self.send_at(&format!("AT CM{mask:03X}"), self.timeout_ms)?;
        self.send_at("AT MA", self.timeout_ms)?;

        let mut count = 0usize;
        let start = Instant::now();
        let deadline = start + Duration::from_millis(duration_ms);
        let mut buf = String::new();

        while !cancel.load(Ordering::Relaxed) && Instant::now() < deadline {
            let mut temp = [0u8; 1];
            if let Some(port) = &mut self.port {
                match port.read(&mut temp) {
                    Ok(0) => std::thread::sleep(Duration::from_millis(1)),
                    Ok(_) => {
                        let c = temp[0] as char;
                        if c == '\r' || c == '\n' {
                            if !buf.trim().is_empty() {
                                if let Some((can_id, payload)) = parse_monitor_can_line(&buf) {
                                    let wanted = filter_ids.is_empty()
                                        || filter_ids.contains(&(can_id as u16));
                                    if wanted {
                                        on_frame(CanFrame {
                                            can_id,
                                            payload,
                                            timestamp_ms: start.elapsed().as_secs_f64() * 1000.0,
                                        });
                                        count += 1;
                                    }
                                }
                            }
                            buf.clear();
                        } else {
                            buf.push(c);
                        }
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::TimedOut => {}
                    Err(e) => return Err(TransportError::from(e)),
                }
            }
        }

        self.write_line(" ")?;
        Ok(count)
    }

    fn adapter_info(&self) -> AdapterInfo {
        AdapterInfo {
            name: format!("ELM327 ({})", self.port_name),
            kind: TransportKind::Elm327,
            connected: self.port.is_some(),
            configured: self.configured,
            firmware: Some(format!("{:?}", self.original_isotp_mode)),
            api_version: None,
            features: vec!["ISO-TP".to_string(), "UDS".to_string(), "K-Line".to_string()],
        }
    }

    fn default_timeout(&self) -> u64 {
        self.timeout_ms
    }
}
