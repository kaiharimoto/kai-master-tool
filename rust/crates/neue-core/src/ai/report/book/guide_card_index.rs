//! `core/ai/report/book/GuideCardIndex.kt`: a guide's vocabulary, found where its words are: the cards it names, the
//! deck's, the author's short forms and its archetypes. Each name is resolved once, then the longest whole phrase is matched
//! from left to right.
//!
//! Offsets are in UTF-16 units, as Kotlin counts them.
//!
//! Parity lane: `guide-names`.

use super::guide_book::{self, Block, Cells, GuideBook, guide_name_key};
use super::guide_facts::{self, Row};
use super::guide_home::GuideHome;
use crate::ai::{text_of, units};
use crate::json::Element;
use crate::kotlin;
use crate::kotlinx::{Failure, Map};

/// `GuideCardMatch`: half-open offsets in the text. A negative id is one of the book's archetypes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuideCardMatch {
    /// The card, or the archetype.
    pub card_id: i32,
    /// Where it begins.
    pub start: usize,
    /// Where it ends.
    pub end: usize,
    /// Its name as the book first gave it.
    pub name: String,
}

/// `GuideCardMention`: a match and where the reader can go to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuideCardMention {
    /// The card, or the archetype.
    pub card_id: i32,
    /// The chapter.
    pub chapter_id: String,
    /// The section, blank in a chapter's own words.
    pub section_id: String,
    /// The block, blank in a title.
    pub block_id: String,
    /// The name.
    pub name: String,
    /// The words round it.
    pub excerpt: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Entry {
    key: Vec<u16>,
    id: i32,
    name: String,
}

/// The deck a reader shows beside the book, whose rows are what a deck block says.
#[derive(Debug, Clone, Copy, Default)]
pub struct Zones<'a> {
    /// The Main Deck, every copy.
    pub main: Option<&'a [String]>,
    /// The Extra Deck.
    pub extra: Option<&'a [String]>,
    /// The Side Deck.
    pub side: Option<&'a [String]>,
}

/// The names a book's words are matched against, apart from the book: what a reader keeps while it is open.
#[derive(Debug, Clone, Default)]
pub struct GuideNames {
    entries: Vec<Entry>,
    archetypes: Vec<(i32, String)>,
}

/// `GuideCardIndex`.
#[derive(Debug, Clone)]
pub struct GuideCardIndex<'a> {
    book: &'a GuideBook,
    names: GuideNames,
    deck: Vec<String>,
    shown: Option<Zones<'a>>,
}

/// `GuideCardIndex.hidden`: what a block holds that is no word of the guide's.
const HIDDEN: &[&str] =
    &["id", "type", "kind", "ref", "of", "compute", "role", "checked", "desk", "phone", "mobileCards"];

fn word(unit: u16) -> bool {
    kotlin::is_letter_or_digit(unit) || unit == u16::from(b'_')
}

fn fold(unit: u16) -> u16 {
    if unit == 0x2019 || unit == 0x2018 { u16::from(b'\'') } else { kotlin::lowercase_char(unit) }
}

/// Where `part` next stands in `text` from `at`.
fn index_of(text: &[u16], part: [u16; 2], at: usize) -> Option<usize> {
    text.get(at..)?.windows(2).position(|w| w == part).map(|i| at + i)
}

const OPEN: [u16; 2] = [0x5b, 0x5b];
const CLOSE: [u16; 2] = [0x5d, 0x5d];

fn distinct(names: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for name in names {
        if !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

fn put(entries: &mut Vec<Entry>, name: &str, id: i32, canonical: &str) {
    let key = guide_name_key(name);
    if key.is_empty() || key.starts_with(['#', '^']) {
        return;
    }
    let key = units(&key);
    if entries.iter().all(|e| e.key != key) {
        entries.push(Entry { key, id, name: canonical.to_string() });
    }
}

fn entry_of<'e>(entries: &'e [Entry], name: &str) -> Option<&'e Entry> {
    let key = units(&guide_name_key(name));
    entries.iter().find(|e| e.key == key)
}

