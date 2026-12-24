//! Ai's files as the tools read and write them (`ai/AiFiles.kt`): text in `<data>/ai/`, each written beside and moved into
//! place, and what goes with a deck that is deleted.

use std::cell::RefCell;
use std::collections::HashSet;

use neue_core::ai::deck_learning;
use neue_core::ai::exam::author_exam;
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

/// The files of Ai's whose last read failed (`AiFiles.unread`): there, and held by another program or refused by the disk. What
/// was read of one is nothing, and what is made of nothing is never written over it.
#[derive(Debug, Default)]
pub struct Unread {
    paths: RefCell<HashSet<String>>,
    /// The one no read reaches: a test's way to make one fail (`AiFiles.words`).
    held: RefCell<Option<String>>,
}

impl Unread {
    /// From here on every read of `path`, a file of Ai's folder, fails; of none, each reads again.
    pub fn hold(&self, path: Option<&str>) {
        *self.held.borrow_mut() = path.map(String::from);
    }

    /// Whether `path` is there and its last read failed (`isUnread`).
    pub fn is(&self, path: &str) -> bool {
        self.paths.borrow().contains(path)
    }
}

/// `files.read(path)`: none when it is not there, and when it could not be read. Where the two must be told apart, [`known`].
pub(crate) fn read(app: &App, path: &str) -> Option<String> {
    let held = app.unread.held.borrow().as_deref() == Some(path);
    let text = if held { None } else { said(app.folder.as_ref()?, &format!("{FOLDER}/{path}")) };
    let failed = text.is_none() && is_file(app, path);
    let mut unread = app.unread.paths.borrow_mut();
    if failed {
        unread.insert(path.to_string());
    } else {
        unread.remove(path);
    }
    text
}

/// `files.known(path)`: none only when it is not there; the refusal in words when it is there and could not be read.
pub(super) fn known(app: &App, path: &str) -> Result<Option<String>, String> {
    let text = read(app, path);
    if text.is_none() && app.unread.is(path) { Err(unread(path)) } else { Ok(text) }
}

/// `FileUnread`.
fn unread(path: &str) -> String {
    format!("ai/{path} could not be read just now, so nothing is written over it. Try again.")
}

fn is_file(app: &App, path: &str) -> bool {
    let at = app.folder.as_ref().and_then(|root| root.file_path(&format!("{FOLDER}/{path}")).ok());
    at.is_some_and(|at| at.is_file())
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

/// `files.write(path, text)`, made from what was read there: refused when that read failed, and nothing is written.
pub(crate) fn write(app: &App, path: &str, text: &str) -> Result<(), String> {
    if app.unread.is(path) && is_file(app, path) {
        return Err(unread(path));
    }
    overwrite(app, path, text)
}

/// `files.overwrite(path, text)`, whatever is there: for what is new and whole, never for what was made from the old words.
pub(super) fn overwrite(app: &App, path: &str, text: &str) -> Result<(), String> {
    app.unread.paths.borrow_mut().remove(path);
    let Some(root) = &app.folder else { return Err("there is no folder to keep it in".into()) };
    let path = format!("{FOLDER}/{path}");
    let dir = path.rsplit_once('/').map_or(FOLDER, |(dir, _)| dir);
    let written = root.create_dir(dir).and_then(|()| root.write(&path, text.as_bytes()));
    written.map_err(|why| why.to_string())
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
