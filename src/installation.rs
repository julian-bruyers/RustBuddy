use windows_sys::{Win32::System::Registry::*, core::w};

pub const CLASS: *const u16 = w!("RustBuddy.Tray.1");
pub const TITLE: *const u16 = w!("RustBuddy");
pub const RUN: *const u16 = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");

pub fn registry_string(key: *const u16, name: *const u16) -> Option<String> {
    let mut buffer = [0u16; 32768];
    let mut len = size_of_val(&buffer) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            name,
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buffer.as_mut_ptr().cast(),
            &mut len,
        )
    };
    (status == 0 && len >= 2).then(|| String::from_utf16_lossy(&buffer[..len as usize / 2 - 1]))
}

pub fn startup_command(exe: &str) -> String {
    format!("\"{exe}\" --tray")
}
