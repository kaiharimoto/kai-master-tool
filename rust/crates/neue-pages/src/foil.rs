//! A card's face alone, as `NeueCard` draws it for the companion: its picture, the holographic foil round its border and
//! its art frame (`Holo.kt`), and the lean of the hand that holds it (`NeueCard`'s `graphicsLayer`, `companionPose`). The
//! foil is part of the card, so it has colour where chrome has none: Neue UI's law names this file for it. Every other card
//! that shines is stamped here too ([`stamp`]): the holographic foil and the card's printed name in it (`Foil.kt`,
//! `NameMasks.kt`), or the classic band of two hues (`PrismaticFoil.kt`).
//!
//! The shader is Kotlin's own (`holo.sksl`, held to `Holo.kt`'s text by `neue-lanes/tests/companion_pins.rs`), run by Skia
//! at every Android version; Kotlin's needs Android 13 and draws its two-hue band below it.

use std::cell::RefCell;
use std::rc::Rc;

use neue_core::layout::art_frame::{self, ArtFrame};
use neue_core::layout::name_ink;
use neue_core::model::card::Card;
use neue_core::motion::lean_pose::{LeanPose, MAX_DEGREES};
use neue_foil::{Place, Uniforms};
use neue_kit::kit::Kit;
use neue_kit::layout::{Modifier, Node, Painter, Rect};
use skia_safe::canvas::{SaveLayerRec, SrcRectConstraint};
use skia_safe::image::CachingHint;
use skia_safe::{
    AlphaType, BlendMode, Canvas, Color, ColorType, CubicResampler, Data, FilterMode, IRect, Image, ImageInfo, M44,
    Matrix, Paint, PaintStyle, Path, PathBuilder, PathFillType, Point, RoundOut, RuntimeEffect, SamplingOptions,
    TileMode, V3, color_filters, gradient_shader, images,
};

use crate::faces::{self, Faces, Slot};

/// `Holo.SKSL`.
pub const SKSL: &str = include_str!("holo.sksl");

/// `Holo.BAND`: the border's width, as a fraction of the card's.
const BAND: f32 = 0.04;

/// `EYE_WIDTHS`: how many of its own widths the eye is from a leaning card.
const EYE_WIDTHS: f32 = 2.2;

thread_local! {
    /// The shader, compiled once; none where it does not compile, and the card is drawn with no foil.
    static HOLO: Option<RuntimeEffect> = RuntimeEffect::make_for_shader(SKSL, None).ok();
}

/// Whether the foil's shader compiles here.
pub fn available() -> bool {
    HOLO.with(Option::is_some)
}

/// The shader's uniforms for a card `w` × `h` pixels under a light at `feel`: its border and its frame alone, or the stamp
/// everywhere (`sheet`), for a shape cut out of it.
fn uniforms((w, h): (f32, f32), feel: (f32, f32), frame: Option<&ArtFrame>, sheet: bool) -> Uniforms {
    Uniforms {
        size: [w, h],
        feel: [feel.0, feel.1],
        band: (w * BAND).max(1.0),
        groove: (w * 0.004).max(3.0),
        bevel: (w * 0.006).max(1.5),
        line: hairline(w),
        art: frame.map_or([0.0; 4], |f| [f.left * w, f.top * h, f.right * w, f.bottom * h]),
        art_bevel: frame.map_or(0.0, |f| (f.bevel * w).max(1.0)),
        link: frame.is_some_and(|f| f.interrupted),
        corner: art_frame::LINK_CORNER * w,
        edge: art_frame::LINK_EDGE_HALF * w,
        sheet,
    }
}

/// The same, as the shader is handed them.
fn data(effect: &RuntimeEffect, of: &Uniforms) -> Data {
    let on = |yes: bool| if yes { 1.0 } else { 0.0 };
    let mut bytes = vec![0u8; effect.uniform_size()];
    for uniform in effect.uniforms() {
        let values: &[f32] = match uniform.name() {
            "uSize" => &of.size,
            "uFeel" => &of.feel,
            "uBand" => &[of.band],
            "uGroove" => &[of.groove],
            "uBevel" => &[of.bevel],
            "uLine" => &[of.line],
            "uArtMin" => &of.art[..2],
            "uArtMax" => &of.art[2..],
            "uArtBevel" => &[of.art_bevel],
            "uLink" => &[on(of.link)],
            "uCorner" => &[of.corner],
            "uEdge" => &[of.edge],
            "uSheet" => &[on(of.sheet)],
            _ => &[],
        };
        for (i, value) in values.iter().enumerate() {
            let at = uniform.offset() + i * 4;
            if let Some(slot) = bytes.get_mut(at..at + 4) {
                slot.copy_from_slice(&value.to_ne_bytes());
            }
        }
    }
    Data::new_copy(&bytes)
}

fn hairline(w: f32) -> f32 {
    (w * 0.0012).max(1.0)
}

/// `shape` of a card filled with its foil, laid on what is there by `blend`: by the shader where a graphics chip draws, and
/// worked out here where the processor does, which runs a shader ten times slower. Nothing where the shader does not compile.
fn fill(canvas: &Canvas, shape: &Path, of: &Uniforms, blend: BlendMode) {
    let mut paint = Paint::default();
    paint.set_anti_alias(true).set_blend_mode(blend);
    if canvas.peek_pixels().is_some() && available() && !tests_interpret() {
        worked_out(canvas, shape, of, paint);
        return;
    }
    let shader = HOLO.with(|effect| {
        let effect = effect.as_ref()?;
        effect.make_shader(data(effect, of), &[], None)
    });
    let Some(shader) = shader else { return };
    laid(canvas, shape, paint.set_shader(shader));
}

