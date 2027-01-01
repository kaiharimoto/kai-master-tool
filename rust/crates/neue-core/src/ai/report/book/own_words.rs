//! Which words of a guide are the person's own, `ai/guides/<deck>.own.json`. Not Kotlin's.
//!
//! A guide does not say who wrote a paragraph. What the person saves in the reader is noted here: where it stands, and a print of it. It is theirs
//! for as long as it stands there word for word: written over by themselves, it lapses without anything being written, and what they let go of
//! ([`OwnWords::freed`]) is Ai's to change again. A guide from before this file
//! was there says nothing of whose a paragraph is, and nothing is guessed.
//!
//! A file of its own beside the guide, and no field of the guide or its marks: an app from before it carries it between devices and never writes it.

use std::collections::{BTreeMap, BTreeSet};

use super::guide_book::{self, Block, GuideBook};
use crate::ai::memory::ai_memory;
use crate::ai::take;
use crate::ai::web::one_line;
use crate::json::Element;
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;
use crate::sync::sha256;

/// The shape written here.
const VERSION: i32 = 1;
/// Before the places Ai is told of.
const TOLD: &str = "The person wrote these words themselves. Write around them, and keep each under its id: a change to one, or its removal, is held for their yes or no, and theirs stand until then. Where they ask you to change one, write it all the same, and say in your answer that it waits for their yes.";
/// What was noted at so many times of one place is kept, the newest: an undo may bring an earlier wording back.
const MOST: usize = 8;

const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

kotlinx_class! {
    /// The person's words in one guide.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct OwnWords {
        /// [`VERSION`].
        "version" => pub version: i32 = VERSION,
        /// By the place ([`Spot::key`]), the prints of what they wrote there and when.
        "texts" => pub texts: BTreeMap<String, BTreeMap<String, i64>> = BTreeMap::new(),
        /// The same for what they let go of, for Ai to change: an entry too, or another device's file would bring the first one back.
        "letGo" => pub let_go: BTreeMap<String, BTreeMap<String, i64>> = BTreeMap::new(),
    }
}

impl Default for OwnWords {
    fn default() -> Self {
        Self { version: VERSION, texts: BTreeMap::new(), let_go: BTreeMap::new() }
    }
}

/// A place in a guide that has words, by an id that a rewrite keeps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Spot {
    /// The guide's name, its subtitle, its main idea, and how it is to be written.
    Cover,
    /// A chapter's title and summary.
    Chapter(String),
    /// A section's title.
    Section(String),
    /// A block.
    Block(String),
}

impl Spot {
    /// As the file names it.
    #[must_use]
    pub fn key(&self) -> String {
        match self {
            Spot::Cover => "cover".to_string(),
            Spot::Chapter(id) => format!("chapter:{id}"),
            Spot::Section(id) => format!("section:{id}"),
            Spot::Block(id) => format!("block:{id}"),
        }
    }

    /// What [`Self::key`] names.
    #[must_use]
    pub fn of(key: &str) -> Option<Self> {
        match key.split_once(':') {
            None => (key == "cover").then_some(Spot::Cover),
            Some(("chapter", id)) => Some(Spot::Chapter(id.to_string())),
            Some(("section", id)) => Some(Spot::Section(id.to_string())),
            Some(("block", id)) => Some(Spot::Block(id.to_string())),
            Some(_) => None,
        }
    }

    /// This place and all that is in it: a chapter's sections and blocks, a section's blocks.
    #[must_use]
    pub fn and_within(&self, book: &GuideBook) -> Vec<Self> {
        let mut out = vec![self.clone()];
        for c in &book.chapters {
            let whole = *self == Spot::Chapter(c.id.clone());
            for s in &c.sections {
                let section = Spot::Section(s.id.clone());
                if whole || *self == section {
                    out.extend(whole.then_some(section));
                    out.extend(s.blocks.0.iter().map(|b| Spot::Block(b.id())));
                }
            }
        }
        out
    }

    fn like(&self, other: &Self) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }
}

/// A place and the words there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Words {
    /// Where.
    pub spot: Spot,
    /// The title of the chapter it is in; empty for the cover.
    pub chapter: String,
    /// What it says, each part by itself.
    pub texts: Vec<String>,
}

/// Words of the person's that are not in the guide any more.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Replaced {
    /// Theirs.
    pub was: Words,
    /// What stands in their place; none where nothing does.
    pub now: Option<Words>,
}

/// `guides/<deck>.own.json`, under `<data>/ai/`.
#[must_use]
pub fn path(deck_id: &str) -> String {
    format!("guides/{}.own.json", ai_memory::safe_id(deck_id))
}

