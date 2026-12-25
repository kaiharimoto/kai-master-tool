//! Separate, each group on rows of its own, ported from `core/layout/GroupRows.kt`: every group starts a row and fills
//! rows as it reads, its copy sets in the Fitted order, wrapping where the row ends, with a gap under it. Handed on as
//! a [`BandLayout`], each group a band of one block, flush left.
//!
//! Parity lane: `group-bands`.

use std::collections::{HashMap, VecDeque};
use std::ops::RangeInclusive;

use crate::layout::group_bands::{BandBlock, BandLayout, groups_of};
use crate::layout::{Thrown, compare, float, min};

const MIN_WIDTH: i32 = 5;
const MAX_WIDTH: i32 = 15;
const PLAIN_WIDTH: i32 = 10;
const OTHER_COLUMNS: f32 = 15.0;

/// `a / b` on Kotlin's `Int`s: toward zero, the least `Int` over -1 itself, and by zero an `ArithmeticException`.
fn div(a: i32, b: i32) -> Result<i32, Thrown> {
    if b == 0 { Err(Thrown::Arithmetic) } else { Ok(a.wrapping_div(b)) }
}

/// `a % b` on Kotlin's `Int`s.
fn rem(a: i32, b: i32) -> Result<i32, Thrown> {
    if b == 0 { Err(Thrown::Arithmetic) } else { Ok(a.wrapping_rem(b)) }
}

/// What [`layout`] lays out: Kotlin's parameters of `GroupRows.layout`, with its defaults ([`RowInput::new`]).
#[derive(Debug, Clone)]
pub struct RowInput<'a> {
    /// Each position's card, by passcode.
    pub ids: &'a [i32],
    /// Each position's group, or `None`.
    pub keys: &'a [Option<String>],
    /// The groups' order.
    pub order: &'a [String],
    /// The room the deck has, width by height.
    pub pane: (f32, f32),
    /// The fifteen-wide rows of other sections below it.
    pub other_rows: i32,
    /// A card's height over its width.
    pub card_aspect: f32,
    /// The room under every group but the last.
    pub gap_y: f32,
    /// The Fitted order of each group's copy sets.
    pub set_order: &'a [i32],
    /// The widths to try; `None` for five to fifteen, as the deck allows.
    pub widths: Option<RangeInclusive<i32>>,
}

impl<'a> RowInput<'a> {
    /// The deck, keys, order and pane, and Kotlin's defaults for the rest.
    #[must_use]
    pub fn new(ids: &'a [i32], keys: &'a [Option<String>], order: &'a [String], pane: (f32, f32)) -> Self {
        RowInput {
            ids,
            keys,
            order,
            pane,
            other_rows: 0,
            card_aspect: 86.0 / 59.0,
            gap_y: 0.0,
            set_order: &[],
            widths: None,
        }
    }
}

/// `GroupRows.layout`: the rows at the width that leaves the biggest card in the pane, the nearer ten on a tie; `None`
/// when there is nothing to lay out. Kotlin divides by every width it is given, so a width of 0 is an
/// `ArithmeticException`.
pub fn layout(input: &RowInput<'_>) -> Result<Option<BandLayout>, Thrown> {
    let ids = input.ids;
    if ids.is_empty() || ids.len() != input.keys.len() {
        return Ok(None);
    }
    let groups = groups_of(ids, input.keys, input.order, input.set_order);
    let n = i32::try_from(ids.len()).unwrap_or(i32::MAX);
    let size = |positions: &Vec<usize>| i32::try_from(positions.len()).unwrap_or(i32::MAX);
    let rows = |w: i32| -> Result<i32, Thrown> {
        groups
            .iter()
            .try_fold(0_i32, |sum, g| Ok(sum.wrapping_add(div(size(&g.positions).wrapping_add(w).wrapping_sub(1), w)?)))
    };
    let (pane, aspect, gap_y) = (input.pane, input.card_aspect, input.gap_y);
    let gaps = float(i32::try_from(groups.len()).unwrap_or(i32::MAX) - 1) * gap_y;
    let card = |w: i32| -> Result<f32, Thrown> {
        let down =
            (pane.1 - gaps) / (float(rows(w)?) * aspect + float(input.other_rows) * aspect * float(w) / OTHER_COLUMNS);
        Ok(min(pane.0 / float(w), down))
    };
    let least = MIN_WIDTH.min(n);
    // No deck is laid out no cards wide (B44).
    let given = input.widths.clone().map(|widths| (*widths.start()).max(1)..=*widths.end());
    let range = given.unwrap_or(least..=MAX_WIDTH.min(n).max(least));
    // `maxWithOrNull`: the first of the largest cards, then the nearest ten; both keys asked anew at each comparison.
    let mut width = None;
    for w in range {
        width = match width {
            None => Some(w),
            Some(kept) => {
                let by_card = compare(card(kept)?, card(w)?);
                let ten = |w: i32| w.wrapping_sub(PLAIN_WIDTH).wrapping_abs().wrapping_neg();
                let by_ten = ten(kept).cmp(&ten(w));
                if by_card.then(by_ten).is_lt() { Some(w) } else { Some(kept) }
            }
        };
    }
    let Some(width) = width else { return Ok(None) };

    let mut row = vec![0; ids.len()];
    let mut col = vec![0; ids.len()];
    let mut block_of = vec![0; ids.len()];
    let mut blocks = Vec::new();
    let mut top = 0_i32;
    for (g, group) in groups.iter().enumerate() {
        // Each cell to its card's next position in the deck, so every copy is a position.
        let mut waiting: HashMap<i32, VecDeque<usize>> = HashMap::new();
        for p in &group.positions {
            waiting.entry(ids[*p]).or_default().push_back(*p);
        }
        let mut k = 0_i32;
        for (card, count) in &group.sets {
            for _ in 0..*count {
                let Some(p) = waiting.get_mut(card).and_then(VecDeque::pop_front) else { continue };
                row[p] = top.wrapping_add(div(k, width)?);
                col[p] = rem(k, width)?;
                block_of[p] = i32::try_from(g).unwrap_or(i32::MAX);
                k += 1;
            }
        }
        let height = div(size(&group.positions).wrapping_add(width).wrapping_sub(1), width)?;
        let g = i32::try_from(g).unwrap_or(i32::MAX);
        blocks.push(BandBlock {
            key: group.key.clone(),
            row: top,
            col: 0,
            width: size(&group.positions).min(width),
            height,
            band: g,
            stack: 0,
            above: 0,
        });
        top = top.wrapping_add(height);
    }
    Ok(Some(BandLayout { columns: width, rows: top, row, col, block: block_of, blocks }))
}
