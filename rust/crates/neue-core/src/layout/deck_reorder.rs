//! Reordering by drag, ported from `core/layout/DeckReorder.kt`: the targets stay still, the insertion edge is marked,
//! and the order is applied once, on release.
//!
//! Two shapes of it. Cells (the deck As is, or with no groups): the grid's cells stay where they are and the cards move
//! through them, a copy at a time; an order is the deck's positions as they will be drawn. Sets (Fitted and Separate):
//! a copy set moves as one within its group's block, and what changes is the Fitted order; an order is passcodes, each
//! once. A box's index is a deck position, which is not always its place among the boxes.
//!
//! Parity lane: `deck-reorder`.

use crate::layout::compare;
use crate::layout::grid_drop_resolver::ItemBox;

/// `DeckReorder.Landing`: where a drag would land. `order` `None` means no edit; `edge` is the box the insertion bar is
/// drawn by and whether it stands on that box's right.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Landing {
    /// The slot it lands in.
    pub index: i32,
    /// The order it would make, or `None` for no edit.
    pub order: Option<Vec<i32>>,
    /// The box the insertion bar is drawn by, and whether on its right.
    pub edge: Option<(i32, bool)>,
    /// Whether the drop is allowed there.
    pub accepted: bool,
}

impl Landing {
    fn home(index: i32, accepted: bool) -> Self {
        Landing { index, order: None, edge: None, accepted }
    }
}

/// `DeckReorder.Session`: a single drag in section-local pixels. The boxes, the groups and the starting order stay
/// fixed; crossing a gutter keeps the last decision, a refusal included.
#[derive(Debug, Clone)]
pub struct Session {
    boxes: Vec<ItemBox>,
    source: i32,
    ids: Vec<i32>,
    groups: Option<Vec<Option<String>>>,
    grouped: bool,
    original: Vec<i32>,
    carried: Option<i32>,
    home: i32,
    last: i32,
    current: Landing,
}

/// `List.indexOf`: the first place `x` is at, or -1.
fn index_of(list: &[i32], x: i32) -> i32 {
    list.iter().position(|it| *it == x).map_or(-1, |i| i32::try_from(i).unwrap_or(i32::MAX))
}

/// `getOrNull` with Kotlin's `Int` index.
fn get_or_null<T: Clone>(list: &[T], i: i32) -> Option<T> {
    usize::try_from(i).ok().and_then(|i| list.get(i)).cloned()
}

impl Session {
    /// A drag of the card at `source` over `boxes`. With `groups` and `sets` both given it moves copy sets (`ids` each
    /// position's passcode, `sets` the Fitted order); otherwise cells.
    #[must_use]
    pub fn new(
        boxes: Vec<ItemBox>,
        source: i32,
        ids: Vec<i32>,
        groups: Option<Vec<Option<String>>>,
        sets: Option<Vec<i32>>,
    ) -> Self {
        let grouped = groups.is_some() && sets.is_some();
        let original = if grouped {
            sets.unwrap_or_default()
        } else {
            (0..i32::try_from(boxes.len()).unwrap_or(i32::MAX)).collect()
        };
        let carried = if grouped { get_or_null(&ids, source) } else { Some(source) };
        let home = carried.map_or(-1, |carried| index_of(&original, carried));
        let current = Landing::home(home, home >= 0);
        Session { boxes, source, ids, groups, grouped, original, carried, home, last: -1, current }
    }

    /// `grouped`: whether sets move.
    #[must_use]
    pub fn grouped(&self) -> bool {
        self.grouped
    }

    /// `leave()`: the pointer left the section; the drag lands home again.
    pub fn leave(&mut self) {
        self.last = -1;
        self.current = Landing::home(self.home, self.home >= 0);
    }

