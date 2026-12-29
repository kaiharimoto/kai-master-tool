//! A deck's playbook as the person adds to it (`ai/AiLearn.kt`'s `keep`, `refs` and `words`): `<data>/ai/playbooks/<deck>.json`,
//! with the same in words beside it. One this version cannot read is left as it is, and that is said.

use neue_core::ai::playbook::playbook::{self, Check, Kind, Play, Playbook};
use neue_core::ai::playbook::playbook_edits::{self, Draft};
use neue_core::ai::playbook::playbook_search;
use neue_core::kotlin;
use neue_profile::DataRoot;

use crate::library::now;
use crate::shell::App;
use crate::tools::learn::deck_name;

/// `AiLearn.UNREADABLE`, as the person reads it.
pub(crate) const UNREADABLE: &str =
    "The playbook file could not be read: it is left as it is, never written over. Tell the person.";

/// The folder Ai's files are in.
const FOLDER: &str = "ai";

fn file(deck: &str) -> String {
    format!("{FOLDER}/{}", playbook::path(deck))
}

/// `AiLearn.book(deck)`: an empty one where there is none yet; none where it cannot be read.
fn book(app: &App, deck: &str) -> Option<Playbook> {
    let Some(root) = &app.folder else { return playbook::read(None, deck) };
    book_in(root, deck)
}

/// [`book`] in the data folder `root`.
fn book_in(root: &DataRoot, deck: &str) -> Option<Playbook> {
    let name = file(deck);
    if !root.file_path(&name).is_ok_and(|path| path.exists()) {
        return playbook::read(None, deck);
    }
    let text = String::from_utf8(root.read(&name).ok()?).ok()?;
    playbook::read(Some(&text), deck)
}

/// `refs(deck)`: where what it holds was learned, by which a lesson already kept is known.
pub(crate) fn refs(app: &App, deck: &str) -> Vec<String> {
    let entries = book(app, deck).map(|book| book.entries).unwrap_or_default();
    entries.into_iter().flat_map(|e| e.sources).map(|s| s.ref_).collect()
}

/// What it holds of matchups.
pub(crate) fn matchups(app: &App, deck: &str) -> Vec<Play> {
    let entries = book(app, deck).map(|book| book.entries).unwrap_or_default();
    entries.into_iter().filter(|e| e.kind == Kind::Matchup).collect()
}

/// `words(book)`: the playbook to be read, a heading a kind.
fn words(book: &Playbook, name: &str) -> String {
    let mut out = format!("# Playbook \u{b7} {name}\n");
    for kind in [Kind::Line, Kind::Decision, Kind::Card, Kind::Matchup, Kind::Principle, Kind::Ruling] {
        let mut of = book.entries.iter().filter(|e| e.kind == kind).peekable();
        if of.peek().is_none() {
            continue;
        }
        let word = kind.word();
        out.push_str(&format!("\n## {}{}s\n", kotlin::uppercase(&word[..1]), &word[1..]));
        for entry in of {
            out.push_str(&format!("\n{}\n", playbook_search::render(entry, false)));
        }
    }
    out
}

/// `keep(deck, drafts, prove)`: put in the deck's playbook by the person's click, each checked as any entry is; the answer in
/// words. A line the engine made carries its proof, set on the entry as it was kept.
pub(crate) fn keep(app: &App, deck: &str, drafts: &[Draft], prove: Option<&dyn Fn(&Play) -> Check>) -> String {
    let Some(book) = book(app, deck) else { return UNREADABLE.to_string() };
    let mut out = playbook_edits::add(&book, drafts, now(), true);
    if out.changed.is_empty() {
        return out.message();
    }
    if let Some(prove) = prove {
        for id in &out.changed {
            if let Some(kept) = out.book.entry(id) {
                let proven = Play { check: Some(prove(kept)), ..kept.clone() };
                out.book = out.book.with(&proven);
            }
        }
    }
    match save(app, &out.book) {
        Ok(()) => out.message(),
        Err(why) => format!("The playbook could not be written: {why}"),
    }
}

/// `AiLearn.save(book)`: the playbook, and the same in words beside it, for the Library and for `recall`.
pub(crate) fn save(app: &App, book: &Playbook) -> Result<(), String> {
    let Some(root) = &app.folder else { return Ok(()) };
    save_in(root, book, &deck_name(app, &book.deck_id))
}

/// [`save_in`], where the playbook still reads as `was`; false where another hand wrote it since, and it is left as it is.
pub(crate) fn save_over(root: &DataRoot, was: &Playbook, book: &Playbook, name: &str) -> Result<bool, String> {
    if book_in(root, &book.deck_id).as_ref() != Some(was) {
        return Ok(false);
    }
    save_in(root, book, name).map(|()| true)
}

/// [`save`], for whoever has no window: into the data folder `root`, the deck called `name` in the words beside it.
///
/// # Errors
///
/// It could not be written.
pub fn save_in(root: &DataRoot, book: &Playbook, name: &str) -> Result<(), String> {
    let text = playbook::write(book).map_err(|why| why.what)?;
    let file = file(&book.deck_id);
    let folder = file.rsplit_once('/').map_or(FOLDER, |(folder, _)| folder);
    root.create_dir(folder).map_err(|why| why.to_string())?;
    root.write(&file, text.as_bytes()).map_err(|why| why.to_string())?;
    let beside = format!("{}.md", file.trim_end_matches(".json"));
    root.write(&beside, words(book, name).as_bytes()).map_err(|why| why.to_string())
}
