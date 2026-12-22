//! `BookFlow`'s textbook: charts, formulas, worked examples, lookups, steppers, claims, choices and the apparatus.

use super::{BookFlow, Gap, Item, KEY_SPAN, LOOKUP_ROWS, Piece, SMALL_WORLD_ROUTES, words};
use crate::ai::report::book::guide_book::{
    Abstract, Block, BoardSide, Caption, Chart, Choice, Claim, Formula, Frame, Lookup, Objectives, Stepper, Term,
    Visual, Worked,
};
use crate::ai::report::book::guide_facts::{self, Asked};
use crate::ai::report::book::lookups::{self, Cannons, CardStats, Key, LookupTable};
use crate::ai::report::book::pen::{CARD, Pen, clean, whole as int};
use crate::ai::report::book::{book_charts, book_math, book_visuals};
use crate::ai::report::reader_guide;
use crate::kotlin;
use crate::layout::{float, max};

const OPEN_WITH_DECK: &str = "Worked out from the deck's Extra Deck: open the guide with its deck to see it.";
const OPEN_WITH_MAIN: &str = "Worked out from the main deck: open the guide with its deck to see it.";
const WALK_WITH_DECK: &str = "Walked through from the deck's Extra Deck: open the guide with its deck to see it.";

/// A working or a value, and its words.
type Said = (String, String);

impl<'a> BookFlow<'a> {
    fn stats(&self) -> impl Fn(&str) -> Option<CardStats> {
        |name| self.known.marks.stats_of(name)
    }

    /// "In this chapter", the abstract's words under it.
    pub(super) fn abstract_piece(&self, a: &Abstract) -> Piece {
        self.piece(|p| self.labelled(p, "In this chapter", &self.prose(&a.text), 0.0))
    }

    /// A claim argued: its kind, the claim, then How, Evidence and What follows, each over its words.
    pub(super) fn claim(&self, whole: &'a Block, b: &Claim) -> Vec<Item<'a>> {
        let head = self.piece(|p| {
            let (above, hung) = self.kicker(p, &b.kind_label(), 0.0);
            max(above + self.read(p, &clean(&self.refs.resolve(&b.claim)), above, self.big()), hung)
        });
        let mut out = vec![Item::one(head).of(whole)];
        for (word, text) in [("How", &b.mechanism), ("Evidence", &b.evidence), ("What follows", &b.consequence)] {
            out.extend(self.said(word, text));
        }
        out
    }

    /// Words under a label of their own, when there are any.
    fn said(&self, label: &str, text: &str) -> Option<Item<'a>> {
        (!kotlin::is_blank(text)).then(|| Item::one(self.piece(|p| self.labelled(p, label, &self.prose(text), 0.0))))
    }

