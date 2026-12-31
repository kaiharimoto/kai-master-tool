//! `core/ai/report/book/BookFlow.kt`: the guide laid out on the grid once: every chapter, section and block as items of
//! whole-line pieces, each a drawing from column 1's left edge and a line's top. The PDF cuts them into pages, the HTML and
//! the reader stack them in the scroll, and the slides set them in their own columns.
//!
//! Space is whole lines: one between items, two before the other player's turn, a section on the next field.
//!
//! Parity lanes: `guide-flow`, `guide-ink`.

pub mod blocks_of_play;
mod deck;
mod tables;
mod textbook;
mod words;

use std::cell::{LazyCell, OnceCell};
use std::rc::Rc;

use super::book_grid::{self, BookGrid, Type};
use super::book_kinds;
use super::book_marks::{self, BookMarks};
use super::book_notes::Mark;
use super::book_refs::{self, BookRefs};
use super::guide_book::{self, Abstract, Block, Chapter, GuideBook, Section};
use super::guide_facts::{self, GuideFacts};
use super::ink::{Drawing, Weight};
use super::pen::{Faces, Pen, Setting, count, two, whole as int};
use super::{book_glossary, key_tagline};
use crate::ai::report::reader_guide::{self, Side};
use crate::kotlin;
use crate::kotlinx::Failure;
use crate::layout::{float, max};

pub use textbook::frame_id;
pub use words::{continued, hyphen_at, same, whole};

/// `BookFlow.CHUNK`: lines of words a piece holds at most.
pub const CHUNK: usize = 6;
/// `BookFlow.GLOSSARY`: the glossary's id.
pub const GLOSSARY: &str = "glossary";
/// What the tag of a block's own link begins with: its address, which has no space in it, then a space and its words.
pub(super) const WEB: &str = "web:";
/// `BookFlow.MAX_COPIES`.
pub const MAX_COPIES: i32 = 3;
/// `BookFlow.SMALL_WORLD_ROUTES`: Small World's ways to one card, shown at most.
pub const SMALL_WORLD_ROUTES: usize = 8;
/// `BookFlow.LOOKUP_ROWS`: a lookup's rows a piece.
pub const LOOKUP_ROWS: usize = 4;
/// `BookFlow.KEY_SPAN`: the columns a head of a lookup's key takes at a desk.
pub const KEY_SPAN: i32 = 2;
/// `BookFlow.ORDER`: the zones a board fills from the centre outward.
pub const ORDER: [i32; 5] = [2, 1, 3, 0, 4];

/// `BookFlow.Scroll.Reading`: a responsive screen layout.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reading {
    /// Under a title.
    pub spacing: f32,
    /// A chapter title's size.
    pub heading: f32,
    /// The grid of the column callouts stand in.
    pub annotation: Option<BookGrid>,
    /// A callout's printed card.
    pub card_width: f32,
}

/// `BookFlow.Scroll`: the scroll's spacing.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scroll {
    /// The column words start in.
    pub body: i32,
    /// Whether a label over words hangs in column 1 beside them.
    pub hang: bool,
    /// The grid a block too wide for the words' columns lies across.
    pub wide: Option<BookGrid>,
    /// The column callouts and a formula's words stand from.
    pub margin: Option<i32>,
    /// A responsive screen layout, unset for fixed grids.
    pub reading: Option<Reading>,
}

impl Scroll {
    /// `Scroll.PHONE`.
    pub const PHONE: Self = Self { body: 1, hang: false, wide: None, margin: None, reading: None };
    /// `Scroll.DESK`.
    pub const DESK: Self = Self { body: 2, hang: true, ..Self::PHONE };
    /// `Scroll.WIDE`.
    pub const WIDE: Self = Self { wide: Some(book_grid::WIDE), margin: Some(book_grid::MARGIN_FROM), ..Self::DESK };
}

/// `BookFlow.Piece`: a piece of a page, whole lines tall.
#[derive(Debug, Clone, PartialEq)]
pub struct Piece {
    /// From column 1's left edge and a line's top.
    pub drawing: Drawing,
    /// How many lines it takes.
    pub lines: i32,
}

/// `BookFlow.Gap`: how far an item stands from the one before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gap {
    /// `NONE`.
    None,
    /// `LINE`.
    Line,
    /// `TWO`.
    Two,
    /// `FIELD`: to the next field.
    Field,
    /// `KICKER`: on the line before the next field.
    Kicker,
}

impl Gap {
    /// Its name in Kotlin.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::None => "NONE",
            Self::Line => "LINE",
            Self::Two => "TWO",
            Self::Field => "FIELD",
            Self::Kicker => "KICKER",
        }
    }
}

/// `BookFlow.Item`: pieces kept on one page when they fit one.
#[derive(Debug, Clone, PartialEq)]
pub struct Item<'a> {
    /// Its pieces.
    pub pieces: Vec<Piece>,
    /// Before it.
    pub gap: Gap,
    /// The block it draws.
    pub block: Option<&'a Block>,
    /// A block's id.
    pub id: String,
    /// Laid across the wide desk's ten columns.
    pub wide: bool,
    /// What stands in the wide desk's margin beside it.
    pub side: Option<Box<Item<'a>>>,
}

