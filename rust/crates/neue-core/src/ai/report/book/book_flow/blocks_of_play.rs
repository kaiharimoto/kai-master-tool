//! `BookFlow`'s blocks of play: words, lessons, odds, lines, boards, matchups, hands, checklists and callouts.

use std::sync::LazyLock;

use super::{BookFlow, CHUNK, Gap, Item, ORDER, Piece, WEB, down, same};
use crate::ai::report::book::book_kinds::{FrameState, frame_states};
use crate::ai::report::book::book_marks::{self, BookMark};
use crate::ai::report::book::guide_book::{
    Block, Callout, Checklist, GuideLink, Hands, Lesson, LineBlock, Odds, Text, WrittenHand, capitalised,
};
use crate::ai::report::book::guide_facts::{self, Verdict};
use crate::ai::report::book::ink::Area;
use crate::ai::report::book::pen::{CARD, Pen, Setting, whole as int};
use crate::ai::report::reader_guide::{self, Line, Side, Step};
use crate::kotlin::{self, regex::Regex};
use crate::layout::{float, max, min};

static PARAGRAPH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\r?\n[ \t]*\r?\n", false));
static CUE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\*\*([^*\r\n]{1,80}:)\*\*\s+([\s\S]+)$", false));
static NAMED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[([^\]]+)]]", false));

