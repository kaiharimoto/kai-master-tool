//! `core/layout/DuelLayout.kt`: where everything on the duel's table stands, for a window of a size. The card's width is
//! the one free variable, held under a cap; all else is a fraction of it or a fixed band, so the table reads the same at
//! any size.
//!
//! Parity lane: `duel-layout`.

use crate::board::board_card::DuelPhase;
use crate::duel::action::Zone;
use crate::duel::state::{PileKind, ZoneKind};

use super::clear_of;
use super::form_factor::FormFactor;
use super::slot::Slot;
use super::{at_least, coerce, float, max, min};

/// `DuelLayouter.CARD_RATIO`: a card's height by its width.
pub const CARD_RATIO: f32 = 86.0 / 59.0;
/// `MIN_CARD`: the least a card may be to be read.
pub const MIN_CARD: f32 = 34.0;
/// `CAP_DESK`.
pub const CAP_DESK: f32 = 132.0;
/// `CAP_TABLET`.
pub const CAP_TABLET: f32 = 112.0;
/// `CAP_PHONE`.
pub const CAP_PHONE: f32 = 96.0;
/// `INSPECTOR_MIN`.
pub const INSPECTOR_MIN: f32 = 260.0;
/// The least of a column that is made for a question beside a phone's table.
const COLUMN_MIN: f32 = 200.0;
/// `INSPECTOR_MAX`.
pub const INSPECTOR_MAX: f32 = 380.0;
/// `LOG_MIN`.
pub const LOG_MIN: f32 = 260.0;
/// `LOG_MAX`.
pub const LOG_MAX: f32 = 360.0;
/// `FAR_SHRUNK`: the far side's scale on a short window.
pub const FAR_SHRUNK: f32 = 0.75;
/// `PHASE_MIN`: the least a control in the phase column may be, for a finger.
pub const PHASE_MIN: f32 = 32.0;
/// `PHASE_SPACING`.
pub const PHASE_SPACING: f32 = 4.0;
/// `PHASES_FULL`: six phases and End turn at [`PHASE_MIN`], with the spacing between.
pub const PHASES_FULL: f32 = 7.2 * PHASE_MIN + 6.0 * PHASE_SPACING;
/// `HAND_SCALE`: a hand's card against the field's.
pub const HAND_SCALE: f32 = 1.25;
/// The most a whole hand's card is against the field's, where there is height left over for it; what it always is at one player's
/// table on a phone lying down, where at Kotlin's size no two cards could be told apart. Not Kotlin's.
const HAND_MOST: f32 = 1.55;
/// How much of a card's width a larger hand leaves to the die and the coin at its end.
const DICE_ASIDE: f32 = 1.4;
/// `HAND_CUT`: the share of a hand's card past the window's edge.
pub const HAND_CUT: f32 = 0.2;
/// `DROP_WORDS`: how far over a spot the words of a drop begin, dp (B1076).
pub const DROP_WORDS: f32 = 22.0;
/// `FINGER`: how much round the pointer is under a finger, dp.
pub const FINGER: f32 = 22.0;

/// `DuelSpot`: somewhere a card or a control sits on the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DuelSpot {
    /// A zone; the Extra Monster Zones are keyed by seat 0, being shared.
    Zone(Zone),
    /// A pile, by its seat.
    Pile(i32, PileKind),
    /// A seat's hand.
    Hand(i32),
    /// The chain's well.
    Chain,
}

/// `PhaseBox.Kind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhaseKind {
    /// One phase of the six.
    Phase,
    /// End turn.
    End,
    /// Compact: the phase now.
    Now,
    /// Compact: Next phase.
    Next,
}

/// `PhaseBox`: one control of the phase column.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(missing_docs)]
pub struct PhaseBox {
    pub kind: PhaseKind,
    pub slot: Slot,
    pub phase: Option<DuelPhase>,
}

