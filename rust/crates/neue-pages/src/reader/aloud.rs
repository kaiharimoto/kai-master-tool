//! The guide as a screen reader is told it. What is read here is drawn, and a picture says nothing: so while somebody listens, the
//! rows in sight are told beside their pictures, in the book's order, as [`guide_aloud`] says each block: its headings, its
//! paragraphs, its tables a row at a time, and a figure by its values. The row before what is in sight and the one after are told
//! too, which is how a listener comes to them.
//!
//! None of it is made while nobody listens.

use std::ops::Range;
use std::rc::Rc;

use neue_core::ai::report::book::book_flow::Decks;
use neue_core::ai::report::book::guide_aloud::{Aloud, Heard, Kind};
use neue_core::ai::report::book::guide_book::{Block, Checklist, GuideBook, Objectives};
use neue_core::ai::report::book::guide_reading_html::Reading;
use neue_core::ai::report::book::ink::{Drawing, Op, Words};
use neue_core::kotlin;
use neue_kit::layout::{Modifier, Node};
use neue_kit::reader::{Is, What};

use super::item::{Page, of_hand};
use super::list::List;
use super::page::Reader;
use super::rows::{self, At, GLOSSARY_ROW, IN_GLOSSARY, Laid, ORPHANS, Row, SOURCES};
use crate::shell::App;

/// What a thing told is known as, from one frame to the next.
const TOLD: &str = "reader:told:";

/// How many rows a block may go on for with none that names it.
const MORE: usize = 64;

/// What a row says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Says {
    /// A chapter's number, title and summary.
    Chapter(usize),
    /// A section's title.
    Section(usize, usize),
    /// A block, whichever of its rows this is.
    Block(At),
    /// One hand of a block of them.
    Hand(At, usize),
    /// One frame of a stepper.
    Frame(At, usize),
    /// A line's board, after the step shown.
    Board(At),
    /// The notes at a section's end.
    Notes(usize, usize),
    /// The guide's sources.
    Sources,
    /// What the row's pictures are written with: the cover, the glossary.
    Written(usize),
}

/// What the row at `i` says, in the book's order.
fn says(list: &List, book: &GuideBook, i: usize) -> Vec<Says> {
    let row = &list.rows[i];
    if row.id == ORPHANS {
        // Its words are the kit's own, and are heard as they stand.
        return Vec::new();
    }
    if row.id == SOURCES {
        return vec![Says::Sources];
    }
    let Some(chapter) = usize::try_from(row.chapter).ok().filter(|c| *c < book.chapters.len()) else {
        return vec![Says::Written(i)];
    };
    let of = &book.chapters[chapter];
    if row.opener && row.id == of.id {
        return vec![Says::Chapter(chapter)];
    }
    let section = row.section.as_ref().and_then(|id| of.sections.iter().position(|s| s.id == *id));
    let mut out = Vec::new();
    // The first row of a section is its head, drawn or not.
    if let Some(si) = section.filter(|si| row.aliases.contains(&of.sections[*si].id)) {
        out.push(Says::Section(chapter, si));
    }
    let noted = |si: &usize| {
        let notes = of.sections[*si].blocks.0.iter().filter(|b| matches!(b, Block::Note(_)));
        row.id.ends_with("/notes") && notes.map(Block::id).any(|id| row.aliases.contains(&id))
    };
    if let Some(si) = section.filter(noted) {
        out.push(Says::Notes(chapter, si));
        return out;
    }
    let mut laid: Vec<(At, &Laid, usize)> = Vec::new();
    let rows = if row.passages.is_empty() { std::slice::from_ref(row) } else { &row.passages[..] };
    for own in rows {
        laid.extend(own.item.as_ref().and_then(|item| Some((item.block?, item, own.part))));
    }
    laid.extend(row.item.as_ref().and_then(|item| item.side.as_deref()).and_then(|side| Some((side.block?, side, 0))));
    laid.sort_by_key(|(at, ..)| at.block);
    for (at, item, part) in laid {
        out.push(match at.of(book) {
            Some(Block::Hands(b)) if part < b.hands.len() => Says::Hand(at, part),
            Some(Block::Stepper(_)) => match rows::frame_of(book, Some(item)) {
                Some((_, frame)) => Says::Frame(at, frame),
                None => Says::Block(at),
            },
            Some(Block::Line(b)) if item.id == format!("{}/board", b.id) => Says::Board(at),
            _ => Says::Block(at),
        });
    }
    if !out.is_empty() {
        return out;
    }
    // More of the block before it, which has said itself, or words of the page's own.
    let over = (0..i).rev().map(|k| &list.rows[k]).take_while(|over| over.section == row.section && !over.opener);
    let block = over.take(MORE).find_map(|over| over.item.as_ref()?.block);
    block.filter(|_| !row.opener).map_or_else(|| vec![Says::Written(i)], |at| vec![Says::Block(at)])
}

