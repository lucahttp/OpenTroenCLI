//! Enumeration of the ACTIA USB adapters through the Windows Plug and Play manager.
//!
//! `nusb` only lists the devices that are bound to a usable WinUSB driver.  An
//! adapter whose driver is missing is therefore invisible to the native
//! transport, although Windows still knows that it is plugged in.  This module
//! queries the PnP device tree directly so that a physically connected adapter
//! is reported as *present but not usable* instead of *absent*.

/// A USB device as reported by the Windows Plug and Play manager.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PnpUsbDevice {
    /// Device instance path, for example `USB\VID_103A&PID_F008\9&B060B4C&0&1`.
    pub instance_id: String,
    /// USB vendor identifier.
    pub vid: u16,
    /// USB product identifier.
    pub pid: u16,
    /// Windows configuration manager problem code (`0` means no problem).
    pub problem_code: u32,
    /// Whether a kernel driver is currently bound to the device.
    pub driver_bound: bool,
    /// Friendly name reported by the device class.
    pub friendly_name: Option<String>,
    /// Hardware identifier reported by the device.
    pub device_desc: Option<String>,
}

impl PnpUsbDevice {
    /// Whether the device is free of configuration manager errors and has a driver bound.
    pub fn is_healthy(&self) -> bool {
        self.problem_code == 0 && self.driver_bound
    }

    /// Human readable description of the configuration manager problem.
    pub fn problem_description(&self) -> Option<String> {
        if self.problem_code == 0 && !self.driver_bound {
            return Some("The device is connected but no driver is bound to it.".to_string());
        }
        if self.problem_code == 0 && self.driver_bound {
            return None;
        }
        match self.problem_code {
            28 => Some("The drivers for this device are not installed.".to_string()),
            code => Some(match code {
                10 => "The device cannot be started.",
                22 => "The device is disabled.",
                28 => "The drivers for this device are not installed.",
                43 => "Windows has reported a problem with the device.",
                _ => "Windows reported a problem with the device.",
            }
            .to_string()),
        }
    }
}

/// Extracts the vendor and product identifiers from a device instance path.
///
/// The path looks like `USB\VID_103A&PID_F008\9&B060B4C&0&1`; both the
/// hexadecimal identifiers are parsed case insensitively.
pub fn parse_usb_ids(instance_id: &str) -> Option<(u16, u16)> {
    let upper = instance_id.to_uppercase();
    let vid = parse_hex_field(&upper, "VID_")?;
    let pid = parse_hex_field(&upper, "PID_")?;
    Some((vid, pid))
}

fn parse_hex_field(text: &str, marker: &str) -> Option<u16> {
    let start = text.find(marker)? + marker.len();
    let rest = &text[start..];
    // The field ends at the first character that is not a hexadecimal digit:
    // the instance path separates the identifiers with `&` and the device
    // instance part with `\`.
    let end = rest
        .find(|c: char| !c.is_ascii_hexdigit())
        .unwrap_or(rest.len());
    let digits = &rest[..end];
    if digits.is_empty() {
        return None;
    }
    u16::from_str_radix(digits, 16).ok()
}

