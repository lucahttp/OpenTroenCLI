use crate::error::{CoreError, Result};
use psadiag_proto::nrc::nrc_from_code;
use psadiag_proto::seedkey::compute_response;
use psadiag_transport::{EcuTarget, ProtocolKind, Transport};
use std::thread::sleep;
use std::time::{Duration, Instant};

pub struct DiagSession<'a> {
    pub transport: &'a mut dyn Transport,
    pub timeout_ms: u64,
}

impl<'a> DiagSession<'a> {
    pub fn new(transport: &'a mut dyn Transport, timeout_ms: u64) -> Self {
        Self { transport, timeout_ms }
    }

    pub fn select_ecu(&mut self, target: &EcuTarget) -> Result<()> {
        self.transport.configure(target)?;
        if self.transport.uses_select_line() {
            let cmd = format!(">{}:{}", target.tx_id, target.rx_id);
            let resp = self.transport.send_receive(&cmd, self.timeout_ms)?;
            if !resp.trim().to_ascii_uppercase().contains("OK") {
                return Err(CoreError::Internal(format!("ECU select failed: {}", resp.trim())));
            }
        }
        if let Some(lin) = target.lin_id.as_deref() {
            if !lin.is_empty() {
                let cmd = format!("L{lin}");
                self.transport.send_receive(&cmd, self.timeout_ms)?;
            }
        }
        Ok(())
    }

