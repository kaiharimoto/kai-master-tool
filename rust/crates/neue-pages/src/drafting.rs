//! The deck's groups edited where they stand (`GroupsPanel.kt`'s `GroupRow` and its draft, `DeckBuilderState`'s group draft): a
//! group drawn up by clicking the deck's cards, one seen alone, and the row of each: its name, its colour, its place, its
//! cards, and it gone.

use neue_core::deck::deck_groups::{DeckGroup, DeckGroups};
use neue_core::deck::group_drafts::GroupDraft;
use neue_core::kotlin;
use neue_core::model::card::{Card, CardId};
use neue_core::model::card_identity;
use neue_core::model::deck::DeckSection;

use crate::builder::{BuilderState, Selection};
use crate::shell::{App, Menu, Row};
use crate::{library, lists};

/// A new group, begun.
pub const NEW: &str = "groups:new";
/// The name of the one being drawn up.
pub const DRAFT_NAME: &str = "draft:name";
/// Its colour, by its index.
pub const DRAFT_HUE: &str = "draft:hue:";
/// It is kept.
pub const DRAFT_SAVE: &str = "draft:save";
/// It is let go.
pub const DRAFT_CANCEL: &str = "draft:cancel";
/// The group it was opened on, gone.
pub const DRAFT_DELETE: &str = "draft:delete";
/// A group's line, which has a menu.
pub const ROW: &str = "group:row:";
/// Its square.
pub const SQUARE: &str = "group:square:";
/// Its name.
pub const NAME: &str = "group:name:";
/// Its cards, to change.
pub const CARDS: &str = "group:cards:";
/// It moved up.
pub const UP: &str = "group:up:";
/// It moved down.
pub const DOWN: &str = "group:down:";
/// It gone.
pub const DELETE: &str = "group:delete:";
/// One of the colours for it: this, the colour's index, a colon and its id.
pub const HUE: &str = "group:hue:";
/// What a pointer resting on keeps a group's colours out: its square, and the colours.
pub(crate) const COLOURS: &str = "colours:";

/// How long a group's colours stay out once the pointer has left them, so that it may cross to them.
const LINGER_MS: i64 = 450;

/// Whose colours are out: the group under the pointer, those it has just left, and those a finger tapped out.
#[derive(Debug, Clone, Default)]
pub(crate) struct Swatches {
    over: Option<String>,
    left: Vec<(String, i64)>,
    tapped: Vec<String>,
}

impl Swatches {
    /// Whether `id`'s are out.
    pub fn out(&self, id: &str) -> bool {
        let is = |own: &String| own == id;
        self.over.as_ref().is_some_and(is) || self.tapped.iter().any(is) || self.left.iter().any(|(own, _)| is(own))
    }

    /// The pointer rests on `over`'s now, at `time`. Whether other colours are out than were.
    pub fn follow(&mut self, over: Option<&str>, time: i64) -> bool {
        let before = self.left.len();
        self.left.retain(|(id, until)| *until > time && Some(id.as_str()) != over);
        let mut changed = self.left.len() != before;
        if self.over.as_deref() != over {
            self.left.extend(self.over.take().map(|id| (id, time + LINGER_MS)));
            self.over = over.map(str::to_string);
            changed = true;
        }
        changed
    }

    /// When the next of them go.
    pub fn wakes(&self) -> Option<i64> {
        self.left.iter().map(|(_, until)| *until).min()
    }
}

/// Every card of the deck, section after section.
fn whole(state: &BuilderState) -> Vec<CardId> {
    let deck = &state.deck;
    [&deck.main, &deck.extra, &deck.side].into_iter().flatten().copied().collect()
}

