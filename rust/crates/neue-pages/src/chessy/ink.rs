//! Chessy's marks (`ChessyInk.kt`): Ai's shapes placed round her, each with a sticker border so it reads on paper and on
//! ink, and filled with the cards' own foil, every one a small sheet of it. The blush stays pink: it is her cheeks, not a
//! symbol. Her colours are her art, and Neue UI's law names this file for them.

use neue_core::ai::avatar::avatar_marks::{MarkInk, MarkShape};
use neue_core::ai::avatar::avatar_rig::MarkList;
use skia_safe::canvas::SaveLayerRec;
use skia_safe::{BlendMode, Canvas, Color, Paint, PaintCap, PaintJoin, PaintStyle, Path, Rect};

use crate::foil;

const VIOLET: Color = Color::from_rgb(0x9A, 0x76, 0xDA);
const PINK: Color = Color::from_rgb(0xF0, 0x8D, 0xB8);
const PLUM: Color = Color::from_rgb(0x3B, 0x2C, 0x4D);
const PAPER: Color = Color::WHITE;

/// How finely the foil's light moves: twenty steps a unit (`LIGHT_STEPS`).
const LIGHT_STEPS: f32 = 20.0;

/// A mark's paths, the width of each line (0 for a filled one), and the most it reaches either way.
struct Shape {
    parts: Vec<(Path, f32)>,
    long: f32,
}

thread_local! {
    static SHAPES: Vec<Shape> = MarkShape::ENTRIES.map(shape).into();
}

fn shape(of: MarkShape) -> Shape {
    let read = |d: &str| Path::from_svg(d).expect("a mark's own path");
    let parts: Vec<(Path, f32)> = of.parts().iter().map(|p| (read(&p.d), p.stroke)).collect();
    // As Kotlin grows it: every part's line widens what is there so far.
    let mut bounds = *parts[0].0.bounds();
    for (path, stroke) in &parts {
        let b = path.bounds();
        bounds = Rect::new(
            bounds.left.min(b.left),
            bounds.top.min(b.top),
            bounds.right.max(b.right),
            bounds.bottom.max(b.bottom),
        );
        bounds.outset((*stroke, *stroke));
    }
    Shape { parts, long: bounds.width().max(bounds.height()) }
}

/// One mark's paths in `colour`: `s` pixels a sheet pixel, `k` a mark's own unit, `border` pixels wide round it.
fn fill(canvas: &Canvas, shape: &Shape, (colour, alpha): (Color, f32), (s, k): (f32, f32), border: f32) {
    let mut paint = Paint::default();
    paint.set_anti_alias(true).set_color(colour).set_alpha_f(alpha).set_stroke_join(PaintJoin::Round);
    let mut line = paint.clone();
    line.set_style(PaintStyle::Stroke);
    for (path, stroke) in &shape.parts {
        if *stroke == 0.0 {
            canvas.draw_path(path, &paint);
            if border > 0.0 {
                canvas.draw_path(path, line.set_stroke_width(border / k).set_stroke_cap(PaintCap::Butt));
            }
        } else {
            line.set_stroke_width((stroke * 3.0 * s + border) / k).set_stroke_cap(PaintCap::Round);
            canvas.draw_path(path, &line);
        }
    }
}

/// A run of marks placed in sheet pixels, drawn as her sheet is fitted: all of them white and wide, then plum, then each
/// filled with foil lit from `light`. Borders are in the screen's pixels, so a small Chessy keeps a sticker that reads.
pub(super) fn marks(canvas: &Canvas, list: &MarkList, [s, ox, oy]: [f32; 3], light: (f32, f32)) {
    if list.marks().is_empty() || s <= 0.0 {
        return;
    }
    let step = |v: f32| (v * LIGHT_STEPS).round_ties_even() / LIGHT_STEPS;
    let light = (step(light.0), step(light.1));
    let white = (5.5 * s * 3.0).clamp(2.5, 7.0);
    SHAPES.with(|shapes| {
        for (border, over) in [(white, Some(PAPER)), (white * 0.45, Some(PLUM)), (0.0, None)] {
            for m in list.marks() {
                let at = MarkShape::ENTRIES.iter().position(|e| *e == m.shape).unwrap_or_default();
                let shape = &shapes[at];
                let k = s * m.scale;
                let (cx, cy) = (ox + m.x * s, oy + m.y * s);
                let foiled = over.is_none() && m.shape != MarkShape::Blush && foil::available();
                let own = if m.shape.ink() == MarkInk::Eye { VIOLET } else { PINK };
                let colour = if foiled { Color::BLACK } else { over.unwrap_or(own) };
                // Whole pixels, so the sheet's size holds still while the mark does.
                let r = (shape.long * k * 0.75 + 2.0).ceil();
                let sheet = Rect::new(cx - r, cy - r, cx + r, cy + r);
                let saved = canvas.save();
                if foiled {
                    canvas.save_layer(&SaveLayerRec::default().bounds(&sheet));
                }
                let turned = canvas.save();
                canvas.translate((cx, cy));
                canvas.rotate(m.rot, None);
                canvas.scale((k, k));
                fill(canvas, shape, (colour, m.alpha), (s, k), border);
                canvas.restore_to_count(turned);
                if foiled {
                    // The sheet is the mark's own size, so its whole rainbow crosses it, and is kept only where the mark is.
                    canvas.translate((sheet.left, sheet.top));
                    foil::sheet(canvas, (sheet.width(), sheet.height()), light, BlendMode::SrcIn);
                }
                canvas.restore_to_count(saved);
            }
        }
    });
}
