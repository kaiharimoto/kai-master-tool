//! The reader's list as it is laid out for one width: its rows, how tall each is, and what is made for them as they are
//! shown. A row's height is worked out once and again only when something in it changes, so a long guide costs no more to
//! scroll than a short one.

use std::cell::{LazyCell, OnceCell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;

use neue_core::ai::report::book::book_flow::{BookFlow, Decks as Zones, Known, Refs, Scroll};
use neue_core::ai::report::book::book_grid::BookGrid;
use neue_core::ai::report::book::book_marks::BookMarks;
use neue_core::ai::report::book::book_notes::BookNotes;
use neue_core::ai::report::book::guide_aloud::Heard;
use neue_core::ai::report::book::guide_book::GuideBook;
use neue_core::ai::report::book::guide_facts::GuideFacts;
use neue_core::ai::report::book::ink::Drawing;
use neue_core::ai::report::book::lookups::CardStats;
use neue_core::ai::report::book::pen::Faces;
use neue_core::kotlin;
use neue_core::model::card::{Card, CardCategory};

use super::contents::Decks;
use super::home::HomeCover;
use super::layout::ReaderLayout;
use super::rows::{self, At, Laid, Row};

/// What a guide is laid out from.
pub struct Source {
    /// The guide.
    pub book: Rc<GuideBook>,
    /// Its deck as it is now, by name.
    pub decks: Decks,
    /// The kept decks' cover cards, by the deck's name in lower case.
    pub covers: HashMap<String, String>,
    /// The deck's numbers, which no width changes: worked out the first time something shows one.
    pub facts: OnceCell<GuideFacts>,
    /// The guide's references, read off it once as well.
    pub refs: Refs,
}

/// A width's layout and the grid and spacing of the cover in it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shape {
    /// The chapters' layout.
    pub lay: ReaderLayout,
    /// The cover's grid.
    pub cover: BookGrid,
    /// How the cover is spaced.
    pub scroll: Scroll,
}

/// The two flows a guide is drawn by, each made the first time something needs it and gone with the frame.
pub struct Flows<'a> {
    source: &'a Source,
    /// The person's marks, for whoever has the guide read to them.
    pub(super) notes: &'a BookNotes,
    faces: &'a Faces,
    marks: BookMarks<'a>,
    kind: &'a dyn Fn(&str) -> Option<char>,
    shape: Shape,
    chapters: OnceCell<Option<BookFlow<'a>>>,
    cover: OnceCell<Option<BookFlow<'a>>>,
}

impl<'a> Flows<'a> {
    fn flow(&self, grid: BookGrid, scroll: Scroll) -> Option<BookFlow<'a>> {
        let Decks { main, extra, side } = &self.source.decks;
        let zones = Zones { main: main.as_deref(), extra: extra.as_deref(), side: side.as_deref() };
        let kind = self.kind;
        let mut known = Known::of(&self.source.book, zones, Some(Rc::new(kind)), self.marks);
        let (kept, reads) = (&self.source.facts, Rc::clone(&known.facts));
        known.facts = Rc::new(LazyCell::new(Box::new(move || kept.get_or_init(|| (**reads).clone()).clone())));
        known.refs = Rc::clone(&self.source.refs);
        BookFlow::new(self.faces, &self.source.book, known, grid, false, Some(scroll)).ok()
    }

    /// The chapters'; none for a guide with something in it that cannot be laid out.
    pub fn chapters(&self) -> Option<&BookFlow<'a>> {
        self.chapters.get_or_init(|| self.flow(self.shape.lay.grid, self.shape.lay.scroll)).as_ref()
    }

    /// The cover's.
    pub fn cover(&self) -> Option<&BookFlow<'a>> {
        self.cover.get_or_init(|| self.flow(self.shape.cover, self.shape.scroll)).as_ref()
    }
}

