//! `core/ai/report/book/BookPdf.kt`: a book as a PDF for a phone, cut into pages from [`BookFlow`]'s items. Laid out twice:
//! once to learn where each chapter lands, once to write the contents with those pages.
//!
//! Parity lane: `guide-export`.

use std::collections::BTreeMap;
use std::rc::Rc;

use super::book_flow::{self, BookFlow, CardKind, Decks, Gap, Item, Known, LaidSection, Piece, before};
use super::book_grid::{self, BookGrid};
use super::book_marks::BookMarks;
use super::book_notes::BookNotes;
use super::engine_layout::EngineLayout;
use super::guide_book::{self, Block, Chapter, GuideBook};
use super::ink::{Drawing, Ink};
use super::pdf_ink::{NO_PICTURES, Pictures, Press};
use super::pen::{BookType, Faces, whole};
use crate::kotlin;
use crate::kotlinx::Failure;
use crate::pdf::pdf_document::{Bookmark, PageId};
use crate::ydk::deck_qr::Zlib;

/// `BookPdf.GRID`.
pub const GRID: BookGrid = book_grid::PHONE;

/// Where a thing begins: its page, from 1, and its top.
type Place = (usize, f32);

/// A link asked for: its page, its place there and the id it goes to.
type Asked = (PageId, (f32, f32, f32, f32), String);

/// What a book is printed with, beside itself and its family.
#[derive(Clone)]
pub struct Print<'a> {
    /// The pictures.
    pub pictures: Pictures<'a>,
    /// Deflates the streams, or none to leave them plain.
    pub zlib: Option<Rc<dyn Zlib>>,
    /// The day it was updated, in words.
    pub updated: &'a str,
    /// The deck it is drawn for.
    pub decks: Decks<'a>,
    /// What a card is, where it is known.
    pub kind: Option<CardKind<'a>>,
    /// The person's marks, which only their own copy carries.
    pub notes: &'a BookNotes,
    /// Who the names in the words are.
    pub marks: BookMarks<'a>,
}

impl<'a> Print<'a> {
    /// A print with no pictures, no deck and nobody known, its streams plain.
    #[must_use]
    pub fn plain(notes: &'a BookNotes) -> Self {
        Self {
            pictures: NO_PICTURES,
            zlib: None,
            updated: "",
            decks: Decks::default(),
            kind: None,
            notes,
            marks: BookMarks::NONE,
        }
    }
}

/// `BookPdf.render(book, type, …)`: the file, of the chapters `kept` keeps ([`guide_book::kept`] for one to share).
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
    let shown = guide_book::for_export(book, kept);
    let faces = Faces::of(family);
    let flow = flow_of(&shown, &faces, print)?;
    let title = format!("{} \u{b7} a guide", shown.title);
    let press = |zlib| Press::new(family, &faces, &print.pictures, zlib, &title, true);
    let mut first = Paper::new(press(None), &flow, print, None, false);
    first.run();
    let mut second = Paper::new(press(print.zlib.clone()), &flow, print, Some(&first.landed), false);
    second.run();
    Ok(second.finish())
}

/// `BookPdf.recorded(book, type, …)`: every page as drawn, laid out once.
///
/// # Errors
///
/// A block kept as it was that kotlinx cannot write.
pub fn recorded(book: &GuideBook, family: &BookType, print: &Print) -> Result<Vec<Drawing>, Failure> {
    let shown = guide_book::for_export(book, guide_book::kept);
    let faces = Faces::of(family);
    let flow = flow_of(&shown, &faces, print)?;
    let press = Press::new(family, &faces, &print.pictures, None, "", true);
    let mut paper = Paper::new(press, &flow, print, None, true);
    paper.run();
    Ok(paper.sheets.into_iter().map(|s| s.record.drawing(GRID.width, GRID.height)).collect())
}

fn flow_of<'a>(book: &'a GuideBook, faces: &'a Faces, print: &Print<'a>) -> Result<BookFlow<'a>, Failure> {
    let known = Known::of(book, print.decks, print.kind.clone(), print.marks);
    BookFlow::new(faces, book, known, GRID, false, None)
}

