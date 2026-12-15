//! The deck's column sized in one pass, ported from `core/layout/DeckFit.kt` (`DeckFitter`): the row widths fixed, the
//! row counts following from the deck, and the one free variable the width the whole stack is drawn at, solved so the
//! three sections spend the height available.
//!
//! Every grid's height is linear in the width, its slope and offset summed in Kotlin's `Double`s from parts Kotlin
//! works out in `Float`s, and the width narrowed back to a `Float`.
//!
//! Parity lane: `deck-fit`.

use crate::layout::{at_least, coerce, double_to_int, float, float_to_int, min, narrow};

/// `SectionFitRequest`: one section, as it wants to be drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SectionFitRequest {
    /// How many cards it holds.
    pub count: i32,
    /// Its row width.
    pub columns: i32,
    /// The count it is sized for even before it holds that many.
    pub baseline_count: i32,
    /// The room between two cards.
    pub spacing: f32,
    /// Whether it is folded away.
    pub collapsed: bool,
    /// Everything in the pane that is not grid: its header, its padding.
    pub chrome_height: f32,
    /// Width the grid spends on something other than cards and even spacing (the gaps between a deck's pieces).
    pub extra_width: f32,
    /// Height likewise added under the cards.
    pub extra_height: f32,
}

impl SectionFitRequest {
    /// A section of `count` cards in rows of `columns`, sized for `baseline_count`, `spacing` apart; not collapsed, with
    /// no chrome and nothing extra, Kotlin's defaults.
    #[must_use]
    pub fn new(count: i32, columns: i32, baseline_count: i32, spacing: f32) -> Self {
        SectionFitRequest {
            count,
            columns,
            baseline_count,
            spacing,
            collapsed: false,
            chrome_height: 0.0,
            extra_width: 0.0,
            extra_height: 0.0,
        }
    }
}

/// `SectionFit`: a section's grid, in pixels: what to draw and how much room it takes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SectionFit {
    /// Its row width.
    pub columns: i32,
    /// How many rows.
    pub rows: i32,
    /// A card's width.
    pub card_width: f32,
    /// A card's height.
    pub card_height: f32,
    /// The grid's height.
    pub grid_height: f32,
    /// Grid and chrome: the height the whole pane should be given.
    pub pane_height: f32,
}

/// `DeckFit`: the three panes, sized so all of them are on screen at once.
#[derive(Debug, Clone, PartialEq)]
pub struct DeckFit {
    /// The width every section is drawn at.
    pub content_width: f32,
    /// Each section's grid.
    pub sections: Vec<SectionFit>,
    /// The height they take together, chrome and gaps included.
    pub total_height: f32,
    /// False when even [`MIN_WIDTH_FRACTION`] of the width does not get it in.
    pub fits: bool,
}

/// `DeckFitter.MIN_WIDTH_FRACTION`: below this share of the space the cards are unreadable, and it scrolls.
pub const MIN_WIDTH_FRACTION: f32 = 0.3;

/// `DeckFitter.PHONE_CARD_MIN_DP`: the narrowest card a phone's deck draws.
pub const PHONE_CARD_MIN_DP: f32 = 72.0;

const EMPTY_SECTION: SectionFit =
    SectionFit { columns: 1, rows: 0, card_width: 0.0, card_height: 0.0, grid_height: 0.0, pane_height: 0.0 };

/// The rows a section is drawn in: none when collapsed, else its count, or its baseline, in rows of its width.
fn rows_of(request: &SectionFitRequest) -> i32 {
    if request.collapsed {
        0
    } else {
        let columns = request.columns.max(1);
        double_to_int((f64::from(request.count.max(request.baseline_count)) / f64::from(columns)).ceil())
    }
}

/// The chrome of every section and the gaps between the panes: `sumOf` in `Double`s, narrowed, then the gaps.
fn chrome_of(requests: &[SectionFitRequest], pane_gap: f32) -> f32 {
    // From 0.0, as Kotlin's `sumOf` starts, not Rust's `sum`, which starts from -0.0.
    let chrome = requests.iter().fold(0.0_f64, |sum, r| sum + f64::from(r.chrome_height));
    narrow(chrome) + pane_gap * float(i32::try_from(requests.len()).unwrap_or(i32::MAX) - 1)
}

