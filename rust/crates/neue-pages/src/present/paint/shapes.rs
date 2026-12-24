//! A slide's colours, fills, lines, outlines and shadows (`SlidePaint.kt`).

use std::f32::consts::PI;

use neue_core::present::present_model::{Element, Fill, Stroke};
use neue_core::present::themes::{self, Theme, slide_color};
use skia_safe::gradient_shader::{self, Flags};
use skia_safe::{
    BlurStyle, Canvas, Color, MaskFilter, Paint, PaintCap, PaintJoin, PaintStyle, Path, PathBuilder, PathDirection,
    PathEffect, RRect, Rect, TileMode,
};

/// Kotlin's `Color(argb)`.
pub fn colour(argb: i64) -> Color {
    Color::new(argb as u32)
}

/// `Color.toArgb()`.
pub fn argb(colour: Color) -> u32 {
    u32::from_be_bytes([colour.a(), colour.r(), colour.g(), colour.b()])
}

/// `ctx.color(value)`: none when it is no colour.
pub fn read(value: &str, theme: &Theme) -> Option<Color> {
    slide_color::argb(Some(value), theme).map(colour)
}

/// `ctx.color(value, fallback)`: black where neither is one.
pub fn or(value: Option<&str>, fallback: &str, theme: &Theme) -> Color {
    value.and_then(|value| read(value, theme)).or_else(|| read(fallback, theme)).unwrap_or(Color::BLACK)
}

/// `copy(alpha = …)`.
pub fn faded(colour: Color, alpha: f32) -> Color {
    colour.with_a((alpha.clamp(0.0, 1.0) * 255.0 + 0.5) as u8)
}

/// A paint that fills with one colour.
pub fn ink(colour: Color) -> Paint {
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_color(colour);
    paint
}

/// A line of `width`, its corners as Skia makes them.
pub fn line(colour: Color, width: f32) -> Paint {
    let mut paint = ink(colour);
    paint.set_style(PaintStyle::Stroke);
    paint.set_stroke_width(width);
    paint
}

/// A paint that runs through `stops`: from `from` to `to`, or out from `from` as far as `out`.
fn gradient(stops: &[Color], from: (f32, f32), to: (f32, f32), out: Option<f32>) -> Paint {
    let mut paint = ink(Color::BLACK);
    let mixed = Flags::INTERPOLATE_COLORS_IN_PREMUL;
    let shader = match out {
        Some(radius) => gradient_shader::radial(from, radius, stops, None, TileMode::Clamp, mixed, None),
        None => gradient_shader::linear((from, to), stops, None, TileMode::Clamp, mixed, None),
    };
    paint.set_shader(shader);
    paint
}

/// `brushOf(fill, size)`: what fills a box of `w` by `h`.
pub fn brush(fill: &Fill, theme: &Theme, w: f32, h: f32) -> Paint {
    let mut stops: Vec<Color> = fill.stops.iter().filter_map(|stop| read(stop, theme)).collect();
    if stops.is_empty() {
        stops.push(or(Some(&fill.color), "@surface", theme));
    }
    let middle = (w / 2.0, h / 2.0);
    match fill.kind.as_str() {
        Fill::LINEAR if stops.len() > 1 => {
            let a = fill.angle * PI / 180.0;
            let r = w.max(h) / 2.0;
            let at = |side: f32| (middle.0 + side * a.cos() * r, middle.1 + side * a.sin() * r);
            gradient(&stops, at(-1.0), at(1.0), None)
        }
        Fill::RADIAL if stops.len() > 1 => gradient(&stops, middle, middle, Some(w.max(h) * 0.7)),
        _ => ink(stops[0]),
    }
}

/// The theme's own background (`Background`, `drawThemeBackground`), for a slide with none.
pub fn background(theme: &Theme, w: f32, h: f32) -> Paint {
    let from = or(Some("@bg"), "#000000", theme);
    match &theme.background_to {
        Some(to) => gradient(&[from, or(Some(to), "#000000", theme)], (0.0, 0.0), (w * 0.4, h), None),
        None => ink(from),
    }
}

/// `strokeOf(stroke)`, in `colour`.
pub fn stroke(edge: &Stroke, colour: Color) -> Paint {
    stroke_at(edge, colour, 1.0)
}

