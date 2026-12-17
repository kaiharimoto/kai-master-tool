//! A phone's builder arithmetic (`NEUE.md` §1c), ported from `core/layout/PoolDock.kt` and `PhoneDeck.kt`: where the
//! pool's dock stops on an upright phone, how much of the window the deck keeps above it, and how many cards across a
//! phone's pool shows. Pure, and held to Kotlin's own tests (`PoolDockTest`, `PhoneDeckTest`) transcribed below; no
//! parity lane holds it yet.

/// How much of a tall window the card pool is taking (`PoolStop`): three stops rather than a free height, so the dock
/// is worked without being aimed.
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
    /// Every stop, lowest first.
    pub const ALL: [PoolStop; 3] = [PoolStop::Peek, PoolStop::Half, PoolStop::Full];

    /// Its stored name (`NeuePreferences.phoneDockStop`).
    pub fn name(self) -> &'static str {
        match self {
            PoolStop::Peek => "PEEK",
            PoolStop::Half => "HALF",
            PoolStop::Full => "FULL",
        }
    }

    /// The stop stored as `name`, else Half (`DEFAULT_DOCK_STOP`).
    pub fn of(name: &str) -> Self {
        PoolStop::ALL.into_iter().find(|stop| stop.name() == name).unwrap_or(PoolStop::Half)
    }

    /// Its words on the dock's selector (`DockTab`).
    pub fn words(self) -> &'static str {
        match self {
            PoolStop::Peek => "Deck",
            PoolStop::Half => "Split",
            PoolStop::Full => "Pool",
        }
    }
}

/// The pool dock's geometry for one window (`DockMetrics`), in any one unit.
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

/// `PoolDock.HALF_FRACTION`: what Half means, before the two clamps get at it.
pub const HALF_FRACTION: f32 = 0.5;

/// `PoolDock.height`: the dock's height at `stop`.
pub fn height(stop: PoolStop, metrics: &DockMetrics) -> f32 {
    let full = metrics.window_height.max(0.0);
    let peek = metrics.chrome.clamp(0.0, full);
    match stop {
        PoolStop::Peek => peek,
        PoolStop::Full => full,
        PoolStop::Half => {
            let least = (peek + metrics.half_results.max(0.0)).min(full);
            metrics
                .deck
                .map_or(full * HALF_FRACTION, |deck| full - deck)
                .max(least)
                .min((full - metrics.min_deck).max(peek))
                .clamp(peek, full)
        }
    }
}

/// `PoolDock.nearest`: the stop a released drag settles on.
pub fn nearest(height_px: f32, metrics: &DockMetrics) -> PoolStop {
    let mut best = PoolStop::Peek;
    let mut best_gap = f32::MAX;
    for stop in PoolStop::ALL {
        let gap = (height(stop, metrics) - height_px).abs();
        if gap < best_gap {
            best_gap = gap;
            best = stop;
        }
    }
    best
}

/// `PoolDock.whileTyping`: a finger in the search field takes the screen.
pub fn while_typing() -> PoolStop {
    PoolStop::Full
}

/// `PoolDock.afterTyping`: letting go of the field never closes the dock over the results just found.
pub fn after_typing(before: PoolStop) -> PoolStop {
    if before == PoolStop::Peek { PoolStop::Half } else { before }
}

/// `PoolDock.deckHeight`: the room left above the dock.
pub fn deck_height(stop: PoolStop, metrics: &DockMetrics) -> f32 {
    (metrics.window_height - height(stop, metrics)).max(0.0)
}