/// `BookPdf.hero(book)`: the card the cover sets large: the engine's first hub, a lesson's card, a role's.
#[must_use]
pub fn hero(book: &GuideBook) -> Option<String> {
    let hub = book.blocks().find_map(|b| match b {
        Block::Engine(e) => Some(e),
        _ => None,
    });
    let hub = hub.map(|e| EngineLayout::of(&e.edges)).and_then(|l| {
        let mut cards = l.rows.into_iter().flatten();
        cards.find(|c| l.hubs.contains(c))
    });
    let lesson = || {
        let first = book.blocks().find_map(|b| match b {
            Block::Lesson(l) => Some(&l.card),
            _ => None,
        });
        first.filter(|c| !kotlin::is_blank(c)).cloned()
    };
    hub.or_else(lesson).or_else(|| Some(book.roles.first()?.cards.first()?.card.clone()))
}

/// A page: its PDF page, its recording, and its head.
struct Sheet {
    page: PageId,
    record: Ink,
    number: Option<i32>,
    name: String,
    cover: bool,
}

/// `BookPdf.Paper` and `BookPdf.Layout`: the pages being written, and where each thing began.
struct Paper<'p, 'a> {
    press: Press<'p>,
    book: &'a GuideBook,
    flow: &'p BookFlow<'a>,
    updated: &'p str,
    notes: &'p BookNotes,
    /// Where each thing landed the first time, or none as it is laid out to learn it.
    pages: Option<&'p BTreeMap<String, Place>>,
    recording: bool,
    sheets: Vec<Sheet>,
    /// The first free line on the page, from 1.
    line: i32,
    landed: BTreeMap<String, Place>,
    links: Vec<Asked>,
}

impl<'p, 'a> Paper<'p, 'a> {
    fn new(
        press: Press<'p>,
        flow: &'p BookFlow<'a>,
        print: &'p Print,
        pages: Option<&'p BTreeMap<String, Place>>,
        recording: bool,
    ) -> Self {
        Self {
            press,
            book: flow.book,
            flow,
            updated: if recording { "1 October 2026" } else { print.updated },
            notes: print.notes,
            pages,
            recording,
            sheets: Vec::new(),
            line: 1,
            landed: BTreeMap::new(),
            links: Vec::new(),
        }
    }

    fn page(&mut self, number: Option<i32>, name: &str) {
        let page = self.press.pdf.page(GRID.width, GRID.height);
        self.sheets.push(Sheet { page, record: Ink::default(), number, name: name.to_string(), cover: false });
        self.line = 1;
    }

    /// A drawing on a page, and in its recording.
    fn paint(&mut self, sheet: usize, d: &Drawing, top: f32) {
        let sheet = &mut self.sheets[sheet];
        self.press.paint(sheet.page, d, GRID.margin, top);
        if self.recording {
            sheet.record.replay(d, GRID.margin, top);
        }
    }

    /// `place(p, at)`: a piece with its top on a line, and the links it asks for: to a place in the book, or out of it.
    fn place(&mut self, p: &Piece, at: i32) {
        let (sheet, top) = (self.sheets.len() - 1, GRID.line_y(at));
        self.paint(sheet, &p.drawing, top);
        let page = self.sheets[sheet].page;
        for (tag, a) in p.drawing.tags() {
            if let Some((url, _)) = tag.strip_prefix(book_flow::WEB).and_then(|web| web.split_once(' ')) {
                self.press.pdf.draw_on(page).web((GRID.margin + a.x, top + a.top, a.w, a.h), url);
            }
        }
        for prefix in ["chapter:", "link:"] {
            for (tag, a) in p.drawing.tags() {
                if let Some(id) = tag.strip_prefix(prefix) {
                    self.links.push((page, (GRID.margin + a.x, top + a.top, a.w, a.h), id.to_string()));
                }
            }
        }
    }

    fn land(&mut self, id: &str, at: i32) {
        self.landed.insert(id.to_string(), (self.sheets.len(), GRID.line_y(at)));
    }