/// `strokeOf(stroke, s)`: the same, `s` pixels to the slide's unit.
pub fn stroke_at(edge: &Stroke, colour: Color, s: f32) -> Paint {
    let wide = edge.width * s;
    let mut paint = line(colour, wide.max(1.0));
    paint.set_stroke_cap(PaintCap::Round);
    paint.set_stroke_join(PaintJoin::Round);
    let dashes = match edge.dash.as_str() {
        Stroke::DASH_DASHED => Some([wide * 4.0, wide * 3.0]),
        Stroke::DASH_DOTTED => Some([wide * 0.1, wide * 2.5]),
        _ => None,
    };
    if let Some(dashes) = dashes {
        paint.set_path_effect(PathEffect::dash(&dashes, 0.0));
    }
    paint
}

/// `slideShadow(path, color, blur)`: a soft shadow or a glow.
pub fn shadow(canvas: &Canvas, path: &Path, colour: Color, blur: f32) {
    if colour.a() == 0 {
        return;
    }
    let mut paint = ink(colour);
    if blur > 0.5 {
        paint.set_mask_filter(MaskFilter::blur(BlurStyle::Normal, blur / 2.0, true));
    }
    canvas.draw_path(path, &paint);
}

/// A box with its corners rounded by `corner`, square where that is nothing.
pub fn rounded(w: f32, h: f32, corner: f32) -> RRect {
    RRect::new_rect_xy(Rect::from_wh(w, h), corner, corner)
}

/// A star's `point`th corner of ten, its tips and the notches between them by turns.
fn star(point: u8, w: f32, h: f32) -> (f32, f32) {
    let reach = if point.is_multiple_of(2) { 0.5 } else { 0.21 };
    let turned = -std::f64::consts::FRAC_PI_2 + f64::from(point) * std::f64::consts::PI / 5.0;
    let across = (turned.cos() * reach * f64::from(w)) as f32;
    let down = (turned.sin() * reach * f64::from(h)) as f32;
    (w / 2.0 + across, h / 2.0 + down + h * 0.04)
}

/// A round box, begun and turned as Compose does, which is where its dashes fall.
pub fn round_box(path: &mut PathBuilder, r: RRect) {
    path.add_rrect(r, Some(PathDirection::CCW), Some(6));
}

/// An oval, begun and turned as Compose does.
pub fn oval(path: &mut PathBuilder, r: Rect) {
    path.add_oval(r, Some(PathDirection::CCW), Some(1));
}

/// `shapePath(kind, w, h, corner)`: a shape's outline.
pub fn outline(kind: &str, w: f32, h: f32, corner: f32) -> Path {
    let mut path = PathBuilder::new();
    let mut through = |points: &[(f32, f32)], close: bool| {
        for (i, point) in points.iter().enumerate() {
            if i == 0 {
                path.move_to(*point);
            } else {
                path.line_to(*point);
            }
        }
        if close {
            path.close();
        }
    };
    match kind {
        Element::SHAPE_ROUNDED => {
            round_box(&mut path, rounded(w, h, corner.min(w.min(h) / 2.0)));
        }
        Element::SHAPE_ELLIPSE => {
            oval(&mut path, Rect::from_wh(w, h));
        }
        Element::SHAPE_TRIANGLE => through(&[(w / 2.0, 0.0), (w, h), (0.0, h)], true),
        Element::SHAPE_DIAMOND => through(&[(w / 2.0, 0.0), (w, h / 2.0), (w / 2.0, h), (0.0, h / 2.0)], true),
        Element::SHAPE_STAR => {
            let points: Vec<(f32, f32)> = (0..10_u8).map(|point| star(point, w, h)).collect();
            through(&points, true);
        }
        Element::SHAPE_CHEVRON => {
            let d = (w * 0.35).min(h * 0.5);
            through(&[(0.0, 0.0), (w - d, 0.0), (w, h / 2.0), (w - d, h), (0.0, h), (d, h / 2.0)], true);
        }
        Element::SHAPE_ARROW => {
            let neck = w - (w * 0.4).min(h);
            let shaft = h * 0.28;
            through(
                &[
                    (0.0, shaft),
                    (neck, shaft),
                    (neck, 0.0),
                    (w, h / 2.0),
                    (neck, h),
                    (neck, h - shaft),
                    (0.0, h - shaft),
                ],
                true,
            );
        }
        Element::SHAPE_CALLOUT => {
            let body = h - h * 0.22;
            round_box(&mut path, rounded(w, body, corner.max(16.0).min(body / 2.0)));
            path.move_to((w * 0.16, body - 1.0)).line_to((w * 0.1, h)).line_to((w * 0.32, body - 1.0)).close();
        }
        Element::SHAPE_LINE | Element::SHAPE_ARROW_LINE => through(&[(0.0, h / 2.0), (w, h / 2.0)], false),
        _ => {
            path.add_rect(Rect::from_wh(w, h), Some(PathDirection::CCW), None);
        }
    }
    path.detach()
}

