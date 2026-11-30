use crate::error::{Result, TransportError};
use crate::sim_data::{load_virtual_ecus, VirtualEcu};
use crate::traits::{AdapterInfo, CanFrame, EcuTarget, Transport, TransportKind};
use psadiag_proto::pin::{compute_pin_response, Pin};
use psadiag_proto::seedkey::compute_response;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};

/// PIN advertised by the simulated BSI.
pub const SIM_PIN: &str = "A7K2";
/// CAN identifier carrying the PIN challenge.
pub const PIN_CHALLENGE_CAN_ID: u16 = 0x072;
/// CAN identifier carrying the PIN response.
pub const PIN_RESPONSE_CAN_ID: u16 = 0x0A8;
/// Challenge payloads used by the simulator (5 challenge bytes + length byte).
pub const PIN_CHALLENGES: [[u8; 6]; 3] = [
    [0x00, 0x9A, 0xFC, 0xF8, 0x47, 0x11],
    [0x00, 0x11, 0x22, 0x33, 0x44, 0x22],
    [0x00, 0x55, 0xAA, 0x12, 0x34, 0x33],
];
/// First challenge handed out by the simulated ECU (32-bit, like the real protocol).
pub const SIM_FIRST_SEED: u32 = 0x0000ABCD;

pub struct SimTransport {
    assets_dir: Option<PathBuf>,
    opened: bool,
    ecus: HashMap<String, VirtualEcu>,
    active_ecu: String,
    session_open: bool,
    unlocked: bool,
    pending_seed: Option<u32>,
    seed_counter: u32,
    routine_polls: HashMap<String, u32>,
    actuators: HashMap<String, String>,
    flash_countdown: u32,
    last_response: String,
    timeout_ms: u64,
}

impl SimTransport {
    pub fn new(assets_dir: Option<PathBuf>) -> Self {
        Self::with_timeout(assets_dir, 3000)
    }

    pub fn with_timeout(assets_dir: Option<PathBuf>, timeout_ms: u64) -> Self {
        let ecus = load_virtual_ecus(assets_dir.as_ref());
        Self {
            assets_dir,
            opened: false,
            ecus,
            active_ecu: "752:652".to_string(),
            session_open: false,
            unlocked: false,
            pending_seed: None,
            seed_counter: 0u32,
            routine_polls: HashMap::new(),
            actuators: HashMap::new(),
            flash_countdown: 0,
            last_response: String::new(),
            timeout_ms,
        }
    }

    pub fn assets_dir(&self) -> Option<&PathBuf> {
        self.assets_dir.as_ref()
    }

    pub fn ecu_ids(&self) -> Vec<String> {
        let mut ids: Vec<String> = self.ecus.keys().cloned().collect();
        ids.sort();
        ids
    }

    fn zone_or_live(&self, ecu: &VirtualEcu, did: &str) -> Option<String> {
        ecu.live_dids
            .get(did)
            .cloned()
            .or_else(|| ecu.zones.get(did).cloned())
    }

    fn handle_seed(&mut self, cmd: &str) -> Result<String> {
        let sub = &cmd[2..4];

        // 27 01 / 27 02 / 27 81 / 27 83 -> request seed (UDS level-1 and KWP)
        if sub == "01" || sub == "03" || sub == "81" || sub == "83" {
            let challenge = SIM_FIRST_SEED + self.seed_counter;
            self.seed_counter += 1;
            self.pending_seed = Some(challenge);
            return Ok(format!("67{sub}{challenge:08X}"));
        }

        // 27 04 / 27 84 -> send key
        let key_hex = &cmd[4..];
        if key_hex.len() != 8 {
            return Ok("7F2735".to_string());
        }
        let sent = match u32::from_str_radix(key_hex, 16) {
            Ok(value) => value,
            Err(_) => return Ok("7F2735".to_string()),
        };
        let challenge = self.pending_seed.unwrap_or(0);
        let pin = self
            .ecus
            .get(&self.active_ecu)
            .map(|ecu| ecu.security_key)
            .unwrap_or(0);
        let expected = compute_response(pin, challenge);
        if sent == expected {
            self.unlocked = true;
            self.pending_seed = None;
            return Ok(format!("67{sub}"));
        }
        Ok("7F2735".to_string())
    }

