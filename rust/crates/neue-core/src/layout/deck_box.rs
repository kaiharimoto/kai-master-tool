//! The deck in its box, ported from `core/layout/DeckBox.kt`: the main deck, then the Extra and Side Decks below it,
//! each fifteen across, a whole gap apart; groups off the plain deck, groups on Fitted's bands of blocks a gap apart
//! with a name line over each band. The card the box promises is the card the builder draws.
//!
//! Parity lane: `deck-fit`.

use crate::layout::deck_fit::{self, DeckFit, SectionFitRequest};
use crate::layout::group_bands::{self, BandInput};
use crate::layout::{at_least, float};

/// `DeckBox.SECTION_GAP`: between two sections.
pub const SECTION_GAP: f32 = 24.0;
/// `DeckBox.BAND_GAP`: between two blocks and two bands with groups on.
pub const BAND_GAP: f32 = 24.0;
/// `DeckBox.NAME_LINE`: the line a band's group names are written on.
pub const NAME_LINE: f32 = 20.0;
/// `DeckBox.MAIN_COLUMNS`.
pub const MAIN_COLUMNS: i32 = 10;
/// `DeckBox.OTHER_COLUMNS`.
pub const OTHER_COLUMNS: i32 = 15;
/// `DeckBox.ASPECT`: a card's width over its height.
pub const ASPECT: f32 = 813.0 / 1185.0;

/// `DeckBox.Cards`: the main deck's card and the Extra and Side Decks' card (zero when neither is shown).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cards {
    /// The main deck's card's width.
    pub main: f32,
    /// The Extra and Side Decks' card's width.
    pub other: f32,
}

fn others(extra: bool, side: bool) -> Vec<SectionFitRequest> {
    let shown = usize::from(extra) + usize::from(side);
    vec![SectionFitRequest::new(OTHER_COLUMNS, OTHER_COLUMNS, OTHER_COLUMNS, 0.0); shown]
}

fn cards(fit: &DeckFit) -> Cards {
    Cards {
        main: fit.sections.first().map_or(0.0, |s| s.card_width),
        other: fit.sections.get(1).map_or(0.0, |s| s.card_width),
    }
}

/// `DeckBox.plain`: groups off, the main deck ten across, sized for forty from the start, the others fifteen across.
#[must_use]
pub fn plain(width: f32, height: f32, main_count: i32, extra: bool, side: bool) -> Cards {
    let mut requests = vec![SectionFitRequest::new(main_count, MAIN_COLUMNS, 40, 0.0)];
    requests.extend(others(extra, side));
    cards(&deck_fit::plan(&requests, width, height, ASPECT, SECTION_GAP))
}

/// `DeckBox.fitted`: groups on, Fitted, the main deck's positions `ids` keyed `keys` in `order` as the bands lay them
/// out for the box; the plain deck when nothing is grouped.
#[must_use]
pub fn fitted(width: f32, height: f32, deck: (&[i32], &[Option<String>], &[String]), extra: bool, side: bool) -> Cards {
    let (ids, keys, order) = deck;
    let shown = i32::from(extra) + i32::from(side);
    // The bands are handed the room their own model has: the box less the gaps between the sections and a name line.
    let room = at_least(height - SECTION_GAP * float(shown) - NAME_LINE, 1.0);
    let input = BandInput {
        other_rows: shown,
        card_aspect: 1.0 / ASPECT,
        gap_x: BAND_GAP,
        gap_y: BAND_GAP,
        ..BandInput::new(ids, keys, order, (width, room))
    };
    let Some(bands) = group_bands::layout(&input, None) else {
        return plain(width, height, i32::try_from(ids.len()).unwrap_or(i32::MAX), extra, side);
    };
    let pieces = bands.pieces();
    let cells = bands.columns.wrapping_mul(bands.rows);
    let mut named_bands: Vec<i32> = Vec::new();
    for block in &bands.blocks {
        if !named_bands.contains(&block.band) {
            named_bands.push(block.band);
        }
    }
    let main = SectionFitRequest {
        extra_width: float(pieces.span_x()) * BAND_GAP,
        // A name line over each band, and the gaps between the bands and between a stack's blocks.
        extra_height: float(pieces.span_y()) * BAND_GAP
            + float(i32::try_from(named_bands.len()).unwrap_or(i32::MAX)) * NAME_LINE,
        ..SectionFitRequest::new(cells, bands.columns, cells, 0.0)
    };
    let mut requests = vec![main];
    requests.extend(others(extra, side));
    cards(&deck_fit::plan(&requests, width, height, ASPECT, SECTION_GAP))
}
