use anyhow::Result;
use psadiag_core::{BackendHandle, Req, Resp, RpcRequest, RpcResponse};
use psadiag_db::DiagnosticDb;
use std::io::{stdin, stdout, BufRead, Write};

pub struct Repl {
    db: DiagnosticDb,
    backend: BackendHandle,
    pretty: bool,
}

impl Repl {
    pub fn new(db: DiagnosticDb, backend: BackendHandle) -> Self {
        Self { db, backend, pretty: true }
    }

    pub async fn run(&mut self) -> Result<i32> {
        println!("psadiag REPL v{}", env!("CARGO_PKG_VERSION"));
        println!("Type 'help' for commands, 'quit' to exit");
        println!();

        let mut reader = stdin().lock();
        let mut line = String::new();

        loop {
            print!("> ");
            stdout().flush()?;

            line.clear();
            let bytes = reader.read_line(&mut line).unwrap_or(0);
            if bytes == 0 {
                break;
            }

            let input = line.trim();
            if input.is_empty() {
                continue;
            }

            match input.to_lowercase().as_str() {
                "quit" | "exit" => break,
                "help" => {
                    self.print_help();
                }
                _ => {
                    if let Err(e) = self.handle_line(input).await {
                        eprintln!("Error: {}", e);
                    }
                }
            }
        }

        Ok(0)
    }

    fn print_help(&self) {
        println!("Available commands:");
        println!("  ping                        - Ping the daemon");
        println!("  devices                     - List devices");
        println!("  connect [transport]         - Connect (defaults to sim)");
        println!("  disconnect                  - Disconnect");
        println!("  ecu list                    - List ECU profiles");
        println!("  ecu search <query>          - Search ECU profiles");
        println!("  ecu info <ecu>              - Show ECU profile info");
        println!("  ecu ident <ecu>             - Read ECU identification");
        println!("  vehicle [opr]               - Show vehicle info (optional OPR/DAM)");
        println!("  global-scan                 - Global scan");
        println!("  dtc read <ecu>              - Read DTCs");
        println!("  dtc clear <ecu> --yes       - Clear DTCs from ECU");
        println!("  dtc clear-all --yes         - Clear all DTCs from all ECUs");
        println!("  dtc freeze <ecu> <code>     - Read freeze frame for DTC");
        println!("  dtc bsi-log                 - Read BSI fault log");
        println!("  zones read <ecu> [zone]     - Read zones");
        println!("  live <ecu> <params>         - Live parameters");
        println!("  actuator run <id> --yes     - Run actuator test");
        println!("  routine run <id> --yes      - Run service routine");
        println!("  pin sniff                   - Sniff PIN from CAN traffic");
        println!("  sniff [filter]              - Sniff CAN traffic");
        println!("  reset <ecu> --yes           - Reset ECU");
        println!("  raw <ecu> <hex>             - Raw command");
        println!("  help                        - Show this help");
        println!("  quit                        - Exit REPL");
    }