    fn handle_routine(&mut self, cmd: &str) -> Result<String> {
        let rid = &cmd[4..8];
        let counter = self.routine_polls.entry(rid.to_string()).or_insert(0);
        *counter += 1;

        match rid {
            "FF00" | "FF04" => Ok(format!("71{}{}", &cmd[2..4], rid)),
            "DF0C" => {
                // Visiopark: multi-step routine with three progress states.
                match *counter {
                    1 => Ok("7103DF0C0102".to_string()),
                    2 => Ok("7103DF0C0103".to_string()),
                    _ => Ok("7103DF0C0200".to_string()),
                }
            }
            _ => Ok(format!("7103{}02", rid)),
        }
    }

    fn handle_write(cmd: &str, ecu: &mut VirtualEcu, unlocked: bool) -> Result<String> {
        let did = &cmd[2..6];
        let data = if cmd.len() > 6 { &cmd[6..] } else { "" };
        if did == "2901" || unlocked {
            ecu.live_dids.insert(did.to_string(), data.to_string());
            ecu.zones.insert(did.to_string(), data.to_string());
            return Ok(format!("6E{}", did));
        }
        Ok("7F2E33".to_string())
    }

    fn handle_read(&self, cmd: &str, ecu: &VirtualEcu) -> Result<String> {
        let did = &cmd[2..6];
        match self.zone_or_live(ecu, did) {
            Some(value) => Ok(format!("62{}{}", did, value)),
            None => Ok("7F2231".to_string()),
        }
    }
}

impl Transport for SimTransport {
    fn open(&mut self) -> Result<()> {
        self.opened = true;
        Ok(())
    }

    fn close(&mut self) -> Result<()> {
        self.opened = false;
        self.session_open = false;
        self.unlocked = false;
        Ok(())
    }

    fn is_open(&self) -> bool {
        self.opened
    }

    fn configure(&mut self, target: &EcuTarget) -> Result<()> {
        let candidate = target
            .target
            .clone()
            .unwrap_or_else(|| format!("{}:{}", target.tx_id, target.rx_id))
            .to_uppercase();
        if candidate.contains(':') && self.ecus.contains_key(&candidate) {
            self.active_ecu = candidate;
            return Ok(());
        }
        if self.ecus.contains_key(&candidate) {
            self.active_ecu = candidate;
            return Ok(());
        }
        Err(TransportError::InvalidConfig(format!(
            "unknown simulated ECU target: {candidate}"
        )))
    }

    fn send_receive(&mut self, cmd_hex: &str, _timeout_ms: u64) -> Result<String> {
        if !self.opened {
            return Err(TransportError::NotOpen);
        }
        let cmd = cmd_hex.trim().to_uppercase();
        if cmd.is_empty() {
            return Err(TransportError::InvalidConfig("empty command".into()));
        }

        if !self.ecus.contains_key(&self.active_ecu) {
            return Err(TransportError::NotConfigured);
        }

        let response = if cmd == "1003" {
            self.session_open = true;
            Ok("500300C80014".to_string())
        } else if cmd.len() >= 4 && cmd.starts_with("22") {
            let ecu = match self.ecus.get(&self.active_ecu) {
                Some(ecu) => ecu,
                None => return Err(TransportError::NotConfigured),
            };
            self.handle_read(&cmd, ecu)
        } else if cmd == "190209" || cmd == "1902FF" {
            let ecu = match self.ecus.get(&self.active_ecu) {
                Some(ecu) => ecu,
                None => return Err(TransportError::NotConfigured),
            };
            let mut response = "590209".to_string();
            for dtc in &ecu.dtcs {
                response.push_str(dtc);
            }
            Ok(response)
        } else if cmd.starts_with("1904") && cmd.len() >= 10 {
            Ok(format!("5904{}090102DBA2013880D40104F0", &cmd[4..10]))
        } else if cmd.starts_with("1906") && cmd.len() >= 10 {
            Ok(format!("5906{}09010301", &cmd[4..10]))
        } else if cmd.starts_with("12") {
            Ok("5201DBA2013880D40104F0".to_string())
        } else if cmd == "14FFFFFF" || cmd == "14FF" {
            let ecu = match self.ecus.get_mut(&self.active_ecu) {
                Some(ecu) => ecu,
                None => return Err(TransportError::NotConfigured),
            };
            ecu.dtcs.clear();
            Ok("54FFFFFF".to_string())
} else if cmd.starts_with("27") && cmd.len() >= 4 {
            let sub = &cmd[2..4];
            let seed_request = sub == "01" || sub == "03" || sub == "81" || sub == "83";
            let key = (sub == "04" || sub == "84") && cmd.len() >= 6;
            if seed_request || key {
                self.handle_seed(&cmd)
            } else {
                Ok(format!("7F{}31", &cmd[0..2]))
            }
        } else if cmd.starts_with("2E") && cmd.len() >= 6 {
            let active_ecu = self.active_ecu.clone();
            let unlocked = self.unlocked;
            let ecu = match self.ecus.get_mut(&active_ecu) {
                Some(ecu) => ecu,
                None => return Err(TransportError::NotConfigured),
            };
            Self::handle_write(&cmd, ecu, unlocked)
        } else if cmd.starts_with("2F") && cmd.len() >= 8 {
            let did = &cmd[2..6];
            let action = &cmd[6..8];
            if action == "03" {
                let payload = &cmd[8..];
                self.actuators.insert(did.to_string(), payload.to_string());
                if self.flash_countdown > 0 {
                    self.flash_countdown -= 1;
                }
                Ok(format!("6F{}", &cmd[2..]))
            } else {
                Ok(format!("6F{}{}", did, action))
            }
        } else if cmd.starts_with("30") && cmd.len() >= 6 {
            Ok(format!("70{}", &cmd[2..]))
} else if cmd.starts_with("3101") && cmd.len() >= 8 {
            let rid = &cmd[4..8];
            self.routine_polls.insert(rid.to_string(), 0);
            if rid == "DF0C" {
                Ok("7101DF0C0101".to_string())
            } else {
                Ok(format!("7101{}01", rid))
            }
        } else if cmd.starts_with("3103") && cmd.len() >= 8 {
            self.handle_routine(&cmd)
        } else if cmd.len() >= 2 {
            Ok(format!("7F{}31", &cmd[0..2]))
        } else {
            Ok("7F0031".to_string())
        };

        let response = response?;
        self.last_response = response.clone();
        Ok(response)
    }

