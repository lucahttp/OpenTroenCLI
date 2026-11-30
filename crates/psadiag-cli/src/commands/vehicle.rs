use crate::commands::{AppContext, exit_code_from_error};
use crate::output::{print_output, print_error};
use psadiag_core::{Req, Resp};
use anyhow::Result;

pub async fn run(ctx: &mut AppContext, opr: Option<String>) -> Result<i32> {
    ctx.ensure_connected().await?;

    let req = Req::VehicleInfo { opr };
    let response = ctx.submit_and_wait(req).await?;

    match response {
        Resp::VehicleInfo(info) => {
            print_output(&info, ctx.output_format())?;
            Ok(0)
        }
        Resp::Error { message, code, .. } => {
            print_error(&message);
            exit_code_from_error(code)
        }
        _ => {
            print_error("Unexpected response from vehicle info");
            Ok(1)
        }
    }
}