/// `GuideCardIndex.build(book, otherCards, resolve)`: `resolve` gives the card a name is, by its id.
///
/// # Errors
///
/// A block kept as it was that kotlinx cannot write.
pub fn build<'a>(
    book: &'a GuideBook,
    other_cards: &[String],
    resolve: &dyn Fn(&str) -> Option<i32>,
) -> Result<GuideCardIndex<'a>, Failure> {
    // Only the guide's own words name a card; a home, a method and the names' own tables do not.
    let mut plain = book.clone();
    plain.home = GuideHome::default();
    plain.card_aliases = Map::default();
    plain.archetypes = Map::default();
    plain.writing_style.clear();
    plain.methodology.clear();
    let explicit = guide_book::named(&guide_book::write(&plain)?);
    let aliased = book.card_aliases.0.iter().map(|(_, v)| v.clone());
    let named = distinct(book.cards().into_iter().chain(other_cards.iter().cloned()).chain(explicit).chain(aliased));

    let mut entries: Vec<Entry> = Vec::new();
    let mut canonical: Vec<(i32, String)> = Vec::new();
    for name in &named {
        let Some(id) = resolve(name).filter(|id| *id > 0) else { continue };
        if canonical.iter().all(|(k, _)| *k != id) {
            canonical.push((id, kotlin::trim(name).to_string()));
        }
        let first = canonical.iter().find(|(k, _)| *k == id).map_or("", |(_, n)| n);
        put(&mut entries, name, id, first);
    }
    let mut archetypes = Vec::new();
    for (id, (name, _)) in (1..).map(|n: i32| -n).zip(&book.archetypes.0) {
        put(&mut entries, name, id, name);
        archetypes.push((id, name.clone()));
    }
    // A short form stands for one card or for nothing: two that differ only in case and disagree are neither.
    for key in distinct(book.card_aliases.0.iter().map(|(k, _)| guide_name_key(k))) {
        let same = book.card_aliases.0.iter().filter(|(k, _)| guide_name_key(k) == key);
        let mut targets: Vec<Option<Entry>> = Vec::new();
        for (_, card) in same {
            let target = entry_of(&entries, card).cloned();
            if !targets.contains(&target) {
                targets.push(target);
            }
        }
        if let [Some(only)] = targets.as_slice() {
            put(&mut entries, &key, only.id, &only.name);
        }
    }
    Ok(GuideCardIndex { book, names: GuideNames { entries, archetypes }, deck: other_cards.to_vec(), shown: None })
}

/// `GuideCardIndex.build(book, main, extra, side, resolve)`, the reader's: a deck block says the rows it shows, so a role
/// taken out leaves no reference behind.
///
/// # Errors
///
/// As [`build`].
pub fn build_shown<'a>(
    book: &'a GuideBook,
    zones: Zones<'a>,
    resolve: &dyn Fn(&str) -> Option<i32>,
) -> Result<GuideCardIndex<'a>, Failure> {
    let all: Vec<String> = [zones.main, zones.extra, zones.side].into_iter().flatten().flatten().cloned().collect();
    Ok(GuideCardIndex { shown: Some(zones), ..build(book, &all, resolve)? })
}

/// The words round a match, its marks taken out.
fn excerpt(text: &[u16], start: usize, end: usize) -> String {
    let (a, b) = (start.saturating_sub(46), text.len().min(end + 64));
    let words = text_of(&text[a..b]).replace("[[", "").replace("]]", "").replace("**", "").replace('\n', " ");
    let (before, after) = (if a == 0 { "" } else { "\u{2026}" }, if b == text.len() { "" } else { "\u{2026}" });
    format!("{before}{}{after}", kotlin::trim(&words))
}

/// Every text a block holds that is the guide's words.
fn collect<'e>(value: &'e Element, out: &mut Vec<&'e str>) {
    match value {
        Element::Array(items) => items.iter().for_each(|v| collect(v, out)),
        Element::Object(o) => {
            o.entries().filter(|(key, _)| !HIDDEN.contains(key)).for_each(|(_, v)| collect(v, out));
        }
        Element::Primitive { content, is_string: true } => out.push(content),
        _ => {}
    }
}

impl GuideNames {
    /// `archetypes`: the book's families by their id here.
    #[must_use]
    pub fn archetypes(&self) -> &[(i32, String)] {
        &self.archetypes
    }

    /// `id(name)`.
    #[must_use]
    pub fn id(&self, name: &str) -> Option<i32> {
        entry_of(&self.entries, name).map(|e| e.id)
    }

    /// The longest name that stands whole at `at`.
    fn longest(&self, text: &[u16], at: usize) -> Option<&Entry> {
        let stands = |e: &&Entry| {
            let end = at + e.key.len();
            text.get(at..end).is_some_and(|here| here.iter().zip(&e.key).all(|(c, k)| fold(*c) == *k))
                && text.get(end).is_none_or(|c| !word(*c))
        };
        let mut best: Option<&Entry> = None;
        for e in self.entries.iter().filter(stands) {
            if best.is_none_or(|b| e.key.len() > b.key.len()) {
                best = Some(e);
            }
        }
        best
    }

    /// `matches(text)`.
    #[must_use]
    pub fn matches(&self, text: &str) -> Vec<GuideCardMatch> {
        let text = units(text);
        let mut out = Vec::new();
        let mut i = 0;
        while i < text.len() {
            if text[i..].starts_with(&OPEN)
                && let Some(end) = index_of(&text, CLOSE, i + 2)
            {
                if let Some(e) = entry_of(&self.entries, &text_of(&text[i + 2..end])) {
                    out.push(GuideCardMatch { card_id: e.id, start: i + 2, end, name: e.name.clone() });
                }
                i = end + 2;
                continue;
            }
            let inside = i > 0 && word(text[i - 1]);
            match self.longest(&text, i).filter(|_| !inside) {
                Some(e) => {
                    let end = i + e.key.len();
                    out.push(GuideCardMatch { card_id: e.id, start: i, end, name: e.name.clone() });
                    i = end;
                }
                None => i += 1,
            }
        }
        out
    }
}

