//! The builder's edits and their history, as `DeckBuilderState` makes them (`builder/.../DeckBuilderState.kt`): every
//! change to the deck goes through the ported `DeckEditor` and lands on the undo stack, which keeps whole decks, not
//! edits; an edit that replaces the whole deck (an import) keeps who the deck was, and one that touches the groups keeps
//! them, so undo puts each back. A refused edit says why in the builder's words and changes nothing.

use std::sync::Arc;

use neue_core::deck::deck_editor::{self, DeckEdit, RejectionReason};
use neue_core::deck::deck_groups::DeckGroups;
use neue_core::deck::deck_groups_codec::{self, StoredGroups};
use neue_core::deck::deck_history;
use neue_core::deck::deck_lens::Lens;
use neue_core::deck::deck_validator;
use neue_core::deck::group_sets::GroupSets;
use neue_core::hand::hand_goal;
use neue_core::json::Object;
use neue_core::model::card::{Card, CardId};
use neue_core::model::card_identity;
use neue_core::model::deck::{Deck, DeckSection};
use neue_store::decks::StoredDeck;

use crate::builder::{BuilderState, Toast};

/// A change one of the assistant's tools made, as its conversation says it.
#[derive(Debug, PartialEq, Eq)]
pub struct Change {
    /// The conversation.
    pub talk: String,
    /// What the conversation's line says of it.
    pub said: String,
}

/// `UNDO_DEPTH`: the most steps undo keeps.
pub const UNDO_DEPTH: usize = 50;

/// Who the deck is (`DeckIdentity`): its name, its id in the library and its `.ydkx` payload.
#[derive(Debug, Clone, PartialEq)]
pub struct Identity {
    /// The deck's name.
    pub name: String,
    /// Its id, once saved.
    pub id: Option<String>,
    /// Its payload.
    pub extended: Option<Object>,
    /// The covers a scanned deck still owes ([`BuilderState::owes`]), and no other deck's.
    pub covers: Vec<i32>,
}

/// Whose step it was. It is kept with the history, which lasts as long as the deck stands on the builder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Hand {
    /// The person's, and whatever the app does at their press.
    #[default]
    Person,
    /// Ai's, by one of its tools.
    Ai,
    /// Claude's at the desk, by one of Ai's tools.
    Claude,
}

/// One step of the history (`HistoryEntry`): the deck as it was, and who it was and its groups only when the step
/// changed them.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    /// The deck.
    pub deck: Deck,
    /// Who it was, for a step that replaced the whole deck.
    pub identity: Option<Identity>,
    /// Its groups, for a step that touched them.
    pub groups: Option<StoredGroups>,
    /// Whose step it was.
    pub by: Hand,
    /// The change it was, where a conversation has a line for it.
    pub change: Option<Arc<Change>>,
    /// The change it took back, by the Undo beside that line.
    pub back: Option<Arc<Change>>,
}

impl Entry {
    /// The step that brings a saved deck back as it is saved.
    fn of(stored: &StoredDeck) -> Self {
        let StoredDeck { entry, extended } = stored;
        Entry {
            deck: entry.deck.clone(),
            identity: Some(Identity {
                name: entry.name.clone(),
                id: Some(entry.id.clone()),
                extended: extended.clone(),
                covers: Vec::new(),
            }),
            groups: Some(deck_groups_codec::read(extended.as_ref())),
            by: Hand::Person,
            change: None,
            back: None,
        }
    }
}

/// The two stacks, the newest step last in each.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct History {
    /// What undo takes back.
    pub undo: Vec<Entry>,
    /// What redo puts back.
    pub redo: Vec<Entry>,
}

impl History {
    /// Something to undo (`canUndo`).
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    /// Something to redo (`canRedo`).
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
}

/// Why the Undo beside a change does nothing once it has done it.
pub(crate) const TAKEN_BACK: &str = "It is taken back already";
/// The most copies of a card a deck holds.
const COPIES: usize = 3;

/// The cards of `more` that `than` has fewer of, each with its place in `more`: the last copies of each.
fn beyond(more: &[CardId], than: &[CardId]) -> Vec<(usize, CardId)> {
    let mut left = than.to_vec();
    let own = more.iter().copied().enumerate().filter(|(_, id)| {
        let same = left.iter().position(|other| other == id);
        same.map(|at| left.swap_remove(at)).is_none()
    });
    own.collect()
}

/// `cards` without the last copies of those `gone`, and with those that `came` at their places.
fn changed(cards: &[CardId], gone: &[(usize, CardId)], came: &[(usize, CardId)]) -> Vec<CardId> {
    let mut out = cards.to_vec();
    for (_, id) in gone {
        if let Some(copy) = out.iter().rposition(|of| of == id) {
            out.remove(copy);
        }
    }
    for (place, id) in came {
        out.insert((*place).min(out.len()), *id);
    }
    out
}

impl BuilderState {
    /// The groups as the history keeps them and a save writes them: with the lens they are read through, Roles while
    /// they are out (`currentStoredGroups`).
    pub fn stored_groups(&self) -> StoredGroups {
        let mut groups = self.groups.clone();
        groups.lens = if self.groups_on {
            Lens::Roles
        } else if groups.lens == Lens::Roles {
            Lens::Deck
        } else {
            groups.lens
        };
        groups
    }

