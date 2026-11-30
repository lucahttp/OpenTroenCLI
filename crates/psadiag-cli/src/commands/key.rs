use crate::commands::{AppContext, build_ecu_target, exit_code_from_error};
use crate::output::{print_output, print_error};
use psadiag_core::{Req, Resp};
use anyhow::Result;
use crate::cli::KeySubCommands;
use psadiag_proto::seedkey::compute_response;
use serde::Serialize;

#[derive(Serialize)]
struct CalcOutput {
    seed: String,
    pin: String,
    response: String,
}

pub async fn run(ctx: &mut AppContext, cmd: crate::cli::KeyCommands) -> Result<i32> {
    let i18n = crate::i18n();

    match cmd.command {
        KeySubCommands::Calc { seed, pin } => {
            let seed_val = u32::from_str_radix(seed.trim_start_matches("0x").trim_start_matches("0X"), 16)?;
            let pin_val = u16::from_str_radix(pin.trim_start_matches("0x").trim_start_matches("0X"), 16)?;
            let resp = compute_response(pin_val, seed_val);
            let output = CalcOutput {
                seed: format!("{:08X}", seed_val),
                pin: format!("{:04X}", pin_val),
                response: format!("{:08X}", resp),
            };
            print_output(&output, ctx.output_format())?;
            Ok(0)
        }
        KeySubCommands::Recover { ecu, start, end, max_rounds } => {
            ctx.ensure_connected().await?;
            
            let start_key = start.as_ref().map(|s| u16::from_str_radix(s.trim_start_matches("0x").trim_start_matches("0X"), 16)).transpose()?;
            let end_key = end.as_ref().map(|s| u16::from_str_radix(s.trim_start_matches("0x").trim_start_matches("0X"), 16)).transpose()?;
            
            let target = build_ecu_target(&ctx.db.load_ecu_profile(&ecu, None)?, ctx.cli.bus, ctx.cli.protocol)?;
            
            let req = Req::RecoverKey {
                target,
                start_key,
                end_key,
                max_rounds,
            };
            
            let response = ctx.submit_and_wait(req).await?;
            
            match response {
                Resp::KeyDone { result, .. } => {
                    print_error(&i18n.t_args("key-recovery-complete", &[("found", &result.confirmed_keys.len().to_string())]));
                    print_output(&result, ctx.output_format())?;
                    
                    if result.confirmed_keys.is_empty() {
                        Ok(4)
                    } else {
                        Ok(0)
                    }
                }
                Resp::Error { message, code, .. } => {
                    print_error(&i18n.t_args("key-recovery-error", &[("error", &message)]));
                    exit_code_from_error(code)
                }
                _ => {
                    print_error("Unexpected response from key recovery");
                    Ok(1)
                }
            }
        }
    }
}