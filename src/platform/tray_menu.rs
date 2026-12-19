//! Windows handles navigation, dismissal and submenus. RustBuddy paints the rows.
use super::{Tray, autostart, wide};
use crate::{
    config::Config,
    i18n::{self, t},
    ui,
};
use std::{
    cell::RefCell,
    ptr::{null, null_mut},
};
use windows_sys::{
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        UI::{
            Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW},
            Controls::{DRAWITEMSTRUCT, MEASUREITEMSTRUCT, ODS_CHECKED, ODS_SELECTED, ODT_MENU},
            HiDpi::*,
            WindowsAndMessaging::*,
        },
    },
    core::w,
};

// TrackPopupMenu dispatches synchronous callbacks on the tray thread. Store only
// indices in itemData, so no pointer into the vector escapes to Windows.
thread_local! {
    static ACTIVE: RefCell<Option<Popup>> = const { RefCell::new(None) };
}

struct Row {
    text: Vec<u16>,
    icon: u16,
}

const PRESETS: u32 = 2;
const QUIT: u32 = 6;

struct Popup {
    menu: HMENU,
    rows: Vec<Row>,
    dpi: i32,
    rtl: bool,
    background: HBRUSH,
    font: HFONT,
    icons: HFONT,
}

fn rgb(color: iced::Color) -> COLORREF {
    let [r, g, b, _] = color.into_rgba8();
    u32::from_le_bytes([r, g, b, 0])
}

impl Tray {
    pub fn popup(&self, c: &Config, requested: bool) -> u32 {
        unsafe {
            let mut pos = POINT::default();
            GetCursorPos(&mut pos);
            let monitor = MonitorFromPoint(pos, MONITOR_DEFAULTTONEAREST);
            let mut dpi = GetDpiForSystem();
            let mut vertical = dpi;
            GetDpiForMonitor(monitor, MDT_EFFECTIVE_DPI, &mut dpi, &mut vertical);
            let mut contrast = HIGHCONTRASTW {
                cbSize: size_of::<HIGHCONTRASTW>() as u32,
                ..Default::default()
            };
            SystemParametersInfoW(
                SPI_GETHIGHCONTRAST,
                contrast.cbSize,
                (&raw mut contrast).cast(),
                0,
            );
            let custom = contrast.dwFlags & HCF_HIGHCONTRASTON == 0;
            let popup = Popup::new(c, requested, autostart(), dpi as i32, custom);
            let menu = popup.menu;
            let layout = if popup.rtl { TPM_LAYOUTRTL } else { 0 };
            ACTIVE.replace(Some(popup));
            SetForegroundWindow(self.0);
            let chosen = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON | layout,
                pos.x,
                pos.y,
                0,
                self.0,
                null(),
            );
            PostMessageW(self.0, WM_NULL, 0, 0);
            ACTIVE.take();
            chosen as u32
        }
    }
}

impl Popup {
    fn new(c: &Config, gamma: bool, startup: bool, dpi: i32, custom: bool) -> Self {
        let menu = unsafe { CreatePopupMenu() };
        let mut popup = Self {
            menu,
            dpi,
            rtl: i18n::rtl(),
            rows: Vec::new(),
            background: null_mut(),
            font: null_mut(),
            icons: null_mut(),
        };
        if custom {
            let font = |height, name| unsafe {
                CreateFontW(
                    -popup.px(height),
                    0,
                    0,
                    0,
                    400,
                    0,
                    0,
                    0,
                    DEFAULT_CHARSET as _,
                    0,
                    0,
                    CLEARTYPE_QUALITY as _,
                    0,
                    name,
                )
            };
            (popup.font, popup.icons) = (
                font(15, super::font_face()),
                font(16, w!("Segoe MDL2 Assets")),
            );
            popup.background = unsafe { CreateSolidBrush(rgb(ui::DARK)) };
        }

        let labels = t();
        popup.add(menu, 1, labels.settings, 0xe713, false, null_mut());
        popup.add(menu, 0, "", 0, false, null_mut());
        popup.add(menu, 3, labels.crosshair, 0xe81d, c.enabled, null_mut());
        if !c.presets.is_empty() {
            let sub = unsafe { CreatePopupMenu() };
            for (i, preset) in c.presets.iter().enumerate() {
                popup.add(
                    sub,
                    100 + i as u32,
                    &preset.name,
                    0,
                    c.selected == Some(i),
                    null_mut(),
                );
            }
            popup.add(menu, PRESETS, labels.presets, 0xe81e, false, sub);
        }
        popup.add(menu, 5, labels.gamma, 0xe706, gamma, null_mut());
        popup.add(menu, 4, labels.reset, 0xe7a7, false, null_mut());
        popup.add(menu, 0, "", 0, false, null_mut());
        popup.add(menu, 7, labels.check_updates, 0xe72c, false, null_mut());
        popup.add(menu, 10, labels.startup, 0xe768, startup, null_mut());
        popup.add(menu, QUIT, labels.quit, 0xe7e8, false, null_mut());
        if !popup.background.is_null() {
            let info = MENUINFO {
                cbSize: size_of::<MENUINFO>() as _,
                fMask: MIM_BACKGROUND | MIM_APPLYTOSUBMENUS,
                hbrBack: popup.background,
                ..Default::default()
            };
            unsafe { SetMenuInfo(menu, &info) };
        }
        popup
    }