    /// The theory of a card: its art and copies, why it is here, why so many, what one more or fewer changes.
    pub(super) fn choice(&self, whole: &'a Block, b: &Choice) -> Vec<Item<'a>> {
        let n = if b.copies > 0 { b.copies } else { (self.known.copies)(&b.card) };
        let (art_cols, body, right) = (self.art_columns(), self.body_type(), self.words_right());
        let head = self.piece(|p| {
            let art = self.between(1, art_cols);
            p.square(&b.card, self.c(1), 0.0, art);
            let count = if n > 0 { format!("\u{d7}{n}") } else { String::new() };
            let y = self.name_and_copies(p, (&b.card, &count), (self.c(art_cols + 1), right), 0.0, self.strong());
            if !count.is_empty() {
                p.right(&count, right, 0.0, body);
            }
            max(y, art)
        });
        let mut out = vec![Item::one(head).of(whole)];
        out.extend(self.said("Why it is here", &b.why));
        out.extend(self.said(&format!("Why {}", words::number_word(n)), &b.count));
        let deck = self.known.facts.deck_size;
        if n > 0 && deck > 0 {
            let most = self.limit_of(&b.card);
            let five = guide_facts::sensitivity(n, deck, 5).into_iter().filter(|(k, _)| (1..=most).contains(k));
            let each: Vec<String> = five.map(|(k, c)| format!("with {k}, {}", guide_facts::percent(c.p()))).collect();
            let words = format!("At least one in five cards: {}.", each.join("; "));
            out.push(Item::one(self.piece(|p| {
                let (above, hung) = self.kicker(p, "One copy fewer or more", 0.0);
                let y = above + self.read(p, &words, above, body);
                max(y + self.over(p, "Computed", y), hung)
            })));
        }
        if !b.instead.is_empty() {
            let names: Vec<String> = b.instead.iter().map(|c| format!("[[{c}]]")).collect();
            out.push(Item::one(self.piece(|p| self.labelled(p, "Considered", &names.join(", "), 0.0))));
        }
        out
    }

    /// `objectives(b, ticks)`.
    #[must_use]
    pub fn objectives(&self, whole: &'a Block, b: &Objectives, ticks: &[usize]) -> Item<'a> {
        let title = if kotlin::is_blank(&b.title) { "You should now be able to".to_string() } else { b.title.clone() };
        Item::one(self.numbered(Some(&title), &b.items, ticks)).of(whole)
    }

    /// A term defined where the book first needs it.
    pub(super) fn term(&self, b: &Term) -> Piece {
        self.piece(|p| {
            let (above, hung) = self.kicker(p, "Term", 0.0);
            let y = above + self.read(p, &b.term, above, self.strong());
            max(y + self.read(p, &self.prose(&b.definition), y, self.body_type()), hung)
        })
    }

    /// The caption under the block before it: its number, its words under it.
    pub(super) fn caption(&self, b: &Caption) -> Piece {
        let number = self.refs.captions.get(&b.id).cloned().unwrap_or_default();
        self.piece(|p| self.labelled(p, &number, &self.prose(&b.text), 0.0))
    }

    /// A section's notes at its end, each its number, its words and its source.
    pub(super) fn notes_item(&self, blocks: &[Block]) -> Option<Item<'a>> {
        let notes: Vec<_> = blocks
            .iter()
            .filter_map(|b| match b {
                Block::Note(n) => Some(n),
                _ => None,
            })
            .collect();
        let first = notes.first()?;
        let piece = self.piece(|p| {
            let (x, w) = (self.c(2), self.w(2));
            let mut y = p.label("Notes", x, 0.0, w);
            for (i, n) in notes.iter().enumerate() {
                let number = self.refs.notes.get(&n.id).copied().unwrap_or(int(i) + 1);
                p.set(&number.to_string(), self.c(1), y, self.between(1, 1), self.strong());
                y += p.set(&self.prose(&n.text), x, y, w, self.body_type());
                if !kotlin::is_blank(&n.source) {
                    y += p.label(&n.source, x, y, w);
                }
                if i + 1 < notes.len() {
                    y += self.line_height();
                }
            }
            y
        });
        Some(Item::one(piece).id(format!("{}/notes", first.id)))
    }

    /// A chart, from the deck's numbers or the writer's.
    pub(super) fn chart(&self, whole: &'a Block, b: &Chart) -> Vec<Item<'a>> {
        let (named, deck) = (self.count_of(&b.role, &b.cards), self.known.facts.deck_size);
        // A chart of named cards stops at the copies they may run; only a role may chart four and more.
        let most = if kotlin::is_blank(&b.role) {
            reader_guide::distinct(b.cards.clone()).iter().map(|c| self.limit_of(c)).sum()
        } else {
            deck
        };
        let Some(m) = book_charts::model(b, deck, named.count, &named.of, most) else { return Vec::new() };
        vec![Item::one(self.piece(|p| book_charts::draw(p, &m, 0.0, self.width()))).of(whole)]
    }

    /// A formula, its words under it or in the wide desk's margin.
    pub(super) fn formula(&self, whole: &'a Block, b: &Formula) -> Item<'a> {
        let margin = self.margin().filter(|_| !kotlin::is_blank(&b.words));
        let body = self.body_type();
        let piece = self.piece(|p| {
            // Numbered right on the formula's first row; the formula keeps clear of it.
            let mut room = self.ww(self.body());
            if let Some(number) = self.refs.equations.get(&b.id) {
                room = room - p.faces.regular.width(number, body.size, 0.0) - self.grid.gutter;
                let rows = book_math::rows(p, &b.math, room).ok().flatten().unwrap_or_default();
                if let Some((row, _)) = rows.first() {
                    p.right(number, self.words_right(), (row.up / 8.0 - 1e-3).ceil() * 8.0 - 8.0, body);
                }
            }
            let y = math(p, &b.math, self.body_x(), 0.0, room, body);
            if kotlin::is_blank(&b.words) || margin.is_some() {
                return y;
            }
            y + self.read(p, &self.prose(&b.words), y, body)
        });
        let item = Item::one(piece).of(whole);
        match margin {
            Some(m) => {
                let words = Item::one(m.words_piece(&b.words, 1, true)).gap(Gap::None);
                item.beside(words.id(format!("{}/words", b.id)))
            }
            None => item,
        }
    }

    /// A worked example: each step its number and its working, then the result as the cover's figure.
    #[allow(clippy::many_single_char_names)] // Kotlin's own short names.
    pub(super) fn worked(&self, whole: &'a Block, b: &Worked) -> Vec<Item<'a>> {
        let computed = !kotlin::is_blank(&b.compute);
        let (steps, result): (Vec<Said>, Option<Said>) = if computed {
            let (a, o) = (self.count_of(&b.role, &b.cards), self.count_of(&b.other, &b.other_cards));
            let asked = Asked {
                name: &a.many,
                copies: a.count,
                deck: self.known.facts.deck_size,
                hand: b.hand,
                k: b.k,
                other: o.count,
                other_name: &o.many,
                one: Some(&a.one),
            };
            let Some(w) = guide_facts::worked(&b.compute, &asked) else { return Vec::new() };
            (w.steps.into_iter().map(|s| (s.math, s.words)).collect(), Some((w.value, w.words)))
        } else {
            let steps = b.steps.iter().map(|s| (s.math.clone(), s.words.clone())).collect();
            (steps, b.result.as_ref().map(|r| (r.value.clone(), r.words.clone())))
        };
        if steps.is_empty() && !computed {
            return Vec::new();
        }
        let (l, body, x, w) = (self.line_height(), self.body_type(), self.c(2), self.w(2));
        let title = if kotlin::is_blank(&b.title) { "Worked example" } else { &b.title };
        let each = |(i, (working, words)): (usize, &Said)| {
            self.piece(|p| {
                let mut y = if i > 0 { l } else { p.label(title, x, 0.0, w) };
                let top = y;
                p.set(&(i + 1).to_string(), self.c(1), top, self.between(1, 1), self.strong());
                if !kotlin::is_blank(working) {
                    y += math(p, working, x, y, w, body);
                }
                if !kotlin::is_blank(words) {
                    y += p.set(&self.prose(words), x, y, w, body);
                }
                max(y, top + l)
            })
        };
        let mut out = vec![Item::new(steps.iter().enumerate().map(each).collect()).of(whole)];
        if let Some((value, words)) = result {
            let piece = self.piece(|p| {
                p.set(&value, self.c(1), 0.0, self.between(1, 2), self.big());
                let h = p.set(&self.prose(&words), self.c(3), 0.0, self.w(3), body);
                if computed { h + p.label("Computed", self.c(3), h, self.w(3)) } else { h }
            });
            out.push(Item::one(piece).gap(Gap::Field).block(whole).id(format!("{}/result", b.id)));
        }
        out
    }

    /// A designer's visual in this grid's composition, its parts each a piece a page may break after.
    pub(super) fn visual(&self, whole: &'a Block, b: &Visual) -> Vec<Item<'a>> {
        let Some(extra) = self.known.extra.filter(|_| b.of == book_visuals::CANNONS) else { return Vec::new() };
        let cannons = Cannons::of(extra, &self.stats());
        if cannons.ranks.is_empty() || cannons.levels.is_empty() {
            return Vec::new();
        }
        let v = book_visuals::CannonsVisual::new(cannons, &b.targets, self.width());
        if v.parts.is_empty() {
            return Vec::new();
        }
        vec![Item::new(v.parts.iter().map(|part| self.piece(|p| v.draw_part(p, part))).collect()).of(whole)]
    }

    /// `lookupTable(b)`: the table a block works out from the deck as it is drawn.
    #[must_use]
    pub fn lookup_table(&self, b: &Lookup) -> Option<LookupTable> {
        lookups::of(&b.of, self.known.extra?, &self.stats(), b.from, b.to)
    }

    /// A table worked out from the deck, how to read it, and the cards behind each head.
    pub(super) fn lookup(&self, whole: &'a Block, b: &Lookup) -> Vec<Item<'a>> {
        if b.of == lookups::SMALL_WORLD {
            return self.small_world(whole, b);
        }
        let Some(t) = self.lookup_table(b) else {
            // Without the deck, how to see it; with a deck whose Extra Deck has no pair, that, in words.
            let words = if self.known.extra.is_none() {
                OPEN_WITH_DECK.to_string()
            } else {
                format!(
                    "This Extra Deck has no Fusion Monster to banish beside two Xyz Monsters of one Rank: [[{}]] cannot resolve from it.",
                    lookups::CARD_NAME
                )
            };
            return vec![Item::one(self.piece(|p| self.labelled(p, &b.title, &self.prose(&words), 0.0))).of(whole)];
        };
        let per = usize::try_from(self.grid.columns - 1).unwrap_or(1);
        let mut out = Vec::new();
        let columns: Vec<usize> = (0..t.col_heads.len()).collect();
        for (part, cols) in columns.chunks(per).enumerate() {
            let mut pieces = vec![self.lookup_head(b, &t, part, cols)];
            // A piece a few rows, so a page breaks between rows and never inside one.
            let rows: Vec<usize> = (0..t.row_heads.len()).collect();
            pieces.extend(rows.chunks(LOOKUP_ROWS).map(|rows| self.lookup_rows(&t, rows, cols)));
            let item = Item::new(pieces).block(whole);
            out.push(if part == 0 {
                item.id(b.id.as_str())
            } else {
                item.gap(Gap::Two).id(format!("{}/part/{}", b.id, part + 1))
            });
        }
        if !kotlin::is_blank(&t.note) {
            out.push(Item::one(self.piece(|p| self.labelled(p, "How to read it", &t.note, 0.0))));
        }
        out.extend(self.key(&t.key));
        out
    }

    fn lookup_head(&self, b: &Lookup, t: &LookupTable, part: usize, cols: &[usize]) -> Piece {
        self.piece(|p| {
            let (mut y, l) = (0.0, self.line_height());
            if part == 0 && !kotlin::is_blank(&b.title) {
                y += self.over(p, &b.title, y);
            }
            y += self.over(p, &t.cols_label, y);
            // What the small figure under a cell means, once, above the table.
            if part == 0 && !kotlin::is_blank(&t.under) {
                y += self.read(p, &t.under, y, self.body_type()) + l;
            }
            p.label(&t.rows_label, self.c(1), y, self.between(1, 1));
            for (at, j) in (2..).zip(cols) {
                p.label(&t.col_heads[*j], self.c(at), y, self.between(at, at));
            }
            y + l
        })
    }

    fn lookup_rows(&self, t: &LookupTable, rows: &[usize], cols: &[usize]) -> Piece {
        let (l, body) = (self.line_height(), self.body_type());
        self.piece(|p| {
            let mut top = 0.0;
            for r in rows {
                let cells = &t.cells[*r];
                p.set(&t.row_heads[*r], self.c(1), top, self.between(1, 1), self.strong());
                // A total the Extra Deck cannot make says so in words.
                if cells.iter().all(|c| kotlin::is_blank(&c.main)) {
                    p.set(&t.none, self.c(2), top, self.ww(2), body);
                }
                for (at, j) in (2..).zip(cols) {
                    let cell = &cells[*j];
                    if !kotlin::is_blank(&cell.main) {
                        p.set(&cell.main, self.c(at), top, self.between(at, at), body);
                    }
                    if !kotlin::is_blank(&cell.under) {
                        p.label(&cell.under, self.c(at), top + l, self.between(at, at));
                    }
                }
                let under = cols.iter().any(|j| !kotlin::is_blank(&cells[*j].under));
                top += if under { 2.0 * l } else { l };
            }
            top
        })
    }

    /// A lookup's key: the cards behind each head, a list a head, or side by side at a desk.
    fn key(&self, keys: &[Key]) -> Vec<Item<'a>> {
        let total = |k: &Key| k.cards.iter().map(|(_, n)| n).sum::<i32>();
        if self.scroll.is_none() || self.body() == 1 {
            let list = |k: &Key| Item::one(self.counted(&k.head, Some(total(k)), &k.cards, ""));
            return keys.iter().map(list).collect();
        }
        let across = usize::try_from((self.grid.columns / KEY_SPAN).max(1)).unwrap_or(1);
        let one = |p: &mut Pen, i: usize, k: &Key| {
            let (label, body, gutter) = (self.label_type(), self.body_type(), self.grid.gutter);
            let medium = &p.faces.medium;
            let x = self.c(1 + KEY_SPAN * int(i));
            let edge = x + self.between(1, KEY_SPAN);
            let total = total(k).to_string();
            let mut y = p.label(&k.head, x, 0.0, edge - x - medium.width(&total, label.size, 0.0) - gutter);
            p.right(&total, edge, 0.0, label);
            for (card, n) in &k.cards {
                let count = n.to_string();
                p.right(&count, edge, y, self.strong());
                let room = edge - x - medium.width(&count, body.size, 0.0) - gutter;
                y += p.set(&format!("[[{card}]]"), x, y, room, body);
            }
            y
        };
        let row = |row: &[Key]| {
            Item::one(self.piece(|p| row.iter().enumerate().map(|(i, k)| one(p, i, k)).reduce(max).unwrap_or(0.0)))
        };
        keys.chunks(across).map(row).collect()
    }

    /// Small World's routes: for each card to find, each card you can reveal and the Deck's card it goes through.
    fn small_world(&self, whole: &'a Block, b: &Lookup) -> Vec<Item<'a>> {
        let Some(deck) = self.known.main.filter(|_| !b.cards.is_empty()) else {
            return vec![Item::one(self.piece(|p| self.labelled(p, &b.title, OPEN_WITH_MAIN, 0.0))).of(whole)];
        };
        let body = self.body_type();
        let each = |(i, (target, routes)): (usize, (String, Vec<lookups::Route>))| {
            let piece = self.piece(|p| {
                let mut y = 0.0;
                if i == 0 && !kotlin::is_blank(&b.title) {
                    y += self.over(p, &b.title, y);
                }
                let (above, hung) = self.kicker(p, "To find", y);
                let top = y;
                y += above;
                y += self.read(p, &format!("[[{target}]]"), y, self.strong());
                if routes.is_empty() {
                    y += self.read(p, "No card of this deck reaches it.", y, body);
                }
                for r in routes.iter().take(SMALL_WORLD_ROUTES) {
                    let words = format!("Reveal [[{}]], through [[{}]].", r.reveal, r.bridge);
                    y += self.read(p, &words, y, body);
                }
                if routes.len() > SMALL_WORLD_ROUTES {
                    y += self.over(p, &format!("and {} more ways", routes.len() - SMALL_WORLD_ROUTES), y);
                }
                max(y, top + hung)
            });
            let id = if i == 0 { b.id.clone() } else { format!("{}/{}", b.id, i + 1) };
            Item::one(piece).block(whole).id(id)
        };
        lookups::small_world(deck, &self.stats(), &b.cards).into_iter().enumerate().map(each).collect()
    }

    /// `stepperFrames(b)`: the app's, walked from the block's position, or the writer's.
    #[must_use]
    pub fn stepper_frames(&self, b: &Stepper) -> Vec<Frame> {
        if kotlin::is_blank(&b.of) {
            return b.frames.clone();
        }
        let (Some(pos), Some(extra)) = (&b.position, self.known.extra) else { return Vec::new() };
        if b.of != lookups::CANNONS {
            return Vec::new();
        }
        let stats = self.stats();
        lookups::cannons_frames(&Cannons::of(extra, &stats), pos, &b.target, &stats, &b.equation).unwrap_or_default()
    }

    /// A stepper: each frame an item.
    pub(super) fn stepper(&self, whole: &'a Block, b: &Stepper) -> Vec<Item<'a>> {
        let frames = self.stepper_frames(b);
        if frames.is_empty() {
            // With the deck known, a board whose total the Extra Deck cannot make says so; without it, how to see it.
            let words = match &b.position {
                Some(pos) if b.of == lookups::CANNONS && self.known.extra.is_some() => {
                    let n = pos.you.hand + pos.you.field() + pos.them.hand + pos.them.field();
                    format!(
                        "This board counts {n} cards in both hands and on the field, and this Extra Deck has no pair that makes {n}: [[{}]] cannot resolve here.",
                        lookups::CARD_NAME
                    )
                }
                _ => WALK_WITH_DECK.to_string(),
            };
            return vec![Item::one(self.piece(|p| self.labelled(p, &b.title, &words, 0.0))).of(whole)];
        }
        let each = |(i, f): (usize, &Frame)| {
            let gap = if i == 0 { Gap::Line } else { Gap::Two };
            Item::new(self.frame(b, i, frames.len(), f)).gap(gap).block(whole).id(frame_id(b, i))
        };
        frames.iter().enumerate().map(each).collect()
    }

    /// `frame(b, i, of, f)`: one frame's words and working, then its cards, then its board.
    #[must_use]
    #[allow(clippy::many_single_char_names)] // Kotlin's own short names.
    pub fn frame(&self, b: &Stepper, i: usize, of: usize, f: &Frame) -> Vec<Piece> {
        let (l, body) = (self.line_height(), self.body_type());
        let mut out = vec![self.piece(|p| {
            let mut y = 0.0;
            if i == 0 && !kotlin::is_blank(&b.title) {
                y += self.over(p, &b.title, y);
            }
            let (above, hung) = self.kicker(p, &format!("Step {} of {of}", i + 1), y);
            let top = y;
            y += above;
            if !kotlin::is_blank(&f.words) {
                y += self.read(p, &self.prose(&f.words), y, body);
            }
            for m in f.math.split('\n').filter(|m| !kotlin::is_blank(m)) {
                y += math(p, m, self.body_x(), y, self.ww(self.body()), body);
            }
            max(y, top + hung)
        })];
        if !f.cards.is_empty() {
            out.push(self.piece(|p| {
                let zone = self.grid.column;
                let tall = float(self.grid.lines_of(zone * CARD)) * l;
                for (at, card) in (2..=self.grid.columns).zip(&f.cards) {
                    p.printed(card, self.c(at), l, zone, false);
                    if f.lit.contains(card) {
                        p.label("New", self.c(at), l + tall, zone);
                    }
                }
                l + (tall + if f.lit.iter().any(|c| f.cards.contains(c)) { l } else { 0.0 })
            }));
        }
        if f.you.is_some() || f.them.is_some() {
            let nothing = BoardSide::default();
            let (you, them) = (f.you.as_ref().unwrap_or(&nothing), f.them.as_ref().unwrap_or(&nothing));
            let theirs = [("Their spells & traps", &them.spells), ("Their monsters", &them.monsters)];
            let yours = [("Your monsters", &you.monsters), ("Your spells & traps", &you.spells)];
            out.push(self.half(theirs, ("Their hand", them.hand), &f.lit, true));
            out.push(self.half(yours, ("Your hand", you.hand), &f.lit, false));
        }
        out
    }

    /// One side of a duel's board, a hand its count.
    fn half(&self, rows: [(&str, &Vec<String>); 2], hand: (&str, i32), lit: &[String], hand_first: bool) -> Piece {
        let (l, zone, label) = (self.line_height(), self.grid.column, self.label_type());
        self.piece(|p| {
            let held = |p: &mut Pen, y: f32| {
                let (name, n) = hand;
                p.label(name, self.c(1), y, self.between(1, 1));
                let words = if n == 1 { "1 card".to_string() } else { format!("{n} cards") };
                p.set(&words, self.c(2), y, self.w(2), self.body_type());
                max(l, p.set_height(name, self.between(1, 1), label))
            };
            let mut y = l;
            if hand_first {
                y += held(p, y);
            }
            for (k, (name, cards)) in rows.into_iter().enumerate() {
                if hand_first || k > 0 {
                    y += l;
                }
                p.label(name, self.c(1), y, zone);
                y += if cards.is_empty() {
                    max(l, p.set_height(name, zone, label))
                } else {
                    float(self.zones(p, cards, lit, y, false)) * l
                };
            }
            if !hand_first {
                y += l;
                y += held(p, y);
            }
            y
        })
    }
}

/// `frameId(b, i)`: the block's own id for its first frame.
#[must_use]
pub fn frame_id(b: &Stepper, i: usize) -> String {
    if i == 0 { b.id.clone() } else { format!("{}/frame/{}", b.id, i + 1) }
}

/// A formula set from `x` in `room`; in words when it cannot be.
fn math(p: &mut Pen, text: &str, x: f32, top: f32, room: f32, body: super::Type) -> f32 {
    match book_math::set(p, text, x, top, room) {
        Ok(Some(h)) => h,
        _ => p.set(&book_math::plain(text), x, top, room, body),
    }
}
