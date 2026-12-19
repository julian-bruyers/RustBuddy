//! Offscreen recorder for scripts/render-showcase.py, excluded from the shipped app.
use super::{App, Config, Event, Key, Msg};
use crate::ui;
use anyhow::Result;
use iced::{Font, Pixels, Renderer, mouse, window};
use iced_runtime::{
    UserInterface,
    core::{
        clipboard,
        renderer::{self, Headless},
    },
};
use resvg::tiny_skia::{IntSize, Pixmap};
use std::{env, fs, path::PathBuf};

#[test]
#[ignore = "offscreen scrolling benchmark, use --release"]
fn raid_scroll_benchmark() {
    // A previous screenshot test may have left controls mirrored in Arabic.
    crate::i18n::Language::English.activate();
    use iced_tiny_skia::{
        Layer,
        graphics::{Viewport, damage},
    };
    use std::time::Instant;
    let mut app = App::new(Config::default(), String::new(), true);
    app.page = ui::RAID_PAGE;
    let mut renderer = Renderer::new(Font::with_name("Segoe UI"), Pixels(16.0));
    let theme = ui::theme();
    let style = renderer::Style {
        text_color: theme.palette().text,
    };
    let id = window::Id::unique();
    let (w, h) = (1536, 1065);
    let viewport = Viewport::with_physical_size((w, h).into(), 1.5);
    let mut mask = resvg::tiny_skia::Mask::new(w, h).unwrap();
    let mut pixels = Pixmap::new(w, h).unwrap();
    let all = iced::Rectangle::with_size(viewport.logical_size());
    for case in ["empty", "search", "inventory", "compare", "full"] {
        let start = Instant::now();
        app.raid.preview(case);
        let solve = start.elapsed();
        for icons in [true, false] {
            let restore = (!icons).then(|| app.raid.hide_test_icons());
            let mut previous = Vec::new();
            let mut cache = Default::default();
            let mut times = Vec::new();
            let mut repaints = 0;
            for frame in 0..26 {
                let start = Instant::now();
                let mut view = UserInterface::build(
                    app.view(id),
                    viewport.logical_size(),
                    cache,
                    &mut renderer,
                );
                let layout = start.elapsed();
                let position = iced::Point::new(360., if case == "search" { 300. } else { 490. });
                let cursor = mouse::Cursor::Available(position);
                view.update(
                    &[
                        iced::Event::Mouse(mouse::Event::WheelScrolled {
                            delta: mouse::ScrollDelta::Pixels {
                                x: 0.,
                                y: if frame % 10 < 5 { -38. } else { 38. },
                            },
                        }),
                        iced::Event::Window(window::Event::RedrawRequested(
                            iced::time::Instant::now(),
                        )),
                    ],
                    cursor,
                    &mut renderer,
                    &mut clipboard::Null,
                    &mut Vec::new(),
                );
                view.draw(&mut renderer, &theme, &style, cursor);
                let regions = damage::group(
                    damage::diff(
                        &previous,
                        renderer.layers(),
                        |l: &Layer| vec![l.bounds],
                        Layer::damage,
                    ),
                    all,
                );
                previous = renderer.layers().to_vec();
                let paint = Instant::now();
                renderer.draw(
                    &mut pixels.as_mut(),
                    &mut mask,
                    &viewport,
                    &regions,
                    theme.palette().background,
                );
                if frame >= 4 {
                    if !regions.is_empty() {
                        repaints += 1;
                    }
                    times.push((start.elapsed(), layout, paint.elapsed()));
                }
                cache = view.into_cache();
            }
            if case != "empty" {
                assert!(repaints >= 12, "{case} did not scroll");
            }
            if let Some(action) = restore {
                drop(app.raid.update(action));
            }
            times.sort();
            let (total, layout, paint) = times[times.len() / 2];
            println!(
                "{case} icons={icons} init {solve:?} median {total:?} layout {layout:?} paint {paint:?} p95 {:?}",
                times[times.len() - 2].0
            );
        }
    }
}