/// A phone's card sizes (`PhoneCardSize`): Overview fits every section; the enlarged sizes stack rows that scroll.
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
    /// Every size, smallest first.
    pub const ALL: [PhoneCardSize; 4] =
        [PhoneCardSize::Overview, PhoneCardSize::Compact, PhoneCardSize::Standard, PhoneCardSize::Large];

    /// `columns`: cards across `width_dp`, its margins left out.
    pub fn columns(self, width_dp: f32) -> i32 {
        if !width_dp.is_finite() || width_dp <= 0.0 {
            return 1;
        }
        // Kotlin's `toInt()` truncates toward zero.
        let standard = ((width_dp / 72.0) as i32).clamp(1, 10);
        match self {
            PhoneCardSize::Overview => 10,
            PhoneCardSize::Compact => ((width_dp / 56.0) as i32).clamp(1, 12),
            PhoneCardSize::Standard => standard,
            PhoneCardSize::Large => ((width_dp / 104.0) as i32).clamp(1, (standard - 1).max(1)),
        }
    }

    /// `poolColumns`: the pool's cards across `width_dp`, a count chosen on the desk held to what a finger can use.
    pub fn pool_columns(self, width_dp: f32, requested: i32) -> i32 {
        let limit = if self == PhoneCardSize::Overview {
            PhoneCardSize::Compact.columns(width_dp)
        } else {
            self.columns(width_dp)
        };
        if requested > 0 { requested.min(limit) } else { limit }
    }

    /// `pinch`: one size a release, small changes in the fingers' spacing leaving it alone.
    #[must_use]
    pub fn pinch(self, ratio: f32) -> Self {
        let at = PhoneCardSize::ALL.iter().position(|s| *s == self).unwrap_or(0);
        if ratio >= 1.18 {
            PhoneCardSize::ALL.get(at + 1).copied().unwrap_or(self)
        } else if ratio <= 0.84 {
            at.checked_sub(1).and_then(|i| PhoneCardSize::ALL.get(i)).copied().unwrap_or(self)
        } else {
            self
        }
    }
}

/// `PhoneDeck.MARGIN_DP`: a phone's margins either side.
pub const MARGIN_DP: i32 = 16;

/// `PhoneDeck.ROW_DP`: the dock's selector and its tabs, each a full touch target.
pub const ROW_DP: i32 = 48;

/// `PhoneDeck.dock`: Split shows the selector, the tabs, the search and a row of results where there is room. In dp.
pub fn dock(window_dp: f32, header_dp: f32, card_height_dp: f32, overview: bool) -> DockMetrics {
    let row = ROW_DP as f32;
    DockMetrics {
        window_height: window_dp,
        chrome: row,
        // A tall header or a saved pool column count must not squeeze an overview down to a single row.
        min_deck: if overview { window_dp * 0.55 } else { row + card_height_dp.clamp(120.0, 176.0) },
        deck: None,
        half_results: row + header_dp + card_height_dp + 12.0,
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)] // Kotlin's own tests compare these exactly, and the arithmetic gives them exactly.
mod tests {
    use super::*;

    /// A 780 dp phone under a 44 dp top bar, with the dock's own furniture (`PoolDockTest.phone`).
    fn phone() -> DockMetrics {
        DockMetrics { window_height: 736.0, chrome: 120.0, min_deck: 180.0, deck: None, half_results: 0.0 }
    }

    #[test]
    fn peek_is_the_dock_s_furniture_and_full_the_window() {
        assert_eq!(height(PoolStop::Peek, &phone()), 120.0);
        assert_eq!(height(PoolStop::Full, &phone()), 736.0);
        assert_eq!(height(PoolStop::Half, &phone()), 368.0);
        assert!(deck_height(PoolStop::Half, &phone()) >= phone().min_deck);
    }

    #[test]
    fn a_short_window_keeps_the_deck_and_the_field_whole() {
        let short = DockMetrics { window_height: 300.0, ..phone() };
        assert_eq!(height(PoolStop::Half, &short), 120.0);
        assert_eq!(deck_height(PoolStop::Half, &short), 180.0);
        let tiny = DockMetrics { window_height: 140.0, ..phone() };
        assert_eq!(height(PoolStop::Half, &tiny), 120.0);
        assert_eq!(height(PoolStop::Peek, &tiny), 120.0);
    }