    async fn handle_line(&mut self, input: &str) -> Result<()> {
        let parts: Vec<&str> = input.split_whitespace().collect();
        if parts.is_empty() {
            return Ok(());
        }

        let request = match parts[0].to_lowercase().as_str() {
            "ping" => RpcRequest { id: Some("repl".to_string()), req: Req::Ping },
            "devices" => RpcRequest { id: Some("repl".to_string()), req: Req::DiscoverDevices { awroot: None } },
            "connect" => {
                let kind = parts.get(1).map(|s| s.to_string()).unwrap_or_else(|| "sim".to_string());
                let transport_kind = kind.parse::<psadiag_transport::TransportKind>().map_err(|e| anyhow::anyhow!(e))?;
                let config = psadiag_transport::TransportConfig {
                    kind: transport_kind,
                    port: None,
                    baud: 115200,
                    url: None,
                    awroot: None,
                    vci_dll: None,
                    vci_bridge_bin: None,
                    assets_dir: None,
                    isotp_mode: None,
                    timeout_ms: 3000,
                };
                RpcRequest { id: Some("repl".to_string()), req: Req::Connect(config) }
            }
            "disconnect" => RpcRequest { id: Some("repl".to_string()), req: Req::Disconnect },
            "ecu" => {
                match parts.get(1) {
                    Some(&"list") => RpcRequest { id: Some("repl".to_string()), req: Req::ListEcus },
                    Some(&"ident") => {
                        if parts.len() < 3 {
                            eprintln!("Usage: ecu ident <ecu>");
                            return Ok(());
                        }
                        let ecu = parts[2];
                        let profile = self.db.load_ecu_profile(ecu, None).map_err(|e| anyhow::anyhow!(e))?;
                        let target = psadiag_transport::EcuTarget {
                            tx_id: profile.tx_id.clone(),
                            rx_id: profile.rx_id.clone(),
                            protocol: profile.protocol.parse().unwrap_or(psadiag_transport::ProtocolKind::Uds),
                            bus: psadiag_transport::BusKind::Diag,
                            lin_id: profile.lin_id.clone(),
                            target: None,
                            dialog_type: None,
                        };
                        RpcRequest { id: Some("repl".to_string()), req: Req::ReadEcuIdent { target } }
                    }
                    Some(&"search") => {
                        if parts.len() < 3 {
                            eprintln!("Usage: ecu search <query>");
                            return Ok(());
                        }
                        let query = parts[2..].join(" ");
                        let matches: Vec<_> = self.db.list_ecu_profiles(None).unwrap_or_default().into_iter().filter(|e| e.to_lowercase().contains(&query.to_lowercase())).collect();
                        println!("Found {} ECU profiles matching '{}':", matches.len(), query);
                        for m in matches {
                            println!("  {}", m);
                        }
                        return Ok(());
                    }
                    Some(&"info") => {
                        if parts.len() < 3 {
                            eprintln!("Usage: ecu info <ecu>");
                            return Ok(());
                        }
                        let ecu = parts[2];
                        if let Ok(profile) = self.db.load_ecu_profile(ecu, None) {
                            println!("ECU: {}", ecu);
                            println!("  TX ID: {}", profile.tx_id);
                            println!("  RX ID: {}", profile.rx_id);
                            println!("  Protocol: {}", profile.protocol);
                            if let Some(lin) = &profile.lin_id {
                                println!("  LIN ID: {}", lin);
                            }
                        } else {
                            eprintln!("ECU profile '{}' not found", ecu);
                        }
                        return Ok(());
                    }
                    _ => {
                        eprintln!("Usage: ecu list|search|info|ident <ecu>");
                        return Ok(());
                    }
                }
            }
            "vehicle" => {
                let opr = parts.get(1).map(|s| s.to_string());
                RpcRequest { id: Some("repl".to_string()), req: Req::VehicleInfo { opr } }
            }
            "scan" | "global-scan" => RpcRequest { id: Some("repl".to_string()), req: Req::GlobalScan { bus: None } },
            "dtc" => {
                match parts.get(1) {
                    Some(&"read") => {
                        if parts.len() < 3 {
                            eprintln!("Usage: dtc read <ecu>");
                            return Ok(());
                        }
                        let ecu = parts[2];
                        let profile = self.db.load_ecu_profile(ecu, None).map_err(|e| anyhow::anyhow!(e))?;
                        let target = psadiag_transport::EcuTarget {
                            tx_id: profile.tx_id.clone(),
                            rx_id: profile.rx_id.clone(),
                            protocol: profile.protocol.parse().unwrap_or(psadiag_transport::ProtocolKind::Uds),
                            bus: psadiag_transport::BusKind::Diag,
                            lin_id: profile.lin_id.clone(),
                            target: None,
                            dialog_type: None,
                        };
                        RpcRequest { id: Some("repl".to_string()), req: Req::ReadDtcs { target, dtc_family: None } }
                    }
                    Some(&"clear") => {
                        if parts.len() < 3 {
                            eprintln!("Usage: dtc clear <ecu> --yes");
                            return Ok(());
                        }
                        let ecu = parts[2];
                        let confirmed = parts.iter().any(|&p| p == "--yes" || p == "-y");
                        if !confirmed {
                            eprintln!("Must confirm with --yes");
                            return Ok(());
                        }
                        let profile = self.db.load_ecu_profile(ecu, None).map_err(|e| anyhow::anyhow!(e))?;
                        let target = psadiag_transport::EcuTarget {
                            tx_id: profile.tx_id.clone(),
                            rx_id: profile.rx_id.clone(),
                            protocol: profile.protocol.parse().unwrap_or(psadiag_transport::ProtocolKind::Uds),
                            bus: psadiag_transport::BusKind::Diag,
                            lin_id: profile.lin_id.clone(),
                            target: None,
                            dialog_type: None,
                        };
                        RpcRequest { id: Some("repl".to_string()), req: Req::ClearDtcs { target, confirmed: true } }
                    }
                    Some(&"clear-all") => {
                        let confirmed = parts.iter().any(|&p| p == "--yes" || p == "-y");
                        if !confirmed {
                            eprintln!("Must confirm with --yes");
                            return Ok(());
                        }
                        RpcRequest { id: Some("repl".to_string()), req: Req::ClearAllDtcs { bus: None, confirmed: true } }
                    }
                    Some(&"freeze") => {
                        if parts.len() < 4 {
                            eprintln!("Usage: dtc freeze <ecu> <code>");
                            return Ok(());
                        }
                        let ecu = parts[2];
                        let code = parts[3];
                        let profile = self.db.load_ecu_profile(ecu, None).map_err(|e| anyhow::anyhow!(e))?;
                        let target = psadiag_transport::EcuTarget {
                            tx_id: profile.tx_id.clone(),
                            rx_id: profile.rx_id.clone(),
                            protocol: profile.protocol.parse().unwrap_or(psadiag_transport::ProtocolKind::Uds),
                            bus: psadiag_transport::BusKind::Diag,
                            lin_id: profile.lin_id.clone(),
                            target: None,
                            dialog_type: None,
                        };
                        RpcRequest { id: Some("repl".to_string()), req: Req::ReadDtcSnapshot { target, dtc_code: code.to_string() } }
                    }
                    Some(&"bsi-log") => {
                        RpcRequest { id: Some("repl".to_string()), req: Req::ReadBsiFaultLog }
                    }
                    _ => {
                        eprintln!("Usage: dtc read|clear|clear-all|freeze|bsi-log <ecu> [code] [--yes]");
                        return Ok(());
                    }
                }
            }
            "zones" => {
                if parts.get(1) == Some(&"read") {
                    if parts.len() < 3 {
                        eprintln!("Usage: zones read <ecu> [zone]");
                        return Ok(());
                    }
                    let ecu = parts[2];
                    let zones = parts.get(3).map(|s| vec![s.to_string()]);
                    RpcRequest { id: Some("repl".to_string()), req: Req::ReadZones { ecu_profile: ecu.to_string(), zones, bus: None } }
                } else {
                    eprintln!("Usage: zones read <ecu> [zone]");
                    return Ok(());
                }
            }
            "live" => {
                if parts.len() < 2 {
                    eprintln!("Usage: live <ecu> <params...>");
                    return Ok(());
                }
                let ecu = parts[1];
                let param_ids: Vec<String> = parts[2..].iter().map(|s| s.to_string()).collect();
                if param_ids.is_empty() {
                    eprintln!("Usage: live <ecu> <params...>");
                    return Ok(());
                }
                let _profile = self.db.load_ecu_profile(ecu, None).map_err(|e| anyhow::anyhow!(e))?;
                RpcRequest { id: Some("repl".to_string()), req: Req::ReadLiveOnce { param_ids } }
            }
            "actuator" => {
                if parts.get(1) == Some(&"run") {
                    if parts.len() < 3 {
                        eprintln!("Usage: actuator run <id> --yes");
                        return Ok(());
                    }
                    let id = parts[2];
                    let confirmed = parts.iter().any(|&p| p == "--yes" || p == "-y");
                    if !confirmed {
                        eprintln!("Must confirm with --yes");
                        return Ok(());
                    }
                    RpcRequest { id: Some("repl".to_string()), req: Req::RunActuator { actuator_id: id.to_string(), duration_secs: None, confirmed: true } }
                } else {
                    eprintln!("Usage: actuator run <id> --yes");
                    return Ok(());
                }
            }
            "routine" => {
                if parts.get(1) == Some(&"run") {
                    if parts.len() < 3 {
                        eprintln!("Usage: routine run <id> --yes");
                        return Ok(());
                    }
                    let id = parts[2];
                    let confirmed = parts.iter().any(|&p| p == "--yes" || p == "-y");
                    if !confirmed {
                        eprintln!("Must confirm with --yes");
                        return Ok(());
                    }
                    RpcRequest { id: Some("repl".to_string()), req: Req::RunRoutine { routine_id: id.to_string(), key: None, arg_hex: None, confirmed: true } }
                } else {
                    eprintln!("Usage: routine run <id> --yes");
                    return Ok(());
                }
            }
            "pin" => {
                if parts.get(1) == Some(&"sniff") {
                    RpcRequest { id: Some("repl".to_string()), req: Req::SniffPin { duration_ms: 3000 } }
                } else {
                    eprintln!("Usage: pin sniff");
                    return Ok(());
                }
            }
            "sniff" => {
                let filter = parts.get(1).and_then(|s| {
                    s.split(',').map(|id| u16::from_str_radix(id, 16).ok()).collect::<Option<Vec<_>>>()
                }).unwrap_or_default();
                RpcRequest { id: Some("repl".to_string()), req: Req::SniffCan { filter_ids: filter, duration_ms: 3000 } }
            }
            "reset" => {
                if parts.len() < 2 {
                    eprintln!("Usage: reset <ecu> --yes");
                    return Ok(());
                }
                let ecu = parts[1];
                let confirmed = parts.iter().any(|&p| p == "--yes" || p == "-y");
                if !confirmed {
                    eprintln!("Must confirm with --yes");
                    return Ok(());
                }
                let profile = self.db.load_ecu_profile(ecu, None).map_err(|e| anyhow::anyhow!(e))?;
                let target = psadiag_transport::EcuTarget {
                    tx_id: profile.tx_id.clone(),
                    rx_id: profile.rx_id.clone(),
                    protocol: profile.protocol.parse().unwrap_or(psadiag_transport::ProtocolKind::Uds),
                    bus: psadiag_transport::BusKind::Diag,
                    lin_id: profile.lin_id.clone(),
                    target: None,
                    dialog_type: None,
                };
                RpcRequest { id: Some("repl".to_string()), req: Req::ResetEcu { target, reset_type: "soft".to_string(), ecu_name: Some(ecu.to_string()), confirmed: true } }
            }
            "raw" => {
                if parts.len() < 3 {
                    eprintln!("Usage: raw <ecu> <hex>");
                    return Ok(());
                }
                let ecu = parts[1];
                let profile = self.db.load_ecu_profile(ecu, None).ok();
                let target = profile.map(|p| psadiag_transport::EcuTarget {
                    tx_id: p.tx_id.clone(),
                    rx_id: p.rx_id.clone(),
                    protocol: p.protocol.parse().unwrap_or(psadiag_transport::ProtocolKind::Uds),
                    bus: psadiag_transport::BusKind::Diag,
                    lin_id: p.lin_id.clone(),
                    target: None,
                    dialog_type: None,
                });
                RpcRequest { id: Some("repl".to_string()), req: Req::RawCommand { target, command_hex: parts[2].to_string() } }
            }
            _ => {
                eprintln!("Unknown command: {}. Type 'help' for commands.", parts[0]);
                return Ok(());
            }
        };

        let _op_id = self.backend.submit(request.req)?;
        let event_rx = self.backend.events();

        while let Ok(resp) = event_rx.recv() {
            let is_final = resp.is_final();
            self.print_response(&RpcResponse {
                id: request.id.clone(),
                resp,
            });

            if is_final {
                break;
            }
        }

        Ok(())
    }

