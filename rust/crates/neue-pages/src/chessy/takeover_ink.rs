//! The takeover's colour (`TakeoverInk.kt`; kai, 2026-10): the one moment the app breaks every rule of its look on purpose, so
//! its colours, its gradients and its glitches live here, in a file the law names. The live app slips and tears with its
//! colours split, static crawls over it, a red glow breathes in from the edges, warning windows pile up red and see-through,
//! her heads pop in with their colours split, and once Ai is back the frame it holds her in glitches with what it contains.
//! What Ai has won back is never touched.
//!
//! Everything is a function of the clock: the same moment is the same picture.

use neue_core::ai::chessy::takeover::{self as film, Sign, Warning, rnd};
use neue_core::kotlin::random::Random;
use neue_kit::kit::Kit;
use neue_kit::tokens::TypeRole;
use skia_safe::canvas::{SaveLayerRec, SrcRectConstraint};
use skia_safe::gradient_shader::{self, Flags};
use skia_safe::textlayout::{Paragraph, ParagraphBuilder, ParagraphStyle, TextHeightBehavior};
use skia_safe::{
    AlphaType, BlendMode, Canvas, ClipOp, Color, ColorType, Data, FilterMode, Image, ImageInfo, MipmapMode, Paint,
    PaintCap, Picture, Point, Rect, SamplingOptions, TileMode, color_filters, images,
};

use super::pen::{Pen, at, filled, line, sized, through};
use neue_kit::layout::kotlin_round;

const ALARM: Color = Color::from_rgb(0xE0, 0x24, 0x2B);
const ALARM_DARK: Color = Color::from_rgb(0x0B, 0x08, 0x09);
const ALARM_TEXT: Color = Color::from_rgb(0xFF, 0xDC, 0xDC);
const ALARM_SOFT: Color = Color::from_rgb(0xFF, 0x9A, 0x9A);
const NIGHT: Color = Color::from_rgb(0x0D, 0x0A, 0x10);
const SPLIT_PINK: Color = Color::from_rgb(0xFF, 0x28, 0x78);
const SPLIT_CYAN: Color = Color::from_rgb(0x3C, 0xDC, 0xFF);
const PIXEL: Color = Color::from_rgb(0xF4, 0xF0, 0xFF);

/// How far past its room a warning's line may go, in pixels: Compose keeps 113.12 pixels of words in 113 and breaks 128.37
/// in 128, as its pictures at two sizes have it.
const SLIVER: f32 = 0.2;

/// How many grains of static a tile is each way, two pixels each.
const GRAINS: i32 = 128;

/// A tile of static, made once: grey grains two pixels wide (`noise`).
pub(super) fn noise() -> Option<Image> {
    let side = GRAINS * 2;
    let mut grains = Random::new(11);
    let greys: Vec<u8> = (0..GRAINS * GRAINS).map(|_| (grains.next_float() * 255.0 + 0.5) as u8).collect();
    let mut bytes = Vec::with_capacity((side * side * 4) as usize);
    for y in 0..side {
        for x in 0..side {
            let grey = greys[(y / 2 * GRAINS + x / 2) as usize];
            bytes.extend([grey, grey, grey, 255]);
        }
    }
    let info = ImageInfo::new((side, side), ColorType::RGBA8888, AlphaType::Opaque, None);
    images::raster_from_data(&info, Data::new_copy(&bytes), (side * 4) as usize)
}

/// The app as it is drawn, and what of it is glitched at `t`.
pub(super) struct Glitch<'a> {
    /// The live app.
    pub app: &'a Picture,
    /// The clock, in seconds.
    pub t: f32,
    /// A tile of static.
    pub noise: Option<&'a Image>,
    /// How far things are thrown: 1 on a window 1,920 pixels wide.
    pub thrown: f32,
}

/// Everything the takeover does to a window `size` pixels, inside `dirty`, the part Ai has not won back, and out of `patch`,
/// the corner she notices first (`glitch`).
pub(super) fn glitch(canvas: &Canvas, size: (f32, f32), of: &Glitch<'_>, dirty: Rect, patch: Option<Rect>) {
    let saved = canvas.save();
    canvas.clip_rect(dirty, ClipOp::Intersect, true);
    if let Some(patch) = patch {
        canvas.clip_rect(patch, ClipOp::Difference, true);
    }
    of.all(canvas, size);
    canvas.restore_to_count(saved);
}