    fn add(&mut self, menu: HMENU, id: u32, label: &str, icon: u16, checked: bool, sub: HMENU) {
        let mut text = wide(label);
        let mut item = MENUITEMINFOW {
            cbSize: size_of::<MENUITEMINFOW>() as _,
            fMask: MIIM_ID | MIIM_STATE | MIIM_FTYPE | MIIM_DATA | MIIM_STRING | MIIM_SUBMENU,
            wID: id,
            fType: if id == 0 { MFT_SEPARATOR } else { MFT_STRING },
            fState: if checked { MFS_CHECKED } else { MFS_UNCHECKED },
            hSubMenu: sub,
            dwTypeData: text.as_mut_ptr(),
            dwItemData: self.rows.len(),
            ..Default::default()
        };
        if !self.background.is_null() {
            item.fType |= MFT_OWNERDRAW;
        }
        unsafe {
            if InsertMenuItemW(menu, u32::MAX, 1, &item) == 0 && !sub.is_null() {
                DestroyMenu(sub);
            }
        }
        self.rows.push(Row { text, icon });
    }

    fn px(&self, value: i32) -> i32 {
        (value * self.dpi + 48) / 96
    }

    fn measure(&self, item: &mut MEASUREITEMSTRUCT, row: &Row) {
        if item.itemID == 0 {
            item.itemHeight = self.px(9) as _;
            return;
        }
        let mut size = SIZE::default();
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            let old = SelectObject(dc, self.font);
            GetTextExtentPoint32W(dc, row.text.as_ptr(), (row.text.len() - 1) as _, &mut size);
            SelectObject(dc, old);
            DeleteDC(dc);
        }
        item.itemWidth = (size.cx + self.px(80)).clamp(self.px(208), self.px(480)) as _;
        item.itemHeight = self.px(36).max(size.cy + self.px(12)) as _;
    }

    fn draw(&self, item: &DRAWITEMSTRUCT, row: &Row) {
        let dc = item.hDC;
        let mut r = item.rcItem;
        let selected = item.itemState & ODS_SELECTED != 0;
        let checked = item.itemState & ODS_CHECKED != 0;
        unsafe {
            let saved = SaveDC(dc);
            FillRect(dc, &r, self.background);
            let brush = GetStockObject(DC_BRUSH);
            if item.itemID == 0 {
                r.left += self.px(12);
                r.right -= self.px(12);
                r.top = (r.top + r.bottom) / 2;
                r.bottom = r.top + self.px(1);
                SetDCBrushColor(dc, rgb(ui::CARD));
                FillRect(dc, &r, brush);
            } else {
                if selected {
                    SelectObject(dc, brush);
                    SelectObject(dc, GetStockObject(DC_PEN));
                    SetDCBrushColor(dc, rgb(ui::SELECTED));
                    SetDCPenColor(dc, rgb(ui::ACCENT));
                    RoundRect(
                        dc,
                        r.left + self.px(4),
                        r.top + self.px(1),
                        r.right - self.px(4),
                        r.bottom - self.px(1),
                        self.px(8),
                        self.px(8),
                    );
                }
                SetBkMode(dc, TRANSPARENT as _);
                let flags = DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX;
                // Some Windows versions already mirror the popup's device context.
                let mirror = self.rtl && GetLayout(dc) & LAYOUT_RTL == 0;
                let mut left = RECT {
                    right: r.left + self.px(42),
                    ..r
                };
                let mut right = RECT {
                    left: r.right - self.px(42),
                    ..r
                };
                if mirror {
                    std::mem::swap(&mut left, &mut right);
                }
                SelectObject(dc, self.icons);
                if row.icon != 0 {
                    SetTextColor(
                        dc,
                        rgb(if selected || item.itemID == QUIT {
                            ui::ACCENT
                        } else {
                            ui::DIM
                        }),
                    );
                    DrawTextW(dc, &row.icon, 1, &mut left, flags | DT_CENTER);
                }
                if item.itemID == PRESETS {
                    let arrow = if self.rtl {
                        w!("\u{e76b}")
                    } else {
                        w!("\u{e76c}")
                    };
                    DrawTextW(dc, arrow, 1, &mut right, flags | DT_CENTER);
                } else if checked {
                    SetTextColor(dc, rgb(ui::GREEN));
                    DrawTextW(dc, w!("\u{e73e}"), 1, &mut right, flags | DT_CENTER);
                }
                r.left += self.px(40);
                r.right -= self.px(40);
                SelectObject(dc, self.font);
                SetTextColor(dc, rgb(if selected { ui::SELECTED_TEXT } else { ui::FG }));
                let direction =
                    if self.rtl { DT_RTLREADING } else { 0 } | if mirror { DT_RIGHT } else { 0 };
                DrawTextW(
                    dc,
                    row.text.as_ptr(),
                    -1,
                    &mut r,
                    flags | direction | DT_END_ELLIPSIS,
                );
            }
            RestoreDC(dc, saved);
            if item.itemID == PRESETS {
                // Windows paints a second, system-coloured submenu arrow after WM_DRAWITEM.
                let area = item.rcItem;
                ExcludeClipRect(dc, area.left, area.top, area.right, area.bottom);
            }
        }
    }
}

