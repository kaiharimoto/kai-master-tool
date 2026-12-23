//! A row of the reader drawn (`ItemView` and what it holds, `BookReader.kt`): its pictures, with what reading it asks. A
//! line's board shows the step chosen, a checklist ticks, a hand keeps its answer back, the odds go between five cards and
//! six, and the person's own marks stand under it in words.

use std::rc::Rc;

use neue_core::ai::report::book::book_flow::blocks_of_play::has_board;
use neue_core::ai::report::book::book_flow::{BookFlow, Piece};
use neue_core::ai::report::book::book_freshness;
use neue_core::ai::report::book::book_grid;
use neue_core::ai::report::book::book_notes::Mark;
use neue_core::ai::report::book::guide_book::{Block, Hands, LineBlock, Odds, Stepper, Text};
use neue_core::ai::report::book::ink::Drawing;
use neue_core::kotlin;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Bias, Modifier, Node};
use neue_kit::press::Press;
use neue_kit::tokens::tokens;

use super::drawing::{Look, Moving};
use super::list::{Flows, List, beside};
use super::page::Reader;
use super::rows::{self, At, Laid, ORPHANS, Row, SOURCES};
use crate::parts;
use crate::shell::App;

/// What the parts of the reader that are pressed begin with.
pub(super) const HERE: &str = "reader:";
/// The names of the reader's own controls that say which block they are of, the block after them.
pub(super) const HIGHLIGHT: &str = "reader:highlight:";
pub(super) const NOTE: &str = "reader:note:";
pub(super) const NOTE_FIELD: &str = "reader:note-field:";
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
pub(super) const WRITE: &str = "reader:write";
/// A block's marks, in the box the pointer passes over to bring them out.
pub(super) const MARKS: &str = "reader:marks:";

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

