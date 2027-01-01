//! Neue UI's cursor as the builder draws it (`docs/neue-ui/CURSOR.md`, NEUE-UI §8; `NeueCursor.kt`'s `CursorLayer`): a
//! triangle, and its caption bare type beside it. The arithmetic is the ported `TriangleCursor`
//! ([`neue_core::input::triangle_cursor`]); what the pointer is over is the builder's hands' ([`crate::desk`]).
//!
//! - **The caption** says what a press does on what the pointer is over: a card's `Select`, paper edged in ink so it
//!   reads on any art, standing beside the triangle's base, placed where the pointer came onto the card and moved only
//!   when the pointer has gone a whole line from there, as `NeueCursor.refresh` places it.
//! - **The triangle** is paper edged in ink, its tip at the pointer, leaning [`triangle_cursor::LEAN_DEGREES`]. Where
//!   the platform can show it as its own pointer, the window does ([`triangle_image`]) and the page draws only the
//!   caption; where it cannot (the studio, a test), the page draws it too ([`draw_triangle`]).
//!
//! Neue UI's law names this file for the triangle's lines.

use std::rc::Rc;

use neue_core::input::cursor_target::{CursorBox, CursorMode, CursorTarget};
use neue_core::input::triangle_cursor::{self, Pointer};
use neue_kit::kit::{Kit, Role};
use neue_kit::layout::{Modifier, Node, Painter};
use neue_kit::press::Press;
use neue_kit::text;
use neue_kit::tokens::tokens;
use skia_safe::{AlphaType, Canvas, ColorType, ImageInfo, Paint, PaintStyle, Path, PathBuilder, surfaces};

/// What the caption says and where it was placed: the pointer's place, in pixels, when it was.
#[derive(Debug, Clone, PartialEq)]
pub struct Caption {
    /// What it was placed for: the target's name on the page.
    pub hook: String,
    /// Its words.
    pub words: String,
    /// The pointer where it was placed, in pixels.
    pub at: (f32, f32),
    /// Said quietly, for a reason something cannot be pressed.
    pub quiet: bool,
    /// Over a card's art: paper edged in ink.
    pub over_art: bool,
    /// The target it stands at the foot of, left, top, right and bottom in pixels; none for one placed by the pointer.
    pub foot: Option<[f32; 4]>,
    /// The control a finger is held on, which it stands clear of, above or below; none for a pointer's.
    pub clear: Option<[f32; 4]>,
}

/// How far a held control's name stands from it, in dp (`ClearOfTheFinger`).
const CLEAR: f32 = 12.0;

/// What a finger held on something is told of it: what a pointer over it is, without the keys that do the same, and clear of the hand
/// (`PlatformTip`).
pub fn held(press: &Press, bounds: [f32; 4], density: f32) -> Option<Caption> {
    let target = press_target(press, bounds);
    let tip = press.tip.as_ref().map(|tip| press.tip_words.and_then(|end| tip.get(..end)).unwrap_or(tip));
    let hook = (press.name.as_str(), Some(&target));
    let said = caption(None, hook, tip, (bounds[0], bounds[1]), density)?;
    Some(Caption { clear: Some(bounds), over_art: false, foot: None, ..said })
}

/// Something to press as the cursor knows it (`cursorPointer`, `cursorTip`), at `bounds` in pixels.
pub fn press_target(press: &Press, bounds: [f32; 4]) -> CursorTarget {
    let bounds = CursorBox { x: bounds[0], y: bounds[1], w: bounds[2] - bounds[0], h: bounds[3] - bounds[1] };
    let mode = match (press.off, press.text) {
        (true, _) => CursorMode::No,
        (false, true) => CursorMode::Text,
        (false, false) => CursorMode::Pointer,
    };
    CursorTarget {
        caption: press.caption.clone(),
        label: press.label.clone(),
        shows_words: press.shows_words,
        emphasis: press.emphasis,
        reason: press.reason.clone(),
        ..CursorTarget::new(mode, bounds)
    }
}

/// The keyboard's place in a list the keys walk (`FocusMark`): the cursor's small triangle in ink, its room kept whether it
/// is drawn or not.
pub fn focus_mark(kit: &Kit, shown: bool) -> Node {
    marked(kit, shown, kit.colors.ink, None)
}

/// The same at a card's corner on the duel's table, in paper with an ink edge: seen on any art.
pub(crate) fn focus_mark_on_card(kit: &Kit) -> Node {
    marked(kit, true, kit.colors.paper, Some(kit.colors.ink))
}