impl Drop for Popup {
    fn drop(&mut self) {
        unsafe {
            DestroyMenu(self.menu);
            for object in [self.font, self.icons, self.background] {
                if !object.is_null() {
                    DeleteObject(object);
                }
            }
        }
    }
}

// Called only for WM_MEASUREITEM / WM_DRAWITEM by the tray window procedure.
pub(super) unsafe fn handle(msg: u32, lp: LPARAM) -> bool {
    ACTIVE.with_borrow(|active| {
        let Some(popup) = active else { return false };
        if msg == WM_MEASUREITEM {
            let Some(item) = (unsafe { (lp as *mut MEASUREITEMSTRUCT).as_mut() }) else {
                return false;
            };
            if item.CtlType == ODT_MENU
                && let Some(row) = popup.rows.get(item.itemData)
            {
                popup.measure(item, row);
                return true;
            }
        } else {
            let Some(item) = (unsafe { (lp as *const DRAWITEMSTRUCT).as_ref() }) else {
                return false;
            };
            if item.CtlType == ODT_MENU
                && let Some(row) = popup.rows.get(item.itemData)
            {
                popup.draw(item, row);
                return true;
            }
        }
        false
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(menu: HMENU, position: u32) -> MENUITEMINFOW {
        let mut info = MENUITEMINFOW {
            cbSize: size_of::<MENUITEMINFOW>() as _,
            fMask: MIIM_ID | MIIM_STATE | MIIM_FTYPE | MIIM_SUBMENU | MIIM_DATA,
            ..Default::default()
        };
        assert_ne!(unsafe { GetMenuItemInfoW(menu, position, 1, &mut info) }, 0);
        info
    }

    #[test]
    fn tray_commands_and_checks_survive_custom_drawing() {
        let mut config = Config::default();
        config.save_as("Frost").unwrap();
        config.save_as("Präzision").unwrap();
        for (custom, enabled) in [(false, false), (true, false), (false, true), (true, true)] {
            config.enabled = enabled;
            let popup = Popup::new(&config, false, true, 96, custom);
            let menu = popup.menu;
            let expected = [1, 0, 3, PRESETS, 5, 4, 0, 7, 10, QUIT];
            assert_eq!(unsafe { GetMenuItemCount(menu) }, expected.len() as i32);
            for (pos, id) in expected.into_iter().enumerate() {
                let info = item(menu, pos as u32);
                assert_eq!(info.wID, id);
                assert_eq!(info.fType & MFT_OWNERDRAW != 0, custom);
                assert_eq!(info.fType & MFT_SEPARATOR != 0, id == 0);
                assert_eq!(
                    info.fState & MFS_CHECKED != 0,
                    id == 10 || (id == 3 && enabled)
                );
            }
            let sub = item(menu, 3).hSubMenu;
            for pos in 0..2 {
                let preset = item(sub, pos);
                assert_eq!(preset.wID, 100 + pos);
                assert_eq!(preset.fType & MFT_OWNERDRAW != 0, custom);
                assert_eq!(preset.fState & MFS_CHECKED != 0, pos == 1);
                assert_eq!(
                    popup.rows[preset.dwItemData].text,
                    wide(&config.presets[pos as usize].name)
                );
            }
        }
    }
}
