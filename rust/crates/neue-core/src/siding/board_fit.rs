//! `core/siding/BoardFit.kt` and `SidingLayout.kt`: how the deck to side from is laid out, and how large its cards are so
//! that all of it is on screen at once: the Main Deck, the Extra Deck under it, the Side Deck beside them.
//!
//! Parity lane: `siding-board`.

use crate::deck::deck_groups::DeckGroups;
use crate::layout::group_bands::{self, BandInput, GroupArrangement};
use crate::layout::group_pieces::{self, PieceLayout};
use crate::layout::group_rows::{self, RowInput};
use crate::layout::{Thrown, float, max, min};
use crate::model::card::CardId;

/// `BoardFit.MAIN_COLUMNS`: a plain Main Deck's row.
pub const MAIN_COLUMNS: i32 = 10;

/// `BoardFit.Fit`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fit {
    /// A card's width.
    pub card: f32,
    /// The Main Deck's rows.
    pub main_rows: i32,
    /// The Extra Deck's, when it is shown.
    pub extra_rows: i32,
    /// The Side Deck's columns, one at least for its label.
    pub side_columns: i32,
}

impl Fit {
    /// `rows`.
    #[must_use]
    pub fn rows(&self) -> i32 {
        self.main_rows + self.extra_rows
    }
}

/// What a board is fitted from: its room, its sections, and what stands between them, in one unit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Board {
    /// The room across and down.
    pub room: (f32, f32),
    /// The Main Deck's columns.
    pub columns: i32,
    /// Its rows.
    pub main_rows: i32,
    /// The Extra Deck's cards, 0 when it is not shown.
    pub extra: i32,
    /// The Side Deck's cards.
    pub side: i32,
    /// Between two cards.
    pub gap: f32,
    /// Between the Main and Side Decks, and over the Extra Deck.
    pub section_gap: f32,
    /// A section's heading with its space below.
    pub header: f32,
    /// A card's width over its height.
    pub ratio: f32,
    /// The widest a card may be.
    pub max_card: f32,
    /// The gaps between pieces across and down, and how wide one is.
    pub span: (i32, i32),
    /// How wide a gap between two pieces is.
    pub piece_gap: f32,
    /// The room over the Main Deck for its groups' names.
    pub tab: f32,
}

/// `BoardFit.rowsOf`.
#[must_use]
pub fn rows_of(count: i32, per_row: i32) -> i32 {
    if count <= 0 { 0 } else { count.checked_add(per_row - 1).map_or(count / per_row, |n| n / per_row) }
}

/// `BoardFit.fit`, for a Main Deck of so many `columns` and rows.
#[must_use]
pub fn fit(b: &Board) -> Fit {
    let across = b.columns.max(1);
    let main_rows = b.main_rows.max(1);
    let extra_rows = rows_of(b.extra, across);
    let rows = main_rows + extra_rows;
    let side_columns = rows_of(b.side, rows).max(1);
    let all = across + side_columns;
    let by_width = (b.room.0 - b.gap * float(all - 2) - b.section_gap - float(b.span.0) * b.piece_gap) / float(all);
    let (heads, over) = if extra_rows > 0 { (2, b.section_gap) } else { (1, 0.0) };
    let headers = b.header * float(heads) + over + b.tab;
    let by_height =
        (b.room.1 - headers - b.gap * float(rows - 1) - float(b.span.1) * b.piece_gap) / float(rows) * b.ratio;
    Fit { card: max(0.0, min(min(by_width, by_height), b.max_card)), main_rows, extra_rows, side_columns }
}

/// `SidingLayout.keys`: each copy's group, one that is gone being none.
#[must_use]
pub fn keys(ids: &[CardId], groups: &DeckGroups) -> Vec<Option<String>> {
    ids.iter().map(|id| groups.group_of(*id).map(String::from)).collect()
}

/// `SidingLayout.plain`: so many copies ten across, one piece with no gaps.
#[must_use]
pub fn plain(count: usize) -> PieceLayout {
    if count == 0 {
        return group_pieces::empty();
    }
    PieceLayout::new(MAIN_COLUMNS, vec![0; count], vec![0; count], vec![0; count])
}

/// `SidingLayout.main`: where each copy of the Main Deck stands: ten across while `arrangement` is none (the groups are
/// off) or no card is in one, else as the builder lays its groups out in `pane`, `gap` between two pieces. A layout that
/// cannot be solved is the plain one.
pub fn main(
    ids: &[CardId],
    groups: &DeckGroups,
    arrangement: Option<GroupArrangement>,
    pane: (f32, f32),
    card_aspect: f32,
    gap: f32,
) -> Result<PieceLayout, Thrown> {
    let keys = keys(ids, groups);
    let Some(arrangement) = arrangement.filter(|_| keys.iter().any(Option::is_some)) else {
        return Ok(plain(ids.len()));
    };
    let order: Vec<String> = groups.ordered().into_iter().map(|g| g.id.clone()).collect();
    let passcodes: Vec<i32> = ids.iter().map(|id| id.0).collect();
    let set_order: Vec<i32> = groups.fitted.iter().map(|id| id.0).collect();
    let bands = match arrangement {
        GroupArrangement::AsIs => return Ok(group_pieces::of(&keys, MAIN_COLUMNS)),
        GroupArrangement::Fitted => {
            let input = BandInput {
                card_aspect,
                gap_x: gap,
                gap_y: gap,
                set_order: &set_order,
                ..BandInput::new(&passcodes, &keys, &order, pane)
            };
            group_bands::layout(&input, None)
        }
        GroupArrangement::Separate => {
            let rows = RowInput {
                card_aspect,
                gap_y: gap,
                set_order: &set_order,
                ..RowInput::new(&passcodes, &keys, &order, pane)
            };
            group_rows::layout(&rows)?
        }
    };
    Ok(bands.map_or_else(|| plain(ids.len()), |bands| bands.pieces()))
}
