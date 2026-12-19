use crate::i18n::t;
use crate::{
    art,
    config::{self, Config, Key},
    platform,
    runtime::{self, Command, Event, Status},
    update::{self, Installer, Outcome, Release},
};
use anyhow::{Result, ensure};
use iced::{Subscription, Task, widget::image, window};
use std::{
    cell::OnceCell,
    fs,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

#[cfg(test)]
mod showcase;

#[test]
fn update_results_stay_on_settings_after_switching_tabs() -> Result<()> {
    let mut app = App::new(Config::default(), String::from("Other message"), true);
    let release =
        serde_json::from_str(r#"{"tag_name":"v2.0.0","draft":false,"prerelease":false}"#)?;
    for result in [
        Ok(Outcome::Current),
        Err("Offline".into()),
        Ok(Outcome::Available(release)),
    ] {
        drop(app.handle(Msg::Page(crate::ui::SETTINGS_PAGE))?);
        // Drop the network task and deliver its result after leaving the tab.
        drop(app.handle(Msg::Check)?);
        assert!(matches!(
            app.update_status,
            UpdateStatus::Checking { manual: true }
        ));
        drop(app.handle(Msg::Page(1))?);
        drop(app.handle(Msg::Checked(result.clone()))?);
        assert_eq!(app.page, 1);
        assert!(app.window.is_none());
        assert_eq!(app.message, "Other message");
        match (&app.update_status, result) {
            (UpdateStatus::Current, Ok(Outcome::Current)) => {}
            (UpdateStatus::Failed(e), Err(error)) => assert_eq!(*e, error),
            (UpdateStatus::Available(r), Ok(Outcome::Available(info))) => {
                assert_eq!(r.tag_name, info.tag_name)
            }
            _ => panic!("missing update feedback"),
        }
    }
    drop(app.handle(Msg::Later)?);
    assert!(matches!(app.update_status, UpdateStatus::Idle));
    Ok(())
}

#[test]
fn saving_presets_only_shows_errors() -> Result<()> {
    let mut app = App::new(Config::default(), String::new(), true);
    drop(app.handle(Msg::Name("Frost".into()))?);
    drop(app.handle(Msg::SaveAs)?);
    assert!(app.message.is_empty());
    drop(app.handle(Msg::Size(48))?);
    drop(app.handle(Msg::Save)?);
    assert!(app.message.is_empty());
    assert_eq!(app.c.presets[0].sight.size, 48);

    // Saving a second preset with the same name must still report the error.
    drop(app.update(Msg::SaveAs));
    assert!(!app.message.is_empty());
    Ok(())
}

#[test]
fn opacity_reuses_preview_and_svg_data() -> Result<()> {
    let mut profile = Config::default();
    profile.current.svg = Some(art::FORMS[1].into());
    profile.save_as("First")?;
    let copy = profile.clone();
    assert!(Arc::ptr_eq(&profile.presets, &copy.presets));
    let mut app = App::new(profile, String::new(), true);
    let image_id = app.preview.id();
    drop(app.handle(Msg::Alpha(39))?);
    assert_eq!(app.preview.id(), image_id);
    assert_eq!(app.c.current.alpha, 39);
    drop(app.handle(Msg::Size(95))?);
    assert_ne!(app.preview.id(), image_id);
    drop(app.handle(Msg::Save)?);
    assert_eq!(copy.presets[0].sight.alpha, 100);
    assert_eq!(app.c.presets[0].sight.alpha, 39);
    Ok(())
}

#[test]
#[ignore = "manual release benchmark, no desktop or network required"]
fn preview_benchmark() -> Result<()> {
    let mut app = App::new(Config::default(), String::new(), true);
    for (size, width) in [(32, 1), (256, 6)] {
        drop(app.handle(Msg::Size(size))?);
        drop(app.handle(Msg::Outline(width))?);
        for action in ["opacity", "size"] {
            let start = std::time::Instant::now();
            for step in 0..120 {
                let msg = match action {
                    "opacity" => Msg::Alpha(step % 100),
                    _ => Msg::Size(size - (step % 24)),
                };
                drop(app.handle(msg)?);
                std::hint::black_box(&app.preview);
            }
            println!(
                "{size}px / {width}px {action} per edit: {:?}",
                start.elapsed() / 120
            );
        }
    }
    Ok(())
}

#[test]
fn language_changes_apply_live_and_keep_custom_presets() -> Result<()> {
    use crate::i18n::{Language, rtl};
    let mut profile = Config::default();
    profile.save_as("蓝色 · أزرق")?;
    let mut app = App::new(profile, String::new(), true);
    for (lang, label) in Language::ALL.into_iter().zip([
        "Crosshair",
        "Fadenkreuz",
        "准星",
        "निशाना",
        "Mira",
        "Réticule",
        "علامة التصويب",
    ]) {
        drop(app.handle(Msg::Language(lang))?);
        assert_eq!(t().crosshair, label);
        assert_eq!(rtl(), lang == Language::Arabic);
        assert_eq!(app.c.language, lang);
        assert_eq!(app.c.presets[0].name, "蓝色 · أزرق");
    }
    Language::English.activate();
    Ok(())
}

#[derive(Debug, Clone)]
pub enum Msg {
    Snapshot(usize),
    Image(usize, window::Screenshot),
    Native(Event),
    Closed(window::Id),
    Unfocused(window::Id),
    Noop,
    Page(usize),
    Raid(crate::ui::raid::Action),
    Language(crate::i18n::Language),
    Zoom(u8),
    Shape(usize),
    Size(u16),
    Stroke(u16),
    Alpha(u16),
    Outline(u16),
    Color(String, bool),
    Picker(bool),
    Original(bool),
    Enabled(bool),
    AutoHide(bool),
    Notes(bool),
    Startup(bool),
    Name(String),
    Select(String),
    SaveAs,
    Save,
    Rename,
    Delete,
    ImportSvg,
    Import,
    Export,
    Gamma(u16),
    GammaInput(String),
    Night(crate::ui::night::Edit),
    Reset,
    Toggle,
    Capture(usize),
    Unbind(usize),
    AutoUpdate(bool),
    Check,
    PollUpdates,
    Checked(Result<Outcome, String>),
    InstallerEnded(String),
    Skip,
    Later,
    Download,
    Dismiss,
    Flush,
    SaveFailed(String),
}
pub enum UpdateStatus {
    Idle,
    Checking { manual: bool },
    Current,
    Available(Release),
    Pending(Arc<Installer>),
    Installing,
    Failed(String),
}

pub struct App {
    pub c: Config,
    pub status: Status,
    pub page: usize,
    pub raid: crate::ui::raid::State,
    pub message: String,
    pub name: String,
    pub capture: Option<usize>,
    pub startup: bool,
    pub color: String,
    pub border: String,
    pub gamma: String,
    pub night: crate::ui::night::Editor,
    pub zoom: u8,
    pub preview: image::Handle,
    pub backdrop: OnceCell<image::Handle>,
    pub shape: art::Shape,
    pub icons: Vec<image::Handle>,
    pub shapes: Vec<image::Handle>,
    pub logo: image::Handle,
    pub update_status: UpdateStatus,
    shown_release: Option<String>,
    window: Option<window::Id>,
    send: Option<runtime::Commands>,
    revisions: runtime::Revisions,
    revision: u64,
    saved: Arc<Mutex<u64>>,
    flush_at: Option<Instant>,
    pub demo: bool,
}
fn hex(s: &str) -> String {
    s.trim().trim_start_matches('#').to_uppercase()
}
pub const SCENE_SIZE: iced::Size<u32> = iced::Size::new(1280, 704);

pub fn background() -> Result<image::Handle> {
    Ok(art::handle(&art::bitmap(
        include_str!("../resources/preview.svg"),
        SCENE_SIZE.width,
        SCENE_SIZE.height,
        0,
    )?))
}
// Do not block runtime shutdown while the installer waits for the tray to exit.
async fn worker<T: Send + 'static>(job: impl FnOnce() -> T + Send + 'static) -> Result<T> {
    let (tx, rx) = iced::futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        let _ = tx.send(job());
    });
    rx.await.map_err(|_| anyhow::anyhow!(t().cancelled))
}

