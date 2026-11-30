use psadiag_vci32::dll::{MockVciBackend, RealVciDll, VciBackend};
use psadiag_vci32::{protocol::BridgeCommand, VciBridgeSession};
use std::io::{self, BufRead, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let mut dll_path = None;
    let mut awroot = None;
    let mut use_mock = false;

    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--dll" => {
                i += 1;
                if i < args.len() {
                    dll_path = Some(args[i].clone());
                }
            }
            "--awroot" => {
                i += 1;
                if i < args.len() {
                    awroot = Some(args[i].clone());
                }
            }
            "--mock" => {
                use_mock = true;
            }
            _ => {}
        }
        i += 1;
    }

    let backend: Box<dyn VciBackend> = if use_mock {
        Box::new(MockVciBackend::new())
    } else {
        let dll = dll_path.ok_or("--dll required when not using --mock")?;
        let aw = awroot.ok_or("--awroot required when not using --mock")?;
        Box::new(RealVciDll::new(&dll, &aw)?)
    };

    let mut session = VciBridgeSession::new(backend);
    let stdin = io::stdin();
    let mut stdout = io::stdout();

    for line in stdin.lock().lines() {
        let line = line?;
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let cmd: BridgeCommand = match serde_json::from_str(line) {
            Ok(c) => c,
            Err(e) => {
                let resp = psadiag_vci32::protocol::BridgeResponse {
                    command: "error".to_string(),
                    data: serde_json::json!({ "error": format!("Invalid JSON: {}", e) }),
                };
                writeln!(stdout, "{}", serde_json::to_string(&resp)?)?;
                stdout.flush()?;
                continue;
            }
        };
        let (resp, should_quit) = session.handle_command(cmd);
        writeln!(stdout, "{}", serde_json::to_string(&resp)?)?;
        stdout.flush()?;
        if should_quit {
            break;
        }
    }
    Ok(())
}