/// `ShapeBlock`, but its words: a shape in a box of `w` by `h`.
pub fn shape(canvas: &Canvas, e: &Element, theme: &Theme, w: f32, h: f32) {
    // A flat theme keeps rounded boxes square; the ovals and stars a person drew stay.
    let path = outline(&e.shape, w, h, if theme.flat { 0.0 } else { e.corner });
    if e.shape != Element::SHAPE_LINE && e.shape != Element::SHAPE_ARROW_LINE {
        if let Some(under) = e.shadow.as_ref().filter(|_| !theme.flat) {
            canvas.save();
            canvas.translate((under.dx, under.dy));
            shadow(canvas, &path, or(Some(&under.color), "#66000000", theme), under.blur);
            canvas.restore();
        }
        if let Some(fill) = &e.fill {
            canvas.draw_path(&path, &brush(fill, theme, w, h));
        }
        if let Some(edge) = &e.stroke {
            canvas.draw_path(&path, &stroke(edge, or(Some(&edge.color), "@line", theme)));
        }
        return;
    }
    let plain = Stroke { color: "@line".to_string(), width: 6.0, ..Stroke::new() };
    let edge = e.stroke.as_ref().unwrap_or(&plain);
    let colour = or(Some(&edge.color), "@line", theme);
    canvas.draw_path(&path, &stroke(edge, colour));
    if e.shape == Element::SHAPE_ARROW_LINE {
        let head = (edge.width * 4.0).max(10.0);
        let (back, y) = (w - head * 1.4, h / 2.0);
        let mut tip = PathBuilder::new();
        tip.move_to((w, y)).line_to((back, y - head)).line_to((back, y + head)).close();
        canvas.draw_path(&tip.detach(), &ink(colour));
    }
}

/// How a highlighted card is shown (`if (theme.flat) OUTLINE else theme.highlight`).
pub fn highlight(theme: &Theme) -> &str {
    if theme.flat { themes::HIGHLIGHT_OUTLINE } else { &theme.highlight }
}

#[cfg(test)]
mod tests {
    use skia_safe::surfaces;

    use super::*;

    fn drawn(draw: &dyn Fn(&Canvas)) -> impl Fn(i32, i32) -> Color + use<> {
        let mut surface = surfaces::raster_n32_premul((200, 100)).expect("a surface");
        surface.canvas().clear(Color::WHITE);
        draw(surface.canvas());
        let image = surface.image_snapshot();
        move |x, y| image.peek_pixels().expect("pixels").get_color((x, y))
    }

    fn element(shape: &str) -> Element {
        Element { shape: shape.to_string(), ..Element::new("e", Element::SHAPE) }
    }

    #[test]
    fn a_colour_is_the_theme_s_the_person_s_or_the_fallback() {
        let theme = themes::of(themes::ARENA);
        assert_eq!(read("#102030", &theme), Some(Color::from_argb(255, 16, 32, 48)));
        assert_eq!(read("#80102030", &theme), Some(Color::from_argb(128, 16, 32, 48)));
        assert_eq!(read("@bg", &theme), read(theme.color("bg"), &theme));
        assert_eq!(read("no colour", &theme), None);
        assert_eq!(or(None, "@accent", &theme), read("@accent", &theme).expect("a colour"));
        assert_eq!(or(Some("?"), "?", &theme), Color::BLACK);
        assert_eq!(faded(Color::RED, 0.5).a(), 128);
        assert_eq!((faded(Color::RED, 9.0).a(), faded(Color::RED, -1.0).a()), (255, 0));
    }

