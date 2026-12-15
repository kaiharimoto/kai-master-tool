//! How many columns a card grid takes so the whole section is visible at once, ported from `core/layout/GridFit.kt`
//! (`GridFitter`): the fewest columns, and so the largest cards, that still fit.
//!
//! Parity lane: `grid`.

use crate::layout::{double_to_int, float};

/// `GridFit`: how many columns to use, and whether that was enough.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridFit {
    /// The columns.
    pub columns: i32,
    /// Whether the section fits at that many: a pane whose contents fit has nothing to scroll.
    pub fits: bool,
}

/// `GridFitter.stableFit`: [`fit`], sized as though the section already held `baseline_count` cards.
#[must_use]
pub fn stable_fit(
    count: i32,
    baseline_count: i32,
    room: (f32, f32),
    spacing: f32,
    aspect_ratio: f32,
    columns: (i32, i32),
) -> GridFit {
    fit(count.max(baseline_count), room, spacing, aspect_ratio, columns)
}

/// `GridFitter.fit`: the fewest columns between `columns`' least and most at which `count` cards fit `room` (width,
/// height); the most, not fitting, when none does. `aspect_ratio` is a card's width over its height.
#[must_use]
pub fn fit(count: i32, room: (f32, f32), spacing: f32, aspect_ratio: f32, columns: (i32, i32)) -> GridFit {
    let floor = columns.0.max(1);
    let ceiling = columns.1.max(floor);
    let (available_width, available_height) = room;
    if count <= 0 {
        return GridFit { columns: floor, fits: true };
    }
    if available_width <= 0.0 || available_height <= 0.0 || aspect_ratio <= 0.0 {
        return GridFit { columns: floor, fits: false };
    }
    for columns in floor..=ceiling {
        if required_height(count, columns, available_width, spacing, aspect_ratio) <= available_height {
            return GridFit { columns, fits: true };
        }
    }
    GridFit { columns: ceiling, fits: false }
}

/// `GridFitter.requiredHeight`: the height a `columns`-wide grid of `count` cards takes; the largest float where a
/// card would have no width.
#[must_use]
pub fn required_height(count: i32, columns: i32, available_width: f32, spacing: f32, aspect_ratio: f32) -> f32 {
    if count <= 0 || columns <= 0 {
        return 0.0;
    }
    let card_width = (available_width - spacing * float(columns - 1)) / float(columns);
    if card_width <= 0.0 {
        return f32::MAX;
    }
    let rows = double_to_int((f64::from(count) / f64::from(columns)).ceil());
    float(rows) * (card_width / aspect_ratio) + spacing * float(rows - 1)
}