impl<'a> Item<'a> {
    pub(crate) fn new(pieces: Vec<Piece>) -> Self {
        Self { pieces, gap: Gap::Line, block: None, id: String::new(), wide: false, side: None }
    }

    /// A piece alone that stands beside another, with no gap of its own.
    #[must_use]
    pub fn alone(piece: Piece) -> Self {
        Self::one(piece).gap(Gap::None)
    }

    pub(crate) fn one(piece: Piece) -> Self {
        Self::new(vec![piece])
    }

    pub(crate) fn gap(self, gap: Gap) -> Self {
        Self { gap, ..self }
    }

    fn id(self, id: impl Into<String>) -> Self {
        Self { id: id.into(), ..self }
    }

    fn block(self, block: &'a Block) -> Self {
        Self { block: Some(block), ..self }
    }

    /// It draws `block`, and is known by its id.
    fn of(self, block: &'a Block) -> Self {
        self.block(block).id(block.id())
    }

    /// `lines`.
    #[must_use]
    pub fn lines(&self) -> i32 {
        self.pieces.iter().map(|p| p.lines).sum()
    }

    /// `beside(side)`.
    #[must_use]
    pub fn beside(self, side: Self) -> Self {
        Self { side: Some(Box::new(side)), ..self }
    }
}

/// `BookFlow.Section`.
#[derive(Debug, Clone, PartialEq)]
pub struct LaidSection<'a> {
    /// Its id.
    pub id: String,
    /// Its title.
    pub title: String,
    /// Its items, the first its title and opening.
    pub items: Vec<Item<'a>>,
}

/// `BookFlow.Chapter`.
#[derive(Debug, Clone, PartialEq)]
pub struct LaidChapter<'a> {
    /// Its id.
    pub id: String,
    /// From 1.
    pub number: i32,
    /// Its title.
    pub title: String,
    /// Its opener's items.
    pub opener: Vec<Item<'a>>,
    /// Its sections.
    pub sections: Vec<LaidSection<'a>>,
}

/// `BookFlow.Back`: a line of the contents after the chapters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Back {
    /// Its id.
    pub id: String,
    /// Its title.
    pub title: String,
    /// Its page.
    pub page: String,
}

/// `BookFlow.Named`: a count of cards and its words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named {
    /// How many.
    pub count: i32,
    /// "starters".
    pub many: String,
    /// "starter".
    pub one: String,
    /// "of the starters".
    pub of: String,
}

/// `CardKind`: a card's letter by its name, M, S or T.
pub type CardKind<'a> = Rc<dyn Fn(&str) -> Option<char> + 'a>;

/// A guide's facts, worked out once and only where the guide asks for one (`by lazy`): a stored guide may say any number of
/// copies of a card, and its facts deal them all.
pub type Facts<'a> = Rc<LazyCell<GuideFacts, Box<dyn FnOnce() -> GuideFacts + 'a>>>;

/// A guide's references with its chapters by number, and by name: each read off the book once, by the first flow that is laid
/// out with it.
pub type Refs = Rc<[OnceCell<Rc<BookRefs>>; 2]>;

/// What a guide is laid out knowing: the deck's numbers, its cards and who the names are.
#[derive(Clone)]
pub struct Known<'a> {
    /// The numbers.
    pub facts: Facts<'a>,
    /// `CardKind`: a card's letter, M, S or T.
    pub kind: CardKind<'a>,
    /// How many copies of a card the deck runs.
    pub copies: Rc<dyn Fn(&str) -> i32 + 'a>,
    /// Who the names in the words are.
    pub marks: BookMarks<'a>,
    /// The Extra Deck by name, every copy, when the deck is known.
    pub extra: Option<&'a [String]>,
    /// The Side Deck.
    pub side: Option<&'a [String]>,
    /// The main deck.
    pub main: Option<&'a [String]>,
    /// The book's references, for whoever lays the same book out again.
    pub refs: Refs,
}

/// The deck a guide is drawn for, by name, every copy: what [`Known::of`] is told.
#[derive(Debug, Clone, Copy, Default)]
pub struct Decks<'a> {
    /// The main deck.
    pub main: Option<&'a [String]>,
    /// The Extra Deck.
    pub extra: Option<&'a [String]>,
    /// The Side Deck.
    pub side: Option<&'a [String]>,
}