/// The section's grid at `width`.
fn section(request: &SectionFitRequest, rows: i32, width: f32, aspect_ratio: f32) -> SectionFit {
    let columns = request.columns.max(1);
    let card_width =
        at_least((width - request.spacing * float(columns - 1) - request.extra_width) / float(columns), 0.0);
    let card_height = card_width / aspect_ratio;
    let grid_height = if rows <= 0 {
        0.0
    } else {
        float(rows) * card_height + request.spacing * float(rows - 1) + request.extra_height
    };
    SectionFit { columns, rows, card_width, card_height, grid_height, pane_height: grid_height + request.chrome_height }
}

/// The total: the chrome and every grid's height, summed in `Double`s and narrowed.
fn total_of(chrome: f32, sections: &[SectionFit]) -> f32 {
    let grids = sections.iter().fold(0.0_f64, |sum, s| sum + f64::from(s.grid_height));
    chrome + narrow(grids)
}

/// `DeckFitter.plan`: the sections sized so all of them fit `available_height`, the width solved for, no narrower than
/// [`MIN_WIDTH_FRACTION`] of `available_width`. `aspect_ratio` is a card's width over its height and `pane_gap` the
/// room between two panes.
#[must_use]
pub fn plan(
    requests: &[SectionFitRequest],
    available_width: f32,
    available_height: f32,
    aspect_ratio: f32,
    pane_gap: f32,
) -> DeckFit {
    if requests.is_empty() {
        return DeckFit { content_width: available_width, sections: Vec::new(), total_height: 0.0, fits: true };
    }
    let chrome = chrome_of(requests, pane_gap);
    if available_width <= 0.0 || aspect_ratio <= 0.0 {
        return DeckFit {
            content_width: 0.0,
            sections: vec![EMPTY_SECTION; requests.len()],
            total_height: chrome,
            fits: false,
        };
    }
    // Rows are a property of the deck, not of the space, so they are decided before any width is.
    let rows: Vec<i32> = requests.iter().map(rows_of).collect();
    // height(W) = slope·W + offset, summed over the sections.
    let mut slope = 0.0_f64;
    let mut offset = 0.0_f64;
    for (request, &rows) in requests.iter().zip(&rows) {
        if rows <= 0 {
            continue;
        }
        let columns = request.columns.max(1);
        let per_row = f64::from(rows) / (f64::from(columns) * f64::from(aspect_ratio));
        slope += per_row;
        let across = f64::from(request.spacing * float(columns - 1) + request.extra_width);
        offset += f64::from(request.spacing * float(rows - 1)) - per_row * across + f64::from(request.extra_height);
    }
    let solved =
        if slope <= 0.0 { available_width } else { narrow((f64::from(available_height - chrome) - offset) / slope) };
    let floor = available_width * MIN_WIDTH_FRACTION;
    let content_width = coerce(solved, min(floor, available_width), available_width);
    let sections: Vec<SectionFit> = requests
        .iter()
        .zip(&rows)
        .map(|(request, &rows)| section(request, rows, content_width, aspect_ratio))
        .collect();
    // Summed from what the panes were actually given, so the total is the one the caller can lay out to.
    let total = total_of(chrome, &sections);
    // A hair of tolerance: these are float pixels.
    DeckFit { content_width, sections, total_height: total, fits: total <= available_height + 0.5 }
}

/// `DeckFitter.stack`: the other way, width first, the card size following from the row width alone, the column
/// scrolling; `fits` still answered against `available_height`.
#[must_use]
pub fn stack(
    requests: &[SectionFitRequest],
    available_width: f32,
    available_height: f32,
    aspect_ratio: f32,
    pane_gap: f32,
) -> DeckFit {
    if requests.is_empty() {
        return DeckFit { content_width: available_width, sections: Vec::new(), total_height: 0.0, fits: true };
    }
    let chrome = chrome_of(requests, pane_gap);
    if available_width <= 0.0 || aspect_ratio <= 0.0 {
        return DeckFit {
            content_width: 0.0,
            sections: vec![EMPTY_SECTION; requests.len()],
            total_height: chrome,
            fits: false,
        };
    }
    let sections: Vec<SectionFit> =
        requests.iter().map(|request| section(request, rows_of(request), available_width, aspect_ratio)).collect();
    let total = total_of(chrome, &sections);
    DeckFit { content_width: available_width, sections, total_height: total, fits: total <= available_height + 0.5 }
}

/// `DeckFitter.phoneColumns`: how many cards across a phone's deck is drawn, as many as keep each card at least
/// [`PHONE_CARD_MIN_DP`] wide, between four and ten.
#[must_use]
pub fn phone_columns(width_dp: f32) -> i32 {
    if !width_dp.is_finite() || width_dp <= 0.0 { 4 } else { float_to_int(width_dp / PHONE_CARD_MIN_DP).clamp(4, 10) }
}
