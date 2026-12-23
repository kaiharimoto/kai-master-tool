//! `core/deck/DeckGroups.kt`: the deck's breakdown into the person's own groups.

use crate::kotlin;
use crate::model::card::CardId;

/// `DeckGroup`: one group. `color` is an index into the app's ramp, never a colour.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeckGroup {
    /// Its id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its colour's index.
    pub color: i32,
    /// Where it stands among the groups.
    pub order: i32,
}

/// `DeckGroups`: the groups, which group each card is in, and the order cards are read in when the groups stand
/// Fitted or Separate.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeckGroups {
    /// The groups, in their stored order.
    pub groups: Vec<DeckGroup>,
    /// Each card's group, in the order the cards were first given; each card once.
    pub assignments: Vec<(CardId, String)>,
    /// The Fitted order: each card once.
    pub fitted: Vec<CardId>,
}

impl DeckGroups {
    /// `isEmpty`: no group and no card in one.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.groups.is_empty() && self.assignments.is_empty()
    }

    /// `ordered`: by order, then by id in Kotlin's text order.
    #[must_use]
    pub fn ordered(&self) -> Vec<&DeckGroup> {
        let mut out: Vec<&DeckGroup> = self.groups.iter().collect();
        out.sort_by(|a, b| a.order.cmp(&b.order).then_with(|| kotlin::compare(&a.id, &b.id)));
        out
    }

    fn assigned(&self, id: CardId) -> Option<&str> {
        self.assignments.iter().find(|(card, _)| *card == id).map(|(_, group)| group.as_str())
    }

    /// `groupOf`: the group `id` was given, unless that group is gone.
    #[must_use]
    pub fn group_of(&self, id: CardId) -> Option<&str> {
        self.assigned(id).filter(|group| self.groups.iter().any(|g| g.id == *group))
    }

    /// `byId`.
    #[must_use]
    pub fn by_id(&self, id: &str) -> Option<&DeckGroup> {
        self.groups.iter().find(|g| g.id == id)
    }

    /// `assign`: `id` in `group`, or in none; one that is not there changes nothing.
    fn assign(&mut self, id: CardId, group: Option<&str>) {
        let given = self.assignments.iter().position(|(card, _)| *card == id);
        match (group, given) {
            (None, Some(at)) => drop(self.assignments.remove(at)),
            (Some(group), given) if self.by_id(group).is_some() => match given {
                // As a map: a card given again keeps its place.
                Some(at) => self.assignments[at].1 = group.to_string(),
                None => self.assignments.push((id, group.to_string())),
            },
            _ => {}
        }
    }

    /// `assignCard`: `id` in `group` (in none, for none) with every other printing of its card among `ids` and those
    /// already given, so a card leaves a group whole.
    #[must_use]
    pub fn assign_card(
        &self,
        id: CardId,
        group: Option<&str>,
        ids: &[CardId],
        canonical: impl Fn(CardId) -> CardId,
    ) -> Self {
        let card = canonical(id);
        let given: Vec<CardId> = self.assignments.iter().map(|(card, _)| *card).collect();
        let mut out = self.clone();
        let mut done: Vec<CardId> = Vec::new();
        let others = ids.iter().chain(&given).copied().filter(|other| canonical(*other) == card);
        for printing in std::iter::once(id).chain(others) {
            if !done.contains(&printing) {
                out.assign(printing, group);
                done.push(printing);
            }
        }
        out
    }

    /// `projectedOnto`: the assignments spread over every printing in `ids`: one with none of its own takes the one its card
    /// was given, and nothing is removed.
    #[must_use]
    pub fn projected_onto(&self, ids: &[CardId], canonical: impl Fn(CardId) -> CardId) -> Self {
        let mut out = self.clone();
        for id in ids {
            if out.assigned(*id).is_some() {
                continue;
            }
            let card = canonical(*id);
            let given = self.assignments.iter().find(|(c, _)| self.group_of(*c).is_some() && canonical(*c) == card);
            if let Some((_, group)) = given {
                out.assignments.push((*id, group.clone()));
            }
        }
        out
    }
}