    fn apply_groups(&mut self, groups: StoredGroups) {
        self.forget_draft();
        self.set_groups(groups.lens == Lens::Roles);
        let goals = hand_goal::pruned(&groups.goals, &groups.groups, &groups.sets);
        self.groups = StoredGroups { goals, ..groups };
        self.spread_groups();
    }

    /// The groups spread over every printing the deck holds (`DeckGroups.projectedOnto`): a card is put in a group by its own
    /// passcode, and the deck may hold it by another picture's, now or once a pool read later knows that one.
    pub(crate) fn spread_groups(&mut self) {
        if self.groups.groups.assignments.is_empty() {
            return;
        }
        let deck = &self.deck;
        let ids: Vec<CardId> = [&deck.main, &deck.extra, &deck.side].into_iter().flatten().copied().collect();
        let find = |id| self.cards.by_id(id);
        self.groups.groups = self.groups.groups.projected_onto(&ids, |id| card_identity::canonical(id, find));
    }

    fn identity(&self) -> Identity {
        Identity {
            name: self.name.clone(),
            id: self.deck_id.clone(),
            extended: self.extended.clone(),
            covers: self.owes.clone(),
        }
    }

    /// `pushUndo`: the deck as it was before an edit, with who it was and its groups when the edit changes them. A new
    /// edit forgets what was undone.
    fn push_undo(&mut self, previous: Deck, identity: Option<Identity>, groups: Option<StoredGroups>) {
        self.history.undo.push(Entry { deck: previous, identity, groups, by: self.hand, change: None, back: None });
        if self.history.undo.len() > UNDO_DEPTH {
            self.history.undo.remove(0);
        }
        self.history.redo = Vec::new();
        self.edited();
    }

    /// `stamp`: an edit was made, or one taken back or put back.
    fn edited(&mut self) {
        self.edits += 1;
        self.dirty = true;
        self.spread_groups();
    }

    /// `showToast`: `words` in a passing note.
    pub fn say(&mut self, words: impl Into<String>) {
        self.told += 1;
        self.toast = Some(Toast { words: words.into(), id: self.told, undoes: None });
    }

    /// `showToast` with an Undo, which takes back the edit just made.
    pub fn say_undo(&mut self, words: impl Into<String>) {
        self.say(words);
        self.toast = self.toast.take().map(|toast| Toast { undoes: Some(self.edits), ..toast });
    }

    /// What the builder's note says, while it stands.
    pub fn said(&self) -> Option<&str> {
        self.toast.as_ref().map(|toast| toast.words.as_str())
    }

    /// The note's Undo pressed (`undoIfCurrent`): its edit taken back when nothing was edited since, and the note put away.
    pub fn take_back(&mut self) {
        if self.toast.take().is_some_and(|toast| toast.undoes == Some(self.edits)) {
            self.undo();
        }
    }

    /// `adopt`: a deck read from a file, with its `.ydkx` payload and the groups in it, put in place of this one, as
    /// one step that undo takes back whole.
    pub fn adopt(&mut self, deck: Deck, name: &str, extended: Option<Object>) {
        let groups = deck_groups_codec::read(extended.as_ref());
        let previous = std::mem::take(&mut self.deck);
        let (identity, stored) = (self.identity(), self.stored_groups());
        self.push_undo(previous, Some(identity), Some(stored));
        self.deck = deck;
        self.name = name.to_string();
        self.stand_on(None);
        self.arrived += 1;
        self.extended = extended;
        self.owes = Vec::new();
        self.apply_groups(groups);
        self.say_undo(crate::imports::imported(self.deck.total_cards(), ""));
    }

    /// The deck there is the one called `id` from now on.
    pub(crate) fn stand_on(&mut self, id: Option<String>) {
        if self.deck_id != id {
            self.moved += 1;
        }
        self.deck_id = id;
    }

    /// `load`: a saved deck put on the builder, saved as it stands: nothing to undo, since nothing was edited.
    pub fn load(&mut self, stored: StoredDeck) {
        self.arrived += 1;
        self.deck = stored.entry.deck;
        self.name = stored.entry.name;
        self.stand_on(Some(stored.entry.id));
        self.apply_groups(deck_groups_codec::read(stored.extended.as_ref()));
        self.extended = stored.extended;
        self.owes = Vec::new();
        self.history = History::default();
        self.edited();
        self.dirty = false;
    }

    /// The decks before this one that undo or redo would bring back, by their ids.
    pub(crate) fn decks_behind(&self) -> Vec<String> {
        let entries = self.history.undo.iter().chain(&self.history.redo);
        let mut ids: Vec<String> = entries.filter_map(|entry| entry.identity.as_ref()?.id.clone()).collect();
        ids.sort_unstable();
        ids.dedup();
        ids
    }

    /// `cameElsewhere`: a saved deck was changed where the builder did not do it, by sync or a backup. Where undo or redo would
    /// bring that deck back, it is this one they bring, and not what it was, which the next save would put over it. Its steps
    /// from before are of a deck that is no more.
    pub(crate) fn came_elsewhere(&mut self, stored: &StoredDeck) {
        let history = &mut self.history;
        for stack in [&mut history.undo, &mut history.redo] {
            let mut its = false;
            // The newest first: a step that brings a deck back stands over the steps made on it.
            let mut kept: Vec<Entry> = std::mem::take(stack)
                .into_iter()
                .rev()
                .filter_map(|entry| {
                    let Some(who) = &entry.identity else { return (!its).then_some(entry) };
                    its = who.id.as_ref() == Some(&stored.entry.id);
                    Some(if its { Entry { by: entry.by, ..Entry::of(stored) } } else { entry })
                })
                .collect();
            kept.reverse();
            *stack = kept;
        }
    }

