use crate::commands::{AppContext, exit_code_from_error};
use crate::output::{print_output, print_info, print_error};
use psadiag_core::{Req, Resp};
use anyhow::Result;
use crate::cli::ActuatorSubCommands;
use psadiag_db;

pub async fn run(ctx: &mut AppContext, cmd: crate::cli::ActuatorCommands) -> Result<i32> {
    let i18n = crate::i18n();

    match cmd.command {
        ActuatorSubCommands::List => {
            print_output(&psadiag_db::builtin_actuators(), ctx.output_format())?;
            Ok(0)
        }
        ActuatorSubCommands::Run { id, duration } => {
            if ctx.dry_run() {
                print_info(&i18n.t("safety-dry-run-notice"));
                print_info(&i18n.t_args("actuator-dry-run", &[("id", &id)]));
                return Ok(0);
            }
            
            if !ctx.confirmed() {
                print_error(&i18n.t("safety-confirm-required"));
                return Ok(5);
            }

            ctx.ensure_connected().await?;

            let req = Req::RunActuator {
                actuator_id: id.clone(),
                duration_secs: duration,
                confirmed: true,
            };
            
            let response = ctx.submit_and_wait(req).await?;
            
            match response {
                Resp::ActuatorDone(result) => {
                    print_info(&i18n.t_args("actuator-complete", &[("activated", &result.activated.to_string())]));
                    print_output(&result, ctx.output_format())?;
                    
                    if result.activated {
                        Ok(0)
                    } else {
                        Ok(4)
                    }
                }
                Resp::Error { message, code, .. } => {
                    print_error(&i18n.t_args("actuator-error", &[("error", &message)]));
                    exit_code_from_error(code)
                }
                _ => {
                    print_error("Unexpected response from actuator");
                    Ok(1)
                }
            }
        }
    }
}