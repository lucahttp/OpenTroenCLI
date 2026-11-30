use crate::commands::{AppContext, exit_code_from_error};
use crate::output::{print_output, print_info, print_error};
use anyhow::Result;
use psadiag_transport::ActiaProbeReport;

pub async fn run(ctx: &mut AppContext, trace: bool) -> Result<i32> {
    let enable_trace = trace || ctx.cli.usb_trace;
    let report: ActiaProbeReport = psadiag_transport::probe_actia_usb(enable_trace);

    let format = ctx.output_format();
    if matches!(format, crate::cli::OutputFormat::Json | crate::cli::OutputFormat::Ndjson | crate::cli::OutputFormat::Csv) {
        print_output(&report, format)?;
    } else {
        print_info("ACTIA USB Probe Report");
        println!();
        println!("  Found:              {}", if report.found { "YES" } else { "NO" });
        println!(
            "  Present:            {}",
            if report.present { "YES" } else { "NO" }
        );
        if let Some(vid) = report.vid {
            println!("  VID:                0x{:04X}", vid);
        }
        if let Some(pid) = report.pid {
            println!("  PID:                0x{:04X}", pid);
        }
        if let Some(instance_id) = &report.instance_id {
            println!("  Instance ID:        {}", instance_id);
        }
        if let Some(problem_code) = report.problem_code {
            println!("  Problem code:       {}", problem_code);
        }
        if let Some(driver) = &report.required_driver {
            println!("  Required driver:    {}", driver);
        }
        if let Some(serial) = &report.serial {
            println!("  Serial:             {}", serial);
        }
        if let Some(version) = &report.version_string {
            println!("  Version:            {}", version);
        }
        if let Some(ep_out) = report.ep_out {
            println!("  Endpoint OUT:       0x{:02X}", ep_out);
        }
        if let Some(ep_in) = report.ep_in {
            println!("  Endpoint IN:        0x{:02X}", ep_in);
        }
        if let Some(test_comm) = report.test_comm_ok {
            println!("  Communication test: {}", if test_comm { "PASS" } else { "FAIL" });
        }
        if let Some(voltage) = report.battery_voltage {
            println!("  Battery voltage:    {:.2} V", voltage);
        }
        if !report.notes.is_empty() {
            println!("  Notes:");
            for note in &report.notes {
                println!("    - {}", note);
            }
        }
    }

    if report.found {
        Ok(0)
    } else if report.present {
        print_error("ACTIA USB adapter detected but not usable: the driver is missing");
        exit_code_from_error(3)
    } else {
        print_error("No ACTIA USB adapter found (VID 0x103A)");
        exit_code_from_error(3)
    }
}