/// What `draws` draws, only within `inside`.
fn clipped(canvas: &Canvas, inside: Rect, draws: impl FnOnce(&Canvas)) {
    let saved = canvas.save();
    canvas.clip_rect(inside, ClipOp::Intersect, true);
    draws(canvas);
    canvas.restore_to_count(saved);
}

/// `picture` moved.
fn moved(canvas: &Canvas, picture: &Picture, by: (f32, f32)) {
    let saved = canvas.save();
    canvas.translate(by);
    canvas.draw_picture(picture, None, None);
    canvas.restore_to_count(saved);
}

impl Glitch<'_> {
    /// The app with its colours `split` pixels apart and moved by `dx` (`splitApp`): its red, its green and its blue, each
    /// added over black.
    fn split(&self, canvas: &Canvas, (w, h): (f32, f32), (dx, split): (f32, f32), alpha: f32) {
        let channels = [Color::RED, Color::GREEN, Color::BLUE];
        for (channel, by) in channels.into_iter().zip([split, 0.0, -split]) {
            let mut paint = Paint::default();
            paint.set_color_filter(color_filters::lighting(channel, Color::BLACK));
            paint.set_blend_mode(BlendMode::Plus).set_alpha_f(alpha);
            let saved = canvas.save_layer(&SaveLayerRec::default().bounds(&sized(0.0, 0.0, w, h)).paint(&paint));
            moved(canvas, self.app, (dx + by, 0.0));
            canvas.restore_to_count(saved);
        }
    }

    #[allow(clippy::many_single_char_names)] // Places and sizes, each its own letter.
    fn all(&self, canvas: &Canvas, (w, h): (f32, f32)) {
        let t = self.t;
        let whole = sized(0.0, 0.0, w, h);
        let glitching = film::glitch(t);
        let slot = (t * 14.0).floor() as i32;
        let torn = film::tear(t);
        self.slips(canvas, (w, h), (glitching, slot));
        if torn > 0.0 {
            self.tears(canvas, (w, h), (torn, slot));
        }
        let crawling = film::noise(t);
        if let Some(noise) = self.noise.filter(|_| crawling > 0.0) {
            let mut paint = Paint::default();
            paint.set_anti_alias(true).set_blend_mode(BlendMode::Overlay).set_alpha_f(crawling);
            let side = noise.width() as f32;
            let from = sized(0.0, 0.0, side, side);
            let (left, top) = (-rnd(slot, 3) * side, -rnd(slot, 4) * side);
            let soft = SamplingOptions::new(FilterMode::Linear, MipmapMode::None);
            let mut y = top;
            while y < h {
                let mut x = left;
                while x < w {
                    let from = Some((&from, SrcRectConstraint::Strict));
                    let onto = sized(x, y, side, side);
                    canvas.draw_image_rect_with_sampling_options(noise, from, onto, soft, &paint);
                    x += side;
                }
                y += side;
            }
        }
        let glows = film::glow(t);
        if glows > 0.0 {
            glow(canvas, (w, h), glows);
        }
        let dark = film::dark(t);
        if dark > 0.0 {
            canvas.draw_rect(whole, &filled(at(NIGHT, dark)));
        }
    }

    /// Parts of the app slip sideways with their colours split.
    #[allow(clippy::many_single_char_names)] // Places and sizes, each its own letter.
    fn slips(&self, canvas: &Canvas, (w, h): (f32, f32), (g, slot): (f32, i32)) {
        let more = if g > 0.0 && rnd(slot, 1) < g { 1.0 } else { 0.0 };
        for i in 0..kotlin_round(g * 5.0 + more) {
            if rnd(slot, 10 + i) > 0.55 + g * 0.45 {
                continue;
            }
            let (left, wide) = (rnd(slot, 20 + i) * w * 0.75, (0.15 + rnd(slot, 25 + i) * 0.35) * w);
            let (top, tall) = (rnd(slot, 27 + i) * h * 0.85, (0.1 + rnd(slot, 29 + i) * 0.3) * h);
            let slices = 2 + (rnd(slot, 30 + i) * 6.0 * g.max(0.3)).floor() as i32;
            for s in 0..slices {
                let y = top + rnd(slot, 40 + i * 9 + s) * tall;
                let high = (4.0 + rnd(slot, 50 + i * 9 + s) * 34.0) * self.thrown;
                let dx = (rnd(slot, 60 + i * 9 + s) - 0.5) * 90.0 * g * self.thrown;
                clipped(canvas, sized(left, y, wide, high), |canvas| {
                    canvas.draw_rect(sized(0.0, 0.0, w, h), &filled(Color::BLACK));
                    self.split(canvas, (w, h), (dx, (3.0 + 9.0 * g) * self.thrown), 1.0);
                });
            }
        }
    }

    /// The chaos, and her knock-back: the whole window tears.
    #[allow(clippy::many_single_char_names)] // Places and sizes, each its own letter.
    fn tears(&self, canvas: &Canvas, (w, h): (f32, f32), (torn, slot): (f32, i32)) {
        let by = self.thrown;
        let off = (6.0 + 12.0 * rnd(slot, 2)) * torn * by;
        canvas.draw_rect(sized(0.0, 0.0, w, h), &filled(at(Color::BLACK, 0.55 * torn)));
        self.split(canvas, (w, h), (0.0, off), 0.7 * torn);
        for b in 0..16 {
            let wide = (w * 0.9).min((60.0 + rnd(slot, 100 + b) * 360.0) * by);
            let high = (8.0 + rnd(slot, 120 + b) * 70.0) * by;
            let (x, y) = (rnd(slot, 140 + b) * (w - wide), rnd(slot, 160 + b) * (h - high));
            let to_x = x + (rnd(slot, 180 + b) - 0.5) * 240.0 * by * torn;
            let to_y = y + (rnd(slot, 200 + b) - 0.5) * 40.0 * by * torn;
            clipped(canvas, sized(to_x, to_y, wide, high), |canvas| moved(canvas, self.app, (to_x - x, to_y - y)));
        }
        for s in 0..6 {
            let y = rnd(slot, 220 + s) * h;
            let dx = (rnd(slot, 240 + s) - 0.5) * 300.0 * by * torn;
            clipped(canvas, sized(0.0, y, w, 3.0 * by), |canvas| moved(canvas, self.app, (dx, 0.0)));
        }
    }
}

