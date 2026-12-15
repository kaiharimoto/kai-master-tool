//! Where a dragged card would be dropped in a grid, ported from `core/layout/GridDropResolver.kt`: the row first, then
//! the gap within it, with hysteresis so a hand that is not quite still does not make the marker flicker.
//!
//! Parity lane: `grid`.

use crate::layout::compare;

/// `ItemBox`: one laid-out grid item, in whatever coordinates the cursor is given in.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ItemBox {
    /// The item's index: a position in the section, which is not always its place in a list of boxes.
    pub index: i32,
    /// Its left edge.
    pub left: f32,
    /// Its top edge.
    pub top: f32,
    /// Its right edge.
    pub right: f32,
    /// Its bottom edge.
    pub bottom: f32,
}

impl ItemBox {
    /// `centerX`: the sum halved in floats, as Kotlin does it. Not `f32::midpoint`, which works in doubles.
    #[must_use]
    #[allow(clippy::manual_midpoint)]
    pub fn center_x(&self) -> f32 {
        (self.left + self.right) / 2.0
    }

    /// `centerY`, as [`ItemBox::center_x`].
    #[must_use]
    #[allow(clippy::manual_midpoint)]
    pub fn center_y(&self) -> f32 {
        (self.top + self.bottom) / 2.0
    }
}

/// `GridDropResolver.insertionIndex`: an insertion index, "before the item at this index", or one past the last.
///
/// `previous` is the last answer; the answer moves one gap from it only once the cursor is `hysteresis` past the
/// boundary.
#[must_use]
pub fn insertion_index(
    items: &[ItemBox],
    cursor: (f32, f32),
    row_tolerance: f32,
    hysteresis: f32,
    previous: Option<i32>,
) -> i32 {
    if items.is_empty() {
        return 0;
    }
    let row = nearest_row(items, cursor.1, row_tolerance);
    let raw = insertion_within_row(&row, cursor.0);
    damp(items, cursor.0, raw, previous, hysteresis)
}

/// `GridDropResolver.anchor`: the card the marker for insertion `index` is drawn by, in the row `cursor_y` is in, and
/// whether it stands on that card's right.
#[must_use]
pub fn anchor(items: &[ItemBox], cursor_y: f32, row_tolerance: f32, index: i32) -> (i32, bool) {
    if items.is_empty() {
        return (0, false);
    }
    let row: Vec<i32> = nearest_row(items, cursor_y, row_tolerance).iter().map(|item| item.index).collect();
    let len = i32::try_from(items.len()).unwrap_or(i32::MAX);
    if row.contains(&index) {
        (index, false)
    } else if row.contains(&index.wrapping_sub(1)) {
        (index.wrapping_sub(1), true)
    } else if index >= len {
        (len - 1, true)
    } else {
        (index, false)
    }
}

/// The items in rows by their centres, and the row whose first item's centre is nearest `cursor_y`.
fn nearest_row(items: &[ItemBox], cursor_y: f32, row_tolerance: f32) -> Vec<ItemBox> {
    let mut sorted = items.to_vec();
    sorted.sort_by(|a, b| compare(a.center_y(), b.center_y()));
    let mut rows: Vec<Vec<ItemBox>> = Vec::new();
    for item in sorted {
        match rows.last_mut() {
            Some(current) if (item.center_y() - current[0].center_y()).abs() <= row_tolerance => current.push(item),
            _ => rows.push(vec![item]),
        }
    }
    // `minBy`: the first of the nearest, distances ordered as floats are compared.
    let mut best = 0;
    for (i, row) in rows.iter().enumerate().skip(1) {
        let here = (cursor_y - row[0].center_y()).abs();
        let there = (cursor_y - rows[best][0].center_y()).abs();
        if compare(there, here).is_gt() {
            best = i;
        }
    }
    rows.swap_remove(best)
}

fn insertion_within_row(row: &[ItemBox], cursor_x: f32) -> i32 {
    let mut ordered = row.to_vec();
    ordered.sort_by(|a, b| compare(a.center_x(), b.center_x()));
    match ordered.iter().find(|it| cursor_x <= it.center_x()) {
        Some(before) => before.index,
        None => ordered.last().map_or(0, |last| last.index.wrapping_add(1)),
    }
}

fn damp(items: &[ItemBox], cursor_x: f32, raw: i32, previous: Option<i32>, hysteresis: f32) -> i32 {
    let Some(previous) = previous else { return raw };
    if previous == raw || hysteresis <= 0.0 {
        return raw;
    }
    // A jump of more than one gap is a deliberate move, not a twitch.
    if raw.wrapping_sub(previous).wrapping_abs() != 1 {
        return raw;
    }
    // The boundary between "before item i" and "before item i+1" is the centre of item i.
    let Some(boundary) = items.iter().find(|it| it.index == raw.min(previous)) else { return raw };
    if raw > previous {
        if cursor_x > boundary.center_x() + hysteresis { raw } else { previous }
    } else if cursor_x < boundary.center_x() - hysteresis {
        raw
    } else {
        previous
    }
}
