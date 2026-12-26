//! A card carried by the pointer, as `NeueDrag` carries one (`neue/.../builder/NeueDrag.kt`): picked up from the pool
//! or the deck, it is held centred on the pointer, or by a finger above it, and lands where it is drawn (`CarryOffset`); over a deck section other
//! than its own it lands in the gap `GridDropResolver` finds, over its own section it takes the place of the card it is
//! over (`DeckReorder`, the targets staying still), and a deck card let go over the pool leaves the deck. The edit is
//! made once, on release, through the builder's own edits, and refused if the deck changed under it.

use std::borrow::Cow;

use neue_core::deck::deck_groups_codec::StoredGroups;
use neue_core::deck::group_drafts::GroupDraft;
use neue_core::input::carry_offset;
use neue_core::layout::deck_reorder::Session;
use neue_core::layout::grid_drop_resolver::{self, ItemBox};
use neue_core::model::card::CardId;
use neue_core::model::deck::{Deck, DeckSection};
use neue_kit::layout::Placed;

use crate::builder::{BuilderState, Frame, GRID, PANE, POOL, Places, section_word};

/// A section's cards where a drop reads them (`GridGeometry`), in pixels of the page.
pub struct Grid {
    /// What a drop reads of the section's cards.
    pub places: Places,
    /// The section's whole pane, left, top, right and bottom: a card let go anywhere in it lands in the section.
    pub bounds: [f32; 4],
    /// Where the grid's top left stands.
    pub origin: (f32, f32),
}

impl Grid {
    /// Each card's box (`GridGeometry.boxes`), from `origin`.
    fn boxes_from(&self, origin: (f32, f32)) -> Vec<ItemBox> {
        let p = &self.places;
        p.rests
            .iter()
            .enumerate()
            .map(|(i, (x, y))| {
                let (left, top) = (origin.0 + x, origin.1 + y);
                ItemBox { index: i as i32, left, top, right: left + p.card_width, bottom: top + p.card_height }
            })
            .collect()
    }
}

/// Where a card may be let go: each deck section on show, and the pool.
pub struct Targets {
    /// The deck's sections, in order.
    pub grids: Vec<Grid>,
    /// The pool's pane, while it is drawn.
    pub pool: Option<[f32; 4]>,
    /// Pixels a dp.
    pub density: f32,
}

impl Targets {
    /// What the page laid out says of where a card may be let go: the panes and grids by their names, and the cards'
    /// places as the page placed them.
    pub fn of(state: &BuilderState, frame: &Frame, page: &Placed) -> Self {
        let named = |name: &str| page.targets(name).into_iter().find(|(n, _)| n == name).map(|(_, r)| r);
        let grids = frame
            .places(state)
            .into_iter()
            .filter_map(|places| {
                let word = section_word(places.section);
                let bounds = named(&format!("{PANE}{word}"))?;
                let grid = named(&format!("{GRID}{word}"))?;
                Some(Grid { places, bounds, origin: (grid[0], grid[1]) })
            })
            .collect();
        Targets { grids, pool: named(POOL), density: frame.density }
    }

    fn grid(&self, section: DeckSection) -> Option<&Grid> {
        self.grids.iter().find(|g| g.places.section == section)
    }
}

/// `Rect.contains`: left and top in, right and bottom out.
fn contains(r: [f32; 4], (x, y): (f32, f32)) -> bool {
    x >= r[0] && x < r[2] && y >= r[1] && y < r[3]
}

/// Where a carried card would land (`DropHover`): a section and a place in it, or the pool (`None`), and whether it is
/// allowed there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Landing {
    /// The section, or `None` for the pool.
    pub section: Option<DeckSection>,
    /// The place in it.
    pub index: i32,
    /// Whether the drop is allowed.
    pub accepted: bool,
}

/// A card moved within its own section, as the section will be if it is let go now (`NeueDrag.Preview`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Preview {
    /// Cells: the section's positions in the order they will be drawn.
    Cells(DeckSection, Vec<i32>),
    /// Bands: the Fitted order, passcodes, each once.
    Sets(DeckSection, Vec<i32>),
}

/// Which deck it is, its cards, and its groups with the one being drawn up, and whether they are out (`NeueDrag.unchanged`).
type Before = (Option<String>, Deck, StoredGroups, Option<GroupDraft>, bool);

fn before(state: &BuilderState) -> Before {
    (state.deck_id.clone(), state.deck.clone(), state.groups.clone(), state.draft.clone(), state.groups_on)
}