    /// `changeBehind`: what deck `id` holds beside its cards, changed the same in every step that would bring it back.
    pub(crate) fn change_behind(&mut self, id: &str, change: impl Fn(Option<&Object>) -> Option<Object>) {
        let history = &mut self.history;
        let entries = history.undo.iter_mut().chain(&mut history.redo);
        for who in entries.filter_map(|entry| entry.identity.as_mut()).filter(|who| who.id.as_deref() == Some(id)) {
            who.extended = change(who.extended.as_ref());
        }
    }

    /// The covers deck `id` owed are chosen, wherever it stands by now.
    pub(crate) fn paid(&mut self, id: &str) {
        if self.deck_id.as_deref() == Some(id) {
            self.owes = Vec::new();
        }
        let entries = self.history.undo.iter_mut().chain(&mut self.history.redo);
        for who in entries.filter_map(|entry| entry.identity.as_mut()).filter(|who| who.id.as_deref() == Some(id)) {
            who.covers = Vec::new();
        }
    }

    /// `goneBehind`: deck `id` was deleted. Undo and Redo bring its cards back as a deck of its own, never saved, and not under the
    /// id of the one that is gone, which the next save would bring back here and on every other device (B1348).
    pub(crate) fn gone_behind(&mut self, id: &str) {
        let entries = self.history.undo.iter_mut().chain(&mut self.history.redo);
        for who in entries.filter_map(|entry| entry.identity.as_mut()).filter(|who| who.id.as_deref() == Some(id)) {
            who.id = None;
        }
    }

    /// `restoredOver`: this deck as a backup had it, put in the place of edits made here while it was restored, which are a step of
    /// Undo (B1357). Nothing where there are none, or another deck stands here. Whether it was.
    pub(crate) fn restored_over(&mut self, stored: StoredDeck) -> bool {
        if self.deck_id.as_ref() != Some(&stored.entry.id) || !self.unkept() {
            return false;
        }
        let was = Entry {
            deck: self.deck.clone(),
            identity: Some(self.identity()),
            groups: Some(self.stored_groups()),
            by: Hand::Person,
            change: None,
            back: None,
        };
        self.load(stored);
        self.history.undo.push(was);
        true
    }

    /// `setCards`: another deck's cards in place of this one's, as one step of undo, `said` as it is done. The same cards
    /// are nothing at all.
    pub fn set_cards(&mut self, next: Deck, said: &str) {
        if next == self.deck {
            return;
        }
        let previous = std::mem::replace(&mut self.deck, next);
        self.push_undo(previous, None, None);
        self.say_undo(said);
    }

    /// `putBack`: the one edit taken back that made `after` of `before`, in deck `id`, and nothing else (B1332): by undo where it is
    /// the last step, and as a step of its own where it was itself an undo. An edit made since stays, and why is said.
    pub(crate) fn put_back(&mut self, id: Option<&str>, before: &Deck, after: &Deck) {
        if self.deck_id.as_deref() != id || self.deck != *after {
            self.say("The deck has changed since. Its History has every step.");
        } else if self.history.undo.last().is_some_and(|last| last.identity.is_none() && last.deck == *before) {
            self.undo();
        } else {
            self.set_cards(before.clone(), "Put back.");
        }
    }

    /// The last step is the change `said` in the conversation `talk`.
    pub(crate) fn mark_change(&mut self, talk: &str, said: &str) {
        if let Some(last) = self.history.undo.last_mut() {
            last.change = Some(Arc::new(Change { talk: talk.into(), said: said.into() }));
        }
    }

    /// The change the conversation `talk` says as `said`, of those alike the one with `later` after it; none once the history
    /// has let go of it.
    pub(crate) fn change(&self, talk: &str, said: &str, later: usize) -> Option<Arc<Change>> {
        let all = self.history.undo.iter().chain(self.history.redo.iter().rev());
        let alike = all.filter_map(|entry| entry.change.as_ref()).filter(|c| c.talk == talk && c.said == said);
        alike.rev().nth(later).cloned()
    }

