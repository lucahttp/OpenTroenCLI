use crate::commands::{AppContext, exit_code_from_error};
use crate::output::{print_output, print_error};
use psadiag_core::{Req, Resp};
use psadiag_proto::pin::Pin;
use psadiag_proto::hexutil::{hex_to_bytes, bytes_to_hex};
use anyhow::Result;
use serde::Serialize;

#[derive(Serialize)]
struct PinCalcOutput {
    pin: String,
    challenge: String,
    response: String,
}

pub async fn run(ctx: &mut AppContext, cmd: crate::cli::PinCommands) -> Result<i32> {
    match cmd.command {
        crate::cli::PinSubCommands::Sniff { duration_ms } => {
            ctx.ensure_connected().await?;

            let req = Req::SniffPin { duration_ms };
            let response = ctx.submit_and_wait(req).await?;

            match response {
                Resp::PinDone { result, .. } => {
                    print_output(&result, ctx.output_format())?;
                    Ok(if result.candidates.is_empty() { 4 } else { 0 })
                }
                Resp::Error { message, code, .. } => {
                    print_error(&message);
                    exit_code_from_error(code)
                }
                _ => {
                    print_error("Unexpected response from pin sniff");
                    Ok(1)
                }
            }
        }
        crate::cli::PinSubCommands::Calc { pin, challenge } => {
            let pin_val = Pin::from_str(&pin)?;
            let challenge_bytes = hex_to_bytes(&challenge)?;
            let response_bytes = psadiag_proto::pin::compute_pin_response(&pin_val, &challenge_bytes);
            let response_hex = bytes_to_hex(&response_bytes);

            let output = PinCalcOutput {
                pin: pin_val.as_str().to_string(),
                challenge: challenge.to_uppercase(),
                response: response_hex,
            };

            print_output(&output, ctx.output_format())?;
            Ok(0)
        }
    }
}