#[test]
#[ignore = "pixel comparison at several display scales, use --release"]
fn preset_tabs_repaint() -> Result<()> {
    crate::i18n::Language::English.activate();
    use iced_tiny_skia::{
        Layer,
        graphics::{Viewport, damage},
    };
    let mut app = App::new(Config::default(), String::new(), true);
    let mut renderer = Renderer::new(Font::with_name("Segoe UI"), Pixels(16.0));
    let theme = ui::theme();
    let style = renderer::Style {
        text_color: theme.palette().text,
    };
    let id = window::Id::unique();
    for (width, height, scale) in [
        (840, 570, 1.),
        (1024, 710, 1.),
        (1024, 710, 1.25),
        (1024, 710, 1.5),
        (1024, 710, 2.),
    ] {
        let mut previous = Vec::new();
        let mut cache = Default::default();
        let w = (width as f32 * scale) as u32;
        let h = (height as f32 * scale) as u32;
        let mut mask = resvg::tiny_skia::Mask::new(w, h).unwrap();
        let mut pixels = Pixmap::new(w, h).unwrap();
        let viewport = Viewport::with_physical_size((w, h).into(), scale);
        let all = iced::Rectangle::with_size(viewport.logical_size());
        let pages = [
            ui::GAMMA_PAGE,
            ui::RAID_PAGE,
            ui::HOTKEYS_PAGE,
            ui::SETTINGS_PAGE,
        ];
        for (i, page) in pages
            .into_iter()
            .flat_map(|p| [ui::CROSSHAIR_PAGE, p])
            .enumerate()
        {
            drop(app.handle(Msg::Page(page))?);
            let mut view =
                UserInterface::build(app.view(id), viewport.logical_size(), cache, &mut renderer);
            let cursor = mouse::Cursor::Unavailable;
            view.update(
                &[iced::Event::Window(window::Event::RedrawRequested(
                    iced::time::Instant::now(),
                ))],
                cursor,
                &mut renderer,
                &mut clipboard::Null,
                &mut Vec::new(),
            );
            view.draw(&mut renderer, &theme, &style, cursor);
            let regions = damage::group(
                damage::diff(
                    &previous,
                    renderer.layers(),
                    |l: &Layer| vec![l.bounds],
                    Layer::damage,
                ),
                all,
            );
            previous = renderer.layers().to_vec();
            if i == 0 {
                let buttons: Vec<_> = previous
                    .iter()
                    .flat_map(|l| &l.quads)
                    .map(|(quad, _)| quad.bounds)
                    .filter(|b| {
                        b.x > width as f32 - 360. && b.y > 130. && b.y < 170. && b.height < 40.
                    })
                    .collect();
                assert_eq!(buttons.len(), 4);
                assert!(buttons.iter().all(|b| b.size() == buttons[0].size()));
            }
            renderer.draw(
                &mut pixels.as_mut(),
                &mut mask,
                &viewport,
                &regions,
                theme.palette().background,
            );
            let mut clean = Pixmap::new(w, h).unwrap();
            if page == ui::CROSSHAIR_PAGE {
                // Force a partial repaint inside the cached preview after a tab change.
                let area = iced::Rectangle {
                    x: 275.,
                    y: 280.,
                    width: 120.,
                    height: 85.,
                };
                let left = (area.x * scale) as usize;
                let top = (area.y * scale) as usize;
                for row in pixels
                    .pixels_mut()
                    .chunks_exact_mut(w as usize)
                    .skip(top)
                    .take(70)
                {
                    row[left..left + 100]
                        .fill(resvg::tiny_skia::ColorU8::from_rgba(0, 0, 0, 0).premultiply());
                }
                renderer.draw(
                    &mut pixels.as_mut(),
                    &mut mask,
                    &viewport,
                    &[area],
                    theme.palette().background,
                );
            }
            renderer.draw(
                &mut clean.as_mut(),
                &mut mask,
                &viewport,
                &[all],
                theme.palette().background,
            );
            let mismatch = pixels
                .pixels()
                .iter()
                .zip(clean.pixels())
                .enumerate()
                .filter(|(k, (a, b))| {
                    let x = (*k as u32 % w) as f32 / scale;
                    let y = (*k as u32 / w) as f32 / scale;
                    x > 200.
                        && x < width as f32 - 40.
                        && y > 130.
                        && y < height as f32 - 40.
                        && a != b
                })
                .count();
            assert_eq!(
                mismatch, 0,
                "Different content pixels on tab {page} at {width} × {height}, scale {scale}"
            );
            cache = view.into_cache();
        }
    }
    Ok(())
}