    /// The deck without `change`, and with all that was done since.
    ///
    /// # Errors
    ///
    /// It is taken back already, or what was done since stands in its way: in words for the person.
    pub(crate) fn without(&self, change: &Arc<Change>) -> Result<Deck, String> {
        let steps = &self.history.undo;
        let is = |of: &Option<Arc<Change>>| of.as_ref().is_some_and(|c| Arc::ptr_eq(c, change));
        let Some(at) = steps.iter().position(|entry| is(&entry.change)) else { return Err(TAKEN_BACK.into()) };
        let (was, since) = (&steps[at].deck, &steps[at + 1..]);
        if since.iter().any(|entry| is(&entry.back)) {
            return Err(TAKEN_BACK.into());
        }
        if since.iter().any(|entry| entry.identity.is_some()) {
            return Err("Another deck was put in its place since".into());
        }
        let made = since.first().map_or(&self.deck, |next| &next.deck);
        if *made == self.deck {
            return Ok(was.clone());
        }
        let name = |id: CardId| self.cards.by_id(id).map_or_else(|| format!("Card {}", id.0), |card| card.name.clone());
        let mut deck = self.deck.clone();
        let mut moved = false;
        for section in DeckSection::ENTRIES {
            let [was, made, now] = [was, made, &deck].map(|of| of.section(section));
            let (gained, lost) = (beyond(made, was), beyond(was, made));
            let mut left = now.to_vec();
            for (_, id) in &gained {
                let Some(copy) = left.iter().rposition(|of| of == id) else {
                    return Err(format!("{} is not in the {} Deck any more", name(*id), section.display_name()));
                };
                left.remove(copy);
            }
            moved |= !(gained.is_empty() && lost.is_empty());
            // Where the person only put cards in and took some out, it is the deck before the change with that done to it, every
            // card where it was; where they moved cards about, theirs as it stands.
            let (theirs, gone) = (beyond(now, made), beyond(made, now));
            let now = if changed(made, &gone, &[]) == changed(now, &theirs, &[]) {
                changed(was, &gone, &theirs)
            } else {
                changed(now, &gained, &lost)
            };
            if now.len() > section.max_size() {
                return Err(format!("There is no room for it in the {} Deck any more", section.display_name()));
            }
            deck = deck.with(section, now);
        }
        if !moved {
            return Err("The cards have been put in another order since".into());
        }
        let canonical = |id| card_identity::canonical(id, |id| self.cards.by_id(id));
        let copies = |deck: &Deck, of: CardId| {
            [&deck.main, &deck.extra, &deck.side].into_iter().flatten().filter(|id| canonical(**id) == of).count()
        };
        // Copies the person put in since may leave no room for those that come back.
        let held: Vec<CardId> = [&deck.main, &deck.extra, &deck.side].into_iter().flatten().copied().collect();
        let over = held.into_iter().find(|id| {
            let of = canonical(*id);
            copies(&deck, of) > COPIES.max(copies(&self.deck, of))
        });
        over.map_or(Ok(deck), |id| Err(format!("You have put in {} yourself since", name(id))))
    }

    /// `change` alone taken back, as a step of its own, so that Undo brings it in again.
    pub(crate) fn take_out(&mut self, change: &Arc<Change>) {
        match self.without(change) {
            Ok(deck) => {
                self.set_cards(deck, "Took that change back.");
                if let Some(last) = self.history.undo.last_mut() {
                    last.back = Some(Arc::clone(change));
                }
            }
            Err(why) => self.say(format!("{why}.")),
        }
    }

    /// `newDeck`: an empty deck begun, as one step that undo takes back whole.
    pub fn new_deck(&mut self) {
        let previous = std::mem::take(&mut self.deck);
        let (identity, stored) = (self.identity(), self.stored_groups());
        self.push_undo(previous, Some(identity), Some(stored));
        self.name = "Untitled Deck".to_string();
        self.stand_on(None);
        self.arrived += 1;
        self.extended = None;
        self.owes = Vec::new();
        self.apply_groups(StoredGroups::default());
        self.say_undo("Started a new deck.");
    }

    /// `applyEdit`: an edit made, onto the history when it changed the deck; refused, said why.
    pub fn apply(&mut self, edit: DeckEdit) -> bool {
        match edit {
            DeckEdit::Applied(deck) => {
                if deck != self.deck {
                    let previous = std::mem::replace(&mut self.deck, deck);
                    self.push_undo(previous, None, None);
                }
                true
            }
            DeckEdit::Rejected(reason, card) => {
                self.say(self.explain(reason, card.as_deref()));
                false
            }
        }
    }

    /// `explain`: why an edit was refused, in the builder's words.
    fn explain(&self, reason: RejectionReason, card: Option<&Card>) -> String {
        let name = card.map_or("", |c| c.name.as_str());
        match reason {
            RejectionReason::SectionFull => "That section is full.".to_string(),
            RejectionReason::CopyLimit => {
                let rules = self.rules();
                let limit = card.map_or(0, |c| rules.copy_limit(c));
                let place = if rules.genesys_cap.is_some() { "Genesys".to_string() } else { rules.short(None) };
                if limit == 0 {
                    format!("{name} is Forbidden in {place}.")
                } else {
                    format!("{name} is limited to {limit} {} in {place}.", if limit == 1 { "copy" } else { "copies" })
                }
            }
            RejectionReason::WrongSection => {
                if card.is_some_and(Card::is_extra_deck) {
                    format!("{name} belongs in the Extra Deck.")
                } else {
                    format!("{name} can't go in the Extra Deck.")
                }
            }
            RejectionReason::NotPlayable => format!("{name} can't be put in a deck."),
            RejectionReason::NotPresent => "That card isn't in this section.".to_string(),
        }
    }

    /// `addCard`: a copy at the end of `section`; whether it went in.
    pub fn add_card(&mut self, card: &Card, section: DeckSection) -> bool {
        let rules = self.rules();
        let edit = deck_editor::add(&self.deck, card, section, self.format, Some(&*rules.ban_source()));
        self.added(edit, card)
    }

    /// `addCardAt`: a copy at a place.
    pub fn add_card_at(&mut self, card: &Card, section: DeckSection, index: i32) -> bool {
        let rules = self.rules();
        let edit = deck_editor::add_at(&self.deck, card, section, index, self.format, Some(&*rules.ban_source()));
        self.added(edit, card)
    }

