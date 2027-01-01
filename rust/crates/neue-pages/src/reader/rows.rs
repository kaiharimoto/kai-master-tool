//! The book as the rows of the reader's list (`BookReader.kt`, `rowsOf`, `pairAnnotations`; `ReaderTextCards.kt`): each its
//! own drawings, laid out once and kept, spaced as the scroll spaces them.

use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use neue_core::ai::report::book::book_flow::{BookFlow, GLOSSARY, Gap, Item, frame_id};
use neue_core::ai::report::book::book_grid::{self, BookGrid};
use neue_core::ai::report::book::book_pdf;
use neue_core::ai::report::book::guide_book::{Block, GuideBook, Stepper, Text};
use neue_core::ai::report::book::guide_facts;
use neue_core::ai::report::book::ink::Drawing;
use neue_core::kotlin;

/// The sources' row, after every chapter.
pub const SOURCES: &str = "sources";
/// The row of the person's notes on parts a rewrite took out.
pub const ORPHANS: &str = "orphans";
/// The glossary's first row.
pub const GLOSSARY_ROW: &str = GLOSSARY;
/// The chapter the glossary's rows say they are in, and the sources'.
pub const IN_GLOSSARY: i32 = i32::MAX - 1;
/// The sources' own.
pub const IN_SOURCES: i32 = i32::MAX;

/// Where a block is in its book.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct At {
    /// Its chapter.
    pub chapter: usize,
    /// Its section there.
    pub section: usize,
    /// Its place in the section.
    pub block: usize,
}

impl At {
    /// The block there.
    pub fn of(self, book: &GuideBook) -> Option<&Block> {
        book.chapters.get(self.chapter)?.sections.get(self.section)?.blocks.0.get(self.block)
    }
}

/// A flow's item, kept apart from the book it was laid out from.
#[derive(Debug, Clone)]
pub struct Laid {
    /// Its pictures, one under another.
    pub pieces: Vec<Rc<Drawing>>,
    /// How many lines they take.
    pub lines: i32,
    /// The block it draws.
    pub block: Option<At>,
    /// Its id: the block's own for the block's first item.
    pub id: String,
    /// Across the wide desk's ten columns.
    pub wide: bool,
    /// What stands in the margin beside it.
    pub side: Option<Box<Laid>>,
}

/// A row of the list.
#[allow(clippy::struct_excessive_bools)] // Kotlin's own, each said apart.
#[derive(Debug, Clone, Default)]
pub struct Row {
    /// Its id, no other row's.
    pub id: String,
    /// The chapter it is in; before the first, the cover.
    pub chapter: i32,
    /// Whole lines above it.
    pub before: i32,
    /// What of the flow it shows.
    pub item: Option<Laid>,
    /// The cover's own pictures.
    pub pieces: Vec<Rc<Drawing>>,
    /// Its place among its block's items.
    pub part: usize,
    /// Of the cover.
    pub cover: bool,
    /// The first of a chapter with nothing in it yet.
    pub unwritten: bool,
    /// Of a chapter's opener: the running head waits until it has gone.
    pub opener: bool,
    /// Other ids that lead here.
    pub aliases: HashSet<String>,
    /// The section it belongs to.
    pub section: Option<String>,
    /// The builder's own grid stands here for the printed rows.
    pub fitted: bool,
    /// The paragraphs a margin note stands beside.
    pub passages: Vec<Row>,
}

/// Whether the builder's grid takes the place of `block`'s printed rows (`usesBuilderGrid`).
pub fn uses_builder_grid(block: Option<&Block>, has_groups: bool, part: usize) -> bool {
    match block {
        Some(Block::Cells(cells)) => {
            (cells.layout == "fitted" && !guide_facts::has_guide_layout(cells))
                || (cells.overview && has_groups && part == 0)
        }
        _ => false,
    }
}

/// The row that shows `id`: its own, its block's, or the one a margin piece stands beside; the first `prefer` likes, else
/// the first (`rowOf`).
pub fn row_of(rows: &[Row], book: &GuideBook, id: &str, prefer: Option<&dyn Fn(&Row) -> bool>) -> Option<usize> {
    let drawn = |laid: &Laid| laid.block.and_then(|at| at.of(book)).is_some_and(|b| b.id() == id);
    let shows = |row: &Row| {
        let side = row.item.as_ref().and_then(|item| item.side.as_deref());
        row.id == id
            || row.item.as_ref().is_some_and(drawn)
            || row.aliases.contains(id)
            || side.is_some_and(|side| side.id == id || drawn(side))
    };
    let mut first = None;
    for (i, _) in rows.iter().enumerate().filter(|(_, row)| shows(row)) {
        if prefer.is_none_or(|prefer| prefer(&rows[i])) {
            return Some(i);
        }
        first = first.or(Some(i));
    }
    first
}

