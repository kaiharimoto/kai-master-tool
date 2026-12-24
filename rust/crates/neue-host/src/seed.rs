//! The made-up studio scene (`fixtures/ui/builder/`, `docs/rust/R3.md`) put into the preview's own store, so a window
//! with no network and no real cards opens on it as it would on its own pool: the scene's pool kept as the store keeps
//! a pool, with a record so it is never thought stale; its deck saved as the library's deck, under an id of its own so
//! a second seed replaces it; and each card's picture where the preview keeps pictures ([`crate::kept`]). Android's
//! walk seeds it from the debug APK's assets; nothing of anyone's is ever in it.

use std::fs;
use std::path::Path;

use neue_core::stored::generated::{AiConnection, AiPrefs, PoolRecord};
use neue_core::{kotlin, kotlinx};
use neue_pages::scene;
use neue_profile::DataRoot;

use crate::kept::kept_as;

/// The library id the scene's deck is saved under.
pub const DECK_ID: &str = "made-up-scene";

/// The pool record's version for the scene's pool: no YGOPRODeck version was asked for it.
pub const VERSION: &str = "made-up-scene";

/// The version setup was last seen at, for the scene: later than any there will be.
const SEEN: &str = "9999.0.0";

/// The scene's file with the address of a made-up model, where the walk has one answer.
const MODEL: &str = "ai";

/// Ai on, and asked at `address`: a server of the walk's own, which wants no key.
fn answered_at(ai: &mut AiPrefs, address: &str) {
    let mut model: AiConnection = kotlinx::constant(r#"{"id":"made-up","provider":"custom","label":"Made-up model"}"#);
    (model.model, model.base_url) = ("made-up".to_string(), Some(address.to_string()));
    (ai.enabled, ai.active, ai.connections) = (true, Some(model.id.clone()), vec![model]);
}

/// What a seed put into the store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seeded {
    /// Cards in the pool.
    pub cards: usize,
    /// Cards in the deck saved.
    pub deck: usize,
    /// Pictures kept.
    pub pictures: usize,
}

/// The scene in `folder` (its `pool.json`, `deck.ydkx` and `art/<passcode>.png`) put into the preview's own store in
/// `root` at `now`, epoch milliseconds.
pub fn seed(root: &DataRoot, folder: &Path, now: i64) -> Result<Seeded, String> {
    let read = |name: &str| fs::read_to_string(folder.join(name)).map_err(|e| format!("the scene's {name}: {e}"));
    let pool = read("pool.json")?;
    let cards = scene::cards_of(&pool)?;
    let document = scene::deck_of(&read("deck.ydkx")?);
    let mut connection = neue_store::open(root).map_err(|why| format!("the preview's database: {why}"))?;
    neue_store::cards::replace_all(&mut connection, &cards, now).map_err(|why| why.to_string())?;
    let record = PoolRecord { version: Some(VERSION.to_string()), bytes: pool.len() as i64, misc: true };
    neue_store::prefs::save_pool_record(&connection, &record).map_err(|why| format!("{why:?}"))?;
    // The scene is not somebody new: setup would stand over the page it is for.
    let mut settings = neue_store::prefs::neue_ui(&connection).map_err(|why| why.to_string())?.value;
    settings.start.seen = SEEN.to_string();
    if let Ok(address) = read(MODEL) {
        answered_at(&mut settings.ai, kotlin::trim(&address));
    }
    neue_store::prefs::save_neue_ui(&connection, &settings).map_err(|why| format!("{why:?}"))?;
    neue_store::decks::save(
        &connection,
        DECK_ID,
        &scene::name_of("deck.ydkx"),
        &document.deck,
        document.extended.as_ref(),
        "",
        now,
    )
    .map_err(|why| format!("{why:?}"))?;
    let mut pictures = 0;
    for card in &cards {
        let Some(url) = card.image_url_small.as_ref().or(card.image_url.as_ref()) else { continue };
        let Some((kept_folder, file)) = kept_as(url) else { continue };
        let Ok(bytes) = fs::read(folder.join(format!("art/{}.png", card.id.0))) else { continue };
        root.create_dir(&kept_folder).and_then(|()| root.write(&file, &bytes)).map_err(|why| why.to_string())?;
        pictures += 1;
    }
    Ok(Seeded { cards: cards.len(), deck: document.deck.total_cards(), pictures })
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn scene_folder() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder")
    }

    #[test]
    fn a_made_up_model_beside_the_scene_is_who_ai_asks() {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let scene = dir.path().join("scene");
        fs::create_dir(&scene).expect("made");
        for file in ["pool.json", "deck.ydkx"] {
            fs::copy(scene_folder().join(file), scene.join(file)).expect("copied");
        }
        seed(&root, &scene, 1_000).expect("seeded");
        assert!(crate::builder::own(Ok(&root)).app.settings().ai.connection().is_none());
        fs::write(scene.join(MODEL), "http://10.0.2.2:8091/v1\n").expect("written");
        seed(&root, &scene, 2_000).expect("seeded");
        let loaded = crate::builder::own(Ok(&root));
        let ai = &loaded.app.settings().ai;
        assert_eq!(ai.connection().and_then(|c| c.base_url.as_deref()), Some("http://10.0.2.2:8091/v1"));
        assert!(ai.enabled);
    }

    #[test]
    fn the_scene_seeded_is_the_builder_the_preview_opens_on_with_its_pictures_kept() {
        let dir = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let seeded = seed(&root, &scene_folder(), 1_000).expect("seeded");
        assert_eq!(seeded, Seeded { cards: 60, deck: 70, pictures: 60 });
        // Opened as the preview's own folder opens: the scene's pool and deck, and every picture where it is kept.
        let loaded = crate::builder::own(Ok(&root));
        assert_eq!(loaded.said, None);
        assert_eq!(loaded.app.builder.cards.size(), 60);
        assert_eq!(
            (
                loaded.app.builder.deck.main.len(),
                loaded.app.builder.deck.extra.len(),
                loaded.app.builder.deck.side.len()
            ),
            (40, 15, 15)
        );
        assert_eq!(loaded.app.builder.deck_id.as_deref(), Some(DECK_ID));
        assert!(loaded.app.library.is_some());
        for card in loaded.app.builder.cards.cards() {
            let url = card.image_url_small.as_ref().expect("an address");
            let (_, file) = kept_as(url).expect("kept");
            assert!(root.read(&file).is_ok(), "{file}");
        }
        // A second seed replaces the first: one deck in the library.
        seed(&root, &scene_folder(), 2_000).expect("seeded again");
        let connection = neue_store::open(&root).expect("the database");
        assert_eq!(neue_store::decks::all(&connection).expect("the library").len(), 1);
    }
}