#[test]
#[ignore = "offscreen pixel comparison across update states and tabs"]
fn update_feedback_repaint() -> Result<()> {
    use super::UpdateStatus;
    use iced_tiny_skia::{
        Layer,
        graphics::{Viewport, damage},
    };
    use std::time::Duration;

    let config = Config {
        language: crate::i18n::Language::German,
        ..Default::default()
    };
    config.language.activate();
    let mut app = App::new(config, String::new(), true);
    let mut renderer = Renderer::new(Font::with_name("Segoe UI"), Pixels(16.0));
    let theme = ui::theme();
    let style = renderer::Style {
        text_color: theme.palette().text,
    };
    let id = window::Id::unique();
    let start = iced::time::Instant::now();
    for scale in [1., 1.25, 1.5] {
        let w = (840. * scale) as u32;
        let h = (570. * scale) as u32;
        let viewport = Viewport::with_physical_size((w, h).into(), scale);
        let all = iced::Rectangle::with_size(viewport.logical_size());
        let mut pixels = Pixmap::new(w, h).unwrap();
        let mut mask = resvg::tiny_skia::Mask::new(w, h).unwrap();
        let mut previous = Vec::new();
        let mut cache = Default::default();
        let mut render = |app: &App, ms| {
            let mut view = UserInterface::build(
                app.view(id),
                viewport.logical_size(),
                std::mem::take(&mut cache),
                &mut renderer,
            );
            let cursor = mouse::Cursor::Unavailable;
            view.update(
                &[iced::Event::Window(window::Event::RedrawRequested(
                    start + Duration::from_millis(ms),
                ))],
                cursor,
                &mut renderer,
                &mut clipboard::Null,
                &mut Vec::new(),
            );
            view.draw(&mut renderer, &theme, &style, cursor);
            let regions = damage::group(
                damage::diff(
                    &previous,
                    renderer.layers(),
                    |l: &Layer| vec![l.bounds],
                    Layer::damage,
                ),
                all,
            );
            previous = renderer.layers().to_vec();
            renderer.draw(
                &mut pixels.as_mut(),
                &mut mask,
                &viewport,
                &regions,
                theme.palette().background,
            );
            cache = view.into_cache();
            pixels.clone()
        };
        for page in (0..ui::PAGE_COUNT).filter(|&page| page != ui::SETTINGS_PAGE) {
            app.update_status = UpdateStatus::Idle;
            app.page = page;
            let clean = render(&app, 0);
            app.page = ui::SETTINGS_PAGE;
            let idle = render(&app, 1);
            app.update_status = UpdateStatus::Checking { manual: true };
            let first = render(&app, 10);
            let next = render(&app, 125);
            assert!(first.data() != next.data(), "arrows must rotate");
            app.update_status = UpdateStatus::Current;
            let done = render(&app, 500);
            assert!(idle.data() != done.data());
            app.update_status = UpdateStatus::Failed("Offline".into());
            let failed = render(&app, 600);
            app.update_status = UpdateStatus::Available(serde_json::from_str(
                r#"{"tag_name":"v2.0.0","draft":false,"prerelease":false,"body":"Release notes"}"#,
            )?);
            let available = render(&app, 700);
            // Everything above the check button must remain stationary.
            let top = (374. * scale) as usize * w as usize * 4;
            for frame in [first, next, done, failed, available] {
                assert!(
                    idle.data()[..top] == frame.data()[..top],
                    "settings moved at {scale}×"
                );
            }
            app.page = page;
            let after = render(&app, 800);
            assert!(
                clean.data() == after.data(),
                "update leaked onto tab {page} at {scale}×"
            );
        }
    }
    crate::i18n::Language::English.activate();
    Ok(())
}

