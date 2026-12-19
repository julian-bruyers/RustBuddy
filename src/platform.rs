use crate::config::Key;
use crate::i18n::t;
use anyhow::{Context, Result, ensure};
use std::{
    mem::size_of,
    ptr::{null, null_mut},
    sync::atomic::{AtomicU32, Ordering},
};
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::{LibraryLoader::GetModuleHandleW, Registry::*, Threading::*},
        UI::{
            Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent},
            Input::KeyboardAndMouse::*,
            Shell::*,
            WindowsAndMessaging::*,
        },
    },
    core::w,
};
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub fn string(b: &[u16]) -> String {
    String::from_utf16_lossy(&b[..b.iter().position(|&x| x == 0).unwrap_or(b.len())])
}
pub fn bindable(k: u16) -> bool {
    matches!(k,5|6|8|9|13|19|20|32..=40|44..=46|48..=57|65..=90|96..=135|144|145|186..=192|219..=222|226)
}
pub fn key_name(k: Key) -> String {
    let mut name = String::new();
    if k.mods & 2 != 0 {
        name.push_str(t().ctrl);
        name.push_str(" + ")
    }
    if k.mods & 1 != 0 {
        name.push_str("Alt + ")
    }
    if k.mods & 4 != 0 {
        name.push_str("Shift + ")
    }
    let label = match k.code {
        0 => t().unbound.into(),
        5 | 6 => format!("{} {}", t().mouse, k.code - 1),
        112..=135 => format!("F{}", k.code - 111),
        96..=105 => format!("Num {}", k.code - 96),
        code => unsafe {
            let mut s = [0u16; 80];
            let mut scan = MapVirtualKeyW(code as _, MAPVK_VK_TO_VSC) << 16;
            if matches!(code, 33..=40 | 45 | 46) {
                scan |= 1 << 24;
            }
            if GetKeyNameTextW(scan as _, s.as_mut_ptr(), 80) > 0 {
                string(&s)
            } else {
                format!("VK {code}")
            }
        },
    };
    name + &label
}
pub fn down(key: u16) -> bool {
    key != 0 && unsafe { GetAsyncKeyState(key as i32) < 0 }
}
pub fn mods() -> u32 {
    down(VK_MENU) as u32 + 2 * down(VK_CONTROL) as u32 + 4 * down(VK_SHIFT) as u32
}
pub fn capture() -> Option<Key> {
    if !owned_focus() {
        return None;
    }
    (5..=226)
        .find(|&v| (bindable(v) || v == 27) && down(v))
        .map(|code| Key { code, mods: mods() })
}
fn pid(window: HWND) -> u32 {
    unsafe {
        let mut p = 0;
        GetWindowThreadProcessId(window, &mut p);
        p
    }
}
fn owned_focus() -> bool {
    unsafe { pid(GetForegroundWindow()) == std::process::id() }
}
// Out-of-context events are dispatched by the tray thread's message pump.
// The callback only wakes the pump. Game::refresh reads the current foreground
// window after dispatch, avoiding stale handles from queued focus events.
pub struct FocusWatch(HWINEVENTHOOK);
impl FocusWatch {
    pub fn new() -> Self {
        unsafe extern "system" fn changed(
            _: HWINEVENTHOOK,
            _: u32,
            _: HWND,
            _: i32,
            _: i32,
            _: u32,
            _: u32,
        ) {
            // The callback may also run during a nested Win32 call between
            // our foreground check and the next wait. Keep a wakeup queued.
            unsafe {
                PostThreadMessageW(GetCurrentThreadId(), WM_NULL, 0, 0);
            }
        }
        Self(unsafe {
            SetWinEventHook(
                EVENT_SYSTEM_FOREGROUND,
                EVENT_SYSTEM_FOREGROUND,
                null_mut(),
                Some(changed),
                0,
                0,
                WINEVENT_OUTOFCONTEXT,
            )
        })
    }
    pub fn available(&self) -> bool {
        !self.0.is_null()
    }
}
impl Drop for FocusWatch {
    fn drop(&mut self) {
        if self.available() {
            unsafe {
                UnhookWinEvent(self.0);
            }
        }
    }
}

#[derive(Default)]
pub struct Game {
    hwnd: usize,
    pub focused: bool,
    pub captured: bool,
    pub gdi: String,
    pub center: (i32, i32),
    last_checked: usize,
    bounds: Option<(i32, i32, i32, i32)>,
}
impl Game {
    pub fn running(&self) -> bool {
        self.hwnd != 0
    }
    fn is_rust(hwnd: HWND) -> bool {
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid(hwnd));
            if h.is_null() {
                return false;
            }
            let mut s = [0u16; 1024];
            let mut len = s.len() as u32;
            let ok = QueryFullProcessImageNameW(h, 0, s.as_mut_ptr(), &mut len) != 0;
            CloseHandle(h);
            ok && string(&s)
                .rsplit('\\')
                .next()
                .is_some_and(|s| s.eq_ignore_ascii_case("RustClient.exe"))
        }
    }
    pub fn refresh(&mut self, check_cursor: bool) {
        self.captured = false;
        unsafe {
            let fg = GetForegroundWindow();
            let curr = self.hwnd as HWND;
            if self.running()
                && (IsWindow(curr) == 0
                    || (fg == curr && self.last_checked != self.hwnd && !Self::is_rust(curr)))
            {
                self.hwnd = 0;
                self.gdi.clear();
                self.last_checked = 0;
            }
            if !fg.is_null() && self.last_checked != fg as usize && Self::is_rust(fg) {
                self.hwnd = fg as usize;
            }
            self.last_checked = fg as usize;
            self.focused = self.running() && fg as usize == self.hwnd && IsIconic(fg) == 0;
            if !self.focused {
                self.bounds = None;
                return;
            }
            let mut r = RECT::default();
            let mut xy = POINT::default();
            if GetClientRect(fg, &mut r) == 0
                || r.right == 0
                || r.bottom == 0
                || ClientToScreen(fg, &mut xy) == 0
            {
                self.focused = false;
                self.bounds = None;
                return;
            }
            let bounds = (xy.x, xy.y, r.right, r.bottom);
            if self.bounds != Some(bounds) {
                let mut info = MONITORINFOEXW::default();
                info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as _;
                if GetMonitorInfoW(
                    MonitorFromWindow(fg, MONITOR_DEFAULTTONULL),
                    &mut info.monitorInfo,
                ) == 0
                {
                    self.focused = false;
                    self.bounds = None;
                    return;
                }
                self.gdi = string(&info.szDevice);
                self.center = (xy.x + r.right / 2, xy.y + r.bottom / 2);
                self.bounds = Some(bounds);
            }
            if !check_cursor {
                return;
            }
            let mut cursor = CURSORINFO {
                cbSize: size_of::<CURSORINFO>() as _,
                ..Default::default()
            };
            let mut clip = RECT::default();
            self.captured = GetCursorInfo(&mut cursor) != 0
                && cursor.flags == 0
                && GetClipCursor(&mut clip) != 0
                && crate::hud::center_lock(self.center, clip);
        }
    }
    pub fn viewport(&self) -> Option<crate::hud::Viewport> {
        let (x, y, width, height) = self.bounds?;
        (self.focused && self.captured).then_some(crate::hud::Viewport {
            hwnd: self.hwnd,
            x,
            y,
            width,
            height,
        })
    }
    pub fn display_changed(&mut self) {
        self.bounds = None;
    }
}
