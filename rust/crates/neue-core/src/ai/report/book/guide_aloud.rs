//! A guide as it is heard: what a screen reader says of a block, in the book's order. It is read off the page of the same guide that
//! flows in a browser ([`super::guide_reading_html`]), which says every kind of block in headings, paragraphs and tables already, a
//! chart by its values and a board by its cards: so the two never say different things, and a kind added there is heard here.

use super::book_flow::Known;
use super::book_kinds::frame_states;
use super::book_refs::BookRefs;
use super::guide_book::{Block, GuideBook, LineBlock};
use super::guide_reading_html::{Reader, Reading};

/// What a thing heard is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// A heading, and how deep it is: 1 is the guide's own title.
    Heading(u8),
    /// A paragraph, or a line of a list.
    Words,
    /// A table, its rows each said whole: every cell after its column's head.
    Table(Vec<String>),
}

/// One thing a listener stops at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heard {
    /// What it is.
    pub kind: Kind,
    /// Its words.
    pub words: String,
    /// Which line of the block's own outermost list it is of, from 0.
    pub line: Option<usize>,
}

impl Heard {
    /// A heading `level` deep.
    #[must_use]
    pub fn heading(level: u8, words: impl Into<String>) -> Self {
        Self { kind: Kind::Heading(level), words: words.into(), line: None }
    }

    /// Plain words.
    #[must_use]
    pub fn plain(words: impl Into<String>) -> Self {
        Self { kind: Kind::Words, words: words.into(), line: None }
    }

    /// How many letters it takes to say.
    #[must_use]
    pub fn long(&self) -> usize {
        let rows = if let Kind::Table(rows) = &self.kind { rows.iter().map(String::len).sum() } else { 0 };
        self.words.len() + rows
    }
}

/// A guide read aloud, a block at a time.
pub struct Aloud<'a>(Reader<'a>);

impl<'a> Aloud<'a> {
    /// `book` with what is `known` of its deck, its references read as `refs` numbers them.
    #[must_use]
    pub fn new(book: &'a GuideBook, known: Known<'a>, refs: BookRefs, with: Reading<'a>) -> Self {
        Self(Reader::aloud(book, known, refs, with))
    }

    /// What `block` says, the person's marks on it with it; `marked` whether what they ticked and answered is said in it.
    #[must_use]
    pub fn block(&self, block: &Block, marked: bool) -> Vec<Heard> {
        heard(&self.0.marked(block, marked))
    }

    /// Words of the guide's own, a title or a summary, their names as they are read.
    #[must_use]
    pub fn words(&self, text: &str) -> String {
        heard(&self.0.prose(text, false)).into_iter().map(|h| h.words).collect::<Vec<_>>().join(" ")
    }

    /// The board of a line after its step `at`, from 0, whose cards are `kind`'s.
    #[must_use]
    pub fn board(block: &LineBlock, at: usize, kind: &dyn Fn(&str) -> Option<char>) -> Option<Heard> {
        let states = frame_states(&block.line, kind);
        let state = states.get(at)?;
        let side = |what: &str, all: &[String]| (!all.is_empty()).then(|| format!("{what}: {}", cards(all)));
        let field: Vec<String> = [side("face up", &state.up), side("set", &state.down)].into_iter().flatten().collect();
        let field = if field.is_empty() { "nothing on the field".to_string() } else { field.join("; ") };
        Some(Heard::plain(format!("The board after step {} of {}: {field}", at + 1, states.len())))
    }
}

/// The tag at the head of `rest`, past its `<`: its name, whether it ends one, its attributes and what comes after it.
fn tag(rest: &str) -> (&str, bool, &str, &str) {
    let end = rest.find('>').unwrap_or(rest.len());
    let (own, after) = (&rest[..end], rest.get(end + 1..).unwrap_or(""));
    let (closes, own) = own.strip_prefix('/').map_or((false, own), |own| (true, own));
    let (name, with) = own.split_once(' ').unwrap_or((own, ""));
    (name, closes, with, after)
}

