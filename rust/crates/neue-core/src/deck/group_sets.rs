//! `core/deck/GroupSets.kt`: a deck's several ways of grouping it, and which is in use.

use super::deck_groups::DeckGroups;
use crate::kotlin;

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

    /// `byId`.
    #[must_use]
    pub fn by_id(&self, id: &str) -> Option<&GroupSet> {
        self.sets.iter().find(|s| s.id == id)
    }

    /// `switchTo`: `id` put in use, `live` (the groups as they stand) kept in the set being left, and the groups to put in
    /// use: `live` itself when `id` is already in use or names no set.
    #[must_use]
    pub fn switch_to(&self, id: &str, live: &DeckGroups) -> (Self, DeckGroups) {
        match self.by_id(id) {
            Some(target) if target.id != self.current().id => {
                (Self { sets: self.stashed(live).sets, active: target.id.clone() }, target.groups.clone())
            }
            _ => (self.clone(), live.clone()),
        }
    }

    /// `add`: a new set put in use, empty or a copy of `live`, called `name` or the next name nobody has.
    #[must_use]
    pub fn add(&self, live: &DeckGroups, copy: bool, name: Option<&str>) -> (Self, DeckGroups) {
        let id = self.next_id();
        let given = name.map(kotlin::trim).filter(|name| !name.is_empty()).map(String::from);
        let name = given.unwrap_or_else(|| self.next_name(copy.then(|| self.current().name.as_str())));
        let groups = if copy { live.clone() } else { DeckGroups::default() };
        let mut sets = self.stashed(live).sets;
        // Its own groups are the deck's while it is in use.
        sets.push(GroupSet { id: id.clone(), name, groups: DeckGroups::default() });
        (Self { sets, active: id }, groups)
    }

    /// `rename`: `id` called `name`; a blank name is refused.
    #[must_use]
    pub fn rename(&self, id: &str, name: &str) -> Self {
        let name = kotlin::trim(name);
        let mut out = self.clone();
        if !name.is_empty() {
            for set in out.sets.iter_mut().filter(|s| s.id == id) {
                set.name = name.to_string();
            }
        }
        out
    }

    /// `remove`: `id` gone, never the last. With the set in use gone the one after it is in use, else the one before, and
    /// that one's groups are the ones to put in use.
    #[must_use]
    pub fn remove(&self, id: &str, live: &DeckGroups) -> (Self, DeckGroups) {
        let at = self.sets.iter().position(|s| s.id == id);
        let Some(at) = at.filter(|_| self.sets.len() > 1) else { return (self.clone(), live.clone()) };
        let sets = self.sets.iter().filter(|s| s.id != id).cloned().collect();
        if id != self.current().id {
            return (Self { sets, active: self.active.clone() }, live.clone());
        }
        let next = self.sets.get(at + 1).unwrap_or_else(|| &self.sets[at - 1]);
        (Self { sets, active: next.id.clone() }, next.groups.clone())
    }

    /// `move`: `id` at `to` in the menu's order.
    #[must_use]
    pub fn moved(&self, id: &str, to: i32) -> Self {
        let mut out = self.clone();
        if let Some(from) = out.sets.iter().position(|s| s.id == id) {
            let set = out.sets.remove(from);
            let to = usize::try_from(to).unwrap_or(0).min(out.sets.len());
            out.sets.insert(to, set);
        }
        out
    }

    /// `stashed`: every set, `live` written into the one in use.
    #[must_use]
    pub fn stashed(&self, live: &DeckGroups) -> Self {
        let current = self.current().id.clone();
        let mut out = Self { sets: self.sets.clone(), active: current };
        for set in out.sets.iter_mut().filter(|s| s.id == out.active) {
            set.groups = live.clone();
        }
        out
    }

    fn next_id(&self) -> String {
        let mut n = self.sets.len() + 1;
        while self.sets.iter().any(|s| s.id == format!("s{n}")) {
            n += 1;
        }
        format!("s{n}")
    }

    /// "Set N" for a new empty set; "<name> copy", then "<name> copy 2", for a copy.
    fn next_name(&self, copy_of: Option<&str>) -> String {
        let taken = |name: &str| self.sets.iter().any(|s| s.name == name);
        let (stem, mut n) = match copy_of {
            Some(name) => {
                let copy = format!("{name} copy");
                if !taken(&copy) {
                    return copy;
                }
                (copy, 2)
            }
            None => ("Set".to_string(), self.sets.len() + 1),
        };
        while taken(&format!("{stem} {n}")) {
            n += 1;
        }
        format!("{stem} {n}")
    }
}