fn marked(kit: &Kit, shown: bool, fill: skia_safe::Color, edge: Option<skia_safe::Color>) -> Node {
    let mut mark = Node::space();
    if shown {
        let density = kit.density;
        mark =
            mark.with(Modifier::Draw(Painter::still(Rc::new(move |canvas: &Canvas, at: neue_kit::layout::Rect| {
                let path = focus_path((at.x as f32, at.y as f32), density);
                let mut paint = Paint::default();
                paint.set_anti_alias(true);
                paint.set_color(fill);
                canvas.draw_path(&path, &paint);
                if let Some(edge) = edge {
                    paint.set_color(edge);
                    paint.set_style(skia_safe::PaintStyle::Stroke);
                    paint.set_stroke_width(density);
                    canvas.draw_path(&path, &paint);
                }
            }))));
    }
    mark.with(Modifier::Width(kit.px(triangle_cursor::FOCUS_W)))
        .with(Modifier::Height(kit.px(triangle_cursor::FOCUS_H)))
}

/// A card under the pointer as the cursor knows it (`cursorPointer(caption = "Select", label = name, emphasis =
/// true)`): something to press, which shows no words of its own, at `bounds` in pixels.
pub fn card_target(name: &str, bounds: [f32; 4]) -> CursorTarget {
    let bounds = CursorBox { x: bounds[0], y: bounds[1], w: bounds[2] - bounds[0], h: bounds[3] - bounds[1] };
    CursorTarget {
        caption: Some("Select".to_string()),
        label: Some(name.to_string()),
        emphasis: true,
        ..CursorTarget::new(CursorMode::Pointer, bounds)
    }
}

/// `refresh`'s caption: what the pointer at `at` over `target` (named `hook` on the page; in pixels, the page `density`
/// pixels a dp) says, placed anew only for another target, other words, a target that has moved, or a pointer a whole line
/// from where `last` was.
pub fn caption(
    last: Option<&Caption>,
    (hook, target): (&str, Option<&CursorTarget>),
    tip: Option<&str>,
    at: (f32, f32),
    density: f32,
) -> Option<Caption> {
    let mode = triangle_cursor::mode_of(target, None);
    let dp = target.map(|t| {
        let b = t.bounds;
        CursorTarget {
            bounds: CursorBox { x: b.x / density, y: b.y / density, w: b.w / density, h: b.h / density },
            font_size: t.font_size / density,
            ..t.clone()
        }
    });
    let words = triangle_cursor::caption(mode, dp.as_ref(), None, tip).ok().flatten()?.shown();
    let by_pointer = triangle_cursor::by_pointer(mode, dp.as_ref());
    let foot = target.filter(|_| !by_pointer).map(|t| t.bounds).map(|b| [b.x, b.y, b.x + b.w, b.y + b.h]);
    let last = last.filter(|l| l.hook == hook);
    if let Some(last) = last.filter(|l| l.words == words && l.foot == foot)
        && !(by_pointer
            && triangle_cursor::stepped(last.at.0 / density, last.at.1 / density, at.0 / density, at.1 / density))
    {
        return Some(last.clone());
    }
    // At a target's foot it starts where the pointer came in, wherever the target has gone since.
    let at = last.filter(|l| foot.is_some() && l.foot.is_some()).map_or(at, |l| l.at);
    let over_art = target.is_some_and(|t| t.emphasis);
    Some(Caption { hook: hook.to_string(), words, at, quiet: mode == CursorMode::No, over_art, foot, clear: None })
}

/// The focus mark in the gutter before the control the keys are on, `at` in pixels (`CursorLayer`'s mark, NEUE-UI §6.6).
pub fn draw_focus(canvas: &Canvas, kit: &Kit, at: [f32; 4]) {
    let s = kit.density;
    let bounds = CursorBox { x: at[0] / s, y: at[1] / s, w: (at[2] - at[0]) / s, h: (at[3] - at[1]) / s };
    let (x, y) = triangle_cursor::focus_at(&bounds);
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    paint.set_color(kit.colors.ink);
    canvas.draw_path(&focus_path((x * s, y * s), s), &paint);
}

/// The mark's path, its top-left corner at `at`.
fn focus_path(at: (f32, f32), density: f32) -> Path {
    let p = triangle_cursor::focus_mark();
    let place = |i: usize| (at.0 + p[i] * density, at.1 + p[i + 1] * density);
    let mut path = PathBuilder::new();
    path.move_to(place(0));
    path.line_to(place(2));
    path.line_to(place(4));
    path.close();
    path.detach()
}

