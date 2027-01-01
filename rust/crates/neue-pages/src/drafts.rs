//! What is half written in a dialog while the app is not there (B1674, `neue_core::ai::drafts`): a phone ends an app out of sight with no
//! word. Each dialog hands over what it holds unsaved as the app leaves the screen ([`put`]), and asks for it as it is opened again on the same
//! thing ([`take`]). Nothing opens by itself, and a draft is over once its words are saved or let go of.
//!
//! No field whose letters are hidden hands anything over: a password or a key is kept by what keeps keys, and nowhere else
//! (`tests/drafts.rs`).

use std::collections::BTreeSet;

use neue_core::ai::drafts::{self, DRAFTS_PATH, Draft, Drafts};
use neue_profile::DataRoot;
use neue_store::decks;

use crate::shell::App;

/// What waits for its dialog, and what those that are open hold.
#[derive(Debug, Default)]
pub struct Waiting {
    /// Read from the file the first time it is asked for.
    read: bool,
    waits: Drafts,
    open: Drafts,
    /// What the file holds; none where it is there and does not read, which is never written over.
    on_disk: Option<Drafts>,
    /// The decks and the talks deleted since the app opened: a dialog of one may still stand open.
    gone: BTreeSet<String>,
}

fn path() -> String {
    format!("ai/{DRAFTS_PATH}")
}

impl Waiting {
    fn reads(&mut self, root: Option<&DataRoot>) {
        let Some(root) = root.filter(|_| !self.read) else { return };
        let Ok(bytes) = root.read(&path()) else {
            // One that is there and could not be read just now is asked for again the next time.
            if root.is_none(&path()) {
                (self.read, self.on_disk) = (true, Some(Drafts::default()));
            }
            return;
        };
        self.read = true;
        self.on_disk = String::from_utf8(bytes).ok().as_deref().and_then(drafts::read);
        self.waits = self.on_disk.clone().unwrap_or_default();
    }

    /// The file made what there is.
    fn write(&mut self, root: &DataRoot) -> Result<(), String> {
        let mut all = self.waits.clone();
        all.drafts.extend(self.open.drafts.iter().map(|(key, draft)| (key.clone(), draft.clone())));
        match &self.on_disk {
            Some(had) if *had == all => return Ok(()),
            None if all.drafts.is_empty() => return Ok(()),
            None => return Err(format!("{} does not read, and is not written over", path())),
            Some(_) => {}
        }
        let kept = if all.drafts.is_empty() {
            root.remove_file(&path())
        } else {
            let text = drafts::write(&all).map_err(|why| why.to_string())?;
            root.create_dir("ai/run").and_then(|()| root.write_private(&path(), text.as_bytes()))
        };
        kept.map_err(|why| why.to_string())?;
        self.on_disk = Some(all);
        Ok(())
    }
}

/// What was half written in what is opened on `key`, which is its dialog's from now on.
pub(crate) fn take(app: &App, key: &str) -> Option<Draft> {
    let mut of = app.drafts.borrow_mut();
    of.reads(app.folder.as_ref());
    of.waits.drafts.remove(key)
}

/// What a dialog opened on `key` holds unsaved, as the app goes out of sight; one with no words holds nothing, whatever was said of it before.
pub(crate) fn put(app: &App, key: &str, draft: Draft) {
    let all = &mut *app.drafts.borrow_mut();
    // A deck deleted under its guide is not kept for, unless it was put back.
    let there =
        |id: &str| app.library.as_deref().is_some_and(|library| decks::by_id(library, id).is_ok_and(|d| d.is_some()));
    if draft.words.is_empty() || (all.gone.contains(&draft.of) && !there(&draft.of)) {
        all.open.drafts.remove(key);
    } else {
        all.open.drafts.insert(key.to_string(), draft);
    }
}

/// Before the dialogs are asked.
pub(crate) fn begin(app: &App) {
    let mut of = app.drafts.borrow_mut();
    of.reads(app.folder.as_ref());
    of.open = Drafts::default();
}

/// What the dialogs handed over, and what still waits, in the file.
pub(crate) fn keep(app: &mut App) {
    let Some(root) = app.folder.clone() else { return };
    let kept = app.drafts.borrow_mut().write(&root);
    if let Err(why) = kept {
        app.note(format!("What you were writing could not be kept: {why}"));
    }
}

/// The deck or the talk `of` is deleted, and what was half written of it.
pub(crate) fn forget(app: &App, of: &str) {
    let Some(root) = &app.folder else { return };
    let mut all = app.drafts.borrow_mut();
    all.reads(Some(root));
    all.gone.insert(of.to_string());
    all.waits.drafts.retain(|_, draft| draft.of != of);
    all.open.drafts.retain(|_, draft| draft.of != of);
    // One the disk refuses is tried again the next time anything is kept.
    let _ = all.write(root);
}

/// Everything is forgotten: the file with the rest of Ai's folder.
pub(crate) fn forget_all(app: &App) {
    *app.drafts.borrow_mut() = Waiting { read: true, on_disk: Some(Drafts::default()), ..Waiting::default() };
}