    #[test]
    fn a_short_phone_s_half_still_shows_a_row_of_results() {
        let short =
            DockMetrics { window_height: 500.0, chrome: 174.0, min_deck: 200.0, deck: Some(330.0), half_results: 0.0 };
        assert_eq!(height(PoolStop::Peek, &short), height(PoolStop::Half, &short));
        let rowed = DockMetrics { half_results: 120.0, ..short };
        let half = height(PoolStop::Half, &rowed);
        assert_eq!(half, 174.0 + 120.0);
        assert!(half > height(PoolStop::Peek, &rowed) && half < height(PoolStop::Full, &rowed));
        assert_eq!(height(PoolStop::Half, &DockMetrics { min_deck: 300.0, ..rowed }), 200.0);
        assert_eq!(height(PoolStop::Half, &DockMetrics { window_height: 250.0, ..rowed }), 174.0);
        assert_eq!(height(PoolStop::Half, &DockMetrics { half_results: 120.0, ..phone() }), 368.0);
    }

    #[test]
    fn a_released_drag_settles_on_the_nearest_stop_and_typing_never_closes_over_the_answer() {
        assert_eq!(nearest(130.0, &phone()), PoolStop::Peek);
        assert_eq!(nearest(300.0, &phone()), PoolStop::Half);
        assert_eq!(nearest(420.0, &phone()), PoolStop::Half);
        assert_eq!(nearest(700.0, &phone()), PoolStop::Full);
        assert_eq!(while_typing(), PoolStop::Full);
        assert_eq!(after_typing(PoolStop::Peek), PoolStop::Half);
        assert_eq!(after_typing(PoolStop::Half), PoolStop::Half);
        assert_eq!(after_typing(PoolStop::Full), PoolStop::Full);
    }

    #[test]
    fn pinch_changes_one_size_and_stops_at_the_ends() {
        let standard = PhoneCardSize::Standard;
        assert_eq!(standard.columns(328.0), 4);
        assert_eq!(standard.columns(380.0), 5);
        assert_eq!(standard.pinch(1.05), standard);
        assert_eq!(standard.pinch(0.6), PhoneCardSize::Compact);
        assert_eq!(standard.pinch(0.6).pinch(0.6), PhoneCardSize::Overview);
        assert_eq!(PhoneCardSize::Overview.pinch(0.7), PhoneCardSize::Overview);
        assert_eq!(PhoneCardSize::Overview.pinch(1.4), PhoneCardSize::Compact);
        assert_eq!(standard.pinch(1.7).pinch(1.7), PhoneCardSize::Large);
        assert!(PhoneCardSize::Large.columns(358.0) < standard.columns(358.0));
    }

    #[test]
    fn a_phone_s_pool_keeps_finger_sized_faces() {
        for width in [320.0, 360.0, 375.0, 390.0, 412.0, 430.0, 480.0, 640.0] {
            let across = width - (MARGIN_DP * 2) as f32;
            assert!(across / PhoneCardSize::Overview.pool_columns(across, 15) as f32 >= 48.0);
            for size in PhoneCardSize::ALL.into_iter().filter(|s| *s != PhoneCardSize::Overview) {
                assert!(across / size.pool_columns(across, 15) as f32 >= 48.0, "{width} {size:?}");
            }
        }
    }

    #[test]
    fn deck_stop_leaves_only_the_selector_and_split_keeps_a_row_of_the_deck() {
        for height_dp in [500.0, 610.0, 720.0, 810.0] {
            let metrics = dock(height_dp, 96.0, 120.0, false);
            assert_eq!(height(PoolStop::Peek, &metrics), 48.0);
            assert!(deck_height(PoolStop::Half, &metrics) >= 168.0);
            assert_eq!(height(PoolStop::Full, &metrics), height_dp);
        }
        for (width, height_dp) in [(320.0, 400.0), (360.0, 490.0), (412.0, 625.0), (430.0, 730.0)] {
            let metrics = dock(height_dp, 128.0, 105.0, true);
            let room = deck_height(PoolStop::Half, &metrics);
            assert!(room >= height_dp * 0.55 - 1.0, "{width}");
            assert!(height_dp - room >= (ROW_DP * 2) as f32, "{width}");
        }
    }
}