/// `shape` drawn, a rectangle as one: its edges are not quite a path's.
fn laid(canvas: &Canvas, shape: &Path, paint: &Paint) {
    match shape.is_rect() {
        Some((rect, ..)) => canvas.draw_rect(rect, paint),
        None => canvas.draw_path(shape, paint),
    };
}

/// Whether a test asked for the shader itself on the processor, to hold what is worked out here to it.
#[cfg(not(test))]
fn tests_interpret() -> bool {
    false
}
#[cfg(test)]
fn tests_interpret() -> bool {
    tests::INTERPRETED.get()
}

/// Whether a test asked for all of a foil where only what there is of it is worked out, to hold the one to the other.
#[cfg(not(test))]
fn tests_shade_all() -> bool {
    false
}
#[cfg(test)]
fn tests_shade_all() -> bool {
    tests::ALL.get()
}

thread_local! {
    static AT_REST: RefCell<AtRest> = RefCell::default();
}

/// The foils of cards at rest: every card of one size with one frame has the same, wherever on the page it stands, so a page of
/// sixty shades three or four and not sixty.
#[derive(Default)]
struct AtRest {
    /// What each was shaded from, the part of the card it is of and its picture, the last used at the end.
    kept: Vec<(Uniforms, IRect, Image)>,
}

/// The most bytes of them kept: a few sizes of card on a screen of 3840 by 2160.
const AT_REST_BYTES: usize = 6 * 1024 * 1024;

impl AtRest {
    fn of(&mut self, of: &Uniforms, part: IRect, shaded: impl FnOnce() -> Option<Image>) -> Option<Image> {
        let bytes = |image: &Image| image.image_info().compute_min_byte_size();
        if let Some(at) = self.kept.iter().position(|(other, its, _)| other == of && *its == part) {
            let found = self.kept.remove(at);
            let image = found.2.clone();
            self.kept.push(found);
            return Some(image);
        }
        let image = shaded()?;
        let mut room = AT_REST_BYTES.checked_sub(bytes(&image));
        if room.is_some() {
            // The newest that there is room for beside it.
            let stays = |(.., image): &(Uniforms, IRect, Image)| {
                room = room.and_then(|room| room.checked_sub(bytes(image)));
                room.is_some()
            };
            let gone = self.kept.len() - self.kept.iter().rev().map(stays).take_while(|stays| *stays).count();
            self.kept.drain(..gone);
            self.kept.push((*of, part, image.clone()));
        }
        Some(image)
    }
}

/// How many whole pixels along and down `there` moves what it draws, where that is all it does: then a pixel's middle comes out
/// at the very same number on the card wherever the card is.
fn on_the_grid(there: &Matrix) -> Option<(i32, i32)> {
    let (x, y) = (there.translate_x(), there.translate_y());
    let whole = |v: f32| v.fract() == 0.0 && v.abs() < 1_000_000.0;
    (there.is_translate() && whole(x) && whole(y)).then_some((x as i32, y as i32))
}

/// [`fill`] on the processor: a picture of the foil where it lies on the screen, drawn through `shape`, so its edges are what they
/// are with the shader.
fn worked_out(canvas: &Canvas, shape: &Path, of: &Uniforms, mut paint: Paint) -> Option<()> {
    let there = canvas.local_to_device_as_3x3();
    let back = there.invert()?;
    let reach: IRect = there.map_rect(shape.bounds()).0.round_out();
    let within = IRect::intersect(&reach, &canvas.device_clip_bounds()?)?;
    let long = |side: i32| usize::try_from(side).ok();
    let mut back9 = [0.0; 9];
    back.get_9(&mut back9);
    let place = Place { at: (within.left, within.top), size: (long(within.width())?, long(within.height())?) };
    let image = |pixels: &[u8], (wide, tall): (usize, usize)| {
        let size = (i32::try_from(wide).ok()?, i32::try_from(tall).ok()?);
        let info = ImageInfo::new(size, ColorType::RGBA8888, AlphaType::Premul, None);
        images::raster_from_data(&info, Data::new_copy(pixels), wide * 4)
    };
    let at_rest = on_the_grid(&there).filter(|_| of.feel.iter().all(|feel| feel.to_bits() == 0));
    let (corner, image) = match at_rest {
        Some((x, y)) => {
            let shaded = || image(&neue_foil::shade(of, &back9, place), place.size);
            let kept = AT_REST.with_borrow_mut(|kept| kept.of(of, within.with_offset((-x, -y)), shaded));
            (place.at, kept?)
        }
        // Laid over what is there, nothing changes nothing; and a side that was cut is clear, so what is past it is drawn clear.
        None if paint.as_blend_mode() == Some(BlendMode::SrcOver) && !tests_shade_all() => {
            let (part, pixels) = neue_foil::shade_what_there_is(of, &back9, place)?;
            (part.at, image(&pixels, part.size)?)
        }
        None => (place.at, image(&neue_foil::shade(of, &back9, place), place.size)?),
    };
    // Under the canvas' own matrix, so the edges are the shape's: a pixel's middle comes out at its own middle.
    let here = Matrix::concat(&back, &Matrix::translate((corner.0 as f32, corner.1 as f32)));
    paint.set_shader(image.to_shader((TileMode::Clamp, TileMode::Clamp), SamplingOptions::default(), &here));
    laid(canvas, shape, &paint);
    Some(())
}

