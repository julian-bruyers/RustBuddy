use crate::i18n::t;
use crate::{
    art,
    config::{self, Config, Key},
    gamma::{self, Gamma},
    platform::{self, Game, Layer, Tray},
};
use iced::futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use std::{
    sync::{
        Arc,
        mpsc::{self, Sender},
    },
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    System::Threading::GetCurrentThreadId,
    UI::{Shell::NIM_ADD, WindowsAndMessaging::*},
};

#[derive(Debug, Clone)]
pub struct Commands {
    sender: Sender<Command>,
    thread: u32,
}
impl Commands {
    #[cfg(test)]
    pub fn test_channel() -> (Self, mpsc::Receiver<Command>) {
        let (sender, receiver) = mpsc::channel();
        (Self { sender, thread: 0 }, receiver)
    }
    pub fn send(&self, command: Command) {
        if self.sender.send(command).is_ok() {
            // Wake the message pump immediately, even when the game isn't running.
            unsafe {
                PostThreadMessageW(self.thread, WM_NULL, 0, 0);
            }
        }
    }
}

// These fields have two writers. Only a new GUI revision may replace
// a worker selection that has not reached the settings window yet.
#[derive(Debug, Clone, Copy, Default)]
pub struct Revisions {
    pub enabled: u64,
    pub sight: u64,
    pub night: u64,
}
impl Revisions {
    pub fn merge(&mut self, current: &Config, next: &mut Config, incoming: Self) {
        if self.enabled == incoming.enabled {
            next.enabled = current.enabled;
        }
        if self.sight == incoming.sight {
            next.current = current.current.clone();
            next.selected = current.selected;
        }
        if self.night == incoming.night {
            next.gamma = current.gamma;
            next.night.selected = current.night.selected;
            next.night.tuning = current.night.tuning;
        }
        *self = incoming;
    }
}

#[derive(Debug, Clone)]
pub enum Command {
    Settings(Box<Config>, Revisions),
    Capture(bool),
    Reset,
    ToggleGamma,
}
#[derive(Default, Debug, Clone, PartialEq)]
pub struct Status {
    pub running: bool,
    pub focus: bool,
    pub screen: String,
    pub hdr: bool,
    pub gamma: String,
    pub error: Option<String>,
}
#[derive(Debug, Clone)]
pub enum Event {
    Ready(Commands),
    Open,
    Exit,
    Enabled(bool, u64),
    Select(String, u64),
    Night(usize, u64),
    Status(Status),
    Captured(Key),
    Update,
    Warning(String),
    Startup(bool),
}
pub fn events() -> UnboundedReceiver<Event> {
    let (tx, rx) = unbounded();
    std::thread::spawn(move || {
        let (send, recv) = mpsc::channel();
        // Create the thread's message queue before publishing its id.
        let thread = unsafe {
            PeekMessageW(&mut MSG::default(), std::ptr::null_mut(), 0, 0, PM_NOREMOVE);
            GetCurrentThreadId()
        };
        if tx
            .unbounded_send(Event::Ready(Commands {
                sender: send,
                thread,
            }))
            .is_err()
        {
            return;
        }
        if let Ok(Command::Settings(c, revisions)) = recv.recv()
            && let Err(e) = run(*c, revisions, &tx, recv)
        {
            platform::alert(&e.to_string());
            config::log(&e.to_string());
        }
        let _ = tx.unbounded_send(Event::Exit);
    });
    rx
}
fn visible(c: &Config, game: &Game, gameplay: bool) -> bool {
    game.focused && c.enabled && (!c.auto_hide || (game.captured && gameplay))
}

const SLIDE: Duration = Duration::from_millis(220);
const HOLD: Duration = Duration::from_millis(1500);

struct Notice {
    text: String,
    start: Instant,
}

impl Notice {
    // Both directions use the same timeline, so a new message can reverse
    // an outgoing slide without jumping back to the edge of the game.
    fn phase(&self, now: Instant) -> Option<Duration> {
        let elapsed = now.duration_since(self.start);
        let remaining = (SLIDE + HOLD + SLIDE).saturating_sub(elapsed);
        (!remaining.is_zero()).then_some(elapsed.min(SLIDE).min(remaining))
    }

