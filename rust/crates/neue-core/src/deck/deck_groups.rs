//! `core/deck/DeckGroups.kt`: the deck's breakdown into the person's own groups.

use crate::ai::web::one_line;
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

impl DeckGroup {
    /// Its name as it goes into anybody's words: one line, whatever a file or another device brought.
    #[must_use]
    pub fn named(&self) -> String {
        one_line::joined(&self.name)
    }
}

/// `DeckGroups`: the groups, which group each card is in, and the order cards are read in when the groups stand
/// Fitted or Separate.
#[derive(Debug, Clone, Default)]
pub struct DeckGroups {
    /// The groups, in their stored order.
    pub groups: Vec<DeckGroup>,
    /// Each card's group, in the order the cards were first given; each card once.
    pub assignments: Vec<(CardId, String)>,
    /// The Fitted order: each card once.
    pub fitted: Vec<CardId>,
}

/// Kotlin keeps the assignments in a map: the same cards in the same groups are the same, in whatever order they were put there.
impl PartialEq for DeckGroups {
    fn eq(&self, other: &Self) -> bool {
        self.assignments.len() == other.assignments.len()
            && (&self.groups, &self.fitted) == (&other.groups, &other.fitted)
            && (self.assignments == other.assignments
                || self.assignments.iter().all(|assigned| other.assignments.contains(assigned)))
    }
}

impl Eq for DeckGroups {}

/// The order colours are given in: green, cyan, violet and magenta before red and amber, which read as faults.
const COLORS: [i32; 6] = [2, 3, 4, 5, 0, 1];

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

    /// `upsert`: `group` in the place of the one with its id, at the end of the stored order.
    #[must_use]
    pub fn upsert(&self, group: DeckGroup) -> Self {
        let mut out = self.clone();
        out.groups.retain(|g| g.id != group.id);
        out.groups.push(group);
        out
    }

    /// `remove`: the group gone and its cards free; the Fitted order of the rest stays.
    #[must_use]
    pub fn remove(&self, id: &str) -> Self {
        let groups = self.groups.iter().filter(|g| g.id != id).cloned().collect();
        let assignments = self.assignments.iter().filter(|(_, group)| group != id).cloned().collect();
        Self { groups, assignments, fitted: self.fitted.clone() }
    }

    /// `reorder`: the group moved to `to` among the others as they are shown, all of them numbered anew.
    #[must_use]
    pub fn reorder(&self, id: &str, to: i32) -> Self {
        let mut groups: Vec<DeckGroup> = self.ordered().into_iter().cloned().collect();
        let Some(from) = groups.iter().position(|g| g.id == id) else { return self.clone() };
        let moved = groups.remove(from);
        groups.insert(usize::try_from(to).unwrap_or(0).min(groups.len()), moved);
        for (at, group) in (0..).zip(&mut groups) {
            group.order = at;
        }
        Self { groups, ..self.clone() }
    }

    /// `nextColor` of six: the least used, those that mean nothing elsewhere first.
    #[must_use]
    pub fn next_color(&self) -> i32 {
        let used = |color: i32| self.groups.iter().filter(|g| g.color == color).count();
        COLORS.into_iter().min_by_key(|color| used(*color)).unwrap_or(0)
    }

    /// `assign`: `id` in `group`, or in none; one that is not there changes nothing.
    pub(super) fn assign(&mut self, id: CardId, group: Option<&str>) {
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