/// The stepper and the frame, from nought, a row draws (`frameOf`).
pub fn frame_of<'b>(book: &'b GuideBook, item: Option<&Laid>) -> Option<(&'b Stepper, usize)> {
    let item = item?;
    let Some(Block::Stepper(stepper)) = item.block.and_then(|at| at.of(book)) else { return None };
    if item.id == stepper.id {
        return Some((stepper, 0));
    }
    let n = item.id.strip_prefix(&format!("{}/frame/", stepper.id))?.parse::<usize>().ok()?;
    (frame_id(stepper, n.checked_sub(1)?) == item.id).then_some((stepper, n - 1))
}

/// Where every block of a book is, by where it stands in memory while its flow is read.
struct Places(HashMap<*const Block, At>);

impl Places {
    fn of(book: &GuideBook) -> Self {
        let mut all = HashMap::new();
        for (chapter, c) in book.chapters.iter().enumerate() {
            for (section, s) in c.sections.iter().enumerate() {
                for (block, b) in s.blocks.0.iter().enumerate() {
                    all.insert(std::ptr::from_ref(b), At { chapter, section, block });
                }
            }
        }
        Self(all)
    }

    fn laid(&self, item: Item<'_>) -> Laid {
        let lines = item.lines();
        Laid {
            lines,
            pieces: item.pieces.into_iter().map(|p| Rc::new(p.drawing)).collect(),
            block: item.block.and_then(|b| self.0.get(&std::ptr::from_ref(b)).copied()),
            id: item.id,
            wide: item.wide,
            side: item.side.map(|side| Box::new(self.laid(*side))),
        }
    }
}

/// The book as rows. `fitted` says whether the deck has groups, where the builder's grid is drawn; `knows` whether the pool
/// has a card by that name; `only`, one chapter for a sheet of its own width.
pub fn rows_of(
    flow: &BookFlow<'_>,
    cover: &BookFlow<'_>,
    fitted: Option<bool>,
    knows: &dyn Fn(&str) -> bool,
    only: Option<i32>,
) -> Vec<Row> {
    let mut list = List {
        flow,
        places: Places::of(flow.book),
        prints: Prints { flow, inset: OnceCell::new() },
        fitted,
        knows,
        rows: Vec::new(),
        ids: HashSet::new(),
        seen: HashMap::new(),
        line: 1,
    };
    if only.is_none() {
        list.cover(cover);
    }
    for ci in 0..flow.book.chapters.len() {
        if only.is_none_or(|only| usize::try_from(only) == Ok(ci)) {
            list.chapter(ci);
        }
    }
    if only.is_none_or(|only| only == IN_GLOSSARY) {
        for (k, item) in flow.glossary().into_iter().enumerate() {
            let item = list.places.laid(item);
            list.rows.push(Row {
                id: or(&item.id, || format!("{GLOSSARY}/{k}")),
                chapter: IN_GLOSSARY,
                before: if k == 0 { 4 } else { 1 },
                item: Some(item),
                section: Some(GLOSSARY.to_string()),
                ..Row::default()
            });
        }
    }
    if only.is_none_or(|only| only == IN_SOURCES) && !flow.book.sources.is_empty() {
        list.rows.push(Row { id: SOURCES.to_string(), chapter: IN_SOURCES, before: 4, ..Row::default() });
    }
    list.rows
}

fn or(id: &str, otherwise: impl FnOnce() -> String) -> String {
    if kotlin::is_blank(id) { otherwise() } else { id.to_string() }
}

/// The rows as they are made.
struct List<'f, 'b> {
    flow: &'f BookFlow<'b>,
    places: Places,
    prints: Prints<'f, 'b>,
    fitted: Option<bool>,
    knows: &'f dyn Fn(&str) -> bool,
    rows: Vec<Row>,
    ids: HashSet<String>,
    /// How many items of each block there have been.
    seen: HashMap<At, usize>,
    /// The first free line, from where a section starts.
    line: i32,
}

/// What an item is put in the list with.
struct Put<'p> {
    chapter: usize,
    section: Option<&'p str>,
    prefix: &'p str,
    k: usize,
    opener: bool,
}