/// `name`'s value among a tag's attributes.
fn attribute(with: &str, name: &str) -> Option<String> {
    let (_, value) = with.split_once(&format!("{name}=\""))?;
    value.split_once('"').map(|(value, _)| unescaped(value))
}

fn unescaped(text: &str) -> String {
    let marks = [("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&#39;", "'"), ("&amp;", "&")];
    marks.iter().fold(text.to_string(), |text, (from, to)| text.replace(from, to))
}

/// One line of words: every run of white as one, and the dot between two things, which is only seen, a comma.
fn line(words: &str) -> String {
    words.split_whitespace().collect::<Vec<_>>().join(" ").replace(" \u{b7} ", ", ")
}

/// Cards one after another, each said once with how many of it there are.
fn cards(names: &[String]) -> String {
    let mut all: Vec<(&String, usize)> = Vec::new();
    for name in names {
        match all.iter_mut().find(|(own, _)| *own == name) {
            Some((_, n)) => *n += 1,
            None => all.push((name, 1)),
        }
    }
    let one = |(name, n): (&String, usize)| if n > 1 { format!("{n} {name}") } else { name.clone() };
    all.into_iter().map(one).collect::<Vec<_>>().join(", ")
}

/// The page's own markup taken apart.
#[derive(Default)]
struct Listener {
    out: Vec<Heard>,
    words: String,
    /// The heading being read.
    heading: Option<u8>,
    /// What stands before the next words: a term before its meaning, a step's number.
    before: Option<String>,
    /// The lists it is in: how many lines each has had, for one that counts them.
    lists: Vec<Option<usize>>,
    /// Which line of the outermost list it is in.
    line: Option<usize>,
    lines: usize,
    /// A table's heads, and the cells of the row being read.
    heads: Vec<String>,
    cells: Vec<String>,
    rows: Vec<String>,
    /// The cards of a row of pictures, where they are said by name.
    cards: Vec<String>,
    /// Whether the next words are one of those cards.
    names_a_card: bool,
    /// The whole deck, shown small over the groups that name every card: only how many there are is said.
    overview: usize,
}

impl Listener {
    /// What has been read so far as one thing heard.
    fn flush(&mut self) {
        let words = line(&std::mem::take(&mut self.words));
        if words.is_empty() {
            return;
        }
        let words = match self.before.take() {
            Some(before) => format!("{before} {words}"),
            None => words,
        };
        let kind = self.heading.map_or(Kind::Words, Kind::Heading);
        self.out.push(Heard { kind, words, line: self.line });
    }

    fn opens(&mut self, name: &str, with: &str) {
        match name {
            "p" | "br" | "dd" | "summary" | "details" | "aside" | "section" | "footer" => {
                if name == "br" {
                    self.words.push(' ');
                } else {
                    self.flush();
                }
            }
            "div" => {
                self.flush();
                if self.overview > 0 || with.contains("cg-deck-overview") {
                    self.overview += 1;
                    if self.overview > 1
                        && let Some(said) = attribute(with, "aria-label")
                    {
                        self.out.push(Heard { line: self.line, ..Heard::plain(said) });
                    }
                }
            }
            "h3" | "h4" => {
                self.flush();
                self.heading = Some(if name == "h3" { 3 } else { 4 });
            }
            "ul" | "ol" => {
                self.flush();
                self.lists.push((name == "ol").then_some(0));
            }
            "li" => {
                self.flush();
                if self.lists.len() == 1 {
                    self.line = Some(self.lines);
                    self.lines += 1;
                }
                if let Some(Some(n)) = self.lists.last_mut() {
                    *n += 1;
                    self.before = Some(format!("{n}."));
                }
            }
            "dt" | "tr" | "th" | "td" => self.flush(),
            // A number after a title stands apart from it, and is no part of its last word.
            "span" if self.heading.is_some() && with.is_empty() => self.words.push_str(", "),
            "span" if with.contains("cg-no-art") => self.names_a_card = true,
            _ => {}
        }
    }

