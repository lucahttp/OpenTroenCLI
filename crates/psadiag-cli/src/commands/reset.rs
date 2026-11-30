use crate::commands::{AppContext, build_ecu_target, exit_code_from_error};
use crate::output::{print_info, print_error};
use psadiag_core::{Req, Resp};
use anyhow::Result;
use crate::cli::{ResetSubCommands, ResetType as CliResetType};

pub async fn run(ctx: &mut AppContext, cmd: crate::cli::ResetCommands) -> Result<i32> {
    let i18n = crate::i18n();

    match cmd.command {
        ResetSubCommands::Ecu { ecu, r#type } => {
            if ctx.dry_run() {
                print_info(&i18n.t("safety-dry-run-notice"));
                print_info(&i18n.t_args("reset-dry-run", &[("ecu", &ecu), ("type", &format!("{:?}", r#type))]));
                return Ok(0);
            }
            
            if !ctx.confirmed() {
                print_error(&i18n.t("safety-confirm-required"));
                return Ok(5);
            }

            ctx.ensure_connected().await?;
            
            let target = build_ecu_target(&ctx.db.load_ecu_profile(&ecu, None)?, ctx.cli.bus, ctx.cli.protocol)?;
            
            let reset_type = match r#type {
                CliResetType::Hard => "hard".to_string(),
                CliResetType::Soft => "soft".to_string(),
                CliResetType::KeyOffOn => "key".to_string(),
            };
            
            let req = Req::ResetEcu {
                target,
                reset_type,
                ecu_name: Some(ecu),
                confirmed: true,
            };
            
            let response = ctx.submit_and_wait(req).await?;
            
            match response {
                Resp::EcuResetDone { ok, response } => {
                    print_info(&i18n.t_args("reset-complete", &[("success", &ok.to_string()), ("response", &response)]));
                    
                    if ok {
                        Ok(0)
                    } else {
                        Ok(4)
                    }
                }
                Resp::Error { message, code, .. } => {
                    print_error(&i18n.t_args("reset-error", &[("error", &message)]));
                    exit_code_from_error(code)
                }
                _ => {
                    print_error("Unexpected response from reset");
                    Ok(1)
                }
            }
        }
    }
}