impl<'b> List<'_, 'b> {
    /// The cover: its head on the line below the scroll's edge, its art and name, its figure, its contents.
    fn cover(&mut self, cover: &BookFlow<'_>) {
        let mut push = |id: &str, before: i32, drawing: Option<Drawing>| {
            let pieces = drawing.into_iter().map(Rc::new).collect();
            self.rows.push(Row { id: id.into(), chapter: -1, before, pieces, cover: true, ..Row::default() });
        };
        if self.flow.hierarchy {
            push("cover/head", 1, None);
            push("cover", 1, None);
            return;
        }
        push("cover/head", 1, Some(cover.cover_head().drawing));
        let top = cover.cover_top(book_pdf::hero(self.flow.book).as_deref());
        let line = 1 + top.lines;
        push("cover", 1, Some(top.drawing));
        if let Some(figure) = cover.cover_figure() {
            let next = line + 1;
            let at = if cover.grid == book_grid::PHONE { cover.grid.next_field(next).max(11) } else { next };
            push("cover/figure", at - line, Some(figure.drawing));
        }
        let back = cover.back(&|_| String::new());
        push("cover/contents", 2, Some(cover.contents(&self.flow.book.chapters, &back, &|_| String::new()).drawing));
    }

    fn chapter(&mut self, ci: usize) {
        let flow = self.flow;
        let chapter = &flow.book.chapters[ci];
        let laid = flow.chapter(ci, chapter);
        self.line = 1;
        self.seen = HashMap::new();
        for (k, item) in laid.opener.into_iter().enumerate() {
            self.put(item, &Put { chapter: ci, section: None, prefix: &laid.id, k, opener: true });
        }
        for (si, section) in laid.sections.into_iter().enumerate() {
            self.line = 1;
            let first = self.rows.len();
            for (k, mut item) in section.items.into_iter().enumerate() {
                let notes = item.id.ends_with("/notes");
                if k == 0 {
                    item.gap = Gap::None;
                    item.id = or(&item.id, || section.id.clone());
                }
                self.put(item, &Put { chapter: ci, section: Some(&section.id), prefix: &section.id, k, opener: false });
                if notes && let Some(last) = self.rows.last_mut() {
                    let blocks = &chapter.sections[si].blocks.0;
                    last.aliases = blocks.iter().filter(|b| matches!(b, Block::Note(_))).map(Block::id).collect();
                }
            }
            if flow.margin().is_some() {
                self.pair_annotations(first);
            }
            if let Some(row) = self.rows.get_mut(first) {
                row.before = if si == 0 && kotlin::is_blank(&chapter.summary) { 2 } else { 3 };
                row.aliases.insert(section.id);
            }
        }
    }

    fn put(&mut self, item: Item<'b>, how: &Put<'_>) {
        let flow = self.flow;
        let before = match (how.opener && how.k == 0, flow.hierarchy) {
            (true, true) => 5,
            (true, false) => 4,
            _ => flow.gap_lines(item.gap, self.line),
        };
        let at = item.block.and_then(|b| self.places.0.get(&std::ptr::from_ref(b)).copied());
        let part = at.map_or(0, |at| {
            let n = self.seen.entry(at).or_insert(0);
            *n += 1;
            *n - 1
        });
        let fitted = self.fitted.is_some_and(|groups| uses_builder_grid(item.block, groups, part));
        if fitted && part > 0 {
            return;
        }
        // An item with no id of its own is named apart from every block's.
        let mut id = or(&item.id, || format!("{}/item-{}", how.prefix, how.k));
        if self.ids.contains(&id) {
            // A block of a third chapter by one name may stand as far down it as the second's did.
            let again = format!("{id}/{}", how.k);
            id.clone_from(&again);
            let mut n = 2;
            while self.ids.contains(&id) {
                id = format!("{again}-{n}");
                n += 1;
            }
        }
        self.ids.insert(id.clone());
        let shown = if part == 0 { self.prints.with_card(item, self.knows) } else { item };
        let shown = self.places.laid(shown);
        self.line += before + shown.lines;
        self.rows.push(Row {
            id,
            chapter: i32::try_from(how.chapter).unwrap_or(i32::MAX - 2),
            before,
            item: Some(shown),
            part,
            unwritten: !flow.book.chapters[how.chapter].written() && how.k == 0,
            opener: how.opener,
            section: how.section.map(String::from),
            fitted,
            ..Row::default()
        });
    }

    fn block(&self, i: usize) -> Option<&'b Block> {
        self.rows.get(i)?.item.as_ref()?.block?.of(self.flow.book)
    }

    /// Whether a row is a paragraph a note can stand beside.
    fn paragraph(&self, i: usize) -> bool {
        let Some(Block::Text(text)) = self.block(i) else { return false };
        let row = &self.rows[i];
        kotlin::is_blank(&text.image_asset)
            && row.item.as_ref().is_some_and(|item| item.side.is_none())
            && row.passages.is_empty()
    }

    /// A margin note spans the paragraphs round it, so its print pushes none of them down. Two notes together, a photograph
    /// or a wide figure keep their own places.
    fn pair_annotations(&mut self, first: usize) {
        let is_note = |list: &Self, i: Option<usize>| {
            i.and_then(|i| list.block(i)).is_some_and(|b| matches!(b, Block::Callout(_)))
        };
        let mut i = first;
        while i < self.rows.len() {
            let alone = !is_note(self, i.checked_sub(1)) && !is_note(self, Some(i + 1));
            let Some(whole @ Block::Callout(note)) = self.block(i).filter(|_| alone) else {
                i += 1;
                continue;
            };
            let (mut start, mut end) = (i, i + 1);
            while start > first && self.paragraph(start - 1) {
                start -= 1;
            }
            while end < self.rows.len() && self.paragraph(end) {
                end += 1;
            }
            let aside = if end - start > 1 { self.flow.annotation(whole, note) } else { None };
            let Some(aside) = aside else {
                i += 1;
                continue;
            };
            let aside = self.places.laid(aside);
            let group: Vec<Row> = self.rows.drain(start..end).collect();
            let before = group[0].before;
            let aliases = group.iter().flat_map(|r| r.aliases.iter().cloned().chain([r.id.clone()])).collect();
            let texts = |r: &Row| {
                let block = r.item.as_ref().and_then(|item| item.block).and_then(|at| at.of(self.flow.book));
                matches!(block, Some(Block::Text(_)))
            };
            let passages: Vec<Row> = group.into_iter().filter(texts).collect();
            // There is a paragraph beside it, or there would be no group.
            let Some(mut merged) = passages.first().cloned() else { return };
            if let Some(item) = &mut merged.item {
                item.side = Some(Box::new(aside));
            }
            (merged.before, merged.passages, merged.aliases) = (before, passages, aliases);
            self.rows.insert(start, merged);
            i = start + 1;
        }
    }
}

