//! `core/ai/report/book/BookMarks.kt`: the small mark beside every card, deck and term the guide's words name, and those
//! words laid out in lines. Nothing is stored for a mark: a name is looked up when it is drawn, card first, then deck, then
//! term.
//!
//! Parity lane: `guide-ink`.

use std::sync::LazyLock;

use super::book_glossary::{self, GlossaryTerm};
use super::ink::{Area, Drawing, Face, Ink};
use super::lookups::CardStats;
use super::pen::{self, CARD};
use super::{book_refs, glossary_symbols};
use crate::kotlin::{self, regex::Regex};
use crate::layout::{float, float_to_int};

/// `BookMark`.
#[derive(Debug, Clone, PartialEq)]
pub enum BookMark {
    /// A card: its name as written, as printed, and its frame.
    Card {
        /// As written.
        name: String,
        /// As printed.
        card: String,
        /// Its frame, whose colours its bands are.
        frame: Option<String>,
    },
    /// A deck, drawn by its cover twice as a stack.
    Deck {
        /// As written.
        name: String,
        /// The card whose art stands for it.
        cover: String,
        /// That card's frame.
        frame: Option<String>,
    },
    /// A term of the glossary.
    Term {
        /// As written.
        name: String,
        /// The term.
        term: &'static GlossaryTerm,
    },
}

/// What a reference in the words is read with: its words, and the id it goes to.
pub trait Links {
    /// `link(name)`: none for a name that is no reference.
    fn link(&self, name: &str) -> Option<(String, String)>;
}

impl<F: Fn(&str) -> Option<(String, String)>> Links for F {
    fn link(&self, name: &str) -> Option<(String, String)> {
        self(name)
    }
}

impl Links for book_refs::BookRefs {
    /// A term's first use with no words after its slug is no reference here; Kotlin throws. Only the app writes one.
    fn link(&self, name: &str) -> Option<(String, String)> {
        book_refs::BookRefs::link(self, name).ok().flatten()
    }
}

/// What a name is looked up in.
pub type Named<'a> = Option<&'a dyn Fn(&str) -> Option<String>>;

/// What a card is, by its printed name.
pub type Stats<'a> = Option<&'a dyn Fn(&str) -> Option<CardStats>>;

/// `BookMarks`: who the names in the words are.
#[derive(Clone, Copy)]
pub struct BookMarks<'a> {
    /// A card's printed name.
    pub card: Named<'a>,
    /// A deck's cover card.
    pub deck: Named<'a>,
    /// Whether terms are marked.
    pub terms: bool,
    /// A card's frame.
    pub frame: Named<'a>,
    /// What a card is.
    pub stats: Stats<'a>,
    /// A reference's words, and the id it goes to.
    pub refs: Option<&'a dyn Links>,
}

static VERSUS: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^(vs\.?|versus|against)\s+(.+)$", true));
static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[([^\]]+)]]", false));

/// `BookMarks.THUMB_W`.
pub const THUMB_W: f32 = 12.0;
/// `BookMarks.THUMB_H`.
pub const THUMB_H: f32 = 17.5;
const THUMB_DROP: f32 = 3.0;
/// `BookMarks.STACK_W`.
pub const STACK_W: f32 = 16.0;
/// `BookMarks.STACK_H`.
pub const STACK_H: f32 = 19.0;
/// `BookMarks.SYMBOL`.
pub const SYMBOL: f32 = 12.0;
/// `BookMarks.GAP`.
pub const GAP: f32 = 4.0;
/// `BookMarks.BAND_TOP`.
pub const BAND_TOP: f32 = 0.20;
/// `BookMarks.BAND_BOTTOM`.
pub const BAND_BOTTOM: f32 = 0.26;

impl<'a> BookMarks<'a> {
    /// `BookMarks.NONE`: words as they were.
    pub const NONE: BookMarks<'static> =
        BookMarks { card: None, deck: None, terms: false, frame: None, stats: None, refs: None };
    /// `BookMarks.TERMS`: terms only.
    pub const TERMS: BookMarks<'static> = BookMarks { terms: true, ..Self::NONE };

