use libloading::{Library, Symbol};
use std::ffi::c_void;
use std::path::Path;

use crate::protocol::*;

pub trait VciBackend {
    fn open_session(&mut self) -> Result<(Option<String>, Option<String>), String>;
    fn close_session(&mut self) -> Result<(), String>;
    fn change_com_line(&mut self, line: i32) -> Result<(), String>;
    fn bind_protocol(&mut self, desc: &[u8]) -> Result<(), String>;
    fn perform_init(&mut self, ecu_desc: &[u8]) -> Result<Vec<u8>, String>;
    fn write_and_read(
        &mut self,
        ecu_desc: &[u8],
        payload: &[u8],
        timeout_ms: i32,
    ) -> Result<Vec<u8>, String>;
    fn write_and_read_multiple(
        &mut self,
        ecu_desc: &[u8],
        payload: &[u8],
        responses: i32,
        timeout_ms: i32,
    ) -> Result<Vec<u8>, String>;
    fn get_analog_data(&mut self, channel: i32) -> Result<f32, String>;
}

impl VciBackend for Box<dyn VciBackend> {
    fn open_session(&mut self) -> Result<(Option<String>, Option<String>), String> {
        (**self).open_session()
    }
    fn close_session(&mut self) -> Result<(), String> {
        (**self).close_session()
    }
    fn change_com_line(&mut self, line: i32) -> Result<(), String> {
        (**self).change_com_line(line)
    }
    fn bind_protocol(&mut self, desc: &[u8]) -> Result<(), String> {
        (**self).bind_protocol(desc)
    }
    fn perform_init(&mut self, ecu_desc: &[u8]) -> Result<Vec<u8>, String> {
        (**self).perform_init(ecu_desc)
    }
    fn write_and_read(
        &mut self,
        ecu_desc: &[u8],
        payload: &[u8],
        timeout_ms: i32,
    ) -> Result<Vec<u8>, String> {
        (**self).write_and_read(ecu_desc, payload, timeout_ms)
    }
    fn write_and_read_multiple(
        &mut self,
        ecu_desc: &[u8],
        payload: &[u8],
        responses: i32,
        timeout_ms: i32,
    ) -> Result<Vec<u8>, String> {
        (**self).write_and_read_multiple(ecu_desc, payload, responses, timeout_ms)
    }
    fn get_analog_data(&mut self, channel: i32) -> Result<f32, String> {
        (**self).get_analog_data(channel)
    }
}

pub struct RealVciDll {
    lib: Library,
    _cwd_guard: CwdGuard,
}

struct CwdGuard {
    prev: std::path::PathBuf,
}

impl Drop for CwdGuard {
    fn drop(&mut self) {
        let _ = std::env::set_current_dir(&self.prev);
    }
}

impl RealVciDll {
    pub fn new(dll_path: &str, awroot: &str) -> Result<Self, String> {
        let dll_path = Path::new(dll_path);
        let drive_root = Path::new(awroot)
            .components()
            .next()
            .map(|c| c.as_os_str())
            .ok_or("Invalid awroot path")?;
        let prev = std::env::current_dir().map_err(|e| e.to_string())?;
        std::env::set_current_dir(drive_root).map_err(|e| e.to_string())?;
        let lib = unsafe { Library::new(dll_path) }.map_err(|e| {
            let mut msg = format!("Failed to load VCIAccess.dll: {}", e);
            if cfg!(target_pointer_width = "64") {
                msg.push_str(
                    " VCIAccess.dll is 32-bit; build psadiag-vci32 for i686-pc-windows-msvc or use scripts/vci_bridge.py with 32-bit Python",
                );
            }
            msg
        })?;
        Ok(Self {
            lib,
            _cwd_guard: CwdGuard { prev },
        })
    }

    fn get_symbol<'lib, T>(&'lib self, name: &[u8]) -> Result<Symbol<'lib, T>, String> {
        unsafe { self.lib.get(name) }.map_err(|e| e.to_string())
    }
}