/// The caption drawn on a page `size` pixels: Label, beside the triangle's base and kept inside the window; over art
/// each glyph's outline in ink under paper, else the words in ink with a paper halo round each glyph.
pub fn draw_caption(canvas: &Canvas, kit: &Kit, caption: &Caption, size: (i32, i32)) {
    let s = kit.density;
    let role = &tokens().types.label;
    let (edge, fill) = if caption.over_art {
        (kit.colors.ink, kit.colors.paper)
    } else {
        (kit.colors.paper, if caption.quiet { kit.colors.quiet } else { kit.colors.ink })
    };
    let width = 2.0 * s * if caption.over_art { triangle_cursor::EDGE } else { triangle_cursor::HALO };
    let stroked = text::outlined(&kit.fonts, role, edge, kit.sp(Role::Label), kit.raster, (&caption.words, width));
    let filled = text::words(&kit.fonts, role, fill, kit.sp(Role::Label), kit.raster, &caption.words);
    let (cap_w, cap_h) = (filled.max_width().ceil(), filled.height().ceil());
    if let Some([left, top, right, bottom]) = caption.clear {
        let (wide, tall) = (size.0 as f32, size.1 as f32);
        let x = (f32::midpoint(left, right) - cap_w / 2.0).min(wide - cap_w - CLEAR * s).max(CLEAR * s);
        let above = top - CLEAR * s - cap_h;
        let y = if above >= 0.0 { above } else { (bottom + CLEAR * s).min(tall - cap_h) };
        stroked.paint(canvas, (x, y));
        filled.paint(canvas, (x, y));
        return;
    }
    let foot = caption.foot.map(|b| CursorBox { x: b[0] / s, y: b[1] / s, w: (b[2] - b[0]) / s, h: (b[3] - b[1]) / s });
    let Ok((left, top)) = triangle_cursor::caption_at(
        foot.as_ref(),
        foot.is_none(),
        caption.at.0 / s,
        caption.at.1 / s,
        cap_w / s,
        cap_h / s,
        size.0 as f32 / s,
        size.1 as f32 / s,
    ) else {
        return;
    };
    stroked.paint(canvas, (left * s, top * s));
    filled.paint(canvas, (left * s, top * s));
}

/// The triangle's path in pixels, its tip at `at`.
fn triangle(at: (f32, f32), density: f32) -> Path {
    let p = triangle_cursor::triangle();
    let mut path = PathBuilder::new();
    path.move_to((at.0 + p[0] * density, at.1 + p[1] * density));
    path.line_to((at.0 + p[2] * density, at.1 + p[3] * density));
    path.line_to((at.0 + p[4] * density, at.1 + p[5] * density));
    path.close();
    path.detach()
}

/// The pointer at `at` drawn on the page, as the layer draws it where the platform cannot: paper edged in ink, hollow
/// while a button is held.
pub fn draw_triangle(canvas: &Canvas, kit: &Kit, at: (f32, f32), pressed: bool) {
    let pointer = triangle_cursor::pointer_of(CursorMode::Default, None, pressed, false);
    let path = triangle(at, kit.density);
    let mut paint = Paint::default();
    paint.set_anti_alias(true);
    if pointer != Pointer::Hollow {
        paint.set_color(kit.colors.paper);
        paint.set_style(PaintStyle::Fill);
        canvas.draw_path(&path, &paint);
    }
    paint.set_color(kit.colors.ink);
    paint.set_style(PaintStyle::Stroke);
    let line = if pointer == Pointer::Hollow { triangle_cursor::HOLLOW } else { triangle_cursor::EDGE };
    paint.set_stroke_width(line * kit.density);
    canvas.draw_path(&path, &paint);
}

/// A pointer image: straight RGBA, its width and height, and where its tip is.
pub type PointerImage = (Vec<u8>, u16, u16, (u16, u16));

/// The triangle as a pointer image for the window's system to show (`CursorImages`).
pub fn triangle_image(kit: &Kit) -> Option<PointerImage> {
    let s = kit.density;
    let pad = (2.0 * s).ceil();
    let side = ((triangle_cursor::HEIGHT + triangle_cursor::WIDTH) * s + 2.0 * pad).ceil();
    pointer_image(side, pad, &|canvas| draw_triangle(canvas, kit, (pad, pad), false))
}

/// Chessy's paw as one, its middle on the point it touches, squashed while a button is held (`CursorMode.PAW`).
pub fn paw_image(kit: &Kit, pressed: bool) -> Option<PointerImage> {
    let middle = (14.0 * kit.density).ceil();
    let draws = |canvas: &Canvas| crate::chessy::paw(canvas, (middle, middle), kit.density, pressed, &kit.colors);
    pointer_image(middle * 2.0, middle, &draws)
}