/// The words a picture is written with, each run of lines that go on in one size together.
fn written(pieces: &[Rc<Drawing>]) -> Vec<Heard> {
    let mut out: Vec<(String, Words)> = Vec::new();
    for op in pieces.iter().flat_map(|piece| piece.flat()) {
        let Op::Text(words) = op else { continue };
        if kotlin::is_blank(&words.text) {
            continue;
        }
        if let Some((said, last)) = out.last_mut() {
            let down = words.baseline - last.baseline;
            let same = words.size.to_bits() == last.size.to_bits() && words.weight == last.weight;
            if same && (0.0..=words.size * 2.0).contains(&down) && (down > 0.0 || words.x > last.x) {
                said.push(' ');
                said.push_str(kotlin::trim(&words.text));
                *last = words.clone();
                continue;
            }
        }
        out.push((kotlin::trim(&words.text).to_string(), words.clone()));
    }
    out.into_iter().map(|(said, _)| Heard::plain(said)).collect()
}

impl Page<'_, '_> {
    /// What `says` is, in words; made once for how the page stands.
    fn heard<'a>(&self, book: &GuideBook, says: Says, aloud: &dyn Fn() -> Option<Aloud<'a>>) -> Rc<Vec<Heard>> {
        let of = |at: At| at.of(book);
        let id = |at: At| of(at).map(Block::id).unwrap_or_default();
        let state = match says {
            Says::Block(at) => format!("{:?}{:?}", self.reader.notes.of(&id(at)), self.reader.odds.get(&id(at))),
            Says::Hand(at, i) => format!("{:?}{}", self.reader.notes.of(&id(at)), self.answered(&id(at), i)),
            Says::Frame(at, _) => format!("{:?}", self.reader.notes.of(&id(at))),
            Says::Board(at) => format!("{:?}", self.reader.step_shown(self.app, &id(at))),
            _ => String::new(),
        };
        let key = format!("{says:?} {} {state}", self.reader.authoring());
        if let Some(made) = self.list.heard.borrow().get(&key) {
            return Rc::clone(made);
        }
        let made = Rc::new(aloud().map(|aloud| self.make(book, says, &aloud)).unwrap_or_default());
        self.list.heard.borrow_mut().insert(key, Rc::clone(&made));
        made
    }

    /// Whether the answer to a hand is shown.
    fn answered(&self, block: &str, hand: usize) -> bool {
        let mark = self.reader.notes.of(block);
        let graded = mark.and_then(|m| m.graded(i32::try_from(hand).unwrap_or(i32::MAX)));
        self.reader.answered.get(&of_hand(block, hand)).copied().unwrap_or(graded.is_some())
    }

    fn make(&self, book: &GuideBook, says: Says, aloud: &Aloud<'_>) -> Vec<Heard> {
        let nothing = Vec::new;
        match says {
            Says::Chapter(ci) => {
                let chapter = &book.chapters[ci];
                let mut out = nothing();
                if !kotlin::is_blank(&chapter.part) && (ci == 0 || book.chapters[ci - 1].part != chapter.part) {
                    out.push(Heard::plain(chapter.part.as_str()));
                }
                out.push(Heard::heading(2, format!("Chapter {}: {}", ci + 1, aloud.words(&chapter.title))));
                out.push(Heard::plain(aloud.words(&chapter.summary)));
                out
            }
            Says::Section(ci, si) => vec![Heard::heading(3, aloud.words(&book.chapters[ci].sections[si].title))],
            Says::Notes(ci, si) => {
                let notes = book.chapters[ci].sections[si].blocks.0.iter().filter(|b| matches!(b, Block::Note(_)));
                notes.flat_map(|b| aloud.block(b, true)).collect()
            }
            Says::Sources => {
                let own = book.sources.iter().map(|source| Heard::plain(aloud.words(source)));
                std::iter::once(Heard::heading(2, "Sources")).chain(own).collect()
            }
            Says::Written(i) => self.of_pictures(book, &self.list.rows[i]),
            Says::Block(at) => {
                let Some(block) = at.of(book) else { return nothing() };
                let mut own = block.clone();
                if let Block::Odds(odds) = &mut own {
                    odds.hand = self.reader.odds.get(&odds.id).copied().unwrap_or(odds.hand);
                }
                let mut out = aloud.block(&own, true);
                // Each line of a list to tick is a switch of its own, which says it and whether it is.
                if matches!(own, Block::Checklist(_) | Block::Objectives(_)) && !self.reader.authoring() {
                    out.retain(|heard| heard.line.is_none());
                }
                out.extend(self.typed_words(at.chapter, block).map(Heard::plain));
                out
            }
            Says::Hand(at, i) => {
                let Some(Block::Hands(hands)) = at.of(book) else { return nothing() };
                let mut one = hands.clone();
                one.hands = hands.hands.get(i).cloned().into_iter().collect();
                let shown = self.answered(&hands.id, i);
                for hand in one.hands.iter_mut().filter(|_| !shown) {
                    (hand.verdict, hand.answer) = Default::default();
                }
                let mut out = aloud.block(&Block::Hands(one), false);
                if let Some(first) = out.iter_mut().find(|heard| heard.line == Some(0)) {
                    let cards = first.words.trim_start_matches("1. ").to_string();
                    first.words = format!("Hand {} of {}: {cards}", i + 1, hands.hands.len());
                }
                if i > 0 {
                    out.retain(|heard| heard.line.is_some());
                }
                out
            }
            Says::Frame(at, k) => {
                let Some(block) = at.of(book) else { return nothing() };
                let own = |heard: &Heard| heard.line.map_or(k == 0, |line| line == k);
                aloud.block(block, true).into_iter().filter(own).collect()
            }
            Says::Board(at) => {
                let Some(Block::Line(line)) = at.of(book) else { return nothing() };
                let last = line.line.steps.len().saturating_sub(1);
                let step = self.reader.step_shown(self.app, &line.id).unwrap_or(last).min(last);
                let kind = |name: &str| self.flows.chapters().and_then(|flow| (flow.known.kind)(name));
                Aloud::board(line, step, &kind).into_iter().collect()
            }
        }
    }

    /// The cover's words and the glossary's, which stand in their pictures alone.
    fn of_pictures(&self, book: &GuideBook, row: &Row) -> Vec<Heard> {
        let home = (row.cover && row.pieces.is_empty() && row.id == "cover").then(|| self.home_words()).flatten();
        let pieces = home.as_deref().or_else(|| row.item.as_ref().map(|item| &item.pieces[..])).unwrap_or(&row.pieces);
        let mut out = written(pieces);
        if row.id == "cover/contents" {
            // Every line of it is a button that says the chapter it goes to.
            out = vec![Heard::plain("Contents")];
        }
        for (i, heard) in out.iter_mut().enumerate() {
            let level = match () {
                () if row.cover && kotlin::equals_ignore_case(&heard.words, &book.title) => 1,
                () if row.id == "cover/contents" || row.id == GLOSSARY_ROW => 2,
                () if row.chapter == IN_GLOSSARY && i == 0 => 3,
                () => continue,
            };
            heard.kind = Kind::Heading(level);
        }
        out
    }
}

