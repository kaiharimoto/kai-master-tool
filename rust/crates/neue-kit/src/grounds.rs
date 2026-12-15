//! The kit's grounds (`Grounds.kt`'s `holdOver`): the one fill the kit draws, the paper's colour behind what stands over
//! the page, such as a menu or a note. Neue UI's law names this file for it.

use skia_safe::{Canvas, Color, Paint};

use crate::layout::Rect;

/// The page's own ground: the whole frame in `colour`, before anything is drawn on it.
pub fn page(canvas: &Canvas, colour: Color) {
    canvas.clear(colour);
}

/// `colour` behind `bounds`.
pub fn ground(canvas: &Canvas, bounds: Rect, colour: Color) {
    let mut paint = Paint::default();
    paint.set_color(colour);
    let rect = skia_safe::Rect::from_xywh(bounds.x as f32, bounds.y as f32, bounds.width as f32, bounds.height as f32);
    canvas.draw_rect(rect, &paint);
}