/// What is noted; none where it does not read or a later app wrote it, and then nothing is written over it.
#[must_use]
pub fn read(text: Option<&str>) -> Option<OwnWords> {
    let Some(text) = text.filter(|t| !kotlin::is_blank(t)) else { return Some(OwnWords::default()) };
    kotlinx::decode::<OwnWords>(text, &JSON).ok().filter(|own| own.version <= VERSION)
}

/// The text to keep.
///
/// # Errors
///
/// Never, for what this class holds.
pub fn write(own: &OwnWords) -> Result<String, Failure> {
    kotlinx::encode(own, &JSON)
}

/// Two devices' as one: whatever the person wrote on either. None where a side does not read.
#[must_use]
pub fn joined(mine: &str, theirs: &str) -> Option<String> {
    let (mut all, theirs) = (read(Some(mine))?, read(Some(theirs))?);
    for (here, there) in [(&mut all.texts, theirs.texts), (&mut all.let_go, theirs.let_go)] {
        for (key, prints) in there {
            let here = here.entry(key).or_default();
            for (print, at) in prints {
                let held = here.entry(print).or_insert(at);
                *held = at.max(*held);
            }
            newest(here);
        }
    }
    write(&all).ok()
}

fn newest(prints: &mut BTreeMap<String, i64>) {
    // By when they were noted and not by how many there are: a table's cells are noted together.
    let times: BTreeSet<i64> = prints.values().copied().collect();
    if let Some(oldest) = times.iter().rev().nth(MOST - 1) {
        prints.retain(|_, at| *at >= *oldest);
    }
}

fn print(text: &str) -> String {
    take(&sha256::hex_text(text), 16)
}

impl OwnWords {
    /// With `text` as the person's own at `spot`. Nothing where there are no words.
    #[must_use]
    pub fn noted(mut self, spot: &Spot, text: &str, at: i64) -> Self {
        if !kotlin::is_blank(text) {
            let (key, print) = (spot.key(), print(text));
            // Later than what it stands against, whatever the clock says.
            let at = self.let_go.get(&key).and_then(|gone| gone.get(&print)).map_or(at, |gone| at.max(gone + 1));
            let here = self.texts.entry(key).or_default();
            here.insert(print, at);
            newest(here);
        }
        self
    }

    /// With all that stands at `spot` of `book` as the person's: they say so, whoever wrote it.
    #[must_use]
    pub fn claimed(self, book: &GuideBook, spot: &Spot, now: i64) -> Self {
        at(book, spot).iter().fold(self, |own, text| own.noted(spot, text, now))
    }

    /// Whether every word at each of `spots` in `book` is the person's.
    #[must_use]
    pub fn has_all(&self, book: &GuideBook, spots: &[Spot]) -> bool {
        let there = words(book);
        let mut here = there.iter().filter(|here| spots.contains(&here.spot)).peekable();
        here.peek().is_some() && here.all(|here| here.texts.iter().all(|text| self.holds(&here.spot.key(), text)))
    }

    /// With every word the person had at `spot` let go of: Ai may change what stands there, until they write there again.
    #[must_use]
    pub fn freed(mut self, spot: &Spot, at: i64) -> Self {
        let key = spot.key();
        if let Some(own) = self.texts.get(&key) {
            let here = self.let_go.entry(key).or_default();
            for (print, noted) in own {
                here.insert(print.clone(), at.max(noted + 1));
            }
            newest(here);
        }
        self
    }

    fn holds(&self, key: &str, text: &str) -> bool {
        let (print, none) = (print(text), i64::MIN);
        let at = |of: &BTreeMap<String, BTreeMap<String, i64>>| of.get(key).and_then(|all| all.get(&print)).copied();
        at(&self.texts).is_some_and(|noted| noted > at(&self.let_go).unwrap_or(none))
    }

    /// Every place of `book` that has words of the person's, with those alone.
    #[must_use]
    pub fn standing(&self, book: &GuideBook) -> Vec<Words> {
        if self.texts.is_empty() {
            return Vec::new();
        }
        let mut all = words(book);
        all.retain_mut(|here| {
            let key = here.spot.key();
            here.texts.retain(|text| self.holds(&key, text));
            !here.texts.is_empty()
        });
        all
    }

    /// The same between two states that the person may have typed between: what they wrote over themselves, where words of theirs stand that did not
    /// before, is nobody's loss. Never asked of a write of Ai's, which may bring an older wording of theirs back over the newest.
    #[must_use]
    pub fn replaced(&self, was: &GuideBook, now: &GuideBook) -> Vec<Replaced> {
        let (since, had) = (self.standing(now), words(was));
        let at = |all: &[Words], spot: &Spot| all.iter().find(|here| here.spot == *spot).cloned();
        let by_them = |gone: &Replaced| {
            let (Some(since), Some(had)) = (at(&since, &gone.was.spot), at(&had, &gone.was.spot)) else { return false };
            since.texts.iter().any(|text| !had.texts.contains(text))
        };
        let mut gone = self.taken(was, now);
        gone.retain(|gone| !by_them(gone));
        gone
    }