/// The red glow, breathing in from the edges.
fn glow(canvas: &Canvas, (w, h): (f32, f32), strong: f32) {
    let edge = w.min(h) * 0.32;
    let (on, clear) = (at(ALARM, strong), at(ALARM, 0.0));
    for (area, from, to) in [
        (sized(0.0, 0.0, w, edge), (0.0, 0.0), (0.0, edge)),
        (sized(0.0, h - edge, w, edge), (0.0, h), (0.0, h - edge)),
        (sized(0.0, 0.0, edge, h), (0.0, 0.0), (edge, 0.0)),
        (sized(w - edge, 0.0, edge, h), (w, 0.0), (w - edge, 0.0)),
    ] {
        let mut paint = filled(Color::BLACK);
        paint.set_shader(gradient_shader::linear(
            (from, to),
            [on, clear].as_slice(),
            None,
            TileMode::Clamp,
            Flags::INTERPOLATE_COLORS_IN_PREMUL,
            None,
        ));
        canvas.draw_rect(area, &paint);
    }
    canvas.draw_rect(sized(0.0, 0.0, w, h), &filled(at(ALARM, strong * 0.12)));
}

/// The edge Ai has reached at `share` of a window `size` pixels: a line of ink, with marks where it meets the window; and the
/// frame round the corner it is patching.
#[allow(clippy::many_single_char_names)] // Places and sizes, each its own letter.
pub(super) fn sweep(pen: &Pen<'_>, (w, h): (f32, f32), tall: bool, share: f32, patch: Option<Rect>) {
    let thick = 2.0 * pen.px;
    let mark = thick * 7.0;
    let ink = filled(pen.colours.ink);
    if (0.001..=0.999).contains(&share) {
        let rects = if tall {
            let y = share * h;
            [
                sized(0.0, y - thick / 2.0, w, thick),
                sized(0.0, y - mark, thick, mark * 2.0),
                sized(w - thick, y - mark, thick, mark * 2.0),
            ]
        } else {
            let x = share * w;
            [
                sized(x - thick / 2.0, 0.0, thick, h),
                sized(x - mark, 0.0, mark * 2.0, thick),
                sized(x - mark, h - thick, mark * 2.0, thick),
            ]
        };
        for rect in rects {
            pen.canvas.draw_rect(rect, &ink);
        }
    }
    if let Some(patch) = patch {
        pen.canvas.draw_rect(patch, &line(pen.colours.ink, thick));
    }
}

