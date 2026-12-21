//! What the window's builder is drawn from: a made-up scene the studio also draws (`--scene <folder>`, the folder
//! `fixtures/ui/builder/` holds), or else the preview's own card pool and the deck it saved last, from its own folder
//! (`docs/rust/R3.md`, "The card pool"), where its edits are saved as Kotlin's Auto save saves them. A scene is never
//! written. A scene's faces are its own pictures; the preview's own pool's are asked for as they are drawn, by whatever
//! the window hands the host ([`crate::Pictures`]).

use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};

use neue_core::deck::deck_groups_codec::{self, StoredGroups};
use neue_core::kotlin;
use neue_core::model::deck::Deck;
use neue_pages::builder::{BuilderState, Preferences};
use neue_pages::faces::Faces;
use neue_pages::scene;
use neue_profile::DataRoot;

/// Where the builder's cards come from.
pub enum Source {
    /// A scene's folder: its pool, its deck and its pictures.
    Scene(String),
    /// The preview's own folder.
    Own,
}

/// The preview's own library, where the builder's deck is saved.
pub struct Store {
    connection: neue_store::Database,
}

/// `DeckBuilderState`'s first name, a deck saved with no name of its own.
const UNTITLED: &str = "Untitled Deck";

impl Store {
    /// The library's own connection, for what reads it beside the builder.
    pub(crate) fn connection(&self) -> &neue_store::Database {
        &self.connection
    }

    /// How the screen may turn, put in the settings beside every other one, as they were stored.
    pub fn save_orientation(&self, key: &str) -> Result<(), String> {
        let mut stored = neue_store::prefs::neue_ui(&self.connection).map_err(|why| why.to_string())?.value;
        stored.orientation = Some(key.to_string());
        neue_store::prefs::save_neue_ui(&self.connection, &stored).map_err(|why| format!("{why:?}"))
    }

    /// The deck saved whole (`DeckBuilderState.save`): under its id, or a new one on its first save, its name or
    /// Untitled Deck, its groups written into its payload beside every key the builder does not own, and its notes kept.
    pub fn save(&self, state: &mut BuilderState) -> Result<(), String> {
        let id = state.deck_id.clone().unwrap_or_else(new_id);
        let name = if kotlin::is_blank(&state.name) { UNTITLED } else { state.name.as_str() };
        let extended = deck_groups_codec::write(state.extended.as_ref(), &state.stored_groups());
        let notes = neue_store::decks::by_id(&self.connection, &id).map_err(|why| why.to_string())?;
        let notes = notes.map(|stored| stored.entry.notes).unwrap_or_default();
        neue_store::decks::save(&self.connection, &id, name, &state.deck, extended.as_ref(), &notes, now())
            .map_err(|why| format!("{why:?}"))?;
        state.deck_id = Some(id);
        state.extended = extended;
        state.dirty = false;
        Ok(())
    }
}

/// `UUID.randomUUID()`'s shape, from the system's own randomness (`RandomState`'s keys) and the clock.
fn new_id() -> String {
    let mut bits = [0u8; 16];
    for (i, half) in bits.chunks_mut(8).enumerate() {
        let mut hasher = RandomState::new().build_hasher();
        hasher.write_i64(now());
        hasher.write_usize(i);
        half.copy_from_slice(&hasher.finish().to_le_bytes());
    }
    bits[6] = (bits[6] & 0x0f) | 0x40;
    bits[8] = (bits[8] & 0x3f) | 0x80;
    let hex: String = bits.iter().fold(String::new(), |mut out, b| {
        out.push(char::from_digit(u32::from(b >> 4), 16).unwrap_or('0'));
        out.push(char::from_digit(u32::from(b & 0x0f), 16).unwrap_or('0'));
        out
    });
    format!("{}-{}-{}-{}-{}", &hex[0..8], &hex[8..12], &hex[12..16], &hex[16..20], &hex[20..32])
}

/// Now, in epoch milliseconds.
fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| i64::try_from(since.as_millis()).unwrap_or(i64::MAX))
}

/// The builder as it opens: its state, its cards' pictures, where its edits are saved (the preview's own library; a
/// scene is never written), and what to say about how it opened, when there is something.
pub struct Loaded {
    /// The builder's state.
    pub state: BuilderState,
    /// The pictures it has from the start.
    pub faces: Faces,
    /// Where its edits are saved.
    pub store: Option<Store>,
    /// Why it starts empty, when the preview's own folder could not be used.
    pub said: Option<String>,
}

/// The builder from `source`, or why a scene could not be read. The preview's own folder that cannot be used leaves an
/// empty builder that is not saved, and says why.
pub fn load(source: &Source) -> Result<Loaded, String> {
    match source {
        Source::Scene(folder) => {
            from_scene(Path::new(folder)).map(|(state, faces)| Loaded { state, faces, store: None, said: None })
        }
        Source::Own => {
            let root = DataRoot::open().map_err(|why| format!("the preview's folder cannot be used: {why}"));
            Ok(own(root.as_ref()))
        }
    }
}

/// The builder from the preview's own folder `root`, opened by the window (Android hands its own internal folder, which
/// `neue_profile` checks): its pool, its settings and the deck it saved last; or an empty builder that is not saved, and
/// why, when the folder or its database cannot be used.
pub fn own(root: Result<&DataRoot, &String>) -> Loaded {
    match root.map_err(String::clone).and_then(from_root) {
        Ok((state, faces, store)) => Loaded { state, faces, store, said: None },
        Err(why) => {
            let state = BuilderState::new(Vec::new(), Deck::default(), UNTITLED, StoredGroups::default(), &today());
            Loaded {
                state,
                faces: Faces::new(),
                store: None,
                said: Some(format!("Neue (Rust preview): the builder starts empty: {why}")),
            }
        }
    }
}

