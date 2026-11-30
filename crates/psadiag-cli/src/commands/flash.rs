use crate::commands::{AppContext, build_ecu_target, exit_code_from_error};
use crate::output::{print_output, print_info, print_error};
use psadiag_core::{Req, Resp};
use anyhow::Result;
use crate::cli::FlashSubCommands;

pub async fn run(ctx: &mut AppContext, cmd: crate::cli::FlashCommands) -> Result<i32> {
    let i18n = crate::i18n();

    match cmd.command {
        FlashSubCommands::Inspect { file } => {
            let req = Req::InspectFlash { path: file.clone() };
            
            let response = ctx.submit_and_wait(req).await?;
            
            match response {
                Resp::FlashInspected(inspection) => {
                    print_output(&inspection, ctx.output_format())?;
                    
                    if inspection.valid {
                        Ok(0)
                    } else {
                        Ok(1)
                    }
                }
                Resp::Error { message, code, .. } => {
                    print_error(&i18n.t_args("flash-inspect-error", &[("error", &message)]));
                    exit_code_from_error(code)
                }
                _ => {
                    print_error("Unexpected response from flash inspect");
                    Ok(1)
                }
            }
        }
        FlashSubCommands::Write { ecu, file, i_know_what_i_am_doing } => {
            if ctx.dry_run() {
                print_info(&i18n.t("safety-dry-run-notice"));
                print_info(&i18n.t_args("flash-write-dry-run", &[("ecu", &ecu), ("file", &file)]));
                return Ok(0);
            }
            
            if !i_know_what_i_am_doing {
                print_error(&i18n.t("flash-confirm-required"));
                return Ok(5);
            }
            
            if !ctx.confirmed() {
                print_error(&i18n.t("safety-confirm-required"));
                return Ok(5);
            }

            ctx.ensure_connected().await?;
            
            let target = build_ecu_target(&ctx.db.load_ecu_profile(&ecu, None)?, ctx.cli.bus, ctx.cli.protocol)?;
            
            let req = Req::FlashEcu {
                target,
                path: file.clone(),
                dry_run: false,
                confirmed: true,
            };
            
            let response = ctx.submit_and_wait(req).await?;
            
            match response {
                Resp::FlashDone { result, .. } => {
                    print_info(&i18n.t_args("flash-complete", &[("success", &result.ok.to_string()), ("message", &result.message)]));
                    print_output(&result, ctx.output_format())?;
                    
                    if result.ok {
                        Ok(0)
                    } else {
                        Ok(4)
                    }
                }
                Resp::Error { message, code, .. } => {
                    print_error(&i18n.t_args("flash-write-error", &[("error", &message)]));
                    exit_code_from_error(code)
                }
                _ => {
                    print_error("Unexpected response from flash write");
                    Ok(1)
                }
            }
        }
    }
}