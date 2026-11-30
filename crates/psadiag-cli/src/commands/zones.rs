use crate::commands::{AppContext, exit_code_from_error};
use crate::output::{print_output, print_info, print_error};
use psadiag_core::{Req, Resp};
use anyhow::Result;
use crate::cli::ZonesSubCommands;
use serde::Serialize;
use psadiag_db::csv_io::{read_csv_snapshot, read_json_snapshot, write_csv_snapshot, write_json_snapshot, diff_snapshots, ZoneSnapshotRow};
use psadiag_db::zone_decode::ZoneStatus;
use psadiag_db::zone_encode::encode_zone_field;
use std::path::Path;

#[derive(Serialize)]
pub struct ZoneOutput {
    pub zone_id: String,
    pub name: String,
    pub value: String,
    pub hex: String,
    pub tab: String,
    pub read_only: bool,
}

#[derive(Serialize)]
pub struct ZoneInspectSummary {
    pub zone_id: String,
    pub name: String,
    pub tab: String,
    pub form_type: String,
    pub read_only: bool,
    pub field_count: usize,
    pub fields: Vec<FieldSummary>,
}

#[derive(Serialize)]
pub struct FieldSummary {
    pub id: Option<String>,
    pub name: String,
    pub form_type: String,
    pub options: Vec<OptionSummary>,
}

#[derive(Serialize)]
pub struct OptionSummary {
    pub name: Option<String>,
    pub value: Option<u64>,
}

#[derive(Serialize)]
pub struct BackupRestoreOutput {
    pub ecu: String,
    pub file: String,
    pub zones_saved: usize,
}

#[derive(Serialize)]
pub struct DiffOutput {
    pub zone_id: String,
    pub before: Option<String>,
    pub after: Option<String>,
    pub description: Option<String>,
}

