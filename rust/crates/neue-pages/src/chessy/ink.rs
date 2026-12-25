//! Chessy's marks (`ChessyInk.kt`): Ai's shapes placed round her, each with a sticker border so it reads on paper and on
//! ink, and filled with the cards' own foil, every one a small sheet of it. The blush stays pink: it is her cheeks, not a
//! symbol. Her colours are her art, and Neue UI's law names this file for them.

use neue_core::ai::avatar::avatar_marks::{MarkInk, MarkShape};
use neue_core::ai::avatar::avatar_rig::Mark;
use neue_kit::tokens::Colors;
use skia_safe::canvas::SaveLayerRec;
use skia_safe::gradient_shader::{Flags, GradientShaderColors};
use skia_safe::{
    BlendMode, Canvas, ClipOp, Color, IRect, Image, Paint, PaintCap, PaintJoin, PaintStyle, Path, PathBuilder, Pixmap,
    Point, RRect, Rect, RoundOut, TileMode, color_filters, gradient_shader, surfaces,
};

use super::pen::{at, faded, filled, line, sized};
use crate::foil;

pub(super) const VIOLET: Color = Color::from_rgb(0x9A, 0x76, 0xDA);
pub(super) const PINK: Color = Color::from_rgb(0xF0, 0x8D, 0xB8);
const PLUM: Color = Color::from_rgb(0x3B, 0x2C, 0x4D);
const PAPER: Color = Color::WHITE;
/// Her box: lilac on white, plum words.
pub(super) const LILAC: Color = Color::from_rgb(0xC6, 0xAE, 0xF2);
const LILAC_DEEP: Color = Color::from_rgb(0xB5, 0x9C, 0xEC);
/// Words laid out and not yet typed.
pub(super) const UNTYPED: Color = Color::TRANSPARENT;
pub(super) const WORDS: Color = Color::from_rgb(0x2B, 0x1E, 0x40);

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
pub(super) fn marks(canvas: &Canvas, list: &[Mark], [s, ox, oy]: [f32; 3], light: (f32, f32)) {
    if list.is_empty() || s <= 0.0 {
        return;
    }
    let step = |v: f32| (v * LIGHT_STEPS).round_ties_even() / LIGHT_STEPS;
    let light = (step(light.0), step(light.1));
    let white = (5.5 * s * 3.0).clamp(2.5, 7.0);
    SHAPES.with(|shapes| {
        for (border, over) in [(white, Some(PAPER)), (white * 0.45, Some(PLUM)), (0.0, None)] {
            for m in list {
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

/// Hearts and sparkles of the petting mode and the hearts of her fondness, each at its own place in pixels (`particles`).
pub(super) fn particles(canvas: &Canvas, list: &[Mark], light: (f32, f32)) {
    marks(canvas, list, [1.0, 0.0, 0.0], light);
}

/// A steady number in 0 to 1 for a moment and a salt: the same glitch for the same moment (`ChessyInk.hash`).
pub(super) fn hash(a: i32, b: i32) -> f32 {
    let h = a.wrapping_mul(374_761_393).wrapping_add(b.wrapping_mul(668_265_263));
    let h = (h ^ (h.cast_unsigned() >> 13).cast_signed()).wrapping_mul(1_274_126_177);
    let h = h.cast_unsigned() ^ (h.cast_unsigned() >> 16);
    (h % 100_000) as f32 / 100_000.0
}

/// The box behind her words, `size` pixels at the canvas' corner (`sayBox`): a soft lilac glow, a lilac sticker's edge, white
/// and a lilac line; round but at one corner.
pub(super) fn say_box(canvas: &Canvas, (w, h): (f32, f32), px: f32) {
    let shape = |x: f32, y: f32| {
        let (round, small) = (Point::new(18.0 * px, 18.0 * px), Point::new(6.0 * px, 6.0 * px));
        RRect::new_rect_radii(sized(x, y, w, h), &[round, round, round, small])
    };
    let own = shape(0.0, 0.0);
    for k in [3.0, 2.0, 1.0] {
        canvas.draw_rrect(own, &line(at(LILAC, 0.1), 2.0 * px + k * 5.0 * px));
    }
    canvas.draw_rrect(shape(4.0 * px, 5.0 * px), &filled(LILAC_DEEP));
    canvas.draw_rrect(own, &filled(PAPER));
    canvas.draw_rrect(own, &line(LILAC, 2.0 * px));
}

/// The caret in it.
pub(super) fn caret(canvas: &Canvas, place: Rect) {
    canvas.draw_rect(place, &filled(LILAC));
}

/// Her aura (`chessyAura`) round what `draws` draws in a box `size` pixels at the canvas' corner, at `t` seconds: two copies of
/// her in violet and pink that slip to either side and now and then tear, over a glow that breathes, then she herself.
pub(super) fn aura(canvas: &Canvas, (w, h): (f32, f32), t: f32, draws: &dyn Fn(&Canvas)) {
    glow(canvas, (w, h), t);
    for ghost in ghosts((w, h), t) {
        let saved = canvas.save();
        canvas.save_layer(&SaveLayerRec::default().bounds(&ghost.round).paint(&ghost.paint));
        canvas.translate((ghost.off, 0.0));
        if let Some(tear) = ghost.tear {
            canvas.clip_rect(tear, ClipOp::Intersect, true);
        }
        draws(canvas);
        canvas.restore_to_count(saved);
    }
    draws(canvas);
}

/// The same round `her`, drawn already as she stands on the screen: her copies slip by whole pixels of it.
pub(super) fn aura_of(canvas: &Canvas, (w, h): (f32, f32), t: f32, her: &Printed) {
    glow(canvas, (w, h), t);
    let on = canvas.local_to_device_as_3x3();
    for ghost in ghosts((w, h), t) {
        let saved = canvas.save();
        canvas.clip_rect(ghost.round, ClipOp::Intersect, false);
        if let Some(tear) = ghost.tear {
            canvas.clip_rect(tear.with_offset((ghost.off, 0.0)), ClipOp::Intersect, true);
        }
        let by = on.map_vector((ghost.off, 0.0));
        her.put(canvas, (by.x.round(), by.y.round()), Some(&ghost.paint));
        canvas.restore_to_count(saved);
    }
    canvas.save();
    her.put(canvas, (0.0, 0.0), None);
    canvas.restore();
}

/// Her as she stands on the screen, and where its corner is there, in pixels.
pub(super) struct Printed {
    image: Image,
    at: (i32, i32),
    /// Where in the picture anything of her is: no more than half of it, most often.
    shown: IRect,
}

impl Printed {
    /// What `draws` draws in a box `size` pixels at the corner of `canvas`, as large as anything of it is on the screen and a
    /// little beyond, for her copies to slip into it. None where it is not drawn pixel by pixel in memory, or is seen aslant.
    pub fn of(canvas: &Canvas, (w, h): (f32, f32), draws: &dyn Fn(&Canvas)) -> Option<Self> {
        let on = canvas.local_to_device_as_3x3();
        if canvas.peek_pixels().is_none() || on.has_perspective() {
            return None;
        }
        // Her marks stand out round her.
        let around = Rect::new(-w * 0.5, -w * 0.5, w * 1.5, h + w * 0.5);
        let slips = (w * SLIPS).ceil() as i32;
        let seen = canvas.device_clip_bounds()?.with_outset((slips, slips));
        let within: IRect = on.map_rect(around).0.round_out();
        let place = IRect::intersect(&within, &seen)?;
        let mut surface = surfaces::raster_n32_premul(place.size())?;
        surface.canvas().translate((-place.left, -place.top)).concat(&on);
        draws(surface.canvas());
        let shown = surface.peek_pixels().map_or(IRect::from_size(place.size()), |pixels| drawn_in(&pixels));
        Some(Printed { image: surface.image_snapshot(), at: (place.left, place.top), shown })
    }

    /// Her put down `x` and `y` whole pixels of the screen from where she stands, and nothing done where there is none of her.
    fn put(&self, canvas: &Canvas, (x, y): (f32, f32), paint: Option<&Paint>) {
        canvas.reset_matrix();
        canvas.translate((self.at.0 as f32 + x, self.at.1 as f32 + y));
        canvas.clip_rect(Rect::from_irect(self.shown), ClipOp::Intersect, false);
        canvas.draw_image(&self.image, (0.0, 0.0), paint);
    }
}

/// The least of `pixels` that holds every one of them that is not clear.
fn drawn_in(pixels: &Pixmap) -> IRect {
    let (wide, high) = (pixels.width() as usize, pixels.height() as usize);
    let Some(bytes) = pixels.bytes() else { return IRect::from_wh(pixels.width(), pixels.height()) };
    let line = |y: usize| &bytes[y * pixels.row_bytes()..][..wide * 4];
    let clear = |part: &[u8]| part.iter().fold(0, |all, byte| all | byte) == 0;
    let Some(top) = (0..high).find(|y| !clear(line(*y))) else { return IRect::default() };
    let foot = (top..high).rfind(|y| !clear(line(*y))).unwrap_or(top) + 1;
    // Each line is read only as far as where one before it begins, and from where one before it ends.
    let (mut left, mut right) = (wide, 0);
    for y in top..foot {
        let line = line(y);
        if let Some(x) = line[..left * 4].chunks_exact(4).position(|p| p != [0; 4]) {
            left = x;
        }
        if let Some(x) = line[right * 4..].chunks_exact(4).rposition(|p| p != [0; 4]) {
            right += x + 1;
        }
    }
    IRect::new(left as i32, top as i32, right as i32, foot as i32)
}

/// The farthest a copy of her slips, a part of her width.
const SLIPS: f32 = 0.082;

/// A copy of her in one colour: how it is put down, how far to the side, what of it is seen while it tears, and where at all.
struct Ghost {
    paint: Paint,
    off: f32,
    tear: Option<Rect>,
    round: Rect,
}

fn ghosts((w, h): (f32, f32), t: f32) -> [Ghost; 2] {
    let slot = (t * 12.0).floor() as i32;
    [(0, VIOLET, 1.0f32), (1, PINK, -1.0)].map(|(i, tint, way)| {
        let tears = hash(slot, 40 + i) < 0.45;
        let mut paint = Paint::default();
        paint.set_alpha_f(if tears { 0.9 } else { 0.62 });
        paint.set_color_filter(color_filters::blend(tint, BlendMode::SrcIn));
        Ghost {
            paint,
            off: way * w * (0.022 + hash(slot, 50 + i) * if tears { 0.06 } else { 0.022 }),
            tear: tears.then(|| {
                let top = hash(slot, 60 + i) * 0.75 * h;
                sized(0.0, top, w, (0.12 + hash(slot, 70 + i) * 0.3) * h)
            }),
            round: Rect::new(-w * 0.2, -w * 0.2, w * 1.2, h + w * 0.2),
        }
    })
}

/// The glow behind her, breathing.
fn glow(canvas: &Canvas, (w, h): (f32, f32), t: f32) {
    let breath = 0.75 + 0.25 * (t * 2.4).sin();
    let radius = w.min(h) * 0.62;
    let middle = Point::new(w / 2.0, h / 2.0);
    let colours = [at(VIOLET, 0.5 * breath), at(PINK, 0.24 * breath), Color::TRANSPARENT];
    let mut glow = filled(Color::BLACK);
    glow.set_shader(gradient_shader::radial(
        middle,
        radius,
        GradientShaderColors::Colors(&colours),
        Some(&[0.0, 0.6, 1.0][..]),
        TileMode::Clamp,
        Flags::INTERPOLATE_COLORS_IN_PREMUL,
        None,
    ));
    canvas.draw_circle(middle, radius, &glow);
}

/// The paw's toes: where each sits, in dp from the touch, and how it leans.
const TOES: [[f32; 3]; 4] = [[-8.4, -3.4, -24.0], [-3.1, -7.6, -8.0], [3.1, -7.6, 8.0], [8.4, -3.4, 24.0]];

/// The petting mode's own pointer (`drawPaw`): a soft paw, paper with an ink edge so it reads on her and on paper, her pink in
/// its beans, its middle on the point it touches; pressed, it squashes onto her a little. `px` pixels a dp.
pub fn paw(canvas: &Canvas, (x, y): (f32, f32), px: f32, pressed: bool, look: &Colors, alpha: f32) {
    let (wide, high) = if pressed { (1.08, 0.86) } else { (1.0, 1.0) };
    let [paper, ink] = [look.paper, look.ink].map(|c| faded(c, alpha));
    let (bean, edge) = (filled(at(PINK, 0.9 * alpha)), line(ink, 1.4));
    let saved = canvas.save();
    canvas.translate((x, y));
    canvas.scale((wide * px, high * px));
    // The pad: wide at the heel, three soft lobes along its top.
    let mut pad = PathBuilder::new();
    pad.move_to((-6.6, 4.2));
    for [a, b, c] in [
        [(-7.6, 1.2), (-4.6, -1.6), (-2.2, -0.9)],
        [(-1.2, -1.8), (1.2, -1.8), (2.2, -0.9)],
        [(4.6, -1.6), (7.6, 1.2), (6.6, 4.2)],
        [(5.8, 7.4), (2.6, 8.2), (0.0, 7.0)],
        [(-2.6, 8.2), (-5.8, 7.4), (-6.6, 4.2)],
    ] {
        pad.cubic_to(a, b, c);
    }
    pad.close();
    let pad = pad.detach();
    canvas.draw_path(&pad, &filled(paper));
    canvas.draw_path(&pad, &edge);
    canvas.draw_oval(sized(-3.8, 1.2, 7.6, 4.4), &bean);
    for [tx, ty, leans] in TOES {
        let straight = canvas.save();
        canvas.rotate(leans, Some(Point::new(tx, ty)));
        canvas.draw_oval(sized(tx - 2.4, ty - 3.0, 4.8, 6.0), &filled(paper));
        canvas.draw_oval(sized(tx - 2.4, ty - 3.0, 4.8, 6.0), &edge);
        canvas.draw_oval(sized(tx - 1.25, ty - 1.6, 2.5, 3.2), &bean);
        canvas.restore_to_count(straight);
    }
    canvas.restore_to_count(saved);
}

/// Where a finger pets her (`touchRing`): a ring of her lilac round it, large enough to show round a fingertip, a soft wash
/// inside, a little smaller while it is `pressed`, 0 to 1.
pub(super) fn touch_ring(canvas: &Canvas, middle: (f32, f32), px: f32, pressed: f32) {
    let r = (36.0 - 6.0 * pressed) * px;
    canvas.draw_circle(middle, r, &filled(at(LILAC, 0.16)));
    canvas.draw_circle(middle, r, &line(at(LILAC_DEEP, 0.9), 2.5 * px));
    canvas.draw_circle(middle, r + 2.0 * px, &line(at(PAPER, 0.8), 1.2 * px));
}

/// The ripple of a touch landing on her (`touchRipple`): a ring widening and fading over its `age`, 0 to 1.
pub(super) fn touch_ripple(canvas: &Canvas, middle: (f32, f32), px: f32, age: f32) {
    let k = age.clamp(0.0, 1.0);
    canvas.draw_circle(middle, (16.0 + 44.0 * k) * px, &line(at(PINK, 0.7 * (1.0 - k)), (3.0 - 2.0 * k) * px));
}

/// A paw print a stroke leaves (`touchPrint`), turned the way it went and fading over its `age`, 0 to 1.
pub(super) fn touch_print(canvas: &Canvas, middle: (f32, f32), (turned, px): (f32, f32), age: f32, look: &Colors) {
    let saved = canvas.save();
    canvas.rotate(turned, Some(middle.into()));
    paw(canvas, middle, px * 0.8, false, look, 0.75 * (1.0 - age.clamp(0.0, 1.0)));
    canvas.restore_to_count(saved);
}

#[cfg(test)]
mod tests {
    use super::super::pen::{Pen, sheet};
    use super::*;
    use neue_kit::tokens::Look;

    #[test]
    fn her_paw_and_what_a_finger_leaves_are_kotlins() {
        let place =
            [(MarkShape::Heart, 100.0, 120.0), (MarkShape::Star, 280.0, 140.0), (MarkShape::Heart, 200.0, 300.0)];
        let flying: Vec<Mark> = place
            .into_iter()
            .zip([0u8, 1, 2])
            .map(|((shape, x, y), i)| {
                let i = f32::from(i);
                Mark { shape, x, y, rot: i * 30.0, scale: 26.0 + i * 8.0, alpha: 1.0 - i * 0.2 }
            })
            .collect();
        for (word, look) in [("light", Look::Light), ("dark", Look::Dark)] {
            let cells: [&dyn Fn(&Pen<'_>); 6] = [
                &|pen| paw(pen.canvas, (200.0, 200.0), 8.0, false, &pen.colours, 1.0),
                &|pen| paw(pen.canvas, (200.0, 200.0), 8.0, true, &pen.colours, 1.0),
                &|pen| {
                    touch_print(pen.canvas, (120.0, 120.0), (40.0, 4.0), 0.2, &pen.colours);
                    touch_print(pen.canvas, (280.0, 280.0), (-70.0, 4.0), 0.7, &pen.colours);
                },
                &|pen| {
                    touch_ripple(pen.canvas, (100.0, 200.0), 2.0, 0.1);
                    touch_ripple(pen.canvas, (280.0, 200.0), 2.0, 0.6);
                },
                &|pen| {
                    touch_ring(pen.canvas, (110.0, 200.0), 2.0, 0.0);
                    touch_ring(pen.canvas, (290.0, 200.0), 2.0, 1.0);
                },
                &|pen| particles(pen.canvas, &flying, (0.3, -0.2)),
            ];
            sheet::held(&format!("chessy-touch-{word}"), look, &cells);
        }
    }

    #[test]
    fn where_she_is_in_a_picture_is_found_to_the_pixel() {
        let found = |dots: &[(i32, i32)]| {
            let mut surface = surfaces::raster_n32_premul((9, 7)).expect("a surface");
            for (x, y) in dots {
                // The faintest there is.
                let faint = filled(Color::from_argb(1, 255, 255, 255));
                surface.canvas().draw_rect(Rect::from_xywh(*x as f32, *y as f32, 1.0, 1.0), &faint);
            }
            drawn_in(&surface.peek_pixels().expect("its pixels"))
        };
        assert_eq!(found(&[(4, 3)]), IRect::new(4, 3, 5, 4));
        assert_eq!(found(&[(5, 1), (2, 3), (7, 4), (3, 5)]), IRect::new(2, 1, 8, 6));
        assert_eq!(found(&[(0, 0), (8, 6)]), IRect::new(0, 0, 9, 7));
        assert!(found(&[]).is_empty());
    }

    #[test]
    fn put_down_where_she_is_alone_not_a_pixel_of_her_aura_is_changed() {
        neue_kit::fonts::draws_its_fastest();
        let mut surface = surfaces::raster_n32_premul((400, 300)).expect("a surface");
        let mut painted = |t: f32, turned: f32, whole: bool| {
            let canvas = surface.canvas();
            canvas.reset_matrix().clear(Color::from_rgb(200, 90, 30));
            canvas.translate((130.5, 60.25)).rotate(turned, None);
            // Lines whose edges are mixed, to one side of her box, and one mark outside it.
            let her = |canvas: &Canvas| {
                canvas.draw_oval(Rect::new(31.3, 20.6, 90.2, 170.9), &filled(Color::from_rgb(120, 60, 200)));
                canvas.draw_circle((-20.4, 40.0), 5.3, &line(Color::from_argb(90, 20, 200, 90), 1.7));
            };
            let mut print = Printed::of(canvas, (150.0, 190.0), &her).expect("drawn in memory");
            if whole {
                print.shown = IRect::from_size(print.image.dimensions());
            } else {
                assert!(print.shown.width() * 2 < print.image.width(), "{:?}", print.shown);
            }
            aura_of(canvas, (150.0, 190.0), t, &print);
            surface.peek_pixels().expect("its pixels").bytes().expect("bytes").to_vec()
        };
        for i in 0..36_u8 {
            let (t, turned) = (f32::from(i) / 12.0, f32::from(i % 5) * 7.0);
            assert!(painted(t, turned, false) == painted(t, turned, true), "at {t}");
        }
    }
}