impl App {
    pub fn boot() -> (Self, Task<Msg>) {
        let demo = std::env::args().any(|a| a == "--preview");
        let path = Config::path();
        let first = !path.exists();
        let mut message = String::new();
        let mut c = if first || demo {
            Config::default()
        } else {
            Config::load(&path).unwrap_or_else(|e| {
                let backup = path.with_file_name(format!("config-invalid-{}.toml", config::now()));
                message = format!("{} · {e}", t().invalid_config);
                if let Err(e) = fs::copy(&path, backup) {
                    platform::alert(&e.to_string());
                    std::process::exit(1);
                }
                Config::default()
            })
        };
        if demo && let Ok(code) = std::env::var("RUSTBUDDY_PREVIEW_LANGUAGE") {
            c.language = serde_json::from_value(code.into()).unwrap_or_default();
        }
        c.language.activate();
        if !demo
            && (first || !message.is_empty())
            && let Err(e) = c.write(&path)
        {
            message = e.to_string();
        }
        let mut app = Self::new(c, message, demo);
        let show = if first
            || demo
            || !app.message.is_empty()
            || std::env::args().any(|a| a == "--settings")
        {
            app.open()
        } else {
            Task::none()
        };
        let check = if !demo && app.c.updates && update::due() {
            app.check(false)
        } else {
            Task::none()
        };
        let snapshot = if demo && std::env::args().any(|a| a == "--screenshots") {
            Self::snapshot(0)
        } else {
            Task::none()
        };
        (app, Task::batch([show, check, snapshot]))
    }
    fn new(c: Config, message: String, demo: bool) -> Self {
        let shape = art::Shape::parse(&c.current).expect("validated sight");
        let paths: [&str; crate::ui::PAGE_COUNT] = [
            "M12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.5 1.5m11 11L19 19M5 19l1.5-1.5m11-11L19 5M17 12a5 5 0 1 1-10 0 5 5 0 1 1 10 0",
            "M12 2v5m0 10v5M2 12h5m10 0h5 M20 12a8 8 0 1 1-16 0 8 8 0 1 1 16 0M12 11v2",
            "M4 2h16v20H4z M8 6h8M8 11h.2M12 11h.2M16 11h.2M8 15h.2M12 15h.2M16 15v3M8 18h.2M12 18h.2",
            "M4 5h16q2 0 2 2v10q0 2-2 2H4q-2 0-2-2V7q0-2 2-2M6 9h.2M10 9h.2M14 9h.2M18 9h.2M6 12h.2M10 12h.2M14 12h.2M18 12h.2M8 15h8",
            "M3 6h4m4 0h10M3 12h11m4 0h3M3 18h5m4 0h9M11 6a2 2 0 1 1-4 0 2 2 0 1 1 4 0M18 12a2 2 0 1 1-4 0 2 2 0 1 1 4 0M12 18a2 2 0 1 1-4 0 2 2 0 1 1 4 0",
        ];
        let icons=paths.iter().map(|p|art::handle(&art::bitmap(&format!("<svg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 24 24'><path d='{p}' stroke='#e2e4df' stroke-width='2' stroke-linecap='round' fill='none'/></svg>"),40,40,0).unwrap())).collect();
        let shapes = art::FORMS
            .iter()
            .map(|svg| art::handle(&art::bitmap(svg, 44, 44, 2).unwrap()))
            .collect();
        let mut app = Self {
            raid: crate::ui::raid::State::new(c.raid_mixing),
            night: crate::ui::night::Editor::new(&c),
            preview: shape
                .preview(&c.current)
                .expect("validated sight dimensions"),
            c,
            status: Status::default(),
            page: crate::ui::GAMMA_PAGE,
            message,
            name: String::new(),
            capture: None,
            startup: !demo && platform::autostart(),
            color: String::new(),
            border: String::new(),
            gamma: String::new(),
            zoom: 1,
            backdrop: OnceCell::new(),
            shape,
            icons,
            shapes,
            logo: image::Handle::from_rgba(
                32,
                32,
                include_bytes!("../resources/icons/window.rgba").to_vec(),
            ),
            update_status: UpdateStatus::Idle,
            shown_release: None,
            window: None,
            send: None,
            revisions: runtime::Revisions::default(),
            revision: 0,
            saved: Arc::default(),
            flush_at: None,
            demo,
        };
        app.fields();
        app
    }
    fn snapshot(page: usize) -> Task<Msg> {
        Task::perform(
            async move {
                tokio::time::sleep(std::time::Duration::from_millis(650)).await;
                page
            },
            Msg::Snapshot,
        )
    }
    fn fields(&mut self) {
        self.name = self
            .c
            .selected
            .map(|i| self.c.presets[i].name.clone())
            .unwrap_or_default();
        self.color = self.c.current.color.clone();
        self.border = self.c.current.border.clone();
        self.gamma = self.c.gamma.to_string();
    }
    fn open(&mut self) -> Task<Msg> {
        if let Some(id) = self.window {
            return Task::batch([window::minimize(id, false), window::gain_focus(id)]);
        }
        let (id, task) = window::open(window::Settings {
            size: iced::Size::new(1024., 710.),
            min_size: Some(iced::Size::new(960., 660.)),
            position: window::Position::Centered,
            icon: window::icon::from_rgba(
                include_bytes!("../resources/icons/window.rgba").to_vec(),
                32,
                32,
            )
            .ok(),
            ..Default::default()
        });
        self.window = Some(id);
        task.map(|_| Msg::Noop)
    }
    fn tell(&self, cmd: Command) {
        if let Some(tx) = &self.send {
            tx.send(cmd);
        }
    }
    pub fn subscription(&self) -> Subscription<Msg> {
        let mut closed = window::close_events().map(Msg::Closed);
        if self.capture.is_some() {
            closed = Subscription::batch([
                closed,
                iced::event::listen_with(|event, _, id| {
                    matches!(event, iced::Event::Window(window::Event::Unfocused))
                        .then_some(Msg::Unfocused(id))
                }),
            ]);
        }
        if self.page == crate::ui::RAID_PAGE {
            use crate::ui::raid::Action;
            use iced::keyboard::{Event as KeyEvent, Key as IcedKey, key::Named};
            closed = Subscription::batch([
                closed,
                iced::event::listen_with(|event, _, _| {
                    if let iced::Event::Keyboard(KeyEvent::KeyPressed {
                        key: IcedKey::Named(key),
                        modifiers,
                        ..
                    }) = event
                    {
                        match key {
                            Named::Tab => return Some(Msg::Raid(Action::Focus(modifiers.shift()))),
                            Named::Escape => return Some(Msg::Raid(Action::Escape)),
                            _ => {}
                        }
                    }
                    None
                }),
            ]);
        }
        if self.demo {
            return closed;
        }
        let interval = if matches!(self.update_status, UpdateStatus::Pending(_)) {
            30
        } else {
            3600
        };
        Subscription::batch([
            closed,
            Subscription::run(runtime::events).map(Msg::Native),
            iced::time::every(Duration::from_secs(interval)).map(|_| Msg::PollUpdates),
        ])
    }
    fn show_release_once(&mut self) -> Task<Msg> {
        if let UpdateStatus::Available(release) = &self.update_status
            && self.window.is_none()
            && self.shown_release.as_ref() != Some(&release.tag_name)
        {
            self.shown_release = Some(release.tag_name.clone());
            self.page = crate::ui::SETTINGS_PAGE;
            return self.open();
        }
        Task::none()
    }
    fn install_pending(&mut self) -> Result<Task<Msg>> {
        let UpdateStatus::Pending(msi) = &self.update_status else {
            return Ok(Task::none());
        };
        if !self.c.updates || msi.tag == self.c.skipped || !platform::installed() {
            self.update_status = UpdateStatus::Idle;
            return Ok(Task::none());
        }
        if self.status.running || platform::rust_running() {
            return Ok(Task::none());
        }
        let msi = Arc::clone(msi);
        if !self.persist() {
            return Ok(Task::none());
        }
        let mut child = match msi.launch() {
            Ok(child) => child,
            Err(error) => return self.handle(Msg::InstallerEnded(error.to_string())),
        };
        self.update_status = UpdateStatus::Installing;
        // The MSI requests a normal tray exit. We only see the result if it failed to do so.
        Ok(Task::perform(
            async move {
                worker(move || {
                    let result = child.wait();
                    drop(msi);
                    format!("msiexec: {result:?}")
                })
                .await
                .unwrap_or_else(|e| e.to_string())
            },
            Msg::InstallerEnded,
        ))
    }
    fn check(&mut self, manual: bool) -> Task<Msg> {
        if let UpdateStatus::Checking { manual: requested } = &mut self.update_status {
            *requested |= manual;
            return Task::none();
        }
        if matches!(
            self.update_status,
            UpdateStatus::Installing | UpdateStatus::Pending(_)
        ) {
            return Task::none();
        }
        self.update_status = UpdateStatus::Checking { manual };
        let automatic = self.c.updates && !self.demo;
        let skipped = self.c.skipped.clone();
        Task::perform(
            async move {
                let started = Instant::now();
                let result = worker(move || update::check(automatic, &skipped))
                    .await
                    .and_then(|r| r);
                // Keep the arrows visible even for an immediate response.
                if manual
                    && let Some(wait) = Duration::from_millis(450).checked_sub(started.elapsed())
                {
                    tokio::time::sleep(wait).await;
                }
                Msg::Checked(result.map_err(|e| e.to_string()))
            },
            |m| m,
        )
    }
    // Closing or upgrading must never let a slower, older save overwrite the latest profile.
    fn save_revision(saved: &Mutex<u64>, revision: u64, config: &Config) -> Result<()> {
        let mut last = saved.lock().unwrap_or_else(|e| e.into_inner());
        if *last < revision {
            config.write(&Config::path())?;
            *last = revision;
        }
        Ok(())
    }
    fn persist(&mut self) -> bool {
        self.flush_at = None;
        if !self.demo
            && let Err(e) = Self::save_revision(&self.saved, self.revision, &self.c)
        {
            config::log(&e.to_string());
            self.message = e.to_string();
            return false;
        }
        true
    }
    fn flush_after(delay: Duration) -> Task<Msg> {
        Task::perform(async move { tokio::time::sleep(delay).await }, |_| {
            Msg::Flush
        })
    }
    fn changed(&mut self) -> Task<Msg> {
        if !self.demo {
            self.tell(Command::Settings(Box::new(self.c.clone()), self.revisions));
        }
        self.schedule_save()
    }
    fn schedule_save(&mut self) -> Task<Msg> {
        if self.demo {
            return Task::none();
        }
        self.revision += 1;
        const DELAY: Duration = Duration::from_millis(300);
        if self.flush_at.replace(Instant::now() + DELAY).is_none() {
            Self::flush_after(DELAY)
        } else {
            Task::none()
        }
    }
    fn stop_capture(&mut self) {
        if self.capture.take().is_some() {
            self.tell(Command::Capture(false));
        }
    }
    pub fn update(&mut self, msg: Msg) -> Task<Msg> {
        match self.handle(msg) {
            Ok(t) => t,
            Err(e) => {
                self.message = e.to_string();
                Task::none()
            }
        }
    }
    fn handle(&mut self, msg: Msg) -> Result<Task<Msg>> {
        let none = Task::none();
        let before = self.c.current.clone();
        let native_selection = matches!(msg, Msg::Native(Event::Select(..)));
        let mut revisions = self.revisions;
        match &msg {
            Msg::Enabled(_) => revisions.enabled += 1,
            Msg::Night(_) | Msg::Gamma(_) | Msg::GammaInput(_) => revisions.night += 1,
            Msg::Select(_) | Msg::Save | Msg::SaveAs | Msg::Rename => revisions.sight += 1,
            _ => {}
        }
        match msg {
            Msg::Snapshot(page) => {
                return Ok(
                    window::screenshot(self.window.unwrap()).map(move |s| Msg::Image(page, s))
                );
            }
            Msg::Image(page, s) => {
                let mut p = resvg::tiny_skia::Pixmap::new(s.size.width, s.size.height).unwrap();
                p.data_mut().copy_from_slice(&s.rgba);
                p.save_png(format!("screen-{page}.png"))?;
                if page + 1 == crate::ui::PAGE_COUNT {
                    return Ok(iced::exit());
                }
                self.page = page + 1;
                let icons = if self.page == crate::ui::RAID_PAGE {
                    self.raid.open()
                } else {
                    Task::none()
                };
                return Ok(Task::batch([icons, Self::snapshot(page + 1)]));
            }
            Msg::Noop => return Ok(none),
            Msg::Unfocused(id) => {
                if self.window == Some(id) {
                    self.stop_capture();
                }
                return Ok(none);
            }
            Msg::Closed(id) => {
                if self.window == Some(id) {
                    if self.page == crate::ui::SETTINGS_PAGE
                        && let UpdateStatus::Available(release) = &self.update_status
                    {
                        self.shown_release = Some(release.tag_name.clone());
                    }
                    self.window = None;
                    self.backdrop.take();
                    self.stop_capture();
                    self.persist();
                }
                return Ok(if self.demo { iced::exit() } else { none });
            }
            Msg::Flush => {
                let Some(deadline) = self.flush_at else {
                    return Ok(none);
                };
                if let Some(wait) = deadline.checked_duration_since(Instant::now()) {
                    return Ok(Self::flush_after(wait));
                }
                self.flush_at = None;
                let (saved, revision, config) = (self.saved.clone(), self.revision, self.c.clone());
                return Ok(Task::perform(
                    async move {
                        tokio::task::spawn_blocking(move || {
                            Self::save_revision(&saved, revision, &config)
                        })
                        .await
                        .map_err(anyhow::Error::from)
                        .and_then(|r| r)
                    },
                    |result| match result {
                        Ok(()) => Msg::Noop,
                        Err(e) => Msg::SaveFailed(e.to_string()),
                    },
                ));
            }
            Msg::SaveFailed(error) => {
                config::log(&error);
                self.message = error;
                return Ok(none);
            }
            Msg::Dismiss => {
                self.message.clear();
                return Ok(none);
            }
            Msg::Language(lang) => {
                self.c.language = lang;
                lang.activate();
                self.message.clear();
                self.stop_capture();
            }
            Msg::Raid(action) => {
                let task = self.raid.update(action);
                if self.c.raid_mixing != self.raid.mixing() {
                    self.c.raid_mixing = self.raid.mixing();
                    return Ok(Task::batch([task, self.changed()]));
                }
                return Ok(task);
            }
            Msg::Page(p) => {
                self.page = p;
                self.stop_capture();
                if p == crate::ui::RAID_PAGE {
                    return Ok(self.raid.open());
                }
                return Ok(none);
            }
            Msg::Zoom(z) => {
                self.zoom = z;
                return Ok(none);
            }
            Msg::Native(ev) => match ev {
                Event::Ready(tx) => {
                    self.send = Some(tx);
                    self.tell(Command::Settings(Box::new(self.c.clone()), self.revisions));
                    return Ok(none);
                }
                Event::Open => return Ok(self.open()),
                Event::Exit => {
                    // This event is sent only after the worker has restored gamma
                    // and dropped the tray, hotkeys and overlay windows.
                    self.persist();
                    if self.window.is_none() {
                        // Without a window winit can sleep indefinitely on exit.
                        std::process::exit(0);
                    }
                    return Ok(iced::exit());
                }
                Event::Enabled(on, rev) => {
                    if rev != self.revisions.enabled {
                        return Ok(none);
                    }
                    self.c.enabled = on;
                    return Ok(self.schedule_save());
                }
                Event::Select(name, rev) => {
                    if rev != self.revisions.sight {
                        return Ok(none);
                    }
                    self.select_sight(&name);
                }
                Event::Night(index, rev) => {
                    if rev != self.revisions.night {
                        return Ok(none);
                    }
                    self.night
                        .update(&mut self.c, crate::ui::night::Edit::Select(index))?;
                    self.gamma = self.c.gamma.to_string();
                    return Ok(self.schedule_save());
                }
                Event::Startup(v) => {
                    self.startup = v;
                    return Ok(none);
                }
                Event::Update => {
                    self.stop_capture();
                    self.page = crate::ui::SETTINGS_PAGE;
                    return Ok(Task::batch([self.open(), self.check(true)]));
                }
                Event::Status(s) => {
                    let lost_focus = self.status.focus && !s.focus;
                    self.status = s;
                    if matches!(self.update_status, UpdateStatus::Pending(_))
                        && !self.status.running
                    {
                        return self.install_pending();
                    }
                    if lost_focus {
                        return Ok(self.show_release_once());
                    }
                    return Ok(none);
                }
                Event::Warning(e) => {
                    self.message = e;
                    return Ok(none);
                }
                Event::Captured(k) => {
                    let Some(i) = self.capture.take() else {
                        return Ok(none);
                    };
                    if k.code == 27 {
                        return Ok(none);
                    }
                    ensure!(
                        !self
                            .c
                            .bindings()
                            .enumerate()
                            .any(|(j, x)| i != j && *x == k),
                        t().taken
                    );
                    self.c.bind(i, k);
                    self.message.clear();
                }
            },
            Msg::Capture(i) => {
                if self.capture == Some(i) {
                    self.stop_capture();
                } else {
                    self.capture = Some(i);
                    self.tell(Command::Capture(true));
                }
                return Ok(none);
            }
            Msg::Unbind(i) => {
                self.stop_capture();
                self.c.bind(i, Key::default())
            }
            Msg::Name(n) => {
                self.name = n;
                return Ok(none);
            }
            Msg::Select(name) => self.select_sight(&name),
            Msg::Save => self.c.save()?,
            Msg::SaveAs => {
                self.c.save_as(&self.name)?;
                self.fields();
            }
            Msg::Rename => {
                self.c.rename(&self.name)?;
                self.fields();
            }
            Msg::Delete => {
                if let Some(i) = self.c.selected
                    && rfd::MessageDialog::new()
                        .set_title(t().delete_preset)
                        .set_description(t().confirm_delete.replace("{}", &self.c.presets[i].name))
                        .set_buttons(rfd::MessageButtons::YesNo)
                        .show()
                        == rfd::MessageDialogResult::Yes
                {
                    Arc::make_mut(&mut self.c.presets).remove(i);
                    revisions.sight += 1;
                    self.c.selected = None;
                    self.fields();
                }
            }
            Msg::ImportSvg => {
                if let Some(p) = rfd::FileDialog::new()
                    .add_filter("SVG", &["svg"])
                    .pick_file()
                {
                    ensure!(fs::metadata(&p)?.len() <= 128 * 1024, t().svg_size);
                    let data = fs::read_to_string(&p)?;
                    art::validate(&data)?;
                    self.c.current.svg = Some(data.into());
                    self.c.current.stroke = 100;
                    self.c.current.original = true;
                }
            }
            Msg::Import => {
                if let Some(p) = rfd::FileDialog::new()
                    .add_filter("RustBuddy", &["toml"])
                    .pick_file()
                {
                    let new = Config::load(&p)?;
                    if rfd::MessageDialog::new()
                        .set_title(t().import_title)
                        .set_description(t().confirm_import)
                        .set_buttons(rfd::MessageButtons::YesNo)
                        .show()
                        == rfd::MessageDialogResult::Yes
                    {
                        self.c = new;
                        revisions.enabled += 1;
                        revisions.sight += 1;
                        revisions.night += 1;
                        self.raid = crate::ui::raid::State::new(self.c.raid_mixing);
                        self.night = crate::ui::night::Editor::new(&self.c);
                        self.c.language.activate();
                        self.fields();
                        self.message = t().imported.into();
                    }
                }
            }
            Msg::Export => {
                if let Some(p) = rfd::FileDialog::new()
                    .set_file_name("rustbuddy.toml")
                    .add_filter("RustBuddy", &["toml"])
                    .save_file()
                {
                    self.c.write(&p)?;
                    self.message = t().exported.into();
                }
                return Ok(none);
            }
            Msg::Shape(i) => {
                self.c.current.shape = i;
                self.c.current.svg = None;
                self.c.current.original = false;
            }
            Msg::Size(v) => self.c.current.size = v,
            Msg::Stroke(v) => self.c.current.stroke = v,
            Msg::Alpha(v) => {
                self.c.current.alpha = v as u8;
                self.revisions.sight += 1;
                return Ok(self.changed());
            }
            Msg::Outline(v) => self.c.current.outline = v,
            Msg::Color(s, b) => {
                let s = hex(&s);
                if b {
                    self.border = s.clone()
                } else {
                    self.color = s.clone()
                }
                if art::rgb(&s).is_err() {
                    return Ok(none);
                }
                if b {
                    self.c.current.border = s
                } else {
                    self.c.current.color = s;
                    self.c.current.original = false
                }
            }
            Msg::Picker(b) => {
                if let Some(s) = platform::color(if b {
                    &self.c.current.border
                } else {
                    &self.c.current.color
                }) {
                    return self.handle(Msg::Color(s, b));
                }
                return Ok(none);
            }
            Msg::Original(v) => self.c.current.original = v,
            Msg::Enabled(v) => self.c.enabled = v,
            Msg::AutoHide(v) => self.c.auto_hide = v,
            Msg::Notes(v) => self.c.notifications = v,
            Msg::Startup(v) => {
                if !self.demo {
                    platform::set_autostart(v)?;
                }
                self.startup = v;
                return Ok(none);
            }
            Msg::Night(edit) => {
                if !self.night.update(&mut self.c, edit)? {
                    return Ok(none);
                }
                self.gamma = self.c.gamma.to_string();
            }
            Msg::Gamma(v) => {
                self.c.gamma = v;
                self.gamma = v.to_string()
            }
            Msg::GammaInput(v) => {
                self.gamma = v;
                let Ok(g) = self.gamma.parse() else {
                    return Ok(none);
                };
                if !(100..=250).contains(&g) {
                    return Ok(none);
                }
                self.c.gamma = g;
            }
            Msg::Reset => {
                self.tell(Command::Reset);
                return Ok(none);
            }
            Msg::Toggle => {
                self.tell(Command::ToggleGamma);
                return Ok(none);
            }
            Msg::AutoUpdate(v) => {
                self.c.updates = v;
                if !v && matches!(self.update_status, UpdateStatus::Pending(_)) {
                    self.update_status = UpdateStatus::Idle;
                }
            }
            Msg::Check => return Ok(self.check(true)),
            Msg::PollUpdates => {
                if matches!(self.update_status, UpdateStatus::Pending(_)) {
                    return self.install_pending();
                }
                if self.c.updates && update::due() {
                    return Ok(self.check(false));
                }
                return Ok(none);
            }
            Msg::InstallerEnded(error) => {
                config::log(&error);
                self.update_status = UpdateStatus::Failed(error);
                return Ok(none);
            }
            Msg::Checked(r) => {
                let UpdateStatus::Checking { manual } = self.update_status else {
                    return Ok(none);
                };
                self.update_status = UpdateStatus::Idle;
                if !manual && !self.c.updates {
                    return Ok(none);
                }
                match r {
                    Ok(Outcome::Ready(msi)) => {
                        self.update_status = UpdateStatus::Pending(msi);
                        return self.install_pending();
                    }
                    Ok(Outcome::Available(info)) if manual || info.tag_name != self.c.skipped => {
                        self.update_status = UpdateStatus::Available(info);
                        if !manual && !self.status.focus {
                            return Ok(self.show_release_once());
                        }
                    }
                    Ok(Outcome::Current) => self.update_status = UpdateStatus::Current,
                    Err(e) => {
                        if !self.demo {
                            config::log(&format!("Update: {e}"));
                        }
                        self.update_status = UpdateStatus::Failed(e);
                    }
                    _ => return Ok(none),
                }
                return Ok(none);
            }
            Msg::Download => {
                if let UpdateStatus::Available(r) = &self.update_status {
                    update::open(&r.tag_name);
                    self.update_status = UpdateStatus::Idle;
                }
                return Ok(none);
            }
            Msg::Later => {
                if matches!(self.update_status, UpdateStatus::Available(_)) {
                    self.update_status = UpdateStatus::Idle;
                }
                return Ok(none);
            }
            Msg::Skip => {
                if let UpdateStatus::Available(r) = &self.update_status {
                    self.c.skipped.clone_from(&r.tag_name);
                    self.update_status = UpdateStatus::Idle;
                }
            }
        }
        if before != self.c.current {
            revisions.sight = self.revisions.sight + 1;
            let current = &self.c.current;
            let reparse = before.stroke != current.stroke || before.source() != current.source();
            let update = (|| -> Result<()> {
                if reparse {
                    let shape = art::Shape::parse(current)?;
                    self.preview = shape.preview(current)?;
                    self.shape = shape;
                } else {
                    self.preview = self.shape.preview(current)?;
                }
                Ok(())
            })();
            if let Err(e) = update {
                self.c.current = before;
                return Err(e);
            }
        }
        if native_selection {
            return Ok(self.schedule_save());
        }
        self.revisions = revisions;
        Ok(self.changed())
    }
    fn select_sight(&mut self, name: &str) {
        if let Some(i) = self.c.presets.iter().position(|p| p.name == name) {
            self.c.choose(i);
            self.fields();
        }
    }
}