/// `DuelLayout`: a table solved for a window of `width` by `height`.
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::struct_excessive_bools)] // Kotlin's own fields.
pub struct DuelLayout {
    /// `width`.
    pub width: f32,
    /// `height`.
    pub height: f32,
    /// `card`: the near side's card.
    pub card: f32,
    /// `cardHeight`.
    pub card_height: f32,
    /// `gap`: the lane between zones.
    pub gap: f32,
    /// `farScale`: the far side's cards against `card`.
    pub far_scale: f32,
    /// `spots`, in the order they were laid.
    pub spots: Vec<(DuelSpot, Slot)>,
    /// `score`: each seat's name and life points, at its own end of the score column.
    pub score: [Option<Slot>; 2],
    /// `turn`.
    pub turn: Slot,
    /// `phases`: the six phases and End turn, between the two seats.
    pub phases: Slot,
    /// `field`: the grid of zones, both sides.
    pub field: Slot,
    /// `inspector`.
    pub inspector: Option<Slot>,
    /// `log`.
    pub log: Option<Slot>,
    /// `logInInspector`: the log is a tab of the inspector.
    pub log_in_inspector: bool,
    /// `drawers`: neither rail fits, and both are drawers over the table.
    pub drawers: bool,
    /// `farHandFolded`: the far hand is a count by its seat's name.
    pub far_hand_folded: bool,
    /// `bottom`: the seat drawn at the bottom.
    pub bottom: i32,
    /// `twoSided`.
    pub two_sided: bool,
    /// `fits`: the card is large enough to read.
    pub fits: bool,
    /// `handCard`: the near hand's card.
    pub hand_card: f32,
    /// `farHandCard`.
    pub far_hand_card: f32,
}

/// `DuelLayout.LogPlace`: where the log is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogPlace {
    /// Beside the table.
    Rail,
    /// A tab of the card's rail.
    Tab,
    /// In a drawer over the table.
    Drawer,
}

impl DuelLayout {
    /// `get(spot)`.
    #[must_use]
    pub fn get(&self, spot: DuelSpot) -> Option<Slot> {
        self.spots.iter().find(|(s, _)| *s == spot).map(|(_, slot)| *slot)
    }

    /// `zone(z)`: an Extra Monster Zone whoever controls the monster in it.
    #[must_use]
    pub fn zone(&self, z: Zone) -> Option<Slot> {
        self.get(DuelSpot::Zone(if z.kind == ZoneKind::Emz { Zone { seat: 0, ..z } } else { z }))
    }

    /// `pile(seat, kind)`: the hand's band for a hand.
    #[must_use]
    pub fn pile(&self, seat: i32, kind: PileKind) -> Option<Slot> {
        self.get(if kind == PileKind::Hand { DuelSpot::Hand(seat) } else { DuelSpot::Pile(seat, kind) })
    }

    /// `score[seat]`.
    #[must_use]
    pub fn score_of(&self, seat: i32) -> Option<Slot> {
        usize::try_from(seat).ok().and_then(|i| self.score.get(i).copied().flatten())
    }

    /// `cardFor(seat)`: the size a seat's cards are drawn at.
    #[must_use]
    pub fn card_for(&self, seat: i32) -> f32 {
        if self.two_sided && seat != self.bottom { self.card * self.far_scale } else { self.card }
    }

    /// `spotAt(x, y)`: the spot under a point, itself first and then the half lane round it, so no drop falls between.
    #[must_use]
    pub fn spot_at(&self, x: f32, y: f32) -> Option<DuelSpot> {
        let half = self.gap / 2.0;
        self.spots
            .iter()
            .find(|(_, slot)| slot.contains(x, y))
            .or_else(|| self.spots.iter().find(|(_, slot)| slot.inflated(half).contains(x, y)))
            .map(|(spot, _)| *spot)
    }

    /// `logPlace`: where the log is read.
    #[must_use]
    pub fn log_place(&self) -> LogPlace {
        if self.drawers {
            LogPlace::Drawer
        } else if self.log_in_inspector {
            LogPlace::Tab
        } else {
            LogPlace::Rail
        }
    }

    /// `overTable(wide, edge)`: something `wide` stood over the middle of the table, by its left edge and its width: between the
    /// rails, whose words would else be drawn through its own, and narrower where the room between them is.
    #[must_use]
    pub fn over_table(&self, wide: f32, edge: f32) -> (f32, f32) {
        let from = self.inspector.as_ref().map_or(0.0, Slot::right) + edge;
        let to = self.log.as_ref().map_or(self.width, |log| log.left) - edge;
        let wide = wide.min(to - from);
        let middle = self.get(DuelSpot::Chain).map_or(f32::midpoint(from, to), |chain| chain.center_x());
        ((middle - wide / 2.0).max(from).min(to - wide), wide)
    }