    /// `at(x, y)`: where the drag lands with the pointer at `x`, `y`.
    pub fn at(&mut self, x: f32, y: f32) -> Landing {
        let Some(carried) = self.carried else { return self.current.clone() };
        if self.home < 0 || self.boxes.is_empty() {
            return self.current.clone();
        }
        let target = match hit(&self.boxes, x, y, 0.12) {
            Some(target) => target,
            None if !self.grouped && past_end(&self.boxes, x, y) => {
                i32::try_from(self.boxes.len()).unwrap_or(i32::MAX) - 1
            }
            None => return self.current.clone(),
        };
        if self.last == target {
            return self.current.clone();
        }
        self.last = target;
        let id = if self.grouped { get_or_null(&self.ids, target) } else { Some(target) };
        let slot = id.map_or(-1, |id| index_of(&self.original, id));
        let group_of = |i: i32| self.groups.as_ref().map(|groups| get_or_null(groups, i).flatten());
        self.current = match id {
            Some(id) if slot >= 0 && group_of(target) == group_of(self.source) => {
                if slot == self.home {
                    Landing::home(self.home, true)
                } else {
                    let after = slot > self.home;
                    // In a band the whole set moves: the bar by its first or last copy drawn.
                    let by = if self.grouped {
                        let mut copies: Vec<&ItemBox> =
                            self.boxes.iter().filter(|b| get_or_null(&self.ids, b.index) == Some(id)).collect();
                        copies.sort_by(|a, b| compare(a.top, b.top).then(compare(a.left, b.left)));
                        let anchor = if after { copies.last() } else { copies.first() };
                        anchor.map_or(target, |b| b.index)
                    } else {
                        target
                    };
                    let order = if self.grouped {
                        move_set(&self.original, carried, id)
                    } else {
                        move_cell(&self.original, self.source, slot)
                    };
                    Landing { index: slot, order: Some(order), edge: Some((by, after)), accepted: true }
                }
            }
            _ => Landing::home(self.home, false),
        };
        self.current.clone()
    }
}

/// `DeckReorder.hit`: the index of the first box `x`, `y` is over, each shrunk by `inset` of its size on every side,
/// so a pointer on the line between two cards moves nothing.
#[must_use]
pub fn hit(boxes: &[ItemBox], x: f32, y: f32, inset: f32) -> Option<i32> {
    boxes
        .iter()
        .find(|b| {
            let dx = (b.right - b.left) * inset;
            let dy = (b.bottom - b.top) * inset;
            x >= b.left + dx && x <= b.right - dx && y >= b.top + dy && y <= b.bottom - dy
        })
        .map(|b| b.index)
}

/// `DeckReorder.pastEnd`: whether `x`, `y` is past the last of the boxes as they are read, below the last row or
/// beside the last card in it.
#[must_use]
pub fn past_end(boxes: &[ItemBox], x: f32, y: f32) -> bool {
    // `maxWithOrNull`: the first of the last, by top and then left.
    let mut last: Option<&ItemBox> = None;
    for b in boxes {
        if last.is_none_or(|kept| compare(kept.top, b.top).then(compare(kept.left, b.left)).is_lt()) {
            last = Some(b);
        }
    }
    let Some(last) = last else { return false };
    y > last.bottom || (y >= last.top && x > last.right)
}

/// `DeckReorder.moveCell`: `order` (positions, as drawn) with `held` moved into `slot`: its first copy taken out, then
/// put in at the slot, kept within the list.
#[must_use]
pub fn move_cell(order: &[i32], held: i32, slot: i32) -> Vec<i32> {
    let mut rest = order.to_vec();
    if let Some(at) = rest.iter().position(|it| *it == held) {
        rest.remove(at);
    }
    let at = usize::try_from(slot.clamp(0, i32::try_from(rest.len()).unwrap_or(i32::MAX))).unwrap_or_default();
    rest.insert(at, held);
    rest
}

/// `DeckReorder.moveSet`: `sets` (passcodes, each once) with `held` taking `target`'s place: after it when it was
/// before it, before it when it was after.
#[must_use]
pub fn move_set(sets: &[i32], held: i32, target: i32) -> Vec<i32> {
    let from = index_of(sets, held);
    let to = index_of(sets, target);
    if from < 0 || to < 0 || from == to {
        return sets.to_vec();
    }
    let mut rest = sets.to_vec();
    if let Some(at) = rest.iter().position(|it| *it == held) {
        rest.remove(at);
    }
    let at = index_of(&rest, target) + i32::from(from < to);
    rest.insert(usize::try_from(at).unwrap_or_default(), held);
    rest
}
