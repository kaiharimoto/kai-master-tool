//! The arrows on the table (`DuelFocusState.kt`): where they stand, the card the focus goes with, what moved last, and the
//! card a key acts on.

use neue_core::duel::state::{DuelState, PileKind};
use neue_core::duel::view::DuelSight;
use neue_core::layout::duel_focus::{self, Dir, FocusSlot, Shape};
use neue_core::layout::duel_frames;

use super::duels::Duels;
use crate::shell::App;

impl Duels {
    /// Where the arrows stand.
    pub fn focus(&self) -> Option<FocusSlot> {
        self.focus
    }

    /// The keys are in charge: the ring is drawn and the keys act on it.
    pub fn by_keys(&self) -> bool {
        self.keys_last && self.focus.is_some()
    }

    fn pile_size(&self, seat: i32, kind: PileKind) -> Option<usize> {
        Some(self.state()?.seat(seat).ok()?.pile(kind).len())
    }

    /// `focusShape()`: the table as drawn, an open pile's cards to a row.
    pub fn focus_shape(&self) -> Shape {
        let layout = self.layout.borrow();
        let Some(l) = &*layout else {
            let two_sided = self.state().is_some_and(|s| !s.solo);
            return Shape { two_sided, far_hand: two_sided, far_scale: 1.0, strip_per_row: 1 };
        };
        let per_row = self
            .strip
            .and_then(|(seat, kind)| self.pile_size(seat, kind))
            .map_or(1, |n| duel_frames::strip_grid(n, l).per_row);
        Shape::of(l, per_row)
    }

    /// The card the focus stands on.
    pub fn focus_uid(&self, app: &App) -> Option<i32> {
        self.uid_at(app, self.focus?)
    }

    fn uid_at(&self, app: &App, slot: FocusSlot) -> Option<i32> {
        let viewers = self.viewers(app);
        duel_focus::uid_at(self.state()?, slot, &self.eyes(&viewers)).ok()?
    }

    /// `keyTarget()`: the focus's card once the keys moved last, else the one under the pointer, the one selected, or the
    /// one being read.
    pub fn key_target(&self, app: &App) -> Option<i32> {
        if self.by_keys() {
            return self.focus_uid(app);
        }
        let single = (self.selection.len() == 1).then(|| self.selection[0]);
        self.hovered.or(single).or(self.inspected)
    }

    /// `reading()`: the card the inspector reads.
    pub fn reading(&self, app: &App) -> Option<i32> {
        let focused = if self.by_keys() { self.focus_uid(app) } else { None };
        focused.or(self.hovered).or(self.inspected)
    }

    /// `focusOn(slot)`: the keys lead, the card there is read, an open pile scrolls to it.
    pub fn focus_on(&mut self, app: &App, slot: Option<FocusSlot>) {
        self.focus = slot;
        self.keys_last = true;
        self.focus_card = slot.and_then(|slot| self.card_of(app, slot));
        if let Some(FocusSlot::PileCard(seat, kind, index)) = slot {
            let Some(n) = self.pile_size(seat, kind) else { return };
            let layout = self.layout.borrow().clone();
            let Some(l) = layout else { return };
            let grid = duel_frames::strip_grid(n, &l);
            let row = index / grid.per_row.max(1);
            if row < self.strip_row {
                self.strip_row = row;
            }
            if row >= self.strip_row + grid.visible_rows {
                self.strip_row = row - grid.visible_rows + 1;
            }
        }
    }

    /// The card a slot's focus goes with: none on a place, a pile or a link, nor one the table's eyes cannot see, which is
    /// followed by its place: following it would show which one a hidden hand lost.
    fn card_of(&self, app: &App, slot: FocusSlot) -> Option<i32> {
        if matches!(slot, FocusSlot::Pile(..) | FocusSlot::Link(_)) {
            return None;
        }
        let uid = self.uid_at(app, slot)?;
        let viewers = self.viewers(app);
        let s: &DuelState = self.state()?;
        (viewers.is_empty() || viewers.iter().any(|v| DuelSight::sees(s, uid, Some(*v)))).then_some(uid)
    }

    /// `walk(dir)`: a step on the table; the first press starts at home.
    pub fn walk(&mut self, app: &App, dir: Dir) {
        let Some(s) = self.state().cloned() else { return };
        self.show_verbs(false);
        self.chain_menu = None;
        let shape = self.focus_shape();
        let settled = |slot: FocusSlot| duel_focus::settle(slot, &s, self.bottom, &shape).ok();
        let next = if !self.keys_last || self.focus.is_none() {
            // The keys take over: on the card under the pointer, else where the ring was left, else home.
            let viewers = self.viewers(app);
            let under =
                self.hovered.and_then(|uid| duel_focus::slot_of(&s, uid, self.strip, &self.eyes(&viewers)).ok()?);
            under
                .and_then(settled)
                .or_else(|| self.focus.and_then(settled))
                .or_else(|| duel_focus::home(&s, self.bottom).ok())
        } else {
            duel_focus::step(self.focus, dir, &s, self.bottom, &shape).ok()
        };
        self.focus_on(app, next);
    }

    /// `walkRow(end)`: the row's first or last place.
    pub fn walk_row(&mut self, app: &App, end: bool) {
        let Some(s) = self.state().cloned() else { return };
        self.show_verbs(false);
        let shape = self.focus_shape();
        let walk = if end { duel_focus::row_end } else { duel_focus::row_start };
        let next = walk(self.focus, &s, self.bottom, &shape).ok();
        self.focus_on(app, next);
    }

    /// `refocus()`: the table changed: the focus goes with the card it was on, or stays where it was, made good.
    pub fn refocus(&mut self, app: &App) {
        let Some(focus) = self.focus else { return };
        let Some(s) = self.state().cloned() else { return };
        let shut = match focus {
            FocusSlot::PileCard(seat, kind, _) if self.strip != Some((seat, kind)) => Some(FocusSlot::Pile(seat, kind)),
            _ => None,
        };
        let viewers = self.viewers(app);
        let eyes = self.eyes(&viewers);
        let follow = || {
            duel_focus::follow(Some(focus), self.focus_card, &s, self.bottom, &self.focus_shape(), self.strip, &eyes)
                .unwrap_or(Some(focus))
        };
        let next = shut.or_else(follow);
        self.focus_card = next.and_then(|slot| self.card_of(app, slot));
        self.focus = next;
        if self.picked.is_some_and(|uid| !s.cards.contains(uid)) {
            self.picked = None;
        }
    }

    /// `clearFocus()`: the focus let go, and what was picked with it.
    pub fn clear_focus(&mut self) {
        self.focus = None;
        self.focus_card = None;
        self.picked = None;
        self.keys_last = false;
    }

    /// `pileShut()`: a card focused in the open pile gives the focus back to the pile.
    pub(super) fn pile_shut(&mut self) {
        if let Some(FocusSlot::PileCard(seat, kind, _)) = self.focus {
            self.focus = Some(FocusSlot::Pile(seat, kind));
            self.focus_card = None;
        }
    }
}
