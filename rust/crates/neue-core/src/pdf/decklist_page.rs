//! `core/prep/DecklistSheet.kt`'s page: a decklist to hand in, our own sheet on US Letter. Its rows and words are another
//! module's; it is painted from the smallest shape it needs, [`Decklist`].
//!
//! Parity lane: `sheet-pages`.

use std::rc::Rc;

use super::pdf_document::{Page, PdfDocument};
use super::typeset::{Face, SheetFonts, Typeset};
use crate::kotlin;
use crate::layout::at_least;
use crate::ydk::deck_qr::Zlib;

/// `DecklistSheet.Line`: how many, and the card's full name.
pub type Row = (i32, String);

/// What a sheet says: `DecklistSheet.Content`, the player's name already in its two parts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Decklist {
    /// First and middle names.
    pub first_name: String,
    /// The last.
    pub last_name: String,
    /// CARD GAME ID.
    pub card_game_id: String,
    /// Country of residency.
    pub country: String,
    /// The event's name.
    pub event_name: String,
    /// Its date.
    pub event_date: String,
    /// The deck's name.
    pub deck_name: String,
    /// Monster cards.
    pub monsters: Vec<Row>,
    /// Spell cards.
    pub spells: Vec<Row>,
    /// Trap cards.
    pub traps: Vec<Row>,
    /// The Side Deck.
    pub side: Vec<Row>,
    /// The Extra Deck.
    pub extra: Vec<Row>,
}

const WIDTH: f32 = 612.0;
const HEIGHT: f32 = 792.0;
const ML: f32 = 36.0;
const MT: f32 = 36.0;
const CW: f32 = WIDTH - 2.0 * ML;
const GUTTER: f32 = 12.0;
const ROW: f32 = 13.0;
/// `DecklistSheet.MAIN_ROWS`.
const MAIN_ROWS: usize = 20;
/// `DecklistSheet.SIDE_ROWS`.
const SIDE_ROWS: usize = 15;
const INK: f32 = 0.0;
const INK70: f32 = 0.3;
const INK45: f32 = 0.55;
const INK12: f32 = 0.88;
const NAME_SIZE: f32 = 8.5;
const NAME_MIN: f32 = 4.5;

fn total(rows: &[Row]) -> i32 {
    rows.iter().map(|(n, _)| n).sum()
}

/// `DecklistSheet.write(content, fonts, zlib)`: a page, or as many as the longest section needs.
#[must_use]
pub fn write(list: &Decklist, fonts: &SheetFonts, zlib: Option<Rc<dyn Zlib>>) -> Vec<u8> {
    let mut doc = PdfDocument::new(zlib, &format!("Decklist \u{b7} {}", list.deck_name), "Neue Master Tool");
    let set = Typeset::new(&mut doc, fonts);
    let main = [&list.monsters, &list.spells, &list.traps].map(|s| s.len().div_ceil(MAIN_ROWS));
    let rest = [&list.side, &list.extra].map(|s| s.len().div_ceil(SIDE_ROWS));
    let pages = main.into_iter().chain(rest).max().unwrap_or(1).max(1);
    for index in 0..pages {
        let page = doc.page(WIDTH, HEIGHT);
        Sheet { page: doc.draw_on(page), set: &set, index }.draw(list, pages);
    }
    doc.write()
}

/// A section's column: where it stands, its heading and its rows.
struct Column<'c> {
    x: f32,
    width: f32,
    title: &'c str,
    rows: &'c [Row],
    most: usize,
}

struct Sheet<'p> {
    page: Page<'p>,
    set: &'p Typeset,
    index: usize,
}

