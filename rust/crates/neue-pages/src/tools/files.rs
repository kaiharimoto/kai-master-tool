//! Ai's files as the tools read and write them (`ai/AiFiles.kt`): text in `<data>/ai/`, each written beside and moved into
//! place, and what goes with a deck that is deleted.

use neue_core::ai::deck_learning;
use neue_core::ai::exam::author_exam;
use neue_core::ai::memory::persona;
use neue_core::ai::playbook::playbook::{self, Playbook};
use neue_core::ai::report::session_report;
use neue_core::ai::seminar::seminar;
use neue_core::duel::effects::goldfish::goldfish_result;
use neue_core::duel::mapper::mapper_files;
use neue_profile::{DataRoot, halves};

use crate::shell::App;

/// Ai's folder.
pub(crate) const FOLDER: &str = "ai";

/// What a file of the app's own says, a byte that is no text's put as Java puts it; none when it is not there.
pub(super) fn said(root: &DataRoot, path: &str) -> Option<String> {
    Some(String::from_utf8_lossy(&root.read(path).ok()?).into_owned())
}

/// `files.read(path)`: what it says; none when it is not there, and when it could not be read, which [`known`] tells apart.
pub(crate) fn read(app: &App, path: &str) -> Option<String> {
    let text = said(app.folder.as_ref()?, &format!("{FOLDER}/{path}"));
    let mut unread = app.unread.borrow_mut();
    if text.is_none() && there(app, path) {
        unread.insert(path.to_string());
    } else {
        unread.remove(path);
    }
    text
}

/// `files.unreadable(path)`: whether it was there and could not be read when it was last asked for, which is just before this is.
pub(crate) fn is_unread(app: &App, path: &str) -> bool {
    app.unread.borrow().contains(path)
}

/// `files.readToChange(path)`: what it says, none only when it is not there; refused when it is there and could not be read.
///
/// Kotlin asks three times, forty milliseconds apart. A tool here is answered on the window's own thread, so it is asked once
/// and Ai is told to try again: the wait is Ai's, and the window never stands still for it.
pub(crate) fn known(app: &App, path: &str) -> Result<Option<String>, String> {
    let text = read(app, path);
    if text.is_none() && is_unread(app, path) { Err(unread(path)) } else { Ok(text) }
}

/// `files.readToChange(path, decode)`: the same as `parse` makes it, refused too when that makes nothing of it: damaged, or a
/// newer version's, it is not an empty one, and what is written from nothing would take its place.
pub(crate) fn known_as<T>(app: &App, path: &str, parse: impl Fn(Option<&str>) -> Option<T>) -> Result<T, String> {
    parse(known(app, path)?.as_deref()).ok_or_else(|| unknown(path))
}

/// `UnreadableFile(path, again = false)`, in words: for one that was read, and says nothing this version knows.
pub(crate) fn unknown(path: &str) -> String {
    format!(
        "{path} is there but this version of Neue cannot read what it says, so nothing was written and it is as it was. A newer version may have written it: update Neue. If it is damaged, put it back from a backup."
    )
}

/// `UnreadableFile`, in words.
pub(crate) fn unread(path: &str) -> String {
    format!(
        "{path} is there but could not be read just now, so nothing was written and it is as it was. Another program may be holding it: try again in a moment."
    )
}

/// `orSaid { … }`: a file that could not be read is said to the person, and what stood on it goes on without; anything else that
/// went wrong is the call's.
pub(super) fn or_say(app: &mut App, path: &str, did: Result<(), String>) -> Result<(), String> {
    match did {
        Err(why) if is_unread(app, path) => {
            app.note_lasting(why, 10_000);
            Ok(())
        }
        did => did,
    }
}

/// `playbookStored(deck)`: a deck's playbook as it is kept, an empty one when it has none; none when it could not be read.
pub(crate) fn playbook(app: &App, deck: &str) -> Option<Playbook> {
    let path = playbook::path(deck);
    let text = read(app, &path);
    if is_unread(app, &path) { None } else { playbook::read(text.as_deref(), deck) }
}