impl<'a> Known<'a> {
    /// What `BookFlow.of(…)` works out: the facts from the main deck or the book's roles, and a card's kind guessed where
    /// `kind` does not know it.
    #[must_use]
    pub fn of(book: &'a GuideBook, decks: Decks<'a>, kind: Option<CardKind<'a>>, marks: BookMarks<'a>) -> Self {
        let mut counts: Vec<(String, i32)> = Vec::new();
        let mut held = |name: &str, with: &dyn Fn(i32) -> i32| {
            let key = kotlin::lowercase(name);
            match counts.iter_mut().find(|(k, _)| *k == key) {
                Some((_, n)) => *n = with(*n),
                None => counts.push((key, with(0))),
            }
        };
        if let Some(main) = decks.main {
            for name in main {
                held(name, &|n| n + 1);
            }
        } else {
            for c in book.roles.iter().flat_map(|r| &r.cards) {
                held(&c.card, &|_| c.copies.max(1));
            }
        }
        let known = move |name: &str| kind.as_ref().and_then(|kind| kind(name));
        Self {
            facts: Rc::new(LazyCell::new(Box::new(move || {
                guide_facts::of(&book.roles, decks.main, &[], guide_facts::SEED)
            }))),
            kind: Rc::new(move |name| known(name).or_else(|| Some(book_kinds::guess_kind(book, name)))),
            copies: Rc::new(move |name| {
                let key = kotlin::lowercase(name);
                counts.iter().find(|(k, _)| *k == key).map_or(0, |(_, n)| *n)
            }),
            marks,
            extra: decks.extra,
            side: decks.side,
            main: decks.main,
            refs: Refs::default(),
        }
    }
}

/// `BookFlow`.
pub struct BookFlow<'a> {
    /// The faces.
    pub faces: &'a Faces,
    /// The book.
    pub book: &'a GuideBook,
    /// What it is laid out knowing.
    pub known: Known<'a>,
    /// The grid.
    pub grid: BookGrid,
    /// The slides: a lesson's or matchup's art stands beside the words, drawn by the slide.
    pub aside: bool,
    /// How the scroll lays the book out, or none for a page.
    pub scroll: Option<Scroll>,
    measure_to: i32,
    /// `refs`: the apparatus read off the book as it is drawn.
    pub refs: Rc<BookRefs>,
    /// `hierarchy`: a custom home's screen treatment.
    pub hierarchy: bool,
    wide: Option<Box<BookFlow<'a>>>,
    beside: Option<Box<BookFlow<'a>>>,
}

impl<'a> BookFlow<'a> {
    /// `BookFlow(faces, book, …)`.
    ///
    /// # Errors
    ///
    /// A block kept as it was that kotlinx cannot write.
    pub fn new(
        faces: &'a Faces,
        book: &'a GuideBook,
        known: Known<'a>,
        grid: BookGrid,
        aside: bool,
        scroll: Option<Scroll>,
    ) -> Result<Self, Failure> {
        let nested = |grid: BookGrid, scroll: Scroll| {
            Self::new(faces, book, known.clone(), grid, aside, Some(scroll)).map(|f| Some(Box::new(f)))
        };
        let reading = scroll.and_then(|s| s.reading);
        let wide = match scroll.and_then(|s| s.wide) {
            Some(g) => nested(g, Scroll::DESK)?.map(|f| Box::new(BookFlow { measure_to: 6, ..*f })),
            None => None,
        };
        let beside = match (reading.and_then(|r| r.annotation), scroll.and_then(|s| s.margin)) {
            (Some(g), _) => nested(g, Scroll::PHONE)?,
            (None, Some(_)) => nested(book_grid::MARGIN, Scroll { hang: false, ..Scroll::DESK })?,
            _ => None,
        };
        let named = reading.is_some();
        let kept = &known.refs[usize::from(named)];
        let refs = if let Some(refs) = kept.get() {
            Rc::clone(refs)
        } else {
            let read = Rc::new(BookRefs::new(book, named)?);
            Rc::clone(kept.get_or_init(|| read))
        };
        Ok(Self {
            refs,
            hierarchy: scroll.is_some() && book.home.enabled,
            measure_to: grid.columns,
            faces,
            book,
            known,
            grid,
            aside,
            scroll,
            wide,
            beside,
        })
    }

    /// `margin`: the wide desk's margin flow, for a painter's own pieces there.
    #[must_use]
    pub fn margin(&self) -> Option<&Self> {
        self.beside.as_deref()
    }

    fn reading(&self) -> Option<Reading> {
        self.scroll.and_then(|s| s.reading)
    }

    /// `gapLines(g, line)`: the whole lines an item stands from the one before when the first free line is `line`.
    #[must_use]
    pub fn gap_lines(&self, g: Gap, line: i32) -> i32 {
        if line == 1 {
            return 0;
        }
        match g {
            Gap::Field | Gap::Kicker if self.scroll.is_some() => 2,
            _ => before(&self.grid, g, line),
        }
    }