#[test]
fn navigation_selects_once_on_press_even_when_released_elsewhere() {
    let app = App::new(Config::default(), String::new(), true);
    let mut renderer = Renderer::new(Font::with_name("Segoe UI"), Pixels(16.0));
    let mut view = UserInterface::build(
        app.navigation(),
        (148, 500).into(),
        Default::default(),
        &mut renderer,
    );
    let mut messages = Vec::new();
    for (page, x, y) in [
        (ui::GAMMA_PAGE, 70., 21.),
        (ui::CROSSHAIR_PAGE, 2., 70.),
        (ui::RAID_PAGE, 60., 119.),
        (ui::HOTKEYS_PAGE, 27., 430.),
        (ui::SETTINGS_PAGE, 145., 479.),
    ] {
        let pos = iced::Point::new(x, y);
        let away = iced::Point::new(220., 24.);
        let mut send = |event, p| {
            view.update(
                &[iced::Event::Mouse(event)],
                mouse::Cursor::Available(p),
                &mut renderer,
                &mut clipboard::Null,
                &mut messages,
            );
            std::mem::take(&mut messages)
        };
        assert!(send(mouse::Event::ButtonPressed(mouse::Button::Right), pos).is_empty());
        let pressed = send(mouse::Event::ButtonPressed(mouse::Button::Left), pos);
        assert!(matches!(pressed.as_slice(), [Msg::Page(i)] if *i == page));
        let release = if page % 2 == 0 { pos } else { away };
        assert!(send(mouse::Event::CursorMoved { position: release }, release).is_empty());
        assert!(send(mouse::Event::ButtonReleased(mouse::Button::Left), release).is_empty());
    }
}

#[test]
#[ignore = "manual release benchmark without a desktop"]
fn tab_benchmark() -> Result<()> {
    use iced_tiny_skia::{
        Layer,
        graphics::{Viewport, damage},
    };
    use std::time::Instant;
    let mut app = App::new(Config::default(), String::new(), true);
    let mut renderer = Renderer::new(Font::with_name("Segoe UI"), Pixels(16.0));
    let theme = ui::theme();
    let style = renderer::Style {
        text_color: theme.palette().text,
    };
    let id = window::Id::unique();
    let mut cache = Default::default();
    let mut previous = Vec::new();
    for scale in [1., 1.5, 2.] {
        let w = (1024. * scale) as u32;
        let h = (710. * scale) as u32;
        let viewport = Viewport::with_physical_size((w, h).into(), scale);
        let mut pixels = Pixmap::new(w, h).unwrap();
        let mut mask = resvg::tiny_skia::Mask::new(w, h).unwrap();
        let mut times = vec![Vec::new(); ui::PAGE_COUNT];
        for i in 0..11 * ui::PAGE_COUNT {
            let page = i % ui::PAGE_COUNT;
            let start = Instant::now();
            drop(app.handle(Msg::Page(page))?);
            let mut view =
                UserInterface::build(app.view(id), viewport.logical_size(), cache, &mut renderer);
            let cursor = mouse::Cursor::Unavailable;
            view.update(
                &[iced::Event::Window(window::Event::RedrawRequested(
                    Instant::now(),
                ))],
                cursor,
                &mut renderer,
                &mut clipboard::Null,
                &mut Vec::new(),
            );
            view.draw(&mut renderer, &theme, &style, cursor);
            // Mirror the software compositor's damage calculation on a reused surface.
            let regions = damage::group(
                damage::diff(
                    &previous,
                    renderer.layers(),
                    |l: &Layer| vec![l.bounds],
                    Layer::damage,
                ),
                iced::Rectangle::with_size(viewport.logical_size()),
            );
            previous = renderer.layers().to_vec();
            let layout = start.elapsed();
            renderer.draw(
                &mut pixels.as_mut(),
                &mut mask,
                &viewport,
                &regions,
                theme.palette().background,
            );
            cache = view.into_cache();
            if i >= ui::PAGE_COUNT {
                times[page].push((start.elapsed(), layout));
            }
        }
        for (page, mut samples) in times.into_iter().enumerate() {
            samples.sort();
            println!(
                "{scale}x page {page}: median {:?} (layout {:?}), max {:?}",
                samples[5].0, samples[5].1, samples[9].0
            );
        }
    }
    Ok(())
}

