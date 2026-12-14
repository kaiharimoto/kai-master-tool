//! `core/deck/GroupSets.kt`: a deck's several ways of grouping it, and which is in use.

use super::deck_groups::DeckGroups;

/// `GroupSets.FIRST_ID`.
pub const FIRST_ID: &str = "s1";
/// `GroupSets.FIRST_NAME`.
pub const FIRST_NAME: &str = "Set 1";

/// `GroupSet`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupSet {
    /// Its id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its groups; for the set in use, a stale copy of the deck's own.
    pub groups: DeckGroups,
}

/// `GroupSets`: never empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupSets {
    /// Every set, in the menu's order.
    pub sets: Vec<GroupSet>,
    /// The id of the set in use.
    pub active: String,
}

impl Default for GroupSets {
    /// `GroupSets.PLAIN`: one unnamed set.
    fn default() -> Self {
        Self {
            sets: vec![GroupSet {
                id: FIRST_ID.to_string(),
                name: FIRST_NAME.to_string(),
                groups: DeckGroups::default(),
            }],
            active: FIRST_ID.to_string(),
        }
    }
}

impl GroupSets {
    /// `current`: the set in use, or the first when `active` names none.
    #[must_use]
    pub fn current(&self) -> &GroupSet {
        self.sets.iter().find(|s| s.id == self.active).unwrap_or(&self.sets[0])
    }

    /// `isPlain`: only the deck's one unnamed set, so nothing to store.
    #[must_use]
    pub fn is_plain(&self) -> bool {
        self.sets.len() == 1 && self.current().name == FIRST_NAME
    }
}
