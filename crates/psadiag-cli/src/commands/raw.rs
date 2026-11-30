use crate::commands::{AppContext, build_ecu_target, exit_code_from_error};
use crate::output::{print_output, print_error};
use psadiag_core::{Req, Resp};
use anyhow::Result;

pub async fn run(ctx: &mut AppContext, ecu: &str, command: &str) -> Result<i32> {
    let i18n = crate::i18n();
    ctx.ensure_connected().await?;
    
    let target = build_ecu_target(&ctx.db.load_ecu_profile(ecu, None)?, ctx.cli.bus, ctx.cli.protocol)?;
    
    let req = Req::RawCommand {
        target: Some(target),
        command_hex: command.to_uppercase(),
    };
    
    let response = ctx.submit_and_wait(req).await?;
    
    match response {
        Resp::RawResult(result) => {
            print_output(&result, ctx.output_format())?;
            
            if let Some((nrc_code, _)) = result.nrc {
                if nrc_code != 0 {
                    return Ok(4);
                }
            }
            Ok(0)
        }
        Resp::Error { message, code, .. } => {
            print_error(&i18n.t_args("raw-error", &[("error", &message)]));
            exit_code_from_error(code)
        }
        _ => {
            print_error("Unexpected response from raw command");
            Ok(1)
        }
    }
}