/// How words of the alarm are set, in the code family.
#[derive(Clone, Copy)]
pub(super) struct Mono {
    /// Their size, in pixels.
    pub size: f32,
    /// A line's height, in sizes; none for the font's own.
    pub high: Option<f32>,
    /// Bolder than any cut of the family, so thickened, as Compose thickens it.
    pub bold: bool,
    /// How far the letters stand apart, in thousandths of the size.
    pub tracked: f32,
    pub tone: Tone,
}

/// The alarm's inks.
#[derive(Clone, Copy)]
pub(super) enum Tone {
    Loud,
    Words,
    Soft,
}

impl Mono {
    /// How far left of their box the words are painted: Compose puts a letter's tracking after it, Skia here half on each side.
    pub fn nudge(self) -> f32 {
        -self.tracked / 1000.0 * self.size / 2.0
    }

    /// `words` set so, within `width` pixels and `lines` lines.
    pub fn set(self, kit: &Kit, words: &str, width: f32, lines: Option<usize>) -> Paragraph {
        let colour = match self.tone {
            Tone::Loud => ALARM,
            Tone::Words => ALARM_TEXT,
            Tone::Soft => ALARM_SOFT,
        };
        let (font, weight) = if self.bold { (neue_kit::fonts::MONO_MEDIUM, 700) } else { (neue_kit::fonts::MONO, 400) };
        let role = TypeRole {
            font: font.to_string(),
            weight,
            size: self.size,
            line_height: self.size * self.high.unwrap_or(1.0),
            letter_spacing_thousandths_of_em: self.tracked,
        };
        let mut style = neue_kit::text::style(&role, colour, 1.0, kit.raster);
        style.set_height_override(self.high.is_some()).set_half_leading(false);
        let mut under = ParagraphStyle::new();
        under.set_text_height_behavior(TextHeightBehavior::DisableAll).set_fake_missing_font_styles(true);
        if let Some(lines) = lines {
            under.set_max_lines(lines);
        }
        let mut made = ParagraphBuilder::new(&under, kit.fonts.reaching().collection());
        made.push_style(&style);
        made.add_text(words);
        let mut made = made.build();
        made.layout(width);
        made
    }
}

/// The alarm's own box, red on black (`BreachAlert`), and its bar's edge or what of it is full.
pub(super) fn breach_box(canvas: &Canvas, inside: Rect, px: f32) {
    canvas.draw_rect(inside, &filled(ALARM_DARK));
    bordered(canvas, inside, ALARM, 2.0 * px);
}

/// The alarm's bar, full to `share`.
pub(super) fn breach_bar(canvas: &Canvas, inside: Rect, px: f32, share: f32) {
    canvas.draw_rect(sized(inside.left, inside.top, inside.width() * share, inside.height()), &filled(ALARM));
    bordered(canvas, inside, ALARM, px);
}

/// Ai's own bar, in the look's ink, full to `share`.
pub(super) fn restore_bar(canvas: &Canvas, inside: Rect, ink: Color, (px, share): (f32, f32)) {
    canvas.draw_rect(sized(inside.left, inside.top, inside.width() * share, inside.height()), &filled(ink));
    bordered(canvas, inside, ink, px);
}

