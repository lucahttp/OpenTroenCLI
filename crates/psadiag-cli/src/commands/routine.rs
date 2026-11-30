use crate::commands::{AppContext, exit_code_from_error};
use crate::output::{print_output, print_info, print_error};
use psadiag_core::{Req, Resp};
use anyhow::Result;
use crate::cli::RoutineSubCommands;
use psadiag_db;

pub async fn run(ctx: &mut AppContext, cmd: crate::cli::RoutineCommands) -> Result<i32> {
    let i18n = crate::i18n();

    match cmd.command {
        RoutineSubCommands::List => {
            print_output(&psadiag_db::builtin_routines(), ctx.output_format())?;
            Ok(0)
        }
        RoutineSubCommands::Run { id, key, arg } => {
            if ctx.dry_run() {
                print_info(&i18n.t("safety-dry-run-notice"));
                print_info(&i18n.t_args("routine-dry-run", &[("id", &id)]));
                return Ok(0);
            }

            if !ctx.confirmed() {
                print_error(&i18n.t("safety-confirm-required"));
                return Ok(5);
            }

            ctx.ensure_connected().await?;

            let req = Req::RunRoutine {
                routine_id: id.clone(),
                key,
                arg_hex: arg,
                confirmed: true,
            };

            let response = ctx.submit_and_wait(req).await?;

            match response {
                Resp::RoutineDone { result, .. } => {
                    print_info(&i18n.t_args("routine-complete", &[("outcome", &result.outcome)]));
                    print_output(&result, ctx.output_format())?;

                    if result.ok {
                        Ok(0)
                    } else {
                        Ok(4)
                    }
                }
                Resp::Error { message, code, .. } => {
                    print_error(&i18n.t_args("routine-error", &[("error", &message)]));
                    exit_code_from_error(code)
                }
                _ => {
                    print_error("Unexpected response from routine");
                    Ok(1)
                }
            }
        }
    }
}