//! `core/ai/report/book/BookRefs.kt`: a book's figures, tables, equations and notes numbered by their order, what a
//! reference in its words reads as and goes to, and each defined term's first use in a chapter. Nothing of it is stored.
//!
//! Parity lane: `guide-style`.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use super::guide_book::{self, Block, GuideBook, Term, Text};
use crate::ai::{text_of, units};
use crate::kotlin::{self, regex::Regex};
use crate::kotlinx::Failure;

/// `BookFlow.GLOSSARY`, borrowed from the layout: the id of the glossary at a book's back.
const GLOSSARY: &str = "glossary";

/// `BookRefs.TERM`: how a first use is written for the pen, never stored: `[[#=slug|words]]`.
pub(super) const TERM: &str = "#=";

static REF: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[([#^])([^\]]+)]]", false));
static REFERENCED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"\[\[#([^\]|]+)]]|"equation":"([^"]+)""#, false));

/// `BookRefs(book, namedChapters)`.
#[derive(Debug, Clone, PartialEq)]
pub struct BookRefs {
    /// What a `[[#ref]]` reads as: "Figure 4.2", "Table 4.1", "(4.3)", "Chapter 4".
    pub labels: BTreeMap<String, String>,
    /// A caption block's id to its number's words.
    pub captions: BTreeMap<String, String>,
    /// A formula block's id to its number, when the words refer to it.
    pub equations: BTreeMap<String, String>,
    /// A note's ref and its block's id to its number in its chapter.
    pub notes: BTreeMap<String, i32>,
    /// The terms the book defines, in order.
    pub terms: Vec<Term>,
    /// A ref to the id of what it goes to.
    pub anchors: BTreeMap<String, String>,
    first_uses: BTreeMap<String, String>,
}

/// `BookRefs.isTable(b)`: a block a caption after it calls a table.
#[must_use]
pub fn is_table(b: &Block) -> bool {
    matches!(b, Block::Table(_) | Block::Matrix(_) | Block::Lookup(_))
}

/// `BookRefs.glossaryId(slug)`: a term's entry in the glossary.
#[must_use]
pub(crate) fn glossary_id(slug: &str) -> String {
    format!("{GLOSSARY}/{slug}")
}

/// `BookRefs.SUPERSCRIPTS`: the figures a note's number is set in.
pub(crate) const SUPERSCRIPTS: &str = "\u{2070}\u{b9}\u{b2}\u{b3}\u{2074}\u{2075}\u{2076}\u{2077}\u{2078}\u{2079}";

/// `BookRefs.superscript(n)`: a note's number after a word.
#[must_use]
pub fn superscript(n: i32) -> String {
    let small = |c: char| match c {
        '1' => '\u{b9}',
        '2' => '\u{b2}',
        '3' => '\u{b3}',
        c => c.to_digit(10).and_then(|d| char::from_u32(0x2070 + d)).unwrap_or(c),
    };
    n.to_string().chars().map(small).collect()
}

/// `BookRefs.names(t)`: the names a term is found by, the longest first.
#[must_use]
pub fn names(t: &Term) -> Vec<String> {
    let mut out: Vec<String> =
        std::iter::once(&t.term).chain(&t.also).filter(|n| !kotlin::is_blank(n)).cloned().collect();
    out.sort_by_key(|n| std::cmp::Reverse(kotlin::length(n)));
    out
}

/// What one chapter has numbered so far.
#[derive(Default)]
struct Counts {
    figures: i32,
    tables: i32,
    equations: i32,
    notes: i32,
}

fn next(n: &mut i32) -> i32 {
    *n += 1;
    *n
}

impl BookRefs {
    /// `BookRefs(book, namedChapters)`.
    ///
    /// # Errors
    ///
    /// A block kept as it was that kotlinx cannot write.
    pub fn new(book: &GuideBook, named_chapters: bool) -> Result<Self, Failure> {
        let mut referenced: Vec<String> = Vec::new();
        for b in book.blocks() {
            for m in REFERENCED.find_all(&guide_book::text_of(b)?) {
                let name = if kotlin::is_blank(m.group(1)) { m.group(2) } else { m.group(1) };
                referenced.push(kotlin::trim(name).to_string());
            }
        }
        let mut refs = Self {
            labels: BTreeMap::new(),
            captions: BTreeMap::new(),
            equations: BTreeMap::new(),
            notes: BTreeMap::new(),
            terms: Vec::new(),
            anchors: BTreeMap::new(),
            first_uses: BTreeMap::new(),
        };
        for (ci, c) in book.chapters.iter().enumerate() {
            let n = ci + 1;
            if !kotlin::is_blank(&c.id) {
                let titled = named_chapters && !kotlin::is_blank(&c.title);
                refs.labels.insert(c.id.clone(), if titled { c.title.clone() } else { format!("Chapter {n}") });
                refs.anchors.insert(c.id.clone(), c.id.clone());
            }
            let mut counts = Counts::default();
            for s in &c.sections {
                if !kotlin::is_blank(&s.id) && !kotlin::is_blank(&s.title) && !refs.labels.contains_key(&s.id) {
                    refs.labels.insert(s.id.clone(), s.title.clone());
                    refs.anchors.insert(s.id.clone(), s.id.clone());
                }
                refs.section(&s.blocks.0, n, &mut counts, &referenced);
            }
        }
        refs.first_uses = first_uses(book, &refs.terms);
        Ok(refs)
    }

    /// One section's blocks numbered.
    fn section(&mut self, blocks: &[Block], n: usize, counts: &mut Counts, referenced: &[String]) {
        for (bi, b) in blocks.iter().enumerate() {
            match b {
                Block::Caption(b) => {
                    let before = bi.checked_sub(1).and_then(|i| blocks.get(i));
                    let words = if before.is_some_and(is_table) {
                        format!("Table {n}.{}", next(&mut counts.tables))
                    } else {
                        format!("Figure {n}.{}", next(&mut counts.figures))
                    };
                    self.captions.insert(b.id.clone(), words.clone());
                    if !kotlin::is_blank(&b.reference) {
                        self.labels.insert(b.reference.clone(), words);
                        let to = before.map(Block::id).filter(|id| !kotlin::is_blank(id));
                        self.anchors.insert(b.reference.clone(), to.unwrap_or_else(|| b.id.clone()));
                    }
                }
                Block::Formula(b) if !kotlin::is_blank(&b.reference) && referenced.contains(&b.reference) => {
                    let words = format!("({n}.{})", next(&mut counts.equations));
                    self.equations.insert(b.id.clone(), words.clone());
                    self.labels.insert(b.reference.clone(), words);
                    self.anchors.insert(b.reference.clone(), b.id.clone());
                }
                Block::Note(b) => {
                    let number = next(&mut counts.notes);
                    self.notes.insert(b.id.clone(), number);
                    if !kotlin::is_blank(&b.reference) {
                        self.notes.insert(b.reference.clone(), number);
                        // Where a section's notes stand, named by the section's first note.
                        let first = blocks.iter().find(|x| matches!(x, Block::Note(_))).map(Block::id);
                        self.anchors
                            .insert(format!("^{}", b.reference), format!("{}/notes", first.unwrap_or_default()));
                    }
                }
                Block::Term(t) => self.terms.push(t.clone()),
                _ => {}
            }
        }
    }

    /// `resolve(text)`: `[[#ref]]` as its label, `[[^ref]]` as the note's number set small.
    #[must_use]
    pub fn resolve(&self, text: &str) -> String {
        REF.replace_with(text, |m| {
            let key = kotlin::trim(m.group(2));
            if m.group(1) == "#" {
                self.labels.get(key).cloned().unwrap_or_else(|| format!("the figure named \u{201c}{key}\u{201d}"))
            } else {
                self.notes.get(key).map(|n| superscript(*n)).unwrap_or_default()
            }
        })
    }

    /// `link(name)`: a reference, with its sign, as its words and the id it goes to; none for a name that is not one.
    ///
    /// # Errors
    ///
    /// A term's first use with no words after its slug, which only the app writes.
    pub fn link(&self, name: &str) -> Result<Option<(String, String)>, Failure> {
        let to = |key: &str| self.anchors.get(key).cloned().unwrap_or_default();
        if let Some(term) = name.strip_prefix(TERM) {
            let (slug, words) = term.split_once('|').ok_or_else(|| Failure::new("a term with no words"))?;
            return Ok(Some((words.to_string(), glossary_id(slug))));
        }
        if let Some(k) = name.strip_prefix('#').map(kotlin::trim) {
            return Ok(self.labels.get(k).map(|l| (l.clone(), to(k))));
        }
        if let Some(k) = name.strip_prefix('^').map(kotlin::trim) {
            return Ok(self.notes.get(k).map(|n| (superscript(*n), to(&format!("^{k}")))));
        }
        Ok(None)
    }

    /// `text(b)`: a text block's words with the first uses marked, else as written.
    #[must_use]
    pub fn text(&self, b: &Text) -> String {
        self.first_uses.get(&b.id).cloned().unwrap_or_else(|| b.text.clone())
    }

    /// `hasGlossary`: whether the book defines anything.
    #[must_use]
    pub fn has_glossary(&self) -> bool {
        !self.terms.is_empty()
    }
}

/// Each text block's words with each defined term's first use in its chapter set in Medium and linked to its entry.
fn first_uses(book: &GuideBook, terms: &[Term]) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    for c in &book.chapters {
        let mut seen: Vec<String> = Vec::new();
        for b in c.blocks() {
            let Block::Text(b) = b else { continue };
            let mut text = units(&b.text);
            for t in terms {
                let term = kotlin::lowercase(&t.term);
                if seen.contains(&term) {
                    continue;
                }
                let found = names(t).iter().find_map(|name| {
                    let name = units(name);
                    find_word(&text, &name).map(|at| (at, at + name.len()))
                });
                let Some((from, to)) = found else { continue };
                let mut next = text[..from].to_vec();
                next.extend(units(&format!("**[[{TERM}{}|", guide_book::slug(&t.term))));
                next.extend(&text[from..to]);
                next.extend(units("]]**"));
                next.extend(&text[to..]);
                text = next;
                seen.push(term);
            }
            let text = text_of(&text);
            if text != b.text {
                out.insert(b.id.clone(), text);
            }
        }
    }
    out
}

/// `text.indexOf(part, from)`.
fn index_of(text: &[u16], part: &[u16], from: usize) -> Option<usize> {
    (from..=text.len().checked_sub(part.len())?).find(|i| text[*i..].starts_with(part))
}

/// Where `name` stands in `text` as a whole word, outside `[[…]]` and `**…**`.
fn find_word(text: &[u16], name: &[u16]) -> Option<usize> {
    let same = |i: usize| name.iter().enumerate().all(|(k, u)| kotlin::unit_equals_ignore_case(text[i + k], *u));
    let letter = |u: Option<&u16>| u.is_some_and(|u| kotlin::is_letter_or_digit(*u));
    (0..=text.len().checked_sub(name.len())?).find(|&i| {
        same(i)
            && !letter(i.checked_sub(1).and_then(|k| text.get(k)))
            && !letter(text.get(i + name.len()))
            && !in_brackets(text, i)
            && !in_medium(text, i)
    })
}

/// Whether `at` falls between a `[[` and its `]]`.
fn in_brackets(text: &[u16], at: usize) -> bool {
    let (open, close) = (units("[["), units("]]"));
    let Some(o) = (0..=at).rev().find(|i| text[*i..].starts_with(&open)) else { return false };
    index_of(text, &close, o).is_none_or(|c| c >= at)
}

/// Whether `at` falls between a `**` and the next.
fn in_medium(text: &[u16], at: usize) -> bool {
    let mark = units("**");
    let mut count = 0;
    let mut k = index_of(text, &mark, 0);
    while let Some(i) = k.filter(|i| *i < at) {
        count += 1;
        k = index_of(text, &mark, i + mark.len());
    }
    count % 2 == 1
}