/// `Modifier.border`: a line of whole pixels just inside the box.
pub(super) fn bordered(canvas: &Canvas, inside: Rect, colour: Color, width: f32) {
    let width = width.ceil();
    canvas.draw_rect(inside.with_inset((width / 2.0, width / 2.0)), &line(colour, width));
}

/// One of her heads in the chaos (`headSplit`): drawn once in a square of `side` pixels, then in pink and cyan to either side
/// of it, slipping wide and torn into a band while it glitches in or out.
pub(super) fn head_split(
    canvas: &Canvas,
    side: f32,
    her: &Picture,
    glitching: bool,
    (slot, salt): (i32, i32),
    px: f32,
) {
    let off = if glitching { 3.0 + rnd(slot, salt) * 6.0 } else { 2.0 } * px;
    let own = sized(0.0, 0.0, side, side);
    for (tint, by) in [(SPLIT_PINK, off), (SPLIT_CYAN, -off)] {
        let mut paint = Paint::default();
        paint.set_color_filter(color_filters::blend(tint, BlendMode::SrcIn));
        paint.set_alpha_f(if glitching { 0.85 } else { 0.5 });
        let room = own.with_outset((off * 2.0, off * 2.0));
        let saved = canvas.save_layer(&SaveLayerRec::default().bounds(&room).paint(&paint));
        moved(canvas, her, (by, 0.0));
        canvas.restore_to_count(saved);
    }
    if glitching && rnd(slot, salt + 2) < 0.5 {
        let top = rnd(slot, salt + 3) * 0.7 * side;
        let band = (0.12 + rnd(slot, salt + 4) * 0.4) * side;
        clipped(canvas, sized(0.0, top, side, band), |canvas| moved(canvas, her, (0.0, 0.0)));
    } else {
        moved(canvas, her, (0.0, 0.0));
    }
}

/// The warning windows shown at `t` (`warnings`): a dark red glass, a bright red rim and title bar, a sign, a line of words and
/// scanlines. In their first and last moments they slip sideways and flicker.
#[allow(clippy::many_single_char_names)] // Places and sizes, each its own letter.
pub(super) fn warnings(canvas: &Canvas, (w, h): (f32, f32), t: f32, kit: &Kit) {
    let side = w.min(h);
    let fr = (t * 30.0).floor() as i32;
    let px = kit.density;
    for (i, own) in (0..).zip(film::WARNINGS.iter()) {
        if !film::warning_shown(own, t) {
            continue;
        }
        let glitching = film::warning_glitching(own, t);
        if glitching && rnd(fr, i * 3 + 1) < 0.35 {
            continue;
        }
        let wide = own.size * side * if w > h { 1.15 } else { 1.45 };
        let high = wide * 0.56;
        let slips = if glitching { (rnd(fr, i * 3 + 2) - 0.5) * wide * 0.3 } else { 0.0 };
        let x = (own.x * w - wide / 2.0 + slips).clamp(-wide * 0.1, w - wide * 0.9);
        let y = (own.y * h - high / 2.0).clamp(0.0, (h - high).max(0.0));
        let saved = canvas.save();
        canvas.translate((x, y));
        warning(canvas, own, (i, fr), (wide, high), kit);
        canvas.restore_to_count(saved);
        // White pixels breaking off its corners.
        for b in 0..3 {
            if rnd(fr / 3, i * 11 + b) < 0.45 {
                continue;
            }
            let (way, from) = if b % 2 == 0 { (-1.0, 0.0) } else { (1.0, wide) };
            let bit = (6.0 + rnd(fr / 3, 90 + b) * 22.0) * px;
            let at_x = x + way * rnd(i, 70 + b) * wide * 0.18 + from;
            let at_y = y + rnd(i, 80 + b) * high;
            let tall = bit * (0.35 + rnd(i, 95 + b) * 0.4);
            canvas.draw_rect(sized(at_x, at_y, bit, tall), &filled(at(PIXEL, 0.85)));
        }
    }
}