impl VciBackend for RealVciDll {
    fn open_session(&mut self) -> Result<(Option<String>, Option<String>), String> {
        #[allow(unused_unsafe)]
        unsafe {
            type OpenSession = extern "C" fn(*mut c_void, *mut c_void) -> i32;
            let func: Symbol<OpenSession> = self.get_symbol(b"_openSession")?;
            let mut api_buf = [0u8; 64];
            let mut fw_buf = [0u8; 64];
            let ret = func(api_buf.as_mut_ptr() as *mut c_void, fw_buf.as_mut_ptr() as *mut c_void);
            if ret != 0 {
                return Err(format!("openSession failed: {}", status_to_str(ret)));
            }
            let api = std::ffi::CStr::from_ptr(api_buf.as_ptr() as *const i8)
                .to_str()
                .ok()
                .map(|s| s.to_string());
            let fw = std::ffi::CStr::from_ptr(fw_buf.as_ptr() as *const i8)
                .to_str()
                .ok()
                .map(|s| s.to_string());
            Ok((api, fw))
        }
    }

    fn close_session(&mut self) -> Result<(), String> {
        #[allow(unused_unsafe)]
        unsafe {
            type CloseSession = extern "C" fn() -> i32;
            let func: Symbol<CloseSession> = self.get_symbol(b"_closeSession")?;
            let ret = func();
            if ret != 0 {
                return Err(format!("closeSession failed: {}", status_to_str(ret)));
            }
            Ok(())
        }
    }

    fn change_com_line(&mut self, line: i32) -> Result<(), String> {
        #[allow(unused_unsafe)]
        unsafe {
            type ChangeComLine = extern "C" fn(i32) -> i32;
            let func: Symbol<ChangeComLine> = self.get_symbol(b"_changeComLine")?;
            let ret = func(line);
            if ret != 0 {
                return Err(format!("changeComLine failed: {}", status_to_str(ret)));
            }
            Ok(())
        }
    }

    fn bind_protocol(&mut self, desc: &[u8]) -> Result<(), String> {
        #[allow(unused_unsafe)]
        unsafe {
            type BindProtocol = extern "C" fn(*const u8, i32) -> i32;
            let func: Symbol<BindProtocol> = self.get_symbol(b"_bindProtocol")?;
            let ret = func(desc.as_ptr(), desc.len() as i32);
            if ret != 0 {
                return Err(format!("bindProtocol failed: {}", status_to_str(ret)));
            }
            Ok(())
        }
    }

    fn perform_init(&mut self, ecu_desc: &[u8]) -> Result<Vec<u8>, String> {
        #[allow(unused_unsafe)]
        unsafe {
            type PerformInit = extern "C" fn(*const u8, i32, *mut u8, *mut i32) -> i32;
            let func: Symbol<PerformInit> = self.get_symbol(b"_performInit")?;
            let mut out_buf = [0u8; 4096];
            let mut out_len = 0i32;
            let ret = func(
                ecu_desc.as_ptr(),
                ecu_desc.len() as i32,
                out_buf.as_mut_ptr(),
                &mut out_len,
            );
            if ret != 0 {
                return Err(format!("performInit failed: {}", status_to_str(ret)));
            }
            Ok(out_buf[..out_len as usize].to_vec())
        }
    }

    fn write_and_read(
        &mut self,
        ecu_desc: &[u8],
        payload: &[u8],
        timeout_ms: i32,
    ) -> Result<Vec<u8>, String> {
        #[allow(unused_unsafe)]
        unsafe {
            type WriteAndRead = extern "C" fn(
                *const u8,
                i32,
                *const u8,
                i32,
                *mut u8,
                *mut i32,
                i32,
            ) -> i32;
            let func: Symbol<WriteAndRead> = self.get_symbol(b"_writeAndRead")?;
            let mut out_buf = [0u8; 4096];
            let mut out_len = 0i32;
            let ret = func(
                ecu_desc.as_ptr(),
                ecu_desc.len() as i32,
                payload.as_ptr(),
                payload.len() as i32,
                out_buf.as_mut_ptr(),
                &mut out_len,
                timeout_ms,
            );
            if ret != 0 {
                return Err(format!("writeAndRead failed: {}", status_to_str(ret)));
            }
            Ok(out_buf[..out_len as usize].to_vec())
        }
    }

