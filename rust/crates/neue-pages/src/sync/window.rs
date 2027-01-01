//! The half of a sync that is the window's (`NeueSyncLocal.kt`, what it does on `Dispatchers.Main`): the library, the settings,
//! the webs and Prep are held there and may change at any moment, so the sync's thread asks for them and hands back what came,
//! and the window answers on its next tick.

use neue_core::stored::documents;
use neue_core::stored::generated::{DeckWeb, PrepDoc};
use neue_core::sync::sha256;
use neue_core::sync::sync::{SyncError, decode, encode};
use neue_core::sync::synced_deck::{self, SyncedDeck};
use neue_core::sync::synced_prefs;
use neue_store::decks::StoredDeck;
use neue_store::{decks, prefs};

use super::memory;
use super::twice;
use crate::ai::{AiState, apart};
use crate::pages::duel::Duels;
use crate::prep::{self, Prep};
use crate::present::holder::Presentations;
use crate::shell::App;
use crate::webs::Webs;
use crate::world::Worlds;

/// `NeueSyncLocal.WEBS`.
pub(super) const WEBS: &str = "webs/";
/// `NeueSyncLocal.REPLAYS`.
const REPLAYS: &str = "duel/replays/";
/// What the World's editor writes in: its own folders, and that of the written effects.
const EDITED: [&str; 2] = ["world/", "effects/"];
/// `NeueSyncLocal.PREP`.
pub(super) const PREP: &str = "prefs/prep.json";
/// `SyncedPrefs.PATH` and `SyncedPrefs.FORMAT_PATH`.
pub(super) const SETTINGS: &str = synced_prefs::PATH;
pub(super) const FORMAT: &str = synced_prefs::FORMAT_PATH;

/// Said when what is here moved while its newer version was on its way: nothing is written over it, and the next sync takes
/// both (`docs/rust/BUGS.md`, B144, where Kotlin writes over it).
pub(super) const MOVED: &str = "Something changed here during the sync. Nothing was lost. Sync again to include it.";

/// What the window holds, as a sync begins.
#[derive(Clone)]
pub(super) struct Here {
    pub decks: Vec<StoredDeck>,
    pub settings: String,
    pub format: String,
    /// Each web, with when it last changed.
    pub webs: Vec<(String, String, i64)>,
    pub prep: String,
}

/// What came for the window to put in its place.
pub(super) enum Came {
    Deck(String, Option<Box<SyncedDeck>>),
    Web(String, Option<Box<DeckWeb>>),
    Settings(Vec<u8>),
    Format(Vec<u8>),
    Prep(Box<PrepDoc>),
}

/// A deck of another device's that is on its way: its id, what it is, and the hash the sync found there.
pub(super) struct DeckCame {
    pub id: String,
    pub deck: SyncedDeck,
    pub was: Option<String>,
}

/// How it was put.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Put {
    /// The hash of what is held there now; none where nothing is.
    pub held: Option<String>,
    /// The same whole, of what is no file.
    pub text: Option<String>,
    /// It was kept beside what is here and not in its place: the deck open here holds edits not saved yet.
    pub beside: bool,
}

fn fault(why: impl std::fmt::Display) -> SyncError {
    SyncError::Said(format!("The library on this device could not be read: {why}"))
}

fn unwritten(why: impl std::fmt::Display) -> SyncError {
    SyncError::Said(format!("What came could not be saved on this device: {why}"))
}

/// The bytes a deck is synced as.
pub(super) fn deck_text(d: &StoredDeck) -> Result<String, SyncError> {
    Ok(SyncedDeck::of(&d.entry.name, &d.entry.deck, &d.entry.notes, d.extended.as_ref()).text()?)
}

