//! A loop that looks while there is something to look at, and ends when there is not: one at a time, and what is asked of it is
//! never lost between its last look and its end (B1159). Whether there is more and whether it has ended are under one lock.

use std::sync::{Arc, Mutex};

use super::held;

/// Whether the loop goes, and whether it was asked since its last look began.
#[derive(Clone, Default)]
pub(crate) struct Looks(Arc<Mutex<State>>);

#[derive(Default)]
struct State {
    goes: bool,
    asked: bool,
}

impl Looks {
    /// A look is asked for. The loop to begin for it; none where the one that goes will look again.
    pub fn ask(&self) -> Option<Looking> {
        let mut state = held(&self.0);
        state.asked = true;
        (!std::mem::replace(&mut state.goes, true)).then(|| Looking(Some(self.clone())))
    }
}

/// The loop that goes. Let go of however it ends, or never begun, another may begin.
pub(crate) struct Looking(Option<Looks>);

impl Looking {
    /// A look begins: what was asked until now is seen by it.
    pub fn begins(&self) {
        if let Some(looks) = &self.0 {
            held(&looks.0).asked = false;
        }
    }

    /// Nothing is left to look at: whether that is its end. Not where it was asked since its last look began: it looks again.
    pub fn is_over(&mut self) -> bool {
        let Some(looks) = &self.0 else { return true };
        let mut state = held(&looks.0);
        if state.asked {
            return false;
        }
        state.goes = false;
        drop(state);
        self.0 = None;
        true
    }
}

impl Drop for Looking {
    fn drop(&mut self) {
        if let Some(looks) = &self.0 {
            held(&looks.0).goes = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_asked_before_its_end_is_looked_at_and_after_it_begins_another() {
        let looks = Looks::default();
        let mut first = looks.ask().expect("none goes");
        assert!(looks.ask().is_none(), "one at a time");
        first.begins();
        // Between its last look and its end.
        assert!(looks.ask().is_none());
        assert!(!first.is_over(), "it looks again");
        first.begins();
        assert!(first.is_over());
        let second = looks.ask().expect("the first is over");
        // The first let go of takes nothing from the one that goes now.
        drop(first);
        assert!(looks.ask().is_none());
        // Never begun, or broken down: another may.
        drop(second);
        assert!(looks.ask().is_some());
    }
}
