//! `core/layout/ClearOf.kt`: a window placed clear of what lies on the table, so the opening roll's words are never under a
//! die at rest.
//!
//! Parity lane: `clear-of`.

use super::float_to_int;
use super::slot::Slot;

/// The room kept round what is in the way, and how far each try goes, as `ClearOf.place` has them when it is told nothing.
const GAP: f32 = 8.0;
const STEP: f32 = 8.0;

/// `overlaps(a, b)`: whether two boxes share any area (touching edges do not).
#[must_use]
pub fn overlaps(a: &Slot, b: &Slot) -> bool {
    a.left < b.right() && b.left < a.right() && a.top < b.bottom() && b.top < a.bottom()
}

/// `place(want, avoid, within)`: where a window wanted at a place stands clear of the boxes, each grown by a gap: the place
/// itself when it is clear, else the clear place inside the room nearest it, a step sideways counting as two up or down;
/// the place wanted where nowhere is clear.
#[must_use]
pub fn place(want: Slot, avoid: &[Slot], within: Slot) -> Slot {
    place_by(want, avoid, within, GAP, STEP)
}

/// [`place`] with its gap and step said.
#[must_use]
#[allow(clippy::cast_precision_loss, clippy::as_conversions)] // A few hundred steps at most, each a float exactly.
pub fn place_by(want: Slot, avoid: &[Slot], within: Slot, gap: f32, step: f32) -> Slot {
    let grown: Vec<Slot> = avoid.iter().map(|s| s.inflated(gap)).collect();
    let clear = |s: &Slot| !grown.iter().any(|g| overlaps(g, s));
    if clear(&want) {
        return want;
    }
    let inside = |s: &Slot| {
        s.left >= within.left && s.top >= within.top && s.right() <= within.right() && s.bottom() <= within.bottom()
    };
    let ups = float_to_int(within.height / step) + 1;
    let sides = float_to_int(within.width / step) + 1;
    let mut best = None;
    let mut best_cost = f32::MAX;
    for j in -ups..=ups {
        for i in -sides..=sides {
            let (down, across) = (j as f32 * step, i as f32 * step);
            let cost = down.abs() + 2.0 * across.abs();
            if cost >= best_cost {
                continue;
            }
            let s = Slot { left: want.left + across, top: want.top + down, ..want };
            if inside(&s) && clear(&s) {
                best = Some(s);
                best_cost = cost;
            }
        }
    }
    best.unwrap_or(want)
}
