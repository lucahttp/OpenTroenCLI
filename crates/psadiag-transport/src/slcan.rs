use crate::error::{Result, TransportError};
use crate::traits::{AdapterInfo, CanFrame, EcuTarget, Transport, TransportKind};
use psadiag_proto::hexutil::{bytes_to_hex, hex_to_bytes};
use psadiag_proto::isotp::{
    encode_consecutive_frame, encode_first_frame, encode_flow_control, encode_single_frame,
    decode_frame, FlowControl, FrameType, Reassembler, SINGLE_FRAME_MAX,
};
use serialport::SerialPort;
use std::io::{BufRead, BufReader, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub struct SlcanTransport {
    port_name: String,
    baud: u32,
    timeout_ms: u64,
    port: Option<Box<dyn SerialPort>>,
    tx_id: Option<u16>,
    rx_id: Option<u16>,
}

impl SlcanTransport {
    pub fn new(port_name: String, baud: u32, timeout_ms: u64) -> Self {
        Self {
            port_name,
            baud,
            timeout_ms,
            port: None,
            tx_id: None,
            rx_id: None,
        }
    }

    pub fn port_name(&self) -> &str {
        &self.port_name
    }

    fn send_cmd(&mut self, cmd: &str) -> Result<String> {
        let port = self.port.as_mut().ok_or(TransportError::NotOpen)?;
        let mut reader = BufReader::new(port.try_clone().map_err(|e| TransportError::Io(e.to_string()))?);
        port.write_all(format!("{cmd}\r").as_bytes())
            .map_err(|e| TransportError::Io(e.to_string()))?;
        port.flush().map_err(|e| TransportError::Io(e.to_string()))?;
        let mut line = String::new();
        reader
            .read_line(&mut line)
            .map_err(|e| TransportError::Io(e.to_string()))?;
        Ok(line.trim_end_matches(&['\r', '\n'][..]).to_string())
    }

    fn send_can_frame(&mut self, can_id: u16, data: &[u8]) -> Result<()> {
        let port = self.port.as_mut().ok_or(TransportError::NotOpen)?;
        let dlc = data.len().min(8) as u8;
        let mut frame = format!("t{can_id:03X}{dlc:X}");
        for byte in &data[..dlc as usize] {
            frame.push_str(&format!("{byte:02X}"));
        }
        frame.push('\r');
        port.write_all(frame.as_bytes())
            .map_err(|e| TransportError::Io(e.to_string()))?;
        port.flush().map_err(|e| TransportError::Io(e.to_string()))?;
        Ok(())
    }

    fn read_can_frame(&mut self, timeout_ms: u64) -> Result<(u16, Vec<u8>)> {
        let port = self.port.as_mut().ok_or(TransportError::NotOpen)?;
        port.set_timeout(Duration::from_millis(timeout_ms))
            .map_err(|e| TransportError::Io(e.to_string()))?;
        let mut reader = BufReader::new(port.try_clone().map_err(|e| TransportError::Io(e.to_string()))?);

        let mut line = String::new();
        reader
            .read_line(&mut line)
            .map_err(|e| TransportError::Io(e.to_string()))?;
        let line = line.trim_end_matches(&['\r', '\n'][..]);

        if line.is_empty() {
            return Err(TransportError::Timeout);
        }

        if line.starts_with('t') && line.len() >= 5 {
            let can_id = u16::from_str_radix(&line[1..4], 16)
                .map_err(|_| TransportError::Protocol("Invalid CAN ID".into()))?;
            let dlc = usize::from_str_radix(&line[4..5], 16)
                .map_err(|_| TransportError::Protocol("Invalid DLC".into()))?;
            let data_hex = &line[5..5 + dlc * 2];
            let data = hex_to_bytes(data_hex)
                .map_err(|_| TransportError::Protocol("Invalid data hex".into()))?;
            Ok((can_id, data))
        } else {
            Err(TransportError::Protocol(format!(
                "Unexpected SLCAN line: {line}"
            )))
        }
    }
}

impl Transport for SlcanTransport {
    fn open(&mut self) -> Result<()> {
        let port = serialport::new(&self.port_name, self.baud)
            .timeout(Duration::from_millis(self.timeout_ms))
            .open()
            .map_err(|e| TransportError::Slcan(e.to_string()))?;
        self.port = Some(port);
        self.send_cmd("C")?;
        self.send_cmd("S6")?;
        self.send_cmd("O")?;
        Ok(())
    }

    fn close(&mut self) -> Result<()> {
        if self.port.is_some() {
            let _ = self.send_cmd("C");
        }
        self.port = None;
        self.tx_id = None;
        self.rx_id = None;
        Ok(())
    }

    fn is_open(&self) -> bool {
        self.port.is_some()
    }

    fn configure(&mut self, target: &EcuTarget) -> Result<()> {
        self.tx_id = Some(
            u16::from_str_radix(target.tx_id.trim(), 16)
                .map_err(|_| TransportError::InvalidConfig("Invalid tx_id".into()))?,
        );
        self.rx_id = Some(
            u16::from_str_radix(target.rx_id.trim(), 16)
                .map_err(|_| TransportError::InvalidConfig("Invalid rx_id".into()))?,
        );
        Ok(())
    }

    fn send_receive(&mut self, cmd_hex: &str, timeout_ms: u64) -> Result<String> {
        let cmd = cmd_hex.trim();
        if cmd.starts_with('>')
            || cmd.starts_with('K')
            || cmd.starts_with('S')
            || cmd.starts_with('R')
            || cmd.starts_with('V')
            || cmd.starts_with('L')
        {
            if cmd == "V" {
                return Ok("SLCAN".to_string());
            }
            return Ok("OK".to_string());
        }

        let tx_id = self.tx_id.ok_or(TransportError::NotConfigured)?;
        let rx_id = self.rx_id.ok_or(TransportError::NotConfigured)?;

        let payload =
            hex_to_bytes(cmd).map_err(|e| TransportError::Protocol(e.to_string()))?;

        if payload.len() <= SINGLE_FRAME_MAX {
            let frame = encode_single_frame(&payload)
                .map_err(|e| TransportError::Protocol(e.to_string()))?;
            self.send_can_frame(tx_id, &frame)?;
        } else {
            let first_frame = encode_first_frame(&payload)
                .map_err(|e| TransportError::Protocol(e.to_string()))?;
            self.send_can_frame(tx_id, &first_frame)?;

            let deadline = Instant::now() + Duration::from_millis(timeout_ms);
            let mut flow_control: Option<FlowControl> = None;
            while Instant::now() < deadline && flow_control.is_none() {
                if let Ok((id, data)) = self.read_can_frame(100) {
                    if id == rx_id {
                        flow_control = FlowControl::from_bytes(&data);
                    }
                }
            }
            let fc = flow_control.ok_or(TransportError::Timeout)?;

            let mut seq: u8 = 1;
            let mut offset = SINGLE_FRAME_MAX;
            while offset < payload.len() {
                let chunk_len = (payload.len() - offset).min(7);
                let consecutive = encode_consecutive_frame(&payload[offset..offset + chunk_len], seq)
                    .map_err(|e| TransportError::Protocol(e.to_string()))?;
                self.send_can_frame(tx_id, &consecutive)?;
                seq = (seq + 1) & 0x0F;
                offset += chunk_len;

                if fc.bs > 0 && seq % fc.bs == 1 && offset < payload.len() {
                    let wait_deadline = Instant::now() + Duration::from_millis(timeout_ms);
                    let mut acknowledged = false;
                    while Instant::now() < wait_deadline {
                        if let Ok((id, data)) = self.read_can_frame(100) {
                            if id == rx_id && FlowControl::from_bytes(&data).is_some() {
                                acknowledged = true;
                                break;
                            }
                        }
                    }
                    if !acknowledged {
                        return Err(TransportError::Timeout);
                    }
                }

                if fc.stmin > 0 {
                    std::thread::sleep(Duration::from_millis(fc.stmin as u64));
                }
            }
        }

        let mut reassembler = Reassembler::new();
        let deadline = Instant::now() + Duration::from_millis(timeout_ms);

        while Instant::now() < deadline {
            let remaining = deadline
                .saturating_duration_since(Instant::now())
                .as_millis() as u64;
            let Ok((id, data)) = self.read_can_frame(remaining.min(100)) else {
                continue;
            };
            if id != rx_id {
                continue;
            }
            let frame_type = match decode_frame(&data) {
                Ok((frame_type, _)) => frame_type,
                Err(_) => continue,
            };
            match frame_type {
                FrameType::Single => {
                    reassembler.reset();
                    let payload = reassembler
                        .feed(&data)
                        .map_err(|e| TransportError::Protocol(e.to_string()))?;
                    if let Some(payload) = payload {
                        return Ok(bytes_to_hex(&payload).to_uppercase());
                    }
                }
                FrameType::First => {
                    reassembler.reset();
                    let _ = reassembler
                        .feed(&data)
                        .map_err(|e| TransportError::Protocol(e.to_string()))?;
                    let flow_control = encode_flow_control(FlowControl {
                        fs: 0,
                        bs: 0,
                        stmin: 0,
                    });
                    self.send_can_frame(tx_id, &flow_control)?;
                }
                FrameType::Consecutive => {
                    let payload = reassembler
                        .feed(&data)
                        .map_err(|e| TransportError::Protocol(e.to_string()))?;
                    if let Some(payload) = payload {
                        return Ok(bytes_to_hex(&payload).to_uppercase());
                    }
                }
                FrameType::FlowControl => {}
            }
        }

        Err(TransportError::Timeout)
    }

    fn read_next(&mut self, timeout_ms: u64) -> Result<String> {
        let (_id, data) = self.read_can_frame(timeout_ms)?;
        match decode_frame(&data) {
            Ok((FrameType::Single, payload)) => Ok(bytes_to_hex(payload).to_uppercase()),
            Ok((FrameType::First, payload)) => Ok(bytes_to_hex(payload).to_uppercase()),
            _ => Err(TransportError::Timeout),
        }
    }

    fn uses_select_line(&self) -> bool {
        false
    }

    fn supports_zone_write_recovery(&self) -> bool {
        true
    }

    fn adapter_info(&self) -> AdapterInfo {
        AdapterInfo {
            name: format!("SLCAN/LAWICEL ({})", self.port_name),
            kind: TransportKind::Slcan,
            connected: self.port.is_some(),
            configured: self.tx_id.is_some(),
            firmware: None,
            api_version: None,
            features: vec!["CAN".to_string(), "ISO-TP".to_string(), "UDS".to_string()],
        }
    }

    fn default_timeout(&self) -> u64 {
        self.timeout_ms
    }

    fn sniff_frames(
        &mut self,
        filter_ids: &[u16],
        duration_ms: u64,
        cancel: &AtomicBool,
        on_frame: &mut dyn FnMut(CanFrame),
    ) -> Result<usize> {
        let start = Instant::now();
        let deadline = start + Duration::from_millis(duration_ms);
        let mut count = 0usize;

        while Instant::now() < deadline && !cancel.load(Ordering::Relaxed) {
            let remaining = deadline
                .saturating_duration_since(Instant::now())
                .as_millis() as u64;
            let Ok((id, data)) = self.read_can_frame(remaining.min(100)) else {
                continue;
            };
            if filter_ids.is_empty() || filter_ids.contains(&id) {
                on_frame(CanFrame {
                    can_id: u32::from(id),
                    payload: data,
                    timestamp_ms: start.elapsed().as_secs_f64() * 1000.0,
                });
                count += 1;
            }
        }

        Ok(count)
    }
}
