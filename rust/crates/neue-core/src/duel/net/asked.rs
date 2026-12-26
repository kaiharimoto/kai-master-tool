//! `core/duel/net/Asked.kt`: what a guest has asked of the host and not been answered. Over a slow line nothing happens for a
//! moment, and a key pressed again because of it would do the thing twice: the same moves are not asked again until the first are
//! answered. Words are. A host whose app does not say what it has heard is asked as ever.
//!
//! Parity lane: `duel-table`.

use crate::duel::action::DuelAction;

use super::duel_wire::{Intent, Wire};

/// `Asked.ON_ITS_WAY`.
pub const ON_ITS_WAY: &str = "That is on its way: the table has not answered yet.";

/// `Asked.MAY_BE_LOST`: said after a link's end that left something unanswered.
pub const MAY_BE_LOST: &str = " Your last move may not have reached it.";

/// `Asked.LOST`: said once a line is back whose other end never heard what was asked last.
pub const LOST: &str = "What you did last did not reach kai's computer. Do it again if you still mean to.";

/// `Asked.LOOK`: the same, where that end does not know what it had heard before.
pub const LOOK: &str =
    "What you did last may not have reached kai's computer. Look, and do it again if it is not there.";

/// `Asked`.
#[derive(Debug, Clone, Default)]
pub struct Asked {
    seq: i32,
    /// The last answered; none while the host has not said.
    heard: Option<i32>,
    waits: Option<(i32, Vec<DuelAction>)>,
    seen: Option<i32>,
    /// The line is another since the last thing was asked, and the host has not said yet what it had heard.
    back: bool,
    lost: Option<String>,
}

impl Asked {
    /// `intent(actions, force, deck)`: the message that asks for them, or none when they are on their way already; `deck` when
    /// the guest's own lies open.
    pub fn intent(&mut self, actions: &[DuelAction], force: bool, deck: Option<Vec<i32>>) -> Option<Intent> {
        let done = self.heard.unwrap_or(i32::MAX);
        let same = self.waits.as_ref().is_some_and(|(last, was)| *last > done && was == actions);
        if same && actions.iter().any(|a| !a.social()) {
            return None;
        }
        self.seq = self.seq.wrapping_add(1);
        self.waits = Some((self.seq, actions.to_vec()));
        let mut intent = Intent::new(self.seq, actions.to_vec(), force);
        (intent.seen, intent.deck) = (self.seen, deck);
        Some(intent)
    }

    /// `hears(w)`: what the host sent.
    pub fn hears(&mut self, w: &Wire) {
        match w {
            // Never back below what a refusal has answered since: the table may have been sent as it stood before.
            Wire::Update(u) => {
                if std::mem::take(&mut self.back) {
                    let heard = u.heard.unwrap_or(0);
                    self.lost = match self.waits.take() {
                        Some((last, _)) if last > heard => Some(if heard > 0 { LOST } else { LOOK }.to_string()),
                        Some((last, _)) if last == heard => u.unmade.clone(),
                        _ => None,
                    };
                }
                (self.seen, self.heard) = (Some(u.cursor), u.heard.map(|h| h.max(self.heard.unwrap_or(0))));
                // A page opened anew counts on from what was heard of the one before it.
                self.seq = self.seq.max(self.heard.unwrap_or(0));
            }
            Wire::Refused(r) => self.heard = self.heard.map(|h| h.max(r.seq)),
            _ => {}
        }
    }

    /// `waiting`: something was asked and not answered, as far as a host that says so has said.
    #[must_use]
    pub fn waiting(&self) -> bool {
        self.waits.as_ref().zip(self.heard).is_some_and(|((last, _), heard)| *last > heard)
    }

    /// `back()`: the line went and came back to the same host, which says with its next table what it had heard. Nothing asked
    /// before is on its way any more, and what was answered before it went is not spoken of again.
    pub fn back(&mut self) {
        if !self.waiting() && self.heard.is_some() {
            self.waits = None;
        }
        (self.back, self.heard) = (true, None);
    }

    /// `lost()`: what to say of the last thing asked, once, where it went nowhere as the line did, or was refused and the
    /// answer went.
    pub fn lost(&mut self) -> Option<String> {
        self.lost.take()
    }

    /// `again()`: another link, on which nothing is on its way.
    pub fn again(&mut self) {
        *self = Self { seq: self.seq, ..Self::default() };
    }
}
