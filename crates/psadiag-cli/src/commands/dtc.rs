use crate::commands::{AppContext, build_ecu_target, exit_code_from_error};
use crate::output::{print_output, print_info, print_error};
use psadiag_core::{Req, Resp};
use anyhow::Result;
use crate::cli::DtcSubCommands;
use psadiag_transport::ProtocolKind;
use serde::Serialize;

#[derive(Serialize)]
pub struct DtcOutput {
    pub code: String,
    pub description: String,
    pub status: String,
    pub confirmed: bool,
    pub pending: bool,
    pub active: bool,
    pub mil: bool,
}

pub async fn run(ctx: &mut AppContext, cmd: crate::cli::DtcCommands) -> Result<i32> {
    let i18n = crate::i18n();
    let output_format = ctx.output_format();

    match cmd.command {
        DtcSubCommands::Read { ecu, family } => {
            ctx.ensure_connected().await?;

            let profile = ctx.db.load_ecu_profile(&ecu, None)?;
            let target = build_ecu_target(&profile, ctx.cli.bus, ctx.cli.protocol)?;

            let req = Req::ReadDtcs {
                target,
                dtc_family: family.or_else(|| profile.dtc_lookup.clone()),
            };

            let response = ctx.submit_and_wait(req).await?;

            match response {
                Resp::Dtcs(report) => {
                    let dtc_outputs: Vec<DtcOutput> = report.dtcs.iter().map(|d| DtcOutput {
                        code: d.code.clone(),
                        description: d.description.clone(),
                        status: if d.status_flags.is_empty() {
                            d.status_byte.clone()
                        } else {
                            d.status_flags.join(", ")
                        },
                        confirmed: d.confirmed,
                        pending: d.pending,
                        active: d.active,
                        mil: d.mil,
                    }).collect();

                    print_info(&i18n.t_args("dtc-count", &[("count", &dtc_outputs.len().to_string())]));
                    print_output(&dtc_outputs, output_format)?;
                    Ok(0)
                }
                Resp::Error { message, code, .. } => {
                    print_error(&i18n.t_args("dtc-read-error", &[("error", &message)]));
                    exit_code_from_error(code)
                }
                _ => {
                    print_error("Unexpected response from DTC read");
                    Ok(1)
                }
            }
        }
        DtcSubCommands::Clear { ecu } => {
            if ctx.dry_run() {
                print_info(&i18n.t("safety-dry-run-notice"));
                print_info(&i18n.t_args("dtc-clear-dry-run", &[("ecu", &ecu)]));
                return Ok(0);
            }
            if !ctx.confirmed() {
                print_error(&i18n.t("safety-confirm-required"));
                return Ok(5);
            }

            let profile = ctx.db.load_ecu_profile(&ecu, None)?;
            let target = build_ecu_target(&profile, ctx.cli.bus, ctx.cli.protocol)?;

            let req = Req::ClearDtcs {
                target,
                confirmed: true,
            };

            ctx.ensure_connected().await?;
            let response = ctx.submit_and_wait(req).await?;

            match response {
                Resp::DtcsCleared { ok } => {
                    if ok {
                        print_info(&i18n.t("dtc-cleared-success"));
                        Ok(0)
                    } else {
                        print_error(&i18n.t("dtc-clear-failed"));
                        Ok(4)
                    }
                }
                Resp::Error { message, code, .. } => {
                    print_error(&i18n.t_args("dtc-clear-error", &[("error", &message)]));
                    exit_code_from_error(code)
                }
                _ => {
                    print_error("Unexpected response from DTC clear");
                    Ok(1)
                }
            }
        }
        DtcSubCommands::Decode { hex, family } => {
            let proto = ctx.cli.protocol.unwrap_or(ProtocolKind::Uds);
            let dtcs = psadiag_core::decode_dtc_hex(&hex, proto, &ctx.db, family.as_deref());
            print_output(&dtcs, output_format)?;
            Ok(0)
        }
        DtcSubCommands::ClearAll => {
            if ctx.dry_run() {
                print_info(&i18n.t("safety-dry-run-notice"));
                return Ok(0);
            }
            if !ctx.confirmed() {
                print_error(&i18n.t("safety-confirm-required"));
                return Ok(5);
            }

            ctx.ensure_connected().await?;

            let req = Req::ClearAllDtcs {
                bus: ctx.cli.bus.map(|b| b.as_str().to_string()),
                confirmed: true,
            };

            let response = ctx.submit_and_wait(req).await?;

            match response {
                Resp::Error { message, code, .. } => {
                    print_error(&i18n.t_args("dtc-clear-all-error", &[("error", &message)]));
                    exit_code_from_error(code)
                }
                Resp::AllDtcsCleared { report, .. } => {
                    print_output(&report, output_format)?;
                    Ok(if report.failed_count > 0 { 4 } else { 0 })
                }
                _ => {
                    print_error("Unexpected response from ClearAll DTCs");
                    Ok(1)
                }
            }
        }
        DtcSubCommands::FreezeFrame { ecu, code } => {
            ctx.ensure_connected().await?;

            let profile = ctx.db.load_ecu_profile(&ecu, None)?;
            let target = build_ecu_target(&profile, ctx.cli.bus, ctx.cli.protocol)?;

            let req = Req::ReadDtcSnapshot {
                target,
                dtc_code: code,
            };

            let response = ctx.submit_and_wait(req).await?;

            match response {
                Resp::DtcSnapshot(snap) => {
                    print_output(&snap, output_format)?;
                    Ok(0)
                }
                Resp::Error { message, code, .. } => {
                    print_error(&i18n.t_args("dtc-freeze-frame-error", &[("error", &message)]));
                    exit_code_from_error(code)
                }
                _ => {
                    print_error("Unexpected response from DTC freeze frame");
                    Ok(1)
                }
            }
        }
        DtcSubCommands::BsiLog => {
            ctx.ensure_connected().await?;

            let req = Req::ReadBsiFaultLog;
            let response = ctx.submit_and_wait(req).await?;

            match response {
                Resp::BsiFaultLog(log) => {
                    print_output(&log, output_format)?;
                    Ok(0)
                }
                Resp::Error { message, code, .. } => {
                    print_error(&i18n.t_args("bsi-log-error", &[("error", &message)]));
                    exit_code_from_error(code)
                }
                _ => {
                    print_error("Unexpected response from BSI fault log");
                    Ok(1)
                }
            }
        }
    }
}