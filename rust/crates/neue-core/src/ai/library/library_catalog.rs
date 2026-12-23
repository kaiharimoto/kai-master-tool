//! `core/ai/library/LibraryCatalog.kt`: the Library's shelves and documents, listed from the folders' listings alone, and a
//! document's count read off its text.
//!
//! Parity lane: `ai-library`.

use std::collections::HashMap;

use super::{FileStat, LibraryFiles};
use crate::ai::course::course;
use crate::ai::deck_learning;
use crate::ai::evidence::ledger::{self, Status};
use crate::ai::memory::ai_memory::{self, MemoryKind};
use crate::ai::report::book::guide_book;
use crate::ai::report::session_report;
use crate::kotlin;
use crate::shootout::store::shootout_paths;

/// `LibraryKind`: what a document of the Library is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LibraryKind {
    /// A deck's guide.
    Guide,
    /// A deck's reader's guide.
    Book,
    /// What Ai noted of a deck.
    Notes,
    /// Its Fine Tuning reports.
    Reports,
    /// Its numbers and their proof.
    Evidence,
    /// How its hands are judged.
    Rubric,
    /// What Ai noted of a web.
    Web,
    /// What Ai learnt at large.
    Lessons,
    /// Who Ai is.
    Soul,
    /// Who the person is.
    User,
    /// A chapter's notes from a course.
    Course,
    /// A deck's playbook in words.
    Playbook,
}

impl LibraryKind {
    /// Its name and its title.
    const fn said(self) -> (&'static str, &'static str) {
        match self {
            Self::Guide => ("GUIDE", "Guide"),
            Self::Book => ("BOOK", "Book"),
            Self::Notes => ("NOTES", "Notes"),
            Self::Reports => ("REPORTS", "Reports"),
            Self::Evidence => ("EVIDENCE", "Evidence"),
            Self::Rubric => ("RUBRIC", "Rubric"),
            Self::Web => ("WEB", "Web notes"),
            Self::Lessons => ("LESSONS", "Lessons"),
            Self::Soul => ("SOUL", "Character"),
            Self::User => ("USER", "About you"),
            Self::Course => ("COURSE", "Course notes"),
            Self::Playbook => ("PLAYBOOK", "Playbook"),
        }
    }

    /// The enum's name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        self.said().0
    }

    /// `title`.
    #[must_use]
    pub const fn title(self) -> &'static str {
        self.said().1
    }
}

/// `Shelf`: the Library's shelves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shelf {
    /// The deck in view's.
    ThisDeck,
    /// The webs'.
    Webs,
    /// Ai's own.
    Ai,
    /// All of it.
    Everything,
}

impl Shelf {
    /// Every shelf, in Kotlin's order.
    pub const ENTRIES: [Self; 4] = [Self::ThisDeck, Self::Webs, Self::Ai, Self::Everything];

    /// `title`.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::ThisDeck => "This deck",
            Self::Webs => "Webs",
            Self::Ai => "Ai",
            Self::Everything => "Everything",
        }
    }
}

/// `LibraryDoc`: one document, and nothing of its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryDoc {
    /// Where it lives, under the data folder.
    pub path: String,
    /// What it is.
    pub kind: LibraryKind,
    /// Whose it is: `deck:<id>`, `web:<id>` or `ai`.
    pub scope: String,
    /// Its title for the shelf.
    pub title: String,
    /// Its size.
    pub bytes: i64,
    /// When it changed.
    pub updated: i64,
    /// The deck or web it is about, by name.
    pub about: Option<String>,
}

/// `LibraryCatalog.AI`.
pub const AI: &str = "ai";
/// `LibraryCatalog.DECK`.
pub const DECK: &str = "deck:";
/// `LibraryCatalog.WEB`.
pub const WEB: &str = "web:";
/// `LibraryCatalog.MEMORY`: Ai's memory folder, under the data folder.
pub const MEMORY: &str = "ai";

const BOOK: &str = ".book.json";

/// `LibraryCatalog`: everything Ai knows, listed from where it lives.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct LibraryCatalog {
    /// Every document.
    pub docs: Vec<LibraryDoc>,
}

/// A deck's or web's id by the name its files are kept under, the last of two that share one, and its own name.
struct Named<'a> {
    by_safe: HashMap<String, &'a str>,
    names: HashMap<&'a str, &'a str>,
}

impl<'a> Named<'a> {
    fn new(all: &'a [(String, String)], safe: fn(&str) -> String) -> Self {
        Self {
            by_safe: all.iter().map(|(id, _)| (safe(id), id.as_str())).collect(),
            names: all.iter().map(|(id, name)| (id.as_str(), name.as_str())).collect(),
        }
    }