    fn read_next(&mut self, _timeout_ms: u64) -> Result<String> {
        Ok(self.last_response.clone())
    }

    fn perform_init(&mut self) -> Result<bool> {
        self.session_open = false;
        self.unlocked = false;
        Ok(true)
    }

    fn read_analog_voltage(&mut self, _channel: u8) -> Result<Option<f32>> {
        Ok(Some(12.64))
    }

    fn uses_select_line(&self) -> bool {
        false
    }

    fn supports_zone_write_recovery(&self) -> bool {
        true
    }

    fn adapter_info(&self) -> AdapterInfo {
        AdapterInfo {
            name: format!("Simulator ({})", self.active_ecu),
            kind: TransportKind::Sim,
            connected: self.opened,
            configured: self.session_open,
            firmware: Some("sim-1.0".to_string()),
            api_version: Some("1".to_string()),
            features: vec![
                "uds".to_string(),
                "routines".to_string(),
                "dtc".to_string(),
                "sniff".to_string(),
                "analog".to_string(),
            ],
        }
    }

    fn default_timeout(&self) -> u64 {
        self.timeout_ms
    }

    fn sniff_frames(
        &mut self,
        filter_ids: &[u16],
        _duration_ms: u64,
        cancel: &AtomicBool,
        on_frame: &mut dyn FnMut(CanFrame),
    ) -> Result<usize> {
        let pin = Pin::from_str(SIM_PIN).map_err(|err| TransportError::Protocol(err.to_string()))?;
        let mut count = 0usize;
        let mut timestamp_ms = 0.0f64;

        for challenge in PIN_CHALLENGES.iter() {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            if filter_ids.is_empty() || filter_ids.contains(&PIN_CHALLENGE_CAN_ID) {
                on_frame(CanFrame {
                    can_id: u32::from(PIN_CHALLENGE_CAN_ID),
                    payload: challenge.to_vec(),
                    timestamp_ms,
                });
                count += 1;
            }
            timestamp_ms += 2.0;

            if cancel.load(Ordering::Relaxed) {
                break;
            }
            let response = compute_pin_response(&pin, challenge);
            if filter_ids.is_empty() || filter_ids.contains(&PIN_RESPONSE_CAN_ID) {
                let mut payload = Vec::with_capacity(5);
                payload.push(0x04);
                payload.extend_from_slice(&response);
                on_frame(CanFrame {
                    can_id: u32::from(PIN_RESPONSE_CAN_ID),
                    payload,
                    timestamp_ms,
                });
                count += 1;
            }
            timestamp_ms += 2.0;
        }

        Ok(count)
    }
}