impl Sheet<'_> {
    fn say(&mut self, face: Face, size: f32, at: (f32, f32), text: &str, gray: f32) {
        self.set.text(&mut self.page, face, size, at, text, gray);
    }

    fn right(&mut self, face: Face, size: f32, at: (f32, f32), text: &str, gray: f32) {
        self.set.right(&mut self.page, face, size, at, text, gray);
    }

    fn draw(&mut self, c: &Decklist, of: usize) {
        let label = if self.index == 0 { "DECKLIST" } else { "DECKLIST \u{b7} CONTINUED" };
        self.say(Face::Bold, 7.5, (ML, MT + 8.0), label, INK);
        self.right(Face::Mono, 7.5, (WIDTH - ML, MT + 8.0), &format!("page {} of {of}", self.index + 1), INK70);
        let name = if kotlin::is_blank(&c.deck_name) { "Untitled deck" } else { &c.deck_name };
        self.say(Face::Bold, 18.0, (ML, MT + 30.0), &self.set.fit(name, Face::Bold, 18.0, CW), INK);
        self.page.fill_rect(ML, MT + 37.0, CW, 1.5, INK);

        // The fields, two rows of three.
        let mut y = MT + 48.0;
        self.fields(
            y,
            [
                (0.38, "First & middle name", &c.first_name),
                (0.28, "Last name", &c.last_name),
                (0.34, "CARD GAME ID", &c.card_game_id),
            ],
        );
        y += 32.0;
        self.fields(
            y,
            [
                (0.48, "Event name", &c.event_name),
                (0.2, "Event date", &c.event_date),
                (0.32, "Country of residency", &c.country),
            ],
        );
        y += 40.0;

        // The Main Deck: its total, then three columns.
        self.say(Face::Bold, 9.0, (ML, y + 10.0), "MAIN DECK", INK);
        let main = (total(&c.monsters) + total(&c.spells) + total(&c.traps)).to_string();
        self.right(Face::Bold, 14.0, (WIDTH - ML, y + 12.0), &main, INK);
        let beside = WIDTH - ML - self.set.width(Face::Bold, &main, 14.0) - 6.0;
        self.right(Face::Regular, 8.0, (beside, y + 11.0), "Main Deck total", INK70);
        y += 18.0;
        self.page.fill_rect(ML, y, CW, 1.0, INK);
        y += 8.0;
        let third = (CW - 2.0 * GUTTER) / 3.0;
        let column = |x, title, rows| Column { x, width: third, title, rows, most: MAIN_ROWS };
        self.column(&column(ML, "Monster cards", &c.monsters), y);
        self.column(&column(ML + third + GUTTER, "Spell cards", &c.spells), y);
        self.column(&column(ML + 2.0 * (third + GUTTER), "Trap cards", &c.traps), y);
        y += 14.0 + 20.0 * ROW + 20.0 + 18.0;

        let half = (CW - GUTTER) / 2.0;
        let column = |x, title, rows| Column { x, width: half, title, rows, most: SIDE_ROWS };
        self.column(&column(ML, "Side Deck", &c.side), y);
        self.column(&column(ML + half + GUTTER, "Extra Deck", &c.extra), y);

        self.say(Face::Regular, 7.0, (ML, HEIGHT - 24.0), "Made with Neue Master Tool", INK45);
        let foot = "Full English card names, one language throughout";
        self.right(Face::Regular, 7.0, (WIDTH - ML, HEIGHT - 24.0), foot, INK45);
    }

    /// A row of labelled fields, each a share of the line, a rule under each value.
    fn fields(&mut self, top: f32, items: [(f32, &str, &String); 3]) {
        let usable = CW - GUTTER * 2.0;
        let mut x = ML;
        for (share, label, value) in items {
            let w = usable * share;
            self.say(Face::Regular, 6.5, (x, top + 7.0), label, INK45);
            self.say(Face::Bold, 10.5, (x, top + 21.0), &self.set.fit(value, Face::Bold, 10.5, w), INK);
            self.page.fill_rect(x, top + 25.0, w, 0.6, INK);
            x += w + GUTTER;
        }
    }

    /// A section's column: its heading, its ruled rows of count and name, and the whole section's total.
    fn column(&mut self, c: &Column, top: f32) {
        let (x, width) = (c.x, c.width);
        self.say(Face::Bold, 7.5, (x, top + 8.0), &kotlin::uppercase(c.title), INK);
        self.page.fill_rect(x, top + 12.0, width, 0.75, INK);
        let qty = 18.0;
        let name_width = width - qty - 8.0;
        let mut y = top + 14.0;
        for r in 0..c.most {
            if let Some((count, name)) = c.rows.get(self.index * c.most + r) {
                let count = count.to_string();
                let at = x + (qty - self.set.width(Face::Mono, &count, 8.5)) / 2.0;
                self.say(Face::Mono, 8.5, (at, y + 9.5), &count, INK);
                let size = self.size_to_fit(name, name_width);
                let name = self.set.fit(name, Face::Regular, size, name_width);
                self.say(Face::Regular, size, (x + qty + 6.0, y + 9.5), &name, INK);
            }
            self.page.fill_rect(x + qty, y + 1.0, 0.5, ROW - 2.0, INK12);
            self.page.fill_rect(x, y + ROW, width, 0.4, INK12);
            y += ROW;
        }
        y += 4.0;
        self.page.fill_rect(x, y, width, 16.0, 0.95);
        self.say(Face::Regular, 7.5, (x + 4.0, y + 11.0), &format!("Total {}", c.title), INK70);
        self.right(Face::Bold, 10.0, (x + width - 4.0, y + 11.5), &total(c.rows).to_string(), INK);
    }

    /// The largest size at which a name fits, a quarter point at a time.
    fn size_to_fit(&self, text: &str, width: f32) -> f32 {
        let mut size = NAME_SIZE;
        while size > NAME_MIN && self.set.width(Face::Regular, text, size) > width {
            size -= 0.25;
        }
        at_least(size, NAME_MIN)
    }
}
