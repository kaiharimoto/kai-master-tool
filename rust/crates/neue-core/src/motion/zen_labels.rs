//! `core/motion/ZenLabels.kt`: the groups' names in zen, on the pieces it opens: over the cards still in a piece, in whatever
//! gap stands over their edge.
//!
//! Parity lane: `zen-labels`.

use crate::layout::group_pieces::{LabelEdge, PieceLayout};
use crate::layout::min;

/// `edge(layout, keys, key, need, moved)`: where `key`'s name stands, over a top edge of the cards of its pieces that `moved`
/// has not taken away.
#[must_use]
pub fn edge(
    layout: &PieceLayout,
    keys: &[Option<String>],
    key: &str,
    need: f32,
    moved: impl Fn(usize) -> bool,
) -> Option<LabelEdge> {
    let left: Vec<Option<String>> =
        keys.iter().enumerate().map(|(p, k)| if moved(p) { None } else { k.clone() }).collect();
    layout.label_edge(&left, key, need)
}

/// `tab(row, first, gap, between, tab, least)`: how tall the tab over an edge on `row` of its section may be: `tab` where the
/// room allows, less where it does not, and nothing below `least`. Over the first section's top there is the table, over
/// another's the paper `between` two sections, and over any other row the `gap`.
#[must_use]
pub fn tab(row: i32, first: bool, gap: f32, between: f32, tab: f32, least: f32) -> f32 {
    let room = if row > 0 {
        gap
    } else if first {
        tab
    } else {
        between
    };
    let height = min(tab, room);
    if height < least { 0.0 } else { height }
}