/// The document a row holds, only when all of it reads here: one that does not is not what the window goes by, and what the
/// window goes by would be sent for it.
fn whole(app: &App, key: &str, what: &str) -> Result<(), SyncError> {
    let Some(library) = &app.library else { return Err(fault("there is none")) };
    match prefs::get(library, key).map_err(fault)? {
        Some(text) if prefs::does_not_read(key, &text) => Err(SyncError::Said(format!(
            "{what} on this device cannot be read, so nothing is synced over the others'."
        ))),
        _ => Ok(()),
    }
}

/// Everything of the window's that travels, what was typed a moment ago included.
pub(super) fn here(app: &mut App) -> Result<Here, SyncError> {
    prep::keep(app);
    whole(app, documents::NEUE_UI, "The settings")?;
    whole(app, documents::WEBS, "The webs")?;
    whole(app, documents::PREP, "Prep")?;
    let Some(library) = &app.library else { return Err(fault("there is none")) };
    if let Some(decks::Unread { name, .. }) = decks::unread(library).map_err(fault)?.first() {
        return Err(SyncError::Said(format!(
            "The groups and siding of \u{201c}{name}\u{201d} on this device cannot be read, so nothing is synced over the others'."
        )));
    }
    let saved = decks::all(library).map_err(fault)?;
    let classic = prefs::classic_ui(library).map_err(fault)?;
    if !classic.readable {
        return Err(SyncError::said(
            "The format on this device cannot be read, so nothing is synced over the others'.",
        ));
    }
    let classic = classic.value;
    let format = format_text(app, classic)?;
    let settings = synced_prefs::extract(app.settings())?;
    let webs = app.with(|webs: &mut Webs, _| {
        let of = |web: &DeckWeb| Ok((web.id.clone(), encode(web)?, web.updated_at_epoch_ms));
        webs.library().webs.iter().map(of).collect::<Result<Vec<_>, SyncError>>()
    })?;
    let prep = app.with(|prep: &mut Prep, _| documents::prep_text(prep.doc()))?;
    Ok(Here { decks: saved, settings, format, webs, prep })
}

/// The builder's two choices that travel, as the window has them.
fn format_text(app: &App, mut classic: neue_core::stored::generated::UiPreferences) -> Result<String, SyncError> {
    classic.format = app.builder.format;
    classic.search_effects = app.builder.prefs.search_effects;
    Ok(synced_prefs::extract_format(&classic)?)
}

/// Whether what is here is still `was`, by its hash.
fn still(here: Option<&str>, was: Option<&str>) -> Result<(), SyncError> {
    if here.map(|text| sha256::hex(text.as_bytes())).as_deref() == was { Ok(()) } else { Err(SyncError::said(MOVED)) }
}

