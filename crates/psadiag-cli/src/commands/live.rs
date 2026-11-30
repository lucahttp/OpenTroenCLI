use crate::commands::{AppContext, exit_code_from_error};
use crate::output::{print_output, print_error};
use psadiag_core::{Req, Resp};
use anyhow::Result;
use crate::cli::LiveSubCommands;
use psadiag_db;
use serde::Serialize;
use std::io::BufWriter;
use std::fs::File;
use csv;

#[derive(Serialize)]
pub struct LiveOutput {
    pub id: String,
    pub name: String,
    pub category: String,
    pub value: f64,
    pub unit: String,
    pub raw_hex: String,
}

pub async fn run(ctx: &mut AppContext, cmd: crate::cli::LiveCommands) -> Result<i32> {
    let i18n = crate::i18n();
    let output_format = ctx.output_format();

    match cmd.command {
        LiveSubCommands::List => {
            let params = psadiag_db::builtin_live_params();
            print_output(&params, output_format)?;
            Ok(0)
        }
        LiveSubCommands::Once { ecu: _, param } => {
            ctx.ensure_connected().await?;

            let param_ids: Vec<String> = param.map(|p| p.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()).unwrap_or_default();

            let req = Req::ReadLiveOnce { param_ids };

            let response = ctx.submit_and_wait(req).await?;

            match response {
                Resp::LiveSamples { samples, .. } => {
                    let outputs: Vec<LiveOutput> = samples.iter().map(|s| LiveOutput {
                        id: s.id.clone(),
                        name: s.name.clone(),
                        category: s.category.clone(),
                        value: s.value,
                        unit: s.unit.clone(),
                        raw_hex: s.raw_hex.clone(),
                    }).collect();

                    print_output(&outputs, output_format)?;
                    Ok(0)
                }
                Resp::Error { message, code, .. } => {
                    print_error(&i18n.t_args("live-read-error", &[("error", &message)]));
                    exit_code_from_error(code)
                }
                _ => {
                    print_error("Unexpected response from live read");
                    Ok(1)
                }
            }
        }
        LiveSubCommands::Watch { ecu: _, param, interval, count, out } => {
            ctx.ensure_connected().await?;

            let param_ids: Vec<String> = param.map(|p| p.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()).unwrap_or_default();

            let op_id = ctx.backend.submit(Req::StartLiveWatch { param_ids, interval_ms: interval, max_samples: count })?;
            let event_rx = ctx.backend.events();

            let mut csv_writer: Option<csv::Writer<BufWriter<File>>> = None;
            if let Some(path) = out {
                let file = File::create(&path)?;
                let mut writer = csv::Writer::from_writer(BufWriter::new(file));
                writer.write_record(&["timestamp_ms", "id", "name", "category", "value", "unit", "raw_hex"])?;
                writer.flush()?;
                csv_writer = Some(writer);
            }

            while let Ok(resp) = event_rx.recv() {
                match resp {
                    Resp::LiveSamples { op_id: pid, samples } if pid == op_id => {
                        let outputs: Vec<LiveOutput> = samples.iter().map(|s| LiveOutput {
                            id: s.id.clone(),
                            name: s.name.clone(),
                            category: s.category.clone(),
                            value: s.value,
                            unit: s.unit.clone(),
                            raw_hex: s.raw_hex.clone(),
                        }).collect();
                        print_output(&outputs, output_format)?;

                        if let Some(ref mut writer) = csv_writer {
                            for s in &samples {
                                writer.write_record(&[
                                    &s.timestamp_ms.to_string(),
                                    &s.id,
                                    &s.name,
                                    &s.category,
                                    &s.value.to_string(),
                                    &s.unit,
                                    &s.raw_hex,
                                ])?;
                            }
                            writer.flush()?;
                        }
                    }
                    Resp::LiveDone { op_id: pid, .. } if pid == op_id => {
                        return Ok(0);
                    }
                    Resp::Error { op_id: Some(pid), message, code } if pid == op_id => {
                        print_error(&i18n.t_args("live-watch-error", &[("error", &message)]));
                        return exit_code_from_error(code);
                    }
                    _ => {}
                }
            }
            Ok(0)
        }
    }
}