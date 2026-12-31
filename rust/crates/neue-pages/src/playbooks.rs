//! A deck's playbook as the person adds to it (`ai/AiLearn.kt`'s `keep`, `refs` and `words`): `<data>/ai/playbooks/<deck>.json`,
//! with the same in words beside it. One this version cannot read is left as it is, and that is said.

use neue_core::ai::playbook::playbook::{self, Check, Confidence, Kind, Play, Playbook};
use neue_core::ai::playbook::playbook_edits::{self, Draft, Outcome};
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
    if root.is_none(&name) {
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
    if let Some(prove) = prove {
        proven_there(&mut out, deck, drafts, prove);
    }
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

/// Drafts that are the very lines entries hold already, under other titles: the proof goes to those that have none.
fn proven_there(out: &mut Outcome, deck: &str, drafts: &[Draft], prove: &dyn Fn(&Play) -> Check) {
    for draft in drafts {
        let own = playbook_edits::add(&Playbook::new(deck), std::slice::from_ref(draft), now(), true).book;
        let Some(there) = own.entries.first().and_then(|play| {
            let play = Play { id: String::new(), ..play.clone() };
            playbook_edits::same_line(&out.book, &play)
                .filter(|e| !e.checked() && !out.changed.contains(&e.id))
                .cloned()
        }) else {
            continue;
        };
        let updated_at = (there.updated_at + 1).max(now());
        let mut sources = there.sources.clone();
        let more = own.entries.iter().flat_map(|play| &play.sources).filter(|s| !there.sources.contains(s));
        sources.extend(more.cloned());
        let proven =
            Play { check: Some(prove(&there)), confidence: Confidence::Verified, updated_at, sources, ..there };
        out.book = out.book.with(&proven);
        out.said.insert(0, format!("The playbook has that line as {}: its proof is kept there.", proven.id));
        out.changed.push(proven.id);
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

#[cfg(test)]
mod tests {
    use super::*;
    use neue_core::ai::playbook::playbook::{Source, Step, line_print};

    /// A line the Mapper proved, taught where the playbook has it under another title: that entry is proven, and none is added.
    #[test]
    fn a_proof_goes_to_the_entry_that_has_the_line() {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let app = crate::sync::app_in(&root);
        let step = |card: &str| Step { card: card.into(), action: "Normal Summon".into(), result: String::new() };
        let draft = |title: &str, source: &str| Draft {
            kind: Some(Kind::Line),
            title: Some(title.into()),
            needs: Some(vec!["Paper Kite".into(), "Quiet Reed".into()]),
            steps: Some(vec![step("Paper Kite"), step("Quiet Reed")]),
            end_board: Some("Paper Kite on the field".into()),
            sources: Some(vec![Source { ref_: source.into(), note: String::new() }]),
            ..Draft::default()
        };
        keep(&app, "d", &[draft("The kite first", "ch. 1")], None);
        let prove = |play: &Play| Check {
            tool: "mapper".into(),
            at: 1,
            seed: None,
            note: String::new(),
            entry: line_print(play),
            deck: String::new(),
            library: String::new(),
            first: None,
            cards: Vec::new(),
        };
        let said = keep(&app, "d", &[draft("Mapped", "the Mapper, board 1")], Some(&prove));
        let book = book(&app, "d").expect("it reads");
        let [one] = book.entries.as_slice() else { panic!("{book:?}") };
        assert!(
            one.checked() && one.title == "The kite first" && said.starts_with("The playbook has that line as"),
            "{said}"
        );
        assert_eq!(one.sources.iter().map(|s| s.ref_.as_str()).collect::<Vec<_>>(), ["ch. 1", "the Mapper, board 1"]);
        // Proven already, it is left as it is, and it is said which entry has it.
        let said = keep(&app, "d", &[draft("Mapped again", "the Mapper, board 2")], Some(&prove));
        assert!(said.contains("is the very line") && self::book(&app, "d").expect("it reads") == book, "{said}");
    }
}