    /// The person's words in `was` that `now` has neither at their place nor, all of a place's together, at another of its kind that did not have
    /// them already. Each text counts by itself: one of two at a place may be gone.
    #[must_use]
    pub fn taken(&self, was: &GuideBook, now: &GuideBook) -> Vec<Replaced> {
        let own = self.standing(was);
        if own.is_empty() {
            return Vec::new();
        }
        let (had, now) = (words(was), words(now));
        let all_in = |here: &Words, own: &Words| own.texts.iter().all(|text| here.texts.contains(text));
        let mut gone = Vec::new();
        for mut mine in own {
            let moved = |n: &Words| {
                let there = had.iter().any(|h| h.spot == n.spot && all_in(h, &mine));
                n.spot != mine.spot && n.spot.like(&mine.spot) && all_in(n, &mine) && !there
            };
            if now.iter().any(moved) {
                continue;
            }
            let stands = now.iter().find(|here| here.spot == mine.spot).cloned();
            if let Some(stands) = &stands {
                mine.texts.retain(|text| !stands.texts.contains(text));
            }
            if !mine.texts.is_empty() {
                gone.push(Replaced { was: mine, now: stands });
            }
        }
        gone
    }
}

/// What stands at `spot` in `book`.
fn at(book: &GuideBook, spot: &Spot) -> Vec<String> {
    words(book).into_iter().find(|here| here.spot == *spot).map(|here| here.texts).unwrap_or_default()
}

/// Every place of `book` that has words.
#[must_use]
fn words(book: &GuideBook) -> Vec<Words> {
    let cover = [&book.title, &book.subtitle, &book.big_idea, &book.writing_style];
    let mut out = vec![(Spot::Cover, String::new(), cover.map(Clone::clone).to_vec())];
    for c in &book.chapters {
        out.push((Spot::Chapter(c.id.clone()), c.title.clone(), vec![c.title.clone(), c.summary.clone()]));
        for s in &c.sections {
            out.push((Spot::Section(s.id.clone()), c.title.clone(), vec![s.title.clone()]));
            out.extend(s.blocks.0.iter().map(|b| (Spot::Block(b.id()), c.title.clone(), said(b))));
        }
    }
    let said = out.into_iter().map(|(spot, chapter, mut texts)| {
        texts.retain(|t| !kotlin::is_blank(t));
        Words { spot, chapter, texts }
    });
    said.filter(|here| !here.texts.is_empty()).collect()
}

fn said(block: &Block) -> Vec<String> {
    guide_book::tree(block).map(|tree| texts(&tree)).unwrap_or_default()
}

/// The texts of a part of a guide, as they stand in its file, without what the app itself stamps on it.
#[must_use]
pub(super) fn texts(tree: &Element) -> Vec<String> {
    fn all(e: &Element, out: &mut Vec<String>) {
        match e {
            Element::Object(o) => {
                o.entries()
                    .filter(|(k, _)| !["type", "id", "deckPrint", "notesHash"].contains(k))
                    .for_each(|(_, e)| all(e, out));
            }
            Element::Array(items) => items.iter().for_each(|e| all(e, out)),
            Element::Primitive { content, is_string: true } => out.push(content.clone()),
            _ => {}
        }
    }
    let mut out = Vec::new();
    all(tree, &mut out);
    out
}

/// What Ai is told of the person's own words in `book`, in one chapter of it or in all; empty where there are none.
#[must_use]
pub fn told(own: &OwnWords, book: &GuideBook, chapter: Option<&str>) -> String {
    let of = |spot: &Spot| match spot {
        Spot::Cover => (None, "cover".to_string()),
        Spot::Chapter(id) | Spot::Section(id) | Spot::Block(id) => {
            let has = |c: &&guide_book::Chapter| {
                c.id == *id || c.sections.iter().any(|s| s.id == *id || s.blocks.0.iter().any(|b| b.id() == *id))
            };
            (book.chapters.iter().find(has), id.clone())
        }
    };
    let mut lines: Vec<String> = Vec::new();
    for here in own.standing(book) {
        let (home, id) = of(&here.spot);
        let wanted = chapter.is_none_or(|c| {
            home.is_some_and(|h| h.id == c || kotlin::equals_ignore_case(kotlin::trim(&h.title), kotlin::trim(c)))
        });
        if wanted {
            lines.push(format!("- [{id}] \u{201c}{}\u{201d}", one_line::flat(&here.texts.join(" "), 70)));
        }
    }
    if lines.is_empty() {
        return String::new();
    }
    format!("{TOLD}\n{}", lines.join("\n"))
}
