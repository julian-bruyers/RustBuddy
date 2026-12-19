use super::*;
use iced::{
    Point, Rectangle, Renderer, Vector, mouse,
    time::{Duration, Instant},
    widget::{Action, canvas, column},
};
use std::f32::consts::{PI, TAU};

pub(super) fn view(status: &UpdateStatus) -> El<'_> {
    let busy = matches!(
        status,
        UpdateStatus::Checking { .. } | UpdateStatus::Installing
    );
    let check = button(
        controls![
            canvas(Refresh { busy }).width(20).height(20),
            text(t().check_now),
        ]
        .spacing(8)
        .align_y(Center),
    )
    .on_press_maybe((!busy && !matches!(status, UpdateStatus::Pending(_))).then_some(Msg::Check))
    .padding([9, 12]);

    let align = if rtl() {
        iced::Alignment::End
    } else {
        iced::Alignment::Start
    };
    let feedback: El<'_> = match status {
        UpdateStatus::Idle => space().into(),
        UpdateStatus::Checking { .. } => hint(t().checking),
        UpdateStatus::Current => text(t().current).size(14).color(GREEN).into(),
        UpdateStatus::Failed(error) => text(format!("{} · {error}", t().update_failed))
            .size(14)
            .color(ACCENT)
            .into(),
        UpdateStatus::Pending(msi) => text(format!("{} · {}", t().update_available, msi.tag))
            .size(14)
            .color(GREEN)
            .into(),
        UpdateStatus::Installing => hint(t().installing),
        UpdateStatus::Available(release) => {
            let mut details = column![
                text(format!("{} · {}", t().update_available, release.tag_name)).color(GREEN),
                controls![
                    btn(t().skip, Msg::Skip),
                    btn(t().later, Msg::Later),
                    btn(t().download, Msg::Download).style(button::primary)
                ]
                .spacing(10)
            ]
            .spacing(8)
            .align_x(align);
            if let Some(note) = release
                .body
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                let summary = note.lines().take(3).collect::<Vec<_>>().join("\n");
                details = details.push(
                    text(summary.chars().take(190).collect::<String>())
                        .size(13)
                        .color(DIM),
                );
            }
            details.into()
        }
    };
    column![check, row![space().height(40), feedback]]
        .spacing(8)
        .align_x(align)
        .into()
}

struct Refresh {
    busy: bool,
}

impl canvas::Program<Msg> for Refresh {
    type State = (Option<Instant>, f32);

    fn update(
        &self,
        state: &mut Self::State,
        event: &iced::Event,
        _: Rectangle,
        _: mouse::Cursor,
    ) -> Option<Action<Msg>> {
        let iced::Event::Window(window::Event::RedrawRequested(now)) = event else {
            return None;
        };
        if !self.busy {
            *state = Default::default();
            return None;
        }
        let start = *state.0.get_or_insert(*now);
        state.1 = now.duration_since(start).as_secs_f32() * TAU;
        Some(Action::request_redraw_at(*now + Duration::from_millis(33)))
    }

    fn draw(
        &self,
        state: &Self::State,
        renderer: &Renderer,
        _: &Theme,
        bounds: Rectangle,
        _: mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        frame.translate(Vector::new(bounds.width / 2., bounds.height / 2.));
        frame.rotate(state.1);
        let arrow = canvas::Path::new(|p| {
            p.move_to(Point::new(-7., -1.5));
            p.bezier_curve_to(
                Point::new(-5.5, -8.5),
                Point::new(3., -9.),
                Point::new(6.5, -2.5),
            );
            p.move_to(Point::new(6.5, -7.));
            p.line_to(Point::new(6.5, -2.5));
            p.line_to(Point::new(2., -2.5));
        });
        let stroke = canvas::Stroke::default()
            .with_width(1.8)
            .with_line_cap(canvas::LineCap::Round)
            .with_line_join(canvas::LineJoin::Round)
            .with_color(FG);
        frame.stroke(&arrow, stroke);
        frame.rotate(PI);
        frame.stroke(&arrow, stroke);
        vec![frame.into_geometry()]
    }
}
