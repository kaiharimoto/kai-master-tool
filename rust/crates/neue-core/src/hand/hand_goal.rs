//! `core/hand/HandGoal.kt`: a question about the opening hand, kept with the deck.

use crate::deck::deck_groups::DeckGroups;
use crate::deck::group_sets::GroupSets;
use crate::kotlin;

/// `Ask`: what a goal asks of one group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ask {
    /// Anything.
    Any,
    /// At least one.
    AtLeast1,
    /// At least two.
    AtLeast2,
    /// At most one.
    AtMost1,
    /// None.
    None,
}

impl Ask {
    /// Every ask, in Kotlin's order.
    pub const ENTRIES: [Self; 5] = [Self::Any, Self::AtLeast1, Self::AtLeast2, Self::AtMost1, Self::None];

    /// `label`: as it is said.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Any => "Any",
            Self::AtLeast1 => "\u{2265} 1",
            Self::AtLeast2 => "\u{2265} 2",
            Self::AtMost1 => "\u{2264} 1",
            Self::None => "= 0",
        }
    }

    /// Its Kotlin name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Any => "ANY",
            Self::AtLeast1 => "AT_LEAST_1",
            Self::AtLeast2 => "AT_LEAST_2",
            Self::AtMost1 => "AT_MOST_1",
            Self::None => "NONE",
        }
    }
}

/// `LensOdds.DEFAULT_HAND`: five, going first.
pub const DEFAULT_HAND: i32 = 5;

/// `HandGoal.UNGROUPED`: the id an ask names the ungrouped cards by, which no group can have.
pub const UNGROUPED: &str = " ungrouped";

/// `HandGoal`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandGoal {
    /// Its id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Five going first, six going second.
    pub hand_size: i32,
    /// Each group's ask, in the order given; a group not here is not asked.
    pub asks: Vec<(String, Ask)>,
    /// When it applies, in words.
    pub condition: String,
}

impl HandGoal {
    /// `HandGoal.blank`: a goal that asks nothing yet.
    #[must_use]
    pub fn blank(id: &str) -> Self {
        HandGoal {
            id: id.to_string(),
            name: String::new(),
            hand_size: DEFAULT_HAND,
            asks: Vec::new(),
            condition: String::new(),
        }
    }

    /// `isEmpty`: it asks nothing.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.asks.iter().all(|(_, ask)| *ask == Ask::Any) && kotlin::is_blank(&self.condition)
    }

    /// `ask`: what it asks of `group`.
    #[must_use]
    pub fn ask(&self, group: &str) -> Ask {
        self.asks.iter().find(|(id, _)| id == group).map_or(Ask::Any, |(_, ask)| *ask)
    }

    /// `with`: it asking `ask` of `group`.
    #[must_use]
    pub fn with(&self, group: &str, ask: Ask) -> Self {
        let mut out = self.clone();
        match out.asks.iter().position(|(id, _)| id == group) {
            Some(at) if ask == Ask::Any => drop(out.asks.remove(at)),
            Some(at) => out.asks[at].1 = ask,
            None if ask == Ask::Any => {}
            None => out.asks.push((group.to_string(), ask)),
        }
        out
    }
}

/// `HandGoals.upsert`: `goal` in the place of every one with its id (a file written by hand may hold two), or after the
/// others.
#[must_use]
pub fn upsert(goals: &[HandGoal], goal: &HandGoal) -> Vec<HandGoal> {
    let mut out = goals.to_vec();
    if out.iter().any(|kept| kept.id == goal.id) {
        out.iter_mut().filter(|kept| kept.id == goal.id).for_each(|kept| kept.clone_from(goal));
    } else {
        out.push(goal.clone());
    }
    out
}

/// `HandGoals.pruned`: `goals` asking nothing of a group that is gone. One of another of the deck's `sets` is not: which set is
/// in use changes nothing of what was asked (B761).
#[must_use]
pub fn pruned(goals: &[HandGoal], groups: &DeckGroups, sets: &GroupSets) -> Vec<HandGoal> {
    // What the list holds for the set in use is as it was when it was last left: `groups` are its own.
    let used = &sets.current().id;
    let waits = |id: &str| sets.sets.iter().any(|set| set.id != *used && set.groups.by_id(id).is_some());
    let mut out = goals.to_vec();
    for goal in &mut out {
        goal.asks.retain(|(id, _)| id == UNGROUPED || groups.by_id(id).is_some() || waits(id));
    }
    out
}
