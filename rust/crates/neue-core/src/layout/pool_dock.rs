//! `core/layout/PoolDock.kt`: how much of a tall window an upright phone's card pool takes, at one of three stops, and how
//! much of the window the deck keeps above it.
//!
//! Parity lane: `pool-dock`.

use super::{at_least, at_most, coerce};

/// `PoolStop`: three stops rather than a free height, so the dock is worked without being aimed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PoolStop {
    /// The dock's selector, and nothing else.
    Peek,
    /// Half the window: results above, the deck still in view above them.
    Half,
    /// The pool takes the screen: what typing means.
    Full,
}

impl PoolStop {
    /// `entries`: every stop, lowest first.
    pub const ENTRIES: [PoolStop; 3] = [PoolStop::Peek, PoolStop::Half, PoolStop::Full];

    /// Its stored name (`NeuePreferences.phoneDockStop`).
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            PoolStop::Peek => "PEEK",
            PoolStop::Half => "HALF",
            PoolStop::Full => "FULL",
        }
    }
}

/// `DockMetrics`: the pool dock's geometry for one window, in any one unit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DockMetrics {
    /// The window's height.
    pub window_height: f32,
    /// Everything in the dock that is not results.
    pub chrome: f32,
    /// How much of the deck must survive at [`PoolStop::Half`].
    pub min_deck: f32,
    /// The deck's own height, when it has one: then Half is everything under the deck.
    pub deck: Option<f32>,
    /// The least of the results Half shows over the dock's furniture.
    pub half_results: f32,
}

impl DockMetrics {
    /// A window with a deck of no height of its own and no row of results asked for, Kotlin's defaults.
    #[must_use]
    pub fn new(window_height: f32, chrome: f32, min_deck: f32) -> Self {
        DockMetrics { window_height, chrome, min_deck, deck: None, half_results: 0.0 }
    }
}

/// `PoolDock.HALF_FRACTION`: what Half means, before the two clamps get at it.
pub const HALF_FRACTION: f32 = 0.5;

/// `PoolDock.height`: the dock's height at `stop`.
#[must_use]
pub fn height(stop: PoolStop, metrics: &DockMetrics) -> f32 {
    let full = at_least(metrics.window_height, 0.0);
    let peek = coerce(metrics.chrome, 0.0, full);
    match stop {
        PoolStop::Peek => peek,
        PoolStop::Full => full,
        PoolStop::Half => {
            let least = at_most(peek + at_least(metrics.half_results, 0.0), full);
            let half = metrics.deck.map_or(full * HALF_FRACTION, |deck| full - deck);
            let kept = at_least(full - metrics.min_deck, peek);
            coerce(at_most(at_least(half, least), kept), peek, full)
        }
    }
}

/// `PoolDock.nearest`: the stop a released drag settles on.
#[must_use]
pub fn nearest(height_px: f32, metrics: &DockMetrics) -> PoolStop {
    let mut best = PoolStop::Peek;
    let mut best_gap = f32::MAX;
    for stop in PoolStop::ENTRIES {
        let gap = (height(stop, metrics) - height_px).abs();
        if gap < best_gap {
            best_gap = gap;
            best = stop;
        }
    }
    best
}

/// `PoolDock.whileTyping`: a finger in the search field takes the screen.
#[must_use]
pub fn while_typing() -> PoolStop {
    PoolStop::Full
}

/// `PoolDock.afterTyping`: letting go of the field never closes the dock over the results just found.
#[must_use]
pub fn after_typing(before: PoolStop) -> PoolStop {
    if before == PoolStop::Peek { PoolStop::Half } else { before }
}

/// `PoolDock.deckHeight`: the room left above the dock.
#[must_use]
pub fn deck_height(stop: PoolStop, metrics: &DockMetrics) -> f32 {
    at_least(metrics.window_height - height(stop, metrics), 0.0)
}
