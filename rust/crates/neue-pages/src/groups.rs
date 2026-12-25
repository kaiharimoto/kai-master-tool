//! The deck's groups as the builder reads them out: the Roles keying of a section (`DeckLenses.roles`), each group's
//! count (`DeckGroups.countIn`) and its chance of opening (`LensOdds.atLeastOne`, through the ported hand odds), the
//! figure the panel writes (`pctBare`), the Main Deck's bands (`mainBands`, `BandCache.layout`), and where a card stands
//! at rest among its pieces (`PiecePlacer`, `Pieces.kt`).
//!
//! The layouts themselves are the ported `neue_core::layout` (`GroupPieces`, `GroupBands`, `GroupRows`), held to Kotlin
//! by their lanes; what is here is the builder's own glue between them, written as Kotlin writes it, and wants lanes of
//! its own once it moves into the core.

use std::collections::BTreeMap;

use neue_core::deck::deck_groups::DeckGroups;
use neue_core::hand::{self, HandConstraint, HandQuery};
use neue_core::layout::group_bands::{self, BandInput, BandLayout, BandMemory, BandSolves};
use neue_core::layout::group_pieces::PieceLayout;
use neue_core::layout::group_rows::{self, RowInput};
use neue_core::model::card::CardId;

/// `LensOdds.DEFAULT_HAND`: a hand going first; going second is one more.
pub const DEFAULT_HAND: i32 = 5;

/// One group as the Roles lens keys it (`LensKey`): its id, its name and its colour's index.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Key {
    /// The group's id.
    pub id: String,
    /// Its name.
    pub label: String,
    /// Its colour's index in the palette in use.
    pub color: i32,
}

/// A section keyed by the Roles lens (`LensKeying`): every group, in order, and each position's group or none.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Keying {
    /// The groups, in their order (`DeckGroups.ordered`), each a key even when it holds nothing here.
    pub keys: Vec<Key>,
    /// Each position's group, or `None`.
    pub of_cell: Vec<Option<String>>,
}

impl Keying {
    /// No key at all: the plain deck (`LensKeying.none`).
    pub fn none(size: usize) -> Self {
        Keying { keys: Vec::new(), of_cell: vec![None; size] }
    }

    /// `keyOrder`: the keys' ids, in order.
    pub fn order(&self) -> Vec<String> {
        self.keys.iter().map(|k| k.id.clone()).collect()
    }

    /// `countOf`: how many positions are in `id`.
    pub fn count_of(&self, id: &str) -> i32 {
        self.of_cell.iter().filter(|k| k.as_deref() == Some(id)).count() as i32
    }

    /// `keyById`.
    pub fn key(&self, id: &str) -> Option<&Key> {
        self.keys.iter().find(|k| k.id == id)
    }

    /// `isEmpty`: nothing keyed, the plain deck.
    pub fn is_empty(&self) -> bool {
        self.of_cell.iter().all(Option::is_none)
    }
}

/// `DeckGroups.groupOf`: the group `id` was given, unless that group is gone.
pub fn group_of(groups: &DeckGroups, id: CardId) -> Option<String> {
    groups.group_of(id).map(String::from)
}

/// `DeckGroups.countIn`: the positions of `section` given `group`.
pub fn count_in(groups: &DeckGroups, section: &[CardId], group: &str) -> usize {
    section
        .iter()
        .filter(|id| groups.assignments.iter().find(|(card, _)| card == *id).is_some_and(|(_, g)| g == group))
        .count()
}

/// `DeckLenses.key(Lens.ROLES, …)`: the person's own groups over `section`.
pub fn roles(section: &[CardId], groups: &DeckGroups) -> Keying {
    let keys = groups
        .ordered()
        .into_iter()
        .map(|group| Key { id: group.id.clone(), label: group.name.clone(), color: group.color })
        .collect();
    Keying { keys, of_cell: section.iter().map(|id| group_of(groups, *id)).collect() }
}

