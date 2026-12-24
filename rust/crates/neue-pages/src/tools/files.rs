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
use neue_profile::DataRoot;

use crate::shell::App;

/// Ai's folder.
const FOLDER: &str = "ai";

/// What a file of the app's own says, a byte that is no text's put as Java puts it; none when it is not there.
fn said(root: &DataRoot, path: &str) -> Option<String> {
    Some(String::from_utf8_lossy(&root.read(path).ok()?).into_owned())
}

/// `files.read(path)`.
pub(crate) fn read(app: &App, path: &str) -> Option<String> {
    said(app.folder.as_ref()?, &format!("{FOLDER}/{path}"))
}

/// `files.known(path)`: its words, none only when it is not there.
///
/// # Errors
///
/// It is there and could not be read: what would be made of it is not known, and nothing is written over it.
pub(crate) fn known(app: &App, path: &str) -> Result<Option<String>, String> {
    match read(app, path) {
        None if there(app, path) => Err(unread(path)),
        text => Ok(text),
    }
}

/// `FileUnread`, of a path in Ai's folder.
pub(crate) fn unread(path: &str) -> String {
    format!("ai/{path} could not be read just now, so nothing is written over it. Try again.")
}

/// Whether a file of Ai's is there, read or not.
pub(super) fn there(app: &App, path: &str) -> bool {
    app.folder.as_ref().is_some_and(|root| root.size(&format!("{FOLDER}/{path}")).is_ok())
}

/// The files below a folder of Ai's, by their paths from it, in order.
pub(super) fn names(app: &App, dir: &str) -> Vec<String> {
    let dir = format!("{FOLDER}/{dir}/");
    let Some(root) = &app.folder else { return Vec::new() };
    let all = root.files(dir.trim_end_matches('/')).unwrap_or_default();
    all.iter().filter_map(|path| path.strip_prefix(&dir).map(String::from)).collect()
}

/// A file outside Ai's folder, by its place in the app's own.
pub(super) fn beside(app: &App, path: &str) -> Option<String> {
    said(app.folder.as_ref()?, path)
}

/// `files.write(path, text)`: never over a file that is there and cannot be read.
pub(crate) fn write(app: &App, path: &str, text: &str) -> Result<(), String> {
    known(app, path)?;
    let Some(root) = &app.folder else { return Err("there is no folder to keep it in".into()) };
    let path = format!("{FOLDER}/{path}");
    let dir = path.rsplit_once('/').map_or(FOLDER, |(dir, _)| dir);
    let written = root.create_dir(dir).and_then(|()| root.write(&path, text.as_bytes()));
    written.map_err(|why| why.to_string())
}

/// `files.soul(name)`: who Ai is, of what `kept` says; written first where nothing does. And whether it is to be written.
pub(crate) fn soul_of(kept: Option<String>, name: &str) -> (String, bool) {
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
pub fn carry_learning(app: &App, from: &str, to: &str) {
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

/// `forgetDeckLearning`, with the goldfish's runs and the Mapper's library (`Effects.forgetDeck`, `Mappers.forgetDeck`):
/// everything the app keeps of a deck that is deleted, from [`deck_learning`]'s one list.
pub(crate) fn forget_deck(root: &DataRoot, deck: &str) {
    let ours = |path: &String| format!("{FOLDER}/{path}");
    let exams = root.files(&format!("{FOLDER}/{}", author_exam::DIR)).unwrap_or_default();
    let mut gone: Vec<String> = deck_learning::paths(deck, &exams).iter().map(ours).collect();
    gone.extend(deck_learning::outside(deck));
    gone.push(format!("{EFFECTS}/{}", goldfish_result::path(deck)));
    let mut folders: Vec<String> = deck_learning::folders(deck).iter().map(ours).collect();
    folders.push(seminar::audio_dir(deck));
    folders.push(format!("{EFFECTS}/{}", mapper_files::deck(deck)));
    gone.extend(folders.iter().flat_map(|dir| root.files(dir).unwrap_or_default()));
    for file in gone {
        // One that is not there, or cannot be removed, is of a deck nobody can open; the rest still go.
        let _ = root.remove_file(&file);
    }
}

/// The effects' folder.
const EFFECTS: &str = "effects";