    /// A copy put in, and said where no copy of it is legal.
    fn added(&mut self, edit: DeckEdit, card: &Card) -> bool {
        let made = self.apply(edit);
        if made {
            self.tell_barred(card);
        }
        made
    }

    /// `setCount`: `count` copies in `section`, as many of them as the rules and the section let in.
    pub fn set_count(&mut self, card: &Card, section: DeckSection, count: i32) -> bool {
        let rules = self.rules();
        let edit = deck_editor::set_count(&self.deck, card, section, count, self.format, Some(&*rules.ban_source()));
        self.apply(edit)
    }

    /// `moveCardTo`: the copy at `from_index` of `from` into `to` before `insert_before`.
    pub fn move_card_to(
        &mut self,
        card: &Card,
        from: DeckSection,
        from_index: i32,
        to: DeckSection,
        insert_before: i32,
    ) -> bool {
        self.apply(deck_editor::move_at(&self.deck, card, from, from_index, to, insert_before))
    }

    /// The step from `before` to the deck as it is, in words, and how many cards it holds now.
    pub(crate) fn changed_from(&self, before: &Deck, groups: bool) -> String {
        let name = |id: CardId| self.cards.by_id(id).map(|card| card.name.clone());
        let step = deck_history::describe(before, &self.deck, groups, false, false, name);
        // Its signs are read as signs, or not at all.
        let step = match (step.strip_prefix("+ "), step.strip_prefix("\u{2212} ")) {
            (Some(gained), _) => format!("Added {gained}"),
            (_, Some(lost)) => format!("Removed {lost}"),
            _ => step,
        };
        format!("{step}. {} cards", self.deck.total_cards())
    }

    /// `removeAt`: the copy at `index` of `section` out of the deck, said in a note.
    pub fn remove_at(&mut self, card: &Card, section: DeckSection, index: i32) -> bool {
        match deck_editor::remove_at(&self.deck, section, index) {
            DeckEdit::Applied(deck) => {
                let previous = std::mem::replace(&mut self.deck, deck);
                self.push_undo(previous, None, None);
                self.say_undo(format!("Removed {}.", card.name));
                true
            }
            DeckEdit::Rejected(..) => false,
        }
    }

    /// `reorderSection`: `section` holding the same cards in `order`, as one step; anything but a reordering of what is
    /// there is refused.
    pub fn reorder_section(&mut self, section: DeckSection, order: Vec<CardId>) -> bool {
        let current = self.deck.section(section);
        if order == current || order.len() != current.len() {
            return false;
        }
        let tally = |ids: &[CardId]| {
            let mut sorted: Vec<i32> = ids.iter().map(|id| id.0).collect();
            sorted.sort_unstable();
            sorted
        };
        if tally(&order) != tally(current) {
            return false;
        }
        let next = self.deck.with(section, order);
        let previous = std::mem::replace(&mut self.deck, next);
        self.push_undo(previous, None, None);
        true
    }

    /// `setFittedOrder`: the order the groups stand in Fitted and Separate, a change to the groups that undo takes back.
    pub fn set_fitted_order(&mut self, order: Vec<CardId>) {
        self.update_groups(DeckGroups { fitted: order, ..self.groups.groups.clone() });
    }

    /// The groups, their sets and the deck's questions as they stand, kept to go back to.
    pub(crate) fn push_groups_undo(&mut self) {
        let snapshot = self.stored_groups();
        self.push_undo(self.deck.clone(), None, Some(snapshot));
    }

    /// `updateGroups`: the groups in use changed, as one step of undo; the same groups are no step. A question asks nothing
    /// of a group that is gone.
    pub(crate) fn update_groups(&mut self, groups: DeckGroups) {
        if groups == self.groups.groups {
            return;
        }
        self.push_groups_undo();
        self.groups.goals = hand_goal::pruned(&self.groups.goals, &groups, &self.groups.sets);
        self.groups.groups = groups;
        self.spread_groups();
    }

    /// `assignCardToGroup`: a card in a group, or in none, every printing of it together.
    pub fn assign_card_to_group(&mut self, id: CardId, group: Option<&str>) {
        let ids: Vec<CardId> =
            [&self.deck.main, &self.deck.extra, &self.deck.side].into_iter().flatten().copied().collect();
        let canonical = |id| card_identity::canonical(id, |id| self.cards.by_id(id));
        self.update_groups(self.groups.groups.assign_card(id, group, &ids, canonical));
    }

    /// `removeAllCopies`: every copy of `card` out of `section`, whatever picture it is in, as [`BuilderState::copies_in`]
    /// counts them (B762).
    pub fn remove_all_copies(&mut self, card: &Card, section: DeckSection) {
        let ids = self.deck.section(section);
        let canonical = |id| card_identity::canonical(id, |id| self.cards.by_id(id));
        let gone = canonical(card.id);
        let left: Vec<CardId> = ids.iter().copied().filter(|id| canonical(*id) != gone).collect();
        if left.len() == ids.len() {
            return;
        }
        let next = self.deck.with(section, left);
        let previous = std::mem::replace(&mut self.deck, next);
        self.push_undo(previous, None, None);
        self.say_undo(format!("Removed every copy of {} from {}.", card.name, section.display_name()));
    }