#[allow(clippy::many_single_char_names)] // Places and sizes, each its own letter.
fn warning(canvas: &Canvas, own: &Warning, (i, fr): (i32, i32), (w, h): (f32, f32), kit: &Kit) {
    let px = kit.density;
    let bar = h * 0.2;
    let whole = sized(0.0, 0.0, w, h);
    // The glass, the rim, the title bar.
    canvas.draw_rect(whole, &filled(at(ALARM_DARK, 0.42)));
    canvas.draw_rect(whole, &filled(at(ALARM, 0.2)));
    canvas.draw_rect(sized(0.0, 0.0, w, bar), &filled(at(ALARM, 0.78)));
    canvas.draw_rect(whole, &line(ALARM, 2.0 * px));
    canvas.draw_rect(whole.with_inset((2.0 * px, 2.0 * px)), &line(at(ALARM_SOFT, 0.35), px));
    // Scanlines over the glass.
    let mut y = bar + 2.0 * px;
    while y < h - px {
        canvas.draw_rect(sized(px, y, w - 2.0 * px, px), &filled(at(Color::BLACK, 0.16)));
        y += 4.0 * px;
    }
    // The title and its close box.
    let title = Mono { size: bar * 0.52, high: None, bold: true, tracked: 100.0, tone: Tone::Words };
    let room = ((w - bar * 1.6).ceil(), bar.ceil());
    write(canvas, (bar * 0.3 + title.nudge(), bar * 0.2), room, &title.set(kit, own.title, f32::INFINITY, Some(1)));
    let (cx, cy, k) = (w - bar * 0.65, bar / 2.0, bar * 0.2);
    let crossing = line(ALARM_TEXT, 1.5 * px);
    canvas.draw_line((cx - k, cy - k), (cx + k, cy + k), &crossing);
    canvas.draw_line((cx - k, cy + k), (cx + k, cy - k), &crossing);
    // The sign.
    let body = h - bar;
    let side = body * 0.62;
    let left = bar * 0.35;
    let saved = canvas.save();
    canvas.translate((left, bar + (body - side) / 2.0 - body * 0.06));
    sign(canvas, own.sign, side, px);
    canvas.restore_to_count(saved);
    // The words, and a row of blocks under them.
    let tx = left + side + bar * 0.45;
    let words = Mono { size: body * 0.16, high: Some(1.2), bold: false, tracked: 0.0, tone: Tone::Words };
    let room = ((w - tx - bar * 0.3).ceil(), (body * 0.45).ceil());
    write(canvas, (tx, bar + body * 0.22), room, &words.set(kit, own.text, room.0 + SLIVER, Some(2)));
    let wide = (w - tx - bar * 0.4) / 8.0;
    for b in 0..8i16 {
        let on = rnd(fr / 4, i * 17 + i32::from(b)) < 0.55;
        let colour = if on { at(ALARM, 0.9) } else { at(ALARM_SOFT, 0.3) };
        let block = sized(tx + f32::from(b) * wide, bar + body * 0.74, wide * 0.7, body * 0.09);
        canvas.draw_rect(block, &filled(colour));
    }
}

/// Words within `room`, cut where they go past it.
fn write(canvas: &Canvas, to: (f32, f32), room: (f32, f32), words: &Paragraph) {
    let saved = canvas.save();
    canvas.translate(to);
    if words.longest_line() > room.0 || words.height() > room.1 || words.did_exceed_max_lines() {
        canvas.clip_rect(sized(0.0, 0.0, room.0, room.1), ClipOp::Intersect, true);
    }
    words.paint(canvas, (0.0, 0.0));
    canvas.restore_to_count(saved);
}