/// What came put in its place, over what the sync found there (`was`) and nothing newer.
pub(super) fn put(app: &mut App, came: Came, was: Option<&str>, now: i64) -> Result<Put, SyncError> {
    match came {
        Came::Deck(id, deck) => put_deck(app, &id, deck.as_deref(), was, now),
        Came::Web(id, web) => {
            let text =
                |app: &mut App| app.with(|webs: &mut Webs, _| webs.library().by_id(Some(&id)).map(encode).transpose());
            still(text(app)?.as_deref(), was)?;
            app.with(|webs: &mut Webs, app| match web {
                Some(web) => webs.adopt(app, *web),
                None => webs.forget(app, &id),
            });
            // In force here and not kept, it would be gone at the next start, and taken for deleted.
            let kept = app.library.as_deref().map(prefs::webs).transpose().map_err(fault)?;
            let same = kept.is_some_and(|kept| app.with(|webs: &mut Webs, _| kept.value == *webs.library()));
            if !same {
                return Err(unwritten("the webs"));
            }
            Ok(text(app)?.as_deref().map(held).unwrap_or_default())
        }
        Came::Settings(bytes) => {
            still(Some(&synced_prefs::extract(app.settings())?), was)?;
            let next = synced_prefs::taken(app.settings(), &bytes)?;
            // In force here and not kept, they would be gone at the next start, and the older sent over what came.
            let library = app.library.as_deref().ok_or_else(|| fault("there is none"))?;
            prefs::save_neue_ui(library, &next).map_err(unwritten)?;
            app.update_settings(|settings| *settings = next);
            Ok(held(&synced_prefs::extract(app.settings())?))
        }
        Came::Format(bytes) => {
            let Some(library) = &app.library else { return Err(fault("there is none")) };
            let mut classic = prefs::classic_ui(library).map_err(fault)?.value;
            let text = format_text(app, classic.clone())?;
            still(Some(&text), was)?;
            classic.format = app.builder.format;
            classic.search_effects = app.builder.prefs.search_effects;
            let next = synced_prefs::apply_format(&classic, &bytes)?;
            app.builder.format = next.format;
            app.builder.prefs.search_effects = next.search_effects;
            let kept = prefs::save_classic_choices(library, next.format, next.search_effects);
            kept.map_err(unwritten)?;
            app.follow_rules();
            Ok(held(&format_text(app, next)?))
        }
        Came::Prep(doc) => {
            let text = |app: &mut App| app.with(|prep: &mut Prep, _| documents::prep_text(prep.doc()));
            still(Some(&text(app)?), was)?;
            app.with(|prep: &mut Prep, app| prep.commit(app, *doc, false));
            let kept = app.library.as_deref().map(prefs::prep).transpose().map_err(fault)?;
            if kept.is_none_or(|kept| documents::prep_text(&kept.value) != text(app)) {
                return Err(unwritten("Prep"));
            }
            Ok(held(&text(app)?))
        }
    }
}

fn held(text: &str) -> Put {
    Put { held: Some(sha256::hex(text.as_bytes())), text: Some(text.to_string()), beside: false }
}

/// Decks that came put in the library in one step (`Window::put_decks`).
pub(super) fn put_decks(app: &mut App, came: &[DeckCame], now: i64) -> Vec<Option<Put>> {
    let none = || came.iter().map(|_| None).collect();
    let Some(library) = &app.library else { return none() };
    let mut arrived = Vec::new();
    let one = |came: &DeckCame| -> Result<Option<Put>, SyncError> {
        let DeckCame { id, deck, was } = came;
        let here = decks::by_id(library, id).map_err(fault)?;
        let called = here.as_ref().map(|here| here.entry.name.clone());
        let here = here.as_ref().map(deck_text).transpose()?;
        if app.builder.deck_id.as_ref() == Some(id) || still(here.as_deref(), was.as_deref()).is_err() {
            return Ok(None);
        }
        let saved = decks::save(library, id, &deck.name, &deck.deck(), deck.extended.as_ref(), &deck.notes, now);
        let saved = saved.map_err(unwritten)?;
        let put = held(&deck_text(&saved)?);
        arrived.push((saved, called));
        Ok(Some(put))
    };
    let (put, committed) = {
        let Ok(step) = library.unchecked_transaction() else { return none() };
        let put: Result<Vec<_>, _> = came.iter().map(one).collect();
        let committed = put.is_ok() && step.commit().is_ok();
        (put, committed)
    };
    let Ok(put) = put else { return none() };
    if !committed {
        return none();
    }
    for (saved, called) in &arrived {
        app.builder.came_elsewhere(saved);
        twice::came(app, &saved.entry.id, called.as_deref());
    }
    put
}