    /// `updateSets`: the sets and the groups in use changed together, as one step of undo. A set put in use brings the groups
    /// out. Whether anything changed.
    fn update_sets(&mut self, (sets, groups): (GroupSets, DeckGroups)) -> bool {
        if (&sets, &groups) == (&self.groups.sets, &self.groups.groups) {
            return false;
        }
        let snapshot = self.stored_groups();
        self.push_undo(self.deck.clone(), None, Some(snapshot));
        if sets.current().id != self.groups.sets.current().id {
            self.forget_draft();
            self.set_groups(true);
        }
        self.groups.sets = sets;
        self.groups.groups = groups;
        self.spread_groups();
        true
    }

    /// `useGroupSet`: the set `id` in use, the groups as they stand kept in the one being left.
    pub fn use_group_set(&mut self, id: &str) {
        let sets = &self.groups.sets;
        let Some(name) = sets.by_id(id).map(|set| set.name.clone()) else { return };
        if id == sets.current().id {
            self.set_groups(true);
            return;
        }
        self.update_sets(sets.switch_to(id, &self.groups.groups));
        self.say(format!("{name}."));
    }

    /// `addGroupSet`: a new set in use, empty or a copy of the groups as they stand.
    pub fn add_group_set(&mut self, copy: bool) {
        self.update_sets(self.groups.sets.add(&self.groups.groups, copy, None));
        let what = if copy { "a copy to change" } else { "no groups yet" };
        self.say(format!("{}: {what}.", self.groups.sets.current().name));
    }

    /// `renameGroupSet`: the set `id` called `name`.
    pub fn rename_group_set(&mut self, id: &str, name: &str) {
        self.update_sets((self.groups.sets.rename(id, name), self.groups.groups.clone()));
    }

    /// `deleteGroupSet`: the set `id` gone, never the last; the note's Undo brings it back.
    pub fn delete_group_set(&mut self, id: &str) {
        let sets = &self.groups.sets;
        let Some(name) = sets.by_id(id).map(|set| set.name.clone()) else { return };
        if self.update_sets(sets.remove(id, &self.groups.groups)) {
            self.say_undo(format!("Deleted {name}."));
        }
    }

    /// `canDrop`: whether a card carried from `from` (the pool when `None`) may be let go in `to`.
    pub fn can_drop(&self, card: &Card, from: Option<DeckSection>, to: DeckSection) -> bool {
        if !deck_validator::section_accepts(card, to) {
            return false;
        }
        if from.is_none() && self.remaining(card) == 0 {
            return false;
        }
        !(from != Some(to) && self.deck.section(to).len() >= to.max_size())
    }

    /// `undo`: the last step taken back; who the deck was and its groups too, when the step changed them.
    pub fn undo(&mut self) {
        let Some(entry) = self.history.undo.pop() else { return };
        let back = Entry {
            deck: self.deck.clone(),
            identity: entry.identity.as_ref().map(|_| self.identity()),
            groups: entry.groups.as_ref().map(|_| self.stored_groups()),
            by: entry.by,
            change: entry.change.clone(),
            back: entry.back.clone(),
        };
        self.history.redo.push(back);
        self.restore(entry);
    }

    /// `redo`: the last step undone, put back.
    pub fn redo(&mut self) {
        let Some(entry) = self.history.redo.pop() else { return };
        let back = Entry {
            deck: self.deck.clone(),
            identity: entry.identity.as_ref().map(|_| self.identity()),
            groups: entry.groups.as_ref().map(|_| self.stored_groups()),
            by: entry.by,
            change: entry.change.clone(),
            back: entry.back.clone(),
        };
        self.history.undo.push(back);
        self.restore(entry);
    }

    /// The history in words (`history`), the newest first: each step undo would take back, then each redo would put back.
    /// Read off the decks either side of every step, since the history keeps decks and not edits.
    pub fn told(&self) -> (Vec<String>, Vec<String>) {
        let name = |id: CardId| self.cards.by_id(id).map(|card| card.name.clone());
        let now = self.stored_groups();
        let goals_only = |was: &StoredGroups, then: &StoredGroups| was.goals != then.goals && was.groups == then.groups;
        let words = |before: &Deck, after: &Deck, entry: &Entry, goals: bool| {
            deck_history::describe(before, after, entry.groups.is_some(), entry.identity.is_some(), goals, name)
        };
        let undo = &self.history.undo;
        let done = undo.iter().enumerate().rev().map(|(i, entry)| {
            let after = undo.get(i + 1).map_or(&self.deck, |next| &next.deck);
            // A change to the groups keeps them as they were, so those after it are the next kept, or now's.
            let then = undo[i + 1..].iter().find_map(|next| next.groups.as_ref()).unwrap_or(&now);
            let goals = entry.groups.as_ref().is_some_and(|was| goals_only(was, then));
            words(&entry.deck, after, entry, goals)
        });
        // The next redo is the last kept, and the deck before it is now's.
        let redo: Vec<&Entry> = self.history.redo.iter().rev().collect();
        let undone = redo.iter().enumerate().map(|(i, entry)| {
            let before = if i == 0 { &self.deck } else { &redo[i - 1].deck };
            let was = redo[..i].iter().rev().find_map(|earlier| earlier.groups.as_ref()).unwrap_or(&now);
            let goals = entry.groups.as_ref().is_some_and(|then| goals_only(was, then));
            words(before, &entry.deck, entry, goals)
        });
        (done.collect(), undone.collect())
    }