#[test]
fn closing_release_prompt_suppresses_reopening_until_next_version() -> Result<()> {
    let mut app = App::new(Config::default(), String::new(), true);
    let mut release: Release =
        serde_json::from_str(r#"{"tag_name":"v2.0.0","draft":false,"prerelease":false}"#)?;
    for version in ["v2.0.0", "v2.1.0"] {
        release.tag_name = version.into();
        app.update_status = UpdateStatus::Available(release.clone());
        for first in [true, false] {
            for focus in [true, false] {
                drop(app.handle(Msg::Native(Event::Status(Status {
                    focus,
                    running: true,
                    ..Default::default()
                })))?);
            }
            assert_eq!(app.window.is_some(), first);
            if let Some(id) = app.window {
                drop(app.handle(Msg::Closed(id))?);
            }
        }
        assert!(matches!(app.update_status, UpdateStatus::Available(_)));
    }
    Ok(())
}

#[test]
fn checking_again_preserves_the_pending_installer() -> Result<()> {
    let mut app = App::new(Config::default(), String::new(), true);
    app.status.running = true;
    let installer = Arc::new(Installer::fixture()?);
    app.update_status = UpdateStatus::Pending(installer.clone());
    for msg in [
        Msg::Check,
        Msg::Native(Event::Update),
        Msg::Checked(Err("offline".into())),
    ] {
        drop(app.handle(msg)?);
        assert!(
            matches!(&app.update_status, UpdateStatus::Pending(msi) if Arc::ptr_eq(msi, &installer))
        );
    }
    drop(app.handle(Msg::AutoUpdate(false))?);
    assert!(matches!(app.update_status, UpdateStatus::Idle));
    Ok(())
}

#[test]
fn losing_focus_cancels_key_capture() -> Result<()> {
    let mut app = App::new(Config::default(), String::new(), true);
    let (send, rx) = runtime::Commands::test_channel();
    app.send = Some(send);
    let id = window::Id::unique();
    app.window = Some(id);
    let old = app.c.keys;
    drop(app.handle(Msg::Capture(2))?);
    assert!(matches!(rx.try_recv()?, Command::Capture(true)));
    drop(app.handle(Msg::Unfocused(id))?);
    assert!(matches!(rx.try_recv()?, Command::Capture(false)));
    drop(app.handle(Msg::Native(Event::Captured(Key::default())))?);
    assert!(app.capture.is_none());
    assert_eq!(app.c.keys, old);
    Ok(())
}
