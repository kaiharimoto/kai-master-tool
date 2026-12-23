//! `core/layout/DuelFrames.kt`: where every card of a table is drawn, for a layout and the seats whose eyes it is drawn
//! through. A card inside a pile is placed too, at the pile and out of sight, so that one leaving the pile glides out of
//! it.
//!
//! What a hidden card is drawn as is decided here, by what the viewers may see of it. Two viewers at one screen see both
//! hands and still never a Deck's order.
//!
//! Parity lane: `duel-frames`.

use crate::duel::Thrown;
use crate::duel::action::{Place, Zone};
use crate::duel::state::{DuelState, PileKind, ZoneKind};
use crate::duel::view::DuelSight;

use super::duel_focus::Eyes;
use super::duel_layout::{CARD_RATIO, DuelLayout, HAND_CUT};
use super::slot::Slot;
use super::{at_least, compare, float, float_to_int, max, min};

/// `Z_MATERIAL`.
pub const Z_MATERIAL: f32 = 1.0;
/// `Z_FIELD`.
pub const Z_FIELD: f32 = 2.0;
/// `Z_PILE`.
pub const Z_PILE: f32 = 2.0;
/// `Z_PILE_HIDDEN`: every card of a pile but its top, never drawn.
pub const Z_PILE_HIDDEN: f32 = Z_PILE - 0.0001;
/// `Z_CHAIN`: the chain well's words, over the field and under the hands.
pub const Z_CHAIN: f32 = 3.0;
/// `Z_HAND`.
pub const Z_HAND: f32 = 4.0;
/// `Z_STRIP`: a pile laid open.
pub const Z_STRIP: f32 = 8.0;
/// `STRIP_MIN`: the least a card in an open pile gets before the pile scrolls instead.
pub const STRIP_MIN: f32 = 44.0;
/// `STRIP_SHOWN`: how much of each card in an open pile shows, at least.
pub const STRIP_SHOWN: f32 = 0.8;
/// `STRIP_HEAD`: the open pile's name and its buttons.
pub const STRIP_HEAD: f32 = 24.0;
/// `OVERLAP`: how much of a held card the next one covers.
pub const OVERLAP: f32 = 0.22;
/// `PART`: how far a hand parts round the card in hand.
pub const PART: f32 = 0.6;

/// `CardLook`: how a card is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardLook {
    /// Its face.
    Face,
    /// Its face dimmed and marked as Set: a hidden card its viewer knows.
    Set,
    /// Its back.
    Back,
}

/// `CardFrame`: where one card is drawn, its box upright and turned about its centre.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(missing_docs)]
pub struct CardFrame {
    pub uid: i32,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// Degrees: 90 in Defense Position, and half a turn for a far card facing its owner.
    pub rotation: f32,
    pub look: CardLook,
    pub z: f32,
    pub shown: bool,
    /// In an open pile, over the table.
    pub in_strip: bool,
}

impl CardFrame {
    /// `centerX`.
    #[must_use]
    pub fn center_x(&self) -> f32 {
        self.x + self.w / 2.0
    }

    /// `centerY`.
    #[must_use]
    pub fn center_y(&self) -> f32 {
        self.y + self.h / 2.0
    }

    /// `contains(px, py)`: whether a point is on the card as drawn, turned or not.
    #[must_use]
    #[allow(clippy::float_cmp)]
    pub fn contains(&self, px: f32, py: f32) -> bool {
        let turned = self.rotation % 180.0 != 0.0;
        let hw = (if turned { self.h } else { self.w }) / 2.0;
        let hh = (if turned { self.w } else { self.h }) / 2.0;
        let (cx, cy) = (self.center_x(), self.center_y());
        (cx - hw..=cx + hw).contains(&px) && (cy - hh..=cy + hh).contains(&py)
    }
}