impl BuilderState {
    /// The groups as the deck shows them: with the one being drawn up among them (`groupsWithDraft`).
    pub(crate) fn shown_groups(&self) -> std::borrow::Cow<'_, DeckGroups> {
        let groups = &self.groups.groups;
        self.draft.as_ref().map_or(std::borrow::Cow::Borrowed(groups), |d| std::borrow::Cow::Owned(d.shown(groups)))
    }

    /// The draft and the group seen alone put away: other groups, or another way to see them.
    pub(crate) fn forget_draft(&mut self) {
        (self.draft, self.alone) = (None, None);
    }

    fn draws_up(&mut self, draft: GroupDraft) {
        self.groups_on = true;
        self.follow_groups(true);
        self.palettes_open = false;
        self.alone = None;
        self.draft = Some(draft);
    }

    /// `startGroupDraft`: a new group to draw up, `seed` in it already.
    pub fn start_draft(&mut self, seed: Option<CardId>) {
        let color = self.groups.groups.next_color();
        self.draws_up(GroupDraft { color, selection: seed.into_iter().collect(), ..GroupDraft::default() });
    }

    /// `editGroup`: a group opened with every card it has in the deck picked.
    pub fn edit_group(&mut self, id: &str) {
        let groups = &self.groups.groups;
        if let Some(draft) = groups.by_id(id).map(|group| GroupDraft::edit(groups, group, &whole(self))) {
            self.draws_up(draft);
        }
    }

    /// `toggleDraftSelection`: a card picked or put back, every printing of it in the deck together.
    pub(crate) fn vote(&mut self, id: CardId) {
        let find = |id| self.cards.by_id(id);
        let card = card_identity::canonical(id, find);
        let mut printings: Vec<CardId> = Vec::new();
        for own in whole(self).into_iter().chain([id]) {
            if card_identity::canonical(own, find) == card && !printings.contains(&own) {
                printings.push(own);
            }
        }
        if let Some(draft) = &mut self.draft {
            draft.toggle(&printings);
        }
    }

    /// `saveGroupDraft`: the group kept as it was drawn up, and said.
    pub fn save_draft(&mut self) {
        let Some(draft) = self.draft.take() else { return };
        // `g-` and a random number, as Kotlin mints one.
        let id: String = library::new_id().chars().filter(|c| *c != '-').take(16).collect();
        self.update_groups(draft.commit(&self.groups.groups, &format!("g-{id}")));
        let (name, cards) = (kotlin::trim(&draft.name), draft.selection.len());
        self.say(if name.is_empty() {
            format!("Saved a group of {cards}.")
        } else {
            format!("{name} \u{2014} {}.", counted(cards))
        });
    }

    /// `deleteDraftGroup`: the group the draft was opened on gone.
    fn delete_draft(&mut self) {
        let Some(id) = self.draft.as_ref().and_then(|draft| draft.editing.clone()) else { return };
        let name = self.groups.groups.by_id(&id).map(|group| group.name.clone());
        self.update_groups(self.groups.groups.remove(&id));
        self.draft = None;
        self.say(format!("Deleted {}.", name.as_deref().unwrap_or("the group")));
    }

    /// `deleteGroup`: a group gone, its cards still in the deck, and the way back in a note.
    fn delete_group(&mut self, id: &str) {
        let Some(name) = self.groups.groups.by_id(id).map(|group| group.name.clone()) else { return };
        self.update_groups(self.groups.groups.remove(id));
        let name = if kotlin::is_blank(&name) { "the group".into() } else { name };
        self.say_undo(format!("Deleted {name}. Its cards stay in the deck"));
    }

    /// `toggleIsolation`: one group seen alone, or every one again.
    fn see_alone(&mut self, id: &str) {
        self.alone = if self.alone.as_deref() == Some(id) { None } else { Some(id.to_string()) };
    }

    /// `group` as `change` makes it, a step of undo.
    fn change_group(&mut self, id: &str, change: impl FnOnce(&mut DeckGroup)) {
        if let Some(mut group) = self.groups.groups.by_id(id).cloned() {
            change(&mut group);
            self.update_groups(self.groups.groups.upsert(group));
        }
    }

    /// A group's name as it was typed, once its field is left: a blank one is none (`commit`).
    pub(crate) fn name_group(&mut self, id: &str, typed: &str) {
        let name = kotlin::trim(typed);
        if !name.is_empty() && self.groups.groups.by_id(id).is_some_and(|group| group.name != name) {
            self.change_group(id, |group| group.name = name.to_string());
        }
    }

    fn move_group(&mut self, id: &str, by: i32) {
        let at = self.groups.groups.ordered().iter().position(|group| group.id == id);
        if let Some(at) = at.and_then(|at| i32::try_from(at).ok()) {
            self.update_groups(self.groups.groups.reorder(id, at + by));
        }
    }

    /// The group the side column's actions stand under: the one seen alone, else the selected card's (`chosenKey`).
    pub(crate) fn chosen_group(&self) -> Option<&str> {
        let of = |selection| {
            let (Selection::InDeck(id, ..) | Selection::InPool(id, _)) = selection;
            self.groups.groups.group_of(id)
        };
        self.alone.as_deref().or_else(|| self.selection.and_then(of))
    }
}

