//! `core/layout/DuelFocus.kt`: the keyboard's focus on the duel's table, a grid over the table as it is drawn, so the
//! arrows walk it the way the eye reads it.
//!
//! Rows run from the far hand down to the near one. Each cell has a column, 0 at the grid's left edge and 6 at its right,
//! a hand card's where the hand puts it, so up and down land on what stands above or below. An empty zone is a cell too.
//! Nothing wraps: at an edge the focus stays.
//!
//! Parity lane: `duel-focus`.

use crate::duel::Thrown;
use crate::duel::action::{Place, Zone};
use crate::duel::state::{DuelState, PileKind, ZoneKind};
use crate::duel::text::notation;
use crate::duel::view::{DuelSight, DuelView};

use super::duel_frames::OVERLAP;
use super::duel_layout::{DuelLayout, HAND_SCALE};
use super::{at_least, compare, float, min};

/// `CARD_IN_PITCH`: a card's width in the zones' pitch, card and lane.
const CARD_IN_PITCH: f32 = 1.0 / 1.1;
/// `GRID_IN_PITCH`: seven cards and six lanes in the zones' pitch.
const GRID_IN_PITCH: f32 = 7.6 / 1.1;

/// `DuelFocus.Slot`: somewhere the focus can stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusSlot {
    /// A zone, empty or not; the Extra Monster Zones keyed by seat 0.
    Zone(Zone),
    /// A pile shut, standing for its top card; never the hand.
    Pile(i32, PileKind),
    /// A card of a hand by its place, left to right.
    HandCard(i32, i32),
    /// A card of a pile laid open, 0 the top.
    PileCard(i32, PileKind, i32),
    /// Chain Link n + 1 in the chain's well.
    Link(i32),
}

/// `DuelFocus.Dir`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(missing_docs)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

/// `DuelFocus.Shape`: the table as drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(missing_docs)]
pub struct Shape {
    pub two_sided: bool,
    /// Whether the far hand has a band.
    pub far_hand: bool,
    pub far_scale: f32,
    /// How many cards an open pile lays in a row.
    pub strip_per_row: i32,
}

impl Default for Shape {
    fn default() -> Self {
        Self { two_sided: true, far_hand: true, far_scale: 1.0, strip_per_row: 1 }
    }
}

impl Shape {
    /// `Shape.of(l, stripPerRow)`.
    #[must_use]
    pub fn of(l: &DuelLayout, strip_per_row: i32) -> Self {
        Self {
            two_sided: l.two_sided,
            far_hand: !l.far_hand_folded,
            far_scale: l.far_scale,
            strip_per_row: strip_per_row.max(1),
        }
    }
}

/// `DuelFocus.Eyes`: whose eyes the table is drawn through, and the duel's secret that keys its veils. No viewers see
/// everything.
#[derive(Debug, Clone, Copy, Default)]
#[allow(missing_docs)]
pub struct Eyes<'a> {
    pub viewers: &'a [i32],
    pub secret: i64,
    /// The seat the notation counts from: every other seat's hand is then in its order, face-up to a hot seat or not.
    pub viewer: Option<i32>,
}

impl Eyes<'_> {
    /// `hand(s, seat)`: a hand left to right as these eyes are shown it. A hand none of them sees is sorted by veil, never
    /// in its true order: which card came in last is not theirs to see.
    ///
    /// # Errors
    ///
    /// Where the table has no such seat.
    pub fn hand(&self, s: &DuelState, seat: i32) -> Result<Vec<i32>, Thrown> {
        let hand = s.seat(seat)?.hand.to_vec();
        if let Some(viewer) = self.viewer {
            return Ok(if seat == viewer { hand } else { notation::hand_order(s, seat, viewer, self.secret) });
        }
        if self.viewers.is_empty() || self.viewers.contains(&seat) {
            return Ok(hand);
        }
        let epoch = |uid: i32| s.epoch.0.iter().find(|(u, _)| *u == uid).map_or(0, |(_, e)| *e);
        let mut out = hand;
        out.sort_by_key(|uid| {
            if self.viewers.iter().any(|v| DuelSight::sees(s, *uid, Some(*v))) {
                *uid
            } else {
                DuelView::veil(self.secret, *uid, epoch(*uid))
            }
        });
        Ok(out)
    }
}