/// What a table is drawn through, beside its state and its layout.
#[derive(Debug, Clone, Copy, Default)]
#[allow(missing_docs)]
pub struct Seen<'a> {
    /// The seats whose eyes it is drawn through.
    pub viewers: &'a [i32],
    /// The pile laid open over the field.
    pub strip: Option<(i32, PileKind)>,
    /// The far seat's cards turned round to face their owner.
    pub facing: bool,
    /// The first row of the open pile in view.
    pub strip_row: i32,
    /// The duel's secret, which keys a hidden hand's order.
    pub secret: i64,
    /// The seat the notation counts from.
    pub viewer: Option<i32>,
    /// The hand's card the pointer or the keys are on.
    pub riffle: Option<i32>,
}

struct Frames<'a> {
    s: &'a DuelState,
    seen: &'a Seen<'a>,
    out: Vec<CardFrame>,
}

/// What `place` is told of a card beside where it goes.
#[derive(Clone, Copy)]
struct How {
    z: f32,
    shown: bool,
    rotation: f32,
    in_strip: bool,
    look: Option<CardLook>,
}

impl How {
    fn at(z: f32, rotation: f32) -> Self {
        Self { z, shown: true, rotation, in_strip: false, look: None }
    }
}

impl Frames<'_> {
    fn look(&self, uid: i32) -> Result<CardLook, Thrown> {
        let c = self.s.card(uid).ok_or(Thrown::NO_SUCH_ELEMENT)?;
        let at = self.s.place_of(uid);
        if !self.seen.viewers.iter().any(|v| DuelSight::sees(self.s, uid, Some(*v))) {
            return Ok(CardLook::Back);
        }
        Ok(match at {
            Some(Place::Zone(_)) if !c.face_up() => CardLook::Set,
            // A Deck is a pile of backs, a known card on top of it too; so is a face-down Extra Deck.
            Some(Place::Pile(p)) if matches!(p.kind, PileKind::Deck | PileKind::Extra) && !c.face_up() => {
                CardLook::Back
            }
            Some(Place::Pile(p)) if p.kind == PileKind::Banished && !c.face_up() => CardLook::Set,
            _ => CardLook::Face,
        })
    }

    fn place(&mut self, uid: i32, slot: Slot, how: How) -> Result<(), Thrown> {
        let look = match how.look {
            Some(look) => look,
            None => self.look(uid)?,
        };
        let Slot { left, top, width, height } = slot;
        let frame = CardFrame {
            uid,
            x: left,
            y: top,
            w: width,
            h: height,
            rotation: how.rotation,
            look,
            z: how.z,
            shown: how.shown,
            in_strip: how.in_strip,
        };
        self.out.push(frame);
        // Materials peek out from under their card, the first three of them.
        let Some(card) = self.s.card(uid) else { return Ok(()) };
        for (k, m) in (0i32..).zip(card.under.iter()) {
            let nth = float(k + 1);
            let d = width * 0.07 * nth;
            self.out.push(CardFrame {
                uid: *m,
                x: left - d,
                y: top - d,
                rotation: how.rotation - how.rotation % 180.0,
                look: CardLook::Face,
                z: how.z - 0.01 * nth,
                shown: how.shown && k < 3,
                in_strip: false,
                ..frame
            });
        }
        Ok(())
    }

    /// The cards standing in a seat's zones, turned by `turn`.
    fn zones(&mut self, l: &DuelLayout, seat: i32, turn: f32) -> Result<(), Thrown> {
        let st = self.s.seat(seat)?.clone();
        for (kind, cards) in [(ZoneKind::Monster, &st.monsters), (ZoneKind::Spell, &st.spells)] {
            for (index, uid) in (0i32..).zip(cards.iter()) {
                let Some(uid) = *uid else { continue };
                let Some(slot) = l.zone(Zone { seat, kind, index }) else { continue };
                let lying = if kind == ZoneKind::Monster { self.lying(uid)? } else { 0.0 };
                self.place(uid, slot, How::at(Z_FIELD, lying + turn))?;
            }
        }
        if let Some(uid) = st.field
            && let Some(slot) = l.zone(Zone { seat, kind: ZoneKind::Field, index: 0 })
        {
            self.place(uid, slot, How::at(Z_FIELD, turn))?;
        }
        Ok(())
    }

    /// `rotationOf(s, uid)`.
    fn lying(&self, uid: i32) -> Result<f32, Thrown> {
        Ok(if self.s.card(uid).ok_or(Thrown::NO_SUCH_ELEMENT)?.defense() { 90.0 } else { 0.0 })
    }

    fn piles(&mut self, l: &DuelLayout, seat: i32, turn: f32) -> Result<(), Thrown> {
        let st = self.s.seat(seat)?.clone();
        for kind in [PileKind::Deck, PileKind::Extra, PileKind::Gy, PileKind::Banished] {
            if self.seen.strip == Some((seat, kind)) {
                continue;
            }
            let Some(slot) = l.pile(seat, kind) else { continue };
            // The top card alone is drawn; the rest share one depth under it, so a shuffle moves none of them.
            for (i, uid) in st.pile(kind).iter().enumerate() {
                let z = if i == 0 { Z_PILE } else { Z_PILE_HIDDEN };
                self.place(*uid, slot, How { shown: i == 0, ..How::at(z, turn) })?;
            }
        }
        Ok(())
    }

    fn hand(&mut self, l: &DuelLayout, seat: i32, turn: f32) -> Result<(), Thrown> {
        let Some(band) = l.pile(seat, PileKind::Hand) else {
            // A folded hand waits by its seat's score, out of sight.
            let at = l.score_of(seat).unwrap_or(l.turn);
            let w = l.card * 0.3;
            let slot = Slot { left: at.left, top: at.top, width: w, height: w * CARD_RATIO };
            for uid in self.s.seat(seat)?.hand.clone().iter() {
                self.place(*uid, slot, How { shown: false, ..How::at(Z_HAND, 0.0) })?;
            }
            return Ok(());
        };
        // Another seat's hidden hand in no order of its own, as a view sends it.
        let eyes = Eyes { viewers: self.seen.viewers, secret: self.seen.secret, viewer: self.seen.viewer };
        let shown = eyes.hand(self.s, seat)?;
        let near = seat == l.bottom;
        let at = self.seen.riffle.and_then(|u| shown.iter().position(|x| *x == u));
        let laid = held(shown.len(), band, if near { l.hand_card } else { l.far_hand_card }, at, !near);
        for (uid, (slot, z)) in shown.iter().zip(laid) {
            self.place(*uid, slot, How::at(z, turn))?;
        }
        Ok(())
    }

    fn strip(&mut self, l: &DuelLayout, seat: i32, kind: PileKind) -> Result<(), Thrown> {
        let cards = self.s.seat(seat)?.pile(kind).clone();
        let grid = strip_grid(cards.len(), l);
        let first_row = self.seen.strip_row.clamp(0, (grid.rows - grid.visible_rows).max(0));
        let first = first_row * grid.per_row;
        let in_view = first..first + grid.visible_rows * grid.per_row;
        for (i, (uid, cell)) in (0i32..).zip(cards.iter().zip(&grid.cells)) {
            let shown = in_view.contains(&i);
            // Rows scrolled out of view wait at the band's edge, hidden.
            let top = if shown {
                cell.top - float(first / grid.per_row) * grid.row_step
            } else if i < first {
                grid.area.top
            } else {
                grid.area.bottom() - cell.height
            };
            let card = self.s.card(*uid);
            // The owner looking through their own Deck sees it; everyone else what they could anyway.
            let own = card.is_some_and(|c| self.seen.viewers.contains(&c.owner));
            let look = match kind {
                PileKind::Deck | PileKind::Extra if own => Some(CardLook::Face),
                PileKind::Banished if own => {
                    Some(if card.is_some_and(|c| c.face_up()) { CardLook::Face } else { CardLook::Set })
                }
                _ => None,
            };
            let how = How { z: Z_STRIP + float(i) * 0.001, shown, rotation: 0.0, in_strip: true, look };
            self.place(*uid, Slot { top, ..*cell }, how)?;
        }
        Ok(())
    }
}

