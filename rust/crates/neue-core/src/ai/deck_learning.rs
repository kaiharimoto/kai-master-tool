//! `core/ai/DeckLearning.kt`: what Ai learned about one deck, as files: one list, read by everything that deletes a deck,
//! copies its learning, shows it in the Library or forgets everything.
//!
//! Each store's own path is borrowed here, as the smallest piece of it (the stores themselves are later slices): the
//! reader's guide, its notes and suggestions, the reports, proposals, playbook, exams, the brain's checks, Sleep, Ai's
//! code, seminars, the crews' history and Ai's combos.
//!
//! Parity lane: `ai-words`.

use crate::ai::evidence::ledger;
use crate::ai::memory::ai_memory::{self, MemoryKind, safe_id};
use crate::kotlin;

/// `ExamLog.DIR`.
const EXAMS: &str = "exams";

/// `GuideBook.path(deckId)`.
fn guide_book(deck_id: &str) -> String {
    format!("guides/{}.book.json", safe_id(deck_id))
}

/// `BookNotes.path(deckId)`.
fn book_notes(deck_id: &str) -> String {
    format!("guides/{}.notes.json", safe_id(deck_id))
}

/// `BookSuggestions.path(deckId)`.
fn book_suggestions(deck_id: &str) -> String {
    format!("guides/{}.suggestions.json", safe_id(deck_id))
}

/// `ReportLog.path(deckId)`.
fn report_log(deck_id: &str) -> String {
    format!("reports/{}.json", safe_id(deck_id))
}

/// `ProposalPaths.of(deckId)`: a blank safe id is `deck`.
fn proposals(deck_id: &str) -> String {
    let id = safe_id(deck_id);
    format!("proposals/{}.json", if kotlin::is_blank(&id) { "deck" } else { &id })
}

/// `PlaybookPaths.of(deckId)`.
fn playbook(deck_id: &str) -> String {
    format!("playbooks/{}.json", safe_id(deck_id))
}

/// `ExamLog.path(deckId)`.
fn exam_log(deck_id: &str) -> String {
    format!("{EXAMS}/{}.json", safe_id(deck_id))
}

/// `BrainChecks.path(deckId)`.
fn brain_checks(deck_id: &str) -> String {
    format!("brain/{}.checks.json", safe_id(deck_id))
}

/// `ComboCodec.path(deckId)`: the id's letters, digits, dashes and underscores (a unit at a time, so half of a pair
/// is dropped), `deck` when that leaves nothing but blanks.
fn combos(deck_id: &str) -> String {
    let kept: Vec<u16> = deck_id
        .encode_utf16()
        .filter(|u| kotlin::is_letter_or_digit(*u) || *u == u16::from(b'-') || *u == u16::from(b'_'))
        .collect();
    let kept = super::text_of(&kept);
    format!("combos/{}.json", if kotlin::is_blank(&kept) { "deck" } else { &kept })
}

/// `DeckLearning.playbookWords(deckId)`: the playbook's words beside its data (`<deck>.md`).
#[must_use]
pub fn playbook_words(deck_id: &str) -> String {
    let data = playbook(deck_id);
    format!("{}.md", data.strip_suffix(".json").unwrap_or(&data))
}

/// `DeckLearning.paths(deckId, examFiles)`: every file under `<data>/ai/` that is the deck's alone, its unfinished exam
/// sittings found among `exam_files` (the names in the exams folder).
#[must_use]
pub fn paths(deck_id: &str, exam_files: &[String]) -> Vec<String> {
    let mut out = vec![
        ai_memory::path(MemoryKind::Deck, Some(deck_id)),
        ai_memory::path(MemoryKind::Guide, Some(deck_id)),
        guide_book(deck_id),
        book_notes(deck_id),
        book_suggestions(deck_id),
        report_log(deck_id),
        proposals(deck_id),
        ledger::path(deck_id),
        playbook(deck_id),
        playbook_words(deck_id),
        exam_log(deck_id),
        brain_checks(deck_id),
    ];
    out.extend(
        exam_files
            .iter()
            .map(|f| format!("{EXAMS}/{}", f.rsplit_once('/').map_or(f.as_str(), |(_, name)| name)))
            .filter(|p| sitting(deck_id, p)),
    );
    out
}

/// `DeckLearning.folders(deckId)`: the deck's folders under `<data>/ai/`, deleted whole with it: Sleep's, its code
/// library's and its seminars'.
#[must_use]
pub fn folders(deck_id: &str) -> Vec<String> {
    let seminar = if kotlin::is_blank(deck_id) { "no-deck" } else { deck_id };
    vec![
        format!("brain/{}", safe_id(deck_id)),
        format!("code/{}", safe_id(deck_id)),
        format!("seminars/{}", safe_id(seminar)),
    ]
}

/// `DeckLearning.sitting(deckId, path)`: whether `path` is one of the deck's unfinished exam sittings
/// (`exams/<deck>[.<course>][.control].sitting.json`).
#[must_use]
pub fn sitting(deck_id: &str, path: &str) -> bool {
    let prefix = format!("{EXAMS}/");
    let name = path.strip_prefix(&prefix).unwrap_or(path);
    if name.contains('/') || !name.ends_with(".sitting.json") {
        return false;
    }
    // Ids are made safe without dots, so "<deck>." is this deck's and never a longer id's.
    name.starts_with(&format!("{}.", safe_id(deck_id)))
}

/// `DeckLearning.carried(from, to)`: what a copy of a deck takes with it, `from` path to `to` path: its guide, reader's
/// guide, marks and suggestions, reports, proofs and playbook.
#[must_use]
pub fn carried(from: &str, to: &str) -> Vec<(String, String)> {
    let each: [fn(&str) -> String; 8] = [
        |d| ai_memory::path(MemoryKind::Guide, Some(d)),
        guide_book,
        book_notes,
        book_suggestions,
        report_log,
        ledger::path,
        playbook,
        playbook_words,
    ];
    each.iter().map(|f| (f(from), f(to))).collect()
}

/// `DeckLearning.FORGOTTEN`: the folders under `<data>/ai/` that Forget everything empties.
pub const FORGOTTEN: [&str; 17] = [
    "decks",
    "guides",
    "reports",
    "webs",
    "skills",
    "sessions",
    "images",
    "run",
    "cache",
    "playbooks",
    "evidence",
    EXAMS,
    "crews",
    "crewhistory",
    "proposals",
    "brain",
    "code",
];

/// `DeckLearning.outside(deckId)`: the deck's files outside `<data>/ai/` that Ai's learning reads: its combos.
#[must_use]
pub fn outside(deck_id: &str) -> Vec<String> {
    vec![format!("duel/{}", combos(deck_id))]
}