/// `1 card`, `4 cards`.
pub(crate) fn counted(cards: usize) -> String {
    if cards == 1 { "1 card".into() } else { format!("{cards} cards") }
}

/// Something of the groups or of the draft pressed, by its name. Whether it was one of theirs.
pub(crate) fn chose(state: &mut BuilderState, name: &str) -> bool {
    match name {
        // Only N begins with the card chosen in it (`NeueKeys.kt`): the row does not.
        NEW => state.start_draft(None),
        DRAFT_SAVE => state.save_draft(),
        DRAFT_CANCEL => state.draft = None,
        DRAFT_DELETE => state.delete_draft(),
        name => {
            let of = |what: &str| name.strip_prefix(what);
            if let Some(color) = of(DRAFT_HUE).and_then(|hue| hue.parse().ok()) {
                if let Some(draft) = &mut state.draft {
                    draft.color = color;
                }
            } else if let Some((color, id)) = of(HUE).and_then(|rest| rest.split_once(':')) {
                let Ok(color) = color.parse() else { return false };
                state.change_group(id, |group| group.color = color);
                state.swatches.tapped.retain(|own| own != id);
            } else if let Some(id) = of(SQUARE) {
                let tapped = &mut state.swatches.tapped;
                // A finger cannot hover: its tap brings the colours out, and another puts them away.
                if !state.form.touch() {
                    state.see_alone(id);
                } else if tapped.iter().any(|own| own == id) {
                    tapped.retain(|own| own != id);
                } else {
                    tapped.push(id.to_string());
                }
            } else if let Some(id) = of(CARDS) {
                state.edit_group(id);
            } else if let Some(id) = of(UP) {
                state.move_group(id, -1);
            } else if let Some(id) = of(DOWN) {
                state.move_group(id, 1);
            } else if let Some(id) = of(DELETE) {
                state.delete_group(id);
            } else {
                return false;
            }
        }
    }
    true
}

/// A group's menu, on a right-click or a held finger: its cards, it alone, more cards like its own, and it gone.
pub(crate) fn menu(app: &App, id: &str, at: (f32, f32)) -> Option<Menu> {
    let state = &app.builder;
    let group = state.groups.groups.by_id(id)?;
    let alone = if state.alone.as_deref() == Some(id) { "Show every group" } else { "See it alone" };
    let own = || id.to_string();
    let (edited, seen, like, gone) = (own(), own(), own(), own());
    let label = format!("Like {}", group.name);
    let rows = vec![
        Row::new("cards", format!("Edit cards in \u{201c}{}\u{201d}", group.name), move |app: &mut App| {
            app.builder.edit_group(&edited);
        }),
        Row::new("alone", alone, move |app: &mut App| app.builder.see_alone(&seen)),
        Row::new("like", "More like these", move |app: &mut App| {
            let members = members(&app.builder, &like);
            lists::show_like(app, members, label.clone(), None);
        }),
        Row::new("delete", "Delete group", move |app: &mut App| app.builder.delete_group(&gone)).apart(true),
    ];
    Some(Menu::new("group-row", at, rows))
}

/// The cards of the deck in the group `id`, each once.
fn members(state: &BuilderState, id: &str) -> Vec<Card> {
    let mut out: Vec<Card> = Vec::new();
    for card in whole(state).into_iter().filter(|card| state.groups.groups.group_of(*card) == Some(id)) {
        if let Some(card) = state.cards.by_id(card).filter(|card| out.iter().all(|own| own.id != card.id)) {
            out.push(card.clone());
        }
    }
    out
}

impl BuilderState {
    /// The card chosen in the deck, if one is.
    pub(crate) fn selected_in_deck(&self) -> Option<CardId> {
        match self.selection {
            Some(Selection::InDeck(id, ..)) => Some(id),
            _ => None,
        }
    }

    /// How many cards of every section the group `id` holds: one may hold Extra and Side Deck cards.
    pub(crate) fn held_by(&self, id: &str) -> usize {
        let groups = &self.groups.groups;
        let of = |section| crate::groups::count_in(groups, self.deck.section(section), id);
        [DeckSection::Main, DeckSection::Extra, DeckSection::Side].into_iter().map(of).sum()
    }
}