/// `heard` as the page holds it: a box for each where it stands about, as much of `size` as it is long.
fn stood(heard: &[Heard], known: &str, (wide, tall): (i32, i32)) -> Node {
    let whole: usize = heard.iter().map(|h| h.long() + 24).sum();
    let (mut at, mut nodes, mut past) = (Vec::new(), Vec::new(), 0_usize);
    let down = |past: usize, of: usize, tall: i32| (past as f64 / of.max(1) as f64 * f64::from(tall)) as i32;
    for (n, own) in heard.iter().enumerate() {
        let (top, end) = (down(past, whole, tall), down(past + own.long() + 24, whole, tall));
        past += own.long() + 24;
        let high = (end - top).max(1);
        let name = format!("{known}/{n}");
        let sized = vec![Modifier::Width(wide), Modifier::Height(high)];
        let node = match &own.kind {
            Kind::Heading(level) => {
                Node::space().with(is(Is::a(What::Heading).called(&own.words).level(*level).stands(&name)))
            }
            Kind::Words => Node::space().with(is(Is::a(What::Words).called(&own.words).stands(&name))),
            Kind::Table(rows) => {
                let each = high / i32::try_from(rows.len()).unwrap_or(i32::MAX).max(1);
                let row = |(k, words): (usize, &String)| {
                    let own = is(Is::a(What::Words).called(words).stands(&format!("{name}/{k}")));
                    let own = Node::space().with(own);
                    let own = own.outside(vec![Modifier::Width(wide), Modifier::Height(each.max(1))]);
                    ((0, i32::try_from(k).unwrap_or(0) * each), own)
                };
                let (places, own_rows) = rows.iter().enumerate().map(row).unzip();
                let called = if own.words.is_empty() { "Table".into() } else { format!("Table: {}", own.words) };
                Node::place(places, own_rows).with(is(Is::a(What::List).called(called).known(&name)))
            }
        };
        at.push((0, top));
        nodes.push(node.outside(sized));
    }
    Node::place(at, nodes).outside(vec![Modifier::Width(wide), Modifier::Height(tall)])
}

