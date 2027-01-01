//! A row of the reader drawn (`ItemView` and what it holds, `BookReader.kt`): its pictures, with what reading it asks. A
//! line's board shows the step chosen, a checklist ticks, a hand keeps its answer back, the odds go between five cards and
//! six, and the person's own marks stand under it in words.

use std::rc::Rc;

use neue_core::ai::report::book::book_flow::blocks_of_play::has_board;
use neue_core::ai::report::book::book_flow::{BookFlow, Piece};
use neue_core::ai::report::book::book_freshness;
use neue_core::ai::report::book::book_grid;
use neue_core::ai::report::book::book_notes::Mark;
use neue_core::ai::report::book::guide_book::{self, Block, Hands, LineBlock, Odds, Stepper, Text};
use neue_core::ai::report::book::ink::Drawing;
use neue_core::kotlin;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, INFINITY, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;

use skia_safe::textlayout::TextAlign;

use super::drawing::{self, Look, Moving, link_mark};
use super::exports;
use super::fitted;
use super::home;
use super::list::{Flows, List, beside};
use super::page::{CHAPTER, DESIGN, PARAGRAPH, Reader, TAGLINE, WORDS};
use super::rows::{self, At, Laid, ORPHANS, Row, SOURCES};
use crate::parts;
use crate::shell::App;

/// What the parts of the reader that are pressed begin with.
pub(super) const HERE: &str = "reader:";
/// The names of the reader's own controls that say which block they are of, the block after them.
pub(super) const HIGHLIGHT: &str = "reader:highlight:";
pub(super) const NOTE: &str = "reader:note:";
pub(super) const NOTE_FIELD: &str = "reader:note-field:";
/// One of a note's own words, where the keys are elsewhere: the block, a bar and the word's name.
pub(super) const NOTE_OF: &str = "reader:note-of:";
pub(super) const NOTE_KEEP: &str = "reader:note-keep";
pub(super) const NOTE_REMOVE: &str = "reader:note-remove";
pub(super) const NOTE_CANCEL: &str = "reader:note-cancel";
pub(super) const NOTE_SAVED: &str = "reader:note-saved";
pub(super) const NOTE_DRAFT: &str = "reader:note-draft";
pub(super) const FORGET: &str = "reader:forget:";
pub(super) const STEP: &str = "reader:step:";
pub(super) const FRAME: &str = "reader:frame:";
pub(super) const FIVE: &str = "reader:five:";
pub(super) const SIX: &str = "reader:six:";
pub(super) const ANSWER: &str = "reader:answer:";
pub(super) const HAD: &str = "reader:had:";
pub(super) const MISSED: &str = "reader:missed:";
pub(super) const AGAIN: &str = "reader:again:";
pub(super) const BROWSE: &str = "reader:browse:";
pub(super) const OPEN: &str = "reader:open-guide";
pub(super) const WRITE: &str = "reader:write";
/// A block's marks, in the box the pointer passes over to bring them out.
pub(super) const MARKS: &str = "reader:marks:";
/// The words at a place, as the person's own; and let go of, for Ai to change.
pub(super) const MINE: &str = "reader:mine:";
pub(super) const FREE: &str = "reader:free:";
/// Before a chapter or a section: all that is in it.
pub(super) const ALL: &str = "all:";

/// One list as it is drawn: the reader's own, or a sheet's.
pub struct Page<'a, 'f> {
    /// The kit, in the guide's own look.
    pub kit: &'a Kit,
    /// The app.
    pub app: &'a App,
    /// The reader.
    pub reader: &'a Reader,
    /// The list.
    pub list: &'a List,
    /// What makes a picture that is not made yet.
    pub flows: &'a Flows<'f>,
    /// Who a name is, and what a tag opens.
    pub look: Look<'a>,
    /// Measured and not shown: a picture is its room alone.
    pub bare: bool,
    /// A sheet over the list, which is not written in.
    pub sheet: bool,
}

/// How an item stands to the margin.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Beside {
    /// It is on its own.
    Nothing,
    /// It is what stands in the margin.
    Aside,
    /// What is suggested of it stands in the margin.
    Suggested,
    /// Its photograph stands in the margin, and is not drawn over its words again.
    Photo,
}

/// A row of a hand, `block/hand`.
pub(super) fn of_hand(block: &str, hand: usize) -> String {
    format!("{hand}/{block}")
}

impl Page<'_, '_> {
    fn px(&self, dp: f32) -> i32 {
        self.kit.px(dp)
    }

    fn scale(&self) -> f32 {
        self.list.shape.lay.scale
    }

    /// The words of the page's own column start here, in dp.
    fn body_x(&self) -> f32 {
        self.list.body_x * self.scale()
    }

    /// A picture; its places to touch are `row`'s.
    fn picture(&self, drawing: &Rc<Drawing>, scale: f32, row: Option<&str>, moving: Option<Moving<'_>>) -> Node {
        if self.bare {
            return self.room(drawing.width * scale, drawing.height * scale);
        }
        self.reader.pictures.view(self.look, drawing, scale, row, moving)
    }

