use super::*;
use crate::{
    config::Config,
    night::{BUILTINS, INPUT, LAST, Profile},
};
use iced::{
    Point, Rectangle, Renderer, mouse,
    widget::{
        Action,
        canvas::{self, Frame, Path, Stroke},
        column,
    },
};
use std::sync::Arc;

#[derive(Clone, Debug)]
pub enum Edit {
    Select(usize),
    Name(String),
    Save(bool),
    Delete,
    Boost(i16),
    Contrast(i16),
    Focus(i16),
    Black(i16),
    Protect(i16),
    Color(usize, i16),
    Channel(usize),
    Point(usize),
    Move(usize, i16),
    Clear,
}

pub struct Editor {
    channel: usize,
    point: usize,
    name: String,
}

impl Editor {
    pub fn new(c: &Config) -> Self {
        let n = &c.night;
        Self {
            channel: 0,
            point: 4,
            name: if n.selected >= BUILTINS {
                n.name(n.selected).to_owned()
            } else {
                String::new()
            },
        }
    }
    pub fn update(&mut self, c: &mut Config, edit: Edit) -> anyhow::Result<bool> {
        let before = c.profile();
        match edit {
            Edit::Select(i) => {
                c.choose_night(i);
                *self = Self::new(c);
                return Ok(true);
            }
            Edit::Name(name) => {
                self.name = name;
                return Ok(false);
            }
            Edit::Save(new) => {
                c.save_night(&self.name, new)?;
                self.name = c.night.name(c.night.selected).to_owned();
                return Ok(true);
            }
            Edit::Delete => {
                let Some(i) = c.night.selected.checked_sub(BUILTINS) else {
                    return Ok(false);
                };
                if rfd::MessageDialog::new()
                    .set_title(t().delete_preset)
                    .set_description(t().confirm_delete.replace("{}", &c.night.presets[i].name))
                    .set_buttons(rfd::MessageButtons::YesNo)
                    .show()
                    != rfd::MessageDialogResult::Yes
                {
                    return Ok(false);
                }
                Arc::make_mut(&mut c.night.presets).remove(i);
                c.choose_night(0);
                *self = Self::new(c);
                return Ok(true);
            }
            Edit::Channel(k) => {
                self.channel = k;
                return Ok(false);
            }
            Edit::Point(i) => {
                self.point = i;
                return Ok(false);
            }
            Edit::Move(i, v) => {
                self.point = i;
                let mut p = before;
                p.set_point(self.channel, i, v);
                c.night.tuning = p.tuning;
            }
            Edit::Clear => {
                let mut p = before;
                p.clear(self.channel);
                c.night.tuning = p.tuning;
            }
            Edit::Boost(v) => c.night.tuning.shadows = v as u8,
            Edit::Contrast(v) => c.night.tuning.contrast = v as u8,
            Edit::Focus(v) => c.night.tuning.focus = v as u8,
            Edit::Black(v) => c.night.tuning.black = v as u8,
            Edit::Protect(v) => c.night.tuning.protection = v as u8,
            Edit::Color(k, v) => c.night.tuning.rgb[k] = v,
        }
        Ok(before != c.profile())
    }