/// `LensOdds.atLeastOne`: each key's chance of at least one of its cards in a `hand`-card hand from a deck of
/// `deck_size`, in the keys' order; nothing for an empty deck or no keys.
pub fn at_least_one(keying: &Keying, deck_size: i32, hand: i32) -> Vec<(String, f64)> {
    if deck_size <= 0 || keying.keys.is_empty() {
        return Vec::new();
    }
    let sizes: BTreeMap<String, i32> = keying.keys.iter().map(|k| (k.id.clone(), keying.count_of(&k.id))).collect();
    keying
        .keys
        .iter()
        .map(|key| {
            let query =
                HandQuery { constraints: vec![HandConstraint { group_key: key.id.clone(), min: 1, max: hand }] };
            (key.id.clone(), hand::probability(&sizes, deck_size, hand, &query))
        })
        .collect()
}

/// `pctBare`: a whole percentage with no sign, `>99` and `<1` at the ends.
pub fn pct_bare(p: f64) -> String {
    if p.is_nan() {
        "--".to_string()
    } else if p <= 0.0 {
        "0".to_string()
    } else if p >= 1.0 {
        "100".to_string()
    } else if p < 0.01 {
        "<1".to_string()
    } else if p > 0.99 {
        ">99".to_string()
    } else {
        // `roundToInt` on a Double: half up, as `Math.round`.
        format!("{}", (p * 100.0).round() as i64)
    }
}

/// How the Main Deck's bands are asked for (`mainBands`): Separate's rows or Fitted's bands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bands {
    /// `GroupBands`, with `GroupRows` when the Fitted order is set and no bands come out.
    Fitted,
    /// `GroupRows`.
    Separate,
}

/// `step` in `mainBands`: a length to the nearest 40, at least 40, so a resize does not lay the deck out every pixel.
fn step(v: f32) -> f32 {
    // `Float.roundToInt()`: half up.
    let n = (v / 40.0 + 0.5).floor() as i32;
    ((n * 40) as f32).max(40.0)
}

/// What the Main Deck's bands are laid out from, but the deck they are of.
#[derive(Debug, Clone, PartialEq)]
struct BandsOf {
    ids: Vec<i32>,
    keys: Vec<Option<String>>,
    order: Vec<String>,
    set_order: Vec<i32>,
    room: BandRoom,
}

/// The room they have, and how they are asked for: in another one they are laid out afresh.
#[derive(Debug, Clone, PartialEq)]
struct BandRoom {
    pane: (f32, f32),
    others: i32,
    gaps: (f32, f32),
    how: Bands,
    columns: Option<i32>,
}

/// `BandCache`: the bands last laid out, and the shapes an edit holds on to, so that one card more does not reshuffle the deck.
/// Kept for one deck at a time, a window's own.
#[derive(Default)]
pub(crate) struct BandCache {
    deck: Option<String>,
    of: Option<BandsOf>,
    result: Option<BandLayout>,
    memory: Option<BandMemory>,
    room: Option<BandRoom>,
    solves: BandSolves,
}

impl BandCache {
    fn layout(&mut self, deck: Option<&str>, of: BandsOf) -> Option<BandLayout> {
        if self.deck.as_deref() != deck {
            (self.deck, self.memory, self.of) = (deck.map(str::to_string), None, None);
        }
        if self.of.as_ref() == Some(&of) {
            return self.result.clone();
        }
        // The memory is for edits: a new pane is laid out afresh, or the first frame's size would hold for ever.
        if self.room.as_ref() != Some(&of.room) {
            self.memory = None;
        }
        self.room = Some(of.room.clone());
        let BandRoom { pane, others, gaps, how, columns } = of.room;
        let widths = columns.map(|of| of..=of);
        let rows = || {
            let input = RowInput {
                widths: widths.clone(),
                other_rows: others,
                gap_y: gaps.1,
                set_order: &of.set_order,
                ..RowInput::new(&of.ids, &of.keys, &of.order, pane)
            };
            group_rows::layout(&input).ok().flatten()
        };
        self.result = match how {
            Bands::Separate => rows(),
            Bands::Fitted => {
                let input = BandInput {
                    widths: widths.clone(),
                    other_rows: others,
                    gap_x: gaps.0,
                    gap_y: gaps.1,
                    set_order: &of.set_order,
                    memory: self.memory.as_ref(),
                    ..BandInput::new(&of.ids, &of.keys, &of.order, pane)
                };
                group_bands::layout(&input, Some(&mut self.solves))
                    .or_else(|| if columns.is_none() && of.set_order.is_empty() { None } else { rows() })
            }
        };
        if let Some(result) = &self.result {
            self.memory = Some(result.memory());
        }
        self.of = Some(of);
        self.result.clone()
    }
}