    fn finish(mut self) -> Vec<u8> {
        for (from, area, id) in &self.links {
            if let Some((page, top)) = self.landed.get(id) {
                let to = self.sheets[page - 1].page;
                self.press.pdf.draw_on(*from).link(*area, to, *top);
            }
        }
        self.press.pdf.write()
    }

    fn page_of(&self, id: &str) -> String {
        self.pages.and_then(|p| p.get(id)).map_or(0, |(page, _)| *page).to_string()
    }

    fn run(&mut self) {
        let book = self.book;
        self.cover();
        for (ci, c) in book.chapters.iter().enumerate() {
            self.chapter(ci, c);
        }
        self.glossary();
        self.sources();
        self.heads();
        self.bookmarks();
    }

    /// The running heads, now the pages are counted: the cover's subtitle, an opener's folio alone.
    fn heads(&mut self) {
        for i in 0..self.sheets.len() {
            let s = &self.sheets[i];
            let piece = if s.cover {
                self.flow.cover_head()
            } else {
                self.flow.running_head(s.number, &s.name, &(i + 1).to_string())
            };
            self.paint(i, &piece.drawing, GRID.head_line);
        }
    }

    fn bookmarks(&mut self) {
        if self.pages.is_none() {
            return;
        }
        let mark = |id: &str, title: &str, children| {
            let (page, top) = self.landed.get(id)?;
            let page = self.sheets[page - 1].page;
            Some(Bookmark { title: title.to_string(), page, top: *top, children })
        };
        let chapter = |c: &Chapter| {
            mark(&c.id, &c.title, c.sections.iter().filter_map(|s| mark(&s.id, &s.title, Vec::new())).collect())
        };
        self.press.pdf.bookmarks.extend(self.book.chapters.iter().filter_map(chapter));
    }

    /// The front page: the art, name and big idea on line 1, the figure on line 11, the contents ending on 28.
    fn cover(&mut self) {
        let (flow, book) = (self.flow, self.book);
        self.page(None, "");
        self.sheets[0].cover = true;
        let top = flow.cover_top(hero(book).as_deref());
        self.place(&top, 1);
        let mut free = 1 + top.lines;
        if let Some(f) = flow.cover_figure() {
            let at = GRID.next_field(free + 1).max(11);
            self.place(&f, at);
            free = at + f.lines;
        }
        let chapters = &book.chapters;
        if chapters.is_empty() {
            return;
        }
        let back = flow.back(&|id| self.page_of(id));
        // Measured, since a long title wraps: the whole contents at the cover's foot when it fits.
        let whole = flow.contents(chapters, &back, &|c| self.page_of(&c.id));
        if whole.lines <= GRID.lines - free {
            return self.place(&whole, GRID.lines - whole.lines);
        }
        // More than fit: pages of their own after the cover, the back matter on the last.
        let (parts, back_fits) = flow.contents_parts(chapters, &back, GRID.lines);
        for (k, part) in parts.iter().enumerate() {
            let back = if back_fits && k + 1 == parts.len() { &back[..] } else { &[] };
            let piece = flow.contents(part, back, &|c| self.page_of(&c.id));
            self.page(None, "Contents");
            self.place(&piece, 1);
        }
    }

    /// A chapter: its opener on a page of its own, then its sections from a new page.
    fn chapter(&mut self, ci: usize, c: &'a Chapter) {
        let laid = self.flow.chapter(ci, c);
        self.page(None, "");
        self.land(&c.id, 1);
        // The chapter's summary stands here, and the person may have marked it.
        for item in laid.opener.iter().flat_map(|item| self.marked(item)).collect::<Vec<_>>() {
            self.put(&item, None, None);
        }
        if laid.sections.is_empty() {
            return;
        }
        self.page(Some(whole(ci) + 1), &c.title);
        for s in &laid.sections {
            self.section(ci, s);
        }
    }