impl<'a> BookFlow<'a> {
    /// `block(b, head, ordinal)`: a block's items, `ordinal` a lesson's number in its chapter.
    #[must_use]
    pub fn block(&self, b: &'a Block, ordinal: i32) -> Vec<Item<'a>> {
        self.block_in(b, &[], ordinal)
    }

    /// `block`, in a section that says `said` already.
    pub(super) fn block_in(&self, b: &'a Block, said: &[String], ordinal: i32) -> Vec<Item<'a>> {
        // The wide desk lays a block too wide for the words' columns across its ten.
        match &self.wide {
            Some(wide) if self.wide_on(b) => {
                wide.laid(b, said, ordinal).into_iter().map(|i| Item { wide: true, ..i }).collect()
            }
            _ => self.laid(b, said, ordinal),
        }
    }

    fn laid(&self, whole: &'a Block, said: &[String], ordinal: i32) -> Vec<Item<'a>> {
        match whole {
            Block::Unknown(_) | Block::Note(_) => Vec::new(),
            Block::Text(b) => self.text(whole, b),
            Block::Lesson(b) => self.lesson(whole, b, ordinal),
            Block::Odds(b) => vec![self.odds(b).of(whole)],
            Block::Line(b) => self.line(whole, b, said),
            Block::Lanes(b) => {
                let mut out = vec![self.line_head(&b.line, whole, said)];
                out.extend(self.steps(&b.line, Some(whole)));
                out
            }
            Block::Board(b) => vec![self.board(&b.up, &b.down, &[], None, Some(whole), &b.caption)],
            Block::Ledger(b) => self.matchup(whole, &b.side),
            Block::Hands(b) => self.hands(whole, b),
            Block::Checklist(b) => vec![self.checklist(whole, b, &[])],
            Block::Table(b) => vec![Item::new(self.table(b)).of(whole)],
            Block::CardNotes(b) => self.card_notes(whole, b),
            Block::Callout(b) => vec![Item::one(self.callout(b)).of(whole)],
            Block::Cells(b) => self.cells(whole, b),
            Block::Engine(b) => self.engine(whole, b),
            Block::Chart(b) => self.chart(whole, b),
            Block::Formula(b) => vec![self.formula(whole, b)],
            Block::Worked(b) => self.worked(whole, b),
            Block::Matrix(b) => self.matrix(whole, b),
            Block::Lookup(b) => self.lookup(whole, b),
            Block::Stepper(b) => self.stepper(whole, b),
            Block::Claim(b) => self.claim(whole, b),
            Block::Choice(b) => self.choice(whole, b),
            Block::Abstract(b) => vec![Item::one(self.abstract_piece(b)).of(whole)],
            Block::Objectives(b) => vec![self.objectives(whole, b, &[])],
            Block::Term(b) => vec![Item::one(self.term(b)).of(whole)],
            Block::Caption(b) => vec![Item::one(self.caption(b)).of(whole)],
            Block::Visual(b) => self.visual(whole, b),
        }
    }

    /// Words: a label above them, then each paragraph, a few lines a piece.
    fn text(&self, whole: &'a Block, t: &Text) -> Vec<Item<'a>> {
        if kotlin::is_blank(&t.text) {
            return Vec::new();
        }
        if self.hierarchy || self.reading().is_some() {
            return self.hierarchy_text(whole, t);
        }
        let mut pieces = self.paragraph(&self.refs.text(t), &t.label, 0.0);
        pieces.extend(self.links(t));
        vec![Item::new(pieces).of(whole)]
    }

    /// A block's own links, each on a line under its words, for a file: the reader has a button of its own for each.
    fn links(&self, t: &Text) -> Option<Piece> {
        let links: Vec<&GuideLink> = t.links.iter().filter(|link| link.safe()).collect();
        if links.is_empty() || self.reading().is_some() {
            return None;
        }
        let (kind, room) = (self.body_type(), self.ww(self.body()));
        Some(self.piece(|p| {
            let mut y = 0.0;
            for link in links {
                let words = format!("{} \u{2192}", link.label);
                let h = p.set(&words, self.body_x(), y, room, kind);
                let w = p.face(kind).width(&words, kind.size, 0.0).min(room);
                p.ink.tag(&format!("{WEB}{} {}", link.url, link.label), Area::new(self.body_x(), y, w, h));
                y += h;
            }
            y
        }))
    }

    /// One text's lines, a few a piece, `caption` over the first and `space` above it.
    fn paragraph(&self, text: &str, caption: &str, space: f32) -> Vec<Piece> {
        let (l, kind) = (self.line_height(), self.body_type());
        let lines = self.pen().layout(&self.prose(text), self.ww(self.body()), kind, kind.weight);
        let each = |(k, chunk): (usize, &[book_marks::MarkedLine])| {
            self.piece(|p| {
                let top = if k == 0 { space } else { 0.0 };
                let (above, hung) = if k == 0 { self.kicker(p, caption, top) } else { (0.0, 0.0) };
                for (i, line) in chunk.iter().enumerate() {
                    p.line(line, self.body_x(), top + above + down(i, l), kind, kind.weight, 0.0);
                }
                top + max(above + down(chunk.len(), l), hung)
            })
        };
        lines.chunks(CHUNK).enumerate().map(each).collect()
    }

    /// Each paragraph with its own line of space; an existing bold lead-in takes the label column at a desk.
    fn hierarchy_text(&self, whole: &'a Block, t: &Text) -> Vec<Item<'a>> {
        let mut pieces = Vec::new();
        let space = self.reading().map_or(self.line_height(), |r| r.spacing * 0.64);
        let text = self.refs.text(t);
        for (p, paragraph) in PARAGRAPH.split(&text).iter().filter(|p| !kotlin::is_blank(p)).enumerate() {
            let authored = if p == 0 { t.label.as_str() } else { "" };
            let cue = CUE.match_entire(kotlin::trim(paragraph)).filter(|_| kotlin::is_blank(authored));
            let (caption, words) = cue.as_ref().map_or((authored, paragraph.as_str()), |m| (m.group(1), m.group(2)));
            pieces.extend(self.paragraph(words, caption, if p > 0 { space } else { 0.0 }));
        }
        pieces.extend(self.links(t));
        vec![Item::new(pieces).of(whole)]
    }

    /// A lesson: its ordinal and maxim; on the next field its card's art beside its label and number.
    fn lesson(&self, whole: &'a Block, l: &Lesson, ordinal: i32) -> Vec<Item<'a>> {
        let kind = self.section_type();
        let head = self.piece(|p| {
            if ordinal > 0 {
                p.set(&ordinal.to_string(), self.c(1), 0.0, self.between(1, 1), kind);
            }
            p.set(&l.maxim, self.c(2), 0.0, self.w(2), kind)
        });
        let mut out = vec![Item::one(head).of(whole)];
        if kotlin::is_blank(&l.card) && kotlin::is_blank(&l.number) {
            return out;
        }
        let drawn = !kotlin::is_blank(&l.card) && !self.aside;
        out.push(
            Item::one(self.piece(|p| {
                let (x, art) = (if drawn { self.c(3) } else { self.c(2) }, self.between(1, 2));
                if drawn {
                    p.square(&l.card, self.c(1), 0.0, art);
                }
                let (mut y, room) = (0.0, self.width() - x);
                if !kotlin::is_blank(&l.label) {
                    y += p.label(&l.label, x, 0.0, room);
                }
                if !kotlin::is_blank(&l.number) {
                    y += p.set(&l.number, x, y, room, self.big());
                }
                max(y, if drawn { art } else { 0.0 })
            }))
            .gap(Gap::Field),
        );
        out
    }

    /// A row of odds: its chance as a percentage.
    fn chance(&self, o: &Odds, row: usize) -> String {
        let row = &o.rows[row];
        let n = if kotlin::is_blank(&row.role) { self.copies_of(&row.cards) } else { self.role_count(&row.role) };
        guide_facts::percent(guide_facts::odds(n, self.known.facts.deck_size, o.hand))
    }

    /// The odds `whole` asks for, worked out again for a hand of `hand` cards; none for another block.
    #[must_use]
    pub fn odds_of(&self, whole: &'a Block, hand: i32) -> Option<Item<'a>> {
        let Block::Odds(odds) = whole else { return None };
        Some(self.odds(&Odds { hand, ..odds.clone() }).of(whole))
    }

    /// Odds: each row its label and its cards' thumbnails, its percentage right, "Computed" under.
    #[allow(clippy::many_single_char_names)] // Kotlin's own short names.
    fn odds(&self, o: &Odds) -> Item<'a> {
        if o.rows.len() == 1 {
            return Item::one(self.odds_figure(o));
        }
        let (l, body, right) = (self.line_height(), self.body_type(), self.words_right());
        let x0 = self.body_x();
        Item::one(self.piece(|p| {
            let (above, hung) = self.kicker(p, &o.title, 0.0);
            let mut y = above;
            for (i, row) in o.rows.iter().enumerate() {
                if self.hierarchy && i > 0 {
                    y += l;
                }
                let percent = self.chance(o, i);
                let regular = &p.faces.regular;
                let room = right - x0 - regular.width(&percent, body.size, 0.0) - self.grid.gutter;
                // The row's words, then each of its cards' thumbnails, a mark with no name after it.
                let lines = p.layout(&row.label, room, body, body.weight);
                for (i, line) in lines.iter().enumerate() {
                    p.line(line, x0, y + down(i, l), body, body.weight, 0.0);
                }
                let last = lines.last().map(book_marks::MarkedLine::text).unwrap_or_default();
                let mut x = x0 + regular.width(&last, body.size, 0.0) + book_marks::GAP;
                let last_y = y + down(lines.len().saturating_sub(1), l);
                let base = p.baseline(last_y, body.size, body.weight);
                for card in self.shown_cards(o, i) {
                    let Some(m @ BookMark::Card { .. }) = self.known.marks.resolve(&card) else { continue };
                    if x + book_marks::width(&m) <= x0 + room {
                        book_marks::draw(&mut p.ink, &m, x, base, regular.cap_height(body.size));
                        x += book_marks::width(&m) + book_marks::GAP;
                    }
                }
                p.right(&percent, right, y, body);
                y += down(lines.len().max(1), l);
            }
            p.right("Computed", right, y, self.label_type());
            max(y + l, hung)
        }))
    }

    /// The cards a row of odds shows: its own, else its role's.
    fn shown_cards(&self, o: &Odds, row: usize) -> Vec<String> {
        let row = &o.rows[row];
        if !row.cards.is_empty() {
            return reader_guide::distinct(row.cards.clone());
        }
        let role = self.book.roles.iter().find(|r| kotlin::equals_ignore_case(&r.name, &row.role));
        reader_guide::distinct(role.map(|r| r.cards.iter().map(|c| c.card.clone()).collect()).unwrap_or_default())
    }

    /// One row of odds: the cover's figure, its words at column 3, its proof's word under them.
    #[allow(clippy::many_single_char_names)] // Kotlin's own short names.
    fn odds_figure(&self, o: &Odds) -> Piece {
        self.piece(|p| {
            let (x, w) = (self.c(3), self.w(3));
            let y = if kotlin::is_blank(&o.title) { 0.0 } else { p.label(&o.title, x, 0.0, w) };
            p.set(&self.chance(o, 0), self.c(1), y, self.between(1, 2), self.big());
            let h = p.set(&o.rows[0].label, x, y, w, self.body_type());
            y + h + p.label("Computed", x, y + h, w)
        })
    }

    /// A line: its name and note, each step an item, then the board it ends on.
    fn line(&self, whole: &'a Block, b: &LineBlock, said: &[String]) -> Vec<Item<'a>> {
        let mut out = vec![self.line_head(&b.line, whole, said)];
        out.extend(self.steps(&b.line, Some(whole)));
        if has_board(b) {
            out.push(self.line_board(whole, b, b.line.steps.len() - 1));
        }
        out
    }

    /// `lineBoard(b, step)`: the board after a step (from 0) of a line that has one ([`has_board`]).
    #[must_use]
    pub fn line_board(&self, whole: &'a Block, b: &LineBlock, step: usize) -> Item<'a> {
        let states = frame_states(&b.line, &*self.known.kind);
        let at = step.min(states.len() - 1);
        let f = &states[at];
        let title = format!("After step {}", at + 1);
        let new = new_after(&b.line.steps[at], f);
        self.board(&f.up, &f.down, &new, Some(&title), Some(whole), "").id(format!("{}/board", b.id))
    }

    /// A line's name, its note one line under the name's last line.
    fn line_head(&self, l: &Line, whole: &'a Block, said: &[String]) -> Item<'a> {
        let name = Some(&l.name).filter(|n| !kotlin::is_blank(n) && !said.iter().any(|t| same(t, n)));
        let note = Some(&l.note).filter(|n| !kotlin::is_blank(n) && !said.iter().any(|t| t == kotlin::trim(n)));
        let piece = self.piece(|p| {
            let kind = if self.hierarchy { self.label_type() } else { self.big() };
            let mut h = name.map_or(0.0, |name| self.read(p, name, 0.0, kind));
            if let Some(note) = note {
                if h > 0.0 && !self.hierarchy {
                    h += self.line_height();
                }
                h += self.read(p, &self.prose(note), h, self.body_type());
            }
            h
        });
        let gap = if name.is_none() && note.is_none() { Gap::None } else { Gap::Line };
        Item::one(piece).gap(gap).of(whole)
    }

    /// `steps(l, b)`: a line's steps, two lines before the other player's turn.
    #[must_use]
    pub fn steps(&self, l: &Line, b: Option<&'a Block>) -> Vec<Item<'a>> {
        let mut before = false;
        let each = |(i, s): (usize, &Step)| {
            let theirs = kotlin::equals_ignore_case(&crate::ai::take(&s.phase, 5), "Their");
            let two = i > 0 && (self.hierarchy || theirs && !before);
            before = theirs;
            let id = b.map(|b| format!("{}/step/{}", b.id(), i + 1)).unwrap_or_default();
            let step = self.step(i, s, self.w(2), self.c(2), self.c(1));
            Item { block: b, ..Item::one(step).gap(if two { Gap::Two } else { Gap::Line }).id(id) }
        };
        l.steps.iter().enumerate().map(each).collect()
    }

    /// `step(i, s, room, x, number)`: its number in column 1, its phase over its words.
    #[must_use]
    pub fn step(&self, i: usize, s: &Step, room: f32, x: f32, number: f32) -> Piece {
        self.piece(|p| {
            let kind = if self.hierarchy { self.body_type() } else { self.big() };
            p.set(&(i + 1).to_string(), number, 0.0, self.between(1, 1), kind);
            let mut y = 0.0;
            if !kotlin::is_blank(&s.phase) {
                y += p.label(&s.phase, x, 0.0, room);
            }
            y += p.set(&self.step_words(s), x, y, room, self.body_type());
            p.ink.tag(&format!("step:{i}"), Area::new(0.0, 0.0, self.width(), y));
            if !s.stopped_by.is_empty() {
                let names: Vec<String> = s.stopped_by.iter().map(|c| format!("[[{c}]]")).collect();
                let words = format!("**If {}:** {}", names.join(" or "), self.prose(&s.if_stopped));
                y += p.set(kotlin::trim(&words), x, y, room, self.body_type());
            }
            y
        })
    }

    /// `stepWords(s)`: the card in Medium with its thumbnail, then the action.
    #[must_use]
    pub fn step_words(&self, s: &Step) -> String {
        let action = self.prose(&s.action);
        if kotlin::is_blank(&s.card) { action } else { format!("**[[{}]].** {action}", s.card) }
    }

    /// `board(up, down, new, title, b, caption)`: each row a field named in column 1, its cards from the centre outward.
    #[must_use]
    pub fn board(
        &self,
        up: &[String],
        set: &[String],
        new: &[String],
        title: Option<&str>,
        b: Option<&'a Block>,
        caption: &str,
    ) -> Item<'a> {
        let (l, zone) = (self.line_height(), self.grid.column);
        let piece = self.piece(|p| {
            let mut y = title.map_or(0.0, |t| p.set(t, self.c(2), 0.0, self.w(2), self.big()) + l);
            for (k, (name, cards)) in [("Monsters", up), ("Spells & Traps", set)].into_iter().enumerate() {
                if k == 1 {
                    y += l;
                }
                p.set(name, self.c(1), y, zone, self.zone_type());
                y += float(self.zones(p, cards, new, y, k == 1)) * l;
            }
            if !kotlin::is_blank(caption) {
                y += l + p.set(caption, self.c(1), y + l, self.width(), self.body_type());
            }
            y
        });
        Item { block: b, ..Item::one(piece).gap(Gap::Field).id(b.map(Block::id).unwrap_or_default()) }
    }

    /// A row of a board: its cards in the zones from the centre outward, New under each lit; the lines it takes.
    pub(super) fn zones(&self, p: &mut Pen, cards: &[String], lit: &[String], y: f32, set: bool) -> i32 {
        let zone = self.grid.column;
        let tall = self.grid.lines_of(zone * CARD);
        let mut lines = tall;
        for (card, at) in cards.iter().zip(ORDER) {
            let x = self.c(2 + at);
            p.printed(card, x, y, zone, set);
            if lit.contains(card) {
                p.label("New", x, y + float(tall) * self.line_height(), zone);
                lines = tall + 1;
            }
        }
        lines
    }

    /// A matchup: their deck's art, "vs", their name and choke; the plan; In and Out as decklists; the why.
    fn matchup(&self, whole: &'a Block, side: &Side) -> Vec<Item<'a>> {
        let art = self.matchup_art(side).filter(|_| !self.aside);
        let (art_cols, l, body) = (self.art_columns(), self.line_height(), self.body_type());
        let x = if art.is_some() { self.c(art_cols + 1) } else { self.c(2) };
        let head = self.piece(|p| {
            let (room, wide) = (self.words_right() - x, self.between(1, art_cols));
            if let Some(art) = &art {
                p.square(art, self.c(1), 0.0, wide);
            }
            p.label("vs", x, 0.0, room);
            let mut y = l + p.set(&side.matchup, x, l, room, self.section_type());
            if !kotlin::is_blank(&side.their_choke) {
                y = max(y + l, 3.0 * l);
                y += p.label("Their choke", x, y, room);
                y += p.set(&format!("[[{}]]", side.their_choke), x, y, room, body);
            }
            max(y, if art.is_some() { wide } else { 0.0 })
        });
        let mut out = vec![Item::one(head).of(whole)];
        let said = |word: &str, text: &str| Item::one(self.piece(|p| self.labelled(p, word, &self.prose(text), 0.0)));
        if !kotlin::is_blank(&side.plan) {
            out.push(said("Plan", &side.plan));
        }
        for (word, cards, sign) in [("In", &side.side_in, "+"), ("Out", &side.side_out, "\u{2212}")] {
            if !cards.is_empty() {
                let counted = guide_facts::counted(cards);
                out.push(Item::one(self.counted(word, Some(int(cards.len())), &counted, sign)));
            }
        }
        if !kotlin::is_blank(&side.why) {
            out.push(said("Why", &side.why));
        }
        out
    }

    /// Hands: the book's own, else the ones dealt.
    fn hands(&self, whole: &'a Block, b: &Hands) -> Vec<Item<'a>> {
        let item =
            |(i, piece): (usize, Piece)| Item::one(piece).block(whole).id(if i == 0 { b.id.as_str() } else { "" });
        if !b.hands.is_empty() {
            return b.hands.iter().map(|h| self.puzzle(h, true)).enumerate().map(item).collect();
        }
        let facts = &self.known.facts;
        let dealt = facts.hands.iter().map(|hand| {
            let words = match hand.verdict {
                Verdict::Starts => format!("Starts with [[{}]].", hand.starter.as_deref().unwrap_or_default()),
                Verdict::Second => "No starter: it plays going second.".to_string(),
                Verdict::Brick => {
                    let role = facts.roles.first().map_or("starter".to_string(), |r| kotlin::lowercase(&r.name));
                    format!("No {role}. {} of hands.", guide_facts::percent(facts.brick))
                }
            };
            self.hand_piece(hand.verdict.label(), &hand.cards, &words, None)
        });
        dealt.enumerate().map(item).collect()
    }

    /// `puzzle(h, answer)`: a hand written out as a puzzle, its verdict and answer once asked.
    #[must_use]
    pub fn puzzle(&self, h: &WrittenHand, answer: bool) -> Piece {
        let name = if kotlin::is_blank(&h.verdict) { "Hand" } else { &h.verdict };
        let (words, ask) = if answer { (h.answer.as_str(), None) } else { ("", Some("What do you do with it?")) };
        self.hand_piece(name, &h.cards, words, ask)
    }

    /// A hand: its verdict or the puzzle's question, its cards five a row, its words under them.
    fn hand_piece(&self, name: &str, cards: &[String], words: &str, ask: Option<&str>) -> Piece {
        self.piece(|p| {
            let (above, hung) = self.kicker(p, &ask.map_or_else(|| capitalised(name), ToString::to_string), 0.0);
            let (mut y, zone, l) = (above, self.grid.column, self.line_height());
            let tall = self.grid.lines_of(zone * CARD);
            for (r, row) in cards.chunks(5).enumerate() {
                if r > 0 {
                    y += l;
                }
                for (j, card) in row.iter().enumerate() {
                    p.printed(card, self.c(2 + int(j)), y, zone, false);
                }
                y += float(tall) * l;
            }
            if !kotlin::is_blank(words) {
                y += p.set(&self.prose(words), self.c(2), y, self.ww(2), self.body_type());
            }
            max(y, hung)
        })
    }

    /// `checklist(b, ticks)`: each item numbered, or Done once ticked.
    #[must_use]
    pub fn checklist(&self, whole: &'a Block, b: &Checklist, ticks: &[usize]) -> Item<'a> {
        Item::one(self.numbered(Some(&b.title).filter(|t| !kotlin::is_blank(t)), &b.items, ticks)).of(whole)
    }

    /// Items numbered in column 1, their words at column 2, a line between.
    pub(super) fn numbered(&self, title: Option<&String>, items: &[String], ticks: &[usize]) -> Piece {
        self.piece(|p| {
            let mut y = title.map_or(0.0, |t| p.label(t, self.c(2), 0.0, self.w(2)));
            for (i, item) in items.iter().enumerate() {
                if ticks.contains(&i) {
                    p.label("Done", self.c(1), y, self.between(1, 1));
                } else {
                    p.set(&(i + 1).to_string(), self.c(1), y, self.between(1, 1), self.strong());
                }
                let h = p.set(&self.prose(item), self.c(2), y, self.w(2), self.body_type());
                p.ink.tag(&format!("check:{i}"), Area::new(0.0, y, self.width(), h));
                y += h + if i + 1 < items.len() { self.line_height() } else { 0.0 };
            }
            y
        })
    }

    /// `annotation(b)`: a responsive scroll's callout, its printed card and its note in a separate column.
    #[must_use]
    pub fn annotation(&self, whole: &'a Block, b: &Callout) -> Option<Item<'a>> {
        let flow = self.margin()?;
        let card_width = self.reading()?.card_width;
        let piece = flow.piece(|p| {
            let (mut top, width) = (0.0, flow.width());
            if !kotlin::is_blank(&b.card) {
                let size = min(card_width, width);
                p.printed(&b.card, 0.0, 0.0, size, false);
                top += size * CARD + 14.0;
            }
            let heading = heading(b, "\n");
            top += p.set(&heading, 0.0, top, width, Setting { gray: 0.35, ..flow.label_type().into() }) + 10.0;
            top + p.set(&self.prose(&b.text), 0.0, top, width, flow.body_type())
        });
        Some(Item::one(piece).gap(Gap::None).of(whole))
    }

    fn callout(&self, b: &Callout) -> Piece {
        let (kind, words, carded) = (b.kind_label(), self.prose(&b.text), !kotlin::is_blank(&b.card));
        self.piece(|p| {
            if let Some(reading) = self.reading().filter(|r| r.annotation.is_none() && carded) {
                let size = min(reading.card_width, self.width());
                p.printed(&b.card, 0.0, 0.0, size, false);
                let top = size * CARD + 15.0;
                return top + self.labelled(p, &kind, &words, top);
            }
            if self.hierarchy {
                return if carded { self.titled_callout(p, b, &words) } else { self.labelled(p, &kind, &words, 0.0) };
            }
            let art_cols = self.art_columns();
            let x = if carded { self.c(art_cols + 1) } else { self.body_x() };
            let room = self.words_right() - x;
            if carded {
                p.square(&b.card, self.c(1), 0.0, self.between(1, art_cols));
            }
            let mut y = p.label(&kind, x, 0.0, room);
            if carded {
                y += p.set(&b.card, x, y, room, self.strong());
            }
            y += p.set(&words, x, y, room, self.body_type());
            max(y, if carded { self.between(1, art_cols) } else { 0.0 })
        })
    }

    /// A callout about a card under a custom home: its kind and card as one title, beside the art or under it.
    fn titled_callout(&self, p: &mut Pen, b: &Callout, words: &str) -> f32 {
        let (column, hang) = (self.grid.column, self.hang());
        p.square(&b.card, self.c(1), 0.0, column);
        let below = float(self.grid.lines_of(column)) * self.line_height();
        let title = heading(b, if hang { "\n" } else { " \u{b7} " });
        let (x, top, span) = if hang { (self.c(1), below, column) } else { (self.c(2), 0.0, self.ww(2)) };
        let height = p.label(&title, x, top, span);
        p.ink.tag(&format!("card:{}", b.card), Area::new(x, top, span, height));
        let end = max(below, top + height);
        let start = if hang { 0.0 } else { end };
        max(end, start + self.read(p, words, start, self.body_type()))
    }

    /// On the wide desk a callout stands in the margin beside the block after it, else the one before, when that block is at
    /// least half its height. A run of callouts stays where it is.
    pub(super) fn marginalia(&self, items: Vec<Item<'a>>) -> Vec<Item<'a>> {
        let Some(margin) = self.margin() else { return items };
        let mut out = items;
        let mut i = 0;
        while i < out.len() {
            let alone =
                |k: Option<usize>| matches!(k.and_then(|k| out.get(k)).and_then(|n| n.block), Some(Block::Callout(_)));
            let item = &out[i];
            let Some(Block::Callout(b)) = item.block.filter(|_| !item.wide && item.side.is_none()) else {
                i += 1;
                continue;
            };
            if alone(i.checked_sub(1)) || alone(Some(i + 1)) {
                i += 1;
                continue;
            }
            let side = Item { block: item.block, ..Item::alone(margin.callout(b)).id(item.id.as_str()) };
            let takes = |k: Option<usize>| {
                k.and_then(|k| out.get(k)).is_some_and(|n| {
                    !n.wide
                        && n.side.is_none()
                        && !matches!(n.block, Some(Block::Callout(_)))
                        && n.lines() * 2 >= side.lines()
                })
            };
            if takes(Some(i + 1)) {
                let gap = item.gap;
                let next = out.remove(i + 1);
                out[i] = next.gap(gap).beside(side);
            } else if takes(i.checked_sub(1)) {
                out.remove(i);
                let before = out.remove(i - 1);
                out.insert(i - 1, before.beside(side));
            } else {
                i += 1;
            }
        }
        out
    }
}

/// A callout's kind and card, the blank one left out.
fn heading(b: &Callout, between: &str) -> String {
    let all = [b.kind_label(), b.card.clone()];
    all.into_iter().filter(|t| !kotlin::is_blank(t)).collect::<Vec<_>>().join(between)
}

/// `hasBoard(b)`: whether a line ends on a board.
#[must_use]
pub fn has_board(b: &LineBlock) -> bool {
    let l = &b.line;
    !l.steps.is_empty() && (b.frames || !l.end_board.is_empty() || !l.end_set.is_empty())
}

/// `newAfter(step, f)`: the cards a step changed that it names, its own or in its words.
#[must_use]
pub fn new_after(step: &Step, f: &FrameState) -> Vec<String> {
    let mut named = vec![step.card.clone()];
    named.extend(NAMED.find_all(&step.action).iter().map(|m| kotlin::trim(m.group(1)).to_string()));
    let is = |c: &&String| named.iter().any(|n| kotlin::equals_ignore_case(n, c));
    f.changed.iter().filter(is).cloned().collect()
}