/// Whether a file of Ai's is there, read or not.
pub(super) fn there(app: &App, path: &str) -> bool {
    app.folder.as_ref().is_some_and(|root| !root.is_none(&format!("{FOLDER}/{path}")))
}

/// The files below a folder of Ai's, by their paths from it, in order.
pub(crate) fn names(app: &App, dir: &str) -> Vec<String> {
    let dir = format!("{FOLDER}/{dir}/");
    let Some(root) = &app.folder else { return Vec::new() };
    let all = root.files(dir.trim_end_matches('/')).unwrap_or_default();
    all.iter().filter_map(|path| path.strip_prefix(&dir).map(String::from)).collect()
}

/// A file outside Ai's folder, by its place in the app's own.
pub(super) fn beside(app: &App, path: &str) -> Option<String> {
    said(app.folder.as_ref()?, path)
}

/// `files.write(path, text)`: made from what was read there, so refused when that read failed.
pub(crate) fn write(app: &App, path: &str, text: &str) -> Result<(), String> {
    if is_unread(app, path) && there(app, path) {
        // Within reach again, the next try reads it first; this one is refused all the same.
        read(app, path);
        return Err(unread(path));
    }
    overwrite(app, path, text)
}

/// `files.write(path, text, whole = true)`: whatever is there; for what is new and whole, never for what was made from the old words.
pub(super) fn overwrite(app: &App, path: &str, text: &str) -> Result<(), String> {
    crate::lint::wrote(path);
    app.unread.borrow_mut().remove(path);
    let Some(root) = &app.folder else { return Err("there is no folder to keep it in".into()) };
    let path = format!("{FOLDER}/{path}");
    let dir = path.rsplit_once('/').map_or(FOLDER, |(dir, _)| dir);
    let written = root.create_dir(dir).and_then(|()| root.write(&path, text.as_bytes()));
    written.map_err(|why| why.to_string())
}

/// `files.soul(name)`: who Ai is, of what `kept` says; written first where nothing does. And whether it is to be written.
pub fn soul_of(kept: Option<String>, name: &str) -> (String, bool) {
    let Some(kept) = kept else { return (persona::default(name), true) };
    // 1.0.43 to 1.0.45 wrote the British "duelling".
    if !kept.contains("uelling") {
        return (kept, false);
    }
    (kept.replace("duelling", "dueling").replace("Duelling", "Dueling"), true)
}

/// `files.soul(name)`, as the app reads it.
pub(crate) fn soul(app: &App, name: &str) -> String {
    let (soul, writes) = soul_of(read(app, persona::FILE), name);
    if writes {
        let _ = write(app, persona::FILE, &soul);
    }
    soul
}

/// `files.delete(path)`; nothing where it is not there.
pub(crate) fn delete(app: &App, path: &str) {
    if let Some(root) = &app.folder {
        let _ = root.remove_file(&format!("{FOLDER}/{path}"));
    }
}

/// What every `.json` of a folder of Ai's says, in their names' order.
pub(super) fn all(app: &App, dir: &str) -> Vec<String> {
    crate::prep::files(app, &format!("{FOLDER}/{dir}")).into_iter().map(|(_, text)| text).collect()
}

/// `carryLearning(from, to)`: a deck copied takes what Ai learned of it, its guide, its reader's guide and its reports, where
/// the copy has none of its own; what names its deck is written for the copy.
pub(crate) fn carry_learning(app: &App, from: &str, to: &str) {
    if from == to {
        return;
    }
    for (was, is) in deck_learning::carried(from, to) {
        let Some(text) = read(app, &was) else { continue };
        if read(app, &is).is_some() {
            continue;
        }
        let text = if was == session_report::path(from) {
            let mut reports = session_report::read(Some(&text));
            for report in &mut reports {
                report.deck_id = to.to_string();
            }
            session_report::write(&reports).unwrap_or(text)
        } else if was == playbook::path(from) {
            let renamed = playbook::read(Some(&text), to).map(|book| Playbook { deck_id: to.to_string(), ..book });
            renamed.and_then(|book| playbook::write(&book).ok()).unwrap_or(text)
        } else {
            text
        };
        // One that cannot be written is learned again: the copy is a deck all the same.
        let _ = write(app, &is, &text);
    }
}

