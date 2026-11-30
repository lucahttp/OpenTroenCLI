pub mod dll;
pub mod protocol;

use crate::dll::VciBackend;
use crate::protocol::{BridgeCommand, BridgeResponse, DIAG_ON_CAN, LINE_CAN_PSA2000};
use serde_json::json;

fn bytes_to_hex(bytes: &[u8]) -> String {
    const HEX: &[u8] = b"0123456789ABCDEF";
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        s.push(HEX[(b >> 4) as usize] as char);
        s.push(HEX[(b & 0xF) as usize] as char);
    }
    s
}

fn hex_decode(s: &str) -> Result<Vec<u8>, String> {
    if s.len() % 2 != 0 {
        return Err("Odd length".into());
    }
    let mut out = Vec::with_capacity(s.len() / 2);
    let bytes = s.as_bytes();
    for chunk in bytes.chunks(2) {
        let hi = from_hex_char(chunk[0] as char)?;
        let lo = from_hex_char(chunk[1] as char)?;
        out.push((hi << 4) | lo);
    }
    Ok(out)
}

fn from_hex_char(c: char) -> Result<u8, String> {
    match c {
        '0'..='9' => Ok(c as u8 - b'0'),
        'A'..='F' => Ok(c as u8 - b'A' + 10),
        'a'..='f' => Ok(c as u8 - b'a' + 10),
        _ => Err(format!("Invalid hex char: {}", c)),
    }
}

pub struct VciBridgeSession<B: VciBackend> {
    backend: B,
    connected: bool,
}

impl<B: VciBackend> VciBridgeSession<B> {
    pub fn new(backend: B) -> Self {
        Self {
            backend,
            connected: false,
        }
    }

