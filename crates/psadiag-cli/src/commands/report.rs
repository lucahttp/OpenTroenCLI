use crate::commands::AppContext;
use crate::output::print_output;
use psadiag_core::{Req, Resp, model::*};
use psadiag_transport::{BusKind, EcuTarget, ProtocolKind};
use anyhow::Result;
use serde::Serialize;
use std::fs;
use chrono::Utc;

#[derive(Serialize)]
struct WorkshopReport {
    generated_at: String,
    vehicle: Option<VehicleInfo>,
    scan: GlobalScanReport,
    dtcs: Vec<DtcReport>,
    bsi_fault_log: Option<BsiFaultLogReport>,
}

pub async fn run(ctx: &mut AppContext, opr: Option<String>, out: Option<String>) -> Result<i32> {
    ctx.ensure_connected().await?;

    let vehicle_resp = ctx.submit_and_wait(Req::VehicleInfo { opr }).await?;
    let vehicle = match vehicle_resp {
        Resp::VehicleInfo(info) => Some(info),
        Resp::Error { .. } => None,
        _ => None,
    };

    let scan_resp = ctx
        .submit_and_wait(Req::GlobalScan {
            bus: ctx.cli.bus.map(|b| b.as_str().to_string()),
        })
        .await?;

    let scan = match scan_resp {
        Resp::ScanComplete { report, .. } => report,
        Resp::Error { message, code, .. } => {
            crate::output::print_error(&message);
            return crate::commands::exit_code_from_error(code);
        }
        _ => {
            return Ok(1);
        }
    };

    let bsi_fault_log_resp = ctx.submit_and_wait(Req::ReadBsiFaultLog).await?;
    let bsi_fault_log = match bsi_fault_log_resp {
        Resp::Error { .. } => None,
        Resp::BsiFaultLog(report) => Some(report),
        _ => None,
    };

    let mut dtcs = Vec::new();
    for entry in &scan.ecus {
        if entry.present && entry.fault_count > 0 {
            let target = EcuTarget {
                tx_id: entry.tx_id.clone(),
                rx_id: entry.rx_id.clone(),
                protocol: entry.protocol.parse().unwrap_or(ProtocolKind::Uds),
                bus: entry.bus.parse().unwrap_or(BusKind::Diag),
                lin_id: None,
                target: None,
                dialog_type: None,
            };
            let dtc_req = Req::ReadDtcs {
                target,
                dtc_family: entry.dtc_family.clone(),
            };
            if let Ok(Resp::Dtcs(dtc_report)) = ctx.submit_and_wait(dtc_req).await {
                dtcs.push(dtc_report);
            }
        }
    }

    let report = WorkshopReport {
        generated_at: Utc::now().to_rfc3339(),
        vehicle,
        scan,
        dtcs,
        bsi_fault_log,
    };

    if let Some(path) = out {
        let path_lower = path.to_lowercase();
        if path_lower.ends_with(".md") {
            let markdown = generate_markdown_report(&report);
            fs::write(&path, markdown)?;
        } else {
            let json = serde_json::to_string_pretty(&report)?;
            fs::write(&path, json)?;
        }
    }

    print_output(&report, ctx.output_format())?;
    Ok(0)
}

fn generate_markdown_report(report: &WorkshopReport) -> String {
    let mut md = String::new();
    
    md.push_str("# Workshop Diagnostic Report\n\n");
    md.push_str(&format!("**Generated:** {}\n\n", report.generated_at));

    if let Some(v) = &report.vehicle {
        md.push_str("## Vehicle Information\n\n");
        md.push_str("| Field | Value |\n");
        md.push_str("|-------|-------|\n");
        if let Some(vin) = &v.vin {
            md.push_str(&format!("| VIN | {} |\n", vin));
        }
        if let Some(mfr) = &v.manufacturer {
            md.push_str(&format!("| Manufacturer | {} |\n", mfr));
        }
        if let Some(mileage) = &v.mileage_km {
            md.push_str(&format!("| Mileage (km) | {} |\n", mileage));
        }
        if let Some(voltage) = &v.battery_voltage {
            md.push_str(&format!("| Battery Voltage | {} V |\n", voltage));
        }
        if let Some(opr) = &v.opr {
            md.push_str(&format!("| OPR | {} |\n", opr));
        }
        if let Some(build) = &v.build_date {
            md.push_str(&format!("| Build Date | {} |\n", build));
        }
        if let Some(factory) = &v.factory {
            md.push_str(&format!("| Factory | {} |\n", factory));
        }
        md.push_str("\n");
    }

    md.push_str("## Global Scan Summary\n\n");
    md.push_str(&format!("| Scanned | Present | Total Faults | Battery Voltage |\n"));
    md.push_str(&format!("|---------|---------|--------------|----------------|\n"));
    md.push_str(&format!(
        "| {} | {} | {} | {} |\n\n",
        report.scan.scanned_count,
        report.scan.present_count,
        report.scan.total_faults,
        report.scan.battery_voltage.map_or("N/A".to_string(), |v| v.to_string())
    ));

    md.push_str("### ECUs Detected\n\n");
    md.push_str("| ID | Name | Family | TX ID | RX ID | Bus | Protocol | Present | Faults |\n");
    md.push_str("|----|------|--------|-------|-------|-----|----------|---------|--------|\n");
    for ecu in &report.scan.ecus {
        md.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} |\n",
            ecu.id,
            ecu.name,
            ecu.family,
            ecu.tx_id,
            ecu.rx_id,
            ecu.bus,
            ecu.protocol,
            if ecu.present { "Yes" } else { "No" },
            ecu.fault_count
        ));
    }
    md.push_str("\n");

    if !report.dtcs.is_empty() {
        md.push_str("## Faults per ECU\n\n");
        for dtc in &report.dtcs {
            md.push_str(&format!(
                "### ECU: TX={} RX={} Protocol={} Family={:?}\n\n",
                dtc.tx_id, dtc.rx_id, dtc.protocol, dtc.dtc_family
            ));
            md.push_str("| Code | Description | Status | Confirmed | Pending | Active | MIL |\n");
            md.push_str("|------|-------------|--------|-----------|---------|--------|-----|\n");
            for d in &dtc.dtcs {
                md.push_str(&format!(
                    "| {} | {} | {} | {} | {} | {} | {} |\n",
                    d.code,
                    d.description,
                    d.status_flags.join(", "),
                    d.confirmed,
                    d.pending,
                    d.active,
                    d.mil
                ));
            }
            md.push_str("\n");
        }
    }

    if let Some(bsi) = &report.bsi_fault_log {
        md.push_str("## BSI Fault Log\n\n");
        md.push_str(&format!("Raw: {}\n\n", bsi.raw_hex));
        if !bsi.entries.is_empty() {
            md.push_str("| Index | DTC Code | Status Byte | Mileage (km) | Raw |\n");
            md.push_str("|-------|----------|-------------|--------------|-----|\n");
            for e in &bsi.entries {
                md.push_str(&format!(
                    "| {} | {} | {} | {} | {} |\n",
                    e.index,
                    e.dtc_code,
                    e.status_byte,
                    e.mileage_km.map_or("N/A".to_string(), |v| v.to_string()),
                    e.raw_hex
                ));
            }
            md.push_str("\n");
        } else {
            md.push_str("*No fault log entries.*\n\n");
        }
    }

    md
}