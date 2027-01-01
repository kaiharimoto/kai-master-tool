//! A sign-in that the place does not take any more (B1872): said once where one looks, for it mends itself by nothing, and whoever goes on changing decks
//! on two devices meanwhile has two of each. Kotlin says it in Settings alone.

use neue_core::settings::settings_catalog::SettingsTopic;
use neue_core::sync::cloud_sign_in::DRIVE;

use super::WEB_DAV;
use crate::shell::{App, Note, PageId};

/// How long it has to have been refused, by more than one try: a server that is being put up again may refuse one.
const SURE_MS: i64 = 180_000;
/// The place whose refusal the person has put away, on this device alone: nothing more is said of it until a sync has ended well.
const PUT_AWAY: &str = "sync/refused.txt";

/// A sign-in refused, since a sync last ended well.
#[derive(Debug, Clone)]
pub(super) struct Refusal {
    since: i64,
    said: Option<String>,
}

/// The sign-in was refused once more, of `place`. Whether that is said now.
pub(super) fn tells(app: &mut App, refusal: &mut Option<Refusal>, place: &str, now: i64) -> bool {
    let held = refusal.get_or_insert(Refusal { since: now, said: None });
    // A clock set back begins anew.
    held.since = held.since.min(now);
    if held.said.is_some() || now - held.since < SURE_MS {
        return false;
    }
    let kept = app.folder.as_ref().and_then(|root| root.read(PUT_AWAY).ok());
    if kept.is_some_and(|kept| kept == place.as_bytes()) {
        return false;
    }
    let words = words(&app.settings().sync.service);
    held.said = Some(words.clone());
    let away = |place: String| {
        move |app: &mut App| {
            // Not written, it is said once more after the app is next opened.
            let Some(root) = &app.folder else { return };
            let _ = root.create_dir("sync").and_then(|()| root.write(PUT_AWAY, place.as_bytes()));
        }
    };
    let (dismissed, opened) = (away(place.to_string()), away(place.to_string()));
    let note = Note::new(words).lasting(i64::MAX / 4).staying().dismissed(dismissed);
    app.notes.beside(note.with("Sign in", move |app| {
        opened(app);
        app.go(PageId::Settings, Some(SettingsTopic::Sync.name().into()));
    }));
    true
}

fn words(service: &str) -> String {
    let why = if service == WEB_DAV {
        "the server does not take your password any more".to_string()
    } else {
        format!("{} does not let this device in any more", DRIVE.label)
    };
    format!("Sync has stopped: {why}. Your decks here are safe.")
}

/// Whether what was said of it stands still.
pub(super) fn stands(app: &App, refusal: Option<&Refusal>) -> bool {
    let said = refusal.and_then(|refusal| refusal.said.as_deref());
    said.is_some_and(|said| app.notes.said().is_some_and(|note| note.words().contains(said)))
}

/// It is refused no more, or its place is another: what was said of it goes, and after a sync that ended `well` the next one is said again.
pub(super) fn over(app: &mut App, refusal: &mut Option<Refusal>, well: bool) {
    if let Some(said) = refusal.take().and_then(|refusal| refusal.said) {
        app.notes.over(&said);
    }
    if let Some(root) = app.folder.as_ref().filter(|root| well && !root.is_none(PUT_AWAY)) {
        let _ = root.remove_file(PUT_AWAY);
    }
}
