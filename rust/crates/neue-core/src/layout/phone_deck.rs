//! `core/layout/PhoneDeck.kt`: a phone's card sizes, the room between its deck's pieces, its place kept when the size
//! changes, and its dock's furniture.
//!
//! Parity lane: `phone-deck`.

use super::deck_fit::DeckFit;
use super::pool_dock::DockMetrics;
use super::{at_least, coerce, float, float_to_int, min};
use crate::input::round_to_int;

/// `PhoneCardSize`: Overview fits every section; the enlarged sizes stack full-width rows that scroll.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhoneCardSize {
    /// Every section fitted above the dock.
    Overview,
    /// Small cards.
    Compact,
    /// Four or five across.
    Standard,
    /// Large cards.
    Large,
}

impl PhoneCardSize {
    /// `entries`: every size, smallest first.
    pub const ENTRIES: [PhoneCardSize; 4] =
        [PhoneCardSize::Overview, PhoneCardSize::Compact, PhoneCardSize::Standard, PhoneCardSize::Large];

    /// Its stored name (`NeuePreferences.phoneCardSize`).
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            PhoneCardSize::Overview => "OVERVIEW",
            PhoneCardSize::Compact => "COMPACT",
            PhoneCardSize::Standard => "STANDARD",
            PhoneCardSize::Large => "LARGE",
        }
    }

    /// `label`: its words.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            PhoneCardSize::Overview => "Overview",
            PhoneCardSize::Compact => "Compact",
            PhoneCardSize::Standard => "Standard",
            PhoneCardSize::Large => "Large",
        }
    }

    /// `columns`: cards across `width_dp`, its margins left out.
    #[must_use]
    pub fn columns(self, width_dp: f32) -> i32 {
        if !width_dp.is_finite() || width_dp <= 0.0 {
            return 1;
        }
        let across = |step: f32| float_to_int(width_dp / step);
        let standard = across(72.0).clamp(1, 10);
        match self {
            PhoneCardSize::Overview => 10,
            PhoneCardSize::Compact => across(56.0).clamp(1, 12),
            PhoneCardSize::Standard => standard,
            PhoneCardSize::Large => across(104.0).clamp(1, (standard - 1).max(1)),
        }
    }

    /// `poolColumns`: the pool's cards across `width_dp`, a count chosen on the desk held to what a finger can use.
    #[must_use]
    pub fn pool_columns(self, width_dp: f32, requested: i32) -> i32 {
        let limit = if self == PhoneCardSize::Overview {
            PhoneCardSize::Compact.columns(width_dp)
        } else {
            self.columns(width_dp)
        };
        if requested > 0 { requested.min(limit) } else { limit }
    }

    /// `pinch`: one size a release; small changes in the fingers' spacing leave it alone.
    #[must_use]
    pub fn pinch(self, ratio: f32) -> Self {
        let at = PhoneCardSize::ENTRIES.iter().position(|s| *s == self).unwrap_or_default();
        let step = if ratio >= 1.18 {
            Some(at + 1)
        } else if ratio <= 0.84 {
            at.checked_sub(1)
        } else {
            None
        };
        step.and_then(|i| PhoneCardSize::ENTRIES.get(i)).copied().unwrap_or(self)
    }
}

/// `PhoneDeck.MARGIN_DP`: a phone's margins either side.
pub const MARGIN_DP: i32 = 16;

/// `PhoneDeck.ROW_DP`: the dock's selector and its tabs, each a full touch target.
pub const ROW_DP: i32 = 48;

/// `PhoneDeck.BASELINE`: one drop row left in an empty section, and none for cards a part of a deck does not have.
pub const BASELINE: i32 = 1;

/// `PhoneDeck.gapRoom`: the width the gaps between the deck's pieces may take, the cards kept a finger wide.
#[must_use]
pub fn gap_room(width: f32, columns: i32, touch: f32) -> f32 {
    min(width * 0.25, at_least(width - float(columns) * touch, 0.0))
}

/// `Float.roundToInt()` of a pane's height: 0 for no number, where Kotlin throws; no layout gives one.
fn rounded(value: f32) -> i32 {
    round_to_int(value).unwrap_or_default()
}

/// `PhoneDeck.sectionTop`: how far down the deck's `index`th section starts.
#[must_use]
pub fn section_top(layout: &DeckFit, index: usize) -> i32 {
    layout.sections.iter().take(index).fold(0, |sum, s| sum.wrapping_add(rounded(s.pane_height)))
}

/// `PhoneDeck.reflow`: the reading row kept, near enough, when the size changes, in the Extra and Side Decks too.
#[must_use]
pub fn reflow(before: &DeckFit, after: &DeckFit, top: i32) -> i32 {
    if top <= 0 || before.sections.len() != after.sections.len() {
        return top;
    }
    let Some(section) = (0..before.sections.len()).rev().find(|i| section_top(before, *i) <= top) else { return 0 };
    let (Some(old), Some(next)) = (before.sections.get(section), after.sections.get(section)) else { return 0 };
    if old.card_height <= 0.0 || next.columns <= 0 {
        return 0;
    }
    let row = float_to_int(float(top.wrapping_sub(section_top(before, section))) / old.card_height)
        .min((old.rows - 1).max(0));
    section_top(after, section)
        .wrapping_add(rounded(float(row.wrapping_mul(old.columns) / next.columns) * next.card_height))
}

/// `PhoneDeck.dock`: Split shows the selector, the tabs, the search and a row of results where there is room. In dp.
#[must_use]
pub fn dock(window_dp: f32, header_dp: f32, card_height_dp: f32, overview: bool) -> DockMetrics {
    let row = float(ROW_DP);
    DockMetrics {
        window_height: window_dp,
        chrome: row,
        // A tall header or a saved pool column count must not squeeze an overview down to a single row.
        min_deck: if overview { window_dp * 0.55 } else { row + coerce(card_height_dp, 120.0, 176.0) },
        deck: None,
        half_results: row + header_dp + card_height_dp + 12.0,
    }
}