    /// `withRefs(refs)`.
    #[must_use]
    pub fn with_refs(self, refs: &'a dyn Links) -> Self {
        Self { refs: Some(refs), ..self }
    }

    /// `ref(name)`: what a reference reads as and where it goes.
    #[must_use]
    pub fn reference(&self, name: &str) -> Option<(String, String)> {
        if name.starts_with(['#', '^']) { self.refs.and_then(|refs| refs.link(name)) } else { None }
    }

    /// `statsOf(cardName)`.
    #[must_use]
    pub fn stats_of(&self, card: &str) -> Option<CardStats> {
        self.stats.and_then(|stats| stats(card))
    }

    /// `body(text)`: the glossary's phases and actions marked where they are written.
    #[must_use]
    pub fn body(&self, text: &str) -> String {
        if self.terms { book_glossary::marked(text) } else { text.to_string() }
    }

    /// `frameOf(cardName)`.
    #[must_use]
    pub fn frame_of(&self, card: &str) -> Option<String> {
        self.frame.and_then(|frame| frame(card))
    }

    /// `resolve(name)`.
    #[must_use]
    pub fn resolve(&self, name: &str) -> Option<BookMark> {
        let n = kotlin::trim(name);
        if n.is_empty() {
            return None;
        }
        if let Some(card) = self.card.and_then(|card| card(n)) {
            return Some(BookMark::Card { name: n.to_string(), frame: self.frame_of(&card), card });
        }
        if let Some(cover) = self.deck.and_then(|deck| deck(n)) {
            return Some(BookMark::Deck { name: n.to_string(), frame: self.frame_of(&cover), cover });
        }
        let term = book_glossary::find(n).filter(|_| self.terms)?;
        Some(BookMark::Term { name: n.to_string(), term })
    }

    fn is_deck(&self, name: &str) -> bool {
        matches!(self.resolve(name), Some(BookMark::Deck { .. }))
    }

    /// `titled(title)`: a head that names a matchup, its deck marked.
    #[must_use]
    pub fn titled(&self, title: &str) -> String {
        let t = kotlin::trim(title);
        if title.contains("[[") {
            return title.to_string();
        }
        if self.is_deck(t) {
            return format!("[[{t}]]");
        }
        let Some(m) = VERSUS.find(t) else { return title.to_string() };
        let name = kotlin::trim(m.group(2));
        if self.is_deck(name) { format!("{} [[{name}]]", m.group(1)) } else { title.to_string() }
    }

    /// `deckIn(title)`: the deck a head names.
    #[must_use]
    pub fn deck_in(&self, title: &str) -> Option<BookMark> {
        let t = kotlin::trim(title);
        let deck = |name: &str| self.resolve(name).filter(|m| matches!(m, BookMark::Deck { .. }));
        deck(t).or_else(|| VERSUS.find(t).and_then(|m| deck(kotlin::trim(m.group(2)))))
    }
}

/// `BookMarks.width(m)`.
#[must_use]
pub fn width(m: &BookMark) -> f32 {
    match m {
        BookMark::Card { .. } => THUMB_W,
        BookMark::Deck { .. } => STACK_W,
        BookMark::Term { .. } => SYMBOL,
    }
}

/// `BookMarks.tall(m)`.
#[must_use]
pub fn tall(m: &BookMark) -> f32 {
    match m {
        BookMark::Card { .. } => THUMB_H,
        BookMark::Deck { .. } => STACK_H,
        BookMark::Term { .. } => SYMBOL,
    }
}

/// `BookMarks.top(m, baseline, cap)`.
#[must_use]
pub fn top(m: &BookMark, baseline: f32, cap: f32) -> f32 {
    match m {
        BookMark::Card { .. } => baseline + THUMB_DROP - THUMB_H,
        BookMark::Deck { .. } => baseline + THUMB_DROP - STACK_H,
        BookMark::Term { .. } => baseline - cap / 2.0 - SYMBOL / 2.0,
    }
}

