//! Neue UI's cursor as arithmetic: ported from `core/input/TriangleCursor.kt`.
//!
//! Which pointer the system shows, what the caption says, where it stands, and when it moves (`docs/neue-ui/CURSOR.md`).
//! The caption stands by its target, not by the pointer: it is placed when the target changes and stays while the
//! pointer moves over it, and a wide target places it by the pointer in steps of a whole line ([`STEP`]). One frame per
//! target entered, none for a move within one.
//!
//! Every length is in dp (window pixels over density). Kotlin's float arithmetic is followed step for step: its
//! `maxOf` lets not a number through where Rust's does not, and its `roundToInt` rounds a half up on the exact value
//! and throws on not a number, which here is [`CannotRoundNaN`].
//!
//! Parity lane: `triangle-cursor`.

use crate::input::cursor_target::{CursorBox, CursorBusy, CursorCaption, CursorMode, CursorTarget};
use crate::input::{coerce_in, double_to_float, int_to_float, max, round_to_int};

/// `HEIGHT`: the triangle is this tall along its axis, its tip the hotspot.
pub const HEIGHT: f32 = 16.0;
/// `WIDTH`: and this wide across its base.
pub const WIDTH: f32 = 11.0;
/// `LEAN_DEGREES`: leaning left as a pointer does, its axis this far from straight down, toward the right.
pub const LEAN_DEGREES: f32 = 20.0;
/// `EDGE`: the ink edge round the paper triangle.
pub const EDGE: f32 = 1.0;
/// `HOLLOW`: the hollow triangle's line while a button is held.
pub const HOLLOW: f32 = 1.5;
/// `HALO`: the paper halo round each glyph of a caption on a flat ground, outside the letter.
pub const HALO: f32 = 2.0;
/// `STEP`: a wide target's caption moves only once the pointer is a whole line from where it was placed.
pub const STEP: f32 = 24.0;
/// `GAP`: from the target's foot, or the triangle's base, to the caption.
pub const GAP: f32 = 4.0;
/// `BESIDE`: from the pointer's tip to where the caption's words start, clear of the triangle.
pub const BESIDE: f32 = 14.0;
/// `BELOW`: below the pointer's tip, where a caption placed by the pointer stands, under the triangle's base.
pub const BELOW: f32 = 18.0;
/// `MARGIN`: the window's edge the caption keeps clear of.
pub const MARGIN: f32 = 4.0;
/// `WIDE_W`: a target this wide places its caption by the pointer.
pub const WIDE_W: f32 = 480.0;
/// `TALL_H`: and one this tall.
pub const TALL_H: f32 = 72.0;
/// `FOCUS_W`: the focus mark, a small triangle pointing at the control the keys are on, this wide.
pub const FOCUS_W: f32 = 8.0;
/// `FOCUS_H`: and this tall.
pub const FOCUS_H: f32 = 9.0;
/// `FOCUS_GAP`: in the gutter this far before the control.
pub const FOCUS_GAP: f32 = 4.0;
/// `CARET_H`: the caret over text, as tall as a line of 14.
pub const CARET_H: f32 = 20.0;
/// `CARET_CAP`: capped by a small triangle this wide.
pub const CARET_CAP: f32 = 6.0;

kotlin_enum! {
    /// `TriangleCursor.Pointer`: what the system shows, or the layer draws where the system cannot.
    pub enum Pointer {
        /// The paper triangle.
        Solid = "SOLID",
        /// The hollow one, while a button is held.
        Hollow = "HOLLOW",
        /// Half of one, over what is disabled.
        Half = "HALF",
        /// The caret, over text.
        Caret = "CARET",
        /// Two triangles across, to resize sideways.
        ResizeH = "RESIZE_H",
        /// Two triangles up and down.
        ResizeV = "RESIZE_V",
        /// None at all.
        Hidden = "HIDDEN",
        /// The system's own.
        System = "SYSTEM",
    }
}

/// Where Kotlin's `roundToInt` throws `IllegalArgumentException`: a place or a percentage that is not a number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CannotRoundNaN;