fn is(is: Is) -> Modifier {
    Modifier::Is(Box::new(is))
}

/// The rows `shown`, as `drawn` draws them, and before each what it says. A block that takes several rows says itself once, before
/// the first of them that is told, and stands over them all.
pub(super) fn told(
    page: &Page<'_, '_>,
    tops: &[i32],
    shown: &[usize],
    room: i32,
    drawn: &dyn Fn(usize) -> ((i32, i32), Node),
) -> (Vec<(i32, i32)>, Vec<Node>) {
    let list = page.list;
    let Some(book) = page.reader.book.as_deref() else {
        return shown.iter().map(|i| drawn(*i)).unzip();
    };
    let stands = |i: &usize| tops[i + 1] > tops[*i];
    let before = shown.first().and_then(|first| (0..*first).rev().find(stands));
    let after = shown.last().and_then(|last| (last + 1..list.rows.len()).find(stands));
    let flow = page.flows.chapters();
    let reading = flow.map(|flow| Reading {
        decks: Decks { main: flow.known.main, extra: flow.known.extra, side: flow.known.side },
        marks: flow.known.marks,
        kind: Some(Rc::clone(&flow.known.kind)),
        ..Reading::plain(page.flows.notes)
    });
    let aloud = || {
        let (flow, reading) = (flow?, reading.clone()?);
        Some(Aloud::new(flow.book, flow.known.clone(), (*flow.refs).clone(), reading))
    };
    let (mut at, mut nodes): (Vec<(i32, i32)>, Vec<Node>) = (Vec::new(), Vec::new());
    let mut told: Vec<Says> = Vec::new();
    for i in before.into_iter().chain(shown.iter().copied()).chain(after) {
        let own = says(list, book, i);
        let fresh: Vec<Says> = own.iter().copied().filter(|says| !told.contains(says)).collect();
        let mut heard: Vec<(String, Heard)> = Vec::new();
        for says in &fresh {
            for one in page.heard(book, *says, &aloud).iter().filter(|h| h.long() > 0) {
                // A block named as its section is says its name once.
                let again =
                    matches!(one.kind, Kind::Heading(_)) && heard.last().is_some_and(|(_, h)| h.words == one.words);
                if !again {
                    heard.push((format!("{says:?}"), one.clone()));
                }
            }
        }
        if !heard.is_empty() {
            let over = over(list, book, &own, i);
            let (top, end) = (tops[over.start], tops[over.end]);
            let words: Vec<Heard> = heard.into_iter().map(|(_, heard)| heard).collect();
            let sheet = if page.sheet { "sheet:" } else { "" };
            let known = format!("{TOLD}{sheet}{:?}", fresh[0]);
            at.push((0, top));
            nodes.push(stood(&words, &known, (room, end - top)));
        }
        told.extend(fresh);
        if shown.contains(&i) {
            let (place, node) = drawn(i);
            at.push(place);
            nodes.push(node);
        }
    }
    (at, nodes)
}