    /// `pen`: words set with this flow's names and references.
    #[must_use]
    pub fn pen(&self) -> Pen<'_> {
        let mut pen = Pen::new(self.faces, &self.book.title, self.grid);
        pen.marks = self.known.marks.with_refs(&*self.refs);
        pen
    }

    /// Body words as drawn: the glossary's symbols marked.
    fn prose(&self, text: &str) -> String {
        self.known.marks.body(text)
    }

    fn label_type(&self) -> Type {
        self.grid.scale.label
    }

    /// The name of a zone of a board: a label whose words are the app's own, and stand whole in the narrowest column.
    fn zone_type(&self) -> Setting {
        Setting::from(self.label_type()).uncut()
    }

    fn body_type(&self) -> Type {
        self.grid.scale.body
    }

    fn big(&self) -> Type {
        self.grid.scale.big
    }

    /// The body's words in Medium.
    fn strong(&self) -> Setting {
        Setting::from(self.body_type()).in_face(Weight::Medium)
    }

    fn line_height(&self) -> f32 {
        self.grid.line()
    }

    fn section_type(&self) -> Type {
        let body = self.body_type();
        if self.reading().is_some() {
            Type { size: body.size * 1.14, weight: Weight::Medium, ..body }
        } else if self.hierarchy {
            Type { weight: Weight::Medium, ..body }
        } else {
            self.big()
        }
    }

    /// Column `n`'s left edge in a block's drawing.
    fn c(&self, n: i32) -> f32 {
        self.grid.col(n)
    }

    /// The width from column `from` to column `to`.
    fn between(&self, from: i32, to: i32) -> f32 {
        self.grid.span(to - from + 1)
    }

    /// The width from column `from` to the grid's last.
    fn w(&self, from: i32) -> f32 {
        self.between(from, self.grid.columns)
    }

    /// Words' width from column `from` to the measure's last column.
    fn ww(&self, from: i32) -> f32 {
        self.between(from, self.measure_to)
    }

    /// The right edge words keep to.
    fn words_right(&self) -> f32 {
        self.c(self.measure_to) + self.grid.column
    }

    /// `body`: the column words start in.
    #[must_use]
    pub fn body(&self) -> i32 {
        self.scroll.map_or(2, |s| s.body)
    }

    /// `bodyX`.
    #[must_use]
    pub fn body_x(&self) -> f32 {
        self.c(self.body())
    }

    fn hang(&self) -> bool {
        self.scroll.is_some_and(|s| s.hang)
    }

    /// `width`: every drawing's width.
    #[must_use]
    pub fn width(&self) -> f32 {
        self.grid.span(self.grid.columns)
    }

    /// The columns a picture beside words takes: the scroll's is a column's square.
    fn art_columns(&self) -> i32 {
        if self.scroll.is_some() { 1 } else { 2 }
    }

    /// Words from the body's column, in the measure.
    fn read(&self, pen: &mut Pen, words: &str, top: f32, how: impl Into<Setting>) -> f32 {
        pen.set(words, self.body_x(), top, self.ww(self.body()), how)
    }

    /// A label over the body's words.
    fn over(&self, pen: &mut Pen, words: &str, top: f32) -> f32 {
        pen.label(words, self.body_x(), top, self.ww(self.body()))
    }

    /// `labelled(label, words, top)`: a label over words, or hung in column 1 beside their first line.
    fn labelled(&self, pen: &mut Pen, label: &str, words: &str, top: f32) -> f32 {
        let body = self.body_type();
        if kotlin::is_blank(label) {
            return self.read(pen, words, top, body);
        }
        if self.hang() {
            let hung = pen.label(label, self.c(1), top, self.between(1, 1));
            return max(hung, pen.set(words, self.c(2), top, self.ww(2), body));
        }
        let h = self.over(pen, label, top);
        h + self.read(pen, words, top + h, body)
    }

    /// `kicker(label, top)`: the label's height above what follows it, and its height beside it.
    fn kicker(&self, pen: &mut Pen, label: &str, top: f32) -> (f32, f32) {
        if kotlin::is_blank(label) {
            return (0.0, 0.0);
        }
        if self.hang() {
            return (0.0, pen.label(label, self.c(1), top, self.between(1, 1)));
        }
        (self.over(pen, label, top), 0.0)
    }

    /// `piece { … }`: a drawing of whole lines.
    fn piece(&self, draw: impl FnOnce(&mut Pen) -> f32) -> Piece {
        let mut drawing = self.pen().record(self.width(), draw);
        let lines = self.grid.lines_of(drawing.height);
        if self.reading().is_none() {
            drawing.height = float(lines) * self.line_height();
        }
        Piece { drawing, lines }
    }

    // ---- the book ------------------------------------------------------------------------------------------------------

    /// `chapters()`: every chapter of the book.
    #[must_use]
    pub fn chapters(&self) -> Vec<LaidChapter<'a>> {
        self.book.chapters.iter().enumerate().map(|(ci, c)| self.chapter(ci, c)).collect()
    }

    /// `chapter(ci, c)`.
    #[must_use]
    pub fn chapter(&self, ci: usize, c: &'a Chapter) -> LaidChapter<'a> {
        let mut opener = vec![Item::one(self.piece(|p| self.opening(p, ci, c))).gap(Gap::None).id(c.id.as_str())];
        if let Some((block, a)) = opener_abstract(c) {
            opener.push(Item::one(self.abstract_piece(a)).of(block));
        }
        opener.extend(self.field(c));
        let mut lessons = 0;
        let mut sections = Vec::new();
        for (si, s) in c.sections.iter().enumerate() {
            let ordinal = if matches!(s.blocks.0.first(), Some(Block::Lesson(_))) {
                lessons += 1;
                lessons
            } else {
                0
            };
            sections.push(self.section(si, c, s, ordinal));
        }
        LaidChapter { id: c.id.clone(), number: int(ci) + 1, title: c.title.clone(), opener, sections }
    }

    /// A chapter's number and title, its summary under them.
    fn opening(&self, p: &mut Pen, ci: usize, c: &Chapter) -> f32 {
        let (l, body, number) = (self.line_height(), self.body_type(), two(int(ci) + 1));
        let reading = self.reading();
        let mut h = if let Some(r) = reading {
            let lead = r.heading * 1.08;
            let title = Type { size: r.heading, lead, weight: Weight::Medium, wrap_lead: lead };
            let small = Type { size: title.size * 0.55, weight: Weight::Regular, ..title };
            let indent = p.faces.regular.width(&number, small.size, 0.0) + title.size * 0.65;
            let y = p.baseline(0.0, title.size, title.weight) - p.baseline(0.0, small.size, small.weight);
            p.set(&number, 0.0, y, indent, Setting { gray: 0.35, ..small.into() });
            let room = self.width() - indent;
            let lines = p.line_count(&c.title, room, title).max(1);
            p.set(&c.title, indent, 0.0, room, title);
            float(lines) * title.lead
        } else {
            p.set(&number, self.c(1), 0.0, self.between(1, 1), self.big());
            p.set(&c.title, self.c(2), 0.0, self.w(2), self.big())
        };
        // Each one line under what stands above it, however many lines that took.
        let col = if self.hierarchy || reading.is_some() { self.body() } else { 2 };
        if !kotlin::is_blank(&c.summary) {
            h += reading.map_or(l, |r| r.spacing);
            h += p.set(&c.summary, self.c(col), h, self.w(col), body);
        }
        if !c.written() {
            h += l;
            h += p.set("Not written yet.", self.c(2), h, self.w(2), body);
        }
        h
    }

    /// "The field": a chapter's matchups listed on its opener.
    fn field(&self, c: &'a Chapter) -> Vec<Item<'a>> {
        let sides: Vec<&Side> = c
            .blocks()
            .filter_map(|b| match b {
                Block::Ledger(b) => Some(&b.side),
                _ => None,
            })
            .collect();
        if sides.is_empty() {
            return Vec::new();
        }
        let l = self.line_height();
        let head = self.piece(|p| {
            p.label("The field", self.c(1), 0.0, self.between(1, 3));
            p.right("Side", self.width(), 0.0, self.label_type());
            l
        });
        let mut out = vec![Item::one(head).gap(Gap::Kicker)];
        let gap = if self.scroll.is_some() { Gap::Line } else { Gap::None };
        out.extend(sides.iter().map(|side| Item::one(self.piece(|p| self.field_row(p, side))).gap(gap)));
        out
    }

    /// A matchup's row of the field: its deck's art, name, side counts and plan.
    fn field_row(&self, p: &mut Pen, side: &Side) -> f32 {
        let (art_cols, body, right) = (self.art_columns(), self.body_type(), self.words_right());
        let art = self.matchup_art(side);
        if let Some(art) = &art {
            p.square(art, self.c(1), 0.0, self.between(1, art_cols));
        }
        let x = if art.is_some() { self.c(art_cols + 1) } else { self.c(2) };
        let counts = format!("+{} \u{2212}{}", side.side_in.len(), side.side_out.len());
        // The name may wrap: the plan stands under its last line, never over it.
        let room = right - x - p.faces.medium.width(&counts, body.size, 0.0) - self.grid.gutter;
        let name = p.set(&side.matchup, x, 0.0, room, self.strong());
        p.right(&counts, right, 0.0, body);
        let words =
            if kotlin::is_blank(&side.plan) { 0.0 } else { p.set(&self.prose(&side.plan), x, name, right - x, body) };
        let art_lines = if art.is_some() { self.grid.lines_of(self.between(1, art_cols)) } else { 0 };
        let said = self.grid.lines_of(name + words);
        let lines = if self.scroll.is_some() {
            art_lines.max(said)
        } else {
            // A page keeps the field's rhythm: a row ends where the next field begins, a line at least under its words.
            let step = self.grid.field_lines + 1;
            let need = art_lines.max(said + 1).max(step);
            (need + step - 1) / step * step
        };
        float(lines) * self.line_height()
    }

    /// `section(ci, si, c, s, ordinal)`.
    #[must_use]
    pub fn section(&self, si: usize, c: &'a Chapter, s: &'a Section, ordinal: i32) -> LaidSection<'a> {
        let blocks = &s.blocks.0;
        let mut items: Vec<Item<'a>> = Vec::new();
        let first = blocks.iter().position(|b| !matches!(b, Block::Unknown(_)));
        let own_head = first.is_some_and(|i| match &blocks[i] {
            Block::Lesson(_) | Block::Ledger(_) => true,
            Block::Line(b) => !self.hierarchy && same(&b.line.name, &s.title),
            _ => false,
        });
        if !own_head {
            let title = self.piece(|p| self.read(p, &s.title, 0.0, self.section_type()));
            items.push(Item::one(title).gap(Gap::Field).id(s.id.as_str()));
        }
        // What the section says already, a line under it need not say again.
        let texts = blocks.iter().filter_map(|b| match b {
            Block::Text(b) => Some(kotlin::trim(&b.text).to_string()),
            _ => None,
        });
        let said: Vec<String> = std::iter::once(kotlin::trim(&s.title).to_string()).chain(texts).collect();
        let on_opener = si == 0 && opener_abstract(c).is_some();
        for (bi, b) in blocks.iter().enumerate() {
            if on_opener && bi == 0 {
                continue;
            }
            let laid = self.block_in(b, &said, if Some(bi) == first { ordinal } else { 0 });
            for (k, item) in laid.into_iter().enumerate() {
                let topic = self.hierarchy && k == 0 && bi > 0 && new_topic(&blocks[bi - 1], b);
                items.push(if bi == 0 && k == 0 && own_head {
                    // A section starts on a field; its first item is its head when it has no title of its own.
                    let id = if kotlin::is_blank(&item.id) { s.id.clone() } else { item.id };
                    Item { gap: Gap::Field, id, wide: false, side: None, ..item }
                } else if topic && item.lines() > 0 {
                    item.gap(Gap::Two)
                } else {
                    item
                });
            }
        }
        items.extend(self.notes_item(blocks));
        let still = self.hierarchy || self.reading().is_some();
        LaidSection {
            id: s.id.clone(),
            title: s.title.clone(),
            items: if still { items } else { self.marginalia(items) },
        }
    }

    // ---- the front page ------------------------------------------------------------------------------------------------

    /// `coverTop(cover)`: the deck's art, "A guide to the deck", the title and the big idea.
    #[must_use]
    pub fn cover_top(&self, cover: Option<&str>) -> Piece {
        self.piece(|p| {
            let (x, l) = (if cover.is_some() { self.c(3) } else { self.c(1) }, self.line_height());
            let (room, art) = (self.width() - x, self.between(1, 2));
            if let Some(cover) = cover {
                p.square(cover, self.c(1), 0.0, art);
            }
            let mut y = p.label("A guide to the deck", x, 0.0, room);
            y += p.set(&self.book.title, x, y, room, self.big());
            if !kotlin::is_blank(&self.book.big_idea) {
                y = max(y + l, 3.0 * l);
                y += p.set(&self.book.big_idea, x, y, room, self.body_type());
            }
            max(y, if cover.is_some() { art } else { 0.0 })
        })
    }

    /// `coverFigure()`: a figure with its caption, or a line of text across the cover.
    #[must_use]
    pub fn cover_figure(&self) -> Option<Piece> {
        let key_tagline::Display { value, text, computed } = self.book.key_tagline.resolve(&self.known.facts)?;
        let regular = &self.faces.regular;
        let wrapped = |text: &str, room: f32, size: f32| {
            words::wrapped_words(text, &|t| regular.width(t, size, 0.0) <= room).join("\n")
        };
        Some(self.piece(|p| {
            let (big, body) = (self.big(), self.body_type());
            let top = p.label("Key tagline", self.c(1), 0.0, self.width());
            let two = self.between(1, 2);
            let beside = !value.is_empty() && regular.width(&value, big.size, 0.0) <= two;
            let room = if beside { two } else { self.width() };
            let figure = p.set(&wrapped(&value, room, big.size), self.c(1), top, room, big);
            let col = if beside { 3 } else { 1 };
            let at = if beside { top } else { top + figure };
            let (x, w) = (self.c(col), self.w(col));
            let end = at + p.set(&wrapped(&text, w, body.size), x, at, w, body);
            max(top + figure, end + if computed { p.label("Computed", x, end, w) } else { 0.0 })
        }))
    }

    /// `contents(chapters, back, page)`: each chapter's number, its whole title and its page, then the back matter. A heading over several
    /// chapters stands above the first of them, and again where they go on over another page.
    pub fn contents(&self, chapters: &[Chapter], back: &[Back], page: &dyn Fn(&Chapter) -> String) -> Piece {
        self.piece(|p| {
            let (mut y, l) = (0.0, self.line_height());
            for (i, ch) in chapters.iter().enumerate() {
                if !kotlin::is_blank(&ch.part) && (i == 0 || chapters[i - 1].part != ch.part) {
                    y += if i > 0 { l } else { 0.0 };
                    y += p.label(&ch.part, self.c(1), y, self.width());
                }
                let at = self.book.chapters.iter().position(|c| c == ch).unwrap_or(i);
                p.set(&two(int(at) + 1), self.c(1), y, self.between(1, 1), self.strong());
                y += self.contents_line(p, &ch.id, &ch.title, &page(ch), y);
            }
            for b in back {
                y += self.contents_line(p, &b.id, &b.title, &b.page, y);
            }
            y
        })
    }

    fn contents_line(&self, p: &mut Pen, id: &str, title: &str, page: &str, y: f32) -> f32 {
        let body = self.body_type();
        let h = max(self.line_height(), p.set(title, self.c(2), y, self.between(2, 5), body));
        p.right(page, self.width(), y, body);
        p.ink.tag(&format!("chapter:{id}"), super::ink::Area::new(0.0, y, self.width(), h));
        h
    }

    /// `contentsParts(chapters, back, room)`: the chapters cut into runs whose contents take at most `room` lines, and
    /// whether the back matter fits after the last.
    #[must_use]
    pub fn contents_parts<'c>(&self, chapters: &'c [Chapter], back: &[Back], room: i32) -> (Vec<&'c [Chapter]>, bool) {
        let nothing = |_: &Chapter| String::new();
        let mut parts: Vec<&[Chapter]> = Vec::new();
        let mut rest = chapters;
        while !rest.is_empty() {
            let mut n = rest.len();
            while n > 1 && self.contents(&rest[..n], &[], &nothing).lines > room {
                n -= 1;
            }
            let (part, after) = rest.split_at(n);
            parts.push(part);
            rest = after;
        }
        let fits =
            !back.is_empty() && parts.last().is_some_and(|last| self.contents(last, back, &nothing).lines <= room);
        (parts, fits)
    }

    /// `back(page)`: the back matter the contents list.
    #[must_use]
    pub fn back(&self, page: &dyn Fn(&str) -> String) -> Vec<Back> {
        if !self.refs.has_glossary() {
            return Vec::new();
        }
        vec![Back { id: GLOSSARY.to_string(), title: "Glossary".to_string(), page: page(GLOSSARY) }]
    }

    /// `coverHead()`: the subtitle, a part after its first middle dot from column 4.
    #[must_use]
    pub fn cover_head(&self) -> Piece {
        self.piece(|p| {
            let subtitle = &self.book.subtitle;
            let h = match subtitle.split_once(" \u{b7} ") {
                Some((left, right)) => {
                    max(p.label(left, self.c(1), 0.0, self.between(1, 3)), p.label(right, self.c(4), 0.0, self.w(4)))
                }
                None => p.label(subtitle, self.c(1), 0.0, self.width()),
            };
            max(h, self.line_height())
        })
    }

    /// `runningHead(number, name, folio)`.
    #[must_use]
    pub fn running_head(&self, number: Option<i32>, name: &str, folio: &str) -> Piece {
        self.piece(|p| {
            let (label, room) = (self.label_type(), self.between(2, 5));
            if let Some(n) = number {
                p.label(&two(n), self.c(1), 0.0, self.between(1, 1));
            }
            if !kotlin::is_blank(name) {
                // Cut where it still reads whole.
                let cut = whole(name, &|t| p.line_count(t, room, label) <= 1);
                p.set(&cut, self.c(2), 0.0, room, Setting::from(label).at_most(1));
            }
            if !kotlin::is_blank(folio) {
                p.right(folio, self.width(), 0.0, label);
            }
            self.line_height()
        })
    }

    /// `labelPiece(text, col)`: a label alone.
    #[must_use]
    pub fn label_piece(&self, text: &str, col: i32) -> Piece {
        self.piece(|p| p.label(text, self.c(col), 0.0, self.words_right() - self.c(col)))
    }

    /// `wordsPiece(text, col, body)`: words at 16/24, the glossary's symbols marked when they are the book's.
    #[must_use]
    pub fn words_piece(&self, text: &str, col: i32, body: bool) -> Piece {
        let text = if body { self.prose(text) } else { text.to_string() };
        self.piece(|p| p.set(&text, self.c(col), 0.0, self.words_right() - self.c(col), self.body_type()))
    }

    /// `matchupArt(side)`: a deck's cover, else their key card, else none.
    #[must_use]
    pub fn matchup_art(&self, side: &Side) -> Option<String> {
        if let Some(book_marks::BookMark::Deck { cover, .. }) = self.known.marks.deck_in(&side.matchup) {
            return Some(cover);
        }
        Some(side.their_choke.clone()).filter(|c| !kotlin::is_blank(c))
    }

    /// `glossary()`: every term the book defines and every one of the glossary's symbols its words use, in the alphabet's
    /// order; nothing for a book that defines none.
    #[must_use]
    pub fn glossary(&self) -> Vec<Item<'a>> {
        if !self.refs.has_glossary() {
            return Vec::new();
        }
        let own = self.refs.terms.iter().map(|t| {
            let id = book_refs::glossary_id(&guide_book::slug(&t.term));
            (t.term.clone(), t.term.clone(), self.prose(&t.definition), id)
        });
        let mut all: Vec<(String, String, String, String)> = own.collect();
        for t in self.used_symbols() {
            let name = t.names[0];
            if !self.refs.terms.iter().any(|o| kotlin::equals_ignore_case(&o.term, name)) {
                all.push((name.to_string(), format!("[[{name}]]"), t.definition.to_string(), String::new()));
            }
        }
        all.sort_by(|a, b| kotlin::compare(&kotlin::lowercase(&a.0), &kotlin::lowercase(&b.0)));
        let head = self.piece(|p| self.read(p, "Glossary", 0.0, self.big()));
        let mut out = vec![Item::one(head).gap(Gap::None).id(GLOSSARY)];
        out.extend(all.into_iter().map(|(_, name, definition, id)| {
            Item::one(self.piece(|p| {
                let h = self.read(p, &name, 0.0, self.strong());
                h + self.read(p, &definition, h, self.body_type())
            }))
            .id(id)
        }));
        out
    }

    /// The glossary's terms the book's words use, by its own marking of them.
    fn used_symbols(&self) -> Vec<&'static book_glossary::GlossaryTerm> {
        let texts = self.book.blocks().filter_map(|b| match b {
            Block::Text(b) => Some(book_glossary::marked(&b.text)),
            _ => None,
        });
        let words = kotlin::lowercase(&texts.collect::<Vec<_>>().join("\n"));
        let used = |n: &&str| words.contains(&kotlin::lowercase(&format!("[[{n}]]")));
        book_glossary::TERMS.iter().filter(|t| t.names.iter().any(&used)).collect()
    }

    /// `limitOf(card)`: the copies a deck may run.
    #[must_use]
    pub fn limit_of(&self, card: &str) -> i32 {
        self.known.marks.stats_of(card).map_or(MAX_COPIES, |s| s.limit).clamp(0, MAX_COPIES)
    }

    /// A role's cards: how many the deck runs.
    fn role_count(&self, role: &str) -> i32 {
        let known = self.known.facts.roles.iter().find(|r| kotlin::equals_ignore_case(&r.name, role));
        known.map_or(0, |r| r.count)
    }

    /// Each card once, all their copies.
    fn copies_of(&self, cards: &[String]) -> i32 {
        reader_guide::distinct(cards.to_vec()).iter().map(|c| (self.known.copies)(c)).sum()
    }

    /// `countOf(role, cards)`: how many cards a role or a list of cards is, and what to call them in a sentence.
    #[must_use]
    pub fn count_of(&self, role: &str, cards: &[String]) -> Named {
        if kotlin::is_blank(role) {
            let names = reader_guide::distinct(cards.to_vec());
            let either = names.join(" or ");
            return Named { count: self.copies_of(cards), many: names.join(" and "), one: either.clone(), of: either };
        }
        let (n, low) = (self.role_count(role), kotlin::lowercase(kotlin::trim(role)));
        if low.ends_with('s') {
            return Named { count: n, one: guide_facts::singular(&low), of: format!("of the {low}"), many: low };
        }
        Named { count: n, many: format!("{low} cards"), one: format!("{low} card"), of: format!("of the {low} cards") }
    }
}

