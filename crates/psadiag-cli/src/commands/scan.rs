use crate::commands::{AppContext, exit_code_from_error};
use crate::output::{print_output, print_info, print_error};
use psadiag_core::{Req, Resp};
use anyhow::Result;

pub async fn run(ctx: &mut AppContext) -> Result<i32> {
    let i18n = crate::i18n();
    let output_format = ctx.output_format();

    ctx.ensure_connected().await?;

    let req = Req::GlobalScan { bus: ctx.cli.bus.map(|b| b.as_str().to_string()) };
    
    let response = ctx.submit_and_wait(req).await?;
    
    match response {
        Resp::ScanComplete { report, .. } => {
            print_info(&i18n.t_args("scan-complete", &[("count", &report.present_count.to_string())]));
            print_output(&report, output_format)?;
            Ok(0)
        }
        Resp::Error { message, code, .. } => {
            print_error(&i18n.t_args("scan-error", &[("error", &message)]));
            exit_code_from_error(code)
        }
        _ => {
            print_error("Unexpected response from scan");
            Ok(1)
        }
    }
}