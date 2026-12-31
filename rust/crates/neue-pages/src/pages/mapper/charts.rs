//! The Mapper's charts (`MapperCharts.kt`): marks of data in ink, on whole numbers, with nothing round them.

use std::rc::Rc;

use neue_kit::kit::Kit;
use neue_kit::layout::{Painter, Rect};
use skia_safe::{Canvas, Color, Paint, PaintStyle, PathBuilder};

/// A square of the map.
pub(super) struct Mark {
    /// Across, and up.
    pub at: (i32, i32),
    /// The boards there.
    pub count: usize,
    /// Whether nothing beats one of them.
    pub unbeaten: bool,
}

/// What the map's squares stand in: how far it goes each way, the most boards at a point, and the chosen one.
pub(super) type Scale = ((i32, i32), usize, Option<(i32, i32)>);

/// The map's squares, drawn over a box.
pub(super) fn board_points(kit: &Kit, marks: Vec<Mark>, scale: Scale) -> Painter {
    let (ink, density) = (kit.colors.ink, kit.density);
    Painter::still(Rc::new(move |canvas: &Canvas, r: Rect| draw_points(canvas, r, &marks, scale, ink, density)))
}

/// `drawBoardPoints`: a square a point, larger where more boards share it, filled where one is unbeaten, ringed where the
/// chosen board stands.
fn draw_points(canvas: &Canvas, r: Rect, marks: &[Mark], ((max_x, max_y), most, at): Scale, ink: Color, density: f32) {
    let dp = |dp: f32| dp * density;
    let (width, height) = (r.width as f32, r.height as f32);
    let (cw, ch) = (width / (max_x + 1) as f32, height / (max_y + 1) as f32);
    let mut paint = Paint::default();
    paint.set_anti_alias(true).set_color(ink);
    let mut square = |left: f32, top: f32, side: f32, line: Option<f32>| {
        paint.set_style(if line.is_some() { PaintStyle::Stroke } else { PaintStyle::Fill });
        paint.set_stroke_width(line.unwrap_or(0.0));
        let at = skia_safe::Rect::from_xywh(r.x as f32 + left, r.y as f32 + top, side, side);
        canvas.draw_rect(at, &paint);
    };
    for mark in marks {
        let side = (dp(8.0) + dp(18.0) * (mark.count as f32 / most as f32).sqrt()).min(cw.min(ch) * 0.8);
        let middle = (cw * (mark.at.0 as f32 + 0.5), height - ch * (mark.at.1 as f32 + 0.5));
        let (left, top) = (middle.0 - side / 2.0, middle.1 - side / 2.0);
        square(left, top, side, (!mark.unbeaten).then(|| dp(1.0)));
        if Some(mark.at) == at {
            square(left - dp(4.0), top - dp(4.0), side + dp(8.0), Some(dp(2.0)));
        }
    }
}

/// A round's curves over a box: the training loss by its step, the held-out objective the same, and the last step of either.
pub(super) fn training_curves(kit: &Kit, steps: Vec<(i32, f64)>, evals: Vec<(i32, f64)>, last: i32) -> Painter {
    let (ink, paper, density) = (kit.colors.ink, kit.colors.paper, kit.density);
    Painter::still(Rc::new(move |canvas: &Canvas, r: Rect| {
        draw_curves(canvas, r, (&steps, &evals), last, (ink, paper), density);
    }))
}

/// A number at each step it was measured.
type Curve = [(i32, f64)];

/// `drawTrainingCurves`: the loss as a line, from nothing to the highest there is; the objective as squares on it, filled with
/// the paper.
fn draw_curves(
    canvas: &Canvas,
    r: Rect,
    (steps, evals): (&Curve, &Curve),
    last: i32,
    (ink, paper): (Color, Color),
    density: f32,
) {
    let values = || steps.iter().chain(evals).map(|(_, v)| *v);
    let hi = values().fold(f64::NEG_INFINITY, f64::max);
    let lo = values().fold(0.0, f64::min);
    let place = |&(step, v): &(i32, f64)| {
        let up = 1.0 - (v - lo) / (hi - lo).max(1e-9);
        let x = r.width as f32 * step as f32 / last as f32;
        (r.x as f32 + x, r.y as f32 + (f64::from(r.height as f32) * up) as f32)
    };
    let square = |(x, y): (f32, f32), side: f32| skia_safe::Rect::from_xywh(x - side / 2.0, y - side / 2.0, side, side);
    let mut line = Paint::default();
    line.set_anti_alias(true).set_color(ink).set_style(PaintStyle::Stroke).set_stroke_width(1.5 * density);
    let mut fill = Paint::default();
    fill.set_anti_alias(true).set_color(ink);
    if steps.len() >= 2 {
        let mut path = PathBuilder::new();
        path.move_to(place(&steps[0]));
        for step in &steps[1..] {
            path.line_to(place(step));
        }
        canvas.draw_path(&path.detach(), &line);
    } else if let Some(step) = steps.first() {
        canvas.draw_rect(square(place(step), 4.0 * density), &fill);
    }
    fill.set_color(paper);
    for eval in evals {
        let at = square(place(eval), 7.0 * density);
        canvas.draw_rect(at, &fill);
        canvas.draw_rect(at, &line);
    }
}