/// A card in the air (`Held` with `NeueDrag`'s state).
#[derive(Debug, Clone)]
pub struct Carry {
    /// The card.
    pub card: CardId,
    /// Its section, or `None` from the pool.
    pub from: Option<DeckSection>,
    /// Its place there.
    pub index: usize,
    /// How big it was drawn, in pixels.
    pub size: (i32, i32),
    /// Where the pointer is.
    pub pointer: (f32, f32),
    /// Where it would land now.
    pub hover: Option<Landing>,
    /// Within its own section, the order it would make.
    pub preview: Option<Preview>,
    /// The card an insertion bar is drawn by, and whether on its right.
    pub mark: Option<(i32, bool)>,
    /// Carried by a finger: drawn above it, at least `CarryOffset.MIN_WIDTH_DP` wide, and landing where it is drawn.
    pub finger: bool,
    session: Option<Session>,
    /// The deck and its groups as they were when it was picked up: a drop on anything else is refused.
    before: Before,
}

impl Carry {
    /// `start`: `card`, from `from` at `index` and drawn `size`, picked up with the pointer at `at`.
    pub fn start(
        state: &BuilderState,
        targets: &Targets,
        held: (CardId, Option<DeckSection>, usize, (i32, i32)),
        at: (f32, f32),
    ) -> Self {
        Carry::start_by(state, targets, held, at, false)
    }

    /// `start`, by a finger when `finger` (`Held(finger = true)`).
    pub fn start_by(
        state: &BuilderState,
        targets: &Targets,
        (card, from, index, size): (CardId, Option<DeckSection>, usize, (i32, i32)),
        at: (f32, f32),
        finger: bool,
    ) -> Self {
        let session = from.and_then(|section| targets.grid(section)).map(|grid| {
            let p = &grid.places;
            Session::new(
                grid.boxes_from((0.0, 0.0)),
                index as i32,
                p.ids.clone(),
                p.band_keys.clone(),
                p.band_sets.clone(),
            )
        });
        let mut carry = Carry {
            card,
            from,
            index,
            size,
            pointer: at,
            hover: None,
            preview: None,
            mark: None,
            finger,
            session,
            before: before(state),
        };
        carry.hover = carry.resolve(state, targets, carry.landing(at, targets.density));
        carry
    }

    /// `moveTo`: the pointer at `at`; whether the place it would land changed to another it may land in, which a finger feels.
    pub fn move_to(&mut self, state: &BuilderState, targets: &Targets, at: (f32, f32)) -> bool {
        self.pointer = at;
        let next = self.resolve(state, targets, self.landing(at, targets.density));
        if next == self.hover {
            return false;
        }
        let place = |landing: Option<Landing>| landing.map(|to| (to.section, to.index));
        let slot = next.is_some_and(|to| to.accepted) && place(next) != place(self.hover);
        self.hover = next;
        slot
    }

    /// `landing`: a drop lands where the card is drawn, which for a mouse is centred on the pointer and for a finger
    /// above it.
    fn landing(&self, at: (f32, f32), density: f32) -> (f32, f32) {
        carry_offset::drop_point(&self.drawn(at, density))
    }

    /// Where the card is drawn with the pointer at `at` (`CarryOffset.carried`).
    pub fn drawn(&self, at: (f32, f32), density: f32) -> carry_offset::Drawn {
        carry_offset::carried(at.0, at.1, self.size.0 as f32, self.size.1 as f32, self.finger, density)
    }

    fn resolve(&mut self, state: &BuilderState, targets: &Targets, point: (f32, f32)) -> Option<Landing> {
        if let Some(grid) = targets.grids.iter().find(|g| contains(g.bounds, point)) {
            let section = grid.places.section;
            if Some(section) == self.from && !grid.places.ids.is_empty() {
                return Some(self.reorder(section, grid, point));
            }
            if let Some(session) = &mut self.session {
                session.leave();
            }
            self.preview = None;
            let previous = self.hover.filter(|h| h.section == Some(section)).map(|h| h.index);
            let items = grid.boxes_from(grid.origin);
            // Rows of a deck in pieces sit up to a few gaps apart; a row is still a row.
            let tolerance = grid.places.card_height * 0.45;
            let index = grid_drop_resolver::insertion_index(
                &items,
                point,
                tolerance,
                carry_offset::HYSTERESIS_DP * targets.density,
                previous,
            );
            self.mark =
                grid.places.band_keys.is_none().then(|| grid_drop_resolver::anchor(&items, point.1, tolerance, index));
            let accepted = state.card_of(self.card).is_some_and(|card| state.can_drop(&card, self.from, section));
            return Some(Landing { section: Some(section), index, accepted });
        }
        if let Some(session) = &mut self.session {
            session.leave();
        }
        self.preview = None;
        self.mark = None;
        // Back onto the pool: the copy leaves the deck.
        if self.from.is_some() && targets.pool.is_some_and(|pool| contains(pool, point)) {
            return Some(Landing { section: None, index: 0, accepted: true });
        }
        None
    }

