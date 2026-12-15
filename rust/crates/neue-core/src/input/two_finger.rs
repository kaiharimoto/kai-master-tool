//! What two fingers on the deck mean, and two or three fingers tapped: ported from `core/input/TwoFinger.kt`
//! (`TwoFinger` and `MultiTap`).
//!
//! Two fingers are decided over their first [`DECIDE_DP`] of travel and held for the gesture. Apart or together faster
//! than they move together is a zoom; moving together, up or down, with Groups on, sets the gap between the groups. A
//! pinch out at full size hides the pool and the inspector, and a pinch in at full size with them hidden brings them
//! back. Two fingers tapped together undo, and three redo.
//!
//! Parity lane: `two-finger`.

use crate::input::desk_touch::TouchGesture;
use crate::input::max;

/// `DECIDE_DP`: the travel over which two fingers are read before they are obeyed.
pub const DECIDE_DP: f32 = 12.0;
/// `HIDE_RATIO`: a pinch out at full size this wide hides the panes.
pub const HIDE_RATIO: f32 = 1.2;
/// `SHOW_RATIO`: a pinch in at full size this narrow brings them back.
pub const SHOW_RATIO: f32 = 0.85;
/// `GAP_STEP`: the gap's step per [`GAP_STEP_DP`] of a two-finger slide, the wheel's step.
pub const GAP_STEP: f32 = 0.15;
/// `GAP_STEP_DP`: the slide that makes one step.
pub const GAP_STEP_DP: f32 = 24.0;

kotlin_enum! {
    /// `TwoFinger.Kind`: what two fingers mean.
    pub enum TwoFingerKind {
        /// The deck larger or smaller.
        Zoom = "ZOOM",
        /// The gap between the groups.
        Gap = "GAP",
        /// The pool and the inspector hidden, for more deck.
        HidePanes = "HIDE_PANES",
        /// The pool and the inspector back.
        ShowPanes = "SHOW_PANES",
        /// Not yet decided, or nothing.
        Nothing = "NONE",
    }
}

/// `TwoFinger.classify`: what two fingers mean. `start_apart` and `apart` are their distance at the start and now,
/// `centroid_dx` and `centroid_dy` how far their middle has moved, all in dp.
#[must_use]
#[allow(clippy::similar_names)] // Kotlin's centroidDx and centroidDy.
pub fn classify(
    start_apart: f32,
    apart: f32,
    centroid_dx: f32,
    centroid_dy: f32,
    groups_on: bool,
    zoom_at_one: bool,
    panes_hidden: bool,
) -> TwoFingerKind {
    let spread = (apart - start_apart).abs();
    let slide = max(centroid_dx.abs(), centroid_dy.abs());
    if spread < DECIDE_DP && slide < DECIDE_DP {
        return TwoFingerKind::Nothing;
    }
    if spread > slide {
        let ratio = if start_apart > 0.0 { apart / start_apart } else { 1.0 };
        return if zoom_at_one && !panes_hidden && ratio > HIDE_RATIO {
            TwoFingerKind::HidePanes
        } else if zoom_at_one && panes_hidden && ratio < SHOW_RATIO {
            TwoFingerKind::ShowPanes
        } else {
            TwoFingerKind::Zoom
        };
    }
    if groups_on && centroid_dy.abs() >= centroid_dx.abs() { TwoFingerKind::Gap } else { TwoFingerKind::Nothing }
}

/// `MultiTap.DOWN_SPREAD_MS`: every finger down within this of the first.
pub const DOWN_SPREAD_MS: i64 = 150;
/// `MultiTap.HOLD_LIMIT_MS`: every finger up within this of the first down.
pub const HOLD_LIMIT_MS: i64 = 350;

/// `MultiTap.classify`: two fingers tapped or three, from each finger's down and up in ms and the most any travelled,
/// in the same unit as `slop`. A pinch is not a tap: it travels. Kotlin's `Long`s wrap.
#[must_use]
pub fn classify_taps(downs: &[i64], ups: &[i64], travel: f32, slop: f32) -> Option<TouchGesture> {
    if downs.len() != ups.len() || !(2..=3).contains(&downs.len()) {
        return None;
    }
    let first = *downs.iter().min()?;
    if downs.iter().max()?.wrapping_sub(first) > DOWN_SPREAD_MS {
        return None;
    }
    if ups.iter().max()?.wrapping_sub(first) > HOLD_LIMIT_MS {
        return None;
    }
    if travel > slop {
        return None;
    }
    Some(if downs.len() == 2 { TouchGesture::TwoFingerTap } else { TouchGesture::ThreeFingerTap })
}
