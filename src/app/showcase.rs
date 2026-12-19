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
    drop(app.handle(Msg::Native(Event::Night(0)))?);
    assert_eq!(app.gamma, "140");
    drop(app.handle(Msg::Native(Event::Night(crate::night::BUILTINS)))?);
    assert_eq!(saved, app.c.profile());
    assert_eq!(app.gamma, saved.gamma.to_string());
    Ok(())
}

#[test]
#[ignore = "render the night editor without opening any windows or changing gamma"]
fn night_preview() -> Result<()> {
    use crate::{i18n::Language, ui::night::Edit};
    let mut app = App::new(Config::default(), String::new(), true);
    app.page = 1;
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
