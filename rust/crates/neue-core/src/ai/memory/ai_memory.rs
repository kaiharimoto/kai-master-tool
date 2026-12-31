//! `core/ai/memory/AiMemory.kt`: Ai's memory, markdown files it writes itself, as entries (one bullet each) under a
//! title the app writes. What it knows of the game is never refused for size; only the person's profile is bounded.
//!
//! Parity lanes: `ai-evidence` ([`safe_id`]), `ai-memory`.

use crate::ai::web::one_line;
use std::collections::HashSet;

use crate::kotlin;

use super::super::{take, text_of, units};

/// `MemoryKind`: a kind of memory file, its path, its cap, its title and one entry's ceiling.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryKind {
    /// `USER`: what Ai learns about the person, always in the prompt whole, so bounded.
    User,
    /// `AGENT`: Ai's notes to itself.
    Agent,
    /// `DECK`: notes on one deck in no web.
    Deck,
    /// `WEB`: notes on one web.
    Web,
    /// `GUIDE`: how one deck plays.
    Guide,
}

/// `UNBOUNDED`: no cap on the file's length.
pub const UNBOUNDED: i32 = i32::MAX;

/// `ENTRY_CEILING`: one entry's ceiling in a file with no cap.
pub const ENTRY_CEILING: i32 = 8_000;

impl MemoryKind {
    /// Every kind, in Kotlin's order.
    pub const ENTRIES: [Self; 5] = [Self::User, Self::Agent, Self::Deck, Self::Web, Self::Guide];

    /// The enum's name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::User => "USER",
            Self::Agent => "AGENT",
            Self::Deck => "DECK",
            Self::Web => "WEB",
            Self::Guide => "GUIDE",
        }
    }

    /// `file`: its path, `%s` for a deck's or web's id.
    #[must_use]
    pub fn file(self) -> &'static str {
        match self {
            Self::User => "USER.md",
            Self::Agent => "MEMORY.md",
            Self::Deck => "decks/%s.md",
            Self::Web => "webs/%s.md",
            Self::Guide => "guides/%s.md",
        }
    }

    /// `limit`: its cap in characters, [`UNBOUNDED`] for none.
    #[must_use]
    pub fn limit(self) -> i32 {
        if self == Self::User { 5000 } else { UNBOUNDED }
    }

    /// `title`, `%s` for a name.
    #[must_use]
    pub fn title(self) -> &'static str {
        match self {
            Self::User => "What %s knows about you",
            Self::Agent => "%s's notes to self",
            Self::Deck | Self::Web => "Notes on %s",
            Self::Guide => "How %s plays",
        }
    }

    /// `entryLimit`: one entry's ceiling, half the cap for the profile.
    #[must_use]
    pub fn entry_limit(self) -> i32 {
        if self == Self::User { self.limit() / 2 } else { ENTRY_CEILING }
    }

    /// `bounded`: whether the file has a cap.
    #[must_use]
    pub fn bounded(self) -> bool {
        self.limit() != UNBOUNDED
    }
}

/// `MemoryDoc`: a file read, its lines before the entries and its entries.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MemoryDoc {
    /// The title, and any note above the entries.
    pub preamble: Vec<String>,
    /// One entry a bullet.
    pub entries: Vec<String>,
}

impl MemoryDoc {
    /// `used`: the entries' length, in UTF-16 units.
    #[must_use]
    pub fn used(&self) -> i32 {
        self.entries.iter().map(|e| i32::try_from(kotlin::length(e)).unwrap_or(i32::MAX)).fold(0, i32::wrapping_add)
    }

    /// `render()`: the file again.
    #[must_use]
    pub fn render(&self) -> String {
        let mut out = String::new();
        let end = self.preamble.iter().rposition(|l| !kotlin::is_blank(l)).map_or(0, |i| i + 1);
        for line in &self.preamble[..end] {
            out.push_str(line);
            out.push('\n');
        }
        if !self.entries.is_empty() {
            if !out.is_empty() {
                out.push('\n');
            }
            for e in &self.entries {
                out.push_str("- ");
                out.push_str(e);
                out.push('\n');
            }
        }
        out
    }

    /// `MemoryDoc.blank(title)`.
    #[must_use]
    pub fn blank(title: &str) -> Self {
        Self { preamble: vec![format!("# {title}")], entries: Vec::new() }
    }
}

/// `MemoryWrite`: what a write did, in words Ai reads back.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MemoryWrite {
    /// `Done`: the file as it is now, and what happened.
    Done(MemoryDoc, String),
    /// `Refused`: why not.
    Refused(String),
}

