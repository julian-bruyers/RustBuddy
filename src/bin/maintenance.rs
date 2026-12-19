#![windows_subsystem = "windows"]

// Embedded in the MSI so uninstall also works when the installed EXE is missing.
#[path = "../installation.rs"]
mod installation;

use installation::{CLASS, RUN, TITLE, registry_string, startup_command};
use windows_sys::Win32::{
    Foundation::*,
    System::{Registry::*, Threading::*},
    UI::WindowsAndMessaging::*,
};

fn close(exe: &str) -> bool {
    unsafe {
        let tray = FindWindowW(CLASS, TITLE);
        if tray.is_null() {
            return true;
        }
        let mut pid = 0;
        GetWindowThreadProcessId(tray, &mut pid);
        let process = OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
            0,
            pid,
        );
        if process.is_null() {
            return IsWindow(tray) == 0;
        }
        let mut path = [0u16; 32768];
        let mut len = path.len() as u32;
        // A portable copy uses the same window class. Leave it alone.
        let ok = QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut len) != 0
            && (!String::from_utf16_lossy(&path[..len as usize]).eq_ignore_ascii_case(exe)
                || (PostMessageW(tray, WM_CLOSE, 0, 0) != 0
                    && WaitForSingleObject(process, 15000) == WAIT_OBJECT_0));
        CloseHandle(process);
        ok
    }
}

fn main() -> std::process::ExitCode {
    let mut args = std::env::args().skip(1);
    let ok = match (args.next().as_deref(), args.next()) {
        (Some("close"), Some(exe)) => close(&exe),
        (Some("unregister"), Some(exe)) => {
            !registry_string(RUN, TITLE)
                .is_some_and(|v| v.eq_ignore_ascii_case(&startup_command(&exe)))
                || unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, TITLE) == ERROR_SUCCESS }
        }
        _ => false,
    };
    std::process::ExitCode::from(u8::from(!ok))
}