/// `DuelFocus.Cell`: a slot in a row, 0 the top one drawn, at a column.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(missing_docs)]
pub struct Cell {
    pub slot: FocusSlot,
    pub row: usize,
    pub column: f32,
}

/// `zone(seat, kind, index)`: a zone's slot, the Extra Monster Zones keyed by seat 0.
#[must_use]
pub fn zone(seat: i32, kind: ZoneKind, index: i32) -> FocusSlot {
    FocusSlot::Zone(Zone { seat: if kind == ZoneKind::Emz { 0 } else { seat }, kind, index })
}

/// The left Extra Monster Zone as drawn: 0 for seat 0 at the bottom, 1 for seat 1.
fn emz_left(viewer: i32) -> i32 {
    i32::from(viewer != 0)
}

fn count(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

/// A row of five zones between what stands at its ends, its zones' columns counted by `column`.
fn row(seat: i32, kind: ZoneKind, ends: (FocusSlot, FocusSlot), column: impl Fn(i32) -> i32) -> Vec<(FocusSlot, f32)> {
    let mut out = vec![(ends.0, 0.0)];
    out.extend((0..5).map(|i| (zone(seat, kind, i), float(column(i)))));
    out.push((ends.1, 6.0));
    out
}

/// `rows(s, viewer, shape)`: every row of the grid, top to bottom, its cells left to right. A hand with no cards has none.
///
/// # Errors
///
/// Where the table has no such seat.
pub fn rows(s: &DuelState, viewer: i32, shape: &Shape) -> Result<Vec<Vec<Cell>>, Thrown> {
    let (near, far) = (viewer, 1 - viewer);
    let two = shape.two_sided && !s.solo;
    let mut raw = Vec::with_capacity(7);
    if two {
        if shape.far_hand {
            raw.push(hand(s, far, HAND_SCALE * shape.far_scale, shape.far_scale)?);
        }
        let ends = (FocusSlot::Pile(far, PileKind::Deck), FocusSlot::Pile(far, PileKind::Extra));
        raw.push(row(far, ZoneKind::Spell, ends, |i| 5 - i));
        let ends = (FocusSlot::Pile(far, PileKind::Gy), zone(far, ZoneKind::Field, 0));
        raw.push(row(far, ZoneKind::Monster, ends, |i| 5 - i));
    }
    // The shared row: the Extra Monster Zones either side of the chain's well, a cell while a chain stands.
    let mut shared = Vec::with_capacity(5);
    if two {
        shared.push((FocusSlot::Pile(far, PileKind::Banished), 0.0));
    }
    let left = emz_left(viewer);
    shared.push((zone(0, ZoneKind::Emz, left), 2.0));
    if !s.chain.is_empty() {
        shared.push((FocusSlot::Link(count(s.chain.len()) - 1), 3.0));
    }
    shared.push((zone(0, ZoneKind::Emz, 1 - left), 4.0));
    shared.push((FocusSlot::Pile(near, PileKind::Banished), 6.0));
    raw.push(shared);
    let ends = (zone(near, ZoneKind::Field, 0), FocusSlot::Pile(near, PileKind::Gy));
    raw.push(row(near, ZoneKind::Monster, ends, |i| 1 + i));
    let ends = (FocusSlot::Pile(near, PileKind::Extra), FocusSlot::Pile(near, PileKind::Deck));
    raw.push(row(near, ZoneKind::Spell, ends, |i| 1 + i));
    raw.push(hand(s, near, HAND_SCALE, 1.0)?);
    raw.retain(|row| !row.is_empty());
    Ok(raw
        .into_iter()
        .enumerate()
        .map(|(row, mut cells)| {
            cells.sort_by(|a, b| compare(a.1, b.1));
            cells.into_iter().map(|(slot, column)| Cell { slot, row, column }).collect()
        })
        .collect())
}

/// `cells(s, viewer, shape)`: every cell, row by row.
///
/// # Errors
///
/// As [`rows`].
pub fn cells(s: &DuelState, viewer: i32, shape: &Shape) -> Result<Vec<Cell>, Thrown> {
    Ok(rows(s, viewer, shape)?.concat())
}

/// A hand's cards at their columns, as the hand is held. `width` is a card's width in the zones' pitch and `span` the
/// band's width as a share of the grid's.
fn hand(s: &DuelState, seat: i32, width: f32, span: f32) -> Result<Vec<(FocusSlot, f32)>, Thrown> {
    let n = count(s.seat(seat)?.hand.len());
    let w = CARD_IN_PITCH * width;
    let band = GRID_IN_PITCH * span;
    let step = if n <= 1 { 0.0 } else { at_least(min(w * (1.0 - OVERLAP), (band - w) / float(n - 1)), w * 0.12) };
    let middle = float(n - 1) / 2.0;
    Ok((0..n).map(|i| (FocusSlot::HandCard(seat, i), 3.0 + (float(i) - middle) * step)).collect())
}

/// `home(s, viewer)`: where the focus starts, the viewer's first card in hand or else their first Monster Zone.
///
/// # Errors
///
/// Where the table has no such seat.
pub fn home(s: &DuelState, viewer: i32) -> Result<FocusSlot, Thrown> {
    Ok(if s.seat(viewer)?.hand.is_empty() {
        zone(viewer, ZoneKind::Monster, 0)
    } else {
        FocusSlot::HandCard(viewer, 0)
    })
}

/// [`settle`], with the chain's well standing for its newest link, as the grid holds it.
fn stands(from: FocusSlot, s: &DuelState, viewer: i32, shape: &Shape) -> Result<FocusSlot, Thrown> {
    Ok(match settle(from, s, viewer, shape)? {
        FocusSlot::Link(_) => FocusSlot::Link(count(s.chain.len()) - 1),
        at => at,
    })
}

/// `step(from, dir, s, viewer, shape)`: the slot one step away, or the same one at an edge. Up and down go to the next
/// row's nearest column, a tie to the one nearer the middle. With no focus yet, [`home`].
///
/// # Errors
///
/// Where the table has no such seat.
pub fn step(from: Option<FocusSlot>, dir: Dir, s: &DuelState, viewer: i32, shape: &Shape) -> Result<FocusSlot, Thrown> {
    let Some(from) = from else { return home(s, viewer) };
    if let FocusSlot::PileCard(seat, kind, index) = from {
        return step_strip((seat, kind, index), dir, s, shape.strip_per_row);
    }
    // In the chain's well, up and down walk its links before they leave it.
    if let FocusSlot::Link(index) = from
        && !s.chain.is_empty()
    {
        let last = count(s.chain.len()) - 1;
        let i = index.clamp(0, last);
        if dir == Dir::Up && i > 0 {
            return Ok(FocusSlot::Link(i - 1));
        }
        if dir == Dir::Down && i < last {
            return Ok(FocusSlot::Link(i + 1));
        }
    }
    let rows = rows(s, viewer, shape)?;
    let at = stands(from, s, viewer, shape)?;
    let Some(cell) = rows.iter().flatten().find(|c| c.slot == at) else { return home(s, viewer) };
    let row = &rows[cell.row];
    let place = row.iter().position(|c| c == cell).unwrap_or(0);
    Ok(match dir {
        Dir::Left => place.checked_sub(1).map_or(cell.slot, |i| row[i].slot),
        Dir::Right => row.get(place + 1).map_or(cell.slot, |c| c.slot),
        Dir::Up | Dir::Down => {
            let next = if dir == Dir::Up { cell.row.checked_sub(1) } else { Some(cell.row + 1) };
            next.and_then(|i| rows.get(i)).and_then(|r| nearest(r, cell.column)).unwrap_or(cell.slot)
        }
    })
}

fn nearest(row: &[Cell], column: f32) -> Option<FocusSlot> {
    row.iter()
        .min_by(|a, b| {
            compare((a.column - column).abs(), (b.column - column).abs())
                .then_with(|| compare((a.column - 3.0).abs(), (b.column - 3.0).abs()))
        })
        .map(|c| c.slot)
}

/// `rowStart(from, …)`: the first cell of the focus's row, an open pile's of its row in the pile.
///
/// # Errors
///
/// Where the table has no such seat.
pub fn row_start(from: Option<FocusSlot>, s: &DuelState, viewer: i32, shape: &Shape) -> Result<FocusSlot, Thrown> {
    edge(from, s, viewer, shape, true)
}

/// `rowEnd(from, …)`: the last cell of the focus's row.
///
/// # Errors
///
/// Where the table has no such seat.
pub fn row_end(from: Option<FocusSlot>, s: &DuelState, viewer: i32, shape: &Shape) -> Result<FocusSlot, Thrown> {
    edge(from, s, viewer, shape, false)
}

fn edge(from: Option<FocusSlot>, s: &DuelState, viewer: i32, shape: &Shape, first: bool) -> Result<FocusSlot, Thrown> {
    let Some(from) = from else { return home(s, viewer) };
    if let FocusSlot::PileCard(seat, kind, index) = from {
        let n = count(s.seat(seat)?.pile(kind).len());
        if n == 0 {
            return Ok(from);
        }
        let per = shape.strip_per_row.max(1);
        let start = (index.clamp(0, n - 1) / per) * per;
        return Ok(FocusSlot::PileCard(seat, kind, if first { start } else { (start + per).min(n) - 1 }));
    }
    let at = stands(from, s, viewer, shape)?;
    let rows = rows(s, viewer, shape)?;
    let Some(cell) = rows.iter().flatten().find(|c| c.slot == at) else { return home(s, viewer) };
    let row = &rows[cell.row];
    Ok((if first { row.first() } else { row.last() }).unwrap_or(cell).slot)
}

/// Through an open pile's rows: along one, or a row up or down, onto its last card where the row is shorter.
fn step_strip(
    (seat, kind, index): (i32, PileKind, i32),
    dir: Dir,
    s: &DuelState,
    per_row: i32,
) -> Result<FocusSlot, Thrown> {
    let n = count(s.seat(seat)?.pile(kind).len());
    if n == 0 {
        return Ok(FocusSlot::PileCard(seat, kind, 0));
    }
    let per = per_row.max(1);
    let i = index.clamp(0, n - 1);
    let (col, row) = (i % per, i / per);
    let rows = (n + per - 1) / per;
    let to = match dir {
        Dir::Left if col > 0 => i - 1,
        Dir::Right if col < per - 1 && i + 1 < n => i + 1,
        Dir::Up if row > 0 => i - per,
        Dir::Down if row < rows - 1 => (i + per).min(n - 1),
        _ => i,
    };
    Ok(FocusSlot::PileCard(seat, kind, to))
}

/// `settle(slot, s, viewer, shape)`: a slot made good on the table as it is now. A hand card past the hand's end is its
/// last card; a hand gone empty, or a far place on a table drawn from one side, is [`home`].
///
/// # Errors
///
/// Where the table has no such seat.
pub fn settle(slot: FocusSlot, s: &DuelState, viewer: i32, shape: &Shape) -> Result<FocusSlot, Thrown> {
    Ok(match slot {
        FocusSlot::HandCard(seat, index) => {
            let n = count(s.seat(seat)?.hand.len());
            let drawn = seat == viewer || (shape.two_sided && !s.solo && shape.far_hand);
            if n == 0 || !drawn { home(s, viewer)? } else { FocusSlot::HandCard(seat, index.clamp(0, n - 1)) }
        }
        FocusSlot::PileCard(seat, kind, index) => {
            let n = count(s.seat(seat)?.pile(kind).len());
            FocusSlot::PileCard(seat, kind, index.clamp(0, (n - 1).max(0)))
        }
        FocusSlot::Link(index) if !s.chain.is_empty() => FocusSlot::Link(index.clamp(0, count(s.chain.len()) - 1)),
        // The chain over, its well is the shared row's middle: an Extra Monster Zone.
        FocusSlot::Link(_) => settle(zone(0, ZoneKind::Emz, emz_left(viewer)), s, viewer, shape)?,
        slot => {
            if cells(s, viewer, shape)?.iter().any(|c| c.slot == slot) {
                slot
            } else {
                home(s, viewer)?
            }
        }
    })
}

/// `uidAt(s, slot, eyes)`: the card there, a pile's top one; none for an empty place. A hand card counts in the order
/// `eyes` are shown it.
///
/// # Errors
///
/// Where the table has no such seat or zone.
pub fn uid_at(s: &DuelState, slot: FocusSlot, eyes: &Eyes<'_>) -> Result<Option<i32>, Thrown> {
    let nth = |list: &[i32], i: i32| usize::try_from(i).ok().and_then(|i| list.get(i)).copied();
    Ok(match slot {
        FocusSlot::Zone(z) => s.at(&z)?,
        FocusSlot::Pile(seat, kind) => s.seat(seat)?.pile(kind).first().copied(),
        FocusSlot::HandCard(seat, index) => nth(&eyes.hand(s, seat)?, index),
        FocusSlot::PileCard(seat, kind, index) => nth(s.seat(seat)?.pile(kind), index),
        FocusSlot::Link(index) => usize::try_from(index).ok().and_then(|i| s.chain.get(i)).and_then(|l| l.uid),
    })
}

/// `slotOf(s, uid, strip, eyes)`: where a card stands now, so the focus goes with it; a material's is the card it is
/// under. None once it has left.
///
/// # Errors
///
/// Where the table has no such seat, or a card is its own material.
pub fn slot_of(
    s: &DuelState,
    uid: i32,
    strip: Option<(i32, PileKind)>,
    eyes: &Eyes<'_>,
) -> Result<Option<FocusSlot>, Thrown> {
    let mut uid = uid;
    // Kotlin asks the host in turn: past every card of the table it has come round to one again.
    for _ in 0..=s.cards.len() {
        return Ok(match s.place_of(uid) {
            Some(Place::Zone(z)) => Some(zone(z.seat, z.kind, z.index)),
            Some(Place::Pile(p)) if p.kind == PileKind::Hand => {
                let at = eyes.hand(s, p.seat)?.iter().position(|u| *u == uid).unwrap_or(0);
                Some(FocusSlot::HandCard(p.seat, count(at)))
            }
            Some(Place::Pile(p)) if strip == Some((p.seat, p.kind)) => {
                Some(FocusSlot::PileCard(p.seat, p.kind, p.at.unwrap_or(0)))
            }
            Some(Place::Pile(p)) => Some(FocusSlot::Pile(p.seat, p.kind)),
            Some(Place::Under(under)) => {
                uid = under.host;
                continue;
            }
            Some(Place::Void) | None => None,
        });
    }
    Err(Thrown::STACK)
}

/// `follow(focus, uid, …)`: the focus after the table changed, on the card it was on wherever that went, or else the same
/// place made good.
///
/// # Errors
///
/// As [`slot_of`] and [`settle`].
pub fn follow(
    focus: Option<FocusSlot>,
    uid: Option<i32>,
    s: &DuelState,
    viewer: i32,
    shape: &Shape,
    strip: Option<(i32, PileKind)>,
    eyes: &Eyes<'_>,
) -> Result<Option<FocusSlot>, Thrown> {
    let Some(focus) = focus else { return Ok(None) };
    let moved = match uid {
        Some(uid) => slot_of(s, uid, strip, eyes)?,
        None => None,
    };
    // A card gone into a pile not drawn (a far hand folded away) leaves the focus where it was.
    if let Some(moved) = moved
        && (matches!(moved, FocusSlot::PileCard(..)) || settle(moved, s, viewer, shape)? == moved)
    {
        return Ok(Some(moved));
    }
    settle(focus, s, viewer, shape).map(Some)
}

/// `label(slot, viewer)`: the slot's coordinate from a seat, as the notation writes it.
#[must_use]
pub fn label(slot: FocusSlot, viewer: i32) -> String {
    let place = match slot {
        FocusSlot::Link(index) => return format!("link {}", index.wrapping_add(1)),
        FocusSlot::Zone(z) => Place::Zone(z),
        FocusSlot::Pile(seat, kind) => Place::pile(seat, kind, None),
        FocusSlot::HandCard(seat, index) => Place::pile(seat, PileKind::Hand, Some(index)),
        FocusSlot::PileCard(seat, kind, index) => Place::pile(seat, kind, Some(index)),
    };
    notation::slot_coord(&place, viewer).unwrap_or_else(|| pile_word(PileKind::Hand).to_string())
}

/// `pileWord(kind)`: a pile's short name in the notation.
#[must_use]
pub fn pile_word(kind: PileKind) -> &'static str {
    match kind {
        PileKind::Gy => "gy",
        PileKind::Banished => "ban",
        PileKind::Extra => "ex",
        PileKind::Deck => "dk",
        PileKind::Hand => "h",
    }
}