    /// Over its own section: it takes the place of the card it is over.
    fn reorder(&mut self, section: DeckSection, grid: &Grid, point: (f32, f32)) -> Landing {
        let Some(session) = &mut self.session else {
            return Landing { section: Some(section), index: 0, accepted: false };
        };
        let target = session.at(point.0 - grid.origin.0, point.1 - grid.origin.1);
        self.mark = target.edge;
        self.preview = target.order.map(|order| {
            if session.grouped() { Preview::Sets(section, order) } else { Preview::Cells(section, order) }
        });
        Landing { section: Some(section), index: target.index, accepted: target.accepted }
    }

    /// Whether letting go now takes the copy out of the deck (`overPool`).
    pub fn over_pool(&self) -> bool {
        self.from.is_some() && self.hover.is_some_and(|landed| landed.section.is_none())
    }

    /// `destination`: where it would land, in words, over the deck in its row's place. `bands` says whether the Main Deck
    /// stands in bands of groups.
    pub fn destination(&self, state: &BuilderState, bands: bool) -> String {
        let Some(landed) = self.hover else { return "Choose a drop position".to_string() };
        let Some(section) = landed.section else { return "Release to remove this copy".to_string() };
        let grouped = bands && section == DeckSection::Main;
        if !landed.accepted {
            let within = grouped && self.from == Some(section);
            return if within { "Move within the same group" } else { "Not allowed here" }.to_string();
        }
        let name = section.display_name();
        if grouped && self.from != Some(section) {
            return format!("{name} \u{b7} Place by group");
        }
        let Some((by, after)) = self.mark else { return format!("{name} \u{b7} Original position") };
        let beside = usize::try_from(by).ok().and_then(|by| state.deck.section(section).get(by));
        let Some(card) = beside.and_then(|id| state.card_of(*id)) else {
            return format!("Drop into the {name} deck");
        };
        if grouped {
            return format!("{name} \u{b7} Move set {} {}", if after { "after" } else { "before" }, card.name);
        }
        format!("{name} \u{b7} {} {}", if after { "After" } else { "Before" }, card.name)
    }

    /// Where the card in the air would stand once it is let go now, for a finger to see (`NeueDrag.drop`'s `revealAt`).
    pub(crate) fn stands(&self) -> Option<(DeckSection, usize)> {
        let landed = self.hover?;
        let section = landed.section?;
        let at = match &self.preview {
            Some(Preview::Cells(_, order)) => order.iter().position(|i| usize::try_from(*i) == Ok(self.index))?,
            Some(Preview::Sets(..)) => self.index,
            None => usize::try_from(landed.index).ok()?,
        };
        Some((section, at))
    }

    /// `drop`: let go, and the edit the landing promised made; whether the deck or its groups changed.
    pub fn drop(self, state: &mut BuilderState) -> bool {
        let (now, was) = (before(state), &self.before);
        // A new deck is given its place in the library by its first save, which may come with a card in the air: the same deck (B580).
        let same = now.0 == was.0 || was.0.is_none();
        let valid = same && (&now.1, &now.2, &now.3, now.4) == (&was.1, &was.2, &was.3, was.4);
        let Some(landed) = self.hover.filter(|l| valid && l.accepted) else { return false };
        let Some(card) = state.card_of(self.card).map(Cow::into_owned) else { return false };
        let target = landed.section;
        if target.is_some() && target == self.from {
            return match self.preview {
                Some(Preview::Cells(section, order)) if Some(section) == target => {
                    let cards = state.deck.section(section).to_vec();
                    let next: Vec<CardId> = order.iter().filter_map(|i| cards.get(*i as usize).copied()).collect();
                    state.reorder_section(section, next)
                }
                Some(Preview::Sets(section, sets)) if Some(section) == target => {
                    state.set_fitted_order(sets.into_iter().map(CardId).collect());
                    true
                }
                _ => false,
            };
        }
        match (target, self.from) {
            (None, Some(from)) => state.remove_at(&card, from, self.index as i32),
            (None, None) => false,
            (Some(to), None) => state.add_card_at(&card, to, landed.index),
            (Some(to), Some(from)) => state.move_card_to(&card, from, self.index as i32, to, landed.index),
        }
    }
}
