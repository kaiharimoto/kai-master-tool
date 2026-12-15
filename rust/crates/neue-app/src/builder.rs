//! What the window's builder is drawn from: a made-up scene the studio also draws (`--scene <folder>`, the folder
//! `fixtures/ui/builder/` holds), or else the preview's own card pool and the deck it saved last, from its own folder
//! (`docs/rust/R3.md`, "The card pool"). The preview fetches no card pictures yet, so its own pool's faces are their
//! faint ground alone.

use std::fs;
use std::path::Path;

use neue_core::deck::deck_groups_codec::{self, StoredGroups};
use neue_core::model::deck::Deck;
use neue_pages::builder::BuilderState;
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

/// The builder from `source`, or why a scene could not be read. The preview's own folder that cannot be used leaves an
/// empty builder, and says why.
pub fn load(source: &Source) -> Result<(BuilderState, Faces), String> {
    match source {
        Source::Scene(folder) => from_scene(Path::new(folder)),
        Source::Own => Ok(from_own().unwrap_or_else(|why| {
            eprintln!("Neue (Rust preview): the builder starts empty: {why}");
            (BuilderState::new(Vec::new(), Deck::default(), "", StoredGroups::default()), Faces::new())
        })),
    }
}

/// The scene in `folder`, read as the studio's `--scene` reads it.
fn from_scene(folder: &Path) -> Result<(BuilderState, Faces), String> {
    let read = |name: &str| fs::read_to_string(folder.join(name)).map_err(|e| format!("{name}: {e}"));
    scene::builder(&read("pool.json")?, &read("deck.ydkx")?, "deck.ydkx", |passcode| {
        fs::read(folder.join(format!("art/{passcode}.png"))).ok()
    })
}

/// The preview's own pool and the deck it saved last (`StartingDeck`'s fallback), or an empty deck.
fn from_own() -> Result<(BuilderState, Faces), String> {
    let root = DataRoot::open().map_err(|why| format!("the preview's folder cannot be used: {why}"))?;
    let connection = neue_store::open(&root).map_err(|why| format!("the preview's database cannot be used: {why}"))?;
    let cards = neue_store::cards::all(&connection).map_err(|why| why.to_string())?;
    let decks = neue_store::decks::all(&connection).map_err(|why| why.to_string())?;
    let (deck, name, groups) = match decks.into_iter().next() {
        Some(stored) => {
            let groups = deck_groups_codec::read(stored.extended.as_ref());
            (stored.entry.deck, stored.entry.name, groups)
        }
        None => (Deck::default(), String::new(), StoredGroups::default()),
    };
    Ok((BuilderState::new(cards, deck, &name, groups), Faces::new()))
}

/// The preview's own pool again, after the pool's thread has brought it up to date.
pub fn reload_pool(state: &mut BuilderState) -> Result<(), String> {
    let (fresh, _) = from_own()?;
    state.cards = fresh.cards;
    Ok(())
}