/// `ReaderTextCards`: a card's print beside the paragraph that first explains it, in the margin or in the words' own column.
struct Prints<'f, 'b> {
    flow: &'f BookFlow<'b>,
    /// One narrower measure all the illustrated paragraphs share.
    inset: OnceCell<Option<BookFlow<'b>>>,
}

const GAP: f32 = 12.0;

impl<'b> Prints<'_, 'b> {
    fn inline_width(&self) -> f32 {
        let width = self.flow.width();
        (width * 0.21).min(96.0).min(width - GAP - 252.0)
    }

    fn inset(&self) -> Option<&BookFlow<'b>> {
        let (flow, width) = (self.flow, self.flow.width() - GAP - self.inline_width());
        self.inset
            .get_or_init(|| {
                let grid = flow.grid;
                let column = (width - (grid.columns - 1) as f32 * grid.gutter) / grid.columns as f32;
                let grid = BookGrid { width, column, ..grid };
                BookFlow::new(flow.faces, flow.book, flow.known.clone(), grid, false, flow.scroll).ok()
            })
            .as_ref()
    }

    fn with_card(&self, item: Item<'b>, knows: &dyn Fn(&str) -> bool) -> Item<'b> {
        let name = match item.block {
            Some(Block::Text(text)) => Text::representative_name(text).map(String::from),
            _ => None,
        };
        let Some(name) = name.filter(|name| item.side.is_none() && knows(name)) else { return item };
        let flow = self.flow;
        let (margin, inline) = (flow.margin(), self.inline_width());
        let stack = margin.is_none() && inline < 52.0;
        let size = match margin {
            Some(margin) => {
                let card = flow.scroll.and_then(|s| s.reading).map_or(130.0, |r| r.card_width);
                margin.width().min(card).min(148.0)
            }
            None if stack => 64.0,
            None => inline,
        };
        let print = flow.pen().record(margin.map_or(flow.width(), BookFlow::width), |pen| {
            let x = if margin.is_none() && !stack { flow.width() - size } else { 0.0 };
            pen.printed(&name, x, 0.0, size, false);
            book_grid::card_height(size) + if stack { GAP } else { 0.0 }
        });
        let piece = |drawing: Drawing| neue_core::ai::report::book::book_flow::Piece {
            lines: flow.grid.lines_of(drawing.height),
            drawing,
        };
        if margin.is_some() {
            return item.beside(Item::alone(piece(print)));
        }
        // At the smallest widths the card leads the paragraph, which keeps its whole measure.
        if stack {
            let mut pieces = vec![piece(print)];
            pieces.extend(item.pieces);
            return Item { pieces, ..item };
        }
        let Some(block) = item.block else { return item };
        let mut text = match self.inset() {
            Some(inset) => inset.block(block, 0),
            None => return item,
        };
        if text.len() != 1 {
            return item;
        }
        let mut pieces = text.remove(0).pieces;
        if pieces.is_empty() {
            return item;
        }
        let first = pieces.remove(0).drawing;
        let height = first.height.max(print.height);
        let ops = first.ops.into_iter().chain(print.ops).collect();
        pieces.insert(0, piece(Drawing { width: flow.width(), height, ops }));
        Item { pieces, wide: item.wide, side: None, ..item }
    }
}