    pub fn handle_command(&mut self, cmd: BridgeCommand) -> (BridgeResponse, bool) {
        let mut should_quit = false;
        let response = match cmd.command.as_str() {
            "connect" => {
                match self.backend.open_session() {
                    Ok((api, fw)) => {
                        self.connected = true;
                        BridgeResponse {
                            command: "connect".to_string(),
                            data: json!({
                                "status": "connected",
                                "api_version": api,
                                "firmware_version": fw,
                            }),
                        }
                    }
                    Err(e) => BridgeResponse {
                        command: "connect".to_string(),
                        data: json!({ "error": e }),
                    },
                }
            }
            "disconnect" => {
                let result = if self.connected {
                    self.backend.close_session()
                } else {
                    Ok(())
                };
                self.connected = false;
                match result {
                    Ok(_) => BridgeResponse {
                        command: "disconnect".to_string(),
                        data: json!({ "status": "disconnected" }),
                    },
                    Err(e) => BridgeResponse {
                        command: "disconnect".to_string(),
                        data: json!({ "error": e }),
                    },
                }
            }
            "info" => {
                if !self.connected {
                    BridgeResponse {
                        command: "info".to_string(),
                        data: json!({ "error": "Not connected" }),
                    }
                } else {
                    BridgeResponse {
                        command: "info".to_string(),
                        data: json!({ "status": "connected" }),
                    }
                }
            }
            "configure" => {
                if !self.connected {
                    return (
                        BridgeResponse {
                            command: "configure".to_string(),
                            data: json!({ "error": "Not connected" }),
                        },
                        false,
                    );
                }
                let params = cmd.params;
                let bus = params.get("bus").and_then(|v| v.as_str()).unwrap_or("0");
                let protocol = params.get("protocol").and_then(|v| v.as_str()).unwrap_or("3");
                let (bus, protocol) = crate::protocol::normalize_bus_and_protocol(bus, protocol);
                let line = bus.parse::<i32>().unwrap_or(LINE_CAN_PSA2000);
                let proto = protocol.parse::<i32>().unwrap_or(DIAG_ON_CAN);
                let proto_desc = match crate::protocol::protocol_descriptor(proto) {
                    Ok(d) => d,
                    Err(e) => {
                        return (
                            BridgeResponse {
                                command: "configure".to_string(),
                                data: json!({ "error": e }),
                            },
                            false,
                        );
                    }
                };
                if let Err(e) = self.backend.change_com_line(line) {
                    return (
                        BridgeResponse {
                            command: "configure".to_string(),
                            data: json!({ "error": e }),
                        },
                        false,
                    );
                }
                if let Err(e) = self.backend.bind_protocol(&proto_desc) {
                    return (
                        BridgeResponse {
                            command: "configure".to_string(),
                            data: json!({ "error": e }),
                        },
                        false,
                    );
                }
                BridgeResponse {
                    command: "configure".to_string(),
                    data: json!({ "status": "configured" }),
                }
            }
            "perform_init" => {
                if !self.connected {
                    return (
                        BridgeResponse {
                            command: "perform_init".to_string(),
                            data: json!({ "error": "Not connected" }),
                        },
                        false,
                    );
                }
                let params = cmd.params;
                let tx_h = params.get("tx_h").and_then(|v| v.as_str());
                let rx_h = params.get("rx_h").and_then(|v| v.as_str());
                let protocol = params
                    .get("protocol")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(DIAG_ON_CAN as i64) as i32;
                let kwp_id = params.get("kwp_id").and_then(|v| v.as_str());
                let ecu_desc = match crate::protocol::build_ecu_descriptor(tx_h, rx_h, protocol, kwp_id) {
                    Ok(d) => d,
                    Err(e) => {
                        return (
                            BridgeResponse {
                                command: "perform_init".to_string(),
                                data: json!({ "error": e }),
                            },
                            false,
                        );
                    }
                };
                match self.backend.perform_init(&ecu_desc) {
                    Ok(resp) => BridgeResponse {
                        command: "perform_init".to_string(),
                        data: json!({ "response": bytes_to_hex(&resp) }),
                    },
                    Err(e) => BridgeResponse {
                        command: "perform_init".to_string(),
                        data: json!({ "error": e }),
                    },
                }
            }
            "send_receive" => {
                if !self.connected {
                    return (
                        BridgeResponse {
                            command: "send_receive".to_string(),
                            data: json!({ "error": "Not connected" }),
                        },
                        false,
                    );
                }
                let params = cmd.params;
                let tx_h = params.get("tx_h").and_then(|v| v.as_str());
                let rx_h = params.get("rx_h").and_then(|v| v.as_str());
                let protocol = params
                    .get("protocol")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(DIAG_ON_CAN as i64) as i32;
                let kwp_id = params.get("kwp_id").and_then(|v| v.as_str());
                let payload_hex = params.get("payload").and_then(|v| v.as_str()).unwrap_or("");
                let timeout = params.get("timeout").and_then(|v| v.as_i64()).unwrap_or(5000) as i32;
                let ecu_desc = match crate::protocol::build_ecu_descriptor(tx_h, rx_h, protocol, kwp_id) {
                    Ok(d) => d,
                    Err(e) => {
                        return (
                            BridgeResponse {
                                command: "send_receive".to_string(),
                                data: json!({ "error": e }),
                            },
                            false,
                        );
                    }
                };
                let payload = match hex_decode(payload_hex) {
                    Ok(p) => p,
                    Err(e) => {
                        return (
                            BridgeResponse {
                                command: "send_receive".to_string(),
                                data: json!({ "error": format!("Invalid hex payload: {}", e) }),
                            },
                            false,
                        );
                    }
                };
                match self.backend.write_and_read(&ecu_desc, &payload, timeout) {
                    Ok(resp) => BridgeResponse {
                        command: "send_receive".to_string(),
                        data: json!({ "response": bytes_to_hex(&resp) }),
                    },
                    Err(e) => BridgeResponse {
                        command: "send_receive".to_string(),
                        data: json!({ "error": e }),
                    },
                }
            }
            "send_receive_multiple" => {
                if !self.connected {
                    return (
                        BridgeResponse {
                            command: "send_receive_multiple".to_string(),
                            data: json!({ "error": "Not connected" }),
                        },
                        false,
                    );
                }
                let params = cmd.params;
                let tx_h = params.get("tx_h").and_then(|v| v.as_str());
                let rx_h = params.get("rx_h").and_then(|v| v.as_str());
                let protocol = params
                    .get("protocol")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(DIAG_ON_CAN as i64) as i32;
                let kwp_id = params.get("kwp_id").and_then(|v| v.as_str());
                let payload_hex = params.get("payload").and_then(|v| v.as_str()).unwrap_or("");
                let responses = params.get("responses").and_then(|v| v.as_i64()).unwrap_or(1) as i32;
                let timeout = params.get("timeout").and_then(|v| v.as_i64()).unwrap_or(5000) as i32;
                let ecu_desc = match crate::protocol::build_ecu_descriptor(tx_h, rx_h, protocol, kwp_id) {
                    Ok(d) => d,
                    Err(e) => {
                        return (
                            BridgeResponse {
                                command: "send_receive_multiple".to_string(),
                                data: json!({ "error": e }),
                            },
                            false,
                        );
                    }
                };
                let payload = match hex_decode(payload_hex) {
                    Ok(p) => p,
                    Err(e) => {
                        return (
                            BridgeResponse {
                                command: "send_receive_multiple".to_string(),
                                data: json!({ "error": format!("Invalid hex payload: {}", e) }),
                            },
                            false,
                        );
                    }
                };
                match self.backend.write_and_read_multiple(&ecu_desc, &payload, responses, timeout) {
                    Ok(resp) => BridgeResponse {
                        command: "send_receive_multiple".to_string(),
                        data: json!({ "response": bytes_to_hex(&resp) }),
                    },
                    Err(e) => BridgeResponse {
                        command: "send_receive_multiple".to_string(),
                        data: json!({ "error": e }),
                    },
                }
            }
            "get_analog_data" => {
                if !self.connected {
                    return (
                        BridgeResponse {
                            command: "get_analog_data".to_string(),
                            data: json!({ "error": "Not connected" }),
                        },
                        false,
                    );
                }
                let channel = cmd.params.get("channel").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
                match self.backend.get_analog_data(channel) {
                    Ok(voltage) => BridgeResponse {
                        command: "get_analog_data".to_string(),
                        data: json!({ "voltage": voltage }),
                    },
                    Err(e) => BridgeResponse {
                        command: "get_analog_data".to_string(),
                        data: json!({ "error": e }),
                    },
                }
            }
            "quit" => {
                should_quit = true;
                let _ = self.backend.close_session();
                self.connected = false;
                BridgeResponse {
                    command: "quit".to_string(),
                    data: json!({ "status": "bye" }),
                }
            }
            _ => BridgeResponse {
                command: cmd.command.clone(),
                data: json!({ "error": format!("Unknown command: {}", cmd.command) }),
            },
        };
        (response, should_quit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dll::MockVciBackend;
    use crate::protocol::*;

    #[test]
    fn test_protocol_descriptors() {
        assert_eq!(protocol_descriptor(DIAG_ON_CAN).unwrap(), vec![0x03, 0x10, 0xE8]);
        assert_eq!(protocol_descriptor(KWP_ON_CAN_FIAT).unwrap(), vec![0x07]);
        assert_eq!(protocol_descriptor(KWP2000_PSA).unwrap(), vec![0x01, 0x00]);
        assert_eq!(protocol_descriptor(UDS_PSA).unwrap(), vec![0x0B]);
        assert!(protocol_descriptor(999).is_err());
    }

    #[test]
    fn test_build_ecu_descriptor_can() {
        let desc = build_ecu_descriptor(Some("7E"), Some("80"), DIAG_ON_CAN, None).unwrap();
        assert_eq!(desc, b"807E");
    }

    #[test]
    fn test_build_ecu_descriptor_fiat() {
        let desc = build_ecu_descriptor(Some("7E8"), Some("7E0"), KWP_ON_CAN_FIAT, Some("81")).unwrap();
        assert_eq!(desc, b"7E07E881\0");
    }

    #[test]
    fn test_build_ecu_descriptor_kwp2000() {
        let desc = build_ecu_descriptor(None, None, KWP2000_PSA, Some("A")).unwrap();
        assert_eq!(desc, b"A");
    }

    #[test]
    fn test_normalize_bus_and_protocol() {
        assert_eq!(normalize_bus_and_protocol("0", "3"), ("0".to_string(), "3".to_string()));
        assert_eq!(normalize_bus_and_protocol("1", "1"), ("1".to_string(), "1".to_string()));
        assert_eq!(normalize_bus_and_protocol("4", "4"), ("4".to_string(), "4".to_string()));
    }

    #[test]
    fn test_status_to_str() {
        assert_eq!(status_to_str(0), "OK");
        assert_eq!(status_to_str(-1), "Unknown error");
        assert_eq!(status_to_str(-4), "Timeout");
        assert_eq!(status_to_str(-15), "Unsupported protocol");
        assert_eq!(status_to_str(999), "Unknown status code");
    }

    #[test]
    fn test_full_session_with_mock() {
        let mut session = VciBridgeSession::new(MockVciBackend::new());

        let (resp, _) = session.handle_command(BridgeCommand {
            command: "connect".to_string(),
            params: json!({}),
        });
        assert_eq!(resp.data["status"], "connected");

        let (resp, _) = session.handle_command(BridgeCommand {
            command: "configure".to_string(),
            params: json!({ "bus": "0", "protocol": "3" }),
        });
        assert_eq!(resp.data["status"], "configured");

        let (resp, _) = session.handle_command(BridgeCommand {
            command: "perform_init".to_string(),
            params: json!({ "tx_h": "7E", "rx_h": "80", "protocol": 3 }),
        });
        assert!(resp.data["response"].is_string());

        let (resp, _) = session.handle_command(BridgeCommand {
            command: "send_receive".to_string(),
            params: json!({ "tx_h": "7E", "rx_h": "80", "protocol": 3, "payload": "1003" }),
        });
        assert_eq!(resp.data["response"], "500300C80014");

        let (resp, _) = session.handle_command(BridgeCommand {
            command: "get_analog_data".to_string(),
            params: json!({ "channel": 0 }),
        });
        let voltage = resp.data["voltage"].as_f64().unwrap();
        assert!((voltage - 12.6).abs() < 0.01);

        let (resp, should_quit) = session.handle_command(BridgeCommand {
            command: "quit".to_string(),
            params: json!({}),
        });
        assert!(should_quit);
        assert_eq!(resp.data["status"], "bye");
    }
}