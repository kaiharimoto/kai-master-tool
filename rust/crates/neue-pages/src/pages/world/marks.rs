//! A window's own marks (`WindowFrame.kt`'s bar, edge and snap outline, `DeskAvatar.kt`'s ring and its plate's edge; NEUE-UI
//! §12), content the look's law names this file for: the bar's ink, one ink line just outside a window's body, the dashes where
//! a held window will land, and the square that breathes round Ai while it waits on the person.

use std::rc::Rc;

use neue_kit::layout::{Modifier, Painter, Rect};
use skia_safe::{Canvas, Color, Paint, PaintStyle, PathEffect};

fn stroke(colour: Color, width: f32) -> Paint {
    let mut paint = Paint::default();
    paint.set_color(colour);
    paint.set_anti_alias(true);
    paint.set_style(PaintStyle::Stroke);
    paint.set_stroke_width(width);
    paint
}

/// `r` with each side `out` pixels further out.
fn round(r: Rect, out: f32) -> skia_safe::Rect {
    skia_safe::Rect::from_xywh(r.x as f32, r.y as f32, r.width as f32, r.height as f32).with_outset((out, out))
}

/// A window's edge: a dp of ink just outside its body, so the ground under the body never covers it.
pub(super) fn edge(ink: Color, density: f32) -> Modifier {
    Modifier::Draw(Painter::still(Rc::new(move |canvas: &Canvas, r: Rect| {
        canvas.draw_rect(round(r, density / 2.0), &stroke(ink, density));
    })))
}

/// A window's bar: ink, in front and behind alike.
pub(super) fn bar(ink: Color) -> Modifier {
    Modifier::Draw(Painter::still(Rc::new(move |canvas: &Canvas, r: Rect| {
        let mut paint = Paint::default();
        paint.set_color(ink);
        paint.set_anti_alias(true);
        canvas.draw_rect(round(r, 0.0), &paint);
    })))
}

/// `SnapOutline`: dashes of 6 dp, 4 dp apart.
pub(super) fn snap(ink: Color, density: f32) -> Modifier {
    Modifier::Draw(Painter::still(Rc::new(move |canvas: &Canvas, r: Rect| {
        let mut paint = stroke(ink, density);
        paint.set_path_effect(PathEffect::dash(&[6.0 * density, 4.0 * density], 0.0));
        canvas.draw_rect(round(r, -0.5), &paint);
    })))
}

/// The plate's border, `Modifier.border(1.dp)`: a dp of ink inside its own edge, in whole pixels, as Compose makes it.
pub(super) fn border(ink: Color, density: f32) -> Modifier {
    let density = density.ceil();
    Modifier::Draw(Painter::still(Rc::new(move |canvas: &Canvas, r: Rect| {
        canvas.draw_rect(round(r, -density / 2.0), &stroke(ink, density));
    })))
}

/// `WaitingRing`: a square `side` pixels round the middle of its box, `breath` of the way out, an ink line edged in paper so
/// it reads on a bar's ink as on the page.
pub(super) fn ring((ink, paper): (Color, Color), side: f32, breath: f32, density: f32) -> Modifier {
    Modifier::Draw(Painter::still(Rc::new(move |canvas: &Canvas, r: Rect| {
        let at = (r.width as f32 - side) / 2.0;
        let square = skia_safe::Rect::from_xywh(r.x as f32 + at, r.y as f32 + at, side, side);
        canvas.draw_rect(square, &stroke(paper, 3.5 * density));
        let mut line = stroke(ink, 1.5 * density);
        line.set_alpha_f(f32::from(ink.a()) / 255.0 * (1.0 - 0.45 * breath));
        canvas.draw_rect(square, &line);
    })))
}