    pub fn view<'a>(&'a self, c: &'a Config, gamma: &'a str) -> El<'a> {
        let n = &c.night;
        let p = c.profile();
        let dirty = p != n.profile(n.selected);
        let options: Vec<_> = (0..n.count())
            .map(|i| {
                Choice(
                    i,
                    format!(
                        "{}{}",
                        n.name(i),
                        if dirty && i == n.selected { " *" } else { "" }
                    ),
                )
            })
            .collect();
        let selected = options[n.selected].clone();
        let picker = pick_list(options, Some(selected), |v| Msg::Night(Edit::Select(v.0)))
            .placeholder(t().gamma_profile)
            .text_size(14)
            .padding(8)
            .width(Fill);
        let name = text_input(t().name, &self.name)
            .on_input(|s| Msg::Night(Edit::Name(s)))
            .size(14)
            .padding(8)
            .width(Fill);
        let mut presets = controls![
            picker,
            name,
            btn(t().save_as, Msg::Night(Edit::Save(true))).style(button::primary)
        ]
        .align_y(Center)
        .spacing(8);
        if n.selected >= BUILTINS {
            presets = presets
                .push(btn(t().save, Msg::Night(Edit::Save(false))))
                .push(btn(t().delete, Msg::Night(Edit::Delete)));
        }
        let mut channels = row![].spacing(4);
        for (i, label) in ["RGB", "R", "G", "B"].iter().enumerate() {
            channels = channels.push(
                btn(label, Msg::Night(Edit::Channel(i)))
                    .padding([5, 7])
                    .style(style(i == self.channel)),
            );
        }
        let profile = p.tuning;
        let plot = Plot {
            profile: p,
            channel: self.channel,
            selected: self.point,
        };
        let values = p.knots(self.channel);
        let point = self.point;
        let value = values[point];
        let left = column![
            controls![
                text(t().curve_editor).size(17).font(bold()),
                space().width(Fill),
                channels
            ]
            .align_y(Center),
            canvas(plot).width(Fill).height(218),
            row![
                btn("‹", Msg::Night(Edit::Point(point.saturating_sub(1).max(1)))),
                text(format!("{}  →  {}", INPUT[point], value))
                    .size(15)
                    .color(FG),
                btn("›", Msg::Night(Edit::Point((point + 1).min(LAST - 1)))),
                space().width(Fill),
                btn("−", Msg::Night(Edit::Move(point, value - 1))),
                btn("+", Msg::Night(Edit::Move(point, value + 1)))
            ]
            .spacing(7)
            .align_y(Center),
            controls![
                btn(t().curve_reset, Msg::Night(Edit::Clear)).padding([8, 7]),
                btn(t().undo_edits, Msg::Night(Edit::Select(n.selected))).padding([8, 7])
            ]
            .spacing(6),
            text(t().curve_hint).size(13).color(DIM)
        ]
        .spacing(10);
        let mut right = column![
            controls![
                text(t().factor).size(14),
                space().width(Fill),
                text_input("100–250", gamma)
                    .on_input(Msg::GammaInput)
                    .size(14)
                    .width(62)
                    .padding([3, 5])
            ]
            .align_y(Center),
            slider(100..=250, c.gamma, Msg::Gamma).height(14),
            dial(
                t().shadow_boost,
                profile.shadows.into(),
                0,
                100,
                Edit::Boost
            ),
            dial(t().shadow_focus, profile.focus.into(), 0, 100, Edit::Focus),
            dial(
                t().shadow_contrast,
                profile.contrast.into(),
                0,
                100,
                Edit::Contrast
            ),
            dial(t().black_level, profile.black.into(), 0, 32, Edit::Black),
            dial(
                t().protect,
                profile.protection.into(),
                0,
                100,
                Edit::Protect
            ),
        ]
        .spacing(9);
        for (i, label) in [t().red, t().green, t().blue].iter().enumerate() {
            right = right.push(dial(label, profile.rgb[i], -100, 100, move |v| {
                Edit::Color(i, v)
            }));
        }
        column![
            presets,
            controls![
                container(left)
                    .width(FillPortion(11))
                    .padding(12)
                    .style(surface(DARK)),
                right.width(FillPortion(10))
            ]
            .spacing(20)
        ]
        .spacing(14)
        .into()
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Choice(usize, String);
impl std::fmt::Display for Choice {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.1)
    }
}
fn dial(
    label: &'static str,
    value: i16,
    min: i16,
    max: i16,
    edit: impl Fn(i16) -> Edit + 'static,
) -> El<'static> {
    let unit = if max == 100 { "%" } else { "" };
    column![
        controls![
            text(label).size(14),
            space().width(Fill),
            text(format!("{value}{unit}")).size(13).color(DIM)
        ],
        slider(min..=max, value, move |v| Msg::Night(edit(v))).height(14)
    ]
    .spacing(2)
    .into()
}