    fn write_and_read_multiple(
        &mut self,
        ecu_desc: &[u8],
        payload: &[u8],
        responses: i32,
        timeout_ms: i32,
    ) -> Result<Vec<u8>, String> {
        #[allow(unused_unsafe)]
        unsafe {
            type WriteAndReadMultiple = extern "C" fn(
                *const u8,
                i32,
                *const u8,
                i32,
                *mut u8,
                *mut i32,
                i32,
                i32,
            ) -> i32;
            let func: Symbol<WriteAndReadMultiple> =
                self.get_symbol(b"_writeAndReadMultipleFrames")?;
            let mut out_buf = [0u8; 16384];
            let mut out_len = 0i32;
            let ret = func(
                ecu_desc.as_ptr(),
                ecu_desc.len() as i32,
                payload.as_ptr(),
                payload.len() as i32,
                out_buf.as_mut_ptr(),
                &mut out_len,
                responses,
                timeout_ms,
            );
            if ret != 0 {
                return Err(format!("writeAndReadMultiple failed: {}", status_to_str(ret)));
            }
            Ok(out_buf[..out_len as usize].to_vec())
        }
    }

    fn get_analog_data(&mut self, channel: i32) -> Result<f32, String> {
        #[allow(unused_unsafe)]
        unsafe {
            type GetAnalogicData = extern "C" fn(i32, *mut f32) -> i32;
            let func: Symbol<GetAnalogicData> = self.get_symbol(b"_getAnalogicData")?;
            let mut val = 0.0f32;
            let ret = func(channel, &mut val);
            if ret != 0 {
                return Err(format!("getAnalogicData failed: {}", status_to_str(ret)));
            }
            Ok(val)
        }
    }
}

#[derive(Default)]
pub struct MockVciBackend {
    session_open: bool,
}

impl MockVciBackend {
    pub fn new() -> Self {
        Self::default()
    }
}

impl VciBackend for MockVciBackend {
    fn open_session(&mut self) -> Result<(Option<String>, Option<String>), String> {
        self.session_open = true;
        Ok((
            Some("3.22".to_string()),
            Some("921815C-V4.3.2".to_string()),
        ))
    }

    fn close_session(&mut self) -> Result<(), String> {
        self.session_open = false;
        Ok(())
    }

    fn change_com_line(&mut self, _line: i32) -> Result<(), String> {
        Ok(())
    }

    fn bind_protocol(&mut self, _desc: &[u8]) -> Result<(), String> {
        Ok(())
    }

    fn perform_init(&mut self, _ecu_desc: &[u8]) -> Result<Vec<u8>, String> {
        Ok(vec![0x50, 0x03, 0x00, 0xC8, 0x00, 0x14])
    }

    fn write_and_read(
        &mut self,
        _ecu_desc: &[u8],
        payload: &[u8],
        _timeout_ms: i32,
    ) -> Result<Vec<u8>, String> {
        if payload.starts_with(&[0x10, 0x03]) {
            Ok(vec![0x50, 0x03, 0x00, 0xC8, 0x00, 0x14])
        } else if payload.starts_with(&[0x10, 0x01]) {
            Ok(vec![0x50, 0x01, 0x00, 0xC8, 0x00, 0x14])
        } else if payload.starts_with(&[0x22, 0xF1, 0x90]) {
            Ok(vec![0x62, 0xF1, 0x90, 0x56, 0x46, 0x37, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x30, 0x31, 0x32, 0x33, 0x34])
        } else {
            Ok(vec![])
        }
    }

    fn write_and_read_multiple(
        &mut self,
        _ecu_desc: &[u8],
        payload: &[u8],
        _responses: i32,
        _timeout_ms: i32,
    ) -> Result<Vec<u8>, String> {
        if payload.starts_with(&[0x10, 0x03]) {
            Ok(vec![0x50, 0x03, 0x00, 0xC8, 0x00, 0x14])
        } else if payload.starts_with(&[0x10, 0x01]) {
            Ok(vec![0x50, 0x01, 0x00, 0xC8, 0x00, 0x14])
        } else if payload.starts_with(&[0x22, 0xF1, 0x90]) {
            Ok(vec![0x62, 0xF1, 0x90, 0x56, 0x46, 0x37, 0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39, 0x30, 0x31, 0x32, 0x33, 0x34])
        } else {
            Ok(vec![])
        }
    }

    fn get_analog_data(&mut self, _channel: i32) -> Result<f32, String> {
        Ok(12.6)
    }
}