fn put_deck(app: &mut App, id: &str, deck: Option<&SyncedDeck>, was: Option<&str>, now: i64) -> Result<Put, SyncError> {
    // The deck open with edits not saved yet: what came is kept beside it, never under it, so the next save cannot quietly
    // write over another device's work.
    if app.builder.dirty && app.builder.deck_id.as_deref() == Some(id) {
        if let Some(deck) = deck {
            // Said as the sync ends (`twice.rs`).
            copy(app, deck, ("another device", id), now)?;
        }
        return Ok(Put { held: was.map(str::to_string), text: None, beside: true });
    }
    let Some(library) = &app.library else { return Err(fault("there is none")) };
    let here = decks::by_id(library, id).map_err(fault)?;
    still(here.as_ref().map(deck_text).transpose()?.as_deref(), was)?;
    let called = here.map(|here| here.entry.name);
    let Some(deck) = deck else {
        decks::delete(library, id).map_err(unwritten)?;
        // What runs for it ends here too, as the person's own press ends it (B342, B350).
        crate::ai::hands::loses_deck(app, id);
        crate::study::deck_gone(app, id);
        crate::ai::playbook_series::deck_gone(app, id);
        crate::tray::deck_gone(app, id);
        crate::goals::deck_gone(app, id);
        crate::ai::nights::deck_gone(app, id);
        crate::ai::swarm::deck_gone(app, id, None);
        crate::site::deleted_elsewhere(app, id);
        app.builder.gone_behind(id);
        // What of it lies on this device alone is nobody's now, and no sync takes it away (B1828). Open here, the deck may yet be kept.
        if let Some(root) = app.folder.as_ref().filter(|_| app.builder.deck_id.as_deref() != Some(id)) {
            crate::tools::forget_of_deck(root, id, |file| !super::items::goes(file));
        }
        // Open here, it stays: what the person sees is not taken from under them, and a change to it keeps it (B1038).
        // Said last: what is up on the site is said in Settings as well.
        if app.builder.deck_id.as_deref() == Some(id) {
            app.note(format!(
                "\u{201c}{}\u{201d} was deleted on another device. It is still open here: change it, and the \
                 deck is kept, though not its guide or its playbook.",
                app.builder.name
            ));
        }
        return Ok(Put::default());
    };
    let saved = decks::save(library, id, &deck.name, &deck.deck(), deck.extended.as_ref(), &deck.notes, now);
    let saved = saved.map_err(unwritten)?;
    let put = held(&deck_text(&saved)?);
    app.builder.came_elsewhere(&saved);
    twice::came(app, id, called.as_deref());
    // The one open here is on the builder from this moment (`B330`): an edit made before the sync has ended is of what came.
    if app.builder.deck_id.as_deref() == Some(id) {
        app.builder.load(saved);
    }
    Ok(put)
}

/// The name of a document right in `folder`, where `path` is one.
fn document<'a>(path: &'a str, folder: &str) -> Option<&'a str> {
    path.strip_prefix(folder)?.strip_suffix(".json").filter(|name| !name.contains('/'))
}

/// `standsOpen(path)`: whether `path` is of a kind that may stand open here: the screen holds what the file does, and writes all of
/// it back.
pub(super) fn stands_open(path: &str) -> bool {
    ["ai/sessions/", "present/", REPLAYS].iter().chain(&EDITED).any(|folder| path.starts_with(folder))
}

/// `openHere(path, bytes)`: what came for `path` put on screen where that is what is open there, so that the next change is made to it
/// and not written over it (B1380). False while the screen holds what its file does not: it waits.
pub(super) fn open_here(app: &mut App, path: &str, text: &str) -> bool {
    if let Some(file) = document(path, "ai/sessions/") {
        return app.held::<AiState>().is_none() || apart::came_elsewhere(app, file, text);
    }
    if let Some(id) = document(path, "present/") {
        let held = app.held::<Presentations>().is_some();
        return !held || app.with(|present: &mut Presentations, _| present.came_elsewhere(id, text));
    }
    if let Some(id) = document(path, REPLAYS) {
        return app.held::<Duels>().is_none() || app.with(|duels: &mut Duels, _| duels.replay_came(id, text));
    }
    let edited = EDITED.iter().any(|folder| path.starts_with(folder)) && app.held::<Worlds>().is_some();
    !edited || app.with(|worlds: &mut Worlds, _| worlds.came_elsewhere(path, text))
}

