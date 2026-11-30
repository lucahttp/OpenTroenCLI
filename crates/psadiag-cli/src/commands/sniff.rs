use crate::commands::{AppContext, exit_code_from_error};
use crate::output::{print_output, print_error};
use psadiag_core::{Req, Resp};
use anyhow::Result;

pub async fn run(ctx: &mut AppContext, filter: Option<String>, duration_ms: u64) -> Result<i32> {
    ctx.ensure_connected().await?;

    let filter_ids = if let Some(f) = filter {
        f.split(',')
            .map(|s| s.trim().trim_start_matches("0x").trim_start_matches("0X"))
            .filter(|s| !s.is_empty())
            .map(|s| u16::from_str_radix(s, 16).unwrap_or(0))
            .collect()
    } else {
        Vec::new()
    };

    let req = Req::SniffCan { filter_ids, duration_ms };
    let response = ctx.submit_and_wait(req).await?;

    match response {
        Resp::SniffDone { summary, .. } => {
            print_output(&summary, ctx.output_format())?;
            Ok(0)
        }
        Resp::Error { message, code, .. } => {
            print_error(&message);
            exit_code_from_error(code)
        }
        _ => {
            print_error("Unexpected response from CAN sniff");
            Ok(1)
        }
    }
}