#[cfg(target_os = "windows")]
mod imp {
    use super::PnpUsbDevice;
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
        DIGCF_ALLCLASSES, DIGCF_PRESENT, HDEVINFO, SP_DEVINFO_DATA,
        SetupDiDestroyDeviceInfoList, SetupDiEnumDeviceInfo, SetupDiGetClassDevsW,
        SetupDiGetDeviceInstanceIdW, SetupDiGetDevicePropertyW, SetupDiGetDeviceRegistryPropertyW,
        SPDRP_FRIENDLYNAME, SPDRP_HARDWAREID, SPDRP_SERVICE,
    };
    use windows_sys::Win32::Devices::Properties::{DEVPKEY_Device_ProblemCode, DEVPROP_TYPE_UINT32};
    use windows_sys::Win32::Foundation::{ERROR_NO_MORE_ITEMS, GetLastError};

    const ACTIA_USB_VID: u16 = 0x103A;
    const MAX_INSTANCE_ID_CHARS: usize = 260;

    fn wide_to_string(buffer: &[u16]) -> String {
        let len = buffer.iter().position(|c| *c == 0).unwrap_or(buffer.len());
        OsString::from_wide(&buffer[..len]).to_string_lossy().into_owned()
    }

    fn read_registry_property(
        device_info_set: HDEVINFO,
        device_info_data: *const SP_DEVINFO_DATA,
        property: u32,
    ) -> Option<String> {
        let mut property_reg_data_type: u32 = 0;
        let mut required_size: u32 = 0;

        unsafe {
            SetupDiGetDeviceRegistryPropertyW(
                device_info_set,
                device_info_data,
                property,
                &mut property_reg_data_type,
                std::ptr::null_mut(),
                0,
                &mut required_size,
            );
        }
        if required_size == 0 {
            return None;
        }

        let mut buffer = vec![0u16; (required_size as usize / 2) + 1];
        let mut required_size2: u32 = 0;
        let ok = unsafe {
            SetupDiGetDeviceRegistryPropertyW(
                device_info_set,
                device_info_data,
                property,
                &mut property_reg_data_type,
                buffer.as_mut_ptr() as *mut u8,
                required_size,
                &mut required_size2,
            )
        };
        if ok == 0 {
            return None;
        }
        Some(wide_to_string(&buffer))
    }

    fn read_problem_code(
        device_info_set: HDEVINFO,
        device_info_data: *const SP_DEVINFO_DATA,
    ) -> u32 {
        let mut property_type: u32 = 0;
        let mut required_size: u32 = 0;

        unsafe {
            SetupDiGetDevicePropertyW(
                device_info_set,
                device_info_data,
                &DEVPKEY_Device_ProblemCode,
                &mut property_type,
                std::ptr::null_mut(),
                0,
                &mut required_size,
                0,
            );
        }
        if required_size == 0 || property_type != DEVPROP_TYPE_UINT32 {
            return 0;
        }

        let mut value: u32 = 0;
        let mut required_size2: u32 = 0;
        let ok = unsafe {
            SetupDiGetDevicePropertyW(
                device_info_set,
                device_info_data,
                &DEVPKEY_Device_ProblemCode,
                &mut property_type,
                &mut value as *mut u32 as *mut u8,
                std::mem::size_of::<u32>() as u32,
                &mut required_size2,
                0,
            )
        };
        if ok == 0 {
            return 0;
        }
        value
    }

    fn read_driver_service(
        device_info_set: HDEVINFO,
        device_info_data: *const SP_DEVINFO_DATA,
    ) -> Option<String> {
        read_registry_property(device_info_set, device_info_data, SPDRP_SERVICE)
    }

    /// Lists the ACTIA adapters that are currently plugged in, including the
    /// ones whose driver is missing.
    pub fn list_actia_usb_devices() -> Vec<PnpUsbDevice> {
        let mut devices = Vec::new();

        let device_info_set = unsafe {
            SetupDiGetClassDevsW(
                std::ptr::null(),
                std::ptr::null(),
                std::ptr::null_mut(),
                DIGCF_PRESENT | DIGCF_ALLCLASSES,
            )
        };
        // `SetupDiGetClassDevsW` returns `INVALID_HANDLE_VALUE` on failure.
        if device_info_set == -1isize {
            return devices;
        }

        let mut member_index: u32 = 0;
        loop {
            let mut device_info_data = SP_DEVINFO_DATA {
                cbSize: std::mem::size_of::<SP_DEVINFO_DATA>() as u32,
                ..Default::default()
            };

            let ok = unsafe {
                SetupDiEnumDeviceInfo(device_info_set, member_index, &mut device_info_data)
            };
            if ok == 0 {
                let error = unsafe { GetLastError() };
                if error == ERROR_NO_MORE_ITEMS {
                    break;
                }
                member_index += 1;
                continue;
            }

            member_index += 1;

            let mut instance_id_buffer = [0u16; MAX_INSTANCE_ID_CHARS];
            let mut required_size: u32 = 0;
            let ok = unsafe {
                SetupDiGetDeviceInstanceIdW(
                    device_info_set,
                    &device_info_data,
                    instance_id_buffer.as_mut_ptr(),
                    instance_id_buffer.len() as u32,
                    &mut required_size,
                )
            };
            if ok == 0 {
                continue;
            }
            let instance_id = wide_to_string(&instance_id_buffer);

            let Some((vid, pid)) = super::parse_usb_ids(&instance_id) else {
                continue;
            };
            if vid != ACTIA_USB_VID {
                continue;
            }

            let problem_code = read_problem_code(device_info_set, &device_info_data);
            let friendly_name = read_registry_property(
                device_info_set,
                &device_info_data,
                SPDRP_FRIENDLYNAME,
            );
let device_desc = read_registry_property(
                device_info_set,
                &device_info_data,
                SPDRP_HARDWAREID,
            );
            let driver_service = read_driver_service(device_info_set, &device_info_data);
            // Consider the driver "bound" if it's the ACTIA-specific driver (VCommUSB)
            // or the WinUSB driver. Generic USB drivers like usbccgp don't count.
            let driver_bound = matches!(
                driver_service.as_deref(),
                Some("VCommUSB") | Some("WinUSB") | Some("WINUSB")
            );

            devices.push(PnpUsbDevice {
                instance_id,
                vid,
                pid,
                problem_code,
                driver_bound,
                friendly_name,
                device_desc,
            });
        }

        unsafe { SetupDiDestroyDeviceInfoList(device_info_set) };
        devices
    }
}

