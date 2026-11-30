use crate::commands::{AppContext, exit_code_from_error};
use crate::output::{print_info, print_error};
use anyhow::Result;
use psadiag_core::{Req, Resp};
use psadiag_transport::{TransportConfig, TransportKind};

pub async fn run(ctx: &mut AppContext) -> Result<i32> {
    let i18n = ctx.i18n();

    let transport_kind = ctx.cli.transport.unwrap_or(TransportKind::Sim);
    let port = ctx.cli.port.clone();
    let baud = ctx.cli.baud;
    let awroot = ctx.cli.awroot.clone();
    let vci_dll = ctx.cli.vci_dll.clone();
    let vci_bridge = ctx.cli.vci_bridge.clone();
    let assets_dir = ctx.cli.assets_dir.clone();
    let url = ctx.cli.url.clone();

    let config = TransportConfig {
        kind: transport_kind,
        port,
        baud,
        url,
        awroot,
        vci_dll,
        vci_bridge_bin: vci_bridge,
        assets_dir,
        isotp_mode: None,
        timeout_ms: ctx.cli.timeout * 1000,
    };

    let req = Req::Connect(config);
    let response = ctx.submit_and_wait(req).await?;
    
    match response {
        Resp::Connected(adapter_info) => {
            print_info(&i18n.t_args(
                "connect-success",
                &[
                    ("name", &adapter_info.name),
                    ("kind", &format!("{:?}", adapter_info.kind)),
                    ("firmware", adapter_info.firmware.as_deref().unwrap_or("unknown")),
                ],
            ));
            
            ctx.connected = true;
            Ok(0)
        }
        Resp::Error { message, code, .. } => {
            print_error(&i18n.t_args("connect-error", &[("error", &message)]));
            exit_code_from_error(code)
        }
        _ => {
            print_error("Unexpected response from connect");
            Ok(1)
        }
    }
}