    fn id(&self, safe: &str) -> String {
        self.by_safe.get(safe).copied().unwrap_or(safe).to_string()
    }

    fn name(&self, id: &str) -> Option<String> {
        self.names.get(id).map(ToString::to_string)
    }
}

fn doc(f: &FileStat, kind: LibraryKind, scope: String, title: String, about: Option<String>) -> LibraryDoc {
    LibraryDoc { path: f.path.clone(), kind, scope, title, bytes: f.bytes, updated: f.updated, about }
}

/// What a file of Ai's memory folder is, or none for one that is not knowledge.
fn in_memory(f: &FileStat, decks: &Named, webs: &Named) -> Option<LibraryDoc> {
    use LibraryKind as K;
    let rel = f.path.strip_prefix("ai/").unwrap_or(&f.path);
    let dir = rel.split_once('/').map_or("", |(d, _)| d);
    let name = rel.rsplit_once('/').map_or(rel, |(_, n)| n);
    let own = |kind: K| Some(doc(f, kind, AI.to_string(), kind.title().to_string(), None));
    if rel == MemoryKind::Agent.file() {
        return own(K::Lessons);
    }
    if rel == "SOUL.md" {
        return own(K::Soul);
    }
    if rel == MemoryKind::User.file() {
        return own(K::User);
    }
    let of_deck = |kind: K, ending: &str| {
        let safe = name.strip_suffix(ending)?;
        let id = decks.id(safe);
        let about = decks.name(&id);
        let title = format!("{} \u{b7} {}", kind.title(), about.as_deref().unwrap_or(safe));
        Some(doc(f, kind, format!("{DECK}{id}"), title, about))
    };
    match dir {
        "guides" => of_deck(K::Book, BOOK).or_else(|| of_deck(K::Guide, ".md")),
        "playbooks" => of_deck(K::Playbook, ".md"),
        "decks" => of_deck(K::Notes, ".md"),
        "reports" => of_deck(K::Reports, ".json"),
        "evidence" => of_deck(K::Evidence, ".json"),
        // A studied course's notes, a chapter a document: the course's own words stay in its pages.
        course::ROOT => {
            let parts: Vec<&str> = rel.split('/').collect();
            let &[_, id, "notes", _] = parts.as_slice() else { return None };
            let chapter = name.strip_suffix(".md")?;
            Some(doc(f, K::Course, AI.to_string(), format!("Course \u{b7} {id} \u{b7} ch. {chapter}"), None))
        }
        "webs" => {
            let safe = name.strip_suffix(".md")?;
            let id = webs.id(safe);
            let about = webs.name(&id);
            let title = format!("Notes \u{b7} {}", about.as_deref().unwrap_or(safe));
            Some(doc(f, K::Web, format!("{WEB}{id}"), title, about))
        }
        _ => None,
    }
}

/// What a file of the Shootout's folder is: a rubric, or nothing the Library lists.
fn in_shootout(f: &FileStat, decks: &Named) -> Option<LibraryDoc> {
    let rel = f.path.strip_prefix("shootout/").unwrap_or(&f.path);
    if !rel.ends_with(shootout_paths::RUBRIC) || rel.matches('/').count() != 1 {
        return None;
    }
    let (folder, file) = rel.split_once('/')?;
    let id = decks.id(folder);
    let matchup = file.strip_suffix(shootout_paths::RUBRIC).unwrap_or(file);
    let against = if matchup == "alone" {
        matchup.to_string()
    } else {
        let known = decks.name(&decks.id(matchup)).or_else(|| decks.name(matchup));
        format!("against {}", known.as_deref().unwrap_or(matchup))
    };
    let about = decks.name(&id);
    Some(doc(f, LibraryKind::Rubric, format!("{DECK}{id}"), format!("Rubric \u{b7} {against}"), about))
}

/// `LibraryCatalog.build(files, decks, webs)`: the catalogue, its documents named from `decks` and `webs` (id and name). A
/// document whose deck is gone keeps its file's name as its title.
#[must_use]
pub fn build(files: &dyn LibraryFiles, decks: &[(String, String)], webs: &[(String, String)]) -> LibraryCatalog {
    let by_memory = Named::new(decks, ai_memory::safe_id);
    let of_webs = Named::new(webs, ai_memory::safe_id);
    let mut docs: Vec<LibraryDoc> =
        files.list(MEMORY).iter().filter_map(|f| in_memory(f, &by_memory, &of_webs)).collect();
    let by_shootout = Named::new(decks, shootout_paths::safe);
    docs.extend(files.list(shootout_paths::FOLDER).iter().filter_map(|f| in_shootout(f, &by_shootout)));
    docs.sort_by(|a, b| {
        kotlin::compare(&a.scope, &b.scope).then(a.kind.cmp(&b.kind)).then_with(|| kotlin::compare(&a.title, &b.title))
    });
    LibraryCatalog { docs }
}