    #[test]
    fn every_shape_stands_in_its_box() {
        for kind in Element::SHAPES {
            let path = outline(kind, 200.0, 100.0, 12.0);
            let b = path.compute_tight_bounds();
            assert!(b.left >= -0.1 && b.top >= -0.1 && b.right <= 200.1 && b.bottom <= 100.1, "{kind}: {b:?}");
            // A star's points do not reach the sides, and a line has no height.
            let full = if kind == Element::SHAPE_STAR { 0.94 } else { 0.999 };
            assert!(b.width() >= 200.0 * full, "{kind}: {b:?}");
        }
        assert!(outline("a later build's", 200.0, 100.0, 0.0).contains((1.0, 1.0)), "drawn as a box");
        let round = outline(Element::SHAPE_ROUNDED, 200.0, 100.0, 900.0);
        assert!(!round.contains((5.0, 5.0)) && round.contains((50.0, 1.0)), "never rounder than half its height");
        let arrow = outline(Element::SHAPE_ARROW, 200.0, 100.0, 0.0);
        assert!(arrow.contains((10.0, 50.0)) && !arrow.contains((10.0, 20.0)) && arrow.contains((125.0, 10.0)));
        let callout = outline(Element::SHAPE_CALLOUT, 200.0, 100.0, 0.0);
        assert!(callout.contains((25.0, 95.0)) && !callout.contains((150.0, 95.0)) && !callout.contains((1.0, 1.0)));
    }

    #[test]
    fn a_gradient_runs_the_way_it_is_turned() {
        let theme = themes::of(themes::ARENA);
        let fill = |kind: &str, angle: f32, stops: &[&str]| Fill {
            kind: kind.to_string(),
            angle,
            stops: stops.iter().map(ToString::to_string).collect(),
            ..Fill::solid("#00FF00")
        };
        let both = ["#000000", "#FFFFFF"];
        let at = |fill: &Fill, x: i32, y: i32| {
            let paint = brush(fill, &theme, 200.0, 100.0);
            drawn(&|canvas: &Canvas| {
                canvas.draw_paint(&paint);
            })(x, y)
        };
        let across = fill(Fill::LINEAR, 0.0, &both);
        assert!(at(&across, 2, 50).r() < 10 && at(&across, 197, 50).r() > 245);
        assert!((120..136).contains(&at(&across, 100, 5).r()));
        // Down: as far as the longer side's half each way, so the box shows its middle.
        let down = fill(Fill::LINEAR, 90.0, &both);
        assert!((60..70).contains(&at(&down, 5, 0).r()) && at(&down, 5, 99).r() > 185);
        let out = fill(Fill::RADIAL, 0.0, &both);
        assert!(at(&out, 100, 50).r() < 5 && at(&out, 197, 50).r() > 170);
        // One colour is no gradient, one nobody can read is left out, and with none it is the fill's own.
        assert_eq!(at(&fill(Fill::LINEAR, 0.0, &["#FF0000", "?"]), 5, 5), Color::RED);
        assert_eq!(at(&fill(Fill::RADIAL, 0.0, &[]), 5, 5), Color::GREEN);
        assert_eq!(at(&fill(Fill::SOLID, 0.0, &both), 5, 5), Color::BLACK);
    }

    #[test]
    fn a_flat_theme_has_square_corners_and_no_shadow() {
        let mut e = element(Element::SHAPE_ROUNDED);
        e.corner = 40.0;
        e.fill = Some(Fill::solid("#0000FF"));
        e.shadow =
            Some(neue_core::present::present_model::Shadow { color: "#FF000000".into(), blur: 0.0, dx: 0.0, dy: 20.0 });
        let on = |id: &str| {
            let theme = themes::of(id);
            drawn(&|canvas: &Canvas| shape(canvas, &e, &theme, 200.0, 60.0))
        };
        let (flat, deep) = (on(themes::PAPER), on(themes::ARENA));
        assert_eq!((flat(1, 1), flat(100, 70)), (Color::BLUE, Color::WHITE));
        assert_eq!((deep(1, 1), deep(100, 70), deep(100, 30)), (Color::WHITE, Color::BLACK, Color::BLUE));
    }

    #[test]
    fn a_line_with_no_colour_is_the_theme_s_and_an_arrow_has_a_head() {
        let theme = themes::of(themes::ARENA);
        let own = read("@line", &theme).expect("a colour");
        let (plain, arrow) = (element(Element::SHAPE_LINE), element(Element::SHAPE_ARROW_LINE));
        let plain = drawn(&|canvas: &Canvas| shape(canvas, &plain, &theme, 200.0, 100.0));
        let arrow = drawn(&|canvas: &Canvas| shape(canvas, &arrow, &theme, 200.0, 100.0));
        assert_eq!(arrow(170, 60), arrow(100, 50));
        assert_ne!(arrow(100, 50), Color::WHITE);
        assert_eq!((plain(170, 60), plain(100, 56)), (Color::WHITE, Color::WHITE));
        assert_eq!(plain(100, 50), if own.a() == 255 { own } else { plain(60, 50) });
    }
}