    /// What is said in the place of the pictures of `row`, which is `block`'s, while its cards cannot be read, as `now` has it: a hall has no network (B1888).
    /// What changed is drawn once the row was measured with it, and not before.
    fn by_name(&self, (row, block): (&str, &str), now: impl FnOnce() -> Vec<String>) -> Vec<String> {
        let known = self.reader.by_name.borrow().get(row).cloned().unwrap_or_default();
        if !self.bare {
            let now = now();
            if now != known {
                self.reader.by_name.borrow_mut().insert(row.to_string(), now);
                self.reader.renamed.borrow_mut().push(block.to_string());
            }
        }
        known
    }

    /// The cards of a board or a hand by name, under it, while they cannot be read on it.
    fn named_under(&self, of: (&str, &str), drawn: &[Rc<Drawing>]) -> Option<Node> {
        let lines = self.by_name(of, || {
            let cards: Vec<_> = drawn.iter().flat_map(|d| drawing::nameless(self.look, d, self.scale())).collect();
            if cards.is_empty() { Vec::new() } else { vec![format!("By name: {}", drawing::in_words(&cards))] }
        });
        // In the margin of the controls that stand under it too, and no wider than the page's words.
        let words = self.kit.words(lines.first()?, false, true);
        Some(self.inset(words, 4.0).outside(vec![Modifier::Width(self.px(self.list.shape.lay.words * self.scale()))]))
    }

    fn room(&self, wide: f32, tall: f32) -> Node {
        Node::space().outside(vec![Modifier::Width(self.px(wide)), Modifier::Height(self.px(tall))])
    }

    fn pictures(&self, pieces: &[Rc<Drawing>], scale: f32, row: Option<&str>) -> Node {
        let pieces = pieces.iter().map(|d| self.picture(d, scale, row, None)).collect();
        Node::column(0, Bias::START, pieces)
    }

