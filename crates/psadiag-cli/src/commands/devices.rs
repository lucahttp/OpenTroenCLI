use crate::commands::{AppContext, exit_code_from_error};
use crate::output::{print_output, print_info, print_error};
use psadiag_core::{Req, Resp};
use anyhow::Result;
use serde::Serialize;

#[derive(Serialize)]
pub struct DeviceInfo {
    pub name: String,
    pub port: String,
    pub kind: String,
    pub description: String,
    pub vid: Option<u16>,
    pub pid: Option<u16>,
    pub available: bool,
}

pub async fn run(ctx: &mut AppContext, json: bool) -> Result<i32> {
    let awroot = ctx.cli.awroot.clone().unwrap_or_else(|| r"C:\AWRoot".to_string());
    
    let req = Req::DiscoverDevices { awroot: Some(awroot) };
    let response = ctx.submit_and_wait(req).await?;
    
    match response {
        Resp::Devices(devices) => {
            let infos: Vec<DeviceInfo> = devices
                .into_iter()
                .map(|d| DeviceInfo {
                    name: d.name,
                    port: d.port,
                    kind: format!("{:?}", d.kind_hint),
                    description: d.description,
                    vid: d.vid,
                    pid: d.pid,
                    available: d.available,
                })
                .collect();

            if json {
                print_output(&infos, crate::cli::OutputFormat::Json)?;
            } else if matches!(ctx.output_format(), crate::cli::OutputFormat::Json | crate::cli::OutputFormat::Ndjson | crate::cli::OutputFormat::Csv) {
                print_output(&infos, ctx.output_format())?;
            } else {
                print_info("Detected devices:");
                let mut has_actia_usb = false;
                let mut has_actia_usb_without_driver = false;
                for info in &infos {
                    let status = if info.available { "✓" } else { "✗" };
                    let vid_str = info.vid.map(|v| format!("{:04X}", v)).unwrap_or("----".to_string());
                    let pid_str = info.pid.map(|p| format!("{:04X}", p)).unwrap_or("----".to_string());
                    println!(
                        "  {} {} [{}] {} (VID:{} PID:{})",
                        status,
                        info.name,
                        info.port,
                        info.description,
                        vid_str,
                        pid_str
                    );
                    if info.kind == "ActiaUsb" {
                        if info.available {
                            has_actia_usb = true;
                        } else {
                            has_actia_usb_without_driver = true;
                        }
                    }
                }
                if has_actia_usb {
                    println!();
                    print_info("Hint: Use 'psadiag actia-probe' for detailed USB probe or '--transport actia-usb' to connect.");
                }
                if has_actia_usb_without_driver {
                    println!();
                    print_info("Hint: The ACTIA USB adapter is connected but no driver is bound. Install the bundled WinUSB INF with administrator rights: 'pnputil /add-driver scripts\\actia_winusb.inf /install', then run 'psadiag actia-probe' again.");
                }
            }

            Ok(0)
        }
        Resp::Error { message, code, .. } => {
            print_error(&format!("Discover devices error: {}", message));
            exit_code_from_error(code)
        }
        _ => {
            print_error("Unexpected response from discover devices");
            Ok(1)
        }
    }
}