#[cfg(not(target_os = "windows"))]
mod imp {
    use super::PnpUsbDevice;

    /// The Plug and Play manager only exists on Windows.
    pub fn list_actia_usb_devices() -> Vec<PnpUsbDevice> {
        Vec::new()
    }
}

/// Lists the ACTIA adapters that are currently plugged in.
///
/// On Windows the devices are read from the Plug and Play manager, so an
/// adapter with a missing driver is still reported.  On other platforms the
/// list is always empty.
pub fn list_actia_usb_devices() -> Vec<PnpUsbDevice> {
    imp::list_actia_usb_devices()
}

/// Returns the first ACTIA adapter that is plugged in, if any.
pub fn find_actia_usb_device() -> Option<PnpUsbDevice> {
    list_actia_usb_devices().into_iter().next()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_vid_and_pid_from_instance_path() {
        assert_eq!(
            parse_usb_ids("USB\\VID_103A&PID_F008\\9&B060B4C&0&1"),
            Some((0x103A, 0xF008))
        );
        assert_eq!(
            parse_usb_ids("USB\\VID_0403&PID_6001\\A1"),
            Some((0x0403, 0x6001))
        );
    }

    #[test]
    fn parsing_is_case_insensitive() {
        assert_eq!(
            parse_usb_ids("usb\\vid_103a&pid_f008\\9&b060b4c&0&1"),
            Some((0x103A, 0xF008))
        );
    }

    #[test]
    fn rejects_paths_without_identifiers() {
        assert_eq!(parse_usb_ids("NOVID"), None);
        assert_eq!(parse_usb_ids("USB\\VID_103A"), None);
        assert_eq!(parse_usb_ids(""), None);
    }

    #[test]
    fn healthy_device_has_no_problem_description() {
        let device = PnpUsbDevice {
            instance_id: "USB\\VID_103A&PID_F008\\1".to_string(),
            vid: 0x103A,
            pid: 0xF008,
            problem_code: 0,
            driver_bound: true,
            friendly_name: None,
            device_desc: None,
        };
        assert!(device.is_healthy());
        assert_eq!(device.problem_description(), None);
    }

    #[test]
    fn missing_driver_is_problem_28() {
        let device = PnpUsbDevice {
            instance_id: "USB\\VID_103A&PID_F008\\1".to_string(),
            vid: 0x103A,
            pid: 0xF008,
            problem_code: 28,
            driver_bound: false,
            friendly_name: None,
            device_desc: None,
        };
        assert!(!device.is_healthy());
        assert_eq!(
            device.problem_description().as_deref(),
            Some("The drivers for this device are not installed.")
        );
    }
}