    /// A picture the chapters' flow makes the first time it is asked for.
    fn made(&self, name: String, make: impl FnOnce(&BookFlow<'_>) -> Option<Piece>) -> Option<Rc<Drawing>> {
        self.list.made(name, || make(self.flows.chapters()?).map(|piece| piece.drawing))
    }

    fn label(&self, words: &str) -> Vec<Rc<Drawing>> {
        self.made(format!("label/{words}"), |f| Some(f.label_piece(words, f.body()))).into_iter().collect()
    }

    fn said(&self, words: &str, body: bool) -> Vec<Rc<Drawing>> {
        self.made(format!("words/{body}/{words}"), |f| Some(f.words_piece(words, f.body(), body))).into_iter().collect()
    }

    fn block(&self, laid: &Laid) -> Option<(&Block, At)> {
        let at = laid.block?;
        Some((at.of(self.reader.book.as_ref()?)?, at))
    }

    fn inset(&self, node: Node, top: f32) -> Node {
        node.with(Modifier::Padding(self.px(self.body_x()), self.px(top), 0, 0))
    }

    /// Controls in the guide's words, a gutter between.
    fn controls(&self, words: Vec<Node>, top: f32) -> Node {
        self.inset(Node::row(self.px(16.0), Bias::START, words), top)
    }

    /// `Word`: a control in the guide's own words, with no box; quiet when it cannot be used.
    pub fn word(&self, words: &str, enabled: bool, name: impl Into<String>) -> Node {
        let tall = Modifier::HeightIn(self.px(book_grid::LINE), INFINITY);
        if self.bare {
            return Node::space().outside(vec![tall]);
        }
        let word = Node::stack((Bias::START, Bias::CENTER), vec![self.kit.label(words, !enabled)]);
        let press = Modifier::Press(Press::new(name).caption(words));
        word.outside(if enabled { vec![press, tall] } else { vec![tall] })
    }

    /// The row at `i`, its own height and no more: across the whole room, `room` pixels wide.
    pub fn row(&self, i: usize, room: i32) -> ((i32, i32), Node) {
        let (row, lay) = (&self.list.rows[i], &self.list.shape.lay);
        if self.hidden(row) {
            return ((0, 0), Node::space());
        }
        if self.sheet {
            let wide = self.px(lay.words * lay.scale);
            let above = if i == 0 { self.px(24.0) } else { self.px(lay.gap(row.before) * lay.scale) };
            let inside = if row.id == SOURCES { self.sources() } else { self.plain(row) };
            let node = inside.outside(vec![Modifier::Width(wide), Modifier::Padding(0, above, 0, 0)]);
            return ((Bias::CENTER.place(wide, room), 0), node);
        }
        let (shift, wide, above) = if row.cover {
            let scale = self.reader.cover_scale(self.list);
            let column = self.px(self.reader.cover_wide(self.list) * scale);
            let shift = if self.reader.suggesting { self.px(self.reader.shift(lay)) } else { 0 };
            (shift, column, self.px(row.before as f32 * book_grid::LINE * scale))
        } else {
            let shift = self.px(self.reader.shift(lay));
            (shift, self.px(lay.column * lay.scale), self.px(lay.gap(row.before) * lay.scale))
        };
        let mut node = self.inside(row);
        if let Some(adds) = self.adding(i) {
            node = Node::column(0, Bias::START, vec![node, adds]).with(Modifier::FillMaxWidth);
        }
        let node = node.outside(vec![Modifier::Width(wide), Modifier::Padding(0, above, 0, 0)]);
        ((Bias::CENTER.place(wide, room) + shift, 0), node)
    }

    /// While the guide is being written, under a chapter's last row: another paragraph of it, and under the last another chapter.
    fn adding(&self, i: usize) -> Option<Node> {
        let (row, book) = (&self.list.rows[i], self.reader.book.as_ref()?);
        let at = usize::try_from(row.chapter).ok().filter(|_| self.reader.authoring() && !row.cover)?;
        let next = self.list.rows.get(i + 1);
        if next.is_some_and(|next| next.chapter == row.chapter) {
            return None;
        }
        let chapter = book.chapters.get(at).filter(|chapter| !guide_book::is_view(chapter));
        let word = |words: &str, name: String| {
            let style = ActionStyle { opens: true, ..ActionStyle::default() };
            self.kit.action(words, style).pressing(Press::new(name)).outside(vec![self.kit.flush_start()])
        };
        let mut words: Vec<Node> = chapter
            .map(|chapter| word("+ Add a paragraph", format!("{PARAGRAPH}{}", chapter.id)))
            .into_iter()
            .collect();
        words.extend(next.is_none().then(|| word("+ Add a chapter", CHAPTER.to_string())));
        let above = Modifier::Padding(self.px(self.body_x()), self.px(book_grid::LINE), 0, self.px(book_grid::LINE));
        (!words.is_empty()).then(|| Node::column(0, Bias::START, words).outside(vec![above]))
    }

    /// Whether a row is a stepper's frame that is not the one shown.
    fn hidden(&self, row: &Row) -> bool {
        let Some(book) = &self.reader.book else { return false };
        rows::frame_of(book, row.item.as_ref()).is_some_and(|(b, k)| k != self.reader.frame_shown(self.app, &b.id))
    }

    fn sources(&self) -> Node {
        let mut pieces =
            self.made("sources".into(), |f| Some(f.label_piece("Sources", f.body()))).into_iter().collect::<Vec<_>>();
        for source in self.reader.book.iter().flat_map(|book| &book.sources) {
            pieces.extend(self.said(source, false));
        }
        self.pictures(&pieces, self.scale(), None)
    }

    fn inside(&self, row: &Row) -> Node {
        let (lay, scale) = (&self.list.shape.lay, self.scale());
        let content = match &row.item {
            _ if row.id == SOURCES => self.sources(),
            _ if row.id == ORPHANS => self.orphans(),
            _ if row.cover => self.cover(row, self.reader.cover_scale(self.list)),
            None => self.pictures(&row.pieces, scale, Some(&row.id)),
            Some(item) if item.side.is_none() && self.portrait(item).is_some() => {
                let side = self.px(lay.side);
                let words = self.item(&row.id, item, row.part, row, Beside::Photo);
                let words = words.outside(vec![Modifier::Width(self.px(lay.words * scale))]);
                let photo = self.portrait(item).and_then(|text| self.photo(text, side)).unwrap_or_else(Node::space);
                let photo = photo.outside(vec![Modifier::Width(side)]);
                Node::row(self.px(lay.gutter), Bias::START, vec![words, photo])
            }
            Some(item) if self.suggests_beside(item) => {
                let words = self.item(&row.id, item, row.part, row, Beside::Suggested);
                let words = words.outside(vec![Modifier::Width(self.px(lay.words * scale))]);
                let own = self.suggested(&item.id, 0).unwrap_or_else(Node::space);
                let own = own.outside(vec![Modifier::Width(self.px(lay.side))]);
                Node::row(self.px(lay.gutter), Bias::START, vec![words, own])
            }
            Some(item) => {
                let Some(side) = item.side.as_deref() else { return self.unwritten(row, self.plain(row)) };
                // The margin: a note or a formula's words beside the block, on its first line.
                let passages = if row.passages.is_empty() { std::slice::from_ref(row) } else { &row.passages[..] };
                let mut words = Vec::new();
                for (i, passage) in passages.iter().enumerate() {
                    let above = if i > 0 { self.px(lay.gap(passage.before)) } else { 0 };
                    words.push(self.plain(passage).outside(vec![Modifier::Padding(0, above, 0, 0)]));
                }
                let words =
                    Node::column(0, Bias::START, words).outside(vec![Modifier::Width(self.px(lay.words * scale))]);
                let note = self.item(&beside(&row.id, side), side, 0, row, Beside::Aside);
                let note = note.outside(vec![Modifier::Width(self.px(lay.side))]);
                Node::row(self.px(lay.gutter), Bias::START, vec![words, note])
            }
        };
        self.unwritten(row, content)
    }

    /// Whether what is suggested of a block stands beside it: in the wide desk's margin, where nothing else does.
    fn suggests_beside(&self, item: &Laid) -> bool {
        let head = item.side.is_none() && !item.wide && self.block(item).is_some_and(|(b, _)| b.id() == item.id);
        self.reader.suggesting && self.list.shape.lay.desktop && head
    }

    /// What is suggested of the block called `id`, and what can be.
    fn suggested(&self, id: &str, indent: i32) -> Option<Node> {
        let marks = self.reader.marking(self.kit).filter(|_| !self.sheet)?;
        Some(marks.of_block(&marks.target(id)?, indent))
    }

    /// A chapter with nothing in it yet, whose deck is on the builder: a way to have it written.
    fn unwritten(&self, row: &Row, content: Node) -> Node {
        if !row.unwritten || !self.reader.on_builder(self.app) {
            return content;
        }
        let go = ActionStyle { goes: true, ..ActionStyle::default() };
        let write = self.kit.action("Write it", go).pressing(Press::new(WRITE)).outside(vec![self.kit.flush_start()]);
        let from = self.px(self.list.shape.lay.grid.col(2) * self.scale());
        let at = Modifier::Padding(from, self.px(3.0 * book_grid::LINE * self.scale()), 0, 0);
        Node::stack((Bias::START, Bias::START), vec![content, write.outside(vec![at])])
    }

    /// The cover's own rows. Its contents go to their chapters, and a card on it opens.
    fn cover(&self, row: &Row, scale: f32) -> Node {
        if self.list.hierarchy
            && row.id == "cover"
            && let Some(cover) = self.home_cover(scale)
        {
            return cover;
        }
        let mut column = Vec::new();
        if self.reader.authoring() && row.id == (if self.list.hierarchy { "cover/head" } else { "cover/contents" }) {
            column.push(self.cover_actions());
        }
        if row.id == "cover/contents" {
            column.push(Node::space().with(Modifier::Height(self.px(tokens().grid.line as f32))));
        }
        column.push(self.pictures(&row.pieces, scale, Some(&row.id)));
        Node::column(0, Bias::START, column)
    }

    /// A custom home's cover: its art over the room its words leave for it, which opens the guide in the browser.
    fn home_cover(&self, scale: f32) -> Option<Node> {
        let home = &self.reader.book.as_ref()?.home;
        let art = home::has_pack(home).then(|| self.reader.art(self.app, None)).flatten();
        let make = || Some(home::cover(self.flows.cover()?, art.is_some(), self.list.shape.cover));
        let cover = self.list.home(art.is_some(), make)?;
        let words = self.picture(&cover.drawing, scale, Some("cover"), None);
        let Some(art) = art else { return Some(words) };
        let size = (self.px(cover.art.0 * scale), self.px(cover.art.1 * scale));
        let art = home::picture(art, size, Some("Guide cover artwork"));
        let art = art.pressing(Press::labelled(OPEN, "Open guide"));
        let node = Node::place(vec![(0, 0), (self.px(cover.art_x * scale), 0)], vec![words, art]);
        let tall = self.px(cover.drawing.height * scale);
        Some(node.outside(vec![Modifier::FillMaxWidth, Modifier::Height(tall)]))
    }

    /// The photograph that belongs to a paragraph, in `room` pixels; none where its pack is not here.
    fn photo(&self, text: &Text, room: i32) -> Option<Node> {
        let home = &self.reader.book.as_ref()?.home;
        let name = text.image_name()?;
        if !home.enabled || !home::has_pack(home) || home.problem().is_some() {
            return None;
        }
        Some(home::photo(self.kit, self.reader.art(self.app, Some(name))?, room, &text.image_alt))
    }

    /// The paragraph with a photograph of its own that the row draws, where there is a margin to stand it in.
    fn portrait(&self, item: &Laid) -> Option<&Text> {
        let (block, _) = self.block(item)?;
        let Block::Text(text) = block else { return None };
        let own = self.list.shape.lay.desktop && !kotlin::is_blank(&text.image_asset) && item.id == text.id;
        own.then_some(text)
    }

    fn plain(&self, row: &Row) -> Node {
        match &row.item {
            Some(item) => self.item(&row.id, item, row.part, row, Beside::Nothing),
            None => self.pictures(&row.pieces, self.scale(), Some(&row.id)),
        }
    }

    /// `ItemView`: one item of a block, called `id`; `beside` is how it stands to the margin.
    fn item(&self, id: &str, laid: &Laid, part: usize, row: &Row, beside: Beside) -> Node {
        let (scale, column) = (self.scale(), &mut Vec::new());
        if self.reader.authoring()
            && !self.sheet
            && let Some(written) = self.written(id, laid)
        {
            return written;
        }
        let Some((block, at)) = self.block(laid) else {
            let drawn = self.pictures(&laid.pieces, scale, Some(id));
            let heading = if row.opener { "chapter" } else { "section" };
            if laid.id.is_empty() || !self.shows_whose() {
                return drawn;
            }
            let key = format!("{heading}:{}", laid.id);
            let mut words = self.whose(&key, &laid.id);
            if self.kit.touch || self.reader.passed.as_deref() == Some(&*laid.id) {
                let whole = format!("{ALL}{key}");
                let mine = self.reader.own.as_ref().is_some_and(|own| own.contains(&whole));
                let (say, name) = if mine {
                    (format!("Let {} change all of it", self.reader.writer), FREE)
                } else {
                    ("Mark all of it as yours".into(), MINE)
                };
                words.push(self.word(&say, true, format!("{name}{whole}")));
            }
            // Over the heading, and not between it and the label of what comes first under it, whose word it would be taken for.
            let over = Node::flow_plain(self.px(16.0), 0, words);
            let over = self.inset(over, 0.0).outside(vec![
                Modifier::Padding(0, 0, 0, self.px(book_grid::LINE / 3.0)),
                Modifier::HeightIn(self.px(book_grid::LINE), INFINITY),
            ]);
            let all = Node::column(0, Bias::START, vec![over, drawn]).with(Modifier::FillMaxWidth);
            return all.outside(vec![Modifier::Named(format!("{MARKS}{}", laid.id))]);
        };
        let own = block.id();
        let head = laid.id == own;
        let mark = self.reader.notes.of(&own).filter(|_| head);
        if mark.is_some_and(|m| m.highlight) {
            column.push(self.pictures(&self.label("Highlighted"), scale, None));
        }
        if let Block::Text(text) = block
            && head
            && beside != Beside::Photo
            && !kotlin::is_blank(&text.image_asset)
        {
            let from = self.px(self.body_x());
            let room = self.px(self.list.shape.lay.words * scale) - from;
            column.extend(self.photo(text, room).map(|p| p.outside(vec![Modifier::Padding(from, 0, 0, 0)])));
        }
        let ticks = |mark: Option<&Mark>| -> Vec<usize> {
            mark.iter().flat_map(|m| &m.ticks).filter_map(|i| usize::try_from(*i).ok()).collect()
        };
        let marked = self.reader.notes.of(&own);
        column.push(match block {
            Block::Cells(b) if row.fitted => self.fitted((id, &own), b.overview).unwrap_or_else(Node::space),
            Block::Checklist(_) | Block::Objectives(_) => {
                let ticks = ticks(marked);
                let made = self.made(format!("check/{own}/{ticks:?}"), |f| match at.of(f.book)? {
                    whole @ Block::Checklist(b) => f.checklist(whole, b, &ticks).pieces.into_iter().next(),
                    whole @ Block::Objectives(b) => f.objectives(whole, b, &ticks).pieces.into_iter().next(),
                    _ => None,
                });
                self.pictures(made.as_slice(), scale, Some(id))
            }
            Block::Hands(b) if part < b.hands.len() => self.hand(id, b, part, marked),
            Block::Odds(b) => self.odds(id, at, b),
            Block::Stepper(b) => self.stepper(id, b, laid),
            Block::Line(b) if has_board(b) && laid.id == format!("{}/board", b.id) => self.board(id, at, b),
            Block::Board(_) | Block::Cells(_) => {
                let mut drawn = vec![self.pictures(&laid.pieces, scale, Some(id))];
                drawn.extend(self.named_under((id, &own), &laid.pieces));
                Node::column(0, Bias::START, drawn)
            }
            _ => self.pictures(&laid.pieces, scale, Some(id)),
        });
        if let Block::Text(b) = block
            && head
        {
            column.extend(self.links(b, &own));
        }
        let older = beside != Beside::Aside && self.reader.on_older_deck(row.chapter);
        if head && older {
            column.extend(self.typed_on_older(block));
        }
        if head {
            let suggested =
                if beside == Beside::Suggested { None } else { self.suggested(&own, self.px(self.body_x())) };
            let marked = suggested.is_none();
            column.push(suggested.unwrap_or_else(|| self.marked(&own, mark)));
            if marked {
                // The words of the marks come out as the pointer passes any of the block, not only the line under it.
                let whole = Node::column(0, Bias::START, std::mem::take(column)).with(Modifier::FillMaxWidth);
                return whole.outside(vec![Modifier::Named(format!("{MARKS}{own}"))]);
            }
        }
        Node::column(0, Bias::START, std::mem::take(column)).with(Modifier::FillMaxWidth)
    }

    /// `EditableItem`: a row with its passages to write in, and none of its places to touch: the whole of it when it has
    /// one, a word under it for each when it has several.
    fn written(&self, id: &str, laid: &Laid) -> Option<Node> {
        let edits = self.reader.passages_of(id);
        let kit = self.kit;
        let mut column = vec![self.pictures(&laid.pieces, self.scale(), None)];
        if let [one] = &edits[..] {
            let name = format!("Edit {}", kotlin::lowercase(&one.title));
            // A section of no title has nothing of its own between this and its first words.
            let below = if one.title == "Section" { self.px(8.0) } else { 0 };
            column.push(kit.label(&name, true).with(Modifier::Padding(0, self.px(8.0), 0, below)));
            let press = Press::labelled(format!("{WORDS}{id}/0"), name.clone()).caption(name);
            let node = Node::column(0, Bias::START, column).with(Modifier::FillMaxWidth);
            return Some(node.outside(vec![Modifier::Press(press)]));
        }
        for (i, edit) in edits.iter().enumerate() {
            let named = match edit.title.as_str() {
                _ if !kotlin::is_blank(&edit.place.card) => edit.place.card.clone(),
                "Endnote" => format!("endnote {}", i + 1),
                title => kotlin::lowercase(title),
            };
            let opens = ActionStyle { opens: true, ..ActionStyle::default() };
            let edit = kit.action(&format!("Edit {named}"), opens).pressing(Press::new(format!("{WORDS}{id}/{i}")));
            column.push(edit.outside(vec![kit.flush_start()]));
        }
        (!edits.is_empty()).then(|| Node::column(0, Bias::START, column).with(Modifier::FillMaxWidth))
    }

    /// `CoverActions`: what can be done with the cover, over it while the guide is written in.
    fn cover_actions(&self) -> Node {
        let kit = self.kit;
        let opens = ActionStyle { opens: true, ..ActionStyle::default() };
        let primary = ActionStyle { primary: true, ..ActionStyle::default() };
        let act = |words: &str, name: &str, style| {
            kit.action(words, style).pressing(Press::new(name)).outside(vec![kit.flush_start()])
        };
        let mut row = Vec::new();
        if self.list.hierarchy {
            let opening = exports::opening(self.app).is_some();
            let style = ActionStyle { disabled: opening, ..primary };
            let press = Press::new(OPEN).unless(opening, None);
            let open = kit.action(if opening { "Opening\u{2026}" } else { "Open guide" }, style).pressing(press);
            row.push(open.outside(vec![kit.flush_start()]));
        }
        row.extend([act("Guide design", DESIGN, opens), act("Edit key tagline", TAGLINE, opens)]);
        Node::flow_plain(self.px(16.0), 0, row)
    }

    /// The deck in the builder's own grid, as wide as the words' column has room.
    fn fitted(&self, (id, block): (&str, &str), overview: bool) -> Option<Node> {
        let lay = &self.list.shape.lay;
        let wide = self.px(if self.sheet { lay.words * lay.scale } else { lay.column * lay.scale });
        let grids = self.reader.grids(self.app, wide as f32 / self.kit.density, overview)?;
        let deck = self.reader.fitted.as_ref()?;
        let palette = self.app.builder.prefs.group_palette.as_str();
        let lines = self.by_name((id, block), || deck.in_words(&grids, self.look));
        if !lines.is_empty() {
            let lines = lines.iter().map(|line| self.kit.words(line, false, false)).collect();
            return Some(Node::column(self.px(8.0), Bias::START, lines).outside(vec![Modifier::Width(wide)]));
        }
        Some(fitted::view((deck, &grids), self.look, &self.reader.pictures, id, (palette, overview)))
    }

    fn links(&self, text: &Text, block: &str) -> Option<Node> {
        let go = ActionStyle { goes: true, ..ActionStyle::default() };
        let links = text.links.iter().enumerate().filter(|(_, link)| link.safe()).map(|(i, link)| {
            let press = Press::new(format!("{BROWSE}{i}/{block}")).caption(&link.url);
            if let Some(mark) = link.youtube_mark() {
                // The mark shares the label's place to press, and says nothing of its own.
                let label = self.kit.words_line(&link.label, false, TextAlign::Left);
                let mut row = vec![link_mark(self.kit, mark), label.with(Modifier::Padding(self.px(6.0), 0, 0, 0))];
                if !link.label.ends_with('\u{2192}') {
                    let arrow = self.kit.words_line(" \u{2192}", false, TextAlign::Left);
                    row.push(arrow.outside(vec![Modifier::Silent]));
                }
                let least = if self.kit.touch { 48.0 } else { tokens().grid.line as f32 };
                let side = self.px(8.0);
                return Node::row(0, Bias::CENTER, row).outside(vec![
                    self.kit.flush_start(),
                    Modifier::Press(press),
                    Modifier::HeightIn(self.px(least), INFINITY),
                    Modifier::Padding(side, 0, side, 0),
                ]);
            }
            let words = self.kit.action(&link.label, go);
            words.pressing(press).outside(vec![self.kit.flush_start()])
        });
        let links: Vec<Node> = links.collect();
        (!links.is_empty()).then(|| {
            let line = Node::flow_plain(self.px(16.0), 0, links);
            self.inset(line, 8.0)
        })
    }

    /// Under a block of a chapter written on an older deck: the numbers typed into it, said to be that deck's.
    fn typed_on_older(&self, block: &Block) -> Option<Node> {
        let words = self.typed(block)?;
        let mut pieces = self.label("From an older deck");
        pieces.extend(self.said(&words, false));
        let above = Modifier::Padding(0, self.px(book_grid::LINE), 0, 0);
        Some(self.pictures(&pieces, self.scale(), None).outside(vec![above]))
    }

    fn typed(&self, block: &Block) -> Option<String> {
        let typed = book_freshness::typed_numbers(block).ok().filter(|t| !t.is_empty())?;
        let them = if typed.len() == 1 { "it" } else { "them" };
        let name = self.reader.assistant(self.app);
        Some(format!("{}, as {name} typed {them}, not worked out again.", typed.join(", ")))
    }

    /// The same words for a listener, where they stand under a block of the chapter at `chapter`.
    pub(super) fn typed_words(&self, chapter: usize, block: &Block) -> Option<String> {
        let older = self.reader.on_older_deck(i32::try_from(chapter).ok()?);
        Some(format!("From an older deck: {}", self.typed(block).filter(|_| older)?))
    }

    /// A custom home's cover as it is written.
    pub(super) fn home_words(&self) -> Option<Vec<Rc<Drawing>>> {
        let home = &self.reader.book.as_ref()?.home;
        let art = home::has_pack(home).then(|| self.reader.art(self.app, None)).flatten().is_some();
        let make = || Some(home::cover(self.flows.cover()?, art, self.list.shape.cover));
        Some(vec![Rc::clone(&self.list.home(art, make)?.drawing)])
    }

    /// `PuzzleHand`: its cards and the question first, its answer once asked for, then the person's own grade.
    fn hand(&self, id: &str, block: &Hands, i: usize, mark: Option<&Mark>) -> Node {
        let hand = &block.hands[i];
        let graded = mark.and_then(|m| m.graded(i32::try_from(i).unwrap_or(i32::MAX)));
        let asks = !kotlin::is_blank(&hand.verdict) || !kotlin::is_blank(&hand.answer);
        let name = of_hand(&block.id, i);
        let shown = self.reader.answered.get(&name).copied().unwrap_or(graded.is_some());
        let answer = shown || !asks;
        let made = self.made(format!("hand/{name}/{answer}"), |f| Some(f.puzzle(hand, answer)));
        let mut column = vec![self.pictures(made.as_slice(), self.scale(), Some(id))];
        column.extend(self.named_under((&name, &block.id), made.as_slice()));
        if asks {
            let words = match graded {
                _ if !shown => vec![self.word("Show the answer", true, format!("{ANSWER}{name}"))],
                None => vec![
                    self.word("I had it", true, format!("{HAD}{name}")),
                    self.word("I missed it", true, format!("{MISSED}{name}")),
                ],
                Some(got) => vec![
                    self.word(if got { "You had it" } else { "You missed it" }, false, ""),
                    self.word("Try again", true, format!("{AGAIN}{name}")),
                ],
            };
            column.push(self.controls(words, 0.0));
        }
        Node::column(0, Bias::START, column)
    }

    /// `OddsView`: the same rows worked out again by the app for five cards or six.
    fn odds(&self, id: &str, at: At, block: &Odds) -> Node {
        let hand = self.reader.odds.get(&block.id).copied().unwrap_or(block.hand);
        let made = self
            .made(format!("odds/{}/{hand}", block.id), |f| f.odds_of(at.of(f.book)?, hand)?.pieces.into_iter().next());
        let mut column = vec![self.pictures(made.as_slice(), self.scale(), Some(id))];
        if matches!(block.hand, 5 | 6) {
            let five = self.word("Five cards", hand != 5, format!("{FIVE}{}", block.id));
            let six = self.word("Six cards", hand != 6, format!("{SIX}{}", block.id));
            column.push(self.controls(vec![five, six], 0.0));
        }
        Node::column(0, Bias::START, column)
    }

    /// `StepperView`: the frame shown, and the ways to the one before and after.
    fn stepper(&self, id: &str, block: &Stepper, laid: &Laid) -> Node {
        let mut column = vec![self.pictures(&laid.pieces, self.scale(), Some(id))];
        column.extend(self.named_under((id, &block.id), &laid.pieces));
        let at = self.reader.frame_shown(self.app, &block.id);
        let of = self.reader.frames_of(self.list, &block.id);
        if of > 1 {
            column.push(self.back_and_next(FRAME, &block.id, (at, of - 1), book_grid::LINE * self.scale()));
        }
        Node::column(0, Bias::START, column)
    }

    /// Back a step and Next step, from `at` of `last`; each names the step it goes to.
    fn back_and_next(&self, does: &str, block: &str, (at, last): (usize, usize), top: f32) -> Node {
        let back = self.word("Back a step", at > 0, format!("{does}{}/{block}", at.saturating_sub(1)));
        let next = self.word("Next step", at < last, format!("{does}{}/{block}", at + 1));
        self.controls(vec![back, next], top)
    }

    /// `LineBoard`: the board after the step chosen, the last to begin with, its cards on their way from the board before.
    fn board(&self, id: &str, at: At, block: &LineBlock) -> Node {
        let last = block.line.steps.len() - 1;
        let step = self.reader.step_shown(self.app, &block.id).unwrap_or(last).min(last);
        let made = board_drawing(self.list, self.flows, at, block, step);
        let glide = self.reader.glide.as_ref().filter(|g| g.block == block.id && !self.sheet);
        let moving = glide.map(|g| Moving { from: &g.from, done: g.done() });
        let board = made.iter().map(|d| self.picture(d, self.scale(), Some(id), moving)).collect();
        let mut column = vec![Node::column(0, Bias::START, board)];
        column.extend(self.named_under((id, &block.id), made.as_slice()));
        if last > 0 {
            column.push(self.back_and_next(STEP, &block.id, (step, last), 0.0));
        }
        Node::column(0, Bias::START, column)
    }

    /// `Marked`: the person's note, and Highlight and Note under a block as the pointer passes it, always for a finger and
    /// once the block is marked.
    fn marked(&self, block: &str, mark: Option<&Mark>) -> Node {
        let line = self.px(book_grid::LINE);
        let note = mark.map_or("", |m| m.note.as_str());
        let mut column = Vec::new();
        let noting = self.reader.noting.as_ref().filter(|n| n.block == block && n.sheet == self.sheet);
        let begun = self.reader.begun.iter().find(|b| b.block == block && noting.is_none());
        let writing = noting.is_some() || begun.is_some();
        if writing {
            let name = format!("{NOTE_FIELD}{block}");
            let (said, caret) =
                parts::written(noting.map(|n| &n.writing), &name, begun.map_or("", |b| b.text.as_str()));
            let base = noting.map(|n| &n.base).or(begun.map(|b| &b.base));
            let of = |word: &str| if noting.is_some() { word.to_string() } else { format!("{NOTE_OF}{block}|{word}") };
            let field = self.kit.field_typed(said, None, "What to remember here. Only you see it.", caret, None);
            let mut own =
                vec![field.outside(vec![Modifier::FillMaxWidth, Modifier::Press(Press::field(&name))]).named(&name)];
            let mut words = Vec::new();
            if base.is_some_and(|base| note == base) {
                words.push(self.word("Keep", true, of(NOTE_KEEP)));
                if !kotlin::is_blank(note) {
                    words.push(self.word("Remove", true, of(NOTE_REMOVE)));
                }
            } else {
                own.push(self.kit.words("Your note changed elsewhere. The saved text is below.", true, false));
                own.push(self.kit.words(if kotlin::is_blank(note) { "Note removed" } else { note }, false, false));
                words.push(self.word("Use saved", true, of(NOTE_SAVED)));
                words.push(self.word("Keep draft", true, of(NOTE_DRAFT)));
            }
            words.push(self.word("Cancel", true, of(NOTE_CANCEL)));
            own.push(Node::row(self.px(16.0), Bias::START, words));
            let own = Node::column(self.px(8.0), Bias::START, own).with(Modifier::FillMaxWidth);
            column.push(own.with(Modifier::Padding(self.px(self.body_x()), line, 0, 0)));
        } else if !kotlin::is_blank(note) {
            let mut pieces = self.label("Your note");
            pieces.extend(self.said(note, true));
            column.push(self.pictures(&pieces, self.scale(), None).outside(vec![Modifier::Padding(0, line, 0, 0)]));
        }
        let out = self.kit.touch || mark.is_some() || self.reader.passed.as_deref() == Some(block);
        let whose = self.whose(&format!("block:{block}"), block);
        // Under a finger's every paragraph only what is so of it: whose it is, or what can be done with any.
        let out = out && (!self.kit.touch || whose.is_empty());
        let row = if (out || !whose.is_empty()) && !self.bare {
            let lit = mark.is_some_and(|m| m.highlight);
            let way = if lit { "off" } else { "on" };
            let mut words = whose;
            if out {
                let light = if lit { "Unhighlight" } else { "Highlight" };
                words.push(self.word(light, true, format!("{HIGHLIGHT}{way}/{block}")));
            }
            if out && !writing {
                let words_for = if kotlin::is_blank(note) { "Note" } else { "Edit note" };
                words.push(self.word(words_for, true, format!("{NOTE}{block}")));
            }
            self.controls(words, 0.0)
        } else {
            Node::space()
        };
        column.push(row.outside(vec![Modifier::HeightIn(line, INFINITY)]));
        Node::column(0, Bias::START, column).with(Modifier::FillMaxWidth)
    }

    /// Whose the words at a place are, while that is shown: *Yours*, and the way to let go of them or to take them as one's own, as the pointer
    /// passes `id` and always for a finger.
    fn whose(&self, key: &str, id: &str) -> Vec<Node> {
        let Some(own) = self.reader.own.as_ref().filter(|_| self.shows_whose()) else { return Vec::new() };
        let (yours, out) = (own.contains(key), self.kit.touch || self.reader.passed.as_deref() == Some(id));
        let mut words = Vec::new();
        if yours {
            words.push(self.word("Yours", false, ""));
        }
        // On a phone it is pressed at a heading, for all that is under it, and not offered at each paragraph.
        if out && (yours || !self.kit.touch || !key.starts_with("block:")) {
            let (say, name) = if yours { ("Let Ai change this", FREE) } else { ("Mark as yours", MINE) };
            words.push(self.word(&say.replace("Ai", &self.reader.writer), true, format!("{name}{key}")));
        }
        words
    }

    fn shows_whose(&self) -> bool {
        self.reader.show_own && self.reader.own.is_some() && !self.bare && !self.sheet
    }

    /// `Orphans`: marks on parts a rewrite took out, which go when the person says and not before.
    fn orphans(&self) -> Node {
        let mut column = vec![
            self.kit.label("Your notes on parts rewritten", false),
            self.kit.words(
                "The guide was rewritten and these parts are gone. Your notes stay until you remove them.",
                false,
                false,
            ),
        ];
        let book = self.reader.book.as_ref();
        for mark in book.iter().flat_map(|book| self.reader.notes.orphans(book)) {
            let said = if kotlin::is_blank(&mark.note) { "A highlight" } else { &mark.note };
            let words = self.kit.words(said, false, false).weighted(1.0, true);
            let gone = self.word("Remove", true, format!("{FORGET}{}", mark.block));
            column.push(Node::row(self.px(12.0), Bias::CENTER, vec![words, gone]).with(Modifier::FillMaxWidth));
        }
        Node::column(self.px(8.0), Bias::START, column).with(Modifier::FillMaxWidth)
    }
}

/// A line's board after `step`, made once.
pub fn board_drawing(list: &List, flows: &Flows<'_>, at: At, block: &LineBlock, step: usize) -> Option<Rc<Drawing>> {
    list.made(format!("board/{}/{step}", block.id), || {
        let flow = flows.chapters()?;
        let whole = at.of(flow.book)?;
        flow.line_board(whole, block, step).pieces.into_iter().next().map(|piece| piece.drawing)
    })
}