/// `BookMarks.draw(ink, m, x, baseline, cap)`.
pub fn draw(ink: &mut Ink, m: &BookMark, x: f32, baseline: f32, cap: f32) {
    let top = top(m, baseline, cap);
    ink.group("mark", |ink| match m {
        BookMark::Card { card, frame, .. } => {
            thumb(ink, card, frame.as_deref(), x, top, THUMB_W);
            ink.tag(&format!("card:{card}"), Area::new(x, top, THUMB_W, THUMB_H));
        }
        BookMark::Deck { name, cover, frame } => {
            // The one behind up and to the right, the one in front over it.
            thumb(ink, cover, frame.as_deref(), x + (STACK_W - THUMB_W), top, THUMB_W);
            thumb(ink, cover, frame.as_deref(), x, top + (STACK_H - THUMB_H), THUMB_W);
            ink.tag(&format!("deck:{name}"), Area::new(x, top, STACK_W, STACK_H));
        }
        BookMark::Term { term, .. } => glossary_symbols::draw(ink, term.id, x, top, SYMBOL),
    });
}

/// `BookMarks.thumb(ink, card, frame, x, top, w)`: a card's square art between two bands of its frame's colour.
pub fn thumb(ink: &mut Ink, card: &str, frame: Option<&str>, x: f32, top: f32, w: f32) {
    let h = w * CARD;
    let (above, below) = bands(frame);
    let (band_top, band_bottom) = (w * BAND_TOP, w * BAND_BOTTOM);
    let art = h - band_top - band_bottom;
    ink.fill_rgb(Area::new(x, top, w, band_top), above);
    ink.fill_rgb(Area::new(x, top + h - band_bottom, w, band_bottom), below);
    if pendulum(frame) {
        // The wider art across the full width, centred where the square is: the bands' colours meet behind it.
        let ph = w * 0.74;
        ink.fill_rgb(Area::new(x, top + band_top, w, art / 2.0), above);
        ink.fill_rgb(Area::new(x, top + band_top + art / 2.0, w, art - art / 2.0), below);
        ink.artwork(card, Area::new(x, top + band_top + (art - ph) / 2.0, w, ph));
    } else {
        ink.artwork(card, Area::new(x, top + band_top, w, art));
    }
}

/// `BookMarks.drawing(m, cap)`: a mark by itself, on a line whose capitals are `cap` tall (a body line's 11.52).
#[must_use]
pub fn drawing(m: &BookMark, cap: f32) -> Drawing {
    let mut ink = Ink::default();
    let base = -top(m, 0.0, cap);
    draw(&mut ink, m, 0.0, base, cap);
    ink.drawing(width(m), tall(m))
}

/// `BookColors.FRAMES`.
const FRAMES: &[(&str, i32)] = &[
    ("normal", 0xc9_a15f),
    ("effect", 0xbc_7a52),
    ("ritual", 0x6e_8ec8),
    ("fusion", 0x9c_7fb5),
    ("synchro", 0xc8_c8c8),
    ("xyz", 0x2e_2e2e),
    ("link", 0x2d_62a6),
    ("token", 0x9a_9a9a),
    ("spell", SPELL),
    ("trap", 0xb4_528a),
    ("skill", 0x4a_7fc0),
];
const SPELL: i32 = 0x2f_a393;
/// What a frame not known is drawn as: a monster's effect frame.
const UNKNOWN: i32 = 0xbc_7a52;

fn colour(frame: &str) -> i32 {
    FRAMES.iter().find(|(name, _)| *name == frame).map_or(UNKNOWN, |(_, rgb)| *rgb)
}

/// `BookColors.pendulum(frame)`.
#[must_use]
pub fn pendulum(frame: Option<&str>) -> bool {
    frame.is_some_and(|f| kotlin::contains_ignore_case(f, "pendulum"))
}

/// `BookColors.bands(frame)`: the colour above a thumbnail's art and the deeper one below.
#[must_use]
pub fn bands(frame: Option<&str>) -> (i32, i32) {
    let f = kotlin::lowercase(frame.unwrap_or_default());
    if pendulum(Some(&f)) {
        let monster = f.split_once("_pendulum").map_or(f.as_str(), |(before, _)| before);
        return (colour(monster), deeper(SPELL));
    }
    let c = colour(&f);
    (c, deeper(c))
}