/// `mainBands`: the Main Deck's positions `ids` keyed `keying` in bands for a pane `pane` pixels (each side stepped to 40),
/// `others` rows of other sections under it, `gaps` apart across and down, the Fitted order `set_order`, in rows of `columns`
/// where a phone fixes them; `None` when nothing is grouped. `cache` is what was laid out before of the deck called `deck`.
pub(crate) fn main_bands(
    (cache, deck): (&mut BandCache, Option<&str>),
    (ids, set_order): (Vec<i32>, Vec<i32>),
    keying: &Keying,
    pane: (f32, f32),
    others: i32,
    gaps: (f32, f32),
    (how, columns): (Bands, Option<i32>),
) -> Option<BandLayout> {
    if keying.is_empty() {
        return None;
    }
    let room = BandRoom { pane: (step(pane.0), step(pane.1)), others, gaps, how, columns };
    cache.layout(deck, BandsOf { ids, keys: keying.of_cell.clone(), order: keying.order(), set_order, room })
}

/// Where each card of a section stands at rest with the deck in pieces (`PiecePlacer`, zen away): flush inside a piece,
/// a gap between two, the gaps reserved by the fitter shared out, and room over the grid for the name tabs of its top
/// row. Everything in the grid's own pixels, each step in Kotlin's `Float`s in Kotlin's order.
#[derive(Debug, Clone)]
pub struct Placer<'a> {
    /// The grid's width, in cards (`fit.columns`).
    pub columns: i32,
    /// A card's width.
    pub card_width: f32,
    /// A card's height.
    pub card_height: f32,
    /// The gap between two pieces across.
    pub gap: f32,
    /// And down.
    pub gap_y: f32,
    /// The pieces.
    pub pieces: &'a PieceLayout,
    /// How far the pieces are apart: 1 with the groups out, 0 with the deck plain.
    pub crack: f32,
    /// The room over the grid for the name tabs, at full crack.
    pub label_room: f32,
}

