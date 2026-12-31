//! `core/ai/report/book/BookSlides.kt`: a book as desktop slides: a line as a strip of up to five steps a slide, everything
//! else [`BookFlow`]'s layout in columns 1 to 6 with a lesson's or a matchup's art beside it. Kept chapters only, and never
//! the person's own notes: slides are shown to other people.
//!
//! Parity lane: `guide-export`.

use std::collections::BTreeMap;

use super::book_flow::{self, BookFlow, Gap, Item, Known, ORDER, Piece, before, blocks_of_play};
use super::book_grid::{self, BookGrid};
use super::book_kinds::{FrameState, frame_states};
use super::book_pdf::{self, Print};
use super::guide_book::{self, Block, Chapter, GuideBook, LineBlock, Section};
use super::ink::{Drawing, Ink};
use super::pdf_ink::Press;
use super::pen::{BookType, CARD, Faces, Pen, Setting, two, whole};
use crate::ai::report::reader_guide::Step;
use crate::kotlin;
use crate::kotlinx::Failure;
use crate::layout::{float, float_to_int};
use crate::pdf::pdf_document::PageId;

/// `BookSlides.GRID`.
pub const GRID: BookGrid = book_grid::SLIDES;
/// `BookSlides.WORDS`: columns 1 to 6 of the slide as a grid of their own.
pub const WORDS: BookGrid = BookGrid { name: "slides-words", columns: 6, ..GRID };
/// `BookSlides.STRIP`: up to so many steps a slide.
pub const STRIP: usize = 5;

/// `BookSlides.render(book, type, …)`: the file; `print`'s notes never enter it.
///
/// # Errors
///
/// A block kept as it was that kotlinx cannot write.
pub fn render(
    book: &GuideBook,
    family: &BookType,
    print: &Print,
    kept: &dyn Fn(&Chapter) -> bool,
) -> Result<Vec<u8>, Failure> {
    let shown = guide_book::for_export(book, |c| kept(c) && c.written());
    let faces = Faces::of(family);
    let flow = flow_of(&shown, &faces, print)?;
    let title = format!("{} \u{b7} slides", shown.title);
    let press = |zlib| Press::new(family, &faces, &print.pictures, zlib, &title, false);
    let mut first = Deck::new(press(None), &flow, print.updated, None, false);
    first.run();
    let mut second = Deck::new(press(print.zlib.clone()), &flow, print.updated, Some(&first.landed), false);
    second.run();
    Ok(second.finish())
}

/// `BookSlides.recorded(book, type, …)`: every slide as drawn, laid out once.
///
/// # Errors
///
/// A block kept as it was that kotlinx cannot write.
pub fn recorded(book: &GuideBook, family: &BookType, print: &Print) -> Result<Vec<Drawing>, Failure> {
    let shown = guide_book::for_export(book, guide_book::kept);
    let faces = Faces::of(family);
    let flow = flow_of(&shown, &faces, print)?;
    let press = Press::new(family, &faces, &print.pictures, None, "", false);
    let mut deck = Deck::new(press, &flow, "1 October 2026", None, true);
    deck.run();
    Ok(deck.slides.into_iter().map(|s| s.record.drawing(GRID.width, GRID.height)).collect())
}

fn flow_of<'a>(book: &'a GuideBook, faces: &'a Faces, print: &Print<'a>) -> Result<BookFlow<'a>, Failure> {
    let known = Known::of(book, print.decks, print.kind.clone(), print.marks);
    BookFlow::new(faces, book, known, WORDS, true, None)
}

/// A link asked for: its page, its place there and the id it goes to.
type Asked = (PageId, (f32, f32, f32, f32), String);

struct Slide {
    page: PageId,
    record: Ink,
    number: Option<i32>,
    name: String,
    cover: bool,
}

/// `BookSlides.Deck` and `BookSlides.Layout`.
struct Deck<'p, 'a> {
    press: Press<'p>,
    book: &'a GuideBook,
    flow: &'p BookFlow<'a>,
    updated: &'p str,
    pages: Option<&'p BTreeMap<String, usize>>,
    recording: bool,
    slides: Vec<Slide>,
    /// The first free line, from 1.
    line: i32,
    landed: BTreeMap<String, usize>,
    links: Vec<Asked>,
}