/// `BookColors.deeper(rgb)`: each channel at four fifths.
#[must_use]
pub fn deeper(rgb: i32) -> i32 {
    let channel = |shift: i32| float_to_int(float(rgb >> shift & 0xff) * 0.8).clamp(0, 255);
    channel(16) << 16 | channel(8) << 8 | channel(0)
}

/// `MarkedRun`.
#[derive(Debug, Clone, PartialEq)]
pub enum MarkedRun {
    /// Words.
    Words {
        /// From the line's left.
        x: f32,
        /// The words.
        text: String,
        /// Whether they are in Medium.
        medium: bool,
        /// The id a reference among them goes to.
        link: Option<String>,
    },
    /// A mark before its name.
    Mark {
        /// From the line's left.
        x: f32,
        /// The mark.
        mark: BookMark,
    },
}

/// `MarkedLine`.
#[derive(Debug, Clone, PartialEq)]
pub struct MarkedLine {
    /// Its runs, from its left edge.
    pub runs: Vec<MarkedRun>,
}

impl MarkedLine {
    /// `text`: what it says, the marks left out.
    #[must_use]
    pub fn text(&self) -> String {
        let words = self.runs.iter().filter_map(|r| match r {
            MarkedRun::Words { text, .. } => Some(text.as_str()),
            MarkedRun::Mark { .. } => None,
        });
        words.collect::<Vec<_>>().join(" ")
    }
}

/// `MarkedWords.Token`: a word, and the mark before it when it is the first of a resolved name.
#[derive(Debug, Clone, PartialEq)]
struct Token {
    word: String,
    medium: bool,
    mark: Option<BookMark>,
    link: Option<String>,
}

/// The words of a text, `**` turning Medium on and off wherever it falls.
fn plain(text: &str, medium: &mut bool, out: &mut Vec<Token>) {
    for (i, part) in text.split("**").enumerate() {
        if i > 0 {
            *medium = !*medium;
        }
        let words = part.split(' ').filter(|w| !w.is_empty());
        out.extend(words.map(|w| Token { word: w.to_string(), medium: *medium, mark: None, link: None }));
    }
}

/// `MarkedWords.tokens(text, marks)`: a term marked at its first mention alone (`FirstMention`), cards and decks at each.
fn tokens(text: &str, marks: &BookMarks) -> Vec<Token> {
    let mut out: Vec<Token> = Vec::new();
    let mut seen: Vec<&str> = Vec::new();
    let mut medium = false;
    let chars: Vec<char> = text.chars().collect();
    let run = |from: usize, to: usize| chars[from..to].iter().collect::<String>();
    let mut at = 0;
    for m in NAME.find_all(text) {
        plain(&run(at, m.start), &mut medium, &mut out);
        at = m.end;
        let name = m.group(1);
        let words = |text: &str| -> Vec<String> {
            text.split(' ').filter(|w| !w.is_empty()).map(ToString::to_string).collect()
        };
        if let Some((said, to)) = marks.reference(kotlin::trim(name)) {
            out.extend(words(&said).into_iter().map(|w| Token { word: w, medium, mark: None, link: Some(to.clone()) }));
            continue;
        }
        let mut mark = marks.resolve(name).filter(|m| match m {
            BookMark::Term { term, .. } if seen.contains(&term.id) => false,
            BookMark::Term { term, .. } => {
                seen.push(term.id);
                true
            }
            _ => true,
        });
        out.extend(words(name).into_iter().map(|w| Token { word: w, medium, mark: mark.take(), link: None }));
    }
    plain(&run(at, chars.len()), &mut medium, &mut out);
    glued(out)
}

