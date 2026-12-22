//! `core/prep/DecklistSheet.kt`: a decklist to hand in, as its rows, words and layout numbers. Painting it (`write`,
//! `drawPage` and what they call) goes with the PDF writer (`core/pdf`, R6.3).

use crate::kotlin;

/// `Line`: a count and a full English name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// Copies.
    pub count: usize,
    /// The name.
    pub name: String,
}

/// `Content`: everything the sheet says.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Content {
    /// The player's whole name.
    pub player_name: String,
    /// The ten-digit CARD GAME ID.
    pub card_game_id: String,
    /// Country of residency.
    pub country: String,
    /// The event's name.
    pub event_name: String,
    /// The event's date.
    pub event_date: String,
    /// The deck's name.
    pub deck_name: String,
    /// The Monster column.
    pub monsters: Vec<Line>,
    /// The Spell column.
    pub spells: Vec<Line>,
    /// The Trap column.
    pub traps: Vec<Line>,
    /// The Side Deck.
    pub side: Vec<Line>,
    /// The Extra Deck.
    pub extra: Vec<Line>,
}

impl Content {
    /// `mainTotal`.
    #[must_use]
    pub fn main_total(&self) -> usize {
        total(&self.monsters) + total(&self.spells) + total(&self.traps)
    }

    /// The sheet's pages: as many as its longest column asks for, at least one.
    #[must_use]
    pub fn pages(&self) -> usize {
        [
            pages_for(&self.monsters, MAIN_ROWS),
            pages_for(&self.spells, MAIN_ROWS),
            pages_for(&self.traps, MAIN_ROWS),
            pages_for(&self.side, SIDE_ROWS),
            pages_for(&self.extra, SIDE_ROWS),
        ]
        .into_iter()
        .fold(1, usize::max)
    }
}

/// `splitName(full)`: first and middle names, and the last, split at the last space.
#[must_use]
pub fn split_name(full: &str) -> (String, String) {
    // `\s` on the JVM: a space, and U+0009 to U+000D.
    let mut name = String::new();
    let mut spaced = false;
    for c in kotlin::trim(full).chars() {
        if matches!(c, ' ' | '\t'..='\r') {
            spaced = true;
            continue;
        }
        if std::mem::take(&mut spaced) {
            name.push(' ');
        }
        name.push(c);
    }
    match name.rsplit_once(' ') {
        Some((first, last)) => (first.to_string(), last.to_string()),
        None => (name, String::new()),
    }
}

/// `WIDTH`: US Letter, in points.
pub const WIDTH: f32 = 612.0;
/// `HEIGHT`.
pub const HEIGHT: f32 = 792.0;
/// `ML`: the left margin, and the right.
pub const MARGIN_LEFT: f32 = 36.0;
/// `MT`: the top margin.
pub const MARGIN_TOP: f32 = 36.0;
/// `CW`: the width between the margins.
pub const CONTENT_WIDTH: f32 = WIDTH - 2.0 * MARGIN_LEFT;
/// `GUTTER`: between two columns.
pub const GUTTER: f32 = 12.0;
/// `ROW`: a row's height.
pub const ROW: f32 = 13.0;
/// `NAME_SIZE`: a card's name.
pub const NAME_SIZE: f32 = 8.5;
/// `NAME_MIN`: the smallest a long name is set.
pub const NAME_MIN: f32 = 4.5;
/// `MAIN_ROWS`: rows in each Main Deck column.
pub const MAIN_ROWS: usize = 20;
/// `SIDE_ROWS`: rows for the Side Deck and the Extra Deck.
pub const SIDE_ROWS: usize = 15;

/// `columnHeight(rows)`: a heading, its rows and the total under them.
#[must_use]
pub fn column_height(rows: u16) -> f32 {
    14.0 + f32::from(rows) * ROW + 20.0
}

/// `plainText(content)`: each section that has cards, its name and total, then a line a card.
#[must_use]
pub fn plain_text(content: &Content) -> String {
    [
        ("Monsters", &content.monsters),
        ("Spells", &content.spells),
        ("Traps", &content.traps),
        ("Extra Deck", &content.extra),
        ("Side Deck", &content.side),
    ]
    .iter()
    .filter(|(_, lines)| !lines.is_empty())
    .map(|(title, lines)| {
        let rows: Vec<String> = lines.iter().map(|l| format!("{} {}", l.count, l.name)).collect();
        format!("{title} ({})\n{}", total(lines), rows.join("\n"))
    })
    .collect::<Vec<_>>()
    .join("\n\n")
}

/// `total`: every line's copies.
fn total(lines: &[Line]) -> usize {
    lines.iter().map(|l| l.count).sum()
}

/// `pagesFor(lines, rows)`.
#[must_use]
pub fn pages_for(lines: &[Line], rows: usize) -> usize {
    lines.len().div_ceil(rows)
}