/// `AiDocs.stats(card, limits)`.
pub fn stats(card: &Card, limit: usize) -> CardStats {
    CardStats {
        frame: card.frame_type.clone(),
        level: card.level,
        race: card.race.clone(),
        attribute: Some(card.attribute.name().to_string()),
        atk: card.atk,
        def: card.def,
        limit: i32::try_from(limit).unwrap_or(3),
    }
}

/// `AiDocs.kind`: a card's letter.
pub fn letter(card: &Card) -> Option<char> {
    match card.category() {
        CardCategory::Monster => Some('M'),
        CardCategory::Spell => Some('S'),
        CardCategory::Trap => Some('T'),
        CardCategory::Other => None,
    }
}

/// `shape`'s flows of `source` handed to `with`. `card` is who a name is, and `limit` how many copies of it are let in.
pub fn flowing<R>(
    source: &Source,
    faces: &Faces,
    notes: &BookNotes,
    shape: &Shape,
    card: &dyn Fn(&str) -> Option<Card>,
    limit: &dyn Fn(&Card) -> usize,
    with: impl FnOnce(&Flows<'_>) -> R,
) -> R {
    let name = |n: &str| card(n).map(|c| c.name);
    let deck = |n: &str| source.covers.get(&kotlin::lowercase(n)).cloned();
    let frame = |n: &str| card(n).map(|c| c.frame_type);
    let stats = |n: &str| card(n).map(|c| stats(&c, limit(&c)));
    let kind = |n: &str| card(n).as_ref().and_then(letter);
    let marks = BookMarks {
        card: Some(&name),
        deck: Some(&deck),
        terms: true,
        frame: Some(&frame),
        stats: Some(&stats),
        refs: None,
    };
    with(&Flows {
        source,
        notes,
        faces,
        marks,
        kind: &kind,
        shape: *shape,
        chapters: OnceCell::new(),
        cover: OnceCell::new(),
    })
}

/// The list at one width.
pub struct List {
    /// What it is laid out for.
    pub shape: Shape,
    /// Its rows, the cover's first.
    pub rows: Vec<Row>,
    /// The first chapter's first row.
    pub first_chapter: Option<usize>,
    /// Whether the guide has a glossary.
    pub glossary: bool,
    /// Where the words start, in points.
    pub body_x: f32,
    /// How wide they are.
    pub width: f32,
    /// Whether the cover is a custom home's.
    pub hierarchy: bool,
    /// How tall each row is, those worked out.
    tall: RefCell<Vec<Option<i32>>>,
    /// Each row's top, and the end after the last; empty while a height is not worked out.
    tops: RefCell<Rc<Vec<i32>>>,
    /// Pictures made as they are first shown: a running head, a note, a board after a step.
    made: RefCell<HashMap<String, Option<Rc<Drawing>>>>,
    /// A custom home's cover, and whether it was made with its art.
    home: RefCell<Option<(bool, Rc<HomeCover>)>>,
    /// What a screen reader is told of its rows, made as they are first told and while one listens alone.
    pub(super) heard: RefCell<HashMap<String, Rc<Vec<Heard>>>>,
}

impl List {
    /// `source` in `flows`' shape. `fitted` says whether the deck has groups, `only` one chapter for a sheet.
    pub fn new(
        flows: &Flows<'_>,
        fitted: Option<bool>,
        knows: &dyn Fn(&str) -> bool,
        only: Option<i32>,
    ) -> Option<Self> {
        let (flow, cover) = (flows.chapters()?, flows.cover()?);
        let rows = rows::rows_of(flow, cover, fitted, knows, only);
        Some(List {
            shape: flows.shape,
            first_chapter: rows.iter().position(|r| r.chapter == 0),
            glossary: flow.refs.has_glossary(),
            body_x: flow.body_x(),
            width: flow.width(),
            hierarchy: flow.hierarchy,
            tall: RefCell::new(vec![None; rows.len()]),
            tops: RefCell::default(),
            made: RefCell::default(),
            home: RefCell::default(),
            heard: RefCell::default(),
            rows,
        })
    }

    /// The rows changed: every height is worked out again.
    pub fn keep_only(&mut self, rows: Vec<Row>) {
        self.tall = RefCell::new(vec![None; rows.len()]);
        self.tops = RefCell::default();
        self.first_chapter = rows.iter().position(|r| r.chapter == 0);
        self.rows = rows;
    }

    /// Each row's top and, last, where the list ends. `measured` is how tall a row is.
    pub fn tops(&self, measured: impl Fn(usize) -> i32) -> Rc<Vec<i32>> {
        let kept = Rc::clone(&self.tops.borrow());
        if kept.len() == self.rows.len() + 1 {
            return kept;
        }
        let (mut at, mut tops) = (0, Vec::with_capacity(self.rows.len() + 1));
        for i in 0..self.rows.len() {
            tops.push(at);
            let known = self.tall.borrow()[i];
            let tall = known.unwrap_or_else(|| measured(i));
            self.tall.borrow_mut()[i] = Some(tall);
            at += tall;
        }
        tops.push(at);
        let tops = Rc::new(tops);
        *self.tops.borrow_mut() = Rc::clone(&tops);
        tops
    }

    /// The heights of the rows that draw `block` worked out again; of every row for none.
    pub fn touch(&self, book: &GuideBook, block: Option<&str>) {
        fn draws(book: &GuideBook, row: &Row, id: &str) -> bool {
            let is = |at: Option<At>| at.and_then(|at| at.of(book)).is_some_and(|b| b.id() == id);
            let item = row.item.as_ref();
            item.is_some_and(|item| is(item.block) || item.side.as_ref().is_some_and(|side| is(side.block)))
                || row.passages.iter().any(|p| draws(book, p, id))
        }
        let mut tall = self.tall.borrow_mut();
        for (row, tall) in self.rows.iter().zip(tall.iter_mut()) {
            if block.is_none_or(|id| draws(book, row, id)) {
                *tall = None;
            }
        }
        *self.tops.borrow_mut() = Rc::default();
    }

    /// A picture called `name`, made the first time it is asked for.
    pub fn made(&self, name: String, make: impl FnOnce() -> Option<Drawing>) -> Option<Rc<Drawing>> {
        if let Some(made) = self.made.borrow().get(&name) {
            return made.clone();
        }
        let new = make().map(Rc::new);
        self.made.borrow_mut().insert(name, new.clone());
        new
    }

    /// A custom home's cover, made once for whether its art is here.
    pub fn home(&self, art: bool, make: impl FnOnce() -> Option<HomeCover>) -> Option<Rc<HomeCover>> {
        let mut kept = self.home.borrow_mut();
        if kept.as_ref().is_none_or(|(of, _)| *of != art) {
            *kept = make().map(|cover| (art, Rc::new(cover)));
        }
        kept.as_ref().map(|(_, cover)| Rc::clone(cover))
    }

    /// The item of the row, or of what stands in its margin or beside it, called `id`.
    pub fn item(&self, id: &str) -> Option<(&Laid, usize)> {
        fn of<'r>(row: &'r Row, id: &str) -> Option<(&'r Laid, usize)> {
            if row.id == id && row.passages.is_empty() {
                return row.item.as_ref().map(|item| (item, row.part));
            }
            let side = row.item.as_ref().and_then(|item| item.side.as_deref());
            if let Some(side) = side.filter(|side| beside(&row.id, side) == id) {
                return Some((side, 0));
            }
            row.passages.iter().find_map(|p| of(p, id))
        }
        self.rows.iter().find_map(|row| of(row, id))
    }
}

/// What the piece in the margin beside the row `id` is called.
pub fn beside(id: &str, side: &Laid) -> String {
    if kotlin::is_blank(&side.id) { format!("{id}/beside") } else { side.id.clone() }
}

/// The first row in sight `by` pixels down, whose tops are `tops`: a row with no height is never it.
pub fn first_at(tops: &[i32], by: i32) -> usize {
    let rows = tops.len().saturating_sub(1);
    (0..rows).find(|i| tops[i + 1] > by).unwrap_or(rows.saturating_sub(1))
}