impl GuideCardIndex<'_> {
    /// `archetypes`: the book's families by their id here.
    #[must_use]
    pub fn archetypes(&self) -> &[(i32, String)] {
        self.names.archetypes()
    }

    /// `id(name)`.
    #[must_use]
    pub fn id(&self, name: &str) -> Option<i32> {
        self.names.id(name)
    }

    /// `matches(text)`.
    #[must_use]
    pub fn matches(&self, text: &str) -> Vec<GuideCardMatch> {
        self.names.matches(text)
    }

    /// The names alone.
    #[must_use]
    pub fn into_names(self) -> GuideNames {
        self.names
    }

    /// The texts a deck block shows: the reader's rows and what is said under them, else the roles and the deck.
    fn deck_words(&self, block: &Cells) -> Vec<String> {
        let guided = guide_facts::has_guide_layout(block);
        if let Some(zones) = self.shown.filter(|_| guided) {
            let main = zones.main.unwrap_or_default();
            let copies = |name: &str| {
                let low = kotlin::lowercase(name);
                i32::try_from(main.iter().filter(|m| kotlin::lowercase(m) == low).count()).unwrap_or(i32::MAX)
            };
            let rows: Vec<Row> = guide_facts::deck_rows(block, self.book, &copies, zones.extra, zones.side, zones.main);
            let mut out = distinct(rows.iter().flat_map(|(_, cards)| cards.iter().cloned()));
            out.extend(rows.iter().map(|(name, _)| guide_facts::caption(block, name)));
            return out;
        }
        let from_deck = (block.layout == "fitted" || guided) && !self.deck.is_empty();
        let roles = self.book.roles.iter().flat_map(|r| &r.cards).map(|c| c.card.clone());
        let mut out = distinct(roles.filter(|_| !from_deck).chain(self.deck.iter().cloned()));
        out.extend(block.captions.0.iter().map(|(_, said)| said.clone()));
        out
    }

    /// The texts of a block, in the order they are read.
    fn block_words(&self, block: &Block) -> Result<Vec<String>, Failure> {
        Ok(match block {
            Block::Unknown(_) => Vec::new(),
            Block::Text(t) if !kotlin::is_blank(&t.representative_card) => {
                let mut out = vec![t.text.clone(), t.label.clone()];
                out.extend(t.links.iter().filter(|l| l.safe()).map(|l| l.label.clone()));
                out.extend(t.image_name().map(|_| t.image_alt.clone()));
                out
            }
            Block::Cells(c) => self.deck_words(c),
            other => {
                let tree = guide_book::tree(other)?;
                let mut out = Vec::new();
                collect(&tree, &mut out);
                out.into_iter().map(ToString::to_string).collect()
            }
        })
    }

    /// `mentions`: every match in the book's own words, in reading order.
    ///
    /// # Errors
    ///
    /// A block that kotlinx cannot write.
    pub fn mentions(&self) -> Result<Vec<GuideCardMention>, Failure> {
        let mut out: Vec<GuideCardMention> = Vec::new();
        for chapter in &self.book.chapters {
            let index = |text: &str, section: &str, block: &str, out: &mut Vec<GuideCardMention>| {
                let all = units(text);
                out.extend(self.matches(text).into_iter().map(|m| GuideCardMention {
                    card_id: m.card_id,
                    chapter_id: chapter.id.clone(),
                    section_id: section.to_string(),
                    block_id: block.to_string(),
                    excerpt: excerpt(&all, m.start, m.end),
                    name: m.name,
                }));
            };
            index(&chapter.title, "", "", &mut out);
            index(&chapter.summary, "", "", &mut out);
            for section in &chapter.sections {
                index(&section.title, &section.id, "", &mut out);
                for block in &section.blocks.0 {
                    let first = out.len();
                    let id = block.id();
                    for text in self.block_words(block)? {
                        index(&text, &section.id, &id, &mut out);
                    }
                    // A print beside a paragraph is one landing more, only when its words do not name the card already.
                    let print = match block {
                        Block::Text(t) => t.representative_name(),
                        _ => None,
                    };
                    let Some(card) = print.and_then(|n| entry_of(&self.names.entries, n)).filter(|e| e.id > 0) else {
                        continue;
                    };
                    if out[first..].iter().all(|m| m.card_id != card.id) {
                        out.push(GuideCardMention {
                            card_id: card.id,
                            chapter_id: chapter.id.clone(),
                            section_id: section.id.clone(),
                            block_id: id,
                            name: card.name.clone(),
                            excerpt: card.name.clone(),
                        });
                    }
                }
            }
        }
        Ok(out)
    }
}