/// `drawHolo`: the foil over a card `w` × `h` pixels drawn from the canvas' corner, its border and its art frame alone shaded.
pub(crate) fn holo(canvas: &Canvas, (w, h): (f32, f32), feel: (f32, f32), frame: Option<&ArtFrame>) {
    if w < 8.0 {
        return;
    }
    let (band, line) = ((w * BAND).max(1.0), hairline(w));
    // Card, print, frame and picture, one inside the other: every second one is shaded.
    let mut region = PathBuilder::new_with_fill_type(PathFillType::EvenOdd);
    let mut rect = |left: f32, top: f32, right: f32, bottom: f32| {
        region.add_rect(skia_safe::Rect::new(left, top, right, bottom), None, None);
    };
    rect(0.0, 0.0, w, h);
    let edge = band + line;
    rect(edge, edge, w - edge, h - edge);
    if let Some(f) = frame {
        let (left, top, right, bottom) = (f.left * w, f.top * h, f.right * w, f.bottom * h);
        let inner = (f.bevel * w).max(1.0) + line;
        rect(left - line, top - line, right + line, bottom + line);
        rect(left + inner, top + inner, right - inner, bottom - inner);
    }
    fill(canvas, &region.detach(), &uniforms((w, h), feel, frame, false), BlendMode::SrcOver);
}

/// The foil of a card `size` pixels as it was stamped on a `sheet` of its own, put down over the card from the canvas' corner.
/// Where there is never any, in the artwork and under it, nothing is drawn: that is two thirds of a card that floats.
pub(crate) fn put_down(canvas: &Canvas, sheet: &Image, (w, h): (f32, f32), frame: Option<&ArtFrame>) {
    let mut foiled = PathBuilder::new_with_fill_type(PathFillType::EvenOdd);
    foiled.add_rect(skia_safe::Rect::from_wh(w, h), None, None);
    // The hairlines and what a pixel between two takes of both.
    let clear = hairline(w) + 2.0;
    if let Some(f) = frame {
        let inner = (f.bevel * w).max(1.0) + clear;
        let art = skia_safe::Rect::new(f.left * w, f.top * h, f.right * w, f.bottom * h).with_inset((inner, inner));
        let edge = (w * BAND).max(1.0) + clear;
        let under = skia_safe::Rect::new(edge, f.bottom * h + clear, w - edge, h - edge);
        for hole in [art, under].into_iter().filter(|hole| !hole.is_empty()) {
            foiled.add_rect(hole, None, None);
        }
    }
    let smooth = SamplingOptions::from(FilterMode::Linear);
    let mut paint = Paint::default();
    paint.set_shader(sheet.to_shader((TileMode::Clamp, TileMode::Clamp), smooth, None));
    canvas.draw_path(&foiled.detach(), &paint);
}

/// `NeuePreferences.foil`: how a card's face shines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Style {
    /// Silver with a diffraction grating; the rainbow follows the pointer.
    Holo,
    /// The original band of two hues.
    Classic,
    /// No foil.
    #[default]
    Off,
}

/// `NeuePreferences.foilNames`: how a card's name is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Names {
    /// Stamped in the foil.
    #[default]
    Foil,
    /// The same over an outline in ink.
    Outlined,
    /// As it is printed.
    Printed,
}

/// How the cards that shine do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Shine {
    /// Their foil.
    pub style: Style,
    /// Their names.
    pub names: Names,
}

impl Shine {
    /// As the settings say, a word nobody knows read as `drawFoil` and `drawFoilName` read it.
    pub fn of(foil: &str, names: &str) -> Self {
        let style = match foil {
            "holo" => Style::Holo,
            "off" => Style::Off,
            _ => Style::Classic,
        };
        let names = match names {
            "outline" => Names::Outlined,
            "printed" => Names::Printed,
            _ => Names::Foil,
        };
        Shine { style, names }
    }

    /// Whether a name is stamped: with the holographic foil alone.
    pub(crate) fn stamps(self) -> bool {
        self.style == Style::Holo && self.names != Names::Printed && available()
    }
}

/// A card's printed name as two masks the size of its bar, each an alpha alone: the letters, and the letters grown by a hair.
pub(crate) struct Mask {
    letters: Image,
    outline: Image,
}

impl Mask {
    /// `NameMasks.find`: the letters of a card's whole render; none where there are none to find.
    pub(crate) fn read(picture: &Image, frame_type: &str) -> Option<Mask> {
        if frame_type.eq_ignore_ascii_case("skill") {
            return None;
        }
        let (width, height) = (picture.width() as f32, picture.height() as f32);
        let (x, y) = (rounded(name_ink::LEFT * width), rounded(name_ink::TOP * height));
        let (w, h) = (rounded(name_ink::RIGHT * width) - x, rounded(name_ink::BOTTOM * height) - y);
        if w < 8 || h < 3 {
            return None;
        }
        let size = (usize::try_from(w).ok()?, usize::try_from(h).ok()?);
        let info = ImageInfo::new((w, h), ColorType::BGRA8888, AlphaType::Premul, None);
        let mut bytes = vec![0u8; size.0 * size.1 * 4];
        if !picture.read_pixels(&info, &mut bytes, size.0 * 4, (x, y), CachingHint::Allow) {
            return None;
        }
        let pixels: Vec<u32> = bytes.chunks_exact(4).map(|p| u32::from_be_bytes([255, p[2], p[1], p[0]])).collect();
        let mask = name_ink::mask(&pixels, size.0, size.1, name_ink::light_text(frame_type))?;
        if mask.iter().all(|m| *m == 0.0) {
            return None;
        }
        // The outline: about two pixels of an 813-wide render, and never less than one.
        let by = usize::try_from(rounded(width / 400.0).max(1)).ok()?;
        let bare: Vec<f32> = mask.iter().map(|m| 1.0 - m).collect();
        let grown: Vec<f32> = name_ink::erode(&bare, size.0, size.1, by).iter().map(|m| 1.0 - m).collect();
        Some(Mask { letters: alpha(&mask, (w, h))?, outline: alpha(&grown, (w, h))? })
    }

    /// The bytes it holds.
    pub(crate) fn bytes(&self) -> usize {
        [&self.letters, &self.outline].map(|i| i.image_info().compute_min_byte_size()).iter().sum()
    }
}

/// `Float.roundToInt()`.
fn rounded(x: f32) -> i32 {
    (x + 0.5).floor() as i32
}

