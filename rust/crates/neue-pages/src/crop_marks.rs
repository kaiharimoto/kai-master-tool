//! The crop box over a picture (`art/CropMarks.kt`), named content: paper at 72 % over the picture outside the box, the
//! box's 2 dp edge of ink with a 1 dp line of paper inside it, and a handle at each corner, a square of ink with paper in its
//! middle, so the box reads over any art.

use skia_safe::paint::Style;
use skia_safe::{Canvas, Color, Paint, Rect};

/// The box from `x0`, `y0` to `x1`, `y1` in the view `r`, its handles `handle` pixels square.
pub fn draw(canvas: &Canvas, r: Rect, b: [f32; 4], (handle, density): (f32, f32), (ink, paper): (Color, Color)) {
    let [x0, y0, x1, y1] = [r.left + b[0], r.top + b[1], r.left + b[2], r.top + b[3]];
    let mut paint = Paint::default();
    paint.set_anti_alias(true).set_color(paper.with_a(184));
    let outside = [
        Rect::new(r.left, r.top, r.right, y0),
        Rect::new(r.left, y1, r.right, r.bottom),
        Rect::new(r.left, y0, x0, y1),
        Rect::new(x1, y0, r.right, y1),
    ];
    for side in outside {
        canvas.draw_rect(side, &paint);
    }
    let (line, inner) = (2.0 * density, density);
    let edge = |out: f32| Rect::new(x0 - out, y0 - out, x1 + out, y1 + out);
    let mut stroke = Paint::default();
    stroke.set_anti_alias(true).set_style(Style::Stroke).set_stroke_width(line).set_color(ink);
    canvas.draw_rect(edge(line / 2.0), &stroke);
    stroke.set_stroke_width(inner).set_color(paper);
    canvas.draw_rect(edge(-(inner / 2.0 + line / 2.0)), &stroke);
    for (x, y) in [(x0, y0), (x1, y0), (x1, y1), (x0, y1)] {
        let square = Rect::from_xywh(x - handle / 2.0, y - handle / 2.0, handle, handle);
        paint.set_color(ink);
        canvas.draw_rect(square, &paint);
        paint.set_color(paper);
        canvas.draw_rect(square.with_inset((inner, inner)), &paint);
    }
}