    fn replace(current: &mut Option<Self>, text: String, now: Instant) {
        let phase = current
            .as_ref()
            .and_then(|n| n.phase(now))
            .unwrap_or_default();
        *current = Some(Self {
            text,
            start: now - phase,
        });
    }

    fn progress(&self, now: Instant) -> Option<f32> {
        let t = self.phase(now)?.div_duration_f32(SLIDE);
        Some(t * (2.0 - t))
    }
}

fn run(
    mut c: Config,
    mut revisions: Revisions,
    tx: &UnboundedSender<Event>,
    rx: mpsc::Receiver<Command>,
) -> anyhow::Result<()> {
    let send = |e| {
        let _ = tx.unbounded_send(e);
    };
    let mut gamma = Gamma::default();
    gamma.recover();
    let tray = Tray::new()?;
    let focus_watch = platform::FocusWatch::new();
    let mut game = Game::default();
    let mut cross = Layer::default();
    let mut detector = crate::hud::Detector::default();
    let mut toast = Layer::default();
    let mut status = Status::default();
    let mut display = None;
    let mut next_check = Instant::now();
    let mut binding = ResetBinding::default();
    let mut capture = false;
    let mut previous = [false; 8];
    let mut notice = None;
    let mut serial = 0u64;
    let mut notice_serial = 0;
    let mut needs_render = true;
    let mut bitmap = None;
    let mut app_error = None;
    let mut last_error = None;
    'worker: loop {
        let events = tray.events();
        let now = Instant::now();
        let was_focused = game.focused;
        let was_running = game.running();
        if now >= next_check || events.contains(&8) {
            game.display_changed();
        }
        game.refresh(c.enabled && c.auto_hide);
        if was_running && !game.running() {
            gamma.requested = false;
            display = None;
            app_error = None;
        }
        if !game.focused {
            cross.hide();
            toast.hide();
            notice = None;
        }
        let mut actions = Vec::new();
        for cmd in rx.try_iter() {
            match cmd {
                Command::Settings(mut next, incoming) => {
                    revisions.merge(&c, &mut next, incoming);
                    needs_render |= next.current != c.current;
                    if c.language != next.language {
                        let _ = tray.icon(windows_sys::Win32::UI::Shell::NIM_MODIFY);
                        notice = None;
                    }
                    c = *next;
                }
                Command::Reset => actions.push(4),
                Command::ToggleGamma => actions.push(5),
                Command::Capture(on) => {
                    capture = on;
                    if on {
                        tray.reset_binding(Key::default());
                        binding = ResetBinding::default();
                    }
                }
            }
        }
        if tx.is_closed() {
            break;
        }
        if capture && let Some(key) = platform::capture() {
            capture = false;
            send(Event::Captured(key));
        }
        if !capture && binding.update(c.keys[2], now, |key| tray.reset_binding(key)) {
            send(Event::Warning(t().conflict.into()));
        }
        if !capture {
            for (i, key) in c.bindings().enumerate() {
                if i == 2 && key.code > 6 {
                    continue;
                }
                let held = (game.focused || i == 2) && platform::down(key.code);
                if held && !previous[i] && (was_focused || i == 2) && platform::mods() == key.mods {
                    actions.push([5, 3, 4, 11, 12, 1, 13, 14][i]);
                }
                previous[i] = held;
            }
        }
        actions.extend(events);
        let mut notice_new = None;
        for a in actions {
            let a = if a == 2 {
                // Pop-up menus run a modal Windows message loop. Pause before entering it.
                cross.hide();
                toast.hide();
                gamma.sync(None, &c);
                let v = tray.popup(&c, gamma.requested);
                game.refresh(c.enabled && c.auto_hide);
                v
            } else {
                a
            };
            match a {
                1 => send(Event::Open),
                3 => {
                    c.enabled = !c.enabled;
                    send(Event::Enabled(c.enabled, revisions.enabled));
                    notice_new = Some(
                        if c.enabled {
                            t().cross_on
                        } else {
                            t().cross_off
                        }
                        .into(),
                    );
                }
                4 => {
                    gamma.reset();
                    notice_new = Some(
                        if gamma.error.is_some() {
                            t().reset_failed
                        } else {
                            t().reset_done
                        }
                        .into(),
                    );
                }
                5 => {
                    if gamma.error.is_some() {
                        gamma.reset();
                    } else if game.running() {
                        gamma.requested = !gamma.requested;
                        next_check = now;
                        notice_new = Some(String::new());
                    } else {
                        send(Event::Open);
                    }
                }
                6 => break 'worker,
                7 => send(Event::Update),
                8 => {
                    next_check = now;
                }
                9 => {
                    let _ = tray.icon(NIM_ADD);
                }
                10 => {
                    if let Err(e) = platform::set_autostart(!platform::autostart()) {
                        send(Event::Warning(e.to_string()));
                    }
                    send(Event::Startup(platform::autostart()));
                }
                13 | 14 => {
                    c.cycle_night(a == 14);
                    notice_new = Some(format!(
                        "{} · {}",
                        t().gamma,
                        c.night.name(c.night.selected)
                    ));
                    send(Event::Night(c.night.selected, revisions.night));
                }
                11 | 12 | 100..=163 => {
                    if a >= 100 {
                        c.choose((a - 100) as usize)
                    } else {
                        c.cycle(a == 12)
                    }
                    if let Some(p) = c.selected {
                        needs_render = true;
                        notice_new = Some(c.presets[p].name.clone());
                        send(Event::Select(c.presets[p].name.clone(), revisions.sight));
                    }
                }
                _ => {}
            }
        }
        if game.focused
            && (!was_focused
                || now >= next_check
                || display
                    .as_ref()
                    .is_none_or(|s: &gamma::Screen| s.gdi != game.gdi)
                    && app_error.is_none())
        {
            match gamma::screen(&game.gdi) {
                Ok(s) => {
                    display = Some(s);
                    app_error = None;
                }
                Err(e) => {
                    display = None;
                    app_error = Some(e.to_string());
                }
            }
            next_check = now
                + Duration::from_secs(if gamma.requested || app_error.is_some() {
                    2
                } else {
                    15
                });
        }
        let d = display
            .as_ref()
            .filter(|s| game.focused && s.gdi == game.gdi);
        gamma.sync(d, &c);
        let state = if gamma.error.is_some() {
            t().error
        } else if gamma.active() {
            t().active
        } else if gamma.requested {
            t().paused
        } else {
            t().off
        };
        let error = gamma.error.clone().or_else(|| app_error.clone());
        if error != last_error {
            if let Some(e) = &error {
                send(Event::Warning(e.clone()));
                if game.focused {
                    notice_new = Some(t().check_settings.into());
                } else {
                    send(Event::Open);
                }
            }
            last_error = error.clone();
        }
        if status.running != game.running()
            || status.focus != game.focused
            || status.gamma != state
            || status.error != error
            || status.screen != display.as_ref().map_or("", |s| &s.label)
            || status.hdr != display.as_ref().is_some_and(|s| s.advanced)
        {
            status = Status {
                running: game.running(),
                focus: game.focused,
                screen: display
                    .as_ref()
                    .map_or_else(String::new, |s| s.label.clone()),
                hdr: display.as_ref().is_some_and(|s| s.advanced),
                gamma: state.into(),
                error,
            };
            send(Event::Status(status.clone()));
        }
        if !c.notifications || !game.focused {
            notice = None;
        } else if let Some(note) = notice_new {
            let text = if note.is_empty() {
                if status.hdr {
                    t().no_hdr.into()
                } else {
                    format!("{} · {state}", t().gamma)
                }
            } else {
                note
            };
            Notice::replace(&mut notice, text, Instant::now());
            notice_serial += 1;
        }
        let view = if c.enabled && c.auto_hide {
            game.viewport()
        } else {
            None
        };
        let mask = if cross.shown_at(game.center) {
            bitmap.as_ref()
        } else {
            None
        };
        let gameplay = detector.visible(view, mask);
        if visible(&c, &game, gameplay) {
            if needs_render {
                bitmap = match art::render(&c.current) {
                    Ok((pm, _)) => Some(Arc::new(pm)),
                    Err(e) => {
                        send(Event::Warning(e.to_string()));
                        None
                    }
                };
                serial += 1;
                needs_render = false;
            }
            if let Some(pm) = bitmap.as_ref() {
                cross.present_crosshair(game.center, serial, pm)?;
            } else {
                cross.hide();
            }
        } else {
            cross.hide();
        }
        if let Some(note) = &notice
            && let Some(progress) = note.progress(Instant::now())
        {
            toast.present_notice(&game, progress, notice_serial, &note.text)?;
        } else {
            notice = None;
            toast.hide();
        }
        let wait = if game.focused || capture || matches!(c.keys[2].code, 5 | 6) {
            12
        } else if !focus_watch.available() {
            120
        } else if game.running() || binding.retry.is_some() {
            1000 // Check if a background game was closed.
        } else {
            30_000 // Safety recheck in case Windows missed a focus notification.
        };
        unsafe {
            MsgWaitForMultipleObjectsEx(
                0,
                std::ptr::null(),
                wait,
                QS_ALLINPUT,
                MWMO_INPUTAVAILABLE,
            );
        }
    }
    gamma.reset();
    if let Some(e) = &gamma.error {
        platform::alert(e);
    }
    Ok(())
}
#[derive(Default)]
struct ResetBinding {
    key: Option<Key>,
    retry: Option<Instant>,
}
impl ResetBinding {
    // Report a conflict once, then retry quietly until the key is free.
    fn update(&mut self, key: Key, now: Instant, register: impl FnOnce(Key) -> bool) -> bool {
        let changed = self.key != Some(key);
        if !changed && self.retry.is_none_or(|deadline| now < deadline) {
            return false;
        }
        self.key = Some(key);
        self.retry = (!register(key)).then(|| now + Duration::from_secs(2));
        changed && self.retry.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reset_retries_conflicts_without_repeating_warnings() {
        let mut binding = ResetBinding::default();
        let now = Instant::now();
        let key = Config::default().keys[2];
        assert!(binding.update(key, now, |_| false));
        assert!(!binding.update(key, now, |_| panic!()));
        assert!(!binding.update(key, now + Duration::from_secs(2), |_| false));
        assert!(!binding.update(key, now + Duration::from_secs(4), |_| true));
        assert!(binding.retry.is_none());
        assert!(!binding.update(key, now + Duration::from_secs(9), |_| panic!()));
    }

    #[test]
    fn notice_slides_holds_and_reverses_on_replacement() {
        let start = Instant::now();
        let mut current = None;
        Notice::replace(&mut current, "A".into(), start);
        let note = current.as_ref().unwrap();
        let exit = start + SLIDE + HOLD;
        assert_eq!(note.progress(start), Some(0.0));
        assert_eq!(note.progress(start + SLIDE / 2), Some(0.75));
        assert_eq!(note.progress(start + SLIDE), Some(1.0));
        assert_eq!(note.progress(exit), Some(1.0));
        assert_eq!(note.progress(exit + SLIDE), None);

        let halfway = exit + SLIDE / 2;
        assert_eq!(note.progress(halfway), Some(0.75));
        Notice::replace(&mut current, "B".into(), halfway);
        let next = current.unwrap();
        assert_eq!(next.text, "B");
        assert_eq!(next.progress(halfway), Some(0.75));
        assert_eq!(next.progress(halfway + SLIDE / 2), Some(1.0));
    }

    #[test]
    fn hide_never_turns_on_manual_off() {
        let mut c = Config::default();
        let mut g = Game::default();
        assert!(!visible(&c, &g, true));
        g.focused = true;
        assert!(!visible(&c, &g, true));
        g.captured = true;
        assert!(!visible(&c, &g, true));
        c.enabled = true;
        assert!(!visible(&c, &g, false));
        assert!(visible(&c, &g, true));
        c.enabled = false;
        assert!(!visible(&c, &g, true));
        c.auto_hide = false;
        assert!(!visible(&c, &g, true));
        c.enabled = true;
        g.captured = false;
        assert!(visible(&c, &g, false));
        g.focused = false;
        assert!(!visible(&c, &g, true));
    }
}