    /// A section: on the next field; its head and first item together, else the next page.
    fn section(&mut self, ci: usize, s: &LaidSection) {
        let items: Vec<Item> = s.items.iter().flat_map(|i| self.marked(i)).collect();
        let Some(head) = items.first() else { return };
        // The first item goes whole to the next page when it does not fit here but fits a page: the head goes with all of
        // it, or it stands alone at the foot of a page.
        let with = items.get(1).map_or(0, |i| {
            let lines = i.lines();
            let opening = if lines <= GRID.lines - 2 { lines } else { i.pieces[0].lines };
            before(&GRID, i.gap, 1 + head.lines()) + opening
        });
        if self.target(head.gap) + head.lines() + with - 1 > GRID.lines && self.line > 1 {
            self.new_page(Some(ci), None);
        }
        self.land(&s.id, self.target(head.gap));
        for item in &items {
            self.put(item, Some(&s.title), Some(ci));
        }
    }

    /// An item and the person's marks on its block: "Highlighted" above it, "Your note" and their words under it.
    fn marked<'i>(&self, item: &Item<'i>) -> Vec<Item<'i>> {
        let whole = !kotlin::is_blank(&item.id) && item.block.is_some_and(|b| b.id() == item.id);
        let Some(mark) = self.notes.of(&item.id).filter(|_| whole) else { return vec![item.clone()] };
        book_flow::noted(self.flow, item, mark)
    }

    /// The line an item with a gap would start on, on this page.
    fn target(&self, gap: Gap) -> i32 {
        if self.line == 1 { 1 } else { self.line + before(&GRID, gap, self.line) }
    }

    /// An item where it fits: whole on this page, else whole on the next; a longer one breaks between its pieces.
    fn put(&mut self, item: &Item, title: Option<&str>, ci: Option<usize>) {
        if item.pieces.is_empty() {
            return;
        }
        let mut at = self.target(item.gap);
        let lines = item.lines();
        if at + lines - 1 > GRID.lines && self.line > 1 && lines <= GRID.lines - 2 {
            self.new_page(ci, title);
            at = self.line;
        }
        for (k, p) in item.pieces.iter().enumerate() {
            if k > 0 {
                at = self.line;
            }
            if at + p.lines - 1 > GRID.lines && at > 3 {
                self.new_page(ci, title);
                at = self.line;
            }
            // Where a block begins, for a reference that goes to it; a chapter's or section's own landing stays.
            if k == 0 && !kotlin::is_blank(&item.id) && !self.landed.contains_key(&item.id) {
                self.land(&item.id, at);
            }
            self.place(p, at);
            self.line = at + p.lines;
        }
    }

    /// The next page of a chapter; a section that runs on says so on line 1, its words from line 3.
    fn new_page(&mut self, ci: Option<usize>, title: Option<&str>) {
        let name = ci.map_or("", |ci| self.book.chapters[ci].title.as_str());
        self.page(ci.map(|ci| whole(ci) + 1), name);
        if let Some(title) = title {
            let piece = self.flow.label_piece(&book_flow::continued(title), 2);
            self.place(&piece, 1);
            self.line = 3;
        }
    }

    /// The glossary at the back, from a page of its own.
    fn glossary(&mut self) {
        let items = self.flow.glossary();
        if items.is_empty() {
            return;
        }
        self.page(None, "Glossary");
        self.land(book_flow::GLOSSARY, 1);
        for item in &items {
            self.put(item, Some("Glossary"), None);
        }
    }

    /// The sources, on a page of their own, the day it was updated under them.
    fn sources(&mut self) {
        if self.book.sources.is_empty() && kotlin::is_blank(self.updated) {
            return;
        }
        let flow = self.flow;
        let updated = flow.label_piece(&format!("Updated {}", self.updated), flow.body());
        // With none, the day it was updated stands alone under the last page's words (B167).
        if self.book.sources.is_empty() {
            if self.book.chapters.is_empty() {
                self.page(None, "");
            }
            self.put(&Item::one(updated).gap(Gap::Two), None, None);
            return;
        }
        self.page(None, "Sources");
        self.put(&Item::one(flow.label_piece("Sources", flow.body())).gap(Gap::None), None, None);
        for source in &self.book.sources {
            self.put(&Item::one(flow.words_piece(source, flow.body(), false)).gap(Gap::None), None, None);
        }
        if !kotlin::is_blank(self.updated) {
            self.put(&Item::one(updated), None, None);
        }
    }
}
