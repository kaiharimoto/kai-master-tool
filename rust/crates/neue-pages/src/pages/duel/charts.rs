//! The replay's charts (`ReplayCharts.kt`), content the look's law names this file for: the timeline's baseline, a tick a
//! step (ink once played, quiet after; a struck step shorter), its turns, phases and notes, the review's marks (a blunder a
//! filled square, a mistake an open one, an inaccuracy a short bar) and where the replay stands; and a month's misplays, a bar with
//! its range beside it. In ink and quiet. The presses and the words round them are [`super::replay_bar`]'s and
//! [`super::library`]'s.

use std::rc::Rc;

use neue_core::duel::coach::misplay_rate::Month;
use neue_core::duel::coach::review::Mark as Judged;
use neue_core::duel::log::DuelEntry;
use neue_core::duel::replay::replays::Mark;
use neue_kit::kit::Kit;
use neue_kit::layout::{Painter, Rect};
use skia_safe::{Canvas, Color, Paint, PaintStyle};

/// What a step is drawn as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tick {
    /// The table's own, which has none.
    None,
    Fits,
    Struck,
}

/// What the timeline is drawn from.
pub(super) struct Timeline<'a> {
    pub entries: &'a [DuelEntry],
    pub at: usize,
    pub refused: &'a [i32],
    pub marks: &'a [Mark],
    /// The review's marks, by the step each is over.
    pub review: Vec<(i32, Judged)>,
}

fn line(colour: Color, width: f32) -> Paint {
    let mut paint = Paint::default();
    paint.set_color(colour);
    paint.set_anti_alias(true);
    paint.set_style(PaintStyle::Stroke);
    paint.set_stroke_width(width);
    paint
}

fn fill(colour: Color) -> Paint {
    let mut paint = Paint::default();
    paint.set_color(colour);
    paint.set_anti_alias(true);
    paint
}

/// `drawTimeline`.
pub(super) fn timeline(kit: &Kit, t: &Timeline<'_>) -> Painter {
    let (ink, quiet, d) = (kit.colors.ink, kit.colors.quiet, kit.density);
    let struck = |i: usize| i32::try_from(i).is_ok_and(|i| t.refused.contains(&i));
    let ticks: Vec<Tick> = t
        .entries
        .iter()
        .enumerate()
        .map(|(i, e)| match e.seat {
            None => Tick::None,
            Some(_) if struck(i) => Tick::Struck,
            Some(_) => Tick::Fits,
        })
        .collect();
    let marks: Vec<(usize, &'static str)> = t.marks.iter().map(|m| (m.at, m.kind)).collect();
    let (review, stands) = (t.review.clone(), t.at);
    Painter::still(Rc::new(move |canvas: &Canvas, r: Rect| {
        let (left, top) = (r.x as f32, r.y as f32);
        let (width, base) = (r.width as f32, r.height as f32);
        let step = width / ticks.len().max(1) as f32;
        let stroke = |x0: f32, y0: f32, x1: f32, y1: f32, colour: Color, wide: f32| {
            canvas.draw_line((left + x0, top + y0), (left + x1, top + y1), &line(colour, wide * d));
        };
        let square = |x: f32, half: f32| skia_safe::Rect::from_xywh(left + x - half, top, 2.0 * half, 2.0 * half);
        stroke(0.0, base - 0.5, width, base - 0.5, quiet, 1.0);
        for (i, tick) in ticks.iter().enumerate() {
            let high = match tick {
                Tick::None => continue,
                Tick::Struck => 0.2,
                Tick::Fits => 0.35,
            };
            let x = i as f32 * step + step / 2.0;
            stroke(x, base, x, base - base * high, if i < stands { ink } else { quiet }, 1.0);
        }
        for (at, kind) in &marks {
            let x = *at as f32 * step;
            match *kind {
                Mark::TURN => stroke(x, 0.0, x, base, ink, 2.0),
                Mark::PHASE => stroke(x, base * 0.3, x, base, quiet, 1.0),
                _ => {
                    canvas.draw_rect(square(x, 3.0 * d), &fill(ink));
                }
            }
        }
        for (i, mark) in &review {
            let x = *i as f32 * step + step / 2.0;
            let half = 3.0 * d;
            match mark {
                Judged::Blunder => {
                    canvas.draw_rect(square(x, half), &fill(ink));
                }
                Judged::Mistake => {
                    canvas.draw_rect(square(x, half), &line(ink, d));
                }
                Judged::Inaccuracy => stroke(x, 0.0, x, 2.0 * half, ink, 2.0),
            }
        }
        let x = stands as f32 * step;
        stroke(x, 0.0, x, base, ink, 3.0);
    }))
}

/// `MisplayBar`: a month's misplays per hundred decisions against `top`, its 95 % range beside it.
pub(super) fn misplays(kit: &Kit, m: &Month, top: f64) -> Painter {
    let (ink, quiet, d) = (kit.colors.ink, kit.colors.quiet, kit.density);
    let (rate, (low, high)) = (m.rate(), m.range());
    Painter::still(Rc::new(move |canvas: &Canvas, r: Rect| {
        let (left, above) = (r.x as f32, r.y as f32);
        let (width, tall) = (r.width as f32, r.height as f32);
        let y = |v: f64| (f64::from(tall) - v / top * f64::from(tall)) as f32;
        let wide = width * 0.5;
        let bar = skia_safe::Rect::from_xywh(left + (width - wide) / 2.0, above + y(rate), wide, tall - y(rate));
        canvas.draw_rect(bar, &fill(ink));
        let x = left + width / 2.0 + wide / 2.0 + 4.0 * d;
        canvas.draw_line((x, above + y(low)), (x, above + y(high)), &line(quiet, d));
        canvas.draw_line((left, above + tall), (left + width, above + tall), &line(quiet, d));
    }))
}
