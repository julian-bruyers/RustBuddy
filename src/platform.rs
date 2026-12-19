mod tray_menu;

use crate::config::Key;
use crate::i18n::t;
use crate::installation::{CLASS, RUN, TITLE, registry_string, startup_command};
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
fn font_face() -> *const u16 {
    match crate::i18n::Language::current() {
        crate::i18n::Language::Chinese => w!("Microsoft YaHei UI"),
        crate::i18n::Language::Hindi => w!("Nirmala UI"),
        _ => w!("Segoe UI"),
    }
}
pub fn color(hex: &str) -> Option<String> {
    use windows_sys::Win32::UI::Controls::Dialogs::*;
    let [r, g, b] = crate::art::rgb(hex).ok()?;
    let mut custom = [0u32; 16];
    let mut dlg = CHOOSECOLORW {
        lStructSize: size_of::<CHOOSECOLORW>() as _,
        lpCustColors: custom.as_mut_ptr(),
        rgbResult: u32::from_le_bytes([r, g, b, 0]),
        Flags: CC_FULLOPEN | CC_RGBINIT,
        ..Default::default()
    };
    if unsafe { ChooseColorW(&mut dlg) } == 0 {
        return None;
    }
    let [r, g, b, _] = dlg.rgbResult.to_le_bytes();
    Some(format!("{r:02X}{g:02X}{b:02X}"))
}
pub fn string(b: &[u16]) -> String {
    String::from_utf16_lossy(&b[..b.iter().position(|&x| x == 0).unwrap_or(b.len())])
}
const TRAY: u32 = WM_APP + 10;
const OPEN: u32 = WM_APP + 11;
static RECREATE: AtomicU32 = AtomicU32::new(0);
thread_local! {static EVENTS:std::cell::RefCell<Vec<u32>>=const{std::cell::RefCell::new(Vec::new())};}
pub fn alert(msg: &str) {
    unsafe {
        MessageBoxW(
            null_mut(),
            wide(msg).as_ptr(),
            TITLE,
            MB_OK | MB_ICONWARNING,
        );
    }
}
pub fn single() -> Result<bool> {
    // Kept open until process exit.
    unsafe {
        let h = CreateMutexW(null(), 0, w!("Local\\RustBuddy.Main"));
        let err = GetLastError();
        ensure!(!h.is_null(), t().instance);
        if err != ERROR_ALREADY_EXISTS {
            return Ok(true);
        }
        for _ in 0..30 {
            let other = FindWindowW(CLASS, TITLE);
            if !other.is_null() {
                SetForegroundWindow(other);
                PostMessageW(other, OPEN, 0, 0);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        Ok(false)
    }
}
pub fn autostart() -> bool {
    registry_string(RUN, TITLE).is_some_and(|value| {
        std::env::current_exe()
            .is_ok_and(|exe| value.eq_ignore_ascii_case(&startup_command(&exe.to_string_lossy())))
    })
}
pub fn installed() -> bool {
    registry_string(w!("Software\\RustBuddy"), w!("InstallLocation")).is_some_and(|dir| {
        let installed = std::path::Path::new(&dir).join("RustBuddy.exe");
        std::env::current_exe().is_ok_and(|exe| {
            exe.to_string_lossy()
                .eq_ignore_ascii_case(&installed.to_string_lossy())
        })
    })
}
pub fn set_autostart(enable: bool) -> Result<()> {
    unsafe {
        if enable {
            let arg = wide(&startup_command(
                &std::env::current_exe()?.to_string_lossy(),
            ));
            ensure!(
                SHSetValueW(
                    HKEY_CURRENT_USER,
                    RUN,
                    TITLE,
                    REG_SZ,
                    arg.as_ptr().cast(),
                    (arg.len() * 2) as _
                ) == 0,
                t().startup_failed
            );
        } else if autostart() {
            ensure!(
                SHDeleteValueW(HKEY_CURRENT_USER, RUN, TITLE) == 0,
                t().disable_failed
            );
        }
    }
    Ok(())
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
// The foreground tracker can miss a minimised game when RustBuddy starts.
pub fn rust_running() -> bool {
    use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
    unsafe {
        let snapshot = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snapshot == INVALID_HANDLE_VALUE {
            return true;
        }
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut found = Process32FirstW(snapshot, &mut entry);
        while found != 0 && !string(&entry.szExeFile).eq_ignore_ascii_case("RustClient.exe") {
            found = Process32NextW(snapshot, &mut entry);
        }
        CloseHandle(snapshot);
        found != 0
    }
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
unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let event = match msg {
        WM_MEASUREITEM | WM_DRAWITEM if unsafe { tray_menu::handle(msg, lp) } => return 1,
        TRAY if lp as u32 == WM_LBUTTONUP => 1,
        TRAY if lp as u32 == WM_RBUTTONUP => 2,
        OPEN => 1,
        WM_ENDSESSION if wp == 0 => return 0,
        WM_CLOSE | WM_ENDSESSION => 6,
        WM_HOTKEY => 4,
        WM_DISPLAYCHANGE => 8,
        m if m != 0 && m == RECREATE.load(Ordering::Relaxed) => 9,
        _ => return unsafe { DefWindowProcW(hwnd, msg, wp, lp) },
    };
    EVENTS.with(|q| q.borrow_mut().push(event));
    0
}
pub struct Tray(pub HWND);
impl Tray {
    pub fn new() -> Result<Self> {
        unsafe {
            let instance = GetModuleHandleW(null());
            let cls = WNDCLASSW {
                lpszClassName: CLASS,
                hInstance: instance,
                lpfnWndProc: Some(proc),
                ..Default::default()
            };
            RegisterClassW(&cls);
            RECREATE.store(
                RegisterWindowMessageW(w!("TaskbarCreated")),
                Ordering::Relaxed,
            );
            let h = CreateWindowExW(
                WS_EX_TOOLWINDOW,
                CLASS,
                TITLE,
                WS_POPUP,
                0,
                0,
                0,
                0,
                null_mut(),
                null_mut(),
                instance,
                null(),
            );
            ensure!(!h.is_null(), t().tray_error);
            let obj = Self(h);
            obj.icon(NIM_ADD)?;
            Ok(obj)
        }
    }
    pub fn icon(&self, action: u32) -> Result<()> {
        unsafe {
            let mut n = NOTIFYICONDATAW {
                cbSize: size_of::<NOTIFYICONDATAW>() as _,
                hWnd: self.0,
                uID: 1,
                uFlags: NIF_ICON | NIF_TIP | NIF_MESSAGE,
                uCallbackMessage: TRAY,
                hIcon: LoadIconW(GetModuleHandleW(null()), 1usize as _),
                ..Default::default()
            };
            let tooltip = wide(&format!("RustBuddy · {}", t().settings));
            n.szTip[..tooltip.len()].copy_from_slice(&tooltip);
            ensure!(Shell_NotifyIconW(action, &n) != 0, t().tray_error);
            Ok(())
        }
    }
    pub fn reset_binding(&self, key: Key) -> bool {
        unsafe {
            UnregisterHotKey(self.0, 1);
            key.code == 0
                || key.code <= 6
                || RegisterHotKey(self.0, 1, key.mods | MOD_NOREPEAT, key.code as u32) != 0
        }
    }
    pub fn events(&self) -> Vec<u32> {
        unsafe {
            let mut m = MSG::default();
            while PeekMessageW(&mut m, null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&m);
                DispatchMessageW(&m);
            }
            EVENTS.with(|q| q.take())
        }
    }
}
impl Drop for Tray {
    fn drop(&mut self) {
        let _ = self.icon(NIM_DELETE);
        unsafe {
            UnregisterHotKey(self.0, 1);
            DestroyWindow(self.0);
        }
    }
}

const NOTICE_SIZE: (i32, i32) = (340, 40);

// Keep the full label centred in a fixed bitmap. Only the part inside the
// game client is submitted to Windows, even on adjacent monitors.
fn notice_frame(
    (x, y, width, height): (i32, i32, i32, i32),
    progress: f32,
) -> Option<((i32, i32), i32)> {
    let (w, h) = NOTICE_SIZE;
    if width < w || height < h {
        return None;
    }
    let visible_width = (w as f32 * progress.clamp(0.0, 1.0)).round() as i32;
    let center = (x + width - visible_width + w / 2, y + h / 2);
    (visible_width > 0).then_some((center, visible_width))
}

struct LayerBitmap {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
}
impl Drop for LayerBitmap {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

// An independent non-activating layered window consumes premultiplied BGRA.
#[derive(Default)]
pub struct Layer {
    window: HWND,
    position: Option<(i32, i32)>,
    serial: u64,
    visible_width: i32,
    surface: Option<LayerBitmap>,
}
impl Layer {
    pub fn shown_at(&self, center: (i32, i32)) -> bool {
        self.position == Some(center)
    }
    pub fn hide(&mut self) {
        if self.position.take().is_some() {
            unsafe {
                ShowWindow(self.window, SW_HIDE);
            }
        }
    }
    pub fn present_notice(
        &mut self,
        game: &Game,
        progress: f32,
        serial: u64,
        text: &str,
    ) -> Result<()> {
        let Some((center, width)) = game.bounds.and_then(|b| notice_frame(b, progress)) else {
            self.hide();
            return Ok(());
        };
        self.present(center, serial, None, text, width)
    }
    pub fn present_crosshair(
        &mut self,
        center: (i32, i32),
        serial: u64,
        pixels: &resvg::tiny_skia::Pixmap,
    ) -> Result<()> {
        self.present(center, serial, Some(pixels), "", pixels.width() as i32)
    }
    fn present(
        &mut self,
        center: (i32, i32),
        serial: u64,
        pixels: Option<&resvg::tiny_skia::Pixmap>,
        text: &str,
        visible_width: i32,
    ) -> Result<()> {
        let redraw = self.serial != serial || self.surface.is_none();
        let upload = redraw || self.visible_width != visible_width;
        if self.position == Some(center) && !upload {
            return Ok(());
        }
        let (w, h) = pixels.map_or(NOTICE_SIZE, |p| (p.width() as i32, p.height() as i32));
        unsafe {
            if self.window.is_null() {
                self.window = CreateWindowExW(
                    WS_EX_LAYERED
                        | WS_EX_TRANSPARENT
                        | WS_EX_TOPMOST
                        | WS_EX_NOACTIVATE
                        | WS_EX_TOOLWINDOW,
                    w!("STATIC"),
                    null(),
                    WS_POPUP,
                    0,
                    0,
                    w,
                    h,
                    null_mut(),
                    null_mut(),
                    null_mut(),
                    null(),
                );
                ensure!(!self.window.is_null(), t().overlay_error);
            }
            let dst = POINT {
                x: center.0 - w / 2,
                y: center.1 - h / 2,
            };
            if redraw {
                let info = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: size_of::<BITMAPINFOHEADER>() as _,
                        biWidth: w,
                        biHeight: -h,
                        biPlanes: 1,
                        biBitCount: 32,
                        biCompression: BI_RGB,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                let dc = CreateCompatibleDC(null_mut());
                ensure!(!dc.is_null(), t().overlay_error);
                let mut ptr = null_mut();
                let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut ptr, null_mut(), 0);
                if bitmap.is_null() || ptr.is_null() {
                    DeleteDC(dc);
                    anyhow::bail!(t().overlay_error)
                }
                let old = SelectObject(dc, bitmap);
                let bytes = std::slice::from_raw_parts_mut(ptr.cast::<u8>(), (w * h * 4) as usize);
                if let Some(p) = pixels {
                    for (dst, src) in bytes
                        .as_chunks_mut::<4>()
                        .0
                        .iter_mut()
                        .zip(p.data().as_chunks::<4>().0)
                    {
                        dst.copy_from_slice(&[src[2], src[1], src[0], src[3]]);
                    }
                } else {
                    for (i, p) in bytes.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                        p.copy_from_slice(if i % (w as usize) < 5 {
                            &[43, 65, 205, 255]
                        } else {
                            &[31, 32, 30, 255]
                        });
                    }
                    let font = CreateFontW(-17, 0, 0, 0, 600, 0, 0, 0, 1, 0, 0, 4, 0, font_face());
                    let prev = SelectObject(dc, font);
                    SetBkMode(dc, TRANSPARENT as _);
                    SetTextColor(dc, 0xe5edf0);
                    let mut label = wide(text);
                    DrawTextW(
                        dc,
                        label.as_mut_ptr(),
                        -1,
                        &mut RECT {
                            left: 10,
                            top: 0,
                            right: w - 8,
                            bottom: h,
                        },
                        DT_CENTER
                            | DT_VCENTER
                            | DT_SINGLELINE
                            | DT_END_ELLIPSIS
                            | DT_NOPREFIX
                            | if crate::i18n::rtl() { DT_RTLREADING } else { 0 },
                    );
                    GdiFlush();
                    for pixel in bytes.as_chunks_mut::<4>().0 {
                        pixel[3] = 255;
                    }
                    SelectObject(dc, prev);
                    DeleteObject(font);
                }
                self.surface = Some(LayerBitmap { dc, bitmap, old });
            }
            if upload {
                let blend = BLENDFUNCTION {
                    BlendOp: AC_SRC_OVER as _,
                    SourceConstantAlpha: 255,
                    AlphaFormat: AC_SRC_ALPHA as _,
                    BlendFlags: 0,
                };
                let ok = UpdateLayeredWindow(
                    self.window,
                    null_mut(),
                    &dst,
                    &SIZE {
                        cx: visible_width,
                        cy: h,
                    },
                    self.surface.as_ref().unwrap().dc,
                    &POINT::default(),
                    0,
                    &blend,
                    ULW_ALPHA,
                );
                (ok != 0).then_some(()).context(t().overlay_error)?;
            }
            SetWindowPos(
                self.window,
                HWND_TOPMOST,
                dst.x,
                dst.y,
                visible_width,
                h,
                SWP_SHOWWINDOW | SWP_NOACTIVATE,
            );
            self.position = Some(center);
            self.visible_width = visible_width;
            self.serial = serial;
        }
        Ok(())
    }
}
impl Drop for Layer {
    fn drop(&mut self) {
        if !self.window.is_null() {
            unsafe {
                DestroyWindow(self.window);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancelled_session_keeps_tray_running() {
        EVENTS.with(|q| q.take());
        for (msg, wp, expected) in [
            (WM_ENDSESSION, 0, vec![]),
            (WM_ENDSESSION, 1, vec![6]),
            (WM_CLOSE, 0, vec![6]),
        ] {
            unsafe {
                proc(null_mut(), msg, wp, 0);
            }
            assert_eq!(EVENTS.with(|q| q.take()), expected);
        }
    }

    #[test]
    fn notice_stays_flush_with_the_top_and_right_edges() {
        let bounds = (-1920, 100, 1600, 900);
        assert_eq!(notice_frame(bounds, 0.0), None);
        assert_eq!(notice_frame(bounds, 0.5), Some(((-320, 120), 170)));
        assert_eq!(notice_frame(bounds, 1.0), Some(((-490, 120), 340)));
        assert_eq!(notice_frame((0, 0, 340, 40), 1.0), Some(((170, 20), 340)));
        assert_eq!(notice_frame((0, 0, 339, 40), 1.0), None);
    }

    #[test]
    #[ignore = "requires an interactive Windows desktop"]
    fn windows_notice_slide() {
        let game = Game {
            bounds: Some((-30000, -30000, 1000, 800)),
            focused: true,
            ..Game::default()
        };
        let mut layer = Layer::default();
        let long = "A very long preset name that exceeds the width of the box";
        for (progress, serial, text, left) in [
            (0.5, 1, "A", -29170),
            (1.0, 1, "A", -29340),
            (1.0, 2, long, -29340),
            (0.5, 2, long, -29170),
        ] {
            layer.present_notice(&game, progress, serial, text).unwrap();
            let mut r = RECT::default();
            assert_ne!(unsafe { GetWindowRect(layer.window, &mut r) }, 0);
            assert_eq!((r.left, r.right), (left, -29000));
            assert_eq!((r.top, r.bottom), (-30000, -29960));
        }
        layer.present_notice(&game, 0.0, 2, "").unwrap();
        assert_eq!(unsafe { IsWindowVisible(layer.window) }, 0);
    }

    #[test]
    #[ignore = "requires an interactive Windows desktop"]
    fn windows_shell_roundtrip() {
        let tray = Tray::new().unwrap();
        unsafe {
            PostMessageW(tray.0, OPEN, 0, 0);
        }
        assert!(tray.events().contains(&1));
        let mut layer = Layer::default();
        let pix = crate::art::render(&Default::default()).unwrap().0;
        // Off-screen surface. Never change gamma or send input to another program.
        layer.present_crosshair((-30000, -30000), 1, &pix).unwrap();
        let style = unsafe { GetWindowLongW(layer.window, GWL_EXSTYLE) } as u32;
        let required = WS_EX_TRANSPARENT | WS_EX_LAYERED | WS_EX_NOACTIVATE;
        assert_eq!(style & required, required);
        layer.hide();
        assert_eq!(unsafe { IsWindowVisible(layer.window) }, 0);
        assert!(!crate::gamma::screens().unwrap().is_empty());
    }
}