/// `triangle()`: the triangle's three corners, tip first at (0, 0), as x, y pairs. Its sine and cosine are taken of
/// the double, as Kotlin's `sin` of a float is, and narrowed.
#[must_use]
pub fn triangle() -> [f32; 6] {
    let a = LEAN_DEGREES * std::f32::consts::PI / 180.0;
    // The axis from the tip to the base's middle, and across the base.
    let ax = double_to_float(f64::from(a).sin());
    let ay = double_to_float(f64::from(a).cos());
    let bx = ay;
    let by = -ax;
    let mx = ax * HEIGHT;
    let my = ay * HEIGHT;
    let h = WIDTH / 2.0;
    [0.0, 0.0, mx + bx * h, my + by * h, mx - bx * h, my - by * h]
}

/// `focusMark()`: the focus mark's corners, its tip on the right at ([`FOCUS_W`], half of [`FOCUS_H`]).
#[must_use]
pub fn focus_mark() -> [f32; 6] {
    [0.0, 0.0, FOCUS_W, FOCUS_H / 2.0, 0.0, FOCUS_H]
}

/// `focusAt(bounds)`: where the focus mark stands for a control, in the gutter before it and never left of the
/// window, on its middle. Its top-left.
#[must_use]
pub fn focus_at(bounds: &CursorBox) -> (f32, f32) {
    let x = bounds.x - FOCUS_GAP - FOCUS_W;
    (if x < 0.0 { 0.0 } else { x }, bounds.y + bounds.h / 2.0 - FOCUS_H / 2.0)
}

/// `innermost`: the target under (`x`, `y`), the smallest of those holding it; of two the same size, the later. A box
/// of no finite area is never one.
pub fn innermost<T>(targets: &[T], x: f32, y: f32, bounds_of: impl Fn(&T) -> CursorBox) -> Option<&T> {
    let mut best = None;
    let mut best_area = f32::MAX;
    for t in targets {
        let b = bounds_of(t);
        if !b.contains(x, y) {
            continue;
        }
        if b.area() <= best_area {
            best = Some(t);
            best_area = b.area();
        }
    }
    best
}

/// `modeOf`: busy over everything, else the target's own, else the default.
#[must_use]
pub fn mode_of(target: Option<&CursorTarget>, busy: Option<&CursorBusy>) -> CursorMode {
    match (busy, target) {
        (Some(_), _) => CursorMode::Busy,
        (None, None) => CursorMode::Default,
        (None, Some(t)) => t.mode,
    }
}

/// `pointerOf`: the system's own for a native target; none while `hidden` or petting; half over what is disabled; a
/// caret over text; two triangles to resize, up and down for a rule taller than half again its width; hollow while a
/// button is held; else solid.
#[must_use]
pub fn pointer_of(mode: CursorMode, target: Option<&CursorTarget>, pressed: bool, hidden: bool) -> Pointer {
    if mode == CursorMode::Native {
        Pointer::System
    } else if hidden || mode == CursorMode::Paw {
        Pointer::Hidden
    } else if mode == CursorMode::No {
        Pointer::Half
    } else if mode == CursorMode::Text {
        Pointer::Caret
    } else if mode == CursorMode::Drag {
        match target {
            Some(t) if !t.slider && t.bounds.h > t.bounds.w * 1.5 => Pointer::ResizeV,
            _ => Pointer::ResizeH,
        }
    } else if pressed {
        Pointer::Hollow
    } else {
        Pointer::Solid
    }
}