    fn print_response(&self, response: &RpcResponse) {
        match self.pretty {
            true => {
                if let Ok(json) = serde_json::to_string_pretty(response) {
                    println!("{}", json);
                }
            }
            false => {
                if let Ok(json) = serde_json::to_string(response) {
                    println!("{}", json);
                }
            }
        }
    }
}

trait RespExt {
    fn is_final(&self) -> bool;
}

impl RespExt for Resp {
    fn is_final(&self) -> bool {
        matches!(
            self,
            Resp::ScanComplete { .. }
                | Resp::ZonesRead { .. }
                | Resp::ZonesWritten { .. }
                | Resp::LiveDone { .. }
                | Resp::RoutineDone { .. }
                | Resp::FlashDone { .. }
                | Resp::KeyDone { .. }
                | Resp::PinDone { .. }
                | Resp::SniffDone { .. }
                | Resp::Cancelled { .. }
                | Resp::Error { .. }
                | Resp::Pong
                | Resp::Devices(_)
                | Resp::Connected(_)
                | Resp::Disconnected
                | Resp::AdapterInfo(_)
                | Resp::EcuList(_)
                | Resp::VehicleInfo(_)
                | Resp::Dtcs(_)
                | Resp::DtcsCleared { .. }
                | Resp::ActuatorDone(_)
                | Resp::EcuResetDone { .. }
                | Resp::FlashInspected(_)
                | Resp::RawResult(_)
                | Resp::Log { .. }
                | Resp::AllDtcsCleared { .. }
                | Resp::EcuIdent(_)
                | Resp::DtcSnapshot(_)
                | Resp::BsiFaultLog(_)
        )
    }
}