#[test]
fn worker_actions_survive_interleaved_settings() -> Result<()> {
    use crate::runtime::{self, Command};
    let mut worker = Config {
        enabled: true,
        ..Default::default()
    };
    worker.save_as("First")?;
    worker.current.size = 50;
    worker.save_as("Second")?;
    let mut app = App::new(worker.clone(), String::new(), true);
    app.demo = false;
    let (send, rx) = runtime::Commands::test_channel();
    app.send = Some(send);
    worker.enabled = false;
    worker.choose(0);
    worker.cycle_night(false);
    let preview = app.preview.id();
    drop(app.handle(Msg::Native(Event::Enabled(false, 0)))?);
    drop(app.handle(Msg::Native(Event::Select("First".into(), 0)))?);
    assert_ne!(preview, app.preview.id());
    assert!(rx.try_recv().is_err());
    drop(app.handle(Msg::Notes(false))?);
    drop(app.handle(Msg::Native(Event::Night(worker.night.selected, 0)))?);
    let Command::Settings(mut next, rev) = rx.try_recv()? else {
        panic!()
    };
    runtime::Revisions::default().merge(&worker, &mut next, rev);
    assert!(!next.notifications && !next.enabled);
    assert_eq!(next.profile(), app.c.profile());
    assert_eq!(next.selected, app.c.selected);
    assert!(rx.try_recv().is_err());
    drop(app.handle(Msg::Gamma(173))?);
    drop(app.handle(Msg::Native(Event::Night(0, 0)))?);
    assert_eq!(app.c.gamma, 173);
    Ok(())
}

#[test]
fn night_editor_maintains_independent_draft_and_hotkey_selection() -> Result<()> {
    use crate::ui::night::Edit;
    let mut app = App::new(Config::default(), String::new(), true);
    for edit in [
        Edit::Select(2),
        Edit::Channel(2),
        Edit::Move(4, 58),
        Edit::Name("Night test".into()),
        Edit::Save(true),
    ] {
        drop(app.handle(Msg::Night(edit))?);
    }
    let saved = app.c.profile();
    assert_eq!(saved.knots(2)[4], 58);
    assert_ne!(saved.knots(1)[4], 58);
    drop(app.handle(Msg::Night(Edit::Clear))?);
    assert_ne!(saved, app.c.profile());
    drop(app.handle(Msg::Native(Event::Night(0, app.revisions.night)))?);
    assert_eq!(app.gamma, "140");
    drop(app.handle(Msg::Native(Event::Night(
        crate::night::BUILTINS,
        app.revisions.night,
    )))?);
    assert_eq!(saved, app.c.profile());
    assert_eq!(app.gamma, saved.gamma.to_string());
    Ok(())
}