/// Punctuation written straight after a name, and a note's number, belong to the word before them, never to a line alone.
fn glued(all: Vec<Token>) -> Vec<Token> {
    let mut out: Vec<Token> = Vec::new();
    for t in all {
        let superscript = t.word.chars().all(|c| book_refs::SUPERSCRIPTS.contains(c));
        let sign = kotlin::length(&t.word) <= 2 && t.word.starts_with(|c| ",.;:!?)\u{2019}'\"".contains(c));
        match out.last_mut() {
            Some(last) if t.mark.is_none() && (sign || superscript) => {
                last.word.push_str(&t.word);
                if last.link.is_none() {
                    last.link = t.link;
                }
            }
            _ => out.push(t),
        }
    }
    out
}

/// `MarkedWords.words(text, marks)`: the words of a text with their marks.
#[must_use]
pub fn words(text: &str, marks: &BookMarks) -> Vec<(String, Option<BookMark>)> {
    tokens(text, marks).into_iter().map(|t| (t.word, t.mark)).collect()
}

/// `MarkedWords.lines(text, marks, face, medium, size, width, tracking)`: `faces` the words' own and the Medium.
#[must_use]
pub fn lines(
    text: &str,
    marks: &BookMarks,
    faces: (&Face, &Face),
    size: f32,
    width: f32,
    tracking: f32,
) -> Vec<MarkedLine> {
    let word = |t: &Token| if t.medium { faces.1 } else { faces.0 }.width(&t.word, size, tracking);
    let space = faces.0.width(" ", size, tracking);
    let wide = |t: &Token| word(t) + t.mark.as_ref().map_or(0.0, |m| self::width(m) + GAP);
    let mut lines: Vec<Vec<Token>> = Vec::new();
    let mut line: Vec<Token> = Vec::new();
    let mut used = 0.0;
    let whole = |t: Token| {
        let mark = wide(&t) - word(&t);
        // One a hair too long stands whole, its end in the gutter: a label's "Monsters" on a phone is.
        if wide(&t) <= width + size * 0.75 || mark >= width {
            return vec![t];
        }
        // A word longer than the line is cut, as one with no names about it is; its mark stands before the first piece.
        let face = if t.medium { faces.1 } else { faces.0 };
        let pieces = pen::cut(&t.word, &|w| face.width(w, size, tracking), width - mark);
        let mut mark = t.mark;
        pieces
            .into_iter()
            .map(|word| Token { word, medium: t.medium, mark: mark.take(), link: t.link.clone() })
            .collect()
    };
    for t in tokens(text, marks).into_iter().flat_map(whole) {
        let w = wide(&t);
        let need = if line.is_empty() { w } else { used + space + w };
        if !line.is_empty() && need > width {
            lines.push(std::mem::take(&mut line));
            used = w;
        } else {
            used = need;
        }
        line.push(t);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines.iter().map(|line| MarkedLine { runs: runs(line, space, &word) }).collect()
}

/// The runs of one line: words together until a mark, a weight or a link changes.
fn runs(line: &[Token], space: f32, wide: &dyn Fn(&Token) -> f32) -> Vec<MarkedRun> {
    let mut out: Vec<MarkedRun> = Vec::new();
    let mut held: Option<(f32, String, bool, Option<String>)> = None;
    let mut x = 0.0;
    let flush = |held: &mut Option<(f32, String, bool, Option<String>)>, out: &mut Vec<MarkedRun>| {
        if let Some((x, text, medium, link)) = held.take() {
            out.push(MarkedRun::Words { x, text, medium, link });
        }
    };
    for (i, t) in line.iter().enumerate() {
        if i > 0 {
            x += space;
        }
        if held.as_ref().is_some_and(|(_, _, m, l)| t.mark.is_some() || *m != t.medium || *l != t.link) {
            flush(&mut held, &mut out);
        }
        if let Some(mark) = &t.mark {
            out.push(MarkedRun::Mark { x, mark: mark.clone() });
            x += width(mark) + GAP;
        }
        match &mut held {
            Some((_, text, ..)) => {
                text.push(' ');
                text.push_str(&t.word);
            }
            None => held = Some((x, t.word.clone(), t.medium, t.link.clone())),
        }
        x += wide(t);
    }
    flush(&mut held, &mut out);
    out
}