/// What is copied as it is for a copy of a deck (`carryMeasurements`): the goldfish's runs, the Mapper's library and the combos, never
/// over the copy's own. What a training of the Mapper's works in stays: it is large, and is made again by the next.
///
/// # Errors
///
/// The first file the folder would not take, in words: the rest are written all the same.
pub(crate) fn carry_files(root: &DataRoot, from: &str, to: &str) -> Result<(), String> {
    let fish = |deck: &str| format!("{EFFECTS}/{}", goldfish_result::path(deck));
    let boards = |deck: &str| format!("{EFFECTS}/{}/", mapper_files::deck(deck));
    let mut files = vec![(fish(from), fish(to))];
    files.extend(deck_learning::outside(from).into_iter().zip(deck_learning::outside(to)));
    let (ours, theirs) = (boards(from), boards(to));
    if from != to && root.files(theirs.trim_end_matches('/')).unwrap_or_default().is_empty() {
        let all = root.files(ours.trim_end_matches('/')).unwrap_or_default();
        let kept = all.into_iter().filter(|file| !file.starts_with(&format!("{ours}train/")));
        files.extend(kept.filter_map(|file| {
            let copy = format!("{theirs}{}", file.strip_prefix(&ours)?);
            Some((file, copy))
        }));
    }
    let mut all_kept = Ok(());
    for (file, copy) in files {
        let Ok(bytes) = root.read(&file) else { continue };
        if !root.is_none(&copy) {
            continue;
        }
        let folder = copy.rsplit_once('/').map_or("", |(folder, _)| folder);
        let kept = root.create_dir(folder).and_then(|()| root.write(&copy, &bytes));
        all_kept = all_kept.and(kept.map_err(|why| why.to_string()));
    }
    all_kept
}

/// `forgetDeckLearning`, with the goldfish's runs and the Mapper's library (`Effects.forgetDeck`, `Mappers.forgetDeck`):
/// everything the app keeps of a deck that is deleted, from [`deck_learning`]'s one list.
pub(crate) fn forget_deck(root: &DataRoot, deck: &str) {
    forget_of_deck(root, deck, |_| true);
}

/// [`forget_deck`] of those files alone that `go`: one of another device's deletion, whose sync takes the rest away itself.
pub(crate) fn forget_of_deck(root: &DataRoot, deck: &str, go: impl Fn(&str) -> bool) {
    let ours = |path: &String| format!("{FOLDER}/{path}");
    let exams = root.files(&format!("{FOLDER}/{}", author_exam::DIR)).unwrap_or_default();
    let mut gone: Vec<String> = deck_learning::paths(deck, &exams).iter().map(ours).collect();
    gone.extend(deck_learning::outside(deck));
    gone.push(format!("{EFFECTS}/{}", goldfish_result::path(deck)));
    let mut folders: Vec<String> = deck_learning::folders(deck).iter().map(ours).collect();
    folders.push(seminar::audio_dir(deck));
    folders.push(format!("{EFFECTS}/{}", mapper_files::deck(deck)));
    gone.extend(folders.iter().flat_map(|dir| root.files_and_halves(dir).unwrap_or_default()));
    for file in gone.into_iter().filter(|file| go(&halves::own(file))) {
        // One that is not there, or cannot be removed, is of a deck nobody can open; the rest still go.
        let _ = root.remove_file(&file);
    }
}

/// The effects' folder.
const EFFECTS: &str = "effects";

#[cfg(test)]
mod tests {
    use neue_core::deck::deck_groups_codec::StoredGroups;
    use neue_core::model::deck::Deck;
    use neue_profile::Scratch;

