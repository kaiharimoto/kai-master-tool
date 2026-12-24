//! What the window's builder is drawn from: a made-up scene the studio also draws (`--scene <folder>`, the folder
//! `fixtures/ui/builder/` holds), or else the preview's own card pool and the deck it saved last, from its own folder
//! (`docs/rust/R3.md`, "The card pool"), where its edits are saved as Kotlin's Auto save saves them. A scene is never
//! written. A scene's faces are its own pictures; the preview's own pool's are asked for as they are drawn, by whatever
//! the window hands the host ([`crate::Pictures`]).

use neue_core::edition::NAME;
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use neue_core::deck::deck_groups_codec::{self, StoredGroups};
use neue_core::library::deck_library::starting_deck;
use neue_core::model::deck::Deck;
use neue_pages::banlists;
use neue_pages::builder::{BuilderState, Preferences};
use neue_pages::faces::Faces;
use neue_pages::library::{self, UNTITLED};
use neue_pages::scene;
use neue_pages::shell::{App, Note};
use neue_pages::webs;
use neue_profile::DataRoot;

/// How long a window that keeps nothing says so.
const UNKEPT: i64 = 10 * 60 * 1000;

/// Where the builder's cards come from.
pub enum Source {
    /// A scene's folder: its pool, its deck and its pictures.
    Scene(String),
    /// The preview's own folder.
    Own,
}

/// The app as it opens: the builder, its cards' pictures, the settings and the preview's own library where edits are saved
/// ([`App::library`]; a scene has none and is never written), and what to say about how it opened, when there is something.
pub struct Loaded {
    /// The app, on the builder and the pictures it has from the start.
    pub app: App,
    /// Why it starts empty, when the preview's own folder could not be used.
    pub said: Option<String>,
    /// Why nothing done in it is kept, when nothing is: the app itself does not open so, for an empty one would look like every
    /// deck lost.
    pub unkept: Option<String>,
}

/// The builder from `source`, or why a scene could not be read. The preview's own folder that cannot be used leaves an
/// empty builder that is not saved, and says why.
pub fn load(source: &Source) -> Result<Loaded, String> {
    match source {
        Source::Scene(folder) => from_scene(Path::new(folder)).map(|app| Loaded { app, said: None, unkept: None }),
        Source::Own => {
            let root = DataRoot::open().map_err(|why| format!("the data folder cannot be used: {why}"));
            Ok(own(root.as_ref()))
        }
    }
}

/// The builder from the preview's own folder `root`, opened by the window (Android hands its own internal folder, which
/// `neue_profile` checks): its pool, its settings and the deck it saved last; or an empty builder that is not saved, and
/// why, when the folder or its database cannot be used.
pub fn own(root: Result<&DataRoot, &String>) -> Loaded {
    let opened = root.map_err(String::clone).and_then(|root| {
        from_root(root)
            .map(|app| (app, None))
            .or_else(|why| afresh(root, from_root).unwrap_or(Err(why)).map(|(app, said)| (app, Some(said))))
    });
    match opened {
        Ok((app, said)) => Loaded { app, said, unkept: None },
        Err(why) => {
            let state = BuilderState::new(Vec::new(), Deck::default(), UNTITLED, StoredGroups::default(), &today());
            let mut app = App::new(state, Faces::new());
            // Nothing done in this window is kept, which nobody would know by looking at it.
            app.notes.say(Note::new(format!("Nothing you do here will be kept: {why}")).lasting(UNKEPT));
            Loaded { app, said: Some(format!("{NAME}: the builder starts empty: {why}")), unkept: Some(why) }
        }
    }
}

/// A new library in the place of one that is damaged, which is set aside and never deleted (B519), so that a backup can be put
/// back; and what was said of it. None where the library is not damaged, or will not be moved. Moved and with no new one to be
/// had, why, and where the damaged one went. `open` reads the library in the folder.
fn afresh(root: &DataRoot, open: impl Fn(&DataRoot) -> Result<App, String>) -> Option<Result<(App, String), String>> {
    if !neue_store::damaged(root) {
        return None;
    }
    let kept = neue_store::set_aside(root, &today()).ok()?;
    let mut app = match open(root) {
        Ok(app) => app,
        Err(why) => {
            return Some(Err(format!(
                "your library was damaged and is kept as {kept}, and a new one did not open: {why}"
            )));
        }
    };
    let said = format!(
        "Your library could not be read, so the app has started an empty one. The damaged file was kept as {kept}. To get your \
         work back, open Settings, then Backups, and restore the newest one that has decks in it."
    );
    app.notes.say(Note::new(said.clone()).lasting(UNKEPT));
    Some(Ok((app, format!("{NAME}: {said}"))))
}

/// The scene in `folder`, read as the studio's `--scene` reads it.
fn from_scene(folder: &Path) -> Result<App, String> {
    let read = |name: &str| fs::read_to_string(folder.join(name)).map_err(|e| format!("{name}: {e}"));
    scene::builder(&read("pool.json")?, &read("deck.ydkx")?, "deck.ydkx", &today(), |passcode| {
        fs::read(folder.join(format!("art/{passcode}.png"))).ok()
    })
}

/// The preview's own pool, its settings and the deck it saved last (`StartingDeck`'s fallback), or an empty deck.
fn from_own() -> Result<App, String> {
    from_root(&DataRoot::open().map_err(|why| format!("the data folder cannot be used: {why}"))?)
}

