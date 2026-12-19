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