#[test]
#[ignore = "render the crosshair at multiple window sizes"]
fn crosshair_preview() -> Result<()> {
    use iced_tiny_skia::graphics::Image;
    let mut app = App::new(Config::default(), String::new(), true);
    app.page = ui::CROSSHAIR_PAGE;
    let mut renderer = Renderer::new(Font::with_name("Segoe UI"), Pixels(16.));
    let theme = ui::theme();
    let style = renderer::Style {
        text_color: theme.palette().text,
    };
    let mut previous = iced::Size::ZERO;
    for size in [(960, 660), (1024, 710), (1920, 1008)] {
        let mut view = UserInterface::build(
            app.view(window::Id::unique()),
            size.into(),
            Default::default(),
            &mut renderer,
        );
        let cursor = mouse::Cursor::Unavailable;
        view.update(
            &[iced::Event::Window(window::Event::RedrawRequested(
                iced::time::Instant::now(),
            ))],
            cursor,
            &mut renderer,
            &mut clipboard::Null,
            &mut Vec::new(),
        );
        view.draw(&mut renderer, &theme, &style, cursor);
        let backdrop = app.backdrop.get().unwrap().id();
        let (scene, crop) = renderer
            .layers()
            .iter()
            .find_map(|layer| {
                layer.images.iter().find_map(|img| match img {
                    Image::Raster { image, bounds, .. } if image.handle.id() == backdrop => {
                        Some((*bounds, layer.bounds))
                    }
                    _ => None,
                })
            })
            .expect("visible backdrop");
        assert!((scene.width - super::SCENE_SIZE.width as f32).abs() < 0.01);
        assert!((scene.height - super::SCENE_SIZE.height as f32).abs() < 0.01);
        assert!(scene.center().distance(crop.center()) < 1.);
        assert!(crop.width > previous.width && crop.height > previous.height);
        previous = crop.size();
        let rgba = renderer.screenshot(size.into(), 1., theme.palette().background);
        Pixmap::from_vec(rgba, IntSize::from_wh(size.0, size.1).unwrap())
            .unwrap()
            .save_png(format!("target/crosshair-{}.png", size.0))?;
    }
    Ok(())
}

#[test]
#[ignore = "render the night editor without opening any windows or changing gamma"]
fn night_preview() -> Result<()> {
    use crate::{i18n::Language, ui::night::Edit};
    let mut app = App::new(Config::default(), String::new(), true);
    app.page = ui::GAMMA_PAGE;
    drop(app.handle(Msg::Night(Edit::Select(2)))?);
    let mut renderer = Renderer::new(Font::with_name("Segoe UI"), Pixels(16.));
    let theme = ui::theme();
    let style = renderer::Style {
        text_color: theme.palette().text,
    };
    for (i, lang) in Language::ALL.into_iter().enumerate() {
        lang.activate();
        if i == 1 {
            drop(app.handle(Msg::Night(Edit::Name("After dark".into())))?);
            drop(app.handle(Msg::Night(Edit::Save(true)))?);
            drop(app.handle(Msg::Night(Edit::Channel(3)))?);
        }
        let size = if i == 0 { (1024, 710) } else { (840, 720) };
        let mut view = UserInterface::build(
            app.view(window::Id::unique()),
            size.into(),
            Default::default(),
            &mut renderer,
        );
        let cursor = mouse::Cursor::Unavailable;
        view.update(
            &[iced::Event::Window(window::Event::RedrawRequested(
                iced::time::Instant::now(),
            ))],
            cursor,
            &mut renderer,
            &mut clipboard::Null,
            &mut Vec::new(),
        );
        view.draw(&mut renderer, &theme, &style, cursor);
        let rgba = renderer.screenshot(size.into(), 1., theme.palette().background);
        Pixmap::from_vec(rgba, IntSize::from_wh(size.0, size.1).unwrap())
            .unwrap()
            .save_png(format!("target/night-{i}.png"))?;
    }
    Language::English.activate();
    Ok(())
}

#[test]
#[ignore = "render both raid views without launching native services"]
fn raid_preview() -> Result<()> {
    let mut app = App::new(Config::default(), String::new(), true);
    app.page = ui::RAID_PAGE;

    let mut renderer = Renderer::new(Font::with_name("Segoe UI"), Pixels(16.0));
    let theme = ui::theme();
    let style = renderer::Style {
        text_color: theme.palette().text,
    };
    let id = window::Id::unique();
    for (lang, code) in [
        (crate::i18n::Language::English, "en"),
        (crate::i18n::Language::German, "de"),
        (crate::i18n::Language::Arabic, "ar"),
    ] {
        lang.activate();
        for (case, advanced, size) in [
            ("empty", false, (840, 570)),
            ("search", false, (840, 570)),
            ("simple", false, (840, 620)),
            ("advanced", true, (1024, 1060)),
            ("inventory", false, (1024, 840)),
            ("compare", true, (1024, 1130)),
            ("full", true, (1920, 1008)),
        ] {
            app.raid.preview(case);
            drop(app.handle(Msg::Raid(ui::raid::Action::Mode(advanced)))?);
            let mut view =
                UserInterface::build(app.view(id), size.into(), Default::default(), &mut renderer);
            let cursor = mouse::Cursor::Unavailable;
            view.update(
                &[iced::Event::Window(window::Event::RedrawRequested(
                    iced::time::Instant::now(),
                ))],
                cursor,
                &mut renderer,
                &mut clipboard::Null,
                &mut Vec::new(),
            );
            view.draw(&mut renderer, &theme, &style, cursor);
            let rgba = renderer.screenshot(size.into(), 1.0, theme.palette().background);
            Pixmap::from_vec(rgba, IntSize::from_wh(size.0, size.1).unwrap())
                .unwrap()
                .save_png(format!("target/raid-{code}-{case}.png"))?;
        }
    }
    Ok(())
}