    /// `travel`: that many steps taken back at once, or undone ones put back when it is below nothing.
    pub fn travel(&mut self, steps: i32) {
        for _ in 0..steps.unsigned_abs() {
            if steps > 0 { self.undo() } else { self.redo() }
        }
    }

    fn restore(&mut self, entry: Entry) {
        self.deck = entry.deck;
        if let Some(identity) = entry.identity {
            self.arrived += 1;
            self.name = identity.name;
            self.stand_on(identity.id);
            self.extended = identity.extended;
            self.owes = identity.covers;
        }
        if let Some(groups) = entry.groups {
            self.apply_groups(groups);
        }
        self.edited();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use neue_core::deck::deck_groups::DeckGroup;
    use neue_core::hand::hand_goal::{Ask, HandGoal};
    use neue_core::model::deck::Deck;

    fn state() -> BuilderState {
        let deck = Deck { main: vec![CardId(1), CardId(2)], extra: Vec::new(), side: Vec::new() };
        BuilderState::new(Vec::new(), deck, "deck", StoredGroups::default(), "2026-12-15")
    }

    #[test]
    fn undo_takes_a_step_back_and_redo_puts_it_back() {
        let mut s = state();
        assert!(s.reorder_section(DeckSection::Main, vec![CardId(2), CardId(1)]));
        assert!(s.history.can_undo() && !s.history.can_redo() && s.dirty);
        s.undo();
        assert_eq!(s.deck.main, [CardId(1), CardId(2)]);
        assert!(!s.history.can_undo() && s.history.can_redo());
        s.redo();
        assert_eq!(s.deck.main, [CardId(2), CardId(1)]);
        // A reorder of nothing, or of other cards, is no step.
        assert!(!s.reorder_section(DeckSection::Main, vec![CardId(2), CardId(1)]));
        assert!(!s.reorder_section(DeckSection::Main, vec![CardId(2), CardId(3)]));
        assert_eq!(s.history.undo.len(), 1);
    }

    #[test]
    fn an_import_undone_brings_back_who_the_deck_was() {
        let mut s = state();
        s.deck_id = Some("d-1".into());
        s.adopt(Deck::default(), "other", None);
        assert_eq!((s.name.as_str(), s.deck_id.as_deref()), ("other", None));
        s.undo();
        assert_eq!((s.name.as_str(), s.deck_id.as_deref(), s.deck.main.len()), ("deck", Some("d-1"), 2));
        s.redo();
        assert_eq!((s.name.as_str(), s.deck.main.len()), ("other", 0));
    }

    fn grouped(cards: &[(i32, &str)]) -> DeckGroups {
        let group = |id: &str| DeckGroup { id: id.into(), name: id.into(), color: 0, order: 0 };
        let assignments = cards.iter().map(|(card, group)| (CardId(*card), (*group).to_string())).collect();
        DeckGroups { groups: vec![group("a"), group("b")], assignments, fitted: Vec::new() }
    }

    #[test]
    fn a_goal_kept_with_a_deck_asks_nothing_of_a_group_that_is_gone() {
        let mut s = state();
        let ask = Ask::AtLeast1;
        let asks = vec![("a".to_string(), ask), ("gone".to_string(), ask)];
        let goal = HandGoal {
            id: "g".into(),
            name: "Opens".into(),
            hand_size: 5,
            asks: asks.clone(),
            condition: String::new(),
        };
        s.apply_groups(StoredGroups { groups: grouped(&[(1, "a")]), goals: vec![goal], ..StoredGroups::default() });
        assert_eq!(s.groups.goals[0].asks, asks[..1]);
    }

    #[test]
    fn the_same_cards_in_the_same_groups_are_no_step_in_whatever_order() {
        let mut s = state();
        s.update_groups(grouped(&[(1, "a"), (2, "b")]));
        assert_eq!(s.history.undo.len(), 1);
        s.update_groups(grouped(&[(2, "b"), (1, "a")]));
        assert_eq!(s.history.undo.len(), 1);
        s.update_groups(grouped(&[(2, "a"), (1, "b")]));
        assert_eq!(s.history.undo.len(), 2);
    }

    fn a_deck(card: i32) -> Deck {
        Deck { main: vec![CardId(card)], ..Deck::default() }
    }

    /// An empty deck on the builder, and before it two of the library's, `one` and `two`, each left for a new one with an edit behind
    /// it. Both came of a code whose covers are still owed.
    fn left_two() -> BuilderState {
        let mut s = state();
        for (id, card) in [("one", 1), ("two", 2)] {
            s.deck = a_deck(card);
            s.stand_on(Some(id.into()));
            (s.name, s.owes) = (id.to_string(), vec![card]);
            s.set_cards(a_deck(card + 10), "Edited.");
            s.new_deck();
        }
        s
    }

    /// Who each step that brings a whole deck back would bring, the oldest first: its id, its first card and the covers it is owed.
    fn behind(steps: &[Entry]) -> Vec<(Option<&str>, i32, &[i32])> {
        let whole = steps.iter().filter_map(|entry| Some((entry.identity.as_ref()?, &entry.deck)));
        whole.map(|(who, deck)| (who.id.as_deref(), deck.main.first().map_or(0, |id| id.0), &who.covers[..])).collect()
    }

    #[test]
    fn a_new_deck_a_saved_one_and_an_import_owe_none_of_the_covers_of_the_one_before() {
        let owed = || {
            let mut s = state();
            s.owes = vec![1];
            s
        };
        let mut s = owed();
        s.new_deck();
        assert!(s.owes.is_empty());
        s.undo();
        assert_eq!(s.owes, [1], "its own again");
        s.adopt(a_deck(3), "other", None);
        assert!(s.owes.is_empty());
        let mut s = owed();
        s.load(stored("three", 3));
        assert!(s.owes.is_empty());
    }

    fn stored(id: &str, card: i32) -> StoredDeck {
        let entry = neue_core::model::deck::DeckEntry {
            id: id.into(),
            name: format!("{id} as saved"),
            deck: a_deck(card),
            created_at: 0,
            updated_at: 0,
            notes: String::new(),
        };
        StoredDeck { entry, extended: None }
    }

    /// What befalls one deck behind the builder's is no other's: deleted, paid, changed beside its cards, or come from elsewhere.
    #[test]
    fn what_befalls_a_deck_behind_this_one_leaves_the_others_as_they_are() {
        const TWO: (Option<&str>, i32, &[i32]) = (Some("two"), 12, &[2]);
        assert_eq!(behind(&left_two().history.undo), [(Some("one"), 11, &[1][..]), TWO]);

        let mut s = left_two();
        s.gone_behind("one");
        assert_eq!(behind(&s.history.undo), [(None, 11, &[1][..]), TWO]);

        let mut s = left_two();
        s.paid("one");
        assert_eq!(behind(&s.history.undo), [(Some("one"), 11, &[][..]), TWO]);

        let mut s = left_two();
        s.change_behind("one", |_| Some(Object::default()));
        let held = s.history.undo.iter().filter_map(|entry| Some(entry.identity.as_ref()?.extended.is_some()));
        assert_eq!(held.collect::<Vec<_>>(), [true, false]);

        let mut s = left_two();
        let before = s.history.undo.clone();
        s.came_elsewhere(&stored("two", 22));
        // The first's own steps are as they were, and in their order; the edit of the second is of a deck that is no more.
        assert_eq!((s.history.undo.len(), &s.history.undo[..2]), (3, &before[..2]));
        s.undo();
        assert_eq!((s.deck_id.as_deref(), s.name.as_str(), &s.deck), (Some("two"), "two as saved", &a_deck(22)));
        assert!(s.owes.is_empty());
    }

    #[test]
    fn covers_paid_for_another_deck_are_still_owed_for_this_one() {
        let mut s = state();
        s.owes = vec![1];
        s.stand_on(Some("one".into()));
        s.paid("two");
        assert_eq!(s.owes, [1]);
        s.paid("one");
        assert!(s.owes.is_empty());
    }

    /// A restore's deck takes the place of edits made here meanwhile, and of nothing else.
    #[test]
    fn a_deck_restored_takes_the_place_of_its_own_edits_alone() {
        let on = |id: &str, dirty: bool| {
            let mut s = state();
            s.update_groups(grouped(&[(1, "a")]));
            s.stand_on(Some(id.into()));
            s.dirty = dirty;
            s
        };
        for (id, dirty) in [("two", true), ("one", false)] {
            let mut s = on(id, dirty);
            assert!(!s.restored_over(stored("one", 5)), "{id}, edited: {dirty}");
            assert_eq!((s.deck.main.len(), s.deck_id.as_deref()), (2, Some(id)));
        }
        let mut s = on("one", true);
        assert!(s.restored_over(stored("one", 5)));
        assert_eq!((&s.deck, s.dirty, s.groups.groups.assignments.len()), (&a_deck(5), false, 0));
        s.undo();
        assert_eq!((s.deck.main.len(), s.groups.groups.assignments.len()), (2, 1), "the edits, with their groups");
    }

    /// "Put back" takes one edit back and none made since.
    #[test]
    fn an_edit_is_put_back_only_where_it_is_the_last_thing_done_to_that_deck() {
        let mut s = state();
        s.stand_on(Some("one".into()));
        let before = s.deck.clone();
        s.set_cards(a_deck(7), "Changed.");
        for (id, after) in [(Some("two"), a_deck(7)), (Some("one"), a_deck(8))] {
            s.put_back(id, &before, &after);
            assert_eq!(s.deck, a_deck(7), "{id:?}");
        }
        s.put_back(Some("one"), &before, &a_deck(7));
        assert_eq!((&s.deck, s.history.undo.len(), s.history.redo.len()), (&before, 0, 1), "by undo");
        // The same cards after another edit's step: that one stays, and this is a step of its own.
        s.set_cards(a_deck(9), "Changed.");
        s.set_cards(a_deck(7), "Changed.");
        s.put_back(Some("one"), &before, &a_deck(7));
        assert_eq!((&s.deck, s.history.undo.len()), (&before, 3));
    }

    #[test]
    fn the_history_keeps_fifty_steps() {
        let mut s = state();
        for _ in 0..60 {
            let flipped: Vec<CardId> = s.deck.main.iter().rev().copied().collect();
            assert!(s.reorder_section(DeckSection::Main, flipped));
        }
        assert_eq!(s.history.undo.len(), UNDO_DEPTH);
    }
}