    fn closes(&mut self, name: &str) {
        match name {
            "p" | "dd" | "summary" | "details" | "aside" | "section" | "footer" => {
                self.flush();
                if name == "dd" {
                    // A term with no meaning is still said.
                    self.term();
                }
            }
            "div" => {
                self.flush();
                self.term();
                self.overview = self.overview.saturating_sub(1);
            }
            "h3" | "h4" => {
                self.flush();
                self.heading = None;
            }
            "ul" | "ol" => {
                self.flush();
                self.lists.pop();
            }
            "li" => {
                self.flush();
                self.before = None;
                if self.lists.len() == 1 {
                    self.line = None;
                }
            }
            "dt" => {
                let term = line(&std::mem::take(&mut self.words));
                self.before = Some(term).filter(|term| !term.is_empty()).map(|term| format!("{term}:"));
            }
            "th" => {
                let head = line(&std::mem::take(&mut self.words));
                self.heads.push(head);
            }
            "td" => {
                let cell = line(&std::mem::take(&mut self.words));
                self.cells.push(cell);
            }
            "tr" => self.row(),
            "table" => {
                let heads = std::mem::take(&mut self.heads);
                let named: Vec<String> = heads.into_iter().filter(|head| !head.is_empty()).collect();
                let kind = Kind::Table(std::mem::take(&mut self.rows));
                self.out.push(Heard { kind, words: named.join(", "), line: self.line });
            }
            _ => {}
        }
    }

    /// The cards of a row of pictures, said in one.
    fn strip(&mut self) {
        let all = cards(&std::mem::take(&mut self.cards));
        if self.overview == 0 {
            self.words.push_str(&all);
            self.flush();
        }
    }

    fn term(&mut self) {
        if let Some(term) = self.before.take_if(|term| term.ends_with(':')) {
            self.out.push(Heard { line: self.line, ..Heard::plain(term.trim_end_matches(':')) });
        }
    }

    fn row(&mut self) {
        let cells = std::mem::take(&mut self.cells);
        let said = cells.iter().enumerate().filter(|(_, cell)| !cell.is_empty()).map(|(i, cell)| {
            match self.heads.get(i).filter(|head| !head.is_empty()) {
                Some(head) => format!("{head}: {cell}"),
                None => cell.clone(),
            }
        });
        let said = said.collect::<Vec<_>>().join("; ");
        if !said.is_empty() {
            self.rows.push(said);
        }
    }
}

/// What the page's own `html` says.
fn heard(html: &str) -> Vec<Heard> {
    let (mut to, mut rest) = (Listener::default(), html);
    // What is only seen: how many tags deep it is.
    let mut hidden = 0_usize;
    while !rest.is_empty() {
        let next = rest.find('<').unwrap_or(rest.len());
        let words = &rest[..next];
        if hidden == 0 && !words.is_empty() {
            if std::mem::take(&mut to.names_a_card) {
                to.cards.push(unescaped(words));
            } else {
                to.words.push_str(&unescaped(words));
            }
        }
        let Some(own) = rest.get(next + 1..) else { break };
        let (name, closes, with, after) = tag(own);
        rest = after;
        let alone = with.ends_with('/') || matches!(name, "br" | "img");
        // A block's links are buttons under it, which say themselves.
        if hidden > 0 || with.contains("aria-hidden=\"true\"") || with.contains("cg-links") {
            hidden = match (closes, alone) {
                (true, _) => hidden - 1,
                (false, true) => hidden,
                (false, false) => hidden + 1,
            };
            continue;
        }
        if name != "span" && !to.cards.is_empty() {
            to.strip();
        }
        if closes {
            to.closes(name);
        } else {
            to.opens(name, with);
        }
        if name == "img"
            && let Some(alt) = attribute(with, "alt").filter(|alt| !alt.is_empty())
        {
            to.out.push(Heard { line: to.line, ..Heard::plain(format!("Picture: {alt}")) });
        }
    }
    to.flush();
    to.out
}
