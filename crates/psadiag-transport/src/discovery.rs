use crate::traits::{DetectedDevice, TransportKind};
use crate::usb_pnp;
use nusb::MaybeFuture;
use serde::{Deserialize, Serialize};
use std::path::Path;

pub const ACTIA_USB_VID: u16 = 0x103A;
pub const ACTIA_USB_PIDS: &[(u16, &str)] = &[
    (0xF000, "ACTIA PSA-XS Evolution"),
    (0xF001, "ACTIA CMES USB"),
    (0xF002, "ACTIA BBP USB"),
    (0xF007, "ACTIA PassThru+XS"),
    (0xF008, "ACTIA PPi Evolution"),
];

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VciInstallStatus {
    pub awroot: String,
    pub dll_path: String,
    pub dll_exists: bool,
    pub dtrd_exists: bool,
}

fn classify_port(port: &serialport::SerialPortInfo) -> (TransportKind, String) {
    match &port.port_type {
        serialport::SerialPortType::UsbPort(usb_info) => {
            if usb_info.vid == ACTIA_USB_VID {
                let product_name = ACTIA_USB_PIDS
                    .iter()
                    .find(|(pid, _)| *pid == usb_info.pid)
                    .map(|(_, name)| *name)
                    .unwrap_or("ACTIA Unknown Device");
                (TransportKind::Vci, product_name.to_string())
            } else if [0x2341, 0x1A86, 0x10C4, 0x0403].contains(&usb_info.vid) {
                (TransportKind::Serial, "USB-Serial Adapter".to_string())
            } else {
                (TransportKind::Serial, "USB Serial Device".to_string())
            }
        }
        serialport::SerialPortType::BluetoothPort => {
            (TransportKind::Elm327, "Bluetooth ELM327".to_string())
        }
        serialport::SerialPortType::PciPort => {
            (TransportKind::Serial, "PCI Serial Port".to_string())
        }
        serialport::SerialPortType::Unknown => {
            let desc = port.port_name.to_lowercase();
            if desc.contains("bluetooth") || desc.contains("bthenum") {
                (TransportKind::Elm327, "Bluetooth ELM327".to_string())
            } else if desc.contains("can") || desc.contains("slcan") || desc.contains("lawicel") {
                (TransportKind::Slcan, "SLCAN/CAN Adapter".to_string())
            } else {
                (TransportKind::Serial, "Serial Port".to_string())
            }
        }
    }
}

fn natural_sort_com_ports(ports: &mut [DetectedDevice]) {
    ports.sort_by(|a, b| sort_key(a).cmp(&sort_key(b)));
}

fn sort_key(device: &DetectedDevice) -> (u8, u32) {
    match device.port.as_str() {
        "sim" => (0, 0),
        port if port.starts_with("usb:") => (1, 0),
        "vci" => (2, 0),
        _ => (
            3,
            device
                .port
                .strip_prefix("COM")
                .and_then(|s| s.parse::<u32>().ok())
                .unwrap_or(u32::MAX),
        ),
    }
}

/// Lists the ACTIA adapters that speak the native USB protocol.
fn native_usb_devices() -> Vec<DetectedDevice> {
    let mut devices = Vec::new();

    // Get PnP devices first, indexed by PID
    let pnp_devices: std::collections::HashMap<u16, usb_pnp::PnpUsbDevice> =
        usb_pnp::list_actia_usb_devices()
            .into_iter()
            .map(|d| (d.pid, d))
            .collect();

    let Ok(list) = nusb::list_devices().wait() else {
        // If nusb fails, fall back to PnP devices only
        for pnp in pnp_devices.values() {
            devices.push(pnp_to_detected(pnp));
        }
        return devices;
    };

    for info in list {
        if info.vendor_id() != ACTIA_USB_VID {
            continue;
        }
        let pid = info.product_id();
        let product_name = ACTIA_USB_PIDS
            .iter()
            .find(|(id, _)| *id == pid)
            .map(|(_, name)| *name)
            .unwrap_or("ACTIA USB Adapter");
        let serial = info.serial_number().unwrap_or_default();
        let port = if serial.is_empty() {
            format!("usb:{pid:04X}")
        } else {
            format!("usb:{pid:04X}:{serial}")
        };

        // Check if there's a corresponding PnP device
        if let Some(pnp) = pnp_devices.get(&pid) {
            // Use PnP info to determine availability and description
            let (description, available) = if pnp.driver_bound {
                (format!("{product_name} - native USB protocol"), true)
            } else {
                let desc = match pnp.problem_description() {
                    Some(problem) => format!("{product_name} - connected but not usable ({problem})"),
                    None => format!("{product_name} - connected but not usable"),
                };
                (desc, false)
            };
            devices.push(DetectedDevice {
                name: format!("{product_name} ({port})"),
                port,
                kind_hint: TransportKind::ActiaUsb,
                description,
                vid: Some(ACTIA_USB_VID),
                pid: Some(pid),
                available,
            });
        } else {
            // No PnP info available, assume usable
            devices.push(DetectedDevice {
                name: format!("{product_name} ({port})"),
                port,
                kind_hint: TransportKind::ActiaUsb,
                description: format!("{product_name} - native USB protocol"),
                vid: Some(ACTIA_USB_VID),
                pid: Some(pid),
                available: true,
            });
        }
    }

    // Add PnP devices that weren't found by nusb
    for pnp in pnp_devices.values() {
        if !devices.iter().any(|d| d.pid == Some(pnp.pid)) {
            devices.push(pnp_to_detected(pnp));
        }
    }

    devices
}