/// `AiMemory.parse(text)`: entries are `- ` lines; an indented line under one continues it.
#[must_use]
pub fn parse(text: &str) -> MemoryDoc {
    let mut preamble: Vec<String> = Vec::new();
    let mut entries: Vec<String> = Vec::new();
    let mut in_entries = false;
    for raw in kotlin::lines(text) {
        let line = kotlin::trim_end(raw);
        let bullet = line.starts_with("- ") || line.starts_with("* ");
        if bullet {
            in_entries = true;
            entries.push(kotlin::trim(&line[2..]).to_string());
        } else if in_entries
            && !kotlin::is_blank(line)
            && (raw.starts_with("  ") || raw.starts_with('\t'))
            && !entries.is_empty()
        {
            let last = entries.len() - 1;
            entries[last] = format!("{} {}", entries[last], kotlin::trim(line));
        } else if !in_entries {
            preamble.push(line.to_string());
        } else if !kotlin::is_blank(line) {
            entries.push(kotlin::trim(line).to_string());
        }
    }
    while preamble.last().is_some_and(|l| kotlin::is_blank(l)) {
        preamble.pop();
    }
    MemoryDoc { preamble, entries: entries.into_iter().filter(|e| !kotlin::is_blank(e)).collect() }
}

/// `AiMemory.hasEntries(text)`: whether `text` holds an entry at all.
#[must_use]
pub fn has_entries(text: Option<&str>) -> bool {
    text.is_some_and(|t| {
        kotlin::lines(t).into_iter().any(|l| {
            let l = kotlin::trim_end(l);
            (l.starts_with("- ") || l.starts_with("* ")) && kotlin::length(l) > 2
        })
    })
}