/// `DuelFrames.of(…)`: every card's frame.
///
/// # Errors
///
/// Where Kotlin throws: a zone or a pile that names a card the table does not hold.
pub fn of(s: &DuelState, l: &DuelLayout, seen: &Seen<'_>) -> Result<Vec<CardFrame>, Thrown> {
    let mut frames = Frames { s, seen, out: Vec::with_capacity(s.cards.len()) };
    // The far side's cards face their owner, when the table is set to.
    let turn = |seat: i32| if seen.facing && l.two_sided && seat != l.bottom { 180.0 } else { 0.0 };
    for (index, uid) in (0i32..).zip(s.emz.iter()) {
        let Some(uid) = *uid else { continue };
        let Some(slot) = l.zone(Zone { seat: 0, kind: ZoneKind::Emz, index }) else { continue };
        let controller = s.card(uid).ok_or(Thrown::NO_SUCH_ELEMENT)?.controller;
        let rotation = frames.lying(uid)? + turn(controller);
        frames.place(uid, slot, How::at(Z_FIELD, rotation))?;
    }
    let seats = if l.two_sided { vec![0, 1] } else { vec![l.bottom] };
    for seat in seats {
        frames.zones(l, seat, turn(seat))?;
        frames.piles(l, seat, turn(seat))?;
        frames.hand(l, seat, turn(seat))?;
    }
    if let Some((seat, kind)) = seen.strip {
        frames.strip(l, seat, kind)?;
    }
    Ok(frames.out)
}

