use crate::error::{Result, TransportError};
use crate::traits::{AdapterInfo, BusKind, EcuTarget, ProtocolKind, Transport, TransportKind};
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

pub struct VciTransport {
    awroot: Option<String>,
    vci_dll: Option<String>,
    bridge_bin: Option<String>,
    child: Option<Child>,
    stdin: Option<ChildStdin>,
    stdout: Option<BufReader<ChildStdout>>,
    connected: bool,
    configured: bool,
    api_version: Option<String>,
    firmware_version: Option<String>,
    timeout_ms: u64,
}

impl VciTransport {
    pub fn new(awroot: Option<String>, vci_dll: Option<String>, bridge_bin: Option<String>) -> Self {
        Self::with_timeout(awroot, vci_dll, bridge_bin, 3000)
    }

    pub fn with_timeout(awroot: Option<String>, vci_dll: Option<String>, bridge_bin: Option<String>, timeout_ms: u64) -> Self {
        Self {
            awroot,
            vci_dll,
            bridge_bin,
            child: None,
            stdin: None,
            stdout: None,
            connected: false,
            configured: false,
            api_version: None,
            firmware_version: None,
            timeout_ms,
        }
    }

    fn find_bridge(&self) -> Option<String> {
        if let Some(ref bridge) = self.bridge_bin {
            if Path::new(bridge).exists() {
                return Some(bridge.clone());
            }
        }

        if let Ok(exe_path) = std::env::current_exe() {
            if let Some(dir) = exe_path.parent() {
                let vci_exe = dir.join("psadiag-vci32.exe");
                if vci_exe.exists() {
                    return Some(vci_exe.to_string_lossy().to_string());
                }

                let bridge_py = dir.join("scripts").join("vci_bridge.py");
                if bridge_py.exists() {
                    return Some(bridge_py.to_string_lossy().to_string());
                }

                let cwd_bridge = std::env::current_dir().ok()?.join("scripts").join("vci_bridge.py");
                if cwd_bridge.exists() {
                    return Some(cwd_bridge.to_string_lossy().to_string());
                }

                let rel_bridge = dir.join("../../scripts/vci_bridge.py");
                if rel_bridge.exists() {
                    return Some(rel_bridge.to_string_lossy().to_string());
                }
            }
        }

        None
    }

    fn spawn_bridge(&self, bridge_path: &str) -> Result<Child> {
        let mut cmd = if bridge_path.ends_with(".py") {
            let python = if Path::new(r"C:\python\python32\python.exe").exists() {
                r"C:\python\python32\python.exe"
            } else {
                "py"
            };
            let mut c = Command::new(python);
            c.arg("-3-32").arg(bridge_path);
            c
        } else {
            Command::new(bridge_path)
        };

        if let Some(ref dll) = self.vci_dll {
            cmd.arg("--dll").arg(dll);
        }
        if let Some(ref awroot) = self.awroot {
            cmd.arg("--awroot").arg(awroot);
        }

        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| TransportError::Vci(format!("Failed to spawn bridge: {}", e)))
    }

    fn send_command(&mut self, cmd: Value) -> Result<()> {
        let stdin = self.stdin.as_mut().ok_or(TransportError::Vci("Not connected".to_string()))?;
        let line = serde_json::to_string(&cmd).map_err(|e| TransportError::Vci(e.to_string()))?;
        writeln!(stdin, "{}", line).map_err(|e| TransportError::Vci(e.to_string()))?;
        stdin.flush().map_err(|e| TransportError::Vci(e.to_string()))?;
        Ok(())
    }

    fn read_response(&mut self) -> Result<Value> {
        let stdout = self.stdout.as_mut().ok_or(TransportError::Vci("Not connected".to_string()))?;
        let mut line = String::new();
        loop {
            line.clear();
            let bytes = stdout.read_line(&mut line).map_err(|e| TransportError::Vci(e.to_string()))?;
            if bytes == 0 {
                return Err(TransportError::Vci("Bridge closed stdout".to_string()));
            }
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let val: Value = serde_json::from_str(line).map_err(|e| TransportError::Vci(e.to_string()))?;
            if val.get("command").and_then(|v| v.as_str()) == Some("log") {
                continue;
            }
            return Ok(val);
        }
    }

    fn protocol_to_vci(protocol: ProtocolKind) -> &'static str {
        match protocol {
            ProtocolKind::Uds | ProtocolKind::KwpIs | ProtocolKind::KwpHab => "DIAGONCAN",
            ProtocolKind::Psa2000 => "PSA2000",
            ProtocolKind::FiatKwp => "KWPONCAN_FIAT",
        }
    }

    fn bus_to_vci(bus: BusKind, protocol: ProtocolKind) -> &'static str {
        match bus {
            BusKind::Auto => {
                if protocol == ProtocolKind::KwpIs {
                    "IS"
                } else {
                    "DIAG"
                }
            }
            BusKind::Is => "IS",
            _ => "DIAG",
        }
    }

    fn parse_hex_id(id: &str) -> u16 {
        u16::from_str_radix(id.trim_start_matches("0x"), 16).unwrap_or(0)
    }
}

