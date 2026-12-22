//! `BookFlow`'s cards: the role cards, the deck as printed cards, a list counted down the page, and the engine's web.

use super::{BookFlow, CHUNK, Gap, Item, Piece, down, words};
use crate::ai::report::book::book_grid;
use crate::ai::report::book::engine_layout::EngineLayout;
use crate::ai::report::book::guide_book::{Block, CardNotes, Cells, Engine};
use crate::ai::report::book::guide_facts::{self, Row};
use crate::ai::report::book::ink::{Ink, Seg, Shape, Weight};
use crate::ai::report::book::pen::{CARD, INK, Pen, Setting, whole as int};
use crate::ai::report::reader_guide::RoleCard;
use crate::kotlin::{self, java_hash_map::JavaHashMap};
use crate::layout::{at_least, float, max, min};

impl<'a> BookFlow<'a> {
    /// A card's name at `x`, clear of its count, which a caller sets right.
    pub(super) fn name_and_copies(
        &self,
        p: &mut Pen,
        (name, count): (&str, &str),
        (x, right): (f32, f32),
        top: f32,
        how: Setting,
    ) -> f32 {
        let counted = if count.is_empty() {
            0.0
        } else {
            p.faces.regular.width(count, self.body_type().size, 0.0) + self.grid.gutter
        };
        p.set(name, x, top, right - x - counted, how)
    }

    /// One role card: its art, then its name, copies and note beside it.
    fn role_card(&self, p: &mut Pen, rc: &RoleCard, art: (f32, f32), beside: (f32, f32), how: Setting) -> f32 {
        let (x, right) = beside;
        p.square(&rc.card, art.0, 0.0, art.1);
        let count = if rc.copies > 0 { format!("\u{d7}{}", rc.copies) } else { String::new() };
        let mut y = self.name_and_copies(p, (&rc.card, &count), beside, 0.0, how);
        if !count.is_empty() {
            p.right(&count, right, 0.0, self.body_type());
        }
        y += p.set(&self.prose(&rc.note), x, y, right - x, self.body_type());
        max(y, art.1)
    }