impl<'p, 'a> Deck<'p, 'a> {
    fn new(
        press: Press<'p>,
        flow: &'p BookFlow<'a>,
        updated: &'p str,
        pages: Option<&'p BTreeMap<String, usize>>,
        recording: bool,
    ) -> Self {
        Self {
            press,
            book: flow.book,
            flow,
            updated,
            pages,
            recording,
            slides: Vec::new(),
            line: 1,
            landed: BTreeMap::new(),
            links: Vec::new(),
        }
    }

    /// A pen on the whole slide's grid, its names marked and its references left as they are written.
    fn pen(&self) -> Pen<'p> {
        let mut pen = Pen::new(self.flow.faces, &self.flow.book.title, GRID);
        pen.marks = self.flow.known.marks;
        pen
    }

    fn slide(&mut self, number: Option<i32>, name: &str) {
        let page = self.press.pdf.page(GRID.width, GRID.height);
        self.slides.push(Slide { page, record: Ink::default(), number, name: name.to_string(), cover: false });
        self.line = 1;
    }

    fn paint_on(&mut self, slide: usize, d: &Drawing, x: f32, top: f32) {
        let slide = &mut self.slides[slide];
        self.press.paint(slide.page, d, x, top);
        if self.recording {
            slide.record.replay(d, x, top);
        }
    }

    /// `paint(d, x, top)` on the last slide, a contents line a link.
    fn paint(&mut self, d: &Drawing, x: f32, top: f32) {
        let last = self.slides.len() - 1;
        self.paint_on(last, d, x, top);
        for (tag, a) in d.tags() {
            let (page, area) = (self.slides[last].page, (x + a.x, top + a.top, a.w, a.h));
            if let Some(id) = tag.strip_prefix("chapter:") {
                self.links.push((page, area, id.to_string()));
            } else if let Some((url, _)) = tag.strip_prefix(book_flow::WEB).and_then(|web| web.split_once(' ')) {
                self.press.pdf.draw_on(page).web(area, url);
            }
        }
    }

    fn finish(mut self) -> Vec<u8> {
        for (from, area, id) in &self.links {
            if let Some(at) = self.landed.get(id) {
                let to = self.slides[at - 1].page;
                self.press.pdf.draw_on(*from).link(*area, to, 0.0);
            }
        }
        self.press.pdf.write()
    }

    fn run(&mut self) {
        let book = self.book;
        self.cover();
        self.contents();
        for (ci, c) in book.chapters.iter().enumerate() {
            self.chapter(ci, c);
        }
        self.sources();
        self.heads();
    }

    /// The head on each slide: the chapter's number, its name, the deck's name right; the folio at the foot.
    fn heads(&mut self) {
        let (n, pen, label, wide) = (self.slides.len(), self.pen(), GRID.scale.label, GRID.between_margins());
        for i in 0..n {
            let s = &self.slides[i];
            let cover = s.cover;
            let head = pen.record(wide, |p| {
                if cover {
                    p.label(&self.book.subtitle, 0.0, 0.0, wide);
                } else {
                    if let Some(number) = s.number {
                        p.label(&two(number), 0.0, 0.0, GRID.column);
                    }
                    if !kotlin::is_blank(&s.name) {
                        p.set(&s.name, GRID.col(2), 0.0, GRID.span(7), Setting::from(label).at_most(1));
                    }
                    p.right(&self.book.title, wide, 0.0, label);
                }
                book_grid::LINE
            });
            self.paint_on(i, &head, GRID.margin, GRID.head_line);
            if !cover {
                let folio = pen.record(wide, |p| {
                    p.right(&format!("{} / {n}", i + 1), wide, 0.0, label);
                    book_grid::LINE
                });
                self.paint_on(i, &folio, GRID.margin, GRID.folio_line.unwrap_or(GRID.height - 48.0));
            }
        }
    }

    /// The cover: the name and big idea in columns 1 to 6, the figure from line 9, the hub's art beside them.
    fn cover(&mut self) {
        let flow = self.flow;
        self.slide(None, "");
        self.slides[0].cover = true;
        if let Some(hub) = book_pdf::hero(self.book) {
            self.aside(&hub);
        }
        self.put(&Item::one(flow.cover_top(None)).gap(Gap::None), None, None);
        if let Some(f) = flow.cover_figure() {
            self.place(&f, GRID.next_field(self.line + 1).max(9));
        }
    }

    /// The contents on slides of their own: a chapter a line, its slide right, each a link.
    fn contents(&mut self) {
        let flow = self.flow;
        let chapters = &self.book.chapters;
        if chapters.is_empty() {
            return;
        }
        for part in flow.contents_parts(chapters, &[], GRID.lines - 2).0 {
            let page = |c: &Chapter| self.pages.and_then(|p| p.get(&c.id)).copied().unwrap_or(0).to_string();
            let piece = flow.contents(part, &[], &page);
            self.slide(None, "Contents");
            self.place(&flow.label_piece("Contents", 1), 1);
            self.place(&piece, 3);
        }
    }

    fn chapter(&mut self, ci: usize, c: &'a Chapter) {
        let laid = self.flow.chapter(ci, c);
        self.slide(Some(whole(ci) + 1), &c.title);
        self.landed.insert(c.id.clone(), self.slides.len());
        for item in &laid.opener {
            self.put(item, None, Some(ci));
        }
        for (si, s) in c.sections.iter().enumerate() {
            self.section(ci, si, c, s);
        }
    }

    /// A section from a new slide: a line as its strip, everything else the flow's items.
    fn section(&mut self, ci: usize, si: usize, c: &'a Chapter, s: &'a Section) {
        let laid = self.flow.section(si, c, s, 0);
        self.slide(Some(whole(ci) + 1), &c.title);
        // A line's strip says its name and note itself: the section's title and words that repeat them are left out.
        let lines: Vec<&LineBlock> = s
            .blocks
            .0
            .iter()
            .filter_map(|b| match b {
                Block::Line(b) => Some(b),
                _ => None,
            })
            .collect();
        let noted = |text: &str| {
            let text = kotlin::trim(text);
            !text.is_empty() && lines.iter().any(|b| kotlin::trim(&b.line.note) == text)
        };
        let titled = lines.iter().any(|b| book_flow::same(&b.line.name, &s.title));
        let mut stripped: Vec<&LineBlock> = Vec::new();
        for item in &laid.items {
            match item.block {
                None if titled && item.id == s.id => {}
                Some(Block::Text(b)) if noted(&b.text) && b.links.is_empty() => {}
                Some(Block::Line(b)) => {
                    if !stripped.contains(&b) {
                        stripped.push(b);
                        self.strip(ci, c, b);
                    }
                }
                block => {
                    // A lesson or a matchup: its art beside the words, on the slide where its head is.
                    if let Some(art) = block.filter(|b| b.id() == item.id).and_then(|b| self.aside_for(b)) {
                        self.aside(&art);
                    }
                    self.put(item, Some(&s.title), Some(ci));
                }
            }
        }
    }

    fn aside_for(&self, b: &Block) -> Option<String> {
        match b {
            Block::Lesson(b) => Some(b.card.clone()).filter(|c| !kotlin::is_blank(c)),
            Block::Ledger(b) => self.flow.matchup_art(&b.side),
            _ => None,
        }
    }

    /// A card's square art in columns 7 to 10 from line 1.
    fn aside(&mut self, name: &str) {
        let side = GRID.span(4);
        let d = self.pen().record(side, |p| {
            p.square(name, 0.0, 0.0, side);
            side
        });
        self.paint(&d, GRID.x(7), GRID.line_y(1));
    }

    fn place(&mut self, p: &Piece, at: i32) {
        self.paint(&p.drawing, GRID.margin, GRID.line_y(at));
        self.line = at + p.lines;
    }

    /// An item where it fits, else on the next slide under the section's title as a label.
    fn put(&mut self, item: &Item, title: Option<&str>, ci: Option<usize>) {
        let mut at = if self.line == 1 { 1 } else { self.line + before(&GRID, item.gap, self.line) };
        let lines = item.lines();
        if at + lines - 1 > GRID.lines && self.line > 1 && lines <= GRID.lines - 2 {
            self.next(ci, title);
            at = self.line;
        }
        for (k, p) in item.pieces.iter().enumerate() {
            if k > 0 {
                at = self.line;
            }
            if at + p.lines - 1 > GRID.lines && at > 3 {
                self.next(ci, title);
                at = self.line;
            }
            self.place(p, at);
        }
    }

    fn next(&mut self, ci: Option<usize>, title: Option<&str>) {
        let name = ci.map_or("", |ci| self.book.chapters[ci].title.as_str());
        self.slide(ci.map(|ci| whole(ci) + 1), name);
        if let Some(title) = title {
            let piece = self.flow.label_piece(&book_flow::continued(title), 1);
            self.place(&piece, 1);
            self.line = 3;
        }
    }

    /// A line as its strip: its name and note on line 1, then up to five steps a slide, each two columns.
    fn strip(&mut self, ci: usize, c: &Chapter, b: &LineBlock) {
        let (line, l, pen) = (&b.line, book_grid::LINE, self.pen());
        let frames = frame_states(line, &*self.flow.known.kind);
        let steps: Vec<(usize, (&Step, &FrameState))> = line.steps.iter().zip(&frames).enumerate().collect();
        for (part, steps) in steps.chunks(STRIP).enumerate() {
            if part > 0 || self.line > 1 {
                self.slide(Some(whole(ci) + 1), &c.title);
            }
            let head = pen.record(GRID.between_margins(), |p| {
                let name = if part == 0 { line.name.clone() } else { book_flow::continued(&line.name) };
                p.set(&name, 0.0, 0.0, GRID.span(4), Setting::from(GRID.scale.big).at_most(2));
                if part == 0 && !kotlin::is_blank(&line.note) {
                    p.set(&line.note, GRID.col(5), 0.0, GRID.span(4), Setting::from(GRID.scale.body).at_most(4));
                }
                4.0 * l
            });
            self.paint(&head, GRID.margin, GRID.line_y(1));
            for (k, (i, (step, frame))) in steps.iter().enumerate() {
                let d = pen.record(GRID.span(2), |p| self.step(p, *i, step, frame));
                self.paint(&d, GRID.x(1 + 2 * whole(k)), GRID.line_y(6));
            }
            self.line = GRID.lines + 1;
        }
    }

    /// One step of a strip: its number, its phase, its board and its words.
    #[allow(clippy::many_single_char_names)] // Kotlin's own short names.
    fn step(&self, p: &mut Pen, i: usize, step: &Step, frame: &FrameState) -> f32 {
        let (l, w, body) = (book_grid::LINE, GRID.span(2), Setting::from(GRID.scale.body));
        p.set(&(i + 1).to_string(), 0.0, 0.0, w, GRID.scale.big);
        if !kotlin::is_blank(&step.phase) {
            p.label(&step.phase, 0.0, 2.0 * l, w);
        }
        board(p, frame, &blocks_of_play::new_after(step, frame), w, 3.0 * l);
        let mut y = 11.0 * l;
        y += p.set(&self.flow.step_words(step), 0.0, y, w, body.at_most(7));
        let left = 7 - float_to_int((y - 11.0 * l) / l);
        if !step.stopped_by.is_empty() && left > 0 {
            let names: Vec<String> = step.stopped_by.iter().map(|c| format!("[[{c}]]")).collect();
            let words = format!("**If {}:** {}", names.join(" or "), step.if_stopped);
            p.set(kotlin::trim(&words), 0.0, y, w, body.at_most(usize::try_from(left).unwrap_or(0)));
        }
        18.0 * l
    }

    fn sources(&mut self) {
        if self.book.sources.is_empty() && kotlin::is_blank(self.updated) {
            return;
        }
        let flow = self.flow;
        let updated = flow.label_piece(&format!("Updated {}", self.updated), 1);
        // With none, the day it was updated stands alone under the last slide's words (B167).
        if self.book.sources.is_empty() {
            if self.book.chapters.is_empty() {
                self.slide(None, "");
            }
            self.put(&Item::one(updated).gap(Gap::Two), None, None);
            return;
        }
        self.slide(None, "Sources");
        self.place(&flow.label_piece("Sources", 1), 1);
        for source in &self.book.sources {
            self.put(&Item::one(flow.words_piece(source, 1, false)).gap(Gap::None), Some("Sources"), None);
        }
        if !kotlin::is_blank(self.updated) {
            self.put(&Item::one(updated), Some("Sources"), None);
        }
    }
}

/// A step's small board in `w`: five zones, spells and traps under the monsters.
fn board(p: &mut Pen, f: &FrameState, new: &[String], w: f32, top: f32) {
    const GAP: f32 = 4.0;
    let zone = (w - 4.0 * GAP) / 5.0;
    let tall = float(GRID.lines_of(zone * CARD)) * book_grid::LINE;
    for (k, (cards, y)) in [(&f.up, top), (&f.down, top + tall)].into_iter().enumerate() {
        for (card, at) in cards.iter().zip(ORDER) {
            let x = float(at) * (zone + GAP);
            p.printed(card, x, y, zone, k == 1);
            if new.contains(card) {
                p.label("New", x, y + tall, w - x);
            }
        }
    }
}