/// `alphaBitmap`: a mask as an alpha alone, a byte a pixel.
fn alpha(mask: &[f32], (w, h): (i32, i32)) -> Option<Image> {
    let bytes: Vec<u8> = mask.iter().map(|m| rounded(m * 255.0).clamp(0, 255) as u8).collect();
    let info = ImageInfo::new((w, h), ColorType::Alpha8, AlphaType::Premul, None);
    images::raster_from_data(&info, Data::new_copy(&bytes), usize::try_from(w).ok()?)
}

/// `drawFoil` and `drawFoilName`: a card `size` pixels, its picture already drawn from the canvas' corner, foiled as `shine`
/// says under `light`, and its `name` stamped. No light is a card at rest.
pub(crate) fn stamp(
    canvas: &Canvas,
    size: (f32, f32),
    light: Option<(f32, f32)>,
    frame: Option<&ArtFrame>,
    (shine, name): (Shine, Option<&Mask>),
) {
    match shine.style {
        Style::Off => {}
        // Where the shader does not run, the classic band stands in.
        Style::Holo if available() => holo(canvas, size, light.unwrap_or_default(), frame),
        _ => classic(canvas, size, light),
    }
    if let Some(name) = name.filter(|_| shine.stamps()) {
        named(canvas, size, light.unwrap_or_default(), name, shine.names == Names::Outlined);
    }
}

/// `drawFoilName`: the foil drawn as a sheet over the name's bar and kept only where there is a letter.
fn named(canvas: &Canvas, (w, h): (f32, f32), light: (f32, f32), mask: &Mask, outlined: bool) {
    let bar = skia_safe::Rect::new(name_ink::LEFT * w, name_ink::TOP * h, name_ink::RIGHT * w, name_ink::BOTTOM * h);
    let at = (rounded(bar.left), rounded(bar.top));
    let span = (rounded(bar.width()).max(1), rounded(bar.height()).max(1));
    let to = skia_safe::Rect::from_xywh(at.0 as f32, at.1 as f32, span.0 as f32, span.1 as f32);
    let letters = |image: &Image, paint: &Paint| {
        let from = skia_safe::Rect::from_iwh(image.width(), image.height());
        let fine = SamplingOptions::from(CubicResampler::mitchell());
        canvas.draw_image_rect_with_sampling_options(image, Some((&from, SrcRectConstraint::Strict)), to, fine, paint);
    };
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    if outlined {
        paint.set_color_filter(color_filters::blend(INK, BlendMode::SrcIn));
        letters(&mask.outline, &paint);
        paint.set_color_filter(None);
    }
    canvas.save_layer(&SaveLayerRec::default().bounds(&bar).paint(&Paint::default()));
    fill(canvas, &Path::rect(bar, None), &uniforms((w, h), light, None, true), BlendMode::SrcOver);
    paint.set_blend_mode(BlendMode::DstIn);
    letters(&mask.letters, &paint);
    canvas.restore();
}

/// The ink a name's outline is drawn in: black, 0.92 of it.
const INK: Color = Color::from_argb(235, 0, 0, 0);

/// The classic foil's two hues.
const PINK: Color = Color::from_rgb(0xff, 0x69, 0xb4);
const CYAN: Color = Color::from_rgb(0x00, 0xff, 0xff);

/// `drawPrismaticInset`: a ring of white, pink, cyan and white inside the card's edge, its angle following the light, and
/// under a pointer a shimmer of the two hues over the art.
fn classic(canvas: &Canvas, (w, h): (f32, f32), light: Option<(f32, f32)>) {
    if w.min(h) <= 2.0 {
        return;
    }
    let ring = (w * BAND).max(1.0);
    let (x, y) = light.unwrap_or_default();
    // CSS's angles: 0 up, and round with the clock.
    let turned = (135.0 + x * 25.0 - y * 15.0) * (std::f32::consts::PI / 180.0);
    let (dx, dy) = (turned.sin(), -turned.cos());
    let span = (w * dx).abs() + (h * dy).abs();
    let (cx, cy) = (w / 2.0, h / 2.0);
    let ends = (
        Point::new(cx - dx * span / 2.0, cy - dy * span / 2.0),
        Point::new(cx + dx * span / 2.0, cy + dy * span / 2.0),
    );
    let hues = [Color::WHITE, PINK, CYAN, Color::WHITE];
    let flags = gradient_shader::Flags::INTERPOLATE_COLORS_IN_PREMUL;
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_style(PaintStyle::Stroke);
    paint.set_stroke_width(ring);
    paint.set_shader(gradient_shader::linear(
        ends,
        &hues[..],
        &[0.0, 0.28, 0.65, 1.0][..],
        TileMode::Clamp,
        flags,
        None,
    ));
    let edge = ring / 2.0;
    canvas.draw_rect(skia_safe::Rect::from_xywh(edge, edge, (w - ring).max(0.0), (h - ring).max(0.0)), &paint);
    let Some((x, y)) = light else { return };
    let faint = |hue: Color, strength: f32| hue.with_a(rounded(strength * 255.0) as u8);
    let hues = [faint(PINK, 0.09), faint(CYAN, 0.09), faint(CYAN, 0.06), Color::TRANSPARENT];
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_blend_mode(BlendMode::ColorDodge);
    paint.set_shader(gradient_shader::radial(
        Point::new(w * (0.5 + x * 0.5), h * (0.5 + y * 0.5)),
        w.max(h) * 0.75,
        &hues[..],
        &[0.0, 0.4, 0.7, 1.0][..],
        TileMode::Clamp,
        flags,
        None,
    ));
    let inside = ((w - ring * 2.0).max(0.0), (h - ring * 2.0).max(0.0));
    canvas.draw_rect(skia_safe::Rect::from_xywh(ring, ring, inside.0, inside.1), &paint);
}

