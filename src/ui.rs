use crate::i18n::t;
use crate::{
    app::{App, Msg, SCENE_SIZE},
    art,
    config::{Key, actions},
    i18n::{Language, rtl},
    platform::key_name,
};
use iced::widget::column;
use iced::{
    Alignment::Center,
    Color, Element, Font,
    Length::{Fill, FillPortion},
    Theme, color,
    widget::*,
    window,
};
type El<'a> = Element<'a, Msg>;
const RUST: Color = color!(0xcd412b);
pub(crate) const FG: Color = color!(0xf0ede5);
pub(crate) const DIM: Color = color!(0xb3b6b0);
pub(crate) const GREEN: Color = color!(0xb4cc88);
pub(crate) const DARK: Color = color!(0x181b1a);
pub(crate) const CARD: Color = color!(0x303433);
pub(crate) const ACCENT: Color = color!(0xf47960);
pub(crate) const SELECTED: Color = color!(0x50322b);
pub(crate) const SELECTED_TEXT: Color = color!(0xffb49e);
pub const GAMMA_PAGE: usize = 0;
pub const CROSSHAIR_PAGE: usize = 1;
pub const RAID_PAGE: usize = 2;
pub const HOTKEYS_PAGE: usize = 3;
pub const PAGE_COUNT: usize = 5;
pub const SETTINGS_PAGE: usize = PAGE_COUNT - 1;
fn pages() -> [&'static str; PAGE_COUNT] {
    [
        t().gamma,
        t().crosshair,
        t().raid_title,
        t().hotkeys,
        t().general,
    ]
}

// Mirror groups of controls while keeping numeric fields and shortcuts readable.
fn flow<'a, const N: usize>(mut items: [El<'a>; N]) -> Row<'a, Msg> {
    if rtl() {
        items.reverse();
    }
    Row::with_children(items)
}
macro_rules! controls {
    ($($item:expr),+ $(,)?) => { flow([$($item.into()),+]) };
}

pub mod night;
pub mod raid;

pub fn theme() -> Theme {
    static THEME: std::sync::LazyLock<Theme> = std::sync::LazyLock::new(|| {
        Theme::custom(
            "RustBuddy",
            iced::theme::Palette {
                background: color!(0x232625),
                text: FG,
                primary: RUST,
                success: GREEN,
                warning: ACCENT,
                danger: RUST,
            },
        )
    });
    THEME.clone()
}
fn bold() -> Font {
    Font {
        weight: iced::font::Weight::Bold,
        ..Font::with_name("Arial Narrow")
    }
}
fn surface(bg: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(bg.into()),
        text_color: Some(FG),
        ..Default::default()
    }
}
fn style(selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let mut bg = if selected { SELECTED } else { CARD };
        if status == button::Status::Pressed {
            bg = color!(0x653c32)
        } else if status == button::Status::Hovered && !selected {
            bg = color!(0x484c48)
        }
        button::Style {
            background: Some(bg.into()),
            text_color: if status == button::Status::Disabled {
                color!(0x8b9089)
            } else if selected {
                SELECTED_TEXT
            } else {
                FG
            },
            border: iced::Border {
                radius: 4.into(),
                color: ACCENT,
                width: if selected { 1. } else { 0. },
            },
            ..Default::default()
        }
    }
}
fn btn(label: &str, msg: Msg) -> button::Button<'_, Msg> {
    button(text(label).size(14))
        .on_press(msg)
        .padding([8, 12])
        .style(style(false))
}
fn hint(label: &str) -> El<'_> {
    text(label).size(14).color(DIM).into()
}
fn shortcut(key: Key) -> El<'static> {
    if key.code == 0 {
        return hint(t().unbound);
    }
    let mut keys = row![].spacing(5).align_y(Center);
    for (index, label) in key_name(key).split(" + ").enumerate() {
        if index > 0 {
            keys = keys.push(text("+").size(14).color(DIM));
        }
        let face = container(text(label.to_owned()).size(14).color(FG))
            .padding([0, 10])
            .center_y(26)
            .style(|_| container::Style {
                background: Some(CARD.into()),
                border: iced::Border {
                    color: color!(0x858b85),
                    width: 1.,
                    radius: 5.into(),
                },
                ..Default::default()
            });
        keys = keys.push(
            container(face)
                .padding(iced::Padding::default().bottom(2))
                .style(|_| container::Style {
                    background: Some(color!(0x656b65).into()),
                    border: iced::Border::default().rounded(5),
                    ..Default::default()
                }),
        );
    }
    keys.into()
}
fn switch_style(_: &Theme, status: toggler::Status) -> toggler::Style {
    let status = match status {
        toggler::Status::Hovered { is_toggled } => toggler::Status::Active { is_toggled },
        other => other,
    };
    let mut appearance = toggler::default(&Theme::Dark, status);
    if matches!(status, toggler::Status::Active { is_toggled: true }) {
        appearance.background = color!(0x809b50).into();
    }
    appearance
}