    /// `near`: the seat at the bottom, full size.
    #[must_use]
    pub fn near(&self) -> i32 {
        self.bottom
    }

    /// `far`: the seat across from it.
    #[must_use]
    pub fn far(&self) -> i32 {
        1_i32.wrapping_sub(self.bottom)
    }

    /// `dropWords(spot, wide, high, held, x, y)`: where the words of what letting go will do stand, for a card held over a spot
    /// (B1076): over the spot, and whole between the rails; where the card held (none where it gets out of the way) or the
    /// hand under the pointer would cover them, the nearest place that is clear of both.
    #[must_use]
    pub fn drop_words(&self, spot: &Slot, (wide, high): (f32, f32), held: Option<Slot>, (x, y): (f32, f32)) -> Slot {
        let from = self.inspector.map_or(0.0, |s| s.right());
        let room =
            Slot { left: from, top: 0.0, width: self.log.map_or(self.width, |s| s.left) - from, height: self.height };
        let want = Slot {
            left: spot.left.min(room.right() - wide).max(room.left),
            top: (spot.top - DROP_WORDS).min(self.height - high).max(0.0),
            width: wide,
            height: high,
        };
        let Some(held) = held else { return want };
        let hand = Slot { left: x - FINGER, top: y - FINGER, width: FINGER * 2.0, height: self.height - y + FINGER };
        clear_of::place_by(want, &[held, hand], room, 4.0, 8.0)
    }

    /// `phasesCompact`: the column is too short for every phase, and shows the one now, Next phase and End turn.
    #[must_use]
    pub fn phases_compact(&self) -> bool {
        self.phases.height < PHASES_FULL
    }

    /// `phaseBoxes()`: the controls of the phase column, top to bottom. Compact, the column takes the turn's slot too.
    #[must_use]
    pub fn phase_boxes(&self) -> Vec<PhaseBox> {
        let (x, width, sp) = (self.phases.left, self.phases.width, PHASE_SPACING);
        let slot = |top: f32, height: f32| Slot { left: x, top, width, height };
        if !self.phases_compact() {
            let unit = (self.phases.height - 6.0 * sp) / 7.2;
            let mut y = self.phases.top;
            let mut out = Vec::with_capacity(7);
            for phase in DuelPhase::ENTRIES.iter().copied() {
                out.push(PhaseBox { kind: PhaseKind::Phase, slot: slot(y, unit), phase: Some(phase) });
                y += unit + sp;
            }
            out.push(PhaseBox { kind: PhaseKind::End, slot: slot(y, self.phases.bottom() - y), phase: None });
            return out;
        }
        let top = self.turn.top;
        let h = self.phases.bottom() - top;
        let each = if h >= 3.0 * PHASE_MIN + 2.0 * sp { PHASE_MIN } else { (h - 2.0 * sp) / 3.0 };
        let next = h - each - each - 2.0 * sp;
        vec![
            PhaseBox { kind: PhaseKind::Now, slot: slot(top, each), phase: None },
            PhaseBox { kind: PhaseKind::Next, slot: slot(top + each + sp, next), phase: None },
            PhaseBox { kind: PhaseKind::End, slot: slot(top + each + sp + next + sp, each), phase: None },
        ]
    }
}

/// `gapFor(card)`.
#[must_use]
pub fn gap_for(card: f32) -> f32 {
    coerce(card * 0.10, 4.0, 14.0)
}

/// `scoreFor(card)`: the score column's width, room for "8000" and a name.
#[must_use]
pub fn score_for(card: f32) -> f32 {
    coerce(card * 0.55, 52.0, 76.0)
}

/// `scoreHeightFor(card)`: a seat's name over its life points.
#[must_use]
pub fn score_height_for(card: f32) -> f32 {
    coerce(card * CARD_RATIO * 0.38, 54.0, 72.0)
}

/// `turnHeightFor(card)`.
#[must_use]
pub fn turn_height_for(card: f32) -> f32 {
    coerce(card * CARD_RATIO * 0.12, 18.0, 24.0)
}

/// `capFor(form)`.
#[must_use]
pub fn cap_for(form: FormFactor) -> f32 {
    match form {
        FormFactor::Desk => CAP_DESK,
        FormFactor::Tablet => CAP_TABLET,
        FormFactor::Phone => CAP_PHONE,
    }
}

