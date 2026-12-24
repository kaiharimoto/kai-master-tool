//! `core/deck/GroupDraft.kt`: a group being drawn up, before it is kept.

use super::deck_groups::{DeckGroup, DeckGroups};
use crate::kotlin;
use crate::model::card::CardId;

/// `DRAFT_GROUP_ID`: what the group being drawn up is called while the deck shows it.
const DRAFT_ID: &str = "__draft";

/// `GroupDraft`: its cards by passcode, for every copy of a card has one role.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GroupDraft {
    /// The group it was opened on; none for a new one.
    pub editing: Option<String>,
    /// Its name.
    pub name: String,
    /// Its colour's index.
    pub color: i32,
    /// Its cards, each once, in the order they were picked.
    pub selection: Vec<CardId>,
}

impl GroupDraft {
    /// `isNew`.
    #[must_use]
    pub fn is_new(&self) -> bool {
        self.editing.is_none()
    }

    /// Every one of `printings` put in, or taken out when any of them is in (`toggleDraftSelection`).
    pub fn toggle(&mut self, printings: &[CardId]) {
        if self.selection.iter().any(|id| printings.contains(id)) {
            self.selection.retain(|id| !printings.contains(id));
            return;
        }
        for id in printings {
            if !self.selection.contains(id) {
                self.selection.push(*id);
            }
        }
    }

    /// `GroupDrafts.edit`: `group` opened with what `section` holds of it picked.
    #[must_use]
    pub fn edit(groups: &DeckGroups, group: &DeckGroup, section: &[CardId]) -> Self {
        let mut draft = GroupDraft {
            editing: Some(group.id.clone()),
            name: group.name.clone(),
            color: group.color,
            selection: Vec::new(),
        };
        for id in section {
            let own = groups.assignments.iter().any(|(card, of)| card == id && *of == group.id);
            if own && !draft.selection.contains(id) {
                draft.selection.push(*id);
            }
        }
        draft
    }

    /// `GroupDrafts.commit`: written into `groups`, a new one called `id`. What the group held and the draft does not is
    /// free, and what the draft picked is its own, from wherever it was.
    #[must_use]
    pub fn commit(&self, groups: &DeckGroups, id: &str) -> DeckGroups {
        let existing = self.editing.as_deref().and_then(|id| groups.by_id(id));
        let trimmed = kotlin::trim(&self.name);
        let name = if trimmed.is_empty() {
            existing.map_or_else(|| format!("Group {}", groups.groups.len() + 1), |g| g.name.clone())
        } else {
            trimmed.to_string()
        };
        let target = match existing {
            Some(group) => DeckGroup { name, color: self.color, ..group.clone() },
            None => DeckGroup {
                id: id.to_string(),
                name,
                color: self.color,
                order: i32::try_from(groups.groups.len()).unwrap_or(i32::MAX),
            },
        };
        let own = target.id.clone();
        let mut out = groups.upsert(target);
        out.assignments.retain(|(card, group)| *group != own || self.selection.contains(card));
        for card in &self.selection {
            out.assign(*card, Some(&own));
        }
        out
    }

    /// `groupsWithDraft`: the groups with this one among them, last, so its cards are a block of the deck while it is made.
    #[must_use]
    pub fn shown(&self, groups: &DeckGroups) -> DeckGroups {
        let name = if kotlin::is_blank(&self.name) { "New group".to_string() } else { self.name.clone() };
        let own = DeckGroup { id: DRAFT_ID.to_string(), name, color: self.color, order: i32::MAX };
        let mut out = groups.upsert(own);
        for card in &self.selection {
            out.assign(*card, Some(DRAFT_ID));
        }
        out
    }
}
