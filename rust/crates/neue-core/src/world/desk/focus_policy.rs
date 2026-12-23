//! `core/world/desk/FocusPolicy.kt`: never steal focus. What Ai's arrival in a window does to it.
//!
//! Parity lane: `world-focus`.

/// `FocusDecision`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusDecision {
    /// It comes to the front.
    Raise,
    /// It opens or restores just under the window in front.
    Behind,
    /// Nothing moves forward.
    Mark,
}

/// `PersonState`: what the person is doing as Ai arrives.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PersonState {
    /// Typing in any field.
    pub typing: bool,
    /// When they last pressed, typed or dragged, ms; 0 never.
    pub last_input: i64,
    /// Whether a menu, the launcher or a dialog is open.
    pub overlay: bool,
    /// The clock.
    pub now: i64,
}

/// `FocusPolicy.QUIET_MS`: how long after the person's last press Ai stays behind them.
pub const QUIET_MS: i64 = 4_000;

impl PersonState {
    /// `busy`: the person's hands were busy within [`QUIET_MS`].
    #[must_use]
    pub fn busy(&self) -> bool {
        self.typing || self.overlay || (self.last_input > 0 && self.now.wrapping_sub(self.last_input) < QUIET_MS)
    }
}

/// `decide(arrival, person, follow)`: `closed_this_turn` is whether the person closed that window during this turn.
#[must_use]
pub fn decide(closed_this_turn: bool, person: &PersonState, follow: bool) -> FocusDecision {
    if !follow || closed_this_turn {
        FocusDecision::Mark
    } else if person.busy() {
        FocusDecision::Behind
    } else {
        FocusDecision::Raise
    }
}