impl Placer<'_> {
    fn gx(&self, p: i32) -> f32 {
        self.pieces.shift_x.get(p as usize).copied().unwrap_or(0) as f32 - self.pieces.span_x() as f32 / 2.0
    }

    fn gy(&self, p: i32) -> f32 {
        self.pieces.shift_y.get(p as usize).copied().unwrap_or(0) as f32 - self.pieces.span_y() as f32 / 2.0
    }

    /// `slide`: how far `p` stands from its index's column.
    fn slide(&self, p: i32) -> i32 {
        self.pieces.column.get(p as usize).copied().unwrap_or(p % self.columns) - p % self.columns
    }

    /// `drop`: how far `p` stands from its index's row.
    fn drop(&self, p: i32) -> i32 {
        if self.pieces.row_of.is_none() { 0 } else { self.pieces.row(p) - p / self.columns }
    }

    /// `x(p)` at rest.
    pub fn x(&self, p: i32) -> f32 {
        let reserved = self.pieces.span_x() as f32 * self.gap * self.crack;
        ((p % self.columns) as f32 + self.slide(p) as f32 * self.crack * 1.0) * self.card_width
            + reserved / 2.0
            + self.gx(p) * self.gap * self.crack * 1.0
    }

    /// `y(p)` at rest.
    pub fn y(&self, p: i32) -> f32 {
        let reserved = self.pieces.span_y() as f32 * self.gap_y * self.crack;
        ((p / self.columns) as f32 + self.drop(p) as f32 * self.crack * 1.0) * self.card_height
            + reserved / 2.0
            + self.label_room * self.crack * 1.0
            + self.gy(p) * self.gap_y * self.crack * 1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use neue_core::deck::deck_groups::DeckGroup;

    fn groups() -> DeckGroups {
        let group = |id: &str, order| DeckGroup { id: id.into(), name: id.to_uppercase(), color: order, order };
        DeckGroups {
            groups: vec![group("b", 1), group("a", 0)],
            assignments: vec![(CardId(1), "a".into()), (CardId(2), "b".into()), (CardId(3), "gone".into())],
            fitted: Vec::new(),
        }
    }

    #[test]
    fn the_roles_keying_is_every_group_in_order_and_each_card_s_group() {
        let section = [CardId(1), CardId(2), CardId(3), CardId(1), CardId(4)];
        let keying = roles(&section, &groups());
        assert_eq!(keying.order(), ["a", "b"]);
        let cells: Vec<Option<&str>> = keying.of_cell.iter().map(Option::as_deref).collect();
        assert_eq!(cells, [Some("a"), Some("b"), None, Some("a"), None]);
        assert_eq!((keying.count_of("a"), count_in(&groups(), &section, "gone")), (2, 1));
    }

    #[test]
    fn the_figures_read_as_the_panel_writes_them() {
        assert_eq!(pct_bare(0.9354), "94");
        assert_eq!(pct_bare(0.995), ">99");
        assert_eq!(pct_bare(0.005), "<1");
        assert_eq!(pct_bare(0.0), "0");
        assert_eq!(pct_bare(1.0), "100");
        assert_eq!(pct_bare(f64::NAN), "--");
        assert_eq!(pct_bare(0.245), "25");
    }

    #[test]
    fn sixteen_of_forty_open_in_five_ninety_four_times_in_a_hundred() {
        let section: Vec<CardId> = (0..40).map(|i| CardId(if i < 16 { 1 } else { 9 })).collect();
        let odds = at_least_one(&roles(&section, &groups()), 40, DEFAULT_HAND);
        assert_eq!(odds.len(), 2);
        assert_eq!(pct_bare(odds[0].1), "94");
        assert_eq!(pct_bare(odds[1].1), "0");
    }

    /// A main deck of `a` cards in one group and `b` in another, then as many in none as make forty, laid out by `cache`.
    fn bands(cache: &mut BandCache, deck: &str, a: i32, b: i32) -> Option<BandLayout> {
        let room = BandRoom { pane: (1200.0, 760.0), others: 2, gaps: (8.0, 8.0), how: Bands::Fitted, columns: None };
        let key = |i| if i < a { Some("a".to_string()) } else { (i < a + b).then(|| "b".to_string()) };
        let of = BandsOf {
            ids: (0..40).collect(),
            keys: (0..40).map(key).collect(),
            order: vec!["a".into(), "b".into()],
            set_order: Vec::new(),
            room,
        };
        cache.layout(Some(deck), of)
    }

    #[test]
    fn the_shapes_an_edit_holds_are_never_another_deck_s() {
        let mut held = 0;
        for (a, b) in (4..20).flat_map(|a| [(a, 9), (a, 14)]) {
            let fresh = bands(&mut BandCache::default(), "two", a, b);
            let mut cache = BandCache::default();
            bands(&mut cache, "one", a + 1, b);
            assert_eq!(bands(&mut cache, "two", a, b), fresh, "{a} and {b}");
            let mut cache = BandCache::default();
            bands(&mut cache, "one", a + 1, b);
            held += i32::from(bands(&mut cache, "one", a, b) != fresh);
        }
        assert!(held > 0, "an edit of the same deck holds some of them");
    }

    #[test]
    fn a_pane_is_stepped_to_forty() {
        assert_eq!((step(1119.0), step(1140.0), step(10.0)), (1120.0, 1160.0, 40.0));
    }
}