    /// Role cards: a museum label each on a page; on the scroll one a row on the phone, two at a desk.
    pub(super) fn card_notes(&self, whole: &'a Block, b: &CardNotes) -> Vec<Item<'a>> {
        let id = |first: bool| if first { b.id.as_str() } else { "" };
        if self.scroll.is_none() {
            let each = |(i, rc): (usize, &RoleCard)| {
                let (art, beside) = ((self.c(1), self.between(1, 2)), (self.c(3), self.width()));
                Item::one(self.piece(|p| self.role_card(p, rc, art, beside, self.strong()))).block(whole).id(id(i == 0))
            };
            return b.cards.iter().enumerate().map(each).collect();
        }
        let across = if self.body() == 1 { 1 } else { 2 };
        let (span, column) = (self.grid.columns / int(across), self.grid.column);
        let kind = if self.hierarchy { self.label_type() } else { self.body_type() };
        let how = Setting::from(kind).in_face(Weight::Medium);
        let each = |(r, row): (usize, &[RoleCard])| {
            let piece = self.piece(|p| {
                let one = |(j, rc): (usize, &RoleCard)| {
                    let from = 1 + span * int(j);
                    let beside = (self.c(from + 1), self.c(from + span - 1) + column);
                    self.role_card(p, rc, (self.c(from), column), beside, how)
                };
                row.iter().enumerate().map(one).reduce(max).unwrap_or(0.0)
            });
            let gap = if self.hierarchy && r > 0 { Gap::Two } else { Gap::Line };
            Item::one(piece).gap(gap).block(whole).id(id(r == 0))
        };
        b.cards.chunks(across).enumerate().map(each).collect()
    }

    /// The deck: each role with its total over every copy as a printed card, then the Extra Deck and the Side Deck.
    pub(super) fn cells(&self, whole: &'a Block, b: &Cells) -> Vec<Item<'a>> {
        let known = &self.known;
        let rows = guide_facts::deck_rows(b, self.book, &*known.copies, known.extra, known.side, known.main);
        let mut out: Vec<Item<'a>> = Vec::new();
        if !guide_facts::has_guide_layout(b) {
            for (name, cards) in &rows {
                let id = if out.is_empty() { b.id.as_str() } else { "" };
                out.push(Item::new(self.deck_rows(name, cards)).block(whole).id(id));
            }
            return out;
        }
        if b.overview && !rows.is_empty() {
            out.push(Item::one(self.overview(&rows)).block(whole).id(b.id.as_str()));
        }
        for (name, cards) in &rows {
            let id = if out.is_empty() { b.id.as_str() } else { "" };
            out.push(Item::one(self.group_piece(b, name, cards)).block(whole).id(id));
        }
        out
    }

    /// The whole deck in one picture, its zones a little apart.
    fn overview(&self, rows: &[Row]) -> Piece {
        self.piece(|p| {
            let mut y = 0.0;
            for (zone, cards) in guide_facts::guide_overview_bands(rows, self.known.extra, self.known.side) {
                if y > 0.0 {
                    y += 4.0;
                }
                let columns =
                    if zone == "Main Deck" { guide_facts::guide_overview_columns(int(cards.len())) } else { 15 };
                y += packed_cards(p, &cards, columns, y, min(self.width(), 560.0) / float(columns));
            }
            y
        })
    }

    /// One group packed under its name and count, its caption under it.
    fn group_piece(&self, b: &Cells, name: &str, cards: &[String]) -> Piece {
        let (l, body, width) = (self.line_height(), self.body_type(), self.width());
        self.piece(|p| {
            let top = self.name_and_total(p, name, cards.len());
            let caption = self.prose(&guide_facts::caption(b, name));
            let n = int(cards.len());
            let columns = guide_facts::guide_group_columns(n, self.grid.name == book_grid::PHONE.name);
            // A large ungrouped deck still fits on paper. The scroll has no page limit.
            let card = if self.scroll.is_some() {
                width / float(columns)
            } else {
                let lines = (n + columns - 1) / columns;
                let page = float(self.grid.lines - 2) * l;
                let room = page - top - 12.0 - p.set_height(&caption, self.words_right(), body);
                min(width / float(columns), at_least(room, l) / (float(lines) * CARD))
            };
            let bottom = top + packed_cards(p, cards, columns, top, card);
            if kotlin::is_blank(&caption) {
                return bottom;
            }
            bottom + 12.0 + p.set(&caption, 0.0, bottom + 12.0, self.words_right(), body)
        })
    }

    /// A list's name at column 1, its total right in the last.
    fn name_and_total(&self, p: &mut Pen, name: &str, total: usize) -> f32 {
        let (label, total) = (self.label_type(), total.to_string());
        let room = self.width() - p.faces.medium.width(&total, label.size, 0.0) - self.grid.gutter;
        let h = p.label(name, 0.0, 0.0, room);
        p.right(&total, self.width(), 0.0, label);
        h
    }

    /// `deckRows(name, cards)`: a list of cards as rows of printed cards a column wide.
    #[must_use]
    pub fn deck_rows(&self, name: &str, cards: &[String]) -> Vec<Piece> {
        let across = usize::try_from(self.grid.columns).unwrap_or(1);
        let each = |(r, row): (usize, &[String])| {
            self.piece(|p| {
                let y = if r == 0 { self.name_and_total(p, name, cards.len()) } else { 0.0 };
                for (at, card) in (1..).zip(row) {
                    p.printed(card, self.c(at), y, self.grid.column, false);
                }
                y + self.grid.column * CARD
            })
        };
        cards.chunks(across).enumerate().map(each).collect()
    }

    /// `counted(name, total, cards, sign)`: a count of copies down a list.
    #[must_use]
    pub fn counted(&self, name: &str, total: Option<i32>, cards: &[(String, i32)], sign: &str) -> Piece {
        self.piece(|p| {
            let mut y = 0.0;
            if !kotlin::is_blank(name) {
                y += p.label(name, self.c(2), 0.0, self.between(2, 5));
                if let Some(total) = total {
                    p.right(&format!("{sign}{total}"), self.width(), 0.0, self.label_type());
                }
            }
            for (card, n) in cards {
                p.set(&format!("{sign}{n}"), self.c(1), y, self.between(1, 1), self.strong());
                y += p.set(&format!("[[{card}]]"), self.c(2), y, self.w(2), self.body_type());
            }
            y
        })
    }

    /// How the cards find each other: rows down the page, an arrow from a card to each it finds, and what each does in words.
    ///
    /// A web Kotlin counts the routes of until its stack runs out has no picture here, its words alone.
    pub(super) fn engine(&self, whole: &'a Block, b: &Engine) -> Vec<Item<'a>> {
        if b.edges.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::new();
        if let Ok(layout) = EngineLayout::of(&b.edges) {
            out.push(Item::new(self.graphs(b, &layout)).of(whole));
        }
        let said: Vec<String> = b
            .edges
            .iter()
            .filter(|e| !kotlin::is_blank(&e.verb))
            .map(|e| format!("[[{}]] {} [[{}]].", e.from, e.verb, e.to))
            .collect();
        if !said.is_empty() {
            let (l, kind) = (self.line_height(), self.body_type());
            let lines = self.pen().layout(&said.join(" "), self.ww(self.body()), kind, kind.weight);
            let piece = |chunk: &[_]| {
                self.piece(|p| {
                    for (i, line) in chunk.iter().enumerate() {
                        p.line(line, self.body_x(), down(i, l), kind, kind.weight, INK);
                    }
                    down(chunk.len(), l)
                })
            };
            out.push(Item::new(lines.chunks(CHUNK).map(piece).collect()));
        }
        out
    }

    fn graphs(&self, b: &Engine, layout: &EngineLayout) -> Vec<Piece> {
        let across = usize::try_from(self.grid.columns).unwrap_or(1);
        let (side, label) = (self.grid.column, self.label_type());
        let tall = self.grid.lines_of(side);
        let rows: Vec<&[String]> = layout.rows.iter().flat_map(|r| r.chunks(across)).collect();
        // Each name in the room under its card and the gutter after it; the last column's stops at the page's edge.
        let pen = self.pen();
        let mut names: Vec<(&str, Vec<String>)> = Vec::new();
        for row in &rows {
            let offset = (across - row.len()) / 2;
            for (i, name) in row.iter().enumerate() {
                let room = if offset + i + 1 == across { side } else { side + self.grid.gutter };
                let fits = |t: &str| self.faces.medium.width(t, label.size, 0.0) <= room;
                names.push((name, words::wrapped_words(&pen.short(name), &fits)));
            }
        }
        let under = |name: &str| names.iter().find(|(n, _)| *n == name).map_or(&[][..], |(_, lines)| lines.as_slice());
        // A row: the card, every line of its names under it, then a line the arrows cross.
        let row_lines = |row: &[String]| {
            let most = row.iter().map(|n| under(n).len()).max().unwrap_or(0);
            tall + self.grid.lines_of(pen.height_of(int(most), label)) + 1
        };
        // Rows a piece: as many as a page holds under a "continued" label.
        let room = self.grid.lines - 2;
        let mut parts: Vec<Vec<&[String]>> = Vec::new();
        let mut used = 0;
        for row in rows {
            let h = row_lines(row);
            match parts.last_mut() {
                Some(part) if used + h - 1 <= room => part.push(row),
                _ => {
                    parts.push(vec![row]);
                    used = 0;
                }
            }
            used += h;
        }
        let l = self.line_height();
        let graph = |part: &Vec<&[String]>| {
            self.piece(|p| {
                let mut at: JavaHashMap<&str, (f32, f32)> = JavaHashMap::new();
                let mut top = 0.0;
                for row in part {
                    let offset = (across - row.len()) / 2;
                    for (i, name) in row.iter().enumerate() {
                        at.put(name, (self.c(int(1 + offset + i)), top));
                    }
                    top += float(row_lines(row)) * l;
                }
                p.group("edges", |p| {
                    for e in &b.edges {
                        let (Some(from), Some(to)) = (at.get(&e.from), at.get(&e.to)) else { continue };
                        if to.1 <= from.1 {
                            continue;
                        }
                        let lines = float(int(under(&e.from).len()) - 1) * label.wrap_lead;
                        let start = from.1 + float(tall) * l + label.size + lines + 8.0;
                        arrow(&mut p.ink, (from.0 + side / 2.0, start), (to.0 + side / 2.0, to.1 - 2.0));
                    }
                });
                for (name, (x, y)) in at.iter() {
                    p.square(name, *x, *y, side);
                    for (k, text) in under(name).iter().enumerate() {
                        let base =
                            p.baseline(*y + float(tall) * l + down(k, label.wrap_lead), label.size, label.weight);
                        p.ink.text(Weight::Medium, label.size, (*x, base), text, INK, 0.0);
                    }
                }
                top - l
            })
        };
        parts.iter().map(graph).collect()
    }
}

/// An arrow from a card to one it finds: a curve, and a small closed triangle on the card.
fn arrow(ink: &mut Ink, (x1, y1): (f32, f32), (x2, y2): (f32, f32)) {
    let bend = (y2 - y1) / 2.0;
    let curve = Seg::Curve([x1, y1 + bend, x2, y2 - bend, x2, y2]);
    ink.stroke(Shape { segs: vec![Seg::Move(x1, y1), curve] }, INK, 1.0, None, false);
    ink.fill(Shape::polygon(&[(x2, y2), (x2 - 3.0, y2 - 6.0), (x2 + 3.0, y2 - 6.0)]), INK);
}

/// `packedCards(cards, columns, top, cardWidth)`: one continuous sheet of prints; its height.
fn packed_cards(p: &mut Pen, cards: &[String], columns: i32, top: f32, width: f32) -> f32 {
    let height = width * CARD;
    for (i, card) in (0..).zip(cards) {
        p.printed(card, float(i % columns) * width, top + float(i / columns) * height, width, false);
    }
    float((int(cards.len()) + columns - 1) / columns) * height
}