/// `caption`: what the caption says, or nothing.
///
/// Busy says its label (`Working` by default) and percentage. A target that shows no words says its label, unless it
/// has a caption of its own, which it says; a disabled one says why; a field says Edit until it has focus; a drag its
/// name and live value. Where the target says nothing, a `tip` is said, but never over a disabled or a native one.
///
/// # Errors
///
/// [`CannotRoundNaN`] where busy's percentage is not a number.
pub fn caption(
    mode: CursorMode,
    target: Option<&CursorTarget>,
    busy: Option<&CursorBusy>,
    tip: Option<&str>,
) -> Result<Option<CursorCaption>, CannotRoundNaN> {
    if mode == CursorMode::Busy {
        let pct = match busy.and_then(|b| b.pct) {
            Some(p) => format!("{}%", round_to_int(p).ok_or(CannotRoundNaN)?),
            None => String::new(),
        };
        let text = busy.and_then(|b| b.label.clone()).unwrap_or_else(|| "Working".to_string());
        return Ok(Some(CursorCaption { text, value: pct }));
    }
    let own = match (mode, target) {
        (CursorMode::Pointer, Some(t)) => match (&t.caption, &t.label) {
            (Some(c), _) => Some(CursorCaption::of(c)),
            (None, Some(l)) if !t.shows_words => Some(CursorCaption::of(l)),
            _ => None,
        },
        (CursorMode::Text, Some(t)) if !t.focused && !t.read_only => {
            Some(CursorCaption::of(t.caption.as_deref().unwrap_or("Edit")))
        }
        (CursorMode::Drag, _) => {
            let name = target.and_then(|t| t.caption.as_deref().or(t.label.as_deref())).unwrap_or("");
            let value = target.and_then(|t| t.value.as_deref()).unwrap_or("");
            if name.is_empty() && value.is_empty() {
                None
            } else {
                Some(CursorCaption { text: name.to_string(), value: value.to_string() })
            }
        }
        (CursorMode::No, Some(t)) => t.reason.as_deref().or(t.caption.as_deref()).map(CursorCaption::of),
        (CursorMode::Paw, Some(t)) => t.caption.as_deref().map(CursorCaption::of),
        _ => None,
    };
    if own.is_some() {
        return Ok(own);
    }
    // A tip never stands over text being typed (B44).
    let typing = mode == CursorMode::Text && target.is_some_and(|t| t.focused);
    Ok(tip.filter(|_| !typing && mode != CursorMode::No && mode != CursorMode::Native).map(CursorCaption::of))
}

/// `byPointer`: whether a caption is placed by the pointer, in steps, rather than at the target's foot. With no
/// target, busy, over text, a drag, the paw or a card; else for a target [`WIDE_W`] wide or [`TALL_H`] tall.
#[must_use]
pub fn by_pointer(mode: CursorMode, target: Option<&CursorTarget>) -> bool {
    let Some(t) = target else { return true };
    matches!(mode, CursorMode::Busy | CursorMode::Text | CursorMode::Drag | CursorMode::Paw)
        || t.emphasis
        || t.bounds.w >= WIDE_W
        || t.bounds.h >= TALL_H
}

/// `stepped`: whether a caption placed by the pointer at (`from_x`, `from_y`) moves now the pointer is at (`x`, `y`):
/// a whole line away, either way.
#[must_use]
pub fn stepped(from_x: f32, from_y: f32, x: f32, y: f32) -> bool {
    (x - from_x).abs() >= STEP || (y - from_y).abs() >= STEP
}

/// `captionAt`: where a caption `cap_w` by `cap_h` stands, its top-left, in whole dp.
///
/// At a target's foot: just past the pointer where it entered (`x`), [`GAP`] under the target. By the pointer: beside
/// the triangle, under its base. Above instead near the window's foot, left of the pointer near its right edge, and
/// never out of the window by [`MARGIN`], unless the window is too small for the caption, where it keeps the margin.
///
/// # Errors
///
/// [`CannotRoundNaN`] where either place comes to not a number.
#[allow(clippy::too_many_arguments)] // Kotlin's own eight, in its order.
pub fn caption_at(
    target: Option<&CursorBox>,
    by_pointer: bool,
    x: f32,
    y: f32,
    cap_w: f32,
    cap_h: f32,
    window_width: f32,
    window_height: f32,
) -> Result<(f32, f32), CannotRoundNaN> {
    let mut cx = x + BESIDE;
    if cx + cap_w > window_width - MARGIN {
        cx = x - GAP - cap_w;
    }
    cx = coerce_in(cx, MARGIN, max(MARGIN, window_width - cap_w - MARGIN));
    let foot = target.filter(|_| !by_pointer);
    let mut cy = foot.map_or(y + BELOW, |t| t.bottom() + GAP);
    if cy + cap_h > window_height - MARGIN {
        cy = foot.map_or(y, |t| t.y) - GAP - cap_h;
    }
    cy = coerce_in(cy, MARGIN, max(MARGIN, window_height - cap_h - MARGIN));
    let x = round_to_int(cx).ok_or(CannotRoundNaN)?;
    let y = round_to_int(cy).ok_or(CannotRoundNaN)?;
    Ok((int_to_float(x), int_to_float(y)))
}