/// `largest(cap, fits)`: the largest card up to `cap` that fits.
fn largest(cap: f32, fits: impl Fn(f32) -> bool) -> f32 {
    if fits(cap) {
        return cap;
    }
    let (mut lo, mut hi) = (8.0, cap);
    if !fits(lo) {
        return lo;
    }
    for _ in 0..40 {
        let mid = f32::midpoint(lo, hi);
        if fits(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

/// What is asked of a window.
#[derive(Debug, Clone, Copy, PartialEq)]
#[allow(missing_docs)]
pub struct Asked {
    pub width: f32,
    pub height: f32,
    pub two_sided: bool,
    pub form: FormFactor,
    pub bottom: i32,
    pub want_rails: bool,
    /// Whether a window lying down has the inspector's column at the cost of smaller cards.
    pub column: bool,
    /// The share of the near hand's card past the window's edge: [`HAND_CUT`], as Kotlin has it always, or none, and then the cards
    /// are solved for a whole hand, and what height is left over makes it larger. Across from another hand that is drawn it is as
    /// whole as the height left over allows.
    pub cut: f32,
}

impl Asked {
    fn margin(&self) -> f32 {
        if self.form == FormFactor::Phone { 8.0 } else { 12.0 }
    }

    /// The height a card of `c` asks for, with a far side at `scale`, with or without its hand. No margin where a hand runs
    /// off the window's edge.
    fn tall(&self, c: f32, scale: f32, far_hand: bool) -> f32 {
        let g = gap_for(c);
        let ch = c * CARD_RATIO;
        let mut t = (if self.two_sided && far_hand { 0.0 } else { self.margin() }) + ch + g + (2.0 * ch + g);
        if self.two_sided {
            t += g + ch + g + scale * (2.0 * ch + g);
            if far_hand {
                t += g + (1.0 - HAND_CUT) * HAND_SCALE * ch * scale;
            }
        } else {
            t += g + ch;
        }
        // What shows of a hand cut by a fifth is a card's height, counted above.
        if self.cut_of(far_hand) < HAND_CUT { t + ((1.0 - self.cut) * self.hand_scale() - 1.0) * ch } else { t }
    }

    /// A whole hand's card against the field's, before any height left over makes it larger.
    fn hand_scale(&self) -> f32 {
        if self.cut < HAND_CUT && !self.two_sided && self.width > self.height { HAND_MOST } else { HAND_SCALE }
    }

    /// The share of the near hand's card past the window's edge.
    fn cut_of(&self, far_hand: bool) -> f32 {
        if far_hand { HAND_CUT } else { self.cut }
    }

    /// The largest card the height allows, the far side's scale, and whether its hand is drawn.
    fn by_height(&self) -> (f32, f32, bool) {
        let at =
            |scale: f32, far_hand: bool| largest(cap_for(self.form), |c| self.tall(c, scale, far_hand) <= self.height);
        // On a phone lying down the other hand is its count, however tall the page: drawn, it takes the foot off the near one and a
        // part of every card. Not Kotlin's.
        if self.two_sided && self.form == FormFactor::Phone && self.width > self.height && self.cut < HAND_CUT {
            return (at(FAR_SHRUNK, false), FAR_SHRUNK, false);
        }
        let c = at(1.0, self.two_sided);
        if !self.two_sided || c >= MIN_CARD {
            return (c, 1.0, self.two_sided);
        }
        let shrunk = at(FAR_SHRUNK, true);
        if shrunk >= MIN_CARD {
            return (shrunk, FAR_SHRUNK, true);
        }
        (at(FAR_SHRUNK, false), FAR_SHRUNK, false)
    }
}

/// The width of the grid and the score column beside it.
fn grid(card: f32) -> f32 {
    7.0 * card + 6.0 * gap_for(card) + gap_for(card) + score_for(card)
}

/// The rails a window has room for.
struct Rails {
    inspector: f32,
    log: f32,
    log_in_inspector: bool,
    drawers: bool,
}

/// Both rails, the inspector alone with the log a tab of it, or drawers. A `column` is made where neither fits.
fn rails(c: f32, room: f32, margin: f32, wanted: bool, column: bool) -> Rails {
    let mut out = Rails { inspector: 0.0, log: 0.0, log_in_inspector: false, drawers: !wanted };
    if !wanted {
        return out;
    }
    if grid(c) + INSPECTOR_MIN + LOG_MIN + margin * 2.0 <= room {
        let mut spare = room - grid(c) - INSPECTOR_MIN - LOG_MIN - margin * 2.0;
        out.inspector = INSPECTOR_MIN + min(spare, INSPECTOR_MAX - INSPECTOR_MIN);
        spare -= out.inspector - INSPECTOR_MIN;
        out.log = LOG_MIN + min(spare, LOG_MAX - LOG_MIN);
    } else if grid(c) + INSPECTOR_MIN + margin <= room {
        out.inspector = INSPECTOR_MIN + min(room - grid(c) - INSPECTOR_MIN - margin, INSPECTOR_MAX - INSPECTOR_MIN);
        out.log_in_inspector = true;
    } else if column {
        // What the smallest cards leave of it, on the smallest phones.
        out.inspector = (room - margin - grid(MIN_CARD)).clamp(COLUMN_MIN, INSPECTOR_MIN);
        out.log_in_inspector = true;
    } else {
        out.drawers = true;
    }
    out
}

/// The columns of the grid, for a card of a size.
struct Columns {
    left: f32,
    card: f32,
    height: f32,
    gap: f32,
    far_scale: f32,
}

impl Columns {
    fn at(&self, i: i32) -> f32 {
        self.left + float(i) * (self.card + self.gap)
    }

    fn near(&self, column: i32, top: f32) -> Slot {
        Slot { left: self.at(column), top, width: self.card, height: self.height }
    }

    /// A far cell: the column mirrored, scaled about its centre.
    fn far(&self, column: i32, top: f32) -> Slot {
        let w = self.card * self.far_scale;
        let cx = self.at(6 - column) + self.card / 2.0;
        Slot { left: cx - w / 2.0, top, width: w, height: w * CARD_RATIO }
    }
}

/// A row of five zones and what stands at its ends, each at its column.
fn row(
    spots: &mut Vec<(DuelSpot, Slot)>,
    seat: i32,
    kind: ZoneKind,
    ends: (DuelSpot, DuelSpot),
    slot: impl Fn(i32) -> Slot,
) {
    spots.push((ends.0, slot(0)));
    for i in 0..5 {
        spots.push((DuelSpot::Zone(Zone { seat, kind, index: i }), slot(1 + i)));
    }
    spots.push((ends.1, slot(6)));
}

fn field_zone(seat: i32) -> DuelSpot {
    DuelSpot::Zone(Zone { seat, kind: ZoneKind::Field, index: 0 })
}

/// `DuelLayouter.solve(…)`.
#[must_use]
#[allow(clippy::similar_names, clippy::many_single_char_names, clippy::too_many_lines)] // One table laid from top to foot.
pub fn solve(asked: &Asked) -> DuelLayout {
    let Asked { width, height, two_sided, bottom, .. } = *asked;
    let margin = asked.margin();
    let (mut c, far_scale, far_hand) = asked.by_height();

    let room = width - margin * 2.0;
    let rails = rails(c, room, margin, asked.want_rails, asked.column && width > height);
    // Too narrow for the grid even with no rails: the width decides the card.
    let table_room = room
        - rails.inspector
        - rails.log
        - (if rails.inspector > 0.0 { margin } else { 0.0 })
        - (if rails.log > 0.0 { margin } else { 0.0 });
    if grid(c) > table_room {
        c = largest(c, |c| grid(c) <= table_room);
    }

    let g = gap_for(c);
    let ch = c * CARD_RATIO;
    let ph = score_for(c);
    let grid_w = 7.0 * c + 6.0 * g;
    let block_w = grid_w + g + ph;
    let table_left = margin + (if rails.inspector > 0.0 { rails.inspector + margin } else { 0.0 });
    let grid_left = table_left + (table_room - block_w) / 2.0;
    let columns = Columns { left: grid_left, card: c, height: ch, gap: g, far_scale };

    // What height is left over: with a hand at each edge it goes either side of the field; with the near hand alone it
    // goes above the table, which stands on the bottom edge.
    let left_over = at_least(height - asked.tall(c, far_scale, far_hand), 0.0);
    let mut cut = asked.cut_of(far_hand);
    let scale = if cut < HAND_CUT { asked.hand_scale() } else { HAND_SCALE };
    let larger = if cut < HAND_CUT { min(left_over / ch, HAND_MOST - scale) } else { 0.0 };
    let mut slack = left_over - larger * ch;
    if far_hand && asked.cut < HAND_CUT {
        // Across from another hand no card is made smaller for it, but what height is over goes to the near hand first.
        let shown = min(slack / (HAND_SCALE * ch), HAND_CUT - asked.cut);
        cut -= shown;
        slack -= shown * HAND_SCALE * ch;
    }
    let mut y = if two_sided && far_hand { 0.0 } else { margin + slack };
    let mut spots = Vec::with_capacity(32);
    let (near, far) = (bottom, 1_i32.wrapping_sub(bottom));
    let field_top;
    if two_sided {
        let fch = c * far_scale * CARD_RATIO;
        let fg = g * far_scale;
        if far_hand {
            // Their hand turned round: bigger cards on the window's top edge, a fifth of each above it.
            let hand_w = grid_w * far_scale;
            let fhh = HAND_SCALE * ch * far_scale;
            let left = grid_left + (grid_w - hand_w) / 2.0;
            spots.push((DuelSpot::Hand(far), Slot { left, top: -fhh * HAND_CUT, width: hand_w, height: fhh }));
            y = fhh * (1.0 - HAND_CUT) + g + slack / 2.0;
        }
        field_top = y;
        let ends = (DuelSpot::Pile(far, PileKind::Extra), DuelSpot::Pile(far, PileKind::Deck));
        row(&mut spots, far, ZoneKind::Spell, ends, |i| columns.far(i, y));
        y += fch + fg;
        let ends = (field_zone(far), DuelSpot::Pile(far, PileKind::Gy));
        row(&mut spots, far, ZoneKind::Monster, ends, |i| columns.far(i, y));
        y += fch + g;
        let s = columns.near(0, y);
        let w = c * far_scale;
        let banished = Slot {
            left: s.center_x() - w / 2.0,
            top: s.top + (ch - w * CARD_RATIO) / 2.0,
            width: w,
            height: w * CARD_RATIO,
        };
        spots.push((DuelSpot::Pile(far, PileKind::Banished), banished));
    } else {
        field_top = y;
    }
    let emz = |index: i32| DuelSpot::Zone(Zone { seat: 0, kind: ZoneKind::Emz, index });
    let emz_left = i32::from(bottom != 0);
    spots.push((emz(emz_left), columns.near(2, y)));
    spots.push((emz(1 - emz_left), columns.near(4, y)));
    spots.push((DuelSpot::Chain, columns.near(3, y)));
    spots.push((DuelSpot::Pile(near, PileKind::Banished), columns.near(6, y)));
    y += ch + g;
    let ends = (field_zone(near), DuelSpot::Pile(near, PileKind::Gy));
    row(&mut spots, near, ZoneKind::Monster, ends, |i| columns.near(i, y));
    y += ch + g;
    let ends = (DuelSpot::Pile(near, PileKind::Extra), DuelSpot::Pile(near, PileKind::Deck));
    row(&mut spots, near, ZoneKind::Spell, ends, |i| columns.near(i, y));
    y += ch;
    let field_bottom = y;
    // The near hand: bigger cards at the window's bottom edge, a fifth of each below it. What shows is a card's height, the
    // band the height was solved with.
    let hc = c * (scale + larger);
    let hch = hc * CARD_RATIO;
    let hand_top = max(field_bottom + g, height - hch * (1.0 - cut));
    // Larger, it leaves the end under the Extra Deck to the die and the coin, which lie there where the field stands against
    // the window's edge or the card's column (`dice::stage`'s `home_for`).
    let edge = if rails.inspector > 0.0 { margin + rails.inspector } else { 0.0 };
    let aside = if scale + larger > HAND_SCALE && grid_left - edge < c * DICE_ASIDE { c * DICE_ASIDE } else { 0.0 };
    let band = Slot { left: grid_left + aside, top: hand_top, width: grid_w - aside, height: hch };
    spots.push((DuelSpot::Hand(near), band));

    // The score column: their score at the top, the turn, the phases, your score at the bottom.
    let col_left = grid_left + grid_w + g;
    let sh = score_height_for(c);
    let th = turn_height_for(c);
    let mut top = field_top;
    let mut score = [None, None];
    let mut put = |seat: i32, top: f32| {
        if let Some(at) = usize::try_from(seat).ok().and_then(|i| score.get_mut(i)) {
            *at = Some(Slot { left: col_left, top, width: ph, height: sh });
        }
    };
    if two_sided {
        put(far, top);
        top += sh + g;
    }
    let turn = Slot { left: col_left, top, width: ph, height: th };
    top += th + g / 2.0;
    put(near, field_bottom - sh);
    let phases = Slot { left: col_left, top, width: ph, height: at_least(field_bottom - sh - g - top, 0.0) };
    let rail = |left: f32, w: f32| Slot { left, top: margin, width: w, height: height - margin * 2.0 };
    DuelLayout {
        width,
        height,
        card: c,
        card_height: ch,
        gap: g,
        far_scale,
        spots,
        score,
        turn,
        phases,
        field: Slot { left: grid_left, top: field_top, width: grid_w, height: field_bottom - field_top },
        inspector: (rails.inspector > 0.0).then(|| rail(margin, rails.inspector)),
        log: (rails.log > 0.0).then(|| rail(width - margin - rails.log, rails.log)),
        log_in_inspector: rails.log_in_inspector,
        drawers: rails.drawers,
        far_hand_folded: two_sided && !far_hand,
        bottom,
        two_sided,
        fits: c >= MIN_CARD,
        hand_card: hc,
        far_hand_card: HAND_SCALE * c * far_scale,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solved(width: f32, height: f32, form: FormFactor) -> DuelLayout {
        solve(&Asked {
            width,
            height,
            two_sided: true,
            form,
            bottom: 0,
            want_rails: true,
            column: false,
            cut: HAND_CUT,
        })
    }

    /// B338: the opening roll's panel lay over the card's words on a phone lying down.
    #[test]
    fn what_stands_over_the_table_stands_between_the_rails() {
        let phone = FormFactor::Phone;
        for (w, h, form) in
            [(914.0, 340.0, phone), (800.0, 312.0, phone), (412.0, 800.0, phone), (1366.0, 720.0, FormFactor::Desk)]
        {
            let l = solved(w, h, form);
            let (left, wide) = l.over_table(300.0, 4.0);
            assert!(left >= l.inspector.as_ref().map_or(0.0, Slot::right), "{w} by {h}: {left}");
            assert!(left + wide <= l.log.as_ref().map_or(l.width, |log| log.left), "{w} by {h}: {left}, {wide}");
            assert!((wide - 300.0).abs() < 0.01, "{w} by {h} has room for it");
        }
        // Where there is less room than it wants, it takes what there is.
        assert!((solved(300.0, 700.0, phone).over_table(300.0, 4.0).1 - 292.0).abs() < 0.01);
    }

    /// B998: a phone lying down with one player's larger cards had no column for a question, and its sheet lay over the table.
    #[test]
    fn a_column_asked_for_is_made_on_the_smallest_phone_lying_down() {
        let form = FormFactor::Phone;
        for (width, height, two_sided) in [(584.0, 360.0, false), (584.0, 360.0, true), (740.0, 360.0, false)] {
            let asked =
                Asked { width, height, two_sided, form, bottom: 0, want_rails: true, column: true, cut: HAND_CUT };
            let l = solve(&asked);
            let room = l.inspector.as_ref().expect("a column");
            assert!(room.width >= COLUMN_MIN && room.right() <= l.field.left, "{width}: {room:?}");
            assert!(l.card >= MIN_CARD && l.field.right() <= width, "{width}: {}", l.card);
        }
        // Upright it would leave no table.
        let upright = Asked {
            width: 360.0,
            height: 640.0,
            two_sided: false,
            form,
            bottom: 0,
            want_rails: true,
            column: true,
            cut: HAND_CUT,
        };
        assert!(solve(&upright).inspector.is_none());
    }

    /// B883: on a phone lying down the log is beside the table or a tab, and there is no drawer for a button to open.
    #[test]
    fn the_log_is_where_the_layout_puts_it() {
        let phone = FormFactor::Phone;
        assert_eq!(solved(800.0, 312.0, phone).log_place(), LogPlace::Tab);
        assert_eq!(solved(914.0, 340.0, phone).log_place(), LogPlace::Rail);
        assert_eq!(solved(412.0, 800.0, phone).log_place(), LogPlace::Drawer);
        assert_eq!(solved(1920.0, 984.0, FormFactor::Desk).log_place(), LogPlace::Rail);
    }
}
