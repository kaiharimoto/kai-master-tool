//! Several cards, one move (`DuelPicking.kt`): select mode, the verbs on the whole selection and the ordering strip.

use neue_core::duel::action::DuelAction;
use neue_core::duel::selection;
use neue_core::duel::verbs::DuelVerb;

use super::duels::{Aim, Duels, Ordering};
use crate::shell::App;

impl Duels {
    /// Nothing selected, select mode off, no ordering open.
    pub fn clear_selection(&mut self) {
        self.selection.clear();
        self.selecting = false;
        self.ordering = None;
        self.sel_cursor = None;
    }

    /// A card into the selection, or out of it. The order picked is kept.
    pub fn toggle_select(&mut self, uid: i32) {
        self.selection = selection::toggle(&self.selection, uid);
        self.inspected = Some(uid);
        // One card: its verbs beside it, as a click; several: the selection's bar says what they can do.
        self.show_verbs(self.selection.len() == 1);
        if self.selection.is_empty() {
            self.selecting = false;
        }
    }

    /// The run from the last card picked to `uid`, in the row they share; else `uid` toggled.
    pub fn range_select(&mut self, app: &App, uid: i32) {
        let Some(s) = self.state().cloned() else { return };
        let viewers = self.viewers(app);
        let eyes = self.eyes(&viewers);
        let hand = |seat: i32| eyes.hand(&s, seat).unwrap_or_default();
        self.selection = selection::range(&s, &self.selection, self.selection.last().copied(), uid, &hand);
        self.inspected = Some(uid);
        self.show_verbs(self.selection.len() == 1);
    }

    /// The focused card into the selection, or out of it.
    pub fn select_focused(&mut self, app: &App) -> bool {
        let uid = if self.by_keys() { self.focus_uid(app) } else { self.hovered };
        let Some(uid) = uid else {
            self.problem = Some("Walk to a card first: the arrows, then Shift Space".into());
            return false;
        };
        self.toggle_select(uid);
        true
    }

    /// `verb` on every selected card, in the order they were picked, as one group. To the top or bottom of a Deck it opens
    /// the ordering strip first; Attach waits for the card they go under. Cards it cannot take are left, and said.
    pub fn verb_all(&mut self, app: &App, verb: DuelVerb, host: Option<i32>) -> bool {
        let Some(s) = self.state().cloned() else { return false };
        let uids: Vec<i32> = self.selection.iter().copied().filter(|u| s.cards.contains(*u)).collect();
        if uids.len() < 2 {
            // Cards that left the duel leave the selection, so the one left is a one-card verb.
            self.selection.clone_from(&uids);
            let Some(one) = uids.first() else { return false };
            return self.verb(app, *one, verb, Aim { host, ..Aim::default() });
        }
        self.attacking = None;
        let pool = self.pool(app);
        let sees = |u: i32| self.sees(app, u);
        if selection::ORDERED.contains(&verb) {
            // Only what goes into a Deck is ordered.
            let (fit, not) = selection::deckable(&s, &uids, &pool, &sees);
            if fit.is_empty() {
                self.problem = Some("None of these go into the Deck".into());
                return false;
            }
            self.problem =
                (!not.is_empty()).then(|| format!("{} of them do not go into the Deck: left out", not.len()));
            self.ordering = Some(Ordering { order: fit, bottom: verb == DuelVerb::DeckBottom, cursor: 0 });
            self.show_verbs(false);
            return true;
        }
        if verb == DuelVerb::Attach && host.is_none() {
            self.attaching = uids.first().copied();
            self.show_verbs(false);
            self.problem = None;
            return false;
        }
        let seat_for = |u: i32| self.seat_for(u);
        let plan = match selection::actions(&s, &uids, verb, &pool, self.bottom, &seat_for, host, &sees) {
            Ok(plan) => plan,
            Err(thrown) => {
                self.problem = Some(thrown.what.to_string());
                return false;
            }
        };
        if !plan.ok() {
            let why = plan.skipped.first().map(|(_, why)| format!("{}: {why}", verb.label()));
            self.problem = why.or_else(|| Some("Nothing to do with these together".into()));
            return false;
        }
        let points = matches!(verb, DuelVerb::Target | DuelVerb::Reveal);
        let seat = if points { self.bottom } else { self.seat_for(uids[0]) };
        let ok = self.act(app, &plan.actions, Some(seat));
        if ok {
            self.clear_selection();
            if let Some((_, why)) = plan.skipped.first() {
                self.problem =
                    Some(format!("{} of {} stayed where they were: {why}", plan.skipped.len(), uids.len()));
            }
        }
        ok
    }

    /// The ordering strip's arrows: -1 left, 1 right.
    pub fn order_cursor(&mut self, delta: isize) {
        if let Some(o) = &mut self.ordering {
            o.cursor = o.cursor.saturating_add_signed(delta).min(o.order.len().saturating_sub(1));
        }
    }

    /// The chosen card, or the one at `from`, `delta` places nearer the top (−) or further down (+).
    pub fn order_move(&mut self, delta: isize, from: Option<usize>) {
        let Some(o) = &mut self.ordering else { return };
        let i = from.unwrap_or(o.cursor);
        let j = i.saturating_add_signed(delta).min(o.order.len().saturating_sub(1));
        let int = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
        o.order = selection::reorder(&o.order, int(i), int(j));
        o.cursor = j;
    }

    /// The strip's Top or Bottom.
    pub fn order_to(&mut self, bottom: bool) {
        if let Some(o) = &mut self.ordering {
            o.bottom = bottom;
        }
    }

    fn put_in_order(&mut self, app: &App, plan: impl FnOnce(&Duels, &Ordering) -> (Vec<DuelAction>, i32)) -> bool {
        let Some(o) = self.ordering.clone() else { return false };
        if self.state().is_none() || o.order.is_empty() {
            return false;
        }
        let (actions, seat) = plan(self, &o);
        let ok = self.act(app, &actions, Some(seat));
        if ok {
            self.clear_selection();
        }
        ok
    }

    /// Enter on the ordering strip: the cards onto the Deck as it shows them, top first. One group.
    pub fn commit_ordering(&mut self, app: &App) -> bool {
        self.put_in_order(app, |d, o| {
            let s = d.state().expect("asked before");
            (selection::to_deck(s, &o.order, o.bottom), d.seat_for(o.order[0]))
        })
    }

    /// "Random order": chance picks the order, stamped as the move is made.
    pub fn order_random(&mut self, app: &App) -> bool {
        self.put_in_order(app, |d, o| {
            let s = d.state().expect("asked before");
            (vec![DuelAction::Pick(selection::random_to_deck(s, d.bottom, &o.order, o.bottom))], d.bottom)
        })
    }

    /// "Shuffle in": every card into its Deck, each Deck shuffled once.
    pub fn order_shuffle(&mut self, app: &App) -> bool {
        self.put_in_order(app, |d, o| {
            let s = d.state().expect("asked before");
            (selection::shuffled_in(s, &o.order), d.seat_for(o.order[0]))
        })
    }
}
