//! `core/ai/DeckLearning.kt`: what Ai learned about one deck, as files: one list, read by everything that deletes a deck,
//! copies its learning, shows it in the Library or forgets everything.
//!
//! The paths of the stores that are later slices are borrowed here, as the smallest piece of each: the reports, the crews'
//! history and Ai's combos.
//!
//! Parity lane: `ai-words`.

use crate::ai::better::skill_versions;
use crate::ai::brain::brain_checks;
use crate::ai::brain::sleep::sleep;
use crate::ai::code::code_package;
use crate::ai::evidence::ledger;
use crate::ai::exam::author_exam;
use crate::ai::goal::record;
use crate::ai::lint::rule;
use crate::ai::memory::ai_memory::{self, MemoryKind, safe_id};
use crate::ai::memory::{read_from, remembered};
use crate::ai::playbook::playbook;
use crate::ai::proposals::proposals;
use crate::ai::questions::tray;
use crate::ai::report::book::{book_notes, book_suggestions, guide_book};
use crate::ai::report::night::report as night;
use crate::ai::seminar::seminar;
use crate::ai::swarm::swarm_paths;
use crate::kotlin;

/// `ReportLog.path(deckId)`.
fn report_log(deck_id: &str) -> String {
    format!("reports/{}.json", safe_id(deck_id))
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
    let data = playbook::path(deck_id);
    format!("{}.md", data.strip_suffix(".json").unwrap_or(&data))
}

/// `DeckLearning.paths(deckId, examFiles)`: every file under `<data>/ai/` that is the deck's alone, its unfinished exam
/// sittings found among `exam_files` (the names in the exams folder).
#[must_use]
pub fn paths(deck_id: &str, exam_files: &[String]) -> Vec<String> {
    let mut out = vec![
        ai_memory::path(MemoryKind::Deck, Some(deck_id)),
        ai_memory::path(MemoryKind::Guide, Some(deck_id)),
        guide_book::path(deck_id),
        book_notes::path(deck_id),
        book_suggestions::path(deck_id),
        report_log(deck_id),
        proposals::path(deck_id),
        ledger::path(deck_id),
        playbook::path(deck_id),
        playbook_words(deck_id),
        author_exam::path(deck_id),
        brain_checks::path(deck_id),
        tray::path(deck_id),
        rule::path(deck_id),
        record::path(deck_id),
        swarm_paths::taught(deck_id),
        remembered::path(&ai_memory::path(MemoryKind::Deck, Some(deck_id))),
        remembered::path(&ai_memory::path(MemoryKind::Guide, Some(deck_id))),
        read_from::path(&ai_memory::path(MemoryKind::Deck, Some(deck_id))),
        read_from::path(&ai_memory::path(MemoryKind::Guide, Some(deck_id))),
        read_from::path(&guide_book::path(deck_id)),
        read_from::path(&playbook::path(deck_id)),
    ];
    out.extend(
        exam_files
            .iter()
            .map(|f| format!("{}/{}", author_exam::DIR, f.rsplit_once('/').map_or(f.as_str(), |(_, name)| name)))
            .filter(|p| sitting(deck_id, p)),
    );
    out
}

/// `DeckLearning.folders(deckId)`: the deck's folders under `<data>/ai/`, deleted whole with it: Sleep's, where its guide's
/// earlier chapters are too, its code
/// library's, its seminars' and its nights'.
#[must_use]
pub fn folders(deck_id: &str) -> Vec<String> {
    vec![sleep::dir(deck_id), code_package::dir(deck_id), seminar::dir(deck_id), night::dir(deck_id)]
}

/// `DeckLearning.sitting(deckId, path)`: whether `path` is one of the deck's unfinished exam sittings
/// (`exams/<deck>[.<course>][.control].sitting.json`).
#[must_use]
pub fn sitting(deck_id: &str, path: &str) -> bool {
    let prefix = format!("{}/", author_exam::DIR);
    let name = path.strip_prefix(&prefix).unwrap_or(path);
    if name.contains('/') || !name.ends_with(".sitting.json") {
        return false;
    }
    // Ids are made safe without dots, so "<deck>." is this deck's and never a longer id's.
    name.starts_with(&format!("{}.", safe_id(deck_id)))
}

/// `DeckLearning.carried(from, to)`: what a copy of a deck takes with it, `from` path to `to` path: its guide, reader's
/// guide, marks and suggestions, reports, proofs and playbook, the rules made of Ai's mistakes, and which of its guide's words are Ai's
/// own (B1678), and what had been read before they were written.
#[must_use]
pub fn carried(from: &str, to: &str) -> Vec<(String, String)> {
    let each: [fn(&str) -> String; 13] = [
        |d| ai_memory::path(MemoryKind::Guide, Some(d)),
        guide_book::path,
        book_notes::path,
        book_suggestions::path,
        report_log,
        ledger::path,
        playbook::path,
        playbook_words,
        rule::path,
        |d| remembered::path(&ai_memory::path(MemoryKind::Guide, Some(d))),
        |d| read_from::path(&ai_memory::path(MemoryKind::Guide, Some(d))),
        |d| read_from::path(&guide_book::path(d)),
        |d| read_from::path(&playbook::path(d)),
    ];
    each.iter().map(|f| (f(from), f(to))).collect()
}

/// `DeckLearning.FORGOTTEN`: the folders under `<data>/ai/` that Forget everything empties.
pub const FORGOTTEN: [&str; 24] = [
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
    author_exam::DIR,
    "crews",
    "crewhistory",
    proposals::FOLDER,
    brain_checks::FOLDER,
    code_package::FOLDER,
    tray::FOLDER,
    rule::FOLDER,
    record::FOLDER,
    night::FOLDER,
    skill_versions::FOLDER,
    remembered::FOLDER,
    read_from::FOLDER,
];

/// `DeckLearning.outside(deckId)`: the deck's files outside `<data>/ai/` that Ai's learning reads: its combos.
#[must_use]
pub fn outside(deck_id: &str) -> Vec<String> {
    vec![format!("duel/{}", combos(deck_id))]
}