/// `drawHoloSheet`: the foil over the whole of a sheet `w` × `h` pixels at the canvas' corner, laid on what is there by
/// `blend`. Nothing where its shader does not compile.
pub(crate) fn sheet(canvas: &Canvas, (w, h): (f32, f32), feel: (f32, f32), blend: BlendMode) {
    fill(canvas, &Path::rect(skia_safe::Rect::from_wh(w, h), None), &uniforms((w, h), feel, None, true), blend);
}

/// The layer a leaning card is drawn in (`graphicsLayer`): turned about its middle by `pose`, its nearest edge up, seen
/// from [`EYE_WIDTHS`] of its width away; lifted, which draws it larger, and drifted, in its own widths.
pub fn lean(pose: &LeanPose, (w, h): (f32, f32)) -> M44 {
    let (across, down) = (w / 2.0, h / 2.0);
    let lifted = 1.0 + pose.lift;
    let mut eye = M44::new_identity();
    // `w' = 1 - z / distance`: what is nearer the eye is drawn larger.
    eye.set_rc(3, 2, -1.0 / (w * EYE_WIDTHS).max(1.0));
    // Skia's y runs down the page and its z toward the eye, so a positive turn about x takes the bottom edge toward the
    // eye, as Compose's does, which is handed the pose's as it is; and one about y the left edge, where Compose is handed
    // the pose's the other way round.
    let about_x = M44::rotate(V3::new(1.0, 0.0, 0.0), pose.rotation_x.to_radians());
    let about_y = M44::rotate(V3::new(0.0, 1.0, 0.0), -pose.rotation_y.to_radians());
    let about_z = M44::rotate(V3::new(0.0, 0.0, 1.0), pose.spin.to_radians());
    let mut out = M44::translate(across + pose.dx * w, down + pose.dy * w, 0.0);
    for step in
        [&eye, &about_x, &about_y, &about_z, &M44::scale(lifted, lifted, 1.0), &M44::translate(-across, -down, 0.0)]
    {
        out = M44::concat(&out, step);
    }
    out
}

/// [`lean`] for a card standing at `bounds` on the page: none for one at rest.
pub(crate) fn leaning(pose: &LeanPose, bounds: Rect) -> Option<M44> {
    if *pose == LeanPose::REST {
        return None;
    }
    let (x, y) = (bounds.x as f32, bounds.y as f32);
    let there = M44::concat(&M44::translate(x, y, 0.0), &lean(pose, (bounds.width as f32, bounds.height as f32)));
    Some(M44::concat(&there, &M44::translate(-x, -y, 0.0)))
}

