//! A card's face alone, as `NeueCard` draws it for the companion: its picture, the holographic foil round its border and
//! its art frame (`Holo.kt`), and the lean of the hand that holds it (`NeueCard`'s `graphicsLayer`, `companionPose`). The
//! foil is part of the card, so it has colour where chrome has none: Neue UI's law names this file for it.
//!
//! The shader is Kotlin's own (`holo.sksl`, held to `Holo.kt`'s text by `neue-lanes/tests/companion_pins.rs`), run by Skia
//! at every Android version; Kotlin's needs Android 13 and draws its two-hue band below it.

use std::rc::Rc;

use neue_core::layout::art_frame::{self, ArtFrame};
use neue_core::model::card::Card;
use neue_core::motion::lean_pose::{LeanPose, MAX_DEGREES};
use neue_kit::kit::Kit;
use neue_kit::layout::{Modifier, Node, Painter, Rect};
use skia_safe::{BlendMode, Canvas, Data, M44, Paint, PathBuilder, PathFillType, RuntimeEffect, V3};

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

/// The shader's uniforms for a card `w` × `h` pixels under a light at `feel`.
fn uniforms(
    effect: &RuntimeEffect,
    (w, h): (f32, f32),
    feel: (f32, f32),
    frame: Option<&ArtFrame>,
    whole: bool,
) -> Data {
    let art = frame.map_or([0.0; 4], |f| [f.left * w, f.top * h, f.right * w, f.bottom * h]);
    let mut bytes = vec![0u8; effect.uniform_size()];
    for uniform in effect.uniforms() {
        let values: &[f32] = match uniform.name() {
            "uSize" => &[w, h],
            "uFeel" => &[feel.0, feel.1],
            "uBand" => &[(w * BAND).max(1.0)],
            "uGroove" => &[(w * 0.004).max(3.0)],
            "uBevel" => &[(w * 0.006).max(1.5)],
            "uLine" => &[hairline(w)],
            "uArtMin" => &[art[0], art[1]],
            "uArtMax" => &[art[2], art[3]],
            "uArtBevel" => &[frame.map_or(0.0, |f| (f.bevel * w).max(1.0))],
            "uLink" => &[if frame.is_some_and(|f| f.interrupted) { 1.0 } else { 0.0 }],
            "uCorner" => &[art_frame::LINK_CORNER * w],
            "uEdge" => &[art_frame::LINK_EDGE_HALF * w],
            // `uSheet`: the foil everywhere, for a shape it is kept inside; on a card, its border and its frame alone.
            _ => &[if whole { 1.0 } else { 0.0 }],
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

/// `drawHolo`: the foil over a card `w` × `h` pixels drawn from the canvas' corner, its border and its art frame alone shaded.
pub(crate) fn holo(canvas: &Canvas, (w, h): (f32, f32), feel: (f32, f32), frame: Option<&ArtFrame>) {
    if w < 8.0 {
        return;
    }
    let paint = HOLO.with(|effect| {
        let effect = effect.as_ref()?;
        let shader = effect.make_shader(uniforms(effect, (w, h), feel, frame, false), &[], None)?;
        let mut paint = Paint::default();
        paint.set_anti_alias(true);
        paint.set_shader(shader);
        Some(paint)
    });
    let Some(paint) = paint else { return };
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
    canvas.draw_path(&region.detach(), &paint);
}

/// `drawHoloSheet`: the foil over the whole of a sheet `w` × `h` pixels at the canvas' corner, laid on what is there by
/// `blend`. Nothing where its shader does not compile.
pub(crate) fn sheet(canvas: &Canvas, (w, h): (f32, f32), feel: (f32, f32), blend: BlendMode) {
    let shader = HOLO.with(|effect| {
        let effect = effect.as_ref()?;
        effect.make_shader(uniforms(effect, (w, h), feel, None, true), &[], None)
    });
    let Some(shader) = shader else { return };
    let mut paint = Paint::default();
    paint.set_anti_alias(true).set_shader(shader).set_blend_mode(blend);
    canvas.draw_rect(skia_safe::Rect::from_wh(w, h), &paint);
}

/// The layer a leaning card is drawn in (`graphicsLayer`): turned about its middle by `pose`, its nearest edge up, seen
/// from [`EYE_WIDTHS`] of its width away.
pub fn lean(pose: &LeanPose, (w, h): (f32, f32)) -> M44 {
    let (across, down) = (w / 2.0, h / 2.0);
    let mut eye = M44::new_identity();
    // `w' = 1 - z / distance`: what is nearer the eye is drawn larger.
    eye.set_rc(3, 2, -1.0 / (w * EYE_WIDTHS).max(1.0));
    // Skia's y runs down the page and its z toward the eye, so a positive turn about x takes the bottom edge toward the
    // eye and one about y the left edge; the pose is written the other way round, the top and the right edge up.
    let x = M44::rotate(V3::new(1.0, 0.0, 0.0), -pose.rotation_x.to_radians());
    let y = M44::rotate(V3::new(0.0, 1.0, 0.0), -pose.rotation_y.to_radians());
    let mut out = M44::translate(across, down, 0.0);
    for step in [&eye, &x, &y, &M44::translate(-across, -down, 0.0)] {
        out = M44::concat(&out, step);
    }
    out
}

/// `card`'s face alone, `width` × `height` pixels: with no `pose` its picture as the gallery draws it; with one, foiled and
/// leaning.
pub fn face(kit: &Kit, faces: &Faces, card: &Card, (width, height): (i32, i32), pose: Option<LeanPose>) -> Node {
    let plain = faces::picture(kit, faces, Slot::Reader, card, width);
    let ready = faces.has(card.id.0) || faces.has_whole(card.id.0);
    let frame = ArtFrame::of(&card.frame_type);
    let draw = Painter(Rc::new(move |canvas: &Canvas, bounds: Rect| {
        let size = (bounds.width as f32, bounds.height as f32);
        let saved = canvas.save();
        canvas.translate((bounds.x as f32, bounds.y as f32));
        let at = Rect { x: 0, y: 0, ..bounds };
        match &pose {
            Some(pose) => {
                if *pose != LeanPose::REST {
                    canvas.concat_44(&lean(pose, size));
                }
                (plain.0)(canvas, at);
                if ready {
                    holo(canvas, size, pose.light(MAX_DEGREES), frame.as_ref());
                }
            }
            None => (plain.0)(canvas, at),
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
    use skia_safe::V4;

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

    #[test]
    fn a_lean_brings_its_near_edge_up() {
        let size = (100.0, 140.0);
        // How wide an edge is drawn, and how high, once seen in perspective.
        let point = |m: &M44, x: f32, y: f32| {
            let v = m.map(x, y, 0.0, 1.0);
            let V4 { x, y, w, .. } = v;
            (x / w, y / w)
        };
        let up = lean(&LeanPose { rotation_x: 8.0, ..LeanPose::REST }, size);
        let across = |y: f32| point(&up, 100.0, y).0 - point(&up, 0.0, y).0;
        assert!(across(0.0) > 101.0 && across(140.0) < 99.0, "a positive turn about x brings the top edge near");
        let right = lean(&LeanPose { rotation_y: 8.0, ..LeanPose::REST }, size);
        let down = |x: f32| point(&right, x, 140.0).1 - point(&right, x, 0.0).1;
        assert!(down(100.0) > 141.0 && down(0.0) < 139.0, "a positive turn about y brings the right edge near");
        let middle = point(&right, 50.0, 70.0);
        assert!((middle.0 - 50.0).abs() < 0.01 && (middle.1 - 70.0).abs() < 0.01, "about its middle: {middle:?}");
    }
}