#[cfg(test)]
pub(super) mod tests {
    use neue_core::ai::report::book::book_flow::{Decks, Known};
    use neue_core::ai::report::book::book_marks::BookMarks;
    use neue_core::ai::report::book::guide_book;

    use super::super::layout::{ReaderLayout, cover_grid};
    use super::super::type_of_books;
    use super::*;

    pub fn made_up() -> GuideBook {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../fixtures/ui/reader/guide.json");
        let text = std::fs::read_to_string(path).expect("the made-up guide");
        guide_book::read(Some(&text)).expect("a guide").with_ids()
    }

    /// The book's rows in a room `width` dp wide, every card known.
    pub fn laid(book: &GuideBook, width: f32, fitted: Option<bool>, only: Option<i32>) -> Vec<Row> {
        let (faces, lay) = (type_of_books(), ReaderLayout::new(width));
        let known = Known::of(book, Decks::default(), None, BookMarks::NONE);
        let (grid, scroll) = cover_grid(width, book.home.enabled);
        let flow = BookFlow::new(&faces, book, known.clone(), lay.grid, false, Some(lay.scroll)).expect("a flow");
        let cover = BookFlow::new(&faces, book, known, grid, false, Some(scroll)).expect("a cover");
        rows_of(&flow, &cover, fitted, &|_| true, only)
    }

    fn ids(rows: &[Row]) -> Vec<&str> {
        rows.iter().map(|r| r.id.as_str()).collect()
    }

    #[test]
    fn every_block_has_its_row_and_no_two_rows_a_name() {
        let book = made_up();
        for width in [360.0, 800.0, 1200.0, 1920.0] {
            let rows = laid(&book, width, None, None);
            let names: HashSet<&str> = ids(&rows).into_iter().collect();
            assert_eq!(names.len(), rows.len(), "at {width}");
            // A kind this version does not know says nothing, and is kept in the file.
            for block in guide_book::block_ids(&book).into_iter().filter(|id| id != "against/unknown") {
                assert!(row_of(&rows, &book, &block, None).is_some(), "{block} at {width}");
            }
            for id in ["start", "start/idea", "lines/numbers", "glossary", "sources", "cover/head", "cover/contents"] {
                assert!(row_of(&rows, &book, id, None).is_some(), "{id} at {width}");
            }
            assert!(row_of(&rows, &book, "nowhere", None).is_none());
        }
    }

    /// Ai may call the first block of every chapter "b1". The reader goes by the names of its rows, so with two of one name it was thrown back
    /// from the second to the first at every turn of the wheel (B1639).
    #[test]
    fn no_two_rows_have_a_name_though_many_chapters_name_their_blocks_alike() {
        let mut book = made_up();
        for i in 0..6 {
            let mut next = book.chapters[0].clone();
            next.id = format!("more-{i}");
            book.chapters.push(next);
        }
        for width in [360.0, 1920.0] {
            let rows = laid(&book, width, None, None);
            let names: HashSet<&str> = ids(&rows).into_iter().collect();
            assert_eq!(names.len(), rows.len(), "at {width}");
        }
    }