/// `card`'s face alone, `width` × `height` pixels: with no `pose` its picture as the gallery draws it; with one, foiled and
/// leaning.
pub fn face(kit: &Kit, faces: &Faces, card: &Card, (width, height): (i32, i32), pose: Option<LeanPose>) -> Node {
    let plain = faces::picture(kit, faces, Slot::Reader, card, width);
    let ready = faces.width(card.id.0) > 0;
    let frame = ArtFrame::of(&card.frame_type);
    let draw = Painter::still(Rc::new(move |canvas: &Canvas, bounds: Rect| {
        let size = (bounds.width as f32, bounds.height as f32);
        let saved = canvas.save();
        canvas.translate((bounds.x as f32, bounds.y as f32));
        let at = Rect { x: 0, y: 0, ..bounds };
        match &pose {
            Some(pose) => {
                if *pose != LeanPose::REST {
                    canvas.concat_44(&lean(pose, size));
                }
                plain.draw(canvas, at);
                if ready {
                    holo(canvas, size, pose.light(MAX_DEGREES), frame.as_ref());
                }
            }
            None => plain.draw(canvas, at),
        }
        canvas.restore_to_count(saved);
    }));
    Node::space().outside(vec![
        Modifier::Width(width),
        Modifier::Height(height),
        Modifier::Describes(card.name.clone()),
        Modifier::Draw(draw),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use neue_kit::layout::{Constraints, measure};
    use skia_safe::V4;
    use skia_safe::surfaces;
    use std::cell::Cell;

    thread_local! {
        pub(super) static INTERPRETED: Cell<bool> = const { Cell::new(false) };
        pub(super) static ALL: Cell<bool> = const { Cell::new(false) };
    }

    /// A busy made-up picture, one hue nowhere, so a pixel laid wrong is seen.
    fn busy(size: (i32, i32)) -> Image {
        neue_kit::fonts::draws_its_fastest();
        let mut surface = surfaces::raster_n32_premul(size).expect("a picture");
        let mut paint = Paint::default();
        for n in 0..900u32 {
            let of = |by: u32, to: u32| (n.wrapping_mul(by) >> 3) % to;
            paint.set_color(Color::from_rgb(of(7_919, 256) as u8, of(104_729, 256) as u8, of(1_299_709, 256) as u8));
            let at = (of(15_485_863, size.0 as u32) as f32, of(32_452_843, size.1 as u32) as f32);
            surface.canvas().draw_circle(at, 9.0, &paint);
        }
        surface.image_snapshot()
    }

    /// A made-up name's letters: strokes a pixel or three wide.
    fn letters() -> Mask {
        let size = (240usize, 26usize);
        let of = |wide: usize| {
            let on = |i: usize| (i % size.0 % 11 < wide && i / size.0 > 4) || i / size.0 % 13 == 6;
            (0..size.0 * size.1).map(|i| if on(i) { 1.0 } else { 0.0 }).collect::<Vec<f32>>()
        };
        let made = |wide| alpha(&of(wide), (240, 26)).expect("a mask");
        Mask { letters: made(3), outline: made(5) }
    }

    /// A card stamped as it stands at `on`, by the shader or worked out here.
    fn stamped(size: (i32, i32), on: &M44, frame: &str, light: (f32, f32), interpreted: bool) -> Vec<u8> {
        neue_kit::fonts::draws_its_fastest();
        INTERPRETED.set(interpreted);
        let (w, h) = (size.0 as f32, size.1 as f32);
        let mut surface = surfaces::raster_n32_premul((size.0 * 3 / 2, size.1 * 3 / 2)).expect("a page");
        let canvas = surface.canvas();
        canvas.clear(Color::from_rgb(0xf4, 0xf1, 0xea));
        canvas.translate((w / 4.0, h / 4.0));
        canvas.concat_44(on);
        canvas.draw_image(busy(size), (0.0, 0.0), None);
        let shine = Shine { style: Style::Holo, names: Names::Outlined };
        stamp(canvas, (w, h), Some(light), ArtFrame::of(frame).as_ref(), (shine, Some(&letters())));
        INTERPRETED.set(false);
        surface.peek_pixels().expect("pixels").bytes().expect("bytes").to_vec()
    }

    /// A card turned in the light shines on whichever picture of it is here, its original's decode alone among them (B1762); with none
    /// there is nothing to shine on.
    #[test]
    fn a_card_drawn_from_its_original_alone_is_foiled() {
        neue_kit::fonts::draws_its_fastest();
        let card = neue_core::duel::effects::fx_ref::cards().swap_remove(0);
        let colours = *neue_kit::tokens::tokens().colors(neue_kit::tokens::Look::Light, false);
        let kit = Kit::new(neue_kit::fonts::Fonts::new().expect("the fonts"), colours, 1.0);
        let (mut faces, _dir) = crate::faces::tests::from_a_library();
        let foiled = |faces: &Faces| {
            let drawn = |pose| {
                let mut surface = surfaces::raster_n32_premul((203, 296)).expect("a surface");
                let face = super::face(&kit, faces, &card, (203, 296), pose);
                measure(&face, Constraints::fixed(203, 296)).paint(surface.canvas());
                surface.peek_pixels().expect("pixels").bytes().expect("bytes").to_vec()
            };
            drawn(None) != drawn(Some(LeanPose::REST))
        };
        assert!(!foiled(&faces), "no picture");
        faces.put_sharp(card.id.0, 256, Some(busy((256, 373))));
        assert!(foiled(&faces));
    }

    /// A card larger than its window, as one shown alone is, comes out as if all of its foil had been worked out.
    #[test]
    fn the_foil_of_a_card_larger_than_its_window_is_cut_to_what_there_is_of_it() {
        neue_kit::fonts::draws_its_fastest();
        let picture = busy((300, 435));
        let mut state = 11u32;
        let mut of = |from: f32, to: f32| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            from + (to - from) * ((state >> 8) as f32 / 16_777_216.0)
        };
        for n in 0..240 {
            let (w, h) = (300.0, 435.0);
            let pose = LeanPose { rotation_x: of(-16.0, 16.0), rotation_y: of(-16.0, 16.0), ..LeanPose::REST };
            let (at, by) = ((of(-220.0, 40.0), of(-330.0, 40.0)), of(0.6, 1.8));
            let light = (of(-1.0, 1.0), of(-1.0, 1.0));
            let kind = ["effect", "link", "effect_pendulum", "spell"][n % 4];
            let painted = |all: bool| {
                ALL.set(all);
                let mut surface = surfaces::raster_n32_premul((170, 130)).expect("a window");
                let canvas = surface.canvas();
                canvas.clear(Color::from_rgb(0xf4, 0xf1, 0xea));
                canvas.translate(at).scale((by, by)).concat_44(&lean(&pose, (w, h)));
                canvas.draw_image(&picture, (0.0, 0.0), None);
                holo(canvas, (w, h), light, ArtFrame::of(kind).as_ref());
                ALL.set(false);
                surface.peek_pixels().expect("pixels").bytes().expect("bytes").to_vec()
            };
            let (one, other) = (painted(false), painted(true));
            assert!(one == other, "{n}: {kind} {pose:?} at {at:?} by {by}");
        }
    }

    /// How far one processor may put a point of the card from where another does, in pixels: four of the least steps between two
    /// numbers near 614, the card's longest side here. That is the most by which arm64's own steps (Skia's `mad` fused into one
    /// rounding, and a reciprocal found by two steps from an estimate) part from the ones here over these drawings.
    const STEP: f64 = 4.0 / 16_384.0;

    /// The lines a card's foil ends at all at once: foil on the one side of each, ink or the print on the other.
    struct Lines {
        /// Pixels a row of what is drawn on.
        row: usize,
        /// From a place on it to one on the card.
        back: [f64; 9],
        across: Vec<f64>,
        down: Vec<f64>,
    }

    impl Lines {
        /// Those of a card drawn by [`stamped`].
        fn of(size: (i32, i32), on: &M44, frame: &str, light: (f32, f32)) -> Self {
            let (w, h) = (size.0 as f32, size.1 as f32);
            let there = Matrix::concat(&Matrix::translate((w / 4.0, h / 4.0)), &on.to_m33());
            let mut back = [0.0f32; 9];
            there.invert().expect("a way back").get_9(&mut back);
            let u = uniforms((w, h), light, ArtFrame::of(frame).as_ref(), false);
            let of = |side: f32, from: f32, to: f32| {
                let mut all = vec![u.band, side - u.band];
                if u.art_bevel > 0.0 {
                    all.extend([from, to, from + u.art_bevel, to - u.art_bevel]);
                }
                if u.link {
                    let (middle, deep) = (f32::midpoint(from, to), 2.0 * u.art_bevel);
                    all.extend([from + u.corner, to - u.corner, middle - u.edge, middle + u.edge]);
                    all.extend([from + deep, to - deep]);
                }
                all.into_iter().map(f64::from).collect()
            };
            let [left, top, right, bottom] = u.art;
            let row = (size.0 * 3 / 2) as usize;
            Lines { row, back: back.map(f64::from), across: of(w, left, right), down: of(h, top, bottom) }
        }

        /// How far the middle of the pixel at `at` lies from the nearest of them, on the card.
        fn nearest(&self, at: (usize, usize)) -> f64 {
            let (x, y, b) = (at.0 as f64 + 0.5, at.1 as f64 + 0.5, &self.back);
            let whole = b[6] * x + b[7] * y + b[8];
            let on = [(b[0] * x + b[1] * y + b[2]) / whole, (b[3] * x + b[4] * y + b[5]) / whole];
            let from = |p: f64, lines: &[f64]| lines.iter().map(|line| (p - line).abs()).fold(f64::MAX, f64::min);
            from(on[0], &self.across).min(from(on[1], &self.down))
        }
    }

    /// Apple silicon put this one pixel on the other side of the frame's edge from here (165 of 255 off). It is left out for lying
    /// on the line, and hardly any other is.
    #[test]
    fn only_a_point_on_a_line_is_left_to_either_side_of_it() {
        let size = (421, 614);
        let held = lean(&LeanPose { rotation_x: -11.0, rotation_y: 9.0, lift: 0.12, ..LeanPose::REST }, (421.0, 614.0));
        let lines = Lines::of(size, &held, "effect_pendulum", (0.0, 0.0));
        assert!(lines.nearest((524, 500)) < STEP);
        assert!(lines.nearest((525, 500)) > 0.1);
        let all = (0..921).flat_map(|y| (0..lines.row).map(move |x| (x, y)));
        let left_out = all.filter(|at| lines.nearest(*at) < STEP).count();
        assert!(left_out < 20, "{left_out} of them");
    }

    type Stands = Box<dyn Fn((f32, f32)) -> M44>;

    #[test]
    fn the_processors_foil_is_the_shaders() {
        let leant = |x: f32, y: f32, lift: f32| {
            move |size: (f32, f32)| lean(&LeanPose { rotation_x: x, rotation_y: y, lift, ..LeanPose::REST }, size)
        };
        let ways: [(&str, Stands); 6] = [
            ("still", Box::new(|_| M44::new_identity())),
            ("off the grid", Box::new(|_| M44::translate(0.3, 0.7, 0.0))),
            ("raised", Box::new(|_| M44::scale(1.04, 1.04, 1.0))),
            (
                "on its side",
                Box::new(|(w, h)| {
                    let middle = M44::translate(w / 2.0, h / 2.0, 0.0);
                    let turned = M44::rotate(V3::new(0.0, 0.0, 1.0), std::f32::consts::FRAC_PI_2);
                    M44::concat(&M44::concat(&middle, &turned), &M44::translate(-w / 2.0, -h / 2.0, 0.0))
                }),
            ),
            ("leaning", Box::new(leant(7.0, -5.0, 0.02))),
            ("held", Box::new(leant(-11.0, 9.0, 0.12))),
        ];
        let mut drawn = 0;
        for size in [(70, 102), (140, 204), (421, 614)] {
            for frame in ["effect", "link", "effect_pendulum", "normal"] {
                for light in [(0.0, 0.0), (0.8, -0.6)] {
                    for (way, on) in &ways {
                        let on = on((size.0 as f32, size.1 as f32));
                        let shader = stamped(size, &on, frame, light, true);
                        let here = stamped(size, &on, frame, light, false);
                        let lines = Lines::of(size, &on, frame, light);
                        let off = |(a, b): (&[u8], &[u8])| a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max();
                        let mut either = 0;
                        for (i, most) in shader.chunks(4).zip(here.chunks(4)).map(off).enumerate() {
                            let (at, most) = ((i % lines.row, i / lines.row), most.unwrap_or(0));
                            // Two processors round a point on a line to either side of it, and each is right.
                            assert!(
                                most <= 2 || lines.nearest(at) < STEP,
                                "{size:?} {frame} {light:?} {way}, {at:?}: {most} of 255"
                            );
                            either += usize::from(most > 2);
                        }
                        assert!(either <= 3, "{size:?} {frame} {light:?} {way}: {either} on a line");
                        drawn += 1;
                    }
                }
            }
        }
        assert_eq!(drawn, 144);
        // And it is foil that was compared: one with another light is not the same.
        let flat = M44::new_identity();
        assert_ne!(
            stamped((140, 204), &flat, "effect", (0.0, 0.0), false),
            stamped((140, 204), &flat, "effect", (0.5, 0.0), false)
        );
    }

    #[test]
    fn a_foil_kept_is_the_one_that_would_be_shaded_there() {
        neue_kit::fonts::draws_its_fastest();
        // One of `size` at `at` on a page, some of them over its edges, and none kept before or what others left.
        let drawn = |size: (i32, i32), at: (f32, f32), frame: &str, light: (f32, f32), kept: bool| {
            if !kept {
                AT_REST.set(AtRest::default());
            }
            let mut page = surfaces::raster_n32_premul((900, 700)).expect("a page");
            page.canvas().clear(Color::from_rgb(0x80, 0x40, 0x20)).translate(at);
            let shine = Shine { style: Style::Holo, names: Names::Outlined };
            let name = letters();
            stamp(
                page.canvas(),
                (size.0 as f32, size.1 as f32),
                Some(light),
                ArtFrame::of(frame).as_ref(),
                (shine, Some(&name)),
            );
            page.peek_pixels().expect("pixels").bytes().expect("bytes").to_vec()
        };
        let places = [(0.0, 0.0), (613.0, 401.0), (-37.0, 12.0), (800.0, 90.0), (57.0, 600.0), (57.5, 60.25)];
        for size in [(70, 102), (199, 290)] {
            for frame in ["effect", "link", "effect_pendulum"] {
                for at in places {
                    let rest = drawn(size, at, frame, (0.0, 0.0), true);
                    // Again, now that it is kept, and then with nothing kept.
                    assert!(rest == drawn(size, at, frame, (0.0, 0.0), true), "{size:?} {frame} {at:?}, again");
                    AT_REST.with_borrow(|kept| assert!(!kept.kept.is_empty()));
                    let others = AT_REST.take();
                    assert!(rest == drawn(size, at, frame, (0.0, 0.0), false), "{size:?} {frame} {at:?}");
                    AT_REST.set(others);
                    let lit = drawn(size, at, frame, (0.4, 0.0), true);
                    assert!(lit != rest || at == (800.0, 90.0), "a light on it is its own");
                }
            }
        }
        // As many as there is room for, the last used of them.
        AT_REST.set(AtRest::default());
        for side in 200..260 {
            drawn((side, side), (0.0, 0.0), "effect", (0.0, 0.0), true);
        }
        AT_REST.with_borrow(|kept| {
            let held: usize = kept.kept.iter().map(|(.., i)| i.image_info().compute_min_byte_size()).sum();
            assert!(held <= AT_REST_BYTES && held > AT_REST_BYTES / 2, "{held}");
            assert!(kept.kept.iter().any(|(of, ..)| of.size[0] > 258.0));
        });
    }

    #[test]
    fn the_foils_shader_compiles() {
        let made = RuntimeEffect::make_for_shader(SKSL, None);
        assert!(made.is_ok(), "{:?}", made.err());
        assert!(available());
        let effect = made.expect("compiled");
        let known = [
            "uSize",
            "uFeel",
            "uBand",
            "uGroove",
            "uBevel",
            "uLine",
            "uArtMin",
            "uArtMax",
            "uArtBevel",
            "uLink",
            "uCorner",
            "uEdge",
            "uSheet",
        ];
        let names: Vec<&str> = effect.uniforms().iter().map(skia_safe::runtime_effect::Uniform::name).collect();
        assert_eq!(names, known, "every uniform is given its value");
    }

    /// Where there is no foil such a one takes away what is there, so all of it is laid.
    #[test]
    fn a_foil_that_is_not_laid_over_what_is_there_is_never_cut() {
        let (w, h) = (300.0, 435.0);
        let art = ArtFrame::of("effect");
        let painted = |all: bool| {
            ALL.set(all);
            // The middle of the artwork, which has none.
            let mut surface = surfaces::raster_n32_premul((60, 60)).expect("a window");
            surface.canvas().clear(Color::RED).translate((-120.0, -150.0));
            let shape = Path::rect(skia_safe::Rect::from_wh(w, h), None);
            fill(surface.canvas(), &shape, &uniforms((w, h), (0.3, 0.2), art.as_ref(), false), BlendMode::SrcIn);
            ALL.set(false);
            surface.peek_pixels().expect("pixels").get_color((30, 30))
        };
        assert_eq!((painted(false), painted(true)), (Color::TRANSPARENT, Color::TRANSPARENT));
    }

    #[test]
    fn a_sheet_is_put_down_as_the_whole_of_it_would_be() {
        neue_kit::fonts::draws_its_fastest();
        for (size, frame) in [((140, 204), "effect"), ((199, 290), "link"), ((199, 290), "effect_pendulum")] {
            let (w, h) = (size.0 as f32, size.1 as f32);
            let mut sheet = surfaces::raster_n32_premul(size).expect("a sheet");
            let (shine, art) = (Shine { style: Style::Holo, names: Names::Outlined }, ArtFrame::of(frame));
            stamp(sheet.canvas(), (w, h), None, art.as_ref(), (shine, Some(&letters())));
            let sheet = sheet.image_snapshot();
            let drawn = |put: &dyn Fn(&Canvas)| {
                let mut page = surfaces::raster_n32_premul((size.0 * 3 / 2, size.1 * 3 / 2)).expect("a page");
                page.canvas().clear(Color::from_rgb(0x80, 0x40, 0x20)).translate((w / 4.0, h / 4.0));
                page.canvas().concat_44(&lean(&LeanPose { rotation_x: 6.0, spin: 3.0, ..LeanPose::REST }, (w, h)));
                put(page.canvas());
                page.peek_pixels().expect("pixels").bytes().expect("bytes").to_vec()
            };
            let whole = drawn(&|canvas| {
                let smooth = SamplingOptions::from(FilterMode::Linear);
                canvas.draw_image_with_sampling_options(&sheet, (0.0, 0.0), smooth, None);
            });
            assert!(whole == drawn(&|canvas| put_down(canvas, &sheet, (w, h), art.as_ref())), "{size:?} {frame}");
        }
    }

    #[test]
    fn a_lean_brings_its_near_edge_up() {
        let size = (100.0, 140.0);
        // How wide an edge is drawn, and how high, once seen in perspective.
        let point = |m: &M44, x: f32, y: f32| {
            let v = m.map(x, y, 0.0, 1.0);
            let V4 { x, y, w, .. } = v;
            (x / w, y / w)
        };
        let up = lean(&LeanPose { rotation_x: -8.0, ..LeanPose::REST }, size);
        let across = |y: f32| point(&up, 100.0, y).0 - point(&up, 0.0, y).0;
        assert!(
            across(0.0) > 101.0 && across(140.0) < 99.0,
            "a negative turn about x brings the top edge near, whatever `LeanPose` says of it"
        );
        let right = lean(&LeanPose { rotation_y: 8.0, ..LeanPose::REST }, size);
        let down = |x: f32| point(&right, x, 140.0).1 - point(&right, x, 0.0).1;
        assert!(down(100.0) > 141.0 && down(0.0) < 139.0, "a positive turn about y brings the right edge near");
        let middle = point(&right, 50.0, 70.0);
        assert!((middle.0 - 50.0).abs() < 0.01 && (middle.1 - 70.0).abs() < 0.01, "about its middle: {middle:?}");
    }
}