impl LibraryCatalog {
    /// `shelf(shelf, deck)`: a shelf's documents; `deck` is the deck the first shelf is about.
    #[must_use]
    pub fn shelf(&self, which: Shelf, deck: Option<&str>) -> Vec<LibraryDoc> {
        let having = |keep: &dyn Fn(&LibraryDoc) -> bool| self.docs.iter().filter(|d| keep(d)).cloned().collect();
        match which {
            Shelf::ThisDeck => deck.map(|id| having(&|d| d.scope.strip_prefix(DECK) == Some(id))).unwrap_or_default(),
            Shelf::Webs => having(&|d| d.scope.starts_with(WEB)),
            Shelf::Ai => having(&|d| d.scope == AI),
            Shelf::Everything => {
                let mut all = self.docs.clone();
                let about = |d: &LibraryDoc| d.about.clone().unwrap_or_else(|| "\u{ffff}".to_string());
                all.sort_by(|a, b| kotlin::compare(&about(a), &about(b)).then(a.kind.cmp(&b.kind)));
                all
            }
        }
    }

    /// `scoped(scope)`: the documents for a scope as a script names it; none or `all` is everything.
    #[must_use]
    pub fn scoped(&self, scope: Option<&str>) -> Vec<LibraryDoc> {
        match scope {
            Some(s) if !kotlin::is_blank(s) && s != "all" => {
                self.docs.iter().filter(|d| d.scope == s).cloned().collect()
            }
            _ => self.docs.clone(),
        }
    }

    /// `doc(path)`.
    #[must_use]
    pub fn doc(&self, path: &str) -> Option<&LibraryDoc> {
        self.docs.iter().find(|d| d.path == path)
    }

    /// `ordered(first)`: every document, `first`'s first.
    #[must_use]
    pub fn ordered(&self, first: &[LibraryDoc]) -> Vec<LibraryDoc> {
        let rest = self.docs.iter().filter(|d| first.iter().all(|f| f.path != d.path));
        first.iter().chain(rest).cloned().collect()
    }
}

/// `LibraryCatalog.deckPaths(deckId)`: where each kind lives for one deck.
#[must_use]
pub fn deck_paths(deck: &str) -> Vec<String> {
    [
        ai_memory::path(MemoryKind::Guide, Some(deck)),
        guide_book::path(deck),
        ai_memory::path(MemoryKind::Deck, Some(deck)),
        session_report::path(deck),
        ledger::path(deck),
        deck_learning::playbook_words(deck),
    ]
    .iter()
    .map(|p| format!("{MEMORY}/{p}"))
    .collect()
}

/// `LibraryCatalog.count(doc, text)`: a document's count, from its text once it is read.
#[must_use]
pub fn count(doc: &LibraryDoc, text: &str) -> String {
    let n = match doc.kind {
        LibraryKind::Evidence => {
            let all = ledger::read(Some(text));
            let stale = all.iter().filter(|p| matches!(p.status, Status::Stale | Status::Contradicted)).count();
            let said = if stale > 0 { format!(", {stale} stale") } else { String::new() };
            format!("{} numbers{said}", commas(all.len()))
        }
        LibraryKind::Reports => match session_report::read(Some(text)).len() {
            1 => "1 report".to_string(),
            n => format!("{} reports", commas(n)),
        },
        _ => format!("{} words", commas(words(text))),
    };
    format!("{} \u{b7} {n}", doc.kind.title())
}

/// `LibraryCatalog.words(text)`: runs of letters or digits.
#[must_use]
pub fn words(text: &str) -> usize {
    let mut n = 0;
    let mut inside = false;
    for unit in text.encode_utf16() {
        let word = kotlin::is_letter_or_digit(unit);
        n += usize::from(word && !inside);
        inside = word;
    }
    n
}

fn commas(n: usize) -> String {
    let digits = n.to_string();
    let first = digits.len() % 3;
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && i % 3 == first {
            out.push(',');
        }
        out.push(c);
    }
    out
}