/// One line: an entry never spans lines.
fn clean(text: &str) -> String {
    let joined =
        kotlin::lines(text).into_iter().map(kotlin::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ");
    kotlin::trim(joined.strip_prefix("- ").unwrap_or(&joined)).to_string()
}

fn size(doc: &MemoryDoc, limit: i32) -> String {
    let n = doc.entries.len();
    if limit == UNBOUNDED {
        format!("{n} {}, {} characters", if n == 1 { "entry" } else { "entries" }, doc.used())
    } else {
        format!("{}/{limit} characters", doc.used())
    }
}

fn length(text: &str) -> i32 {
    i32::try_from(kotlin::length(text)).unwrap_or(i32::MAX)
}

fn listed(doc: &MemoryDoc) -> String {
    doc.entries.iter().map(|e| format!("- {e}")).collect::<Vec<_>>().join("\n")
}

/// `AiMemory.add(doc, text, limit, entryLimit)`.
#[must_use]
pub fn add(doc: &MemoryDoc, text: &str, limit: i32, entry_limit: i32) -> MemoryWrite {
    let entry = clean(text);
    if entry.is_empty() {
        return MemoryWrite::Refused("Nothing to add.".to_string());
    }
    if doc.entries.iter().any(|e| kotlin::equals_ignore_case(e, &entry)) {
        return MemoryWrite::Refused("That is already remembered.".to_string());
    }
    if length(&entry) > entry_limit {
        return MemoryWrite::Refused(format!(
            "Too long for one entry ({} characters). Say it in under {entry_limit}, or split it.",
            length(&entry)
        ));
    }
    if limit != UNBOUNDED && doc.used().wrapping_add(length(&entry)) > limit {
        return MemoryWrite::Refused(format!(
            "Memory is full ({}/{limit} characters). Replace or remove an entry first \u{2014} keep what will still matter. Entries:\n{}",
            doc.used(),
            listed(doc)
        ));
    }
    let mut next = doc.clone();
    next.entries.push(entry);
    let words = format!("Remembered ({}).", size(&next, limit));
    MemoryWrite::Done(next, words)
}

/// `AiMemory.replace(doc, oldText, text, limit, entryLimit)`.
#[must_use]
pub fn replace(doc: &MemoryDoc, old_text: &str, text: &str, limit: i32, entry_limit: i32) -> MemoryWrite {
    let entry = clean(text);
    if entry.is_empty() {
        return remove(doc, old_text);
    }
    if length(&entry) > entry_limit {
        return MemoryWrite::Refused(format!(
            "Too long for one entry ({} characters). Say it in under {entry_limit}, or split it.",
            length(&entry)
        ));
    }
    let at = match find(doc, old_text) {
        Found::None => return not_found(doc, old_text),
        Found::Many => return ambiguous(old_text),
        Found::One(at) => at,
    };
    let mut next = doc.clone();
    next.entries[at] = entry;
    if limit != UNBOUNDED && next.used() > limit {
        return MemoryWrite::Refused(format!("That would make memory {}/{limit} characters. Shorten it.", next.used()));
    }
    let words = format!("Replaced ({}).", size(&next, limit));
    MemoryWrite::Done(next, words)
}

/// `AiMemory.remove(doc, oldText)`.
#[must_use]
pub fn remove(doc: &MemoryDoc, old_text: &str) -> MemoryWrite {
    let at = match find(doc, old_text) {
        Found::None => return not_found(doc, old_text),
        Found::Many => return ambiguous(old_text),
        Found::One(at) => at,
    };
    let mut next = doc.clone();
    next.entries.remove(at);
    MemoryWrite::Done(next, "Removed.".to_string())
}

/// What a part of an entry finds.
enum Found {
    /// No entry holds it.
    None,
    /// More than one does.
    Many,
    /// This one does.
    One(usize),
}

/// The entry holding `part`: its index, or that more than one does, or none.
fn find(doc: &MemoryDoc, part: &str) -> Found {
    let t = kotlin::trim(part);
    let needle = kotlin::trim(t.strip_prefix("- ").unwrap_or(t));
    if needle.is_empty() {
        return Found::None;
    }
    let hits: Vec<usize> = doc
        .entries
        .iter()
        .enumerate()
        .filter(|(_, e)| kotlin::contains_ignore_case(e, needle))
        .map(|(i, _)| i)
        .collect();
    match hits.len() {
        0 => Found::None,
        1 => Found::One(hits[0]),
        _ => Found::Many,
    }
}

fn not_found(doc: &MemoryDoc, part: &str) -> MemoryWrite {
    let list = listed(doc);
    MemoryWrite::Refused(format!(
        "No entry holds \u{201c}{part}\u{201d}. Entries:\n{}",
        if list.is_empty() { "(none)".to_string() } else { list }
    ))
}

fn ambiguous(part: &str) -> MemoryWrite {
    MemoryWrite::Refused(format!("More than one entry holds \u{201c}{part}\u{201d}; quote more of the one you mean."))
}

/// `AiMemory.fold(web, deck, deckName)`: a deck joining a web, its notes the web's, each marked with its name.
#[must_use]
pub fn fold(web: &MemoryDoc, deck: &MemoryDoc, deck_name: &str) -> MemoryDoc {
    let deck_name = one_line::joined(deck_name);
    // A set, so folding a long deck file into a long web file is never entries times entries.
    let mut held: HashSet<String> = web.entries.iter().map(|e| kotlin::lowercase(e)).collect();
    let mut next = web.clone();
    for e in &deck.entries {
        let marked = format!("[{deck_name}] {e}");
        if held.insert(kotlin::lowercase(&marked)) {
            next.entries.push(marked);
        }
    }
    next
}

/// `AiMemory.path(kind, id)`: the file's name under the memory folder.
#[must_use]
pub fn path(kind: MemoryKind, id: Option<&str>) -> String {
    match kind {
        MemoryKind::Deck | MemoryKind::Web | MemoryKind::Guide => kind.file().replace("%s", &safe_id(id.unwrap_or(""))),
        _ => kind.file().to_string(),
    }
}

/// `AiMemory.safeId(id)`: an id as a file name, every UTF-16 unit that is no letter, digit, `-` or `_` made `_`, at
/// most 80 units. Half of a pair is neither, so a character past U+FFFF is two `_`.
#[must_use]
pub fn safe_id(id: &str) -> String {
    let out: Vec<u16> = units(id)
        .into_iter()
        .map(|u| {
            if kotlin::is_letter_or_digit(u) || u == u16::from(b'-') || u == u16::from(b'_') {
                u
            } else {
                u16::from(b'_')
            }
        })
        .take(80)
        .collect();
    text_of(&out)
}

/// `AiMemory.title(kind, name)`.
#[must_use]
pub fn title(kind: MemoryKind, name: &str) -> String {
    kind.title().replace("%s", &one_line::joined(name))
}

/// `String.take(n)` on a count Kotlin holds as an `Int`.
pub(crate) fn take_units(text: &str, n: i32) -> String {
    take(text, usize::try_from(n.max(0)).unwrap_or(0))
}
