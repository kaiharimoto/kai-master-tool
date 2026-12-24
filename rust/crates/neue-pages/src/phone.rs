//! A phone's builder arithmetic (`NEUE.md` §1c): where the pool's dock stops on an upright phone and how much of the
//! window the deck keeps above it (`PoolDock`), and how many cards across a phone shows (`PhoneCardSize`, `PhoneDeck`).
//! Ported in [`neue_core::layout`] and held to Kotlin by the lanes `pool-dock` and `phone-deck`; here are the dock's
//! words on the page and its stored stop.

pub use neue_core::layout::phone_deck::{BASELINE, MARGIN_DP, PhoneCardSize, ROW_DP, dock, gap_room, reflow};
pub use neue_core::layout::pool_dock::{DockMetrics, PoolStop, after_typing, deck_height, height, while_typing};

/// The stop stored as `name` (`NeuePreferences.phoneDockStop`), else Half (`DEFAULT_DOCK_STOP`).
pub fn stop_of(name: &str) -> PoolStop {
    PoolStop::ENTRIES.into_iter().find(|stop| stop.name() == name).unwrap_or(PoolStop::Half)
}

/// The size stored (`NeueState.phoneCardSize`): Overview while it is on, else the one called `name`, else Standard.
pub fn size_of(overview: bool, name: &str) -> PhoneCardSize {
    if overview {
        return PhoneCardSize::Overview;
    }
    PhoneCardSize::ENTRIES.into_iter().find(|size| size.name() == name).unwrap_or(PhoneCardSize::Standard)
}

/// A stop's words on the dock's selector (`DockTab`).
pub fn stop_words(stop: PoolStop) -> &'static str {
    match stop {
        PoolStop::Peek => "Deck",
        PoolStop::Half => "Split",
        PoolStop::Full => "Pool",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_stored_stop_is_read_by_its_name_and_an_unknown_one_is_half() {
        for stop in PoolStop::ENTRIES {
            assert_eq!(stop_of(stop.name()), stop);
        }
        assert_eq!((stop_of(""), stop_of("half"), stop_of("TALL")), (PoolStop::Half, PoolStop::Half, PoolStop::Half));
        assert_eq!(PoolStop::ENTRIES.map(stop_words), ["Deck", "Split", "Pool"]);
    }
}