    use super::*;
    use crate::builder::BuilderState;
    use crate::faces::Faces;

    fn app() -> (Scratch, App) {
        let folder = DataRoot::scratch().expect("a folder");
        let state = BuilderState::new(Vec::new(), Deck::default(), "", StoredGroups::default(), "2026-12-15");
        let mut app = App::new(state, Faces::new());
        app.folder = Some(folder.root().clone());
        (folder, app)
    }

    /// Whoever forgets to ask whether a file was read is still refused: what they made of nothing is never put over it, not even
    /// once it can be read again, until they have.
    #[test]
    fn what_was_made_of_a_file_that_did_not_read_is_never_put_over_it() {
        let (folder, app) = app();
        write(&app, "MEMORY.md", "- the person's").expect("kept");
        let at = |name: &str| folder.root().file_path(name).expect("a place");
        std::fs::rename(at("ai/MEMORY.md"), at("ai/aside")).expect("aside");
        std::fs::create_dir(at("ai/MEMORY.md")).expect("held");
        assert_eq!(read(&app, "MEMORY.md"), None);
        std::fs::remove_dir(at("ai/MEMORY.md")).expect("let go");
        std::fs::rename(at("ai/aside"), at("ai/MEMORY.md")).expect("back");
        assert_eq!(write(&app, "MEMORY.md", "- made of nothing"), Err(unread("MEMORY.md")));
        assert_eq!(read(&app, "MEMORY.md").as_deref(), Some("- the person's"));
        write(&app, "MEMORY.md", "- the person's, and one more").expect("it was read since");
    }

    /// A copy takes what it has none of, and keeps its own; and a deck that is its own copy is left alone.
    #[test]
    fn what_a_deck_carries_to_its_copy_goes_over_nothing_of_the_copys() {
        let (_folder, app) = app();
        for (path, text) in
            [("guides/a.md", "- of a"), ("guides/a.book.json", "a's book"), ("guides/b.book.json", "b's own")]
        {
            write(&app, path, text).expect("kept");
        }
        carry_learning(&app, "a", "b");
        carry_learning(&app, "a", "a");
        let says = |path: &str| read(&app, path).unwrap_or_default();
        assert_eq!((says("guides/b.md"), says("guides/b.book.json")), ("- of a".into(), "b's own".into()));
        assert_eq!((says("guides/a.md"), says("guides/a.book.json")), ("- of a".into(), "a's book".into()));
    }

    /// By either way a deck is copied, its copy's guide says which of its words Ai wrote by itself, as the guide it was copied from does
    /// (B1678).
    #[test]
    fn a_copys_guide_says_which_of_its_words_are_ais_own() {
        use neue_core::ai::memory::ai_memory;
        use neue_core::ai::memory::memory_review::MemoryChange;
        use neue_core::ai::memory::remembered::{self, Marks};
        let (folder, app) = app();
        write(&app, "guides/a.md", "- the person's\n- Ai's own").expect("kept");
        let change = MemoryChange { path: "guides/a.md".into(), added: vec!["Ai's own".into()], removed: Vec::new() };
        let marks = Marks::default().with(remembered::of(&change, "a chat", 1));
        write(&app, &remembered::path("guides/a.md"), &remembered::write(&marks).expect("words")).expect("kept");
        carry_learning(&app, "a", "b");
        crate::reader::shelf::carry(folder.root(), "a", "c").expect("carried");
        for copy in ["b", "c"] {
            let guide = ai_memory::parse(&read(&app, &format!("guides/{copy}.md")).expect("a guide")).entries;
            let marks = read(&app, &remembered::path(&format!("guides/{copy}.md")));
            let marks = remembered::read(Some(&marks.expect("its marks"))).expect("they read").marks;
            let ai: Vec<_> = marks.iter().filter_map(|mark| mark.stands("guides/x.md", &guide)).collect();
            assert_eq!((ai.len(), ai[0].added.as_slice()), (1, ["Ai's own".to_string()].as_slice()), "{copy}");
        }
    }

