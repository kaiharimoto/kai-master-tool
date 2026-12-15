//! Where a deck section's name and count are written, ported from `core/layout/DeckLabels.kt`: the deck is fitted both
//! ways, the labels in a gutter beside the grids or in a row over each section, and whichever draws the larger card
//! wins; on a tie the gutter.
//!
//! Parity lane: `deck-fit`.

use crate::layout::deck_fit::{self, DeckFit, SectionFitRequest};

/// `LabelPlace`: beside the cards, or over them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabelPlace {
    /// In a gutter to the left of the grid: free when the deck is limited by its height.
    Gutter,
    /// In a thin row over the grid: free when the deck is limited by its width.
    Rows,
}

impl LabelPlace {
    /// `name`: the value's Kotlin name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            LabelPlace::Gutter => "GUTTER",
            LabelPlace::Rows => "ROWS",
        }
    }
}

/// `LabeledFit`: a fitted deck, and where its section labels went to get it.
#[derive(Debug, Clone, PartialEq)]
pub struct LabeledFit {
    /// Where the labels are.
    pub place: LabelPlace,
    /// The deck fitted round them.
    pub fit: DeckFit,
}

/// The requests with a `row_height` row over each section that carries a label of its own.
fn with_rows(requests: &[SectionFitRequest], labelled: &[bool], row_height: f32) -> Vec<SectionFitRequest> {
    requests
        .iter()
        .enumerate()
        .map(|(i, r)| {
            if labelled.get(i).copied().unwrap_or(false) {
                SectionFitRequest { chrome_height: r.chrome_height + row_height, ..*r }
            } else {
                *r
            }
        })
        .collect()
}

/// `DeckLabels.place`: the deck fitted with its labels in a `gutter` each side and with them in a `row_height` row over
/// each `labelled` section, whichever leaves the main deck the larger card.
#[must_use]
pub fn place(
    available: (f32, f32),
    aspect_ratio: f32,
    gutter: f32,
    row_height: f32,
    requests: &[SectionFitRequest],
    labelled: &[bool],
) -> LabeledFit {
    let (available_width, available_height) = available;
    let narrowed = available_width - gutter * 2.0;
    let beside =
        deck_fit::plan(requests, if narrowed < 1.0 { 1.0 } else { narrowed }, available_height, aspect_ratio, 0.0);
    let over = deck_fit::plan(
        &with_rows(requests, labelled, row_height),
        available_width,
        available_height,
        aspect_ratio,
        0.0,
    );
    let a = beside.sections.first().map_or(0.0, |s| s.card_width);
    let b = over.sections.first().map_or(0.0, |s| s.card_width);
    if a >= b - 0.01 {
        LabeledFit { place: LabelPlace::Gutter, fit: beside }
    } else {
        LabeledFit { place: LabelPlace::Rows, fit: over }
    }
}

/// `DeckLabels.stack`: a phone's deck, fitted width first by [`deck_fit::stack`], every labelled section carrying its
/// name in a `row_height` row over it.
#[must_use]
pub fn stack(
    available: (f32, f32),
    aspect_ratio: f32,
    row_height: f32,
    requests: &[SectionFitRequest],
    labelled: &[bool],
) -> LabeledFit {
    LabeledFit {
        place: LabelPlace::Rows,
        fit: deck_fit::stack(&with_rows(requests, labelled, row_height), available.0, available.1, aspect_ratio, 0.0),
    }
}