/// The rows round `i` that say no more than it does: a block's others.
fn over(list: &List, book: &GuideBook, own: &[Says], i: usize) -> Range<usize> {
    let [.., Says::Block(at)] = own else { return i..i + 1 };
    let same = |k: &usize| says(list, book, *k).last() == Some(&Says::Block(*at));
    let start = (0..i).rev().take_while(|k| same(k)).last().unwrap_or(i);
    let end = (i + 1..list.rows.len()).take_while(same).last().unwrap_or(i);
    start..end + 1
}

impl Reader {
    /// What a place to touch in the row called `row` is called, and whether it is ticked.
    pub(super) fn called(&self, app: &App, list: &List, row: &str, tag: &str) -> Option<(String, Option<bool>)> {
        if let Some(topic) = self.topic(app, tag) {
            return Some((topic.name, None));
        }
        let book = self.book.as_deref()?;
        let (kind, what) = tag.split_once(':')?;
        let block = || list.item(row).and_then(|(laid, _)| laid.block).and_then(|at| at.of(book));
        match kind {
            "chapter" => {
                let at = book.chapters.iter().position(|c| c.id == what);
                Some((
                    at.map_or_else(|| capital(what), |i| format!("Chapter {}: {}", i + 1, book.chapters[i].title)),
                    None,
                ))
            }
            "link" => Some((format!("Show {}", self.place_called(book, what)), None)),
            "check" => {
                let i = what.parse::<i32>().ok()?;
                let (Block::Checklist(Checklist { items, id, .. }) | Block::Objectives(Objectives { items, id, .. })) =
                    block()?
                else {
                    return None;
                };
                let words = plainly(items.get(usize::try_from(i).ok()?)?);
                Some((words, Some(self.notes.of(id).is_some_and(|m| m.ticks.contains(&i)))))
            }
            "step" => {
                let i = what.parse::<usize>().ok()?;
                let Block::Line(line) = block()? else { return None };
                let card = line.line.steps.get(i).map(|s| s.card.as_str()).unwrap_or_default();
                Some((format!("Board after step {}, {card}", i + 1), None))
            }
            _ => None,
        }
    }

    /// What `[[#…]]` goes to, by its id.
    fn place_called(&self, book: &GuideBook, id: &str) -> String {
        let chapter = book.chapters.iter().find(|c| c.id == id).map(|c| c.title.clone());
        let mut sections = book.chapters.iter().flat_map(|c| &c.sections);
        let named = chapter.or_else(|| sections.find(|s| s.id == id).map(|s| s.title.clone()));
        let kept = || self.source.as_ref()?.refs.iter().find_map(|refs| refs.get().cloned());
        named
            .or_else(|| {
                let refs = kept()?;
                let label = refs.anchors.iter().find(|(_, to)| *to == id).and_then(|(name, _)| refs.labels.get(name));
                let note = refs.notes.get(id.strip_suffix("/notes").unwrap_or(id));
                label.cloned().or_else(|| note.map(|n| format!("note {n}")))
            })
            .or_else(|| id.strip_prefix("glossary/").map(|term| format!("{}, in the glossary", term.replace('-', " "))))
            .unwrap_or_else(|| "what it names".to_string())
    }
}

fn capital(words: &str) -> String {
    let mut chars = words.chars();
    chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default()
}

/// A line's own words without the marks a writer puts round them.
fn plainly(text: &str) -> String {
    text.replace("[[", "").replace("]]", "").replace("**", "")
}