    /// Nor what lies outside Ai's folder: a combo, the goldfish's runs and the boards the copy has made since are its own, and what
    /// it has not is carried. Of the Mapper's folder a copy with a library of its own takes nothing.
    #[test]
    fn a_copys_own_combos_runs_and_boards_are_never_written_over() {
        let (folder, _app) = app();
        let root = folder.root();
        let of = |deck: &str| {
            let board = |name: &str| format!("{EFFECTS}/{}/library/{name}.json", mapper_files::deck(deck));
            let combos = deck_learning::outside(deck).remove(0);
            [combos, format!("{EFFECTS}/{}", goldfish_result::path(deck)), board("one"), board("two")]
        };
        let put = |path: &str, text: &str| {
            root.create_dir(path.rsplit_once('/').expect("a folder").0).expect("made");
            root.write(path, text.as_bytes()).expect("written");
        };
        let says = |path: &str| root.read(path).ok().map(|bytes| String::from_utf8(bytes).expect("words"));
        let (from, to, bare) = (of("a"), of("b"), of("c"));
        for path in &from {
            put(path, "a's");
        }
        // One of each, but the second board.
        for path in &to[..3] {
            put(path, "b's own");
        }
        for copy in ["b", "c", "a"] {
            carry_files(root, "a", copy).expect("carried");
        }
        let own = Some("b's own".to_string());
        assert_eq!(to.each_ref().map(|path| says(path)), [own.clone(), own.clone(), own, None]);
        for path in from.iter().chain(&bare) {
            assert_eq!(says(path).as_deref(), Some("a's"), "{path}");
        }
    }

    /// Everything kept of a deck goes with it, wherever it stands, and nothing of another's.
    #[test]
    fn a_deck_deleted_takes_all_that_is_its_own_and_nothing_of_anothers() {
        let (folder, _app) = app();
        let root = folder.root();
        let of = |deck: &str| -> Vec<String> {
            let ours = deck_learning::paths(deck, &[]).into_iter().map(|path| format!("{FOLDER}/{path}"));
            let mut all: Vec<String> = ours.chain(deck_learning::outside(deck)).collect();
            all.push(format!("{EFFECTS}/{}", goldfish_result::path(deck)));
            all.extend(deck_learning::folders(deck).iter().map(|dir| format!("{FOLDER}/{dir}/deep/one.json")));
            all.push(format!("{}/one.wav", seminar::audio_dir(deck)));
            all.push(format!("{EFFECTS}/{}/library/one.json", mapper_files::deck(deck)));
            all
        };
        let (gone, stays) = (of("deck-1"), of("deck-10"));
        for path in gone.iter().chain(&stays) {
            root.create_dir(path.rsplit_once('/').expect("a folder").0).expect("made");
            root.write(path, b"kept").expect("written");
        }
        // Each lies half written too, as Kotlin was ended at it, and one of them has nothing else left of it (B1375).
        let half = |path: &String| {
            let place = root.file_path(path).expect("inside");
            let name = place.file_name().and_then(|name| name.to_str()).expect("a name");
            [format!(".{name}.tmp"), format!(".{name}.0a1b2c3d.ahead.tmp")].map(|half| place.with_file_name(half))
        };
        for path in gone.iter().chain(&stays).flat_map(half) {
            std::fs::write(path, b"words").expect("left");
        }
        std::fs::remove_file(root.file_path(&gone[0]).expect("inside")).expect("gone");
        forget_deck(root, "deck-1");
        let halves = |paths: &[String]| paths.iter().flat_map(half).filter(|half| half.exists()).count();
        assert_eq!((halves(&gone), halves(&stays)), (0, 2 * stays.len()));
        let there = |paths: &[String]| paths.iter().filter(|path| root.size(path).is_ok()).count();
        assert_eq!((there(&gone), there(&stays)), (0, stays.len()));
    }
}
