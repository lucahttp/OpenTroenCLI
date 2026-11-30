use crate::commands::AppContext;
use crate::output::{print_info, print_warning};
use psadiag_core::{Req, Resp};
use anyhow::Result;

pub async fn run(ctx: &mut AppContext) -> Result<i32> {
    let i18n = ctx.i18n();
    print_info(&i18n.t("doctor-title"));
    println!();

    print_info(&i18n.t_args("doctor-version", &[("version", env!("CARGO_PKG_VERSION"))]));
    println!();

    let awroot = ctx.cli.awroot.clone().unwrap_or_else(|| r"C:\AWRoot".to_string());
    print_info(&i18n.t_args("doctor-awroot", &[("path", &awroot)]));
    println!();

    let req = Req::DiscoverDevices { awroot: Some(awroot.clone()) };
    let response = ctx.submit_and_wait(req).await?;
    
    let vci_status = match &response {
        Resp::Devices(devices) => {
            print_info(&i18n.t_args("doctor-devices-found", &[("count", &devices.len().to_string())]));
            
            let mut has_usable = false;
            for device in devices {
                let status = if device.available { "✓" } else { "✗" };
                let kind = format!("{:?}", device.kind_hint);
                println!("  {} {} ({}) - {}", status, device.name, kind, device.description);
                if device.available {
                    has_usable = true;
                }
            }
            println!();
            
            has_usable
        }
        _ => false,
    };
    
    print_info(&i18n.t("doctor-simulator"));
    println!("  ✓ Built-in PSA vehicle simulator (always available)");
    println!();

    #[cfg(windows)]
    {
        let crate_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|p| p.to_path_buf()));
        if let Some(dir) = crate_dir {
            let vci_bridge = dir.join("psadiag-vci32.exe");
            let vci_py = dir.join("scripts").join("vci_bridge.py");
            print_info(&i18n.t("doctor-bridge-check"));
            println!("  psadiag-vci32.exe: {}", if vci_bridge.exists() { "FOUND" } else { "NOT FOUND" });
            println!("  vci_bridge.py: {}", if vci_py.exists() { "FOUND" } else { "NOT FOUND" });
        }
        println!();
    }

    #[cfg(not(windows))]
    {
        print_info("Non-Windows platform detected: the Windows-only AWRoot/VCIAccess.dll VCI software stack is not expected.");
        print_info("Native ACTIA USB driver (--transport actia-usb) works directly with VID 0x103A via nusb.");
        println!();
    }

    if !vci_status {
        #[cfg(windows)]
        {
            print_warning(&i18n.t("doctor-no-adapter"));
        }
        #[cfg(not(windows))]
        {
            print_warning("No usable adapter detected. On macOS/Linux, ensure an ACTIA USB adapter (VID 0x103A) is connected for native --transport actia-usb support.");
        }
        return Ok(3);
    }

    print_info(&i18n.t("doctor-complete"));
    Ok(0)
}