/// `StripGrid`: an open pile laid in rows over the field, its top card first, the rows standing on the field's foot.
#[derive(Debug, Clone, PartialEq)]
#[allow(missing_docs)]
pub struct StripGrid {
    pub card: f32,
    pub per_row: i32,
    pub rows: i32,
    /// Rows that fit; when fewer than `rows`, the pile scrolls a row at a time.
    pub visible_rows: i32,
    pub row_step: f32,
    /// The ground under the rows.
    pub area: Slot,
    pub cells: Vec<Slot>,
}

impl StripGrid {
    /// `scrolls`.
    #[must_use]
    pub fn scrolls(&self) -> bool {
        self.visible_rows < self.rows
    }

    fn plan(n: i32, l: &DuelLayout, w: f32) -> Self {
        let (width, bottom) = (l.field.width, l.field.bottom());
        // The whole table to its top margin, less the pile's head and its frame.
        let room = bottom - STRIP_HEAD - l.gap * 2.0 - 8.0;
        let count = n.max(1);
        let h = w * CARD_RATIO;
        let row_gap = at_least(w * 0.08, 3.0);
        let capacity = float_to_int((width - w) / (w * STRIP_SHOWN)) + 1;
        let rows = (count + capacity - 1) / capacity;
        let per_row = (count + rows - 1) / rows;
        let natural = w * 1.06;
        let step = if per_row <= 1 { natural } else { min(natural, (width - w) / float(per_row - 1)) };
        let row_step = h + row_gap;
        let visible_rows = float_to_int((room + row_gap) / row_step).clamp(1, rows);
        let area_h = float(visible_rows) * row_step - row_gap;
        let area = Slot { left: l.field.left, top: bottom - area_h, width, height: area_h };
        let cells = (0..n)
            .map(|i| {
                let row = i / per_row;
                let in_row = if row == rows - 1 { n - row * per_row } else { per_row };
                let used = w + step * float(in_row - 1);
                let left = l.field.left + (width - used) / 2.0 + float(i % per_row) * step;
                Slot { left, top: area.top + float(row) * row_step, width: w, height: h }
            })
            .collect();
        Self { card: w, per_row, rows, visible_rows, row_step, area, cells }
    }
}