/// The pool, settings and last deck kept in `root`.
fn from_root(root: &DataRoot) -> Result<App, String> {
    let connection = neue_store::open(root).map_err(|why| format!("the database cannot be used: {why}"))?;
    let cards = neue_store::cards::all(&connection).map_err(|why| why.to_string())?;
    let decks = neue_store::decks::all(&connection).map_err(|why| why.to_string())?;
    let stored = neue_store::prefs::neue_ui(&connection).map_err(|why| why.to_string())?.value;
    let classic = neue_store::prefs::classic_ui(&connection).map_err(|why| why.to_string())?.value;
    // The library's default, else the one saved last (`StartingDeck`).
    let entries: Vec<_> = decks.iter().map(|stored| stored.entry.clone()).collect();
    let first = starting_deck(&entries, stored.default_deck_id.as_deref());
    let (deck, name, extended, id) = match decks.into_iter().find(|stored| Some(stored.entry.id.as_str()) == first) {
        Some(stored) => (stored.entry.deck, stored.entry.name, stored.extended, Some(stored.entry.id)),
        None => (Deck::default(), UNTITLED.to_string(), None, None),
    };
    let groups = deck_groups_codec::read(extended.as_ref());
    let mut state = BuilderState::new(cards, deck, &name, groups, &today());
    state.groups_on = state.groups.lens == neue_core::deck::deck_lens::Lens::Roles;
    state.deck_id = id;
    state.extended = extended;
    state.prefs = Preferences::of(&stored, classic.search_effects);
    // The format played is the classic row's (`UiPreferences`), as the Kotlin app still reads it.
    state.format = classic.format;
    // Where cards were printed, a second opinion on the pool, laid over it as it is loaded.
    if let Some(cards) = banlists::with_regions(root, &state.cards) {
        state.renew_pool(cards);
    }
    let mut app = App::new(state, Faces::new()).with_settings(stored);
    app.library = Some(connection);
    app.folder = Some(root.clone());
    library::set_aside(&mut app);
    webs::start(&mut app);
    library::sweep_versions(&app);
    Ok(app)
}

/// Today by the system's clock, `yyyy-MM-dd`, in UTC: what the deck's legality is read on.
fn today() -> String {
    let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs());
    let (year, month, day) = library::civil(i64::try_from(seconds / 86_400).unwrap_or(0));
    format!("{year:04}-{month:02}-{day:02}")
}

/// The preview's own pool again, after the pool's thread has brought it up to date.
pub fn reload_pool(state: &mut BuilderState) -> Result<(), String> {
    let fresh = from_own()?;
    state.renew_pool(fresh.builder.cards);
    Ok(())
}

/// The pool kept in `root` again, after the pool's thread has brought it up to date: a window that opened its own folder
/// (Android hands its own internal one).
pub fn reload_pool_in(state: &mut BuilderState, root: &DataRoot) -> Result<(), String> {
    let fresh = from_root(root)?;
    state.renew_pool(fresh.builder.cards);
    Ok(())
}

#[cfg(test)]
mod save_tests {
    use neue_core::deck::deck_groups_codec::StoredGroups;
    use neue_core::model::card::CardId;
    use neue_core::model::deck::Deck;
    use neue_pages::builder::BuilderState;
    use neue_pages::library::{UNTITLED, save};
    use neue_profile::DataRoot;

    #[test]
    fn a_saved_deck_is_the_one_the_library_opens_next() {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let library = neue_store::open(&root).expect("the database");
        let deck = Deck { main: vec![CardId(1), CardId(2)], extra: Vec::new(), side: Vec::new() };
        let mut state = BuilderState::new(Vec::new(), deck, "", StoredGroups::default(), "2026-12-15");
        state.dirty = true;
        save(&library, &mut state).expect("saved");
        let id = state.deck_id.clone().expect("an id on its first save");
        assert!(!state.dirty);
        // Saved again under the same id, the edit in place of what was there.
        state.deck.main.push(CardId(3));
        save(&library, &mut state).expect("saved again");
        let decks = neue_store::decks::all(&library).expect("the library");
        assert_eq!(decks.len(), 1);
        let saved = &decks[0].entry;
        assert_eq!((saved.id.as_str(), saved.name.as_str()), (id.as_str(), UNTITLED));
        assert_eq!(saved.deck.main, [CardId(1), CardId(2), CardId(3)]);
        // A plain deck gains no payload.
        assert!(decks[0].extended.is_none());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The library's default opens, though another was saved after it; without one, or once it is gone, the one saved last.
    #[test]
    fn it_opens_on_the_librarys_default_deck() {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let opens = |default: Option<&str>| {
            let library = neue_store::open(&root).expect("a library");
            for (id, at) in [("kites", 5), ("lanterns", 9)] {
                neue_store::decks::save(&library, id, id, &Deck::default(), None, "", at).expect("saved");
            }
            let settings = default.map_or("{}".to_string(), |id| format!("{{\"defaultDeckId\":\"{id}\"}}"));
            neue_store::prefs::upsert(&library, "neue.ui", &settings).expect("kept");
            drop(library);
            own(Ok(&root)).app.builder.deck_id
        };
        assert_eq!(opens(Some("kites")).as_deref(), Some("kites"));
        assert_eq!(opens(None).as_deref(), Some("lanterns"));
        assert_eq!(opens(Some("gone")).as_deref(), Some("lanterns"));
    }

    #[test]
    fn a_damaged_library_with_no_new_one_to_be_had_is_still_said_where_it_went() {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let refuse = |_: &DataRoot| Err("the disk is full".to_string());
        assert!(afresh(&root, refuse).is_none(), "nothing is damaged");
        root.write(neue_store::FILE, &[0xA5; 8192]).expect("not a database");
        let said = afresh(&root, refuse).expect("moved").err().expect("no new one");
        assert!(said.contains("neue-rs-store.db.damaged-") && said.contains("the disk is full"), "{said}");
        let kept =
            said.split_whitespace().find(|word| word.contains(".damaged-")).expect("its name").trim_end_matches(',');
        assert_eq!(root.read(kept).expect("there").len(), 8192);
    }
}