/// What `paints` paints in a square `side` pixels, its tip as far in from the corner as `tip` each way.
fn pointer_image(side: f32, tip: f32, paints: &dyn Fn(&Canvas)) -> Option<PointerImage> {
    let side = side as i32;
    let drawn = ImageInfo::new((side, side), ColorType::RGBA8888, AlphaType::Premul, None);
    let mut surface = surfaces::raster(&drawn, None, None)?;
    paints(surface.canvas());
    // Read back in straight colour, as a system's pointer image takes it.
    let straight = ImageInfo::new((side, side), ColorType::RGBA8888, AlphaType::Unpremul, None);
    let row = usize::try_from(side).ok()? * 4;
    let mut pixels = vec![0u8; row * usize::try_from(side).ok()?];
    if !surface.read_pixels(&straight, &mut pixels, row, (0, 0)) {
        return None;
    }
    let side = u16::try_from(side).ok()?;
    let tip = u16::try_from(tip as i32).ok()?;
    Some((pixels, side, side, (tip, tip)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_card_s_caption_stays_until_the_pointer_has_gone_a_line() {
        let card = card_target("Made-up Lantern", [400.0, 80.0, 512.0, 243.0]);
        let first = caption(None, ("a", Some(&card)), None, (450.0, 150.0), 1.0).expect("a caption");
        assert_eq!((first.words.as_str(), first.at, first.over_art), ("Select", (450.0, 150.0), true));
        // Less than a line away it stays where it was placed; a whole line, and it moves.
        assert_eq!(
            caption(Some(&first), ("a", Some(&card)), None, (470.0, 170.0), 1.0).expect("kept").at,
            (450.0, 150.0)
        );
        assert_eq!(
            caption(Some(&first), ("a", Some(&card)), None, (474.0, 150.0), 1.0).expect("moved").at,
            (474.0, 150.0)
        );
        // Onto another card, however near, it is placed anew.
        assert_eq!(
            caption(Some(&first), ("b", Some(&card)), None, (452.0, 150.0), 1.0).expect("anew").at,
            (452.0, 150.0)
        );
        // Over nothing to press, nothing is said.
        assert!(caption(Some(&first), ("", None), None, (10.0, 10.0), 1.0).is_none());
    }

    #[test]
    fn a_caption_goes_with_a_target_that_moves_under_a_still_pointer() {
        let field = |top: f32, bottom: f32| CursorTarget {
            caption: Some("Edit".to_string()),
            ..CursorTarget::new(CursorMode::Pointer, CursorBox { x: 100.0, y: top, w: 80.0, h: bottom - top })
        };
        let (before, after) = (field(100.0, 120.0), field(112.0, 132.0));
        let first = caption(None, ("field", Some(&before)), None, (130.0, 115.0), 1.0).expect("a caption");
        assert_eq!((first.foot, first.at), (Some([100.0, 100.0, 180.0, 120.0]), (130.0, 115.0)));
        let kept = caption(Some(&first), ("field", Some(&before)), None, (170.0, 110.0), 1.0).expect("kept");
        assert_eq!(kept.at, first.at, "along its target it stays where the pointer came in");
        let moved = caption(Some(&first), ("field", Some(&after)), None, (170.0, 115.0), 1.0).expect("moved");
        assert_eq!((moved.foot, moved.at), (Some([100.0, 112.0, 180.0, 132.0]), first.at), "at its foot, where it is");
        let other = caption(Some(&first), ("next", Some(&after)), None, (170.0, 115.0), 1.0).expect("another's");
        assert_eq!(other.at, (170.0, 115.0));
    }

    #[test]
    fn the_triangle_as_the_system_s_pointer_is_paper_with_its_tip_at_the_hot_spot() {
        let kit = Kit::new(
            neue_kit::fonts::Fonts::new().expect("the fonts"),
            *tokens().colors(neue_kit::tokens::Look::Light, false),
            1.0,
        );
        let (pixels, w, h, (tx, ty)) = triangle_image(&kit).expect("an image");
        assert_eq!(pixels.len(), usize::from(w) * usize::from(h) * 4);
        // Inside the triangle, below and a little right of the tip: opaque paper.
        let at = |x: usize, y: usize| &pixels[(y * usize::from(w) + x) * 4..][..4];
        let inside = at(usize::from(tx) + 4, usize::from(ty) + 10);
        assert_eq!(inside[3], 255, "{inside:?}");
        assert_eq!(&inside[..3], &[kit.colors.paper.r(), kit.colors.paper.g(), kit.colors.paper.b()]);
        // Far from it: clear.
        assert_eq!(at(usize::from(w) - 1, 0)[3], 0);
    }
}