    pub fn exchange(&mut self, cmd_hex: &str, max_retries: u8) -> Result<String> {
        let cmd = cmd_hex.trim().to_ascii_uppercase();
        let is_write = cmd.starts_with("14")
            || cmd.starts_with("2E")
            || cmd.starts_with("34")
            || cmd.starts_with("3B")
            || cmd.starts_with("31")
            || cmd.starts_with("36")
            || cmd.starts_with("37")
            || cmd.starts_with("2F")
            || cmd.starts_with("30");
        let retries = if is_write { 0 } else { max_retries };
        let mut attempt = 0u8;
        let mut resp = loop {
            match self.transport.send_receive(&cmd, self.timeout_ms) {
                Ok(r) => break r.to_ascii_uppercase(),
                Err(psadiag_transport::TransportError::Timeout) if attempt < retries => {
                    attempt += 1;
                    sleep(Duration::from_millis(200));
                }
                Err(e) => return Err(e.into()),
            }
        };
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            let is_uds_pending = resp.starts_with("7F") && resp.len() >= 6 && &resp[4..6] == "78";
            let is_psa_pending = resp.contains("7F3E03");
            if !is_uds_pending && !is_psa_pending {
                break;
            }
            if Instant::now() >= deadline {
                return Err(psadiag_transport::TransportError::Timeout.into());
            }
            sleep(Duration::from_millis(150));
            let mut next = self.transport.read_next(self.timeout_ms)?.to_ascii_uppercase();
            if next.is_empty() {
                while Instant::now() < deadline {
                    sleep(Duration::from_millis(150));
                    next = self.transport.read_next(self.timeout_ms)?.to_ascii_uppercase();
                    if !next.is_empty() {
                        break;
                    }
                }
                if next.is_empty() {
                    return Err(psadiag_transport::TransportError::Timeout.into());
                }
            }
            if let Some(rest) = next.strip_prefix("7F3E03") {
                next = rest.to_string();
            }
            resp = next;
        }
        Ok(resp.replace("7F3E03", "").trim().to_string())
    }

    pub fn check_nrc(reply: &str) -> Result<()> {
        let r = reply.trim().to_ascii_uppercase();
        if r.len() >= 6 && r.starts_with("7F") {
            let sid = u8::from_str_radix(&r[2..4], 16).unwrap_or(0);
            let nrc = u8::from_str_radix(&r[4..6], 16).unwrap_or(0);
            let description = nrc_from_code(nrc).description().to_string();
            return Err(CoreError::NegativeResponse { sid, nrc, description });
        }
        Ok(())
    }

    pub fn start_keep_alive(&mut self, protocol: ProtocolKind) -> Result<()> {
        let cmd = match protocol {
            ProtocolKind::Uds => "KU",
            _ => "KK",
        };
        self.transport.send_receive(cmd, self.timeout_ms)?;
        Ok(())
    }

    pub fn stop_keep_alive(&mut self) -> Result<()> {
        self.transport.send_receive("S", self.timeout_ms)?;
        Ok(())
    }

    pub fn open_diag_session(&mut self, protocol: ProtocolKind) -> Result<String> {
        let (cmd, expect) = match protocol {
            ProtocolKind::Uds => ("1003", "5003"),
            ProtocolKind::KwpIs | ProtocolKind::Psa2000 => ("81", "C1"),
            ProtocolKind::KwpHab | ProtocolKind::FiatKwp => ("10C0", "50C0"),
        };
        let resp = self.exchange(cmd, 3)?;
        Self::check_nrc(&resp)?;
        if !resp.starts_with(expect) {
            return Err(CoreError::Internal(format!("unexpected session response: {resp}")));
        }
        Ok(resp)
    }

    pub fn open_download_session(&mut self) -> Result<String> {
        let resp = self.exchange("1002", 3)?;
        Self::check_nrc(&resp)?;
        if !resp.starts_with("5002") {
            return Err(CoreError::Internal("download session not entered".into()));
        }
        Ok(resp)
    }

    pub fn close_diag_session(&mut self, protocol: ProtocolKind) -> Result<()> {
        let _ = self.stop_keep_alive();
        let cmd = match protocol {
            ProtocolKind::Uds => "1001",
            ProtocolKind::KwpIs | ProtocolKind::Psa2000 => "82",
            ProtocolKind::KwpHab | ProtocolKind::FiatKwp => "1081",
        };
        let _ = self.exchange(cmd, 0)?;
        Ok(())
    }

    pub fn unlock_security(&mut self, protocol: ProtocolKind, level: u8, key_u16: u16) -> Result<()> {
        let base = match protocol {
            ProtocolKind::Uds => 0x00u8,
            _ => 0x80u8,
        };
        let seed_sub = base + (2 * level - 1);
        let key_sub = base + (2 * level);
        let mut attempt = 0u8;
        let seed_resp = loop {
            let cmd = format!("27{:02X}", seed_sub);
            let r = self.exchange(&cmd, 2)?;
            match Self::check_nrc(&r) {
                Err(CoreError::NegativeResponse { nrc: 0x37, .. }) if attempt < 6 => {
                    attempt += 1;
                    sleep(Duration::from_millis(500));
                }
                Err(e) => return Err(e),
                Ok(()) => break r,
            }
        };
        let expected_prefix = format!("67{:02X}", seed_sub);
        if !seed_resp.starts_with(&expected_prefix) {
            return Err(CoreError::SecurityAccess("invalid seed response".into()));
        }
        if seed_resp.len() < expected_prefix.len() + 8 {
            return Err(CoreError::SecurityAccess("seed too short".into()));
        }
        let seed_hex = &seed_resp[expected_prefix.len()..expected_prefix.len() + 8];
        let seed = u32::from_str_radix(seed_hex, 16).map_err(|_| CoreError::SecurityAccess("invalid seed hex".into()))?;
        let resp_key = compute_response(key_u16, seed);
        let key_cmd = format!("27{:02X}{:08X}", key_sub, resp_key);
        let key_resp = self.exchange(&key_cmd, 3)?;
        Self::check_nrc(&key_resp)?;
        let expected_key_prefix = format!("67{:02X}", key_sub);
        if !key_resp.starts_with(&expected_key_prefix) {
            return Err(CoreError::SecurityAccess("security access denied".into()));
        }
        Ok(())
    }

    pub fn reset_ecu(&mut self, target: &EcuTarget, reset_type: &str, ecu_name: Option<&str>) -> Result<String> {
        self.select_ecu(target)?;
        if let Some(name) = ecu_name {
            let n = name.to_ascii_uppercase();
            if n == "IVI" || n == "BSRF" || n == "RTBM" {
                self.open_diag_session(target.protocol)?;
                self.exchange("190209", 3)?;
                return self.exchange("1103", 3);
            }
        }
        if target.protocol == ProtocolKind::KwpHab {
            let resp = self.exchange("31A800", 3)?;
            Self::check_nrc(&resp)?;
            if !resp.starts_with("71A801") {
                return Err(CoreError::Internal("unexpected KwpHab reset response".into()));
            }
            return Ok(resp);
        }
        let cmd = match reset_type {
            "hard" | "01" => "1101",
            "key" | "02" => "1102",
            _ => "1103",
        };
        let resp = self.exchange(cmd, 3)?;
        Self::check_nrc(&resp)?;
        if !resp.starts_with("51") {
            return Err(CoreError::Internal(format!("unexpected reset response: {resp}")));
        }
        Ok(resp)
    }
}