// Use the same logarithmic scale on both axes to expand the night range
// while keeping the unmodified ramp diagonal.
fn axis(v: f32) -> f32 {
    (1. + v / 6.).ln() / (1. + 255f32 / 6.).ln()
}
fn level(v: f32) -> i16 {
    (6. * (((1. + 255f32 / 6.).ln() * v.clamp(0., 1.)).exp() - 1.)).round() as i16
}
#[test]
fn night_axis_round_trips_all_levels() {
    for v in 0..=255 {
        assert_eq!(level(axis(f32::from(v))), v);
    }
}
#[test]
fn night_drag_tracks_one_point_until_release() {
    use iced_runtime::{UserInterface, core::clipboard};
    let bounds = Rectangle::with_size(iced::Size::new(340., 218.));
    let mut renderer = Renderer::new(iced::Font::DEFAULT, iced::Pixels(16.));
    let plot = Plot {
        profile: Config::default().profile(),
        channel: 0,
        selected: 1,
    };
    let mut view = UserInterface::build(
        canvas(plot).width(Fill).height(Fill),
        bounds.size(),
        Default::default(),
        &mut renderer,
    );
    let mut messages = Vec::new();
    let mut send = |event, pos| {
        view.update(
            &[iced::Event::Mouse(event)],
            mouse::Cursor::Available(pos),
            &mut renderer,
            &mut clipboard::Null,
            &mut messages,
        );
    };
    let start = xy(graph(bounds), 8, 21);
    let end = xy(graph(bounds), 16, 24);
    send(mouse::Event::ButtonPressed(mouse::Button::Left), start);
    send(mouse::Event::CursorMoved { position: end }, end);
    send(mouse::Event::ButtonReleased(mouse::Button::Left), end);
    send(mouse::Event::CursorMoved { position: start }, start);
    assert!(matches!(
        messages.as_slice(),
        [Msg::Night(Edit::Point(4)), Msg::Night(Edit::Move(4, 24))]
    ));
}
fn graph(bounds: Rectangle) -> Rectangle {
    Rectangle {
        x: 28.,
        y: 10.,
        width: (bounds.width - 48.).max(1.),
        height: (bounds.height - 34.).max(1.),
    }
}
fn xy(area: Rectangle, x: u8, y: i16) -> Point {
    Point::new(
        area.x + axis(x.into()) * area.width,
        area.y + (1. - axis(y as f32)) * area.height,
    )
}
struct Plot {
    profile: Profile,
    channel: usize,
    selected: usize,
}
impl canvas::Program<Msg> for Plot {
    type State = Option<usize>;
    fn update(
        &self,
        drag: &mut Self::State,
        event: &iced::Event,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> Option<Action<Msg>> {
        let area = graph(bounds);
        match event {
            iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                let pos = cursor.position_in(bounds)?;
                let i = (1..LAST).min_by(|&a, &b| {
                    let dist = |k| (xy(area, INPUT[k], 0).x - pos.x).abs();
                    dist(a).total_cmp(&dist(b))
                })?;
                *drag = Some(i);
                Some(Action::publish(Msg::Night(Edit::Point(i))).and_capture())
            }
            iced::Event::Mouse(mouse::Event::CursorMoved { .. }) if drag.is_some() => {
                let pos = cursor.position_in(bounds)?;
                let v = level(1. - (pos.y - area.y) / area.height);
                Some(Action::publish(Msg::Night(Edit::Move((*drag)?, v))).and_capture())
            }
            iced::Event::Mouse(
                mouse::Event::ButtonReleased(mouse::Button::Left) | mouse::Event::CursorLeft,
            )
            | iced::Event::Window(window::Event::Unfocused) => {
                *drag = None;
                None
            }
            _ => None,
        }
    }
    fn mouse_interaction(
        &self,
        drag: &Self::State,
        bounds: Rectangle,
        cursor: mouse::Cursor,
    ) -> mouse::Interaction {
        if drag.is_some() {
            mouse::Interaction::Grabbing
        } else if cursor.is_over(bounds) {
            mouse::Interaction::Grab
        } else {
            mouse::Interaction::None
        }
    }
    fn draw(
        &self,
        _: &Self::State,
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let area = graph(bounds);
        let grid = Stroke::default().with_color(CARD);
        for v in [0u8, 4, 16, 64, 255] {
            let corner = xy(area, v, v.into());
            frame.stroke(&Path::line(xy(area, v, 0), xy(area, v, 255)), grid);
            frame.stroke(
                &Path::line(xy(area, 0, v.into()), xy(area, 255, v.into())),
                grid,
            );
            for pos in [
                Point::new(corner.x - 5., area.y + area.height + 5.),
                Point::new(0., corner.y - 7.),
            ] {
                frame.fill_text(canvas::Text {
                    content: v.to_string(),
                    position: pos,
                    color: DIM,
                    size: iced::Pixels(11.),
                    ..Default::default()
                });
            }
        }
        frame.stroke(
            &Path::line(xy(area, 0, 0), xy(area, 255, 255)),
            Stroke::default().with_color(color!(0x656c69)),
        );
        let colors = [Color::WHITE, color!(0xff6457), GREEN, color!(0x70baff)];
        for ch in [1, 2, 3, 0] {
            if ch != self.channel && (ch == 0 || self.channel != 0) {
                continue;
            }
            let values = self.profile.knots(ch);
            let line = Path::new(|p| {
                p.move_to(xy(area, 0, 0));
                for i in 1..=LAST {
                    p.line_to(xy(area, INPUT[i], values[i]));
                }
            });
            let selected = ch == self.channel;
            frame.stroke(
                &line,
                Stroke::default()
                    .with_color(colors[ch])
                    .with_width(if selected { 2. } else { 1. }),
            );
            if selected {
                for i in 1..LAST {
                    let pos = xy(area, INPUT[i], values[i]);
                    let active = i == self.selected;
                    frame.fill(
                        &Path::circle(pos, if active { 5.5 } else { 3.4 }),
                        if active { FG } else { colors[ch] },
                    );
                    frame.fill(&Path::circle(pos, if active { 3. } else { 1.6 }), DARK);
                }
            }
        }
        vec![frame.into_geometry()]
    }
}