/// A sign of side `s`: a caution triangle, a no-entry cross, a padlock, a cat's head, hazard stripes (`sign`).
#[allow(clippy::many_single_char_names)] // Places and sizes, each its own letter.
fn sign(canvas: &Canvas, sign: Sign, s: f32, px: f32) {
    let thick = (2.0 * px).max(s * 0.07);
    let (edge, solid) = (line(ALARM_TEXT, thick), filled(ALARM_TEXT));
    let faint = filled(at(ALARM, 0.25));
    let p = |x: f32, y: f32| Point::new(s * x, s * y);
    match sign {
        Sign::Caution => {
            let shape = through([p(0.5, 0.06), p(0.97, 0.92), p(0.03, 0.92)], true);
            canvas.draw_path(&shape, &faint);
            canvas.draw_path(&shape, &edge);
            canvas.draw_rect(sized(s / 2.0 - thick / 2.0, s * 0.34, thick, s * 0.3), &solid);
            canvas.draw_rect(sized(s / 2.0 - thick / 2.0, s * 0.72, thick, thick), &solid);
        }
        Sign::Denied => {
            canvas.draw_circle(p(0.5, 0.5), s * 0.44, &faint);
            canvas.draw_circle(p(0.5, 0.5), s * 0.44, &edge);
            let mut square = edge.clone();
            square.set_stroke_cap(PaintCap::Square);
            canvas.draw_line(p(0.3, 0.3), p(0.7, 0.7), &square);
            canvas.draw_line(p(0.3, 0.7), p(0.7, 0.3), &square);
        }
        Sign::Lock => {
            canvas.draw_arc(sized(s * 0.27, s * 0.1, s * 0.46, s * 0.5), 180.0, 180.0, false, &edge);
            canvas.draw_rect(sized(s * 0.27, s * 0.35, thick, s * 0.1), &solid);
            canvas.draw_rect(sized(s * 0.73 - thick, s * 0.35, thick, s * 0.1), &solid);
            let body = sized(s * 0.16, s * 0.44, s * 0.68, s * 0.5);
            canvas.draw_rect(body, &filled(at(ALARM, 0.3)));
            canvas.draw_rect(body, &edge);
            canvas.draw_rect(sized(s / 2.0 - thick / 2.0, s * 0.6, thick, s * 0.18), &solid);
        }
        Sign::Cat => {
            // Her head as a hazard symbol: a circle with two ears, and an X for each eye.
            canvas.draw_path(&through([p(0.14, 0.42), p(0.18, 0.04), p(0.44, 0.24)], false), &edge);
            canvas.draw_path(&through([p(0.86, 0.42), p(0.82, 0.04), p(0.56, 0.24)], false), &edge);
            canvas.draw_circle(p(0.5, 0.56), s * 0.38, &faint);
            canvas.draw_circle(p(0.5, 0.56), s * 0.38, &edge);
            let thin = line(ALARM_TEXT, thick * 0.8);
            for x in [0.36, 0.64] {
                canvas.draw_line(p(x - 0.07, 0.43), p(x + 0.07, 0.57), &thin);
                canvas.draw_line(p(x - 0.07, 0.57), p(x + 0.07, 0.43), &thin);
            }
            canvas.draw_line(p(0.42, 0.72), p(0.58, 0.72), &thin);
        }
        Sign::Stripes => {
            clipped(canvas, sized(0.0, s * 0.1, s, s * 0.8), |canvas| {
                for from in [-1.0, -0.5, 0.0, 0.5] {
                    let stripe = [(0.0, 0.9), (0.8, 0.1), (1.05, 0.1), (0.25, 0.9)].map(|(x, y)| p(from + x, y));
                    canvas.draw_path(&through(stripe, true), &filled(at(ALARM_TEXT, 0.85)));
                }
            });
            canvas.draw_rect(sized(0.0, s * 0.1, s, s * 0.8), &edge);
        }
    }
}

/// Ai's frame round her once she is pushed into the corner (`contained`), closing in on her square of `side` pixels as
/// [`film::contained`] rises. Inside she tears in bands that never cross the frame; at the frame the edges jitter apart in pink
/// and cyan and pixels break off it and are held there, hardest as it closes and with each of her shoves.
#[allow(clippy::many_single_char_names)] // Places and sizes, each its own letter.
pub(super) fn contained(pen: &Pen<'_>, side: f32, t: f32, her: &Picture) {
    let canvas = pen.canvas;
    let closed = film::contained(t);
    if closed <= 0.0 {
        canvas.draw_picture(her, None, None);
        return;
    }
    let g = film::frame_glitch(t);
    let slot = (t * 24.0).floor() as i32;
    let out = side * (0.05 + 0.6 * (1.0 - closed));
    let frame = sized(0.0, 0.0, side, side).with_outset((out, out));
    clipped(canvas, frame, |canvas| {
        canvas.draw_picture(her, None, None);
        for b in 0..kotlin_round(g * 6.0) {
            let y = frame.top + rnd(slot, 300 + b) * frame.height();
            let high = (0.03 + rnd(slot, 310 + b) * 0.1) * frame.height();
            let dx = (rnd(slot, 320 + b) - 0.5) * side * 0.16 * g;
            clipped(canvas, sized(frame.left, y, frame.width(), high), |canvas| {
                canvas.draw_rect(frame, &filled(at(Color::BLACK, 0.35 * g)));
                moved(canvas, her, (dx, 0.0));
            });
        }
    });
    edges(pen, frame, (closed, g, slot));
    bits(pen, frame, (closed, g, slot));
}