/// `stripGrid(n, l)`: the largest cards that show every row, down to [`STRIP_MIN`].
#[must_use]
pub fn strip_grid(n: usize, l: &DuelLayout) -> StripGrid {
    let n = i32::try_from(n).unwrap_or(i32::MAX);
    let mut w = min(l.card, max(56.0, l.card * STRIP_SHOWN));
    loop {
        let grid = StripGrid::plan(n, l, w);
        if !grid.scrolls() || w <= STRIP_MIN {
            return grid;
        }
        w = max(STRIP_MIN, w - 2.0);
    }
}

/// `stripBand(l, n)`: what an open pile of `n` cards covers.
#[must_use]
pub fn strip_band(l: &DuelLayout, n: usize) -> Slot {
    strip_grid(n, l).area
}

/// `fan(n, band, w)`: cards side by side while they fit, overlapping evenly when they do not, centred either way.
#[must_use]
pub fn fan(n: usize, band: Slot, w: f32) -> Vec<Slot> {
    let n = i32::try_from(n).unwrap_or(i32::MAX);
    let h = w * CARD_RATIO;
    let gap = w * 0.06;
    let natural = float(n) * w + float(n - 1) * gap;
    let step = if natural <= band.width || n == 1 { w + gap } else { (band.width - w) / float(n - 1) };
    let used = if n == 1 { w } else { w + step * float(n - 1) };
    let left = band.left + (band.width - used) / 2.0;
    let top = band.top + (band.height - h) / 2.0;
    (0..n).map(|i| Slot { left: left + float(i) * step, top, width: w, height: h }).collect()
}

/// `held(n, band, w, at, fromTop)`: a hand as it is held, each card a little over the one before. The card `at` rises
/// whole in front of the rest, and its neighbours part round it. `from_top` is the far hand, dropping from the top edge.
#[must_use]
#[allow(clippy::many_single_char_names)] // A box is its x, y and w.
pub fn held(n: usize, band: Slot, w: f32, at: Option<usize>, from_top: bool) -> Vec<(Slot, f32)> {
    let n = i32::try_from(n).unwrap_or(i32::MAX);
    let h = w * CARD_RATIO;
    let natural = w * (1.0 - OVERLAP);
    let step = if n == 1 { 0.0 } else { at_least(min(natural, (band.width - w) / float(n - 1)), w * 0.12) };
    let used = w + step * float(n - 1);
    let left = band.left + (band.width - used) / 2.0;
    let cover = at_least(w - step, 0.0);
    let rise = h * HAND_CUT * (if from_top { -1.0 } else { 1.0 });
    let at = at.and_then(|i| i32::try_from(i).ok());
    (0..n)
        .map(|i| {
            let mut x = left + float(i) * step;
            let mut y = band.top;
            let mut z = Z_HAND + float(i) * 0.001;
            match at.map(|at| i - at) {
                None => {}
                Some(0) => {
                    y -= rise;
                    z = Z_HAND + 0.5;
                }
                Some(d) => {
                    x += (if d < 0 { -1.0 } else { 1.0 }) * cover * PART / float(d.abs().min(3));
                    if d.abs() == 1 {
                        y -= rise * 0.3;
                    }
                }
            }
            (Slot { left: x, top: y, width: w, height: h }, z)
        })
        .collect()
}

/// `handIndex(frames, hand, x)`: the place a card dropped at `x` would take, before the card whose middle is right of it.
#[must_use]
pub fn hand_index(frames: &[CardFrame], hand: &[i32], x: f32) -> usize {
    hand.iter()
        .position(|uid| x < frames.iter().find(|f| f.uid == *uid).map_or(f32::MAX, CardFrame::center_x))
        .unwrap_or(hand.len())
}

/// `hit(frames, x, y)`: the topmost shown card under a point.
#[must_use]
pub fn hit(frames: &[CardFrame], x: f32, y: f32) -> Option<&CardFrame> {
    // The first of the topmost, as `maxByOrNull` keeps it.
    frames.iter().filter(|f| f.shown && f.contains(x, y)).fold(None, |best: Option<&CardFrame>, f| match best {
        Some(b) if compare(f.z, b.z).is_le() => Some(b),
        _ => Some(f),
    })
}
