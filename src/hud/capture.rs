use super::{Pixels, Request, Viewport};
use std::ptr::{NonNull, null_mut};
use std::time::{Duration, Instant};
use windows_sys::Win32::{
    Foundation::{HWND, POINT, RECT},
    Graphics::Gdi::*,
    UI::WindowsAndMessaging::*,
};

impl Viewport {
    fn current(self) -> bool {
        let hwnd = self.hwnd as HWND;
        let mut origin = POINT::default();
        let mut rect = RECT::default();
        let mut clip = RECT::default();
        unsafe {
            !hwnd.is_null()
                && GetForegroundWindow() == hwnd
                && IsIconic(hwnd) == 0
                && GetClientRect(hwnd, &mut rect) != 0
                && rect.right == self.width
                && rect.bottom == self.height
                && ClientToScreen(hwnd, &mut origin) != 0
                && (origin.x, origin.y) == (self.x, self.y)
                && GetClipCursor(&mut clip) != 0
                && super::center_lock((self.x + self.width / 2, self.y + self.height / 2), clip)
        }
    }
}

// One reusable DIB per region on the sampler thread. Neither the full
// desktop nor a frame history is allocated. The screen DC is short-lived.
struct Region {
    dc: HDC,
    bitmap: HBITMAP,
    old: HGDIOBJ,
    data: NonNull<[u8; 4]>,
    width: i32,
    height: i32,
}
impl Region {
    fn new(width: i32, height: i32) -> Option<Self> {
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB,
                ..Default::default()
            },
            ..Default::default()
        };
        unsafe {
            let dc = CreateCompatibleDC(null_mut());
            if dc.is_null() {
                return None;
            }
            let mut raw = null_mut();
            let bitmap = CreateDIBSection(dc, &info, DIB_RGB_COLORS, &mut raw, null_mut(), 0);
            let old = if bitmap.is_null() {
                null_mut()
            } else {
                SelectObject(dc, bitmap)
            };
            if old.is_null() || raw.is_null() {
                DeleteDC(dc);
                if !bitmap.is_null() {
                    DeleteObject(bitmap);
                }
                return None;
            }
            Some(Self {
                dc,
                bitmap,
                old,
                data: NonNull::new(raw.cast())?,
                width,
                height,
            })
        }
    }
    fn read(&mut self, x: i32, y: i32) -> Option<Pixels<'_>> {
        unsafe {
            let screen = GetDC(null_mut());
            if screen.is_null() {
                return None;
            }
            let ok = BitBlt(
                self.dc,
                0,
                0,
                self.width,
                self.height,
                screen,
                x,
                y,
                SRCCOPY,
            );
            ReleaseDC(null_mut(), screen);
            if ok == 0 || GdiFlush() == 0 {
                return None;
            }
            // A top-down 32bpp DIB has exactly width*4 bytes per row. The
            // borrow prevents another blit or deletion until analysis ends.
            let bgra =
                std::slice::from_raw_parts(self.data.as_ptr(), (self.width * self.height) as usize);
            Some(Pixels {
                bgra,
                width: self.width,
                height: self.height,
            })
        }
    }
}
impl Drop for Region {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.old);
            DeleteObject(self.bitmap);
            DeleteDC(self.dc);
        }
    }
}

struct Regions {
    belt: Region,
    map: Region,
    center: Region,
    scale: f32,
}
impl Regions {
    fn new(view: Viewport) -> Option<Self> {
        let scale = view.height as f32 / 1080.;
        let even = |n: f32| ((n * scale / 2.).ceil() as i32) * 2;
        Some(Self {
            belt: Region::new(even(800.), even(168.))?,
            map: Region::new(even(112.), even(440.))?,
            center: {
                let size = super::dot_side(scale);
                Region::new(size, size)?
            },
            scale,
        })
    }
}
#[derive(Default)]
pub(super) struct Sampler {
    buffers: Option<Regions>,
    dimensions: (i32, i32),
    retry: Option<Instant>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Probe {
    Belt,
    Map,
    Dot,
}
impl Sampler {
    fn prepare(
        &mut self,
        view: Viewport,
        now: Instant,
        allocate: impl FnOnce(Viewport) -> Option<Regions>,
    ) {
        let dims = (view.width, view.height);
        if self.dimensions == dims && self.retry.is_none_or(|deadline| now < deadline) {
            return;
        }
        self.dimensions = dims;
        self.buffers = None;
        self.retry = None;
        if (480..=4320).contains(&view.height) && view.width >= view.height {
            self.buffers = allocate(view);
            if self.buffers.is_none() {
                self.retry = Some(now + Duration::from_secs(1));
            }
        }
    }

    pub(super) fn check(&mut self, job: &Request, probe: Probe) -> bool {
        let v = job.view;
        if !v.current() {
            return false;
        }
        self.prepare(v, job.sent, Regions::new);
        let Some(buf) = self.buffers.as_mut() else {
            return false;
        };
        let cx = v.x + v.width / 2;
        let cy = v.y + v.height / 2;
        let allowed = match probe {
            Probe::Belt => buf
                .belt
                .read(cx - buf.belt.width / 2, v.y + v.height - buf.belt.height)
                .is_some_and(|p| p.hotbar(buf.scale)),
            Probe::Map => buf
                .map
                .read(v.x + v.width - buf.map.width, cy)
                .is_some_and(|p| !p.map(buf.scale)),
            Probe::Dot => buf
                .center
                .read(cx - buf.center.width / 2, cy - buf.center.height / 2)
                .is_some_and(|p| !p.dot(buf.scale, job.overlay.as_deref())),
        };
        allowed && v.current()
    }
}

#[test]
fn retry_transient_allocation_failures_only() {
    let mut sampler = Sampler::default();
    let mut view = Viewport {
        hwnd: 0,
        x: 0,
        y: 0,
        width: 1920,
        height: 1080,
    };
    let now = Instant::now();
    sampler.prepare(view, now, |_| None);
    sampler.prepare(view, now + Duration::from_millis(900), |_| panic!());
    let mut retried = false;
    sampler.prepare(view, now + Duration::from_secs(1), |_| {
        retried = true;
        None
    });
    assert!(retried);
    view.height = 200;
    sampler.prepare(view, now + Duration::from_secs(1), |_| panic!());
    sampler.prepare(view, now + Duration::from_secs(5), |_| panic!());
    assert!(sampler.retry.is_none());
}