#[test]
#[ignore = "run with task showcase"]
fn record() -> Result<()> {
    let output = PathBuf::from(env::var_os("RUSTBUDDY_SHOWCASE_DIR").expect("output directory"));
    let mut config = Config::default();
    if let Ok(code) = env::var("RUSTBUDDY_PREVIEW_LANGUAGE") {
        config.language = serde_json::from_value(code.into())?;
    }
    config.language.activate();
    let mut app = App::new(config, String::new(), true);
    let mut renderer = Renderer::new(Font::with_name("Segoe UI"), Pixels(16.0));
    let theme = ui::theme();
    let style = renderer::Style {
        text_color: theme.palette().text,
    };
    let id = window::Id::unique();
    let size = (1024, 768);
    let mut durations = Vec::new();
    let mut frame = |message, ms: u32| -> Result<()> {
        // Drive the real controls, leaving background tasks and native services offline.
        drop(app.handle(message)?);
        let mut ui =
            UserInterface::build(app.view(id), size.into(), Default::default(), &mut renderer);
        // Widgets resolve their active/disabled appearance on the first redraw.
        let redraw = window::Event::RedrawRequested(iced::time::Instant::now());
        let cursor = mouse::Cursor::Unavailable;
        ui.update(
            &[iced::Event::Window(redraw)],
            cursor,
            &mut renderer,
            &mut clipboard::Null,
            &mut Vec::new(),
        );
        ui.draw(&mut renderer, &theme, &style, cursor);
        let rgba = renderer.screenshot(size.into(), 1.0, theme.palette().background);
        let image = Pixmap::from_vec(rgba, IntSize::from_wh(size.0, size.1).unwrap()).unwrap();
        image.save_png(output.join(format!("frame-{}.png", durations.len())))?;
        durations.push(ms);
        Ok(())
    };

    frame(Msg::Page(ui::CROSSHAIR_PAGE), 1600)?;
    frame(Msg::Zoom(2), 700)?;
    frame(Msg::Shape(4), 700)?;
    frame(Msg::Color("65E8F4".into(), false), 600)?;
    for size in (34..64).step_by(2) {
        frame(Msg::Size(size), 60)?;
    }
    frame(Msg::Size(64), 800)?;
    frame(Msg::Outline(2), 600)?;
    frame(Msg::Zoom(1), 700)?;
    frame(Msg::Name("Frost".into()), 600)?;
    frame(Msg::SaveAs, 2000)?;

    frame(Msg::Page(ui::GAMMA_PAGE), 1400)?;
    for gamma in (143..185).step_by(3) {
        frame(Msg::Gamma(gamma), 60)?;
    }
    frame(Msg::Gamma(185), 1200)?;
    frame(Msg::Page(ui::HOTKEYS_PAGE), 1400)?;
    frame(Msg::Capture(3), 800)?;
    frame(Msg::Native(Event::Captured(Key { code: 5, mods: 0 })), 1500)?;
    frame(Msg::Page(ui::SETTINGS_PAGE), 2200)?;
    fs::write(
        output.join("durations.json"),
        serde_json::to_vec(&durations)?,
    )?;
    Ok(())
}
