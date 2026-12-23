//! The Mapper's charts (`MapperCharts.kt`): marks of data in ink, on whole numbers, with nothing round them.

use std::rc::Rc;

use neue_kit::kit::Kit;
use neue_kit::layout::{Painter, Rect};
use skia_safe::{Canvas, Color, Paint, PaintStyle};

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
    Painter(Rc::new(move |canvas: &Canvas, r: Rect| draw_points(canvas, r, &marks, scale, ink, density)))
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
