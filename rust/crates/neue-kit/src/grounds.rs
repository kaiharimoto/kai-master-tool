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

/// The caret of the field with the keys (NEUE-UI §6.11, a field's one mark), `place` its left, top, width and height.
pub fn caret(canvas: &Canvas, place: [f32; 4], colour: Color) {
    let mut paint = Paint::default();
    paint.set_color(colour);
    paint.set_anti_alias(true);
    canvas.draw_rect(skia_safe::Rect::from_xywh(place[0], place[1], place[2], place[3]), &paint);
}
