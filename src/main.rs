#![windows_subsystem = "windows"]
mod app;
mod art;
mod config;
mod gamma;
mod hud;
mod i18n;
mod installation;
mod night;
mod platform;
mod raid;
mod runtime;
mod ui;
mod update;
use app::App;

// Iced only needs timers and short message tasks. Rendering, the Win32
// message pump and blocking file operations run on separate threads.
struct Executor(tokio::runtime::Runtime);
impl iced::Executor for Executor {
    fn new() -> std::io::Result<Self> {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_time()
            .build()
            .map(Self)
    }
    fn spawn(&self, future: impl Future<Output = ()> + Send + 'static) {
        drop(self.0.spawn(future));
    }
    fn block_on<T>(&self, future: impl Future<Output = T>) -> T {
        self.0.block_on(future)
    }
    fn enter<R>(&self, f: impl FnOnce() -> R) -> R {
        let _guard = self.0.enter();
        f()
    }
}
fn start() -> anyhow::Result<()> {
    if std::env::args().any(|a| a == "--smoke-test") {
        let c = config::Config::default();
        c.validate()?;
        art::render(&c.current)?;
        app::background()?;
        let plan = raid::Request {
            goals: vec![raid::Goal::full(23), raid::Goal::full(1)],
            allowed: 1,
            ..Default::default()
        };
        let report = plan.solve(&std::sync::atomic::AtomicBool::new(false));
        anyhow::ensure!(report.plans[0].bill.need[raid::catalog::ROCKET] == 7);
        anyhow::ensure!(
            resvg::tiny_skia::Pixmap::decode_png(include_bytes!(
                "../resources/raid/buildings.png"
            ))?
            .width()
                == 448
        );
        for src in art::FORMS {
            art::validate(src)?;
        }
        return Ok(());
    }
    let demo = std::env::args().any(|a| a == "--preview");
    if !demo {
        if !platform::single()? {
            return Ok(());
        }
        std::fs::create_dir_all(config::root())?;
        std::panic::set_hook(Box::new(|p| config::log(&p.to_string())));
    }
    unsafe {
        windows_sys::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(
            windows_sys::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        );
    }
    iced::daemon(App::boot, App::update, App::view)
        .executor::<Executor>()
        .title("RustBuddy")
        .subscription(App::subscription)
        .theme(|_: &App, _| ui::theme())
        .default_font(iced::Font::with_name("Segoe UI"))
        .run()
        .map_err(|e| anyhow::anyhow!("{e}"))
}
fn main() {
    if let Err(e) = start() {
        if !std::env::args().any(|a| a == "--smoke-test") {
            platform::alert(&e.to_string());
        }
        std::process::exit(1)
    }
}