pub async fn run(ctx: &mut AppContext, cmd: crate::cli::ZonesCommands) -> Result<i32> {
    let i18n = crate::i18n();
    let output_format = ctx.output_format();

    match cmd.command {
        ZonesSubCommands::Read { ecu, zone, all } => {
            ctx.ensure_connected().await?;

            ctx.db.load_ecu_profile(&ecu, None)?;

            let zones_to_read: Option<Vec<String>> = if all {
                None
            } else {
                zone.map(|z| vec![z.to_uppercase()])
            };

            let bus = ctx.cli.bus.map(|b| b.as_str().to_string());

            let req = Req::ReadZones {
                ecu_profile: ecu,
                zones: zones_to_read,
                bus,
            };

            let response = ctx.submit_and_wait(req).await?;

            match response {
                Resp::ZonesRead { zones, .. } => {
                    let outputs: Vec<ZoneOutput> = zones.iter().map(|z| ZoneOutput {
                        zone_id: z.zone_id.clone(),
                        name: z.name.clone(),
                        value: z.display_value.clone(),
                        hex: z.raw_hex.clone(),
                        tab: z.tab.clone(),
                        read_only: z.read_only,
                    }).collect();

                    print_info(&i18n.t_args("zones-read-count", &[("count", &outputs.len().to_string())]));
                    print_output(&outputs, output_format)?;
                    Ok(0)
                }
                Resp::Error { message, code, .. } => {
                    print_error(&i18n.t_args("zones-read-error", &[("error", &message)]));
                    exit_code_from_error(code)
                }
                _ => {
                    print_error("Unexpected response from zones read");
                    Ok(1)
                }
            }
        }
        ZonesSubCommands::Write { ecu, set, key, traceability } => {
            if !ctx.dry_run() && !ctx.confirmed() {
                print_error(&i18n.t("safety-confirm-required"));
                return Ok(5);
            }
            if ctx.dry_run() {
                print_info(&i18n.t("safety-dry-run-notice"));
            }

            ctx.db.load_ecu_profile(&ecu, None)?;

            ctx.ensure_connected().await?;

            let bus = ctx.cli.bus.map(|b| b.as_str().to_string());

            let req = Req::WriteZones {
                ecu_profile: ecu,
                items: set,
                key,
                write_traceability: traceability,
                dry_run: ctx.dry_run(),
                confirmed: ctx.confirmed(),
                bus,
            };

            let response = ctx.submit_and_wait(req).await?;

            match response {
                Resp::ZonesWritten { report, .. } => {
                    print_info(&i18n.t_args("zones-write-summary", &[
                        ("total", &report.total.to_string()),
                        ("succeeded", &report.succeeded.to_string()),
                        ("failed", &report.failed.to_string()),
                    ]));

                    print_output(&report, output_format)?;

                    if report.failed > 0 {
                        Ok(4)
                    } else {
                        Ok(0)
                    }
                }
                Resp::Error { message, code, .. } => {
                    print_error(&i18n.t_args("zones-write-error", &[("error", &message)]));
                    exit_code_from_error(code)
                }
                _ => {
                    print_error("Unexpected response from zones write");
                    Ok(1)
                }
            }
        }
        ZonesSubCommands::Inspect { ecu } => {
            let profile = ctx.db.load_ecu_profile(&ecu, None)?;

            let summaries: Vec<ZoneInspectSummary> = profile.zones.iter().map(|z| {
                let fields = if let Some(params) = &z.params {
                    params.iter().map(|f| {
                        let options = if let Some(opts) = &f.params {
                            opts.iter().map(|o| OptionSummary {
                                name: o.name.clone(),
                                value: o.value,
                            }).collect()
                        } else if z.form_type == "combobox" {
                            z.options.as_deref().unwrap_or(&[]).iter().map(|o| OptionSummary {
                                name: o.name.clone(),
                                value: o.value,
                            }).collect()
                        } else {
                            Vec::new()
                        };
                        FieldSummary {
                            id: f.id.clone(),
                            name: f.name.clone(),
                            form_type: f.form_type.clone(),
                            options,
                        }
                    }).collect()
                } else if z.form_type == "combobox" {
                    z.options.as_deref().unwrap_or(&[]).iter().map(|o| FieldSummary {
                        id: None,
                        name: o.name.clone().unwrap_or_default(),
                        form_type: "combobox".to_string(),
                        options: vec![OptionSummary {
                            name: o.name.clone(),
                            value: o.value,
                        }],
                    }).collect()
                } else {
                    Vec::new()
                };

                ZoneInspectSummary {
                    zone_id: z.zone_id.clone(),
                    name: z.name.clone(),
                    tab: z.tab.clone(),
                    form_type: z.form_type.clone(),
                    read_only: z.read_only,
                    field_count: fields.len(),
                    fields,
                }
            }).collect();

            print_output(&summaries, output_format)?;
            Ok(0)
        }
        ZonesSubCommands::Set { ecu, zone, field, value, key, traceability } => {
            let profile = ctx.db.load_ecu_profile(&ecu, None)?;
            let zone_def = profile.find_zone(&zone).ok_or_else(|| anyhow::anyhow!("Zone '{}' not found in ECU profile", zone))?;

            ctx.ensure_connected().await?;

            let bus = ctx.cli.bus.map(|b| b.as_str().to_string());
            let req = Req::ReadZones {
                ecu_profile: ecu.clone(),
                zones: Some(vec![zone.to_uppercase()]),
                bus: bus.clone(),
            };
            let response = ctx.submit_and_wait(req).await?;

            let current_raw_hex = match response {
                Resp::ZonesRead { zones, .. } => {
                    zones.iter().find(|z| z.zone_id.eq_ignore_ascii_case(&zone))
                        .map(|z| z.raw_hex.clone())
                        .ok_or_else(|| anyhow::anyhow!("Zone '{}' not found in read response", zone))?
                }
                Resp::Error { message, code, .. } => {
                    print_error(&i18n.t_args("zones-read-error", &[("error", &message)]));
                    return exit_code_from_error(code);
                }
                _ => return Err(anyhow::anyhow!("Unexpected response from zone read")),
            };

            let new_hex = encode_zone_field(zone_def, &current_raw_hex, &field, &value)?;

            if ctx.dry_run() {
                print_info(&i18n.t("safety-dry-run-notice"));
            } else if !ctx.confirmed() {
                print_error(&i18n.t("safety-confirm-required"));
                return Ok(5);
            }

            let req = Req::WriteZones {
                ecu_profile: ecu,
                items: vec![(zone.to_uppercase(), new_hex)],
                key,
                write_traceability: traceability,
                dry_run: ctx.dry_run(),
                confirmed: ctx.confirmed(),
                bus,
            };

            let response = ctx.submit_and_wait(req).await?;

            match response {
                Resp::ZonesWritten { report, .. } => {
                    print_info(&i18n.t_args("zones-write-summary", &[
                        ("total", &report.total.to_string()),
                        ("succeeded", &report.succeeded.to_string()),
                        ("failed", &report.failed.to_string()),
                    ]));
                    print_output(&report, output_format)?;
                    Ok(if report.failed > 0 { 4 } else { 0 })
                }
                Resp::Error { message, code, .. } => {
                    print_error(&i18n.t_args("zones-write-error", &[("error", &message)]));
                    exit_code_from_error(code)
                }
                _ => {
                    print_error("Unexpected response from zones write");
                    Ok(1)
                }
            }
        }
        ZonesSubCommands::Backup { ecu, out } => {
            let profile = ctx.db.load_ecu_profile(&ecu, None)?;
            ctx.ensure_connected().await?;

            let bus = ctx.cli.bus.map(|b| b.as_str().to_string());
            let req = Req::ReadZones {
                ecu_profile: ecu.clone(),
                zones: None,
                bus,
            };
            let response = ctx.submit_and_wait(req).await?;

            let zones = match response {
                Resp::ZonesRead { zones, .. } => zones,
                Resp::Error { message, code, .. } => {
                    print_error(&i18n.t_args("zones-read-error", &[("error", &message)]));
                    return exit_code_from_error(code);
                }
                _ => return Err(anyhow::anyhow!("Unexpected response from zone read")),
            };

            let rows: Vec<ZoneSnapshotRow> = zones.iter()
                .filter(|z| z.status == ZoneStatus::Ok && !z.raw_hex.is_empty() && !z.raw_hex.starts_with("Error"))
                .map(|z| ZoneSnapshotRow {
                    zone_id: z.zone_id.clone(),
                    value_hex: z.raw_hex.clone(),
                    value_type: profile.find_zone(&z.zone_id).map(|zd| zd.form_type.clone()),
                    raw: Some(z.raw_hex.clone()),
                    description: Some(z.name.clone()),
                })
                .collect();

            let out_path = Path::new(&out);
            if out.to_lowercase().ends_with(".json") {
                write_json_snapshot(out_path, &rows)?;
            } else {
                write_csv_snapshot(out_path, &rows)?;
            }

            let output = BackupRestoreOutput {
                ecu,
                file: out,
                zones_saved: rows.len(),
            };
            print_output(&output, output_format)?;
            Ok(0)
        }
        ZonesSubCommands::Restore { ecu, file, key, traceability } => {
            let profile = ctx.db.load_ecu_profile(&ecu, None)?;

            let file_path = Path::new(&file);
            let backup_rows = if file.to_lowercase().ends_with(".json") {
                read_json_snapshot(file_path)?
            } else {
                read_csv_snapshot(file_path)?
            };

            ctx.ensure_connected().await?;

            let bus = ctx.cli.bus.map(|b| b.as_str().to_string());
            let req = Req::ReadZones {
                ecu_profile: ecu.clone(),
                zones: None,
                bus: bus.clone(),
            };
            let response = ctx.submit_and_wait(req).await?;

            let current_zones = match response {
                Resp::ZonesRead { zones, .. } => zones,
                Resp::Error { message, code, .. } => {
                    print_error(&i18n.t_args("zones-read-error", &[("error", &message)]));
                    return exit_code_from_error(code);
                }
                _ => return Err(anyhow::anyhow!("Unexpected response from zone read")),
            };

            let current_rows: Vec<ZoneSnapshotRow> = current_zones.iter()
                .filter(|z| z.status == ZoneStatus::Ok && !z.raw_hex.is_empty() && !z.raw_hex.starts_with("Error"))
                .map(|z| ZoneSnapshotRow {
                    zone_id: z.zone_id.clone(),
                    value_hex: z.raw_hex.clone(),
                    value_type: profile.find_zone(&z.zone_id).map(|zd| zd.form_type.clone()),
                    raw: Some(z.raw_hex.clone()),
                    description: Some(z.name.clone()),
                })
                .collect();

            let diffs = diff_snapshots(&current_rows, &backup_rows);

            let items: Vec<(String, String)> = diffs.iter()
                .filter_map(|d| {
                    if let Some(after) = &d.after {
                        if profile.find_zone(&d.zone_id).is_some_and(|zd| !zd.read_only) && d.before.is_some() {
                            Some((d.zone_id.clone(), after.clone()))
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                })
                .collect();

            if items.is_empty() {
                print_info("No writable zone differences found to restore.");
                return Ok(0);
            }

            if ctx.dry_run() {
                print_info(&i18n.t("safety-dry-run-notice"));
            } else if !ctx.confirmed() {
                print_error(&i18n.t("safety-confirm-required"));
                return Ok(5);
            }

            let req = Req::WriteZones {
                ecu_profile: ecu,
                items,
                key,
                write_traceability: traceability,
                dry_run: ctx.dry_run(),
                confirmed: ctx.confirmed(),
                bus,
            };

            let response = ctx.submit_and_wait(req).await?;

            match response {
                Resp::ZonesWritten { report, .. } => {
                    print_info(&i18n.t_args("zones-write-summary", &[
                        ("total", &report.total.to_string()),
                        ("succeeded", &report.succeeded.to_string()),
                        ("failed", &report.failed.to_string()),
                    ]));
                    print_output(&report, output_format)?;
                    Ok(if report.failed > 0 { 4 } else { 0 })
                }
                Resp::Error { message, code, .. } => {
                    print_error(&i18n.t_args("zones-write-error", &[("error", &message)]));
                    exit_code_from_error(code)
                }
                _ => {
                    print_error("Unexpected response from zones write");
                    Ok(1)
                }
            }
        }
        ZonesSubCommands::Diff { a, b, ecu } => {
            let rows_a = if a.to_lowercase().ends_with(".json") {
                read_json_snapshot(Path::new(&a))?
            } else {
                read_csv_snapshot(Path::new(&a))?
            };

            let rows_b = if b.to_lowercase().ends_with(".json") {
                read_json_snapshot(Path::new(&b))?
            } else {
                read_csv_snapshot(Path::new(&b))?
            };

            let diffs = diff_snapshots(&rows_a, &rows_b);

            let output_diffs: Vec<DiffOutput> = if let Some(ecu_name) = ecu {
                let profile = ctx.db.load_ecu_profile(&ecu_name, None)?;
                diffs.iter().map(|d| {
                    let description = d.description.clone().or_else(|| {
                        profile.find_zone(&d.zone_id).map(|z| z.name.clone())
                    });
                    DiffOutput {
                        zone_id: d.zone_id.clone(),
                        before: d.before.clone(),
                        after: d.after.clone(),
                        description,
                    }
                }).collect()
            } else {
                diffs.iter().map(|d| DiffOutput {
                    zone_id: d.zone_id.clone(),
                    before: d.before.clone(),
                    after: d.after.clone(),
                    description: d.description.clone(),
                }).collect()
            };

            print_output(&output_diffs, output_format)?;
            Ok(0)
        }
    }
}