/// `openerAbstract(c)`: a chapter's abstract when it is the first thing the chapter holds.
#[must_use]
pub fn opener_abstract(c: &Chapter) -> Option<(&Block, &Abstract)> {
    match c.sections.first()?.blocks.0.first()? {
        block @ Block::Abstract(a) => Some((block, a)),
        _ => None,
    }
}

/// The whole lines a page puts before an item when its first free line is `line`.
pub(crate) fn before(grid: &BookGrid, g: Gap, line: i32) -> i32 {
    match g {
        Gap::None => 0,
        Gap::Line => 1,
        Gap::Two => 2,
        Gap::Field => grid.next_field(line + 1) - line,
        Gap::Kicker => grid.next_field(line + 2) - 1 - line,
    }
}

/// An item with the person's marks on its block: "Highlighted" above it, "Your note" and their words under it.
pub(crate) fn noted<'i>(flow: &BookFlow, item: &Item<'i>, mark: &Mark) -> Vec<Item<'i>> {
    let mut out = Vec::new();
    if mark.highlight {
        out.push(Item::one(flow.label_piece("Highlighted", flow.body())).gap(item.gap));
        out.push(item.clone().gap(Gap::None));
    } else {
        out.push(item.clone());
    }
    if !kotlin::is_blank(&mark.note) {
        let label = flow.label_piece("Your note", flow.body());
        out.push(Item::new(vec![label, flow.words_piece(&mark.note, flow.body(), true)]));
    }
    out
}

/// Whether a block begins a topic of its own after `before`, under a custom home's hierarchy.
fn new_topic(before: &Block, b: &Block) -> bool {
    let titled = match b {
        Block::Callout(_) | Block::Line(_) => true,
        Block::Text(b) => !kotlin::is_blank(&b.label),
        Block::Checklist(b) => !kotlin::is_blank(&b.title),
        Block::Odds(b) => !kotlin::is_blank(&b.title),
        _ => false,
    };
    titled || matches!(before, Block::Callout(_))
}

/// `n` lines of `lead`, for the `n`th from 0.
fn down(n: usize, lead: f32) -> f32 {
    count(n) * lead
}