fn pnp_to_detected(pnp: &usb_pnp::PnpUsbDevice) -> DetectedDevice {
    let product_name = ACTIA_USB_PIDS
        .iter()
        .find(|(id, _)| *id == pnp.pid)
        .map(|(_, name)| *name)
        .unwrap_or("ACTIA USB Adapter");
    let port = format!("usb:{:04X}", pnp.pid);
    let (description, available) = if pnp.driver_bound {
        (format!("{product_name} - detected by Windows, driver bound"), true)
    } else {
        match pnp.problem_description() {
            Some(problem) => (format!("{product_name} - connected but not usable ({problem})"), false),
            None => (format!("{product_name} - connected but not usable"), false),
        }
    };
    DetectedDevice {
        name: format!("{product_name} ({port})"),
        port,
        kind_hint: TransportKind::ActiaUsb,
        description,
        vid: Some(pnp.vid),
        pid: Some(pnp.pid),
        available,
    }
}

pub fn discover_devices(awroot: Option<&str>) -> Vec<DetectedDevice> {
    let mut devices = Vec::new();

    devices.push(DetectedDevice {
        name: "PSA Vehicle Simulator".to_string(),
        port: "sim".to_string(),
        kind_hint: TransportKind::Sim,
        description: "Built-in PSA vehicle simulator".to_string(),
        vid: None,
        pid: None,
        available: true,
    });

    let awroot_path = awroot.unwrap_or(r"C:\AWRoot");
    let vci_dll_path = Path::new(awroot_path).join("drv").join("VCIAccess.dll");
    let dll_exists = vci_dll_path.exists();
    devices.push(DetectedDevice {
        name: "PSA VCI (Diagbox/Lexia)".to_string(),
        port: "vci".to_string(),
        kind_hint: TransportKind::Vci,
        description: format!("ACTIA Evolution XS VCI (AWRoot: {awroot_path})"),
        vid: None,
        pid: None,
        available: dll_exists,
    });

    if let Ok(ports) = serialport::available_ports() {
        for port in ports {
            let (kind, product_name) = classify_port(&port);
            let (vid, pid) = match &port.port_type {
                serialport::SerialPortType::UsbPort(usb) => (Some(usb.vid), Some(usb.pid)),
                _ => (None, None),
            };
            devices.push(DetectedDevice {
                name: port.port_name.clone(),
                port: port.port_name,
                kind_hint: kind,
                description: product_name,
                vid,
                pid,
                available: true,
            });
        }
    }

    // The adapters that are already exposed as a serial port are not listed
    // twice: the serial port is the channel of the VCI bridge.
    for device in native_usb_devices() {
        let already_listed = devices.iter().any(|known| {
            known.vid == device.vid && known.pid == device.pid && known.port != "vci"
        });
        if !already_listed {
            devices.push(device);
        }
    }

    natural_sort_com_ports(&mut devices);
    devices
}

pub fn check_vci_installation(awroot: Option<&str>) -> VciInstallStatus {
    let awroot_path = awroot.unwrap_or(r"C:\AWRoot").to_string();
    let dll_path = Path::new(&awroot_path).join("drv").join("VCIAccess.dll");
    let dtrd_path = Path::new(&awroot_path).join("drv").join("VCIAccess.dtrd");

    VciInstallStatus {
        awroot: awroot_path,
        dll_path: dll_path.to_string_lossy().to_string(),
        dll_exists: dll_path.exists(),
        dtrd_exists: dtrd_path.exists(),
    }
}