/// The frame: its four sides in pieces, each jittered apart by the glitch with pink and cyan beside them, and marks just outside
/// its corners.
#[allow(clippy::many_single_char_names)] // Places and sizes, each its own letter.
fn edges(pen: &Pen<'_>, frame: Rect, (closed, g, slot): (f32, f32, i32)) {
    const PIECES: i32 = 9;
    let px = pen.px;
    let thick = 2.0 * px;
    let throws = 7.0 * px * g;
    let Rect { left: l, top: t, right: r, bottom: b } = frame;
    let corners = [Point::new(l, t), Point::new(r, t), Point::new(r, b), Point::new(l, b)];
    for (side, salt) in [400, 420, 440, 460].into_iter().enumerate() {
        let (from, to) = (corners[side], corners[(side + 1) % 4]);
        let flat = side % 2 == 0;
        for k in 0..PIECES {
            let part = |k: i32| from + (to - from) * (k as f32 / PIECES as f32);
            let off = (rnd(slot, salt + k) - 0.5) * 2.0 * throws;
            let by = if flat { Point::new(0.0, off) } else { Point::new(off, 0.0) };
            let (p, q) = (part(k) + by, part(k + 1) + by);
            if g > 0.2 && rnd(slot, salt + 40 + k) < g * 0.5 {
                let s = (2.0 + 4.0 * g) * px;
                let aside = if flat { Point::new(s, 0.0) } else { Point::new(0.0, s) };
                pen.line(p + aside, q + aside, &line(at(SPLIT_PINK, closed * 0.9), thick));
                pen.line(p - aside, q - aside, &line(at(SPLIT_CYAN, closed * 0.9), thick));
            }
            pen.line(p, q, &line(at(pen.colours.paper, closed), thick * 2.5));
            pen.line(p, q, &line(at(pen.colours.ink, closed), thick));
        }
    }
    let (long, off) = (12.0 * px, 5.0 * px);
    let ink = line(at(pen.colours.ink, closed), thick);
    for (corner, (x, y)) in corners.into_iter().zip([(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]) {
        let from = corner + Point::new(x * off, y * off);
        pen.line(from, from + Point::new(x * long, 0.0), &ink);
        pen.line(from, from + Point::new(0.0, y * long), &ink);
    }
}

/// Pixels breaking off the frame, held at its edge.
#[allow(clippy::many_single_char_names)] // Places and sizes, each its own letter.
fn bits(pen: &Pen<'_>, frame: Rect, (closed, g, slot): (f32, f32, i32)) {
    let px = pen.px;
    for k in 0..kotlin_round(g * 14.0) {
        let u = rnd(slot, 510 + k);
        let out = (2.0 + rnd(slot, 520 + k) * 12.0 * g) * px;
        let wide = (3.0 + rnd(slot, 530 + k) * 10.0) * px;
        let (x, y) = match (rnd(slot, 500 + k) * 4.0) as i32 {
            0 => (frame.left + u * frame.width(), frame.top - out),
            1 => (frame.right + out - wide, frame.top + u * frame.height()),
            2 => (frame.left + u * frame.width(), frame.bottom + out - wide * 0.4),
            _ => (frame.left - out, frame.top + u * frame.height()),
        };
        let colour = [SPLIT_PINK, SPLIT_CYAN, PIXEL][(k % 3) as usize];
        pen.canvas.draw_rect(sized(x, y, wide, wide * 0.45), &filled(at(colour, closed * 0.9)));
    }
}