fn toggle_button_style(theme: &Theme, status: button::Status) -> button::Style {
    style(false)(
        theme,
        match status {
            button::Status::Hovered => button::Status::Active,
            other => other,
        },
    )
}

#[test]
fn toggles_keep_their_appearance_on_hover() {
    let theme = theme();
    for is_toggled in [false, true] {
        assert_eq!(
            switch_style(&theme, toggler::Status::Active { is_toggled }),
            switch_style(&theme, toggler::Status::Hovered { is_toggled })
        );
    }
    assert_eq!(
        toggle_button_style(&theme, button::Status::Active),
        toggle_button_style(&theme, button::Status::Hovered)
    );
}

fn toggle(label: &str, v: bool, msg: fn(bool) -> Msg) -> El<'_> {
    controls![
        mouse_area(text(label).size(15))
            .interaction(iced::mouse::Interaction::Pointer)
            .on_press(msg(!v)),
        space().width(Fill),
        toggler(v).size(21).on_toggle(msg).style(switch_style)
    ]
    .align_y(Center)
    .spacing(10)
    .into()
}
fn range<'a>(
    name: &'a str,
    value: u16,
    min: u16,
    max: u16,
    unit: &str,
    msg: fn(u16) -> Msg,
) -> El<'a> {
    column![
        controls![
            text(name).size(15),
            space().width(Fill),
            text(format!("{value} {unit}")).size(14).color(FG)
        ],
        slider(min..=max, value, msg)
    ]
    .spacing(4)
    .into()
}
fn chip(hex: &str, border: bool, msg: Msg) -> El<'static> {
    let [r, g, b] = art::rgb(hex).unwrap_or_default();
    button(space().width(10).height(10))
        .padding(6)
        .on_press(msg)
        .style(move |_, s| button::Style {
            background: Some(Color::from_rgb8(r, g, b).into()),
            border: iced::Border {
                radius: 14.into(),
                color: FG,
                width: if border || s == button::Status::Hovered {
                    2.
                } else {
                    0.
                },
            },
            ..Default::default()
        })
        .into()
}
impl App {
    pub fn view(&self, _: window::Id) -> El<'_> {
        let game = if self.demo {
            t().preview
        } else if self.status.running {
            t().running
        } else {
            t().waiting
        };
        let top = container(
            row![
                image(self.logo.clone()).width(34).height(34),
                // Centre the visible glyphs, including the descender of the y.
                container(
                    text("RustBuddy")
                        .font(bold())
                        .size(24)
                        .line_height(iced::Pixels(24.))
                )
                .center_y(34)
                .padding(iced::Padding {
                    bottom: 7.,
                    ..Default::default()
                }),
                space().width(Fill),
                text(format!("●   {game}"))
                    .size(13)
                    .color(if self.status.running { GREEN } else { DIM })
            ]
            .spacing(12)
            .align_y(Center),
        )
        .padding([14, 21])
        .style(surface(DARK));
        let side = container(self.navigation())
            .padding([20, 12])
            .width(172)
            .height(Fill)
            .style(surface(color!(0x1c1f1e)));
        column![
            top,
            controls![
                side,
                container(self.panel())
                    .padding([20, 24])
                    .width(Fill)
                    .height(Fill)
            ]
            .height(Fill)
        ]
        .into()
    }
    pub(crate) fn navigation(&self) -> Column<'_, Msg> {
        let mut nav = column![].spacing(6);
        for (i, name) in pages().iter().enumerate() {
            if i == HOTKEYS_PAGE {
                nav = nav.push(space().height(Fill));
            }
            let tab = container(
                controls![
                    image(self.icons[i].clone()).width(19).height(19),
                    text(*name).size(15)
                ]
                .align_y(Center)
                .spacing(10),
            )
            .padding([12, 10])
            .width(Fill);
            // Capture the press across the entire tab before the button can
            // arm a release. Keep Iced's button styling and pointer feedback.
            nav = nav.push(
                button(mouse_area(tab).on_press(Msg::Page(i)))
                    .padding(0)
                    .width(Fill)
                    .on_press(Msg::Page(i))
                    .style(style(i == self.page)),
            );
        }
        nav
    }
    fn panel(&self) -> Column<'_, Msg> {
        let mut title: Vec<El<'_>> = vec![
            text(pages()[self.page].to_uppercase())
                .font(bold())
                .size(29)
                .line_height(iced::Pixels(39.))
                .into(),
            space().width(Fill).into(),
        ];
        if matches!(self.page, GAMMA_PAGE | CROSSHAIR_PAGE) {
            title.push(shortcut(self.c.keys[self.page]));
        }
        if self.page == CROSSHAIR_PAGE {
            title.push(
                toggler(self.c.enabled)
                    .label(t().active)
                    .on_toggle(Msg::Enabled)
                    .size(21)
                    .style(switch_style)
                    .into(),
            );
        }
        if self.page == RAID_PAGE {
            title.push(self.raid.switch());
        }
        if self.page == SETTINGS_PAGE {
            title.push(hint(concat!("v", env!("CARGO_PKG_VERSION"))));
        } else if rtl() {
            title.reverse();
        }
        let title = Row::with_children(title).align_y(Center).spacing(16);
        let mut main = column![title].spacing(15);
        if let Some(r) = &self.release {
            let note = r
                .body
                .as_deref()
                .unwrap_or("")
                .lines()
                .take(3)
                .collect::<Vec<_>>()
                .join("\n");
            main = main.push(
                container(
                    column![
                        text(format!("{}  ·  {}", t().update_available, r.tag_name)).color(GREEN),
                        text(note.chars().take(190).collect::<String>()).size(13),
                        controls![
                            btn(t().skip, Msg::Skip),
                            btn(t().later, Msg::Later),
                            btn(t().download, Msg::Download).style(button::primary)
                        ]
                        .spacing(10)
                    ]
                    .spacing(8),
                )
                .width(Fill)
                .padding(12)
                .style(surface(DARK)),
            );
        }
        if !self.message.is_empty() {
            main = main.push(
                controls![
                    text(&self.message).width(Fill).size(14).color(ACCENT),
                    btn(t().ok, Msg::Dismiss)
                ]
                .spacing(8)
                .align_y(Center),
            );
        }
        main.push(match self.page {
            GAMMA_PAGE => Self::scroll_panel(self.gamma_page()),
            CROSSHAIR_PAGE => {
                responsive(|size| Self::scroll_panel(self.crosshair(size.height))).into()
            }
            RAID_PAGE => Self::scroll_panel(self.raid.view()),
            HOTKEYS_PAGE => Self::scroll_panel(self.hotkeys()),
            _ => Self::scroll_panel(self.general()),
        })
    }
    fn scroll_panel(content: El<'_>) -> El<'_> {
        scrollable(
            // Keep antialiased edges inside the area repainted on tab changes.
            // The gutter must be inside the layer for fractional DPI positions.
            stack![
                container(content)
                    .padding(iced::Padding {
                        top: 2.,
                        right: 10.,
                        bottom: 16.,
                        ..Default::default()
                    })
                    .width(Fill)
            ]
            .push_under(space())
            .clip(true),
        )
        .height(Fill)
        .into()
    }
    fn crosshair(&self, available_height: f32) -> El<'_> {
        let s = &self.c.current;
        let selected = self.c.selected.map(|i| &self.c.presets[i]);
        let preset = pick_list(
            self.c
                .presets
                .iter()
                .map(|p| p.name.clone())
                .collect::<Vec<_>>(),
            selected.map(|p| p.name.clone()),
            Msg::Select,
        )
        .width(Fill)
        .placeholder(t().pick_preset)
        .text_size(14);
        let dirty = selected.is_some_and(|p| p.sight != *s);
        let inputs = controls![
            preset,
            text_input(t().name, &self.name)
                .on_input(Msg::Name)
                .size(14)
                .width(Fill)
        ]
        .spacing(7)
        .align_y(Center)
        .width(Fill);
        let inline = matches!(self.c.language, Language::English | Language::Chinese);
        let preset_action = |label: String, action: Option<Msg>, highlight| {
            button(text(label).size(14).width(Fill).center())
                .width(if inline {
                    iced::Length::Fixed(74.)
                } else {
                    Fill
                })
                .padding([5, 8])
                .on_press_maybe(action)
                .style(style(highlight))
        };
        let save_label = if dirty {
            format!("{} *", t().save)
        } else {
            t().save.into()
        };
        let buttons = controls![
            preset_action(save_label, selected.map(|_| Msg::Save), dirty),
            preset_action(t().save_as.into(), Some(Msg::SaveAs), false),
            preset_action(t().rename.into(), selected.map(|_| Msg::Rename), false),
            preset_action(t().delete.into(), selected.map(|_| Msg::Delete), false)
        ]
        .spacing(7)
        .align_y(Center);
        let presets: El<'_> = if inline {
            controls![inputs, buttons].spacing(7).align_y(Center).into()
        } else {
            column![inputs, buttons]
                .spacing(8)
                .align_x(if rtl() {
                    iced::Alignment::End
                } else {
                    iced::Alignment::Start
                })
                .into()
        };
        let n = (s.size + 2 * s.outline) as f32 * self.zoom as f32;
        // Reserve room for presets, shape controls and the scroll gutter.
        let controls_height = if inline { 204. } else { 244. };
        let scene_height = (available_height - controls_height)
            .clamp(275., SCENE_SIZE.height as f32)
            .floor();
        let backdrop = self
            .backdrop
            .get_or_init(|| crate::app::background().expect("embedded preview"));
        let scene = stack![
            responsive(move |size| {
                // Keep one source pixel per logical pixel, centred on the sight.
                let width = (size.width as u32).clamp(1, SCENE_SIZE.width);
                let height = (size.height as u32).clamp(1, SCENE_SIZE.height);
                image(backdrop.clone())
                    .crop(iced::Rectangle {
                        x: (SCENE_SIZE.width - width) / 2,
                        y: (SCENE_SIZE.height - height) / 2,
                        width,
                        height,
                    })
                    .width(width)
                    .height(height)
                    .into()
            }),
            container(
                image(self.preview.clone())
                    .opacity(f32::from(s.alpha) / 100.)
                    .width(n.min(270.))
                    .height(n.min(270.))
            )
            .center(Fill),
            container(column![
                container(text(t().preview).font(bold()).size(13))
                    .padding([4, 8])
                    .style(surface(DARK)),
                space().height(Fill),
                controls![
                    space().width(Fill),
                    btn("1×", Msg::Zoom(1)).style(style(self.zoom == 1)),
                    btn("2×", Msg::Zoom(2)).style(style(self.zoom == 2))
                ]
                .spacing(4)
            ])
            .padding(12)
        ]
        // Stack only gives overlays their own clip layer in tiny-skia.
        .push_under(space())
        .width(Fill)
        .height(scene_height)
        .clip(true);
        let mut shapes = row![].spacing(6);
        for (i, p) in self.shapes.iter().enumerate() {
            shapes = shapes.push(
                button(container(image(p.clone()).width(24).height(24)).center_x(Fill))
                    .width(Fill)
                    .padding([9, 1])
                    .on_press(Msg::Shape(i))
                    .style(style(s.svg.is_none() && i == s.shape)),
            );
        }
        let left = column![
            container(scene).max_width(SCENE_SIZE.width),
            controls![
                text(if s.svg.is_some() {
                    t().custom
                } else {
                    art::form_names()[s.shape]
                })
                .color(DIM)
                .size(14),
                space().width(Fill),
                btn(t().import_svg, Msg::ImportSvg)
            ]
            .align_y(Center),
            shapes,
            toggle(t().hide_menus, self.c.auto_hide, Msg::AutoHide)
        ]
        .width(FillPortion(11))
        .spacing(13);
        let mut tones = row![].spacing(8);
        for col in ["FBF8EE", "BAFA5C", "65E8F4", "FF5E43"] {
            tones = tones.push(chip(
                col,
                !s.original && s.color == col,
                Msg::Color(col.into(), false),
            ));
        }
        let mut props = column![range(t().size, s.size, 2, 256, "px", Msg::Size)].spacing(12);
        if self.shape.stroke {
            props = props.push(range(t().stroke, s.stroke, 10, 400, "%", Msg::Stroke));
        } else {
            props = props.push(hint(t().no_stroke));
        }
        props = props
            .push(range(t().opacity, s.alpha as u16, 0, 100, "%", Msg::Alpha))
            .push(toggle(t().original, s.original, Msg::Original))
            .push(
                controls![
                    tones,
                    space().width(Fill),
                    chip(&s.color, true, Msg::Picker(false)),
                    text_input("HEX", &self.color)
                        .on_input(|v| Msg::Color(v, false))
                        .size(14)
                        .width(92)
                ]
                .spacing(8)
                .align_y(Center),
            )
            .push(range(t().outline, s.outline, 0, 6, "px", Msg::Outline));
        if s.outline > 0 {
            props = props.push(
                controls![
                    text(t().border).size(15),
                    space().width(Fill),
                    chip(&s.border, true, Msg::Picker(true)),
                    text_input("HEX", &self.border)
                        .on_input(|v| Msg::Color(v, true))
                        .size(14)
                        .width(92)
                ]
                .spacing(8)
                .align_y(Center),
            );
        }
        if art::rgb(&self.color).is_err() || art::rgb(&self.border).is_err() {
            props = props.push(hint(t().bad_hex));
        }
        column![
            presets,
            controls![left, props.width(FillPortion(10))].spacing(24),
        ]
        .spacing(18)
        .into()
    }
    fn gamma_page(&self) -> El<'_> {
        let s = &self.status;
        let screen = if !s.running {
            t().start_rust.to_string()
        } else {
            format!(
                "{}  ·  {}  ·  {}",
                t().monitor,
                s.screen,
                if s.hdr { t().advanced } else { "SDR" }
            )
        };
        let gamma_state = if s.gamma.is_empty() {
            t().off
        } else {
            &s.gamma
        };
        let mut ui = column![
            container(
                controls![
                    column![
                        text(screen).size(14),
                        text(format!("{}   ·   {gamma_state}", t().brightness))
                            .size(13)
                            .color(GREEN)
                    ]
                    .width(Fill)
                    .spacing(3),
                    button(text(t().toggle_game).size(14))
                        .style(toggle_button_style)
                        .on_press_maybe(
                            (s.running && !s.hdr && s.error.is_none()).then_some(Msg::Toggle)
                        )
                        .padding([8, 12]),
                    btn(t().reset, Msg::Reset)
                ]
                .align_y(Center)
                .spacing(10)
            )
            .padding([10, 14])
            .style(surface(DARK))
        ]
        .spacing(12);
        if !self
            .gamma
            .parse::<u16>()
            .is_ok_and(|v| (100..=250).contains(&v))
        {
            ui = ui.push(hint(t().bad_gamma));
        }
        if s.hdr {
            ui = ui.push(text(t().hdr_info).color(ACCENT));
        }
        if let Some(e) = &s.error {
            ui = ui.push(text(e).color(ACCENT));
        }
        ui.push(self.night.view(&self.c, &self.gamma)).into()
    }
    fn hotkeys(&self) -> El<'_> {
        let mut rows = column![hint(t().assign)].spacing(14);
        for (i, (n, key)) in actions().iter().zip(self.c.bindings()).enumerate() {
            rows = rows.push(
                controls![
                    text(*n).size(15),
                    space().width(Fill),
                    button(text(if self.capture == Some(i) {
                        t().press.into()
                    } else {
                        key_name(*key)
                    }))
                    .width(190)
                    .padding(9)
                    .style(style(self.capture == Some(i)))
                    .on_press(Msg::Capture(i)),
                    btn(t().unbind, Msg::Unbind(i))
                ]
                .align_y(Center)
                .spacing(8),
            );
        }
        rows.into()
    }
    fn general(&self) -> El<'_> {
        let language = controls![
            text(t().language),
            space().width(Fill),
            pick_list(
                Language::ALL.as_slice(),
                Some(self.c.language),
                Msg::Language
            )
            .width(210)
            .padding(8)
        ]
        .align_y(Center);
        column![
            language,
            toggle(t().startup, self.startup, Msg::Startup),
            toggle(t().notify, self.c.notifications, Msg::Notes),
            controls![
                btn(t().import_settings, Msg::Import),
                btn(t().export, Msg::Export)
            ]
            .spacing(10),
            text(t().updates).size(19).font(bold()),
            toggle(t().auto_updates, self.c.updates, Msg::AutoUpdate),
            button(if self.checking {
                t().checking
            } else {
                t().check_now
            })
            .on_press_maybe((!self.checking).then_some(Msg::Check))
            .padding(9)
        ]
        .spacing(13)
        .align_x(if rtl() {
            iced::Alignment::End
        } else {
            iced::Alignment::Start
        })
        .into()
    }
}
