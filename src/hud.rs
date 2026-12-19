//! Positive gameplay detection. All coordinates refer to physical client pixels.
mod capture;
#[cfg(test)]
mod tests;

use capture::{Probe, Sampler};
use resvg::tiny_skia::Pixmap;
use std::{
    sync::{
        Arc,
        mpsc::{self, Receiver, SyncSender},
    },
    time::{Duration, Instant},
};
use windows_sys::Win32::Foundation::RECT;

pub fn center_lock((x, y): (i32, i32), clip: RECT) -> bool {
    // Unity can report a zero-area or a one-pixel clipping rectangle.
    [clip.left, clip.right].iter().all(|v| v.abs_diff(x) <= 2)
        && [clip.top, clip.bottom].iter().all(|v| v.abs_diff(y) <= 2)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Viewport {
    pub hwnd: usize,
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

struct Request {
    view: Viewport,
    overlay: Option<Arc<Pixmap>>,
    generation: u64,
    sent: Instant,
}
struct ResultFrame {
    generation: u64,
    sent: Instant,
    show: bool,
    interval: Duration,
}
struct Worker {
    tx: SyncSender<Request>,
    rx: Receiver<ResultFrame>,
}
impl Worker {
    fn start() -> Option<Self> {
        let (tx, jobs) = mpsc::sync_channel::<Request>(1);
        let (results, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("hud".into())
            .spawn(move || {
                use windows_sys::Win32::System::Threading::{
                    GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL,
                };
                unsafe {
                    SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
                }
                let mut reader = Sampler::default();
                let mut scans = Scans::default();
                // Release the DIBs and the thread after a pause or game exit.
                while let Ok(job) = jobs.recv_timeout(Duration::from_secs(3)) {
                    let probe = scans.next(job.generation, job.sent);
                    let start = Instant::now();
                    let allowed = job.sent.elapsed() < MAX_AGE && reader.check(&job, probe);
                    let (show, interval) = scans.finish(probe, allowed, start.elapsed());
                    if results
                        .send(ResultFrame {
                            generation: job.generation,
                            sent: job.sent,
                            show,
                            interval,
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .ok()?;
        Some(Self { tx, rx })
    }
}

const MAX_AGE: Duration = Duration::from_millis(300);

// One screen read per turn. The center changes fastest. Changes in focus,
// mouse capture and window geometry invalidate all previous evidence.
const ORDER: [Probe; 6] = [
    Probe::Belt,
    Probe::Dot,
    Probe::Map,
    Probe::Dot,
    Probe::Map,
    Probe::Dot,
];
#[derive(Default)]
struct Scans {
    previous: Option<(u64, Instant)>,
    step: usize,
    ready: bool,
    clear_center: bool,
    blocked: Option<Probe>,
}
impl Scans {
    fn next(&mut self, generation: u64, sent: Instant) -> Probe {
        if self
            .previous
            .is_none_or(|(id, t)| id != generation || sent.saturating_duration_since(t) >= MAX_AGE)
        {
            *self = Self::default();
        }
        self.previous = Some((generation, sent));
        self.blocked.unwrap_or(ORDER[self.step])
    }
    fn finish(&mut self, probe: Probe, allowed: bool, elapsed: Duration) -> (bool, Duration) {
        if !allowed && probe != Probe::Dot {
            self.blocked = Some(probe);
            self.ready = false;
            self.clear_center = false;
            return (false, Duration::from_millis(200));
        }
        if self.blocked.take().is_some() {
            // A recovered belt already counts as the first check. On leaving
            // the map we need fresh belt and center evidence.
            self.step = usize::from(probe == Probe::Belt);
        } else {
            if probe == Probe::Dot {
                self.clear_center = allowed;
            }
            if self.step == 2 {
                self.ready = true;
            }
            self.step = (self.step + 1) % ORDER.len();
        }
        // Keep the first confirmation short. Back off when a driver stalls
        // instead of immediately scheduling another synchronous read.
        let delay = if self.ready {
            (elapsed * 10).clamp(Duration::from_millis(80), Duration::from_millis(125))
        } else {
            Duration::from_millis(30)
        };
        (self.ready && self.clear_center, delay)
    }
}
#[derive(Default)]
pub struct Detector {
    worker: Option<Worker>,
    view: Option<Viewport>,
    generation: u64,
    pending: bool,
    last: Option<ResultFrame>,
    next: Option<Instant>,
}
impl Detector {
    // Never queue a backlog or wait for a screen read on the hotkey thread.
    pub fn visible(&mut self, view: Option<Viewport>, overlay: Option<&Arc<Pixmap>>) -> bool {
        if self.view != view {
            self.generation = self.generation.wrapping_add(1);
            self.view = view;
            self.last = None;
            self.next = None;
        }
        let Some(view) = view else { return false };
        let now = Instant::now();
        if self.worker.is_none() && self.next.is_none_or(|t| now >= t) {
            self.worker = Worker::start();
            self.next = self.worker.is_none().then(|| now + Duration::from_secs(5));
        }
        let Some(worker) = &self.worker else {
            return false;
        };
        if self.pending {
            match worker.rx.try_recv() {
                Ok(frame) => {
                    self.pending = false;
                    if frame.generation == self.generation {
                        self.next = Some(
                            (frame.sent + frame.interval).max(now + Duration::from_millis(12)),
                        );
                        self.last = Some(frame);
                    }
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    *self = Self::default();
                    return false;
                }
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        if !self.pending && self.next.is_none_or(|t| now >= t) {
            let job = Request {
                view,
                generation: self.generation,
                sent: now,
                overlay: overlay.cloned(),
            };
            if worker.tx.try_send(job).is_err() {
                // The worker has timed out. Start a fresh one on the next tick.
                *self = Self::default();
                return false;
            }
            self.pending = true;
        }
        self.last
            .as_ref()
            .is_some_and(|s| s.show && s.sent.elapsed() < MAX_AGE)
    }
}

// Include the two-pixel outside edge used by the largest candidate disk.
fn dot_side(scale: f32) -> i32 {
    2 * ((5. * scale * 1.3).round() as i32 + 2)
}

// A borrowed, top-down 32-bit Windows DIB. Ignore the reserved alpha byte.
struct Pixels<'a> {
    bgra: &'a [[u8; 4]],
    width: i32,
    height: i32,
}
impl Pixels<'_> {
    fn rgb(&self, x: i32, y: i32) -> [u8; 3] {
        let [b, g, r, _] = self.bgra[(y * self.width + x) as usize];
        [r, g, b]
    }
    fn light(&self, x: i32, y: i32) -> i32 {
        let [r, g, b] = self.rgb(x, y);
        (i32::from(r) + 2 * i32::from(g) + i32::from(b)) / 4
    }

    // Look for repeated slot boundaries, not an absolute grey value. The
    // translucent belt may be darker OR lighter than the world behind it.
    fn hotbar(&self, scale: f32) -> bool {
        let base = 96. * scale;
        let h = self.height;
        let standard = base.round() as i32;
        let alternatives = (base * 0.65).round() as i32..=(base * 1.25).round() as i32;
        for pitch in std::iter::once(standard).chain(alternatives.filter(|&p| p != standard)) {
            let unit = pitch as f32 / 96.;
            let px = |n: f32| (n * unit).round() as i32;
            let x0 = self.width / 2 - px(299.);
            let step = px(2.).max(1);
            let edge = |x: i32, y: i32| self.light(x, y + step) - self.light(x, y - step);
            // HUD scale and the bottom margin can vary independently.
            let margin = px(27.);
            let fixed = (27. * scale).round() as i32;
            for margin in std::iter::once(margin).chain((margin != fixed).then_some(fixed)) {
                let bottom = h - margin;
                let top = bottom - px(90.);
                if x0 <= step || top <= step || x0 + 6 * pitch >= self.width {
                    continue;
                }
                let mut slots = 0;
                for slot in 0..6 {
                    let x = x0 + slot * pitch;
                    // Opposite edges of a slot should change in opposite
                    // directions. High-frequency terrain alone is not a belt.
                    let mut votes = 0i32;
                    for dx in [16., 32., 48., 64., 80.] {
                        let sample = x + px(dx);
                        let a = edge(sample, top);
                        let b = edge(sample, bottom);
                        if a.abs() >= 10 && b.abs() >= 10 && a.signum() != b.signum() {
                            votes += a.signum();
                        }
                    }
                    if votes.abs() >= 3 {
                        slots += 1
                    }
                    if slots + 5 - slot < 4 {
                        break;
                    }
                }
                if slots < 4 {
                    continue;
                }
                let gaps = (1..6)
                    .filter(|i| {
                        let x = x0 + i * pitch;
                        [14., 30., 46., 62., 78.]
                            .iter()
                            .filter(|&&dy| {
                                let y = top + px(dy);
                                (self.light(x - px(10.), y) - self.light(x - px(3.), y)).abs() >= 10
                            })
                            .count()
                            >= 3
                    })
                    .count();
                if gaps >= 3 {
                    return true;
                }
            }
        }
        false
    }

    // The map also displays the belt. Match both rails, the round Follow
    // Player button and its brighter central icon, anchored to the right.
    fn map(&self, scale: f32) -> bool {
        for percent in std::iter::once(100).chain((65..=125).step_by(2)) {
            let s = scale * percent as f32 / 100.;
            let px = |n: i32| (n as f32 * s).round() as i32;
            let cx = self.width - px(56);
            let cy = px(314);
            if cx < px(29) || cy + px(27) >= self.height {
                continue;
            }
            let mut misses = 0;
            for dy in [10, 33, 65, 112, 135, 180, 215, 229] {
                if [-28, 28]
                    .iter()
                    .any(|&dx| self.rgb(cx + px(dx), px(dy)).iter().any(|&v| v > 29))
                {
                    misses += 1;
                    if misses > 2 {
                        break;
                    }
                }
            }
            if misses > 2 {
                continue;
            }
            let ring = [
                (-20, -18),
                (0, -24),
                (20, -18),
                (24, 0),
                (20, 18),
                (0, 24),
                (-20, 18),
                (-24, 0),
            ];
            let grey = ring
                .iter()
                .filter(|&&(dx, dy)| {
                    let [r, g, b] = self.rgb(cx + px(dx), cy + px(dy));
                    (58..=100).contains(&g) && r.abs_diff(g) < 12 && b.abs_diff(g) < 12
                })
                .count();
            if grey >= 6 && self.light(cx, cy) > 106 {
                return true;
            }
        }
        false
    }

    // A filled near-white disk with a contrasting outside edge. Ignore
    // pixels painted by our own overlay, including its antialiased outline.
    fn dot(&self, scale: f32, overlay: Option<&Pixmap>) -> bool {
        // Every accepted disk needs at least eight bright pixels. In most
        // frames there are none. Avoid geometry and mask lookups then.
        if self
            .bgra
            .iter()
            .filter(|p| p[0] >= 198 && p[1] >= 198 && p[2] >= 198)
            .nth(7)
            .is_none()
        {
            return false;
        }
        let expected = 5. * scale;
        for radius in ((expected * 0.65).round() as i32).max(3)..=dot_side(scale) / 2 - 2 {
            let mut inside = 0;
            let mut white = 0;
            let mut outside = 0;
            let mut dark = 0;
            let mut quadrants = 0u8;
            let mut corners = 0;
            let mut corner_dark = 0;
            let r = radius as f32;
            let extent = radius + 2;
            for dy in -extent..extent {
                for dx in -extent..extent {
                    let x = (dx as f32 + 0.5).abs();
                    let y = (dy as f32 + 0.5).abs();
                    let d = x * x + y * y;
                    if d > (r + 1.9).powi(2) {
                        continue;
                    }
                    if let Some(pm) = overlay {
                        let ox = dx + pm.width() as i32 / 2;
                        let oy = dy + pm.height() as i32 / 2;
                        if ox >= 0
                            && oy >= 0
                            && ox < pm.width() as i32
                            && oy < pm.height() as i32
                            && pm
                                .pixel(ox as u32, oy as u32)
                                .is_some_and(|p| p.alpha() > 0)
                        {
                            continue;
                        }
                    }
                    let [red, green, blue] = self.rgb(self.width / 2 + dx, self.height / 2 + dy);
                    let low = red.min(green).min(blue);
                    let bright = low >= 198 && red.max(green).max(blue) - low <= 30;
                    if d <= (r - 0.45).powi(2) {
                        inside += 1;
                        if bright {
                            white += 1;
                            quadrants |= 1 << ((dx >= 0) as u8 + 2 * (dy >= 0) as u8);
                        }
                    } else if d >= (r + 0.3).powi(2) {
                        outside += 1;
                        dark += i32::from(!bright);
                        if x < r && y < r {
                            corners += 1;
                            corner_dark += i32::from(!bright);
                        }
                    }
                }
            }
            if inside >= 8
                && white * 100 >= inside * 94
                && quadrants == 15
                && outside >= 8
                && dark * 100 >= outside * 90
                && corner_dark * 4 >= corners * 3
            {
                return true;
            }
        }
        false
    }
}
