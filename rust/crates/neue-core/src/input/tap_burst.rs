//! A finger's taps, counted the platform's way: ported from `core/input/TapBurst.kt`.
//!
//! One burst is owned by a surface (the pool's grid, a deck section), not by a card. A second press within the window
//! of the first lift, at least [`MIN_GAP_MS`] after it and within [`SLOP_DP`] of the first press, is a double-tap on
//! the first card, whatever card it landed on. In the pool ([`TapBurst::new`]'s `repeats`) each further tap is another
//! add; in the deck a burst ends at its double-tap, and the next tap starts afresh.
//!
//! Positions are in dp. Times are Kotlin's `Long`s, which wrap.
//!
//! Parity lane: `tap-burst`.

use crate::input::desk_touch::DOUBLE_TAP_MS;
use crate::input::float_to_int;

/// `MIN_GAP_MS`: a second press sooner than this after a lift is a bounce, not a tap.
pub const MIN_GAP_MS: i64 = 40;

/// `SLOP_DP`: how far a double-tap's second press may land from its first, in dp.
pub const SLOP_DP: f32 = 24.0;

kotlin_enum! {
    /// `TapBurst.Kind`: what a lift completes.
    pub enum TapKind {
        /// A tap of its own.
        Tap = "TAP",
        /// The second of a burst.
        DoubleTap = "DOUBLE_TAP",
        /// A third or later, in the pool.
        Repeat = "REPEAT",
    }
}

/// `TapBurst.Result`: what a lift completes, on which card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TapResult {
    /// Its kind.
    pub kind: TapKind,
    /// The card it is on: for a double-tap or a repeat, the burst's first.
    pub key: i32,
}

/// `TapBurst`: one surface's burst of taps.
#[derive(Debug, Clone, PartialEq)]
pub struct TapBurst {
    repeats: bool,
    window_ms: i64,
    anchor_key: Option<i32>,
    anchor_x: f32,
    anchor_y: f32,
    last_up: i64,
    taps: i32,
    down_at: i64,
    down_key: i32,
    down_x: f32,
    down_y: f32,
}

impl TapBurst {
    /// `TapBurst(repeats)`: a burst whose window is the double-tap's, [`DOUBLE_TAP_MS`].
    #[must_use]
    pub fn new(repeats: bool) -> Self {
        Self::with_window(repeats, DOUBLE_TAP_MS)
    }

    /// `TapBurst(repeats, windowMs)`.
    #[must_use]
    pub fn with_window(repeats: bool, window_ms: i64) -> Self {
        Self {
            repeats,
            window_ms,
            anchor_key: None,
            anchor_x: 0.0,
            anchor_y: 0.0,
            last_up: 0,
            taps: 0,
            down_at: 0,
            down_key: 0,
            down_x: 0.0,
            down_y: 0.0,
        }
    }

    /// `press`: a finger down on the card `key` at (`x`, `y`).
    pub fn press(&mut self, at_ms: i64, x: f32, y: f32, key: i32) {
        self.down_at = at_ms;
        self.down_key = key;
        self.down_x = x;
        self.down_y = y;
    }

    /// `release`: the tap this lift completes.
    pub fn release(&mut self, at_ms: i64) -> TapResult {
        let gap = self.down_at.wrapping_sub(self.last_up);
        let dx = self.down_x - self.anchor_x;
        let dy = self.down_y - self.anchor_y;
        let near = dx * dx + dy * dy <= SLOP_DP * SLOP_DP;
        if let Some(anchor) = self.anchor_key
            && (MIN_GAP_MS..=self.window_ms).contains(&gap)
            && near
            && (self.taps == 1 || (self.repeats && self.taps >= 2))
        {
            self.taps = self.taps.wrapping_add(1);
            self.last_up = at_ms;
            let kind = if self.taps == 2 { TapKind::DoubleTap } else { TapKind::Repeat };
            if !self.repeats {
                self.anchor_key = None;
            }
            return TapResult { kind, key: anchor };
        }
        self.anchor_key = Some(self.down_key);
        self.anchor_x = self.down_x;
        self.anchor_y = self.down_y;
        self.taps = 1;
        self.last_up = at_ms;
        TapResult { kind: TapKind::Tap, key: self.down_key }
    }

    /// `reset`: forget the burst. A drag, a hold or a second finger ended it.
    pub fn reset(&mut self) {
        self.anchor_key = None;
        self.taps = 0;
    }

    /// `toString()`: the burst as it stands, for a trace: whether it has an anchor and where, in whole dp toward
    /// zero, the last lift in the last hundred seconds, and its taps.
    #[must_use]
    pub fn words(&self) -> String {
        format!(
            "burst(anchor={} at {},{} up {} taps {})",
            self.anchor_key.is_some(),
            float_to_int(self.anchor_x),
            float_to_int(self.anchor_y),
            self.last_up % 100_000,
            self.taps
        )
    }
}