/// A row of a hand, `block/hand`.
fn of_hand(block: &str, hand: usize) -> String {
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
        let tall = Modifier::Height(self.px(book_grid::LINE));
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
        let node = self.inside(row).outside(vec![Modifier::Width(wide), Modifier::Padding(0, above, 0, 0)]);
        ((Bias::CENTER.place(wide, room) + shift, 0), node)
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
                let note = self.item(&beside(&row.id, side), side, 0, row, true);
                let note = note.outside(vec![Modifier::Width(self.px(lay.side))]);
                Node::row(self.px(lay.gutter), Bias::START, vec![words, note])
            }
        };
        self.unwritten(row, content)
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
        let mut column = Vec::new();
        if row.id == "cover/contents" {
            column.push(Node::space().with(Modifier::Height(self.px(tokens().grid.line as f32))));
        }
        column.push(self.pictures(&row.pieces, scale, Some(&row.id)));
        Node::column(0, Bias::START, column)
    }

    fn plain(&self, row: &Row) -> Node {
        match &row.item {
            Some(item) => self.item(&row.id, item, row.part, row, false),
            None => self.pictures(&row.pieces, self.scale(), Some(&row.id)),
        }
    }

    /// `ItemView`: one item of a block, called `id`; `aside` where it stands in the margin.
    fn item(&self, id: &str, laid: &Laid, part: usize, row: &Row, aside: bool) -> Node {
        let (scale, column) = (self.scale(), &mut Vec::new());
        let Some((block, at)) = self.block(laid) else { return self.pictures(&laid.pieces, scale, Some(id)) };
        let own = block.id();
        let head = laid.id == own;
        let mark = self.reader.notes.of(&own).filter(|_| head);
        if mark.is_some_and(|m| m.highlight) {
            column.push(self.pictures(&self.label("Highlighted"), scale, None));
        }
        let ticks = |mark: Option<&Mark>| -> Vec<usize> {
            mark.iter().flat_map(|m| &m.ticks).filter_map(|i| usize::try_from(*i).ok()).collect()
        };
        let marked = self.reader.notes.of(&own);
        column.push(match block {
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
            _ => self.pictures(&laid.pieces, scale, Some(id)),
        });
        if let Block::Text(b) = block
            && head
        {
            column.extend(self.links(b, &own));
        }
        let older = !aside && self.reader.on_older_deck(row.chapter);
        if head && older {
            column.extend(self.typed_on_older(block));
        }
        if head {
            column.push(self.marked(&own, mark));
        }
        Node::column(0, Bias::START, std::mem::take(column)).with(Modifier::FillMaxWidth)
    }

    fn links(&self, text: &Text, block: &str) -> Option<Node> {
        let go = ActionStyle { goes: true, ..ActionStyle::default() };
        let links = text.links.iter().enumerate().filter(|(_, link)| link.safe()).map(|(i, link)| {
            let press = Press::new(format!("{BROWSE}{i}/{block}")).caption(&link.url);
            let words = self.kit.action(&link.label, go);
            words.pressing(press).outside(vec![self.kit.flush_start()])
        });
        let links: Vec<Node> = links.collect();
        (!links.is_empty()).then(|| {
            let line = Node::flow(self.px(16.0), neue_kit::layout::Along::At(Bias::START), 0, links);
            self.inset(line, 8.0)
        })
    }

    /// Under a block of a chapter written on an older deck: the numbers typed into it, said to be that deck's.
    fn typed_on_older(&self, block: &Block) -> Option<Node> {
        let typed = book_freshness::typed_numbers(block).ok().filter(|t| !t.is_empty())?;
        let them = if typed.len() == 1 { "it" } else { "them" };
        let name = self.reader.assistant(self.app);
        let words = format!("{}, as {name} typed {them}, not worked out again.", typed.join(", "));
        let mut pieces = self.label("From an older deck");
        pieces.extend(self.said(&words, false));
        let above = Modifier::Padding(0, self.px(book_grid::LINE), 0, 0);
        Some(self.pictures(&pieces, self.scale(), None).outside(vec![above]))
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
        if let Some(noting) = noting {
            let name = format!("{NOTE_FIELD}{block}");
            let (said, caret) = parts::written(Some(&noting.writing), &name, "");
            let field = self.kit.field_typed(said, None, "What to remember here", caret, None);
            let mut own =
                vec![field.outside(vec![Modifier::FillMaxWidth, Modifier::Press(Press::field(&name))]).named(&name)];
            let mut words = Vec::new();
            if note == noting.base {
                words.push(self.word("Keep", true, NOTE_KEEP));
                if !kotlin::is_blank(note) {
                    words.push(self.word("Remove", true, NOTE_REMOVE));
                }
            } else {
                own.push(self.kit.words("Your note changed elsewhere. The saved text is below.", true, false));
                own.push(self.kit.words(if kotlin::is_blank(note) { "Note removed" } else { note }, false, false));
                words.push(self.word("Use saved", true, NOTE_SAVED));
                words.push(self.word("Keep draft", true, NOTE_DRAFT));
            }
            words.push(self.word("Cancel", true, NOTE_CANCEL));
            own.push(Node::row(self.px(16.0), Bias::START, words));
            let own = Node::column(self.px(8.0), Bias::START, own).with(Modifier::FillMaxWidth);
            column.push(own.with(Modifier::Padding(self.px(self.body_x()), line, 0, 0)));
        } else if !kotlin::is_blank(note) {
            let mut pieces = self.label("Your note");
            pieces.extend(self.said(note, true));
            column.push(self.pictures(&pieces, self.scale(), None).outside(vec![Modifier::Padding(0, line, 0, 0)]));
        }
        let out = self.kit.touch || mark.is_some() || self.reader.passed.as_deref() == Some(block);
        let row = if out && !self.bare {
            let lit = mark.is_some_and(|m| m.highlight);
            let way = if lit { "off" } else { "on" };
            let mut words = vec![self.word(
                if lit { "Unhighlight" } else { "Highlight" },
                true,
                format!("{HIGHLIGHT}{way}/{block}"),
            )];
            if noting.is_none() {
                let words_for = if kotlin::is_blank(note) { "Note" } else { "Edit note" };
                words.push(self.word(words_for, true, format!("{NOTE}{block}")));
            }
            self.controls(words, 0.0)
        } else {
            Node::space()
        };
        column.push(row.outside(vec![Modifier::Height(line)]));
        Node::column(0, Bias::START, column)
            .with(Modifier::FillMaxWidth)
            .outside(vec![Modifier::Named(format!("{MARKS}{block}"))])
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
