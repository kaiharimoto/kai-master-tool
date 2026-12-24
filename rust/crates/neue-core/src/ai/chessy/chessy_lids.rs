//! `core/ai/chessy/ChessyLids.kt`: her eyes part-way shut: the irises stay where they are painted and the lid comes down
//! over them.
//!
//! Parity lane: `chessy-pack`.

use super::chessy_pack::HalfLid;
use crate::kotlin::floats::{at_least, coerce, float, float_to_int, of};

/// Below this opening the closed lid fades in over the half-lid, whole at 0.
pub const FADE_BELOW: f32 = 0.15;
/// At or above this the eye is drawn as painted, no lid at all.
pub const OPEN_FROM: f32 = 0.98;
/// How far under the lash's lower edge a pushed pupil's top sits (sheet px).
pub const PUPIL_GAP: f32 = 3.0;

/// `drop`: how far the lash has come down at sheet column `x`, at opening `open`. Past either end, the end's.
#[must_use]
pub fn drop(h: &HalfLid, x: f32, open: f32) -> f32 {
    (1.0 - coerce(open, 0.0, 1.0)) * (at(&h.bottom, h, x) - at(&h.top, h, x))
}

/// `cut`: where the lid's skin ends at sheet column `x`: the lash's lower edge, moved down.
#[must_use]
pub fn cut(h: &HalfLid, x: f32, open: f32) -> f32 {
    at(&h.top, h, x) + drop(h, x, open)
}

/// `push`: how far the lid pushes the pupil down at `open` (sheet px): none while the lash is above it; then enough to keep
/// its top [`PUPIL_GAP`] under the lash, never past its floor.
#[must_use]
pub fn push(h: &HalfLid, open: f32) -> f32 {
    let Some(p) = &h.pupil else { return 0.0 };
    let need = cut(h, p.cx, open) + PUPIL_GAP - p.top;
    coerce(need, 0.0, at_least(p.floor - p.bottom, 0.0))
}

/// `lidFade`: how much of the closed lid shows over the half-lid at `open`: none above [`FADE_BELOW`], all at 0.
#[must_use]
pub fn lid_fade(open: f32) -> f32 {
    coerce(1.0 - open / FADE_BELOW, 0.0, 1.0)
}

/// `drawn`: whether the half-lid is drawn at all at `open`.
#[must_use]
pub fn drawn(open: f32) -> bool {
    open < OPEN_FROM
}

fn at(ys: &[f32], h: &HalfLid, x: f32) -> f32 {
    match ys {
        [] => 0.0,
        [y] => *y,
        _ => {
            let u = coerce((x - float(h.x0)) / float(h.dx), 0.0, of(ys.len() - 1));
            let i = usize::try_from(float_to_int(u)).unwrap_or_default().min(ys.len() - 2);
            ys[i] + (ys[i + 1] - ys[i]) * (u - of(i))
        }
    }
}