impl Transport for VciTransport {
    fn open(&mut self) -> Result<()> {
        let bridge = self.find_bridge().ok_or_else(|| TransportError::Vci("No VCI bridge found".to_string()))?;

        let mut child = self.spawn_bridge(&bridge)?;
        let stdin = child.stdin.take().ok_or_else(|| TransportError::Vci("No stdin".to_string()))?;
        let stdout = BufReader::new(child.stdout.take().ok_or_else(|| TransportError::Vci("No stdout".to_string()))?);

        self.child = Some(child);
        self.stdin = Some(stdin);
        self.stdout = Some(stdout);

        self.send_command(json!({"command": "connect", "params": {}}))?;

        loop {
            let resp = self.read_response()?;
            if resp.get("command").and_then(|v| v.as_str()) == Some("connect_response") {
                let success = resp.get("params").and_then(|p| p.get("success")).and_then(|v| v.as_bool()).unwrap_or(false);
                if !success {
                    let msg = resp.get("params").and_then(|p| p.get("error")).and_then(|v| v.as_str()).unwrap_or("Unknown error");
                    return Err(TransportError::Vci(msg.to_string()));
                }
                self.api_version = resp.get("params").and_then(|p| p.get("api_version")).and_then(|v| v.as_str()).map(|s| s.to_string());
                self.firmware_version = resp.get("params").and_then(|p| p.get("firmware_version")).and_then(|v| v.as_str()).map(|s| s.to_string());
                self.connected = true;
                break;
            }
        }

        Ok(())
    }

    fn close(&mut self) -> Result<()> {
        if self.connected {
            let _ = self.send_command(json!({"command": "disconnect", "params": {}}));
            let _ = self.send_command(json!({"command": "quit", "params": {}}));
        }
        if let Some(mut child) = self.child.take() {
            let _ = child.wait();
        }
        self.stdin = None;
        self.stdout = None;
        self.connected = false;
        self.configured = false;
        Ok(())
    }

    fn is_open(&self) -> bool {
        self.connected
    }

    fn configure(&mut self, target: &EcuTarget) -> Result<()> {
        if !self.connected {
            return Err(TransportError::Vci("Not connected".to_string()));
        }

        let protocol = Self::protocol_to_vci(target.protocol);
        let bus = Self::bus_to_vci(target.bus, target.protocol);

        let tx_id = Self::parse_hex_id(&target.tx_id);
        let rx_id = Self::parse_hex_id(&target.rx_id);
        let cmd = json!({
            "command": "configure",
            "params": {
                "tx_h": format!("{:03X}", tx_id),
                "rx_h": format!("{:03X}", rx_id),
                "bus": bus,
                "protocol": protocol,
                "target": target.target.clone().unwrap_or_default(),
                "dialog_type": target.dialog_type.clone().unwrap_or_default(),
            }
        });

        self.send_command(cmd)?;
        let resp = self.read_response()?;
        if resp.get("command").and_then(|v| v.as_str()) == Some("configure_response") {
            let success = resp.get("params").and_then(|p| p.get("success")).and_then(|v| v.as_bool()).unwrap_or(false);
            if !success {
                let msg = resp.get("params").and_then(|p| p.get("error")).and_then(|v| v.as_str()).unwrap_or("Configure failed");
                return Err(TransportError::Vci(msg.to_string()));
            }
            self.configured = true;
            Ok(())
        } else {
            Err(TransportError::Vci("Unexpected response to configure".to_string()))
        }
    }

    fn send_receive(&mut self, cmd_hex: &str, timeout_ms: u64) -> Result<String> {
        if !self.connected {
            return Err(TransportError::Vci("Not connected".to_string()));
        }

        let trimmed = cmd_hex.trim();
        if trimmed.starts_with('>') || trimmed.starts_with('L') || trimmed == "R" || trimmed.starts_with('K') || trimmed.starts_with('S') {
            return Ok("OK".to_string());
        }

        self.send_command(json!({
            "command": "send_receive",
            "params": {
                "data": trimmed,
                "timeout": timeout_ms
            }
        }))?;

        let resp = self.read_response()?;
        if resp.get("command").and_then(|v| v.as_str()) == Some("send_receive_response") {
            let response = resp.get("params").and_then(|p| p.get("response")).and_then(|v| v.as_str());
            match response {
                Some(r) if !r.is_empty() => Ok(r.to_string()),
                _ => Err(TransportError::Timeout),
            }
        } else {
            Err(TransportError::Vci("Unexpected response to send_receive".to_string()))
        }
    }

    fn perform_init(&mut self) -> Result<bool> {
        let target = EcuTarget::new("752", "652", ProtocolKind::Uds, BusKind::Diag);
        self.configure(&target)?;
        self.send_receive("1001", 5000)?;
        Ok(true)
    }

    fn read_analog_voltage(&mut self, _channel: u8) -> Result<Option<f32>> {
        Ok(None)
    }

    fn adapter_info(&self) -> AdapterInfo {
        AdapterInfo {
            name: "ACTIA Evolution XS VCI".to_string(),
            kind: TransportKind::Vci,
            connected: self.connected,
            configured: self.configured,
            firmware: self.firmware_version.clone(),
            api_version: self.api_version.clone(),
            features: vec!["UDS".to_string(), "KWP2000".to_string(), "PSA2000".to_string(), "DIAGONCAN".to_string()],
        }
    }

    fn default_timeout(&self) -> u64 {
        self.timeout_ms
    }
}

impl Drop for VciTransport {
    fn drop(&mut self) {
        let _ = self.close();
    }
}