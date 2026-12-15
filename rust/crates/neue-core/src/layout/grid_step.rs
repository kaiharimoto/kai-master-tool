//! Where the arrow keys take a selected card in a grid, ported from `core/layout/GridStep.kt`.
//!
//! Parity lane: `grid`.

/// `StepDirection`: a direction the arrow keys move a selection in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StepDirection {
    /// One card back.
    Left,
    /// One card on.
    Right,
    /// One row up.
    Up,
    /// One row down.
    Down,
}

/// `GridStep.move`: where the selection at `index` goes in a grid of `count` cards in rows of `columns`. Left and right
/// run on through the row ends; up from the top row and down past the bottom stay put (`None`), and down into a short
/// last row lands on its last card. A step past an `Int` wraps, as Kotlin's does.
#[must_use]
pub fn step(index: i32, count: i32, columns: i32, direction: StepDirection) -> Option<i32> {
    if count <= 0 || columns <= 0 || !(0..count).contains(&index) {
        return None;
    }
    match direction {
        StepDirection::Left => Some(index - 1).filter(|it| *it >= 0),
        StepDirection::Right => Some(index + 1).filter(|it| *it < count),
        StepDirection::Up => Some(index - columns).filter(|it| *it >= 0),
        StepDirection::Down => {
            let below = index.wrapping_add(columns);
            if below < count {
                Some(below)
            } else if index / columns < (count - 1) / columns {
                // A short last row: the nearest card in it, if there is a row below at all.
                Some(count - 1)
            } else {
                None
            }
        }
    }
}