    #[test]
    fn a_note_stands_beside_its_paragraphs_only_where_there_is_a_margin() {
        let book = made_up();
        let wide = laid(&book, 1920.0, None, None);
        let at = row_of(&wide, &book, "start/tip", None).expect("the note");
        let row = &wide[at];
        // The paragraph over it has a print in the margin already, so the note stands by the one under it.
        assert_eq!((row.id.as_str(), ids(&row.passages)), ("start/after", vec!["start/after"]));
        assert_eq!((wide[at - 1].id.as_str(), wide[at - 1].passages.len()), ("start/why", 0));
        let beside = row.item.as_ref().and_then(|item| item.side.as_deref()).expect("beside it");
        assert_eq!(beside.id, "start/tip");
        assert_eq!(row_of(&wide, &book, "start/after", None), Some(at));
        let phone = laid(&book, 360.0, None, None);
        let own = |id: &str| phone.iter().position(|r| r.id == id).expect("a row of its own");
        assert!(own("start/why") < own("start/tip") && own("start/tip") < own("start/after"));
        assert!(phone.iter().all(|r| r.passages.is_empty()));
    }

    #[test]
    fn the_builder_s_grid_takes_the_place_of_the_printed_deck() {
        let book = made_up();
        let printed = laid(&book, 1920.0, None, None);
        let shown = laid(&book, 1920.0, Some(true), None);
        let cells = |rows: &[Row]| rows.iter().filter(|r| r.id == "start/cells" && r.fitted).count();
        assert_eq!((cells(&printed), cells(&shown)), (0, 1));
        // An overview keeps the groups under it.
        assert_eq!(printed.len(), shown.len());
        assert_eq!(cells(&laid(&book, 1920.0, Some(false), None)), 0, "no groups, no grid");
        let mut old = book.clone();
        if let Block::Cells(cells) = &mut old.chapters[0].sections[1].blocks.0[0] {
            (cells.overview, cells.layout) = (false, "fitted".into());
            cells.captions.0.clear();
        }
        let (before, after) = (laid(&old, 1920.0, None, None), laid(&old, 1920.0, Some(false), None));
        assert!(after.len() < before.len(), "every printed row goes");
        assert_eq!(cells(&after), 1);
    }

    #[test]
    fn a_sheet_is_one_chapter_or_what_stands_at_the_back() {
        let book = made_up();
        let one = laid(&book, 680.0, None, Some(1));
        assert!(!one.is_empty() && one.iter().all(|r| r.chapter == 1));
        let back = laid(&book, 680.0, None, Some(IN_GLOSSARY));
        assert!(!back.is_empty() && back.iter().all(|r| r.chapter == IN_GLOSSARY));
        assert_eq!(ids(&laid(&book, 680.0, None, Some(IN_SOURCES))), [SOURCES]);
    }

    #[test]
    fn a_stepper_s_frames_are_rows_of_their_own_and_a_chapter_not_written_says_so() {
        let book = made_up();
        let rows = laid(&book, 360.0, None, None);
        let frames: Vec<usize> =
            rows.iter().filter_map(|r| frame_of(&book, r.item.as_ref())).map(|(_, frame)| frame).collect();
        assert_eq!(frames, [0, 1, 2]);
        let unwritten: Vec<i32> = rows.iter().filter(|r| r.unwritten).map(|r| r.chapter).collect();
        assert_eq!(unwritten, [3]);
        let first = rows.iter().find(|r| r.chapter == 0).expect("a chapter");
        assert!(first.opener && first.before == 4);
        let note = &rows[row_of(&rows, &book, "against/note", None).expect("the endnote")];
        assert!(note.id.ends_with("/notes") || note.aliases.contains("against/note"), "{}", note.id);
    }

    #[test]
    fn a_print_beside_a_paragraph_wants_a_card_the_pool_has() {
        let book = made_up();
        let (faces, lay) = (type_of_books(), ReaderLayout::new(360.0));
        let known = Known::of(&book, Decks::default(), None, BookMarks::NONE);
        let flow = BookFlow::new(&faces, &book, known, lay.grid, false, Some(lay.scroll)).expect("a flow");
        let cards = |knows: bool| {
            let rows = rows_of(&flow, &flow, None, &|_| knows, None);
            let row = &rows[row_of(&rows, &book, "start/why", None).expect("the paragraph")];
            row.item.as_ref().expect("an item").pieces.iter().map(|d| d.cards().len()).sum::<usize>()
        };
        assert_eq!((cards(true), cards(false)), (1, 0));
    }
}
