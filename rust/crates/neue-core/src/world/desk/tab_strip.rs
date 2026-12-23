//! `core/world/desk/TabStrip.kt`: how the Browser's tab strip shares its room.
//!
//! Parity lane: `world-tabs`.

use crate::ai::double_to_int;

use super::geometry::{at_least, at_most};

/// `TabStrip.MIN_W`: the narrowest a tab gets.
pub const MIN_W: f64 = 176.0;
/// `TabStrip.MAX_W`: the widest.
pub const MAX_W: f64 = 220.0;
/// `TabStrip.NEW_W`: the `+` cell after the tabs.
pub const NEW_W: f64 = 32.0;
/// `TabStrip.LIST_W`: the overflow's cell.
pub const LIST_W: f64 = 52.0;

/// `TabStrip.Fit`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fit {
    /// Each tab's width.
    pub width: f64,
    /// How many are shown at once.
    pub shown: i32,
    /// How many are not.
    pub hidden: i32,
}

impl Fit {
    /// `overflows`.
    #[must_use]
    pub fn overflows(&self) -> bool {
        self.hidden > 0
    }
}

/// `fit(room, count)`.
#[must_use]
pub fn fit(room: f64, count: i32) -> Fit {
    if count <= 0 {
        return Fit { width: MAX_W, shown: 0, hidden: 0 };
    }
    let free = at_least(room - NEW_W, 0.0);
    if f64::from(count) * MIN_W <= free {
        return Fit { width: at_most(at_least(free / f64::from(count), MIN_W), MAX_W), shown: count, hidden: 0 };
    }
    let left = at_least(free - LIST_W, 0.0);
    let shown = double_to_int((left / MIN_W).floor()).clamp(1, count);
    let width = at_most(at_least(left / f64::from(shown), at_most(MIN_W, left)), MAX_W);
    Fit { width, shown, hidden: count - shown }
}

/// `follow(first, selected, shown, count)`: the first tab shown, moved the least that brings the selected one in.
#[must_use]
pub fn follow(first: i32, selected: i32, shown: i32, count: i32) -> i32 {
    let last = count.wrapping_sub(shown).max(0);
    let f = first.clamp(0, last);
    if selected < 0 || shown <= 0 {
        return f;
    }
    let to = if selected < f {
        selected
    } else if selected >= f.wrapping_add(shown) {
        selected.wrapping_sub(shown).wrapping_add(1)
    } else {
        f
    };
    to.clamp(0, last)
}