/// The scene in `folder`, read as the studio's `--scene` reads it.
fn from_scene(folder: &Path) -> Result<(BuilderState, Faces), String> {
    let read = |name: &str| fs::read_to_string(folder.join(name)).map_err(|e| format!("{name}: {e}"));
    scene::builder(&read("pool.json")?, &read("deck.ydkx")?, "deck.ydkx", &today(), |passcode| {
        fs::read(folder.join(format!("art/{passcode}.png"))).ok()
    })
}

/// The preview's own pool, its settings and the deck it saved last (`StartingDeck`'s fallback), or an empty deck.
fn from_own() -> Result<(BuilderState, Faces, Option<Store>), String> {
    from_root(&DataRoot::open().map_err(|why| format!("the preview's folder cannot be used: {why}"))?)
}

/// The pool, settings and last deck kept in `root`.
fn from_root(root: &DataRoot) -> Result<(BuilderState, Faces, Option<Store>), String> {
    let connection = neue_store::open(root).map_err(|why| format!("the preview's database cannot be used: {why}"))?;
    let cards = neue_store::cards::all(&connection).map_err(|why| why.to_string())?;
    let decks = neue_store::decks::all(&connection).map_err(|why| why.to_string())?;
    let stored = neue_store::prefs::neue_ui(&connection).map_err(|why| why.to_string())?.value;
    let classic = neue_store::prefs::classic_ui(&connection).map_err(|why| why.to_string())?.value;
    let (deck, name, extended, id) = match decks.into_iter().next() {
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
    Ok((state, Faces::new(), Some(Store { connection })))
}

/// Today by the system's clock, `yyyy-MM-dd`, in UTC: what the deck's legality is read on.
fn today() -> String {
    let seconds = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |since| since.as_secs());
    let (year, month, day) = civil(i64::try_from(seconds / 86_400).unwrap_or(0));
    format!("{year:04}-{month:02}-{day:02}")
}

/// The calendar day `days` after 1 January 1970, in the proleptic Gregorian calendar.
pub(crate) fn civil(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let of_era = z.rem_euclid(146_097);
    let year_of_era = (of_era - of_era / 1_460 + of_era / 36_524 - of_era / 146_096) / 365;
    let day_of_year = of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted + 2) / 5 + 1;
    let month = if shifted < 10 { shifted + 3 } else { shifted - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

/// The preview's own pool again, after the pool's thread has brought it up to date.
pub fn reload_pool(state: &mut BuilderState) -> Result<(), String> {
    let (fresh, ..) = from_own()?;
    state.renew_pool(fresh.cards);
    Ok(())
}

/// The pool kept in `root` again, after the pool's thread has brought it up to date: a window that opened its own folder
/// (Android hands its own internal one).
pub fn reload_pool_in(state: &mut BuilderState, root: &DataRoot) -> Result<(), String> {
    let (fresh, ..) = from_root(root)?;
    state.renew_pool(fresh.cards);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::civil;

    #[test]
    fn a_day_count_is_its_calendar_day() {
        assert_eq!(civil(0), (1970, 1, 1));
        assert_eq!(civil(11_016), (2000, 2, 29));
        assert_eq!(civil(20_802), (2026, 12, 15));
        assert_eq!(civil(-1), (1969, 12, 31));
    }
}

#[cfg(test)]
mod id_tests {
    use super::new_id;

    #[test]
    fn a_new_id_has_a_random_uuid_s_shape() {
        let id = new_id();
        let parts: Vec<&str> = id.split('-').collect();
        assert_eq!(parts.iter().map(|p| p.len()).collect::<Vec<_>>(), [8, 4, 4, 4, 12]);
        assert!(parts[2].starts_with('4'), "{id}");
        assert!(id.chars().all(|c| c == '-' || c.is_ascii_hexdigit()), "{id}");
        assert_ne!(new_id(), id);
    }
}

#[cfg(test)]
mod save_tests {
    use super::{Store, UNTITLED};
    use neue_core::deck::deck_groups_codec::StoredGroups;
    use neue_core::model::card::CardId;
    use neue_core::model::deck::Deck;
    use neue_pages::builder::BuilderState;
    use neue_profile::DataRoot;

    #[test]
    fn a_saved_deck_is_the_one_the_library_opens_next() {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let store = Store { connection: neue_store::open(&root).expect("the database") };
        let deck = Deck { main: vec![CardId(1), CardId(2)], extra: Vec::new(), side: Vec::new() };
        let mut state = BuilderState::new(Vec::new(), deck, "", StoredGroups::default(), "2026-12-15");
        state.dirty = true;
        store.save(&mut state).expect("saved");
        let id = state.deck_id.clone().expect("an id on its first save");
        assert!(!state.dirty);
        // Saved again under the same id, the edit in place of what was there.
        state.deck.main.push(CardId(3));
        store.save(&mut state).expect("saved again");
        let library = neue_store::decks::all(&store.connection).expect("the library");
        assert_eq!(library.len(), 1);
        let saved = &library[0].entry;
        assert_eq!((saved.id.as_str(), saved.name.as_str()), (id.as_str(), UNTITLED));
        assert_eq!(saved.deck.main, [CardId(1), CardId(2), CardId(3)]);
        // A plain deck gains no payload.
        assert!(library[0].extended.is_none());
    }
}