/// `keepCopy`: a deck kept beside another, "Labrynth (from Kai's phone)". Its id is made of what is in it: where two devices
/// settle the same two versions, each keeps the same copy and there is one of it. The id, and the deck as it is synced; none where it was there.
pub(super) fn copy(
    app: &mut App,
    deck: &SyncedDeck,
    (from, of): (&str, &str),
    now: i64,
) -> Result<Option<(String, String)>, SyncError> {
    let Some(library) = &app.library else { return Err(fault("there is none")) };
    let name = format!("{} (from {from})", deck.name);
    let text = SyncedDeck { name: name.clone(), ..deck.clone() }.text()?;
    let mut id = format!("{}{}", twice::COPY, &sha256::hex(text.as_bytes())[..32]);
    if let Some(there) = decks::by_id(library, &id).map_err(fault)? {
        if deck_text(&there)? == text {
            return Ok(None);
        }
        // The person has gone on with that one since.
        id = crate::library::new_id();
    }
    decks::save(library, &id, &name, &deck.deck(), deck.extended.as_ref(), &deck.notes, now).map_err(unwritten)?;
    // As the library has it now, which is what the next sync will find.
    let kept = decks::by_id(library, &id).map_err(fault)?;
    twice::made(app, &id, of);
    kept.map(|kept| Ok((id, deck_text(&kept)?))).transpose()
}

/// The library's mark ([`memory`]), as a sync begins.
pub(super) fn mark(app: &App) -> Result<String, SyncError> {
    app.library.as_deref().ok_or_else(|| "there is none".to_string()).and_then(memory::mark).map_err(fault)
}

/// The library marked anew once what was agreed is written down. Whether it is still the one the sync began with.
pub(super) fn mark_again(app: &App, was: &str, next: &str) -> Result<bool, SyncError> {
    let library = app.library.as_deref().ok_or_else(|| "there is none".to_string());
    library.and_then(|library| memory::mark_again(library, was, next)).map_err(fault)
}

/// A web as it is synced; none for what does not read as one.
pub(super) fn web_of(bytes: &[u8]) -> Option<DeckWeb> {
    decode::<DeckWeb>(&neue_core::kotlin::decode_to_string(bytes)).ok()
}

/// What this app writes of the document `bytes` alone, where the item is one whose fields it knows and it reads here.
pub(super) fn made_alone(path: &str, bytes: &[u8]) -> Result<Option<neue_core::json::Object>, SyncError> {
    let text = match path {
        SETTINGS => synced_prefs::applied(&documents::neue_ui(None).value, bytes)?
            .map(|p| synced_prefs::extract(&p))
            .transpose()?,
        PREP => prep_of(bytes).map(|doc| documents::prep_text(&doc)).transpose()?,
        _ if path.starts_with(WEBS) => web_of(bytes).as_ref().map(encode).transpose()?,
        _ => None,
    };
    Ok(text.and_then(|text| neue_core::json::parse_strict(&text).ok()).and_then(|e| e.as_object().cloned()))
}

/// Whether settings read here, whatever this device's own are.
pub(super) fn settings_read(bytes: &[u8]) -> Result<bool, SyncError> {
    Ok(synced_prefs::applied(&documents::neue_ui(None).value, bytes)?.is_some())
}

/// Whether a format reads here.
pub(super) fn format_reads(bytes: &[u8]) -> Result<bool, SyncError> {
    Ok(synced_prefs::applied_format(&documents::classic_ui(None).value, bytes)?.is_some())
}

/// A Prep as it is synced; none for what does not read as one, which Kotlin takes for an empty one.
pub(super) fn prep_of(bytes: &[u8]) -> Option<PrepDoc> {
    let read = documents::prep(Some(&neue_core::kotlin::decode_to_string(bytes)));
    read.readable.then_some(read.value)
}

/// A deck as it is synced.
pub(super) fn deck_of(bytes: &[u8]) -> Option<SyncedDeck> {
    synced_deck::read(bytes)
}
