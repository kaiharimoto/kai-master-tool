//! A data folder of the preview's own with the made-up scene in it, for a walk of the real window (`tools/rewrite/window-walk.py`):
//! its pool is as young as today, so nothing is fetched for it, and no picture library is.
//!
//!     cargo run -p neue-host --example seeded -- <an empty folder> [lived-in]
//!
//! `lived-in`: a pool as large as the real one, three hundred decks, and a guide and a playbook for the scene's deck, for
//! `tools/rewrite/ten-minutes.py`. All made up.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use neue_core::ai::playbook::playbook;
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::Deck;
use neue_host::seed;
use neue_profile::DataRoot;
use skia_safe::{Data, EncodedImageFormat, Image};

#[allow(dead_code)] // What the measuring examples use.
mod common;

/// As many cards as the real pool holds, near enough.
const CARDS: usize = 14_000;
const DECKS: usize = 300;

/// Every card given an address the app would ask (it asks no other), with its `picture` there already, so that nobody is asked.
/// A file of its own each: the app reads none that has a second name.
fn pictured(root: &DataRoot, now: i64, picture: impl Fn(&Card) -> Result<Vec<u8>, String>) -> Result<(), String> {
    let mut store = neue_store::open(root).map_err(|why| why.to_string())?;
    let mut cards = neue_store::cards::all(&store).map_err(|why| why.to_string())?;
    let small = "pictures/cards_small";
    root.create_dir(small).map_err(|why| why.to_string())?;
    for card in &mut cards {
        let name = format!("{}.jpg", card.id.0);
        let url = format!("https://images.ygoprodeck.com/images/cards_small/{name}");
        (card.image_url, card.image_url_small) = (Some(url.clone()), Some(url));
        root.write(&format!("{small}/{name}"), &picture(card)?).map_err(|why| why.to_string())?;
    }
    neue_store::cards::replace_all(&mut store, &cards, now).map_err(|why| why.to_string())
}

/// The folder of somebody who has used the app for a year.
fn lived_in(root: &DataRoot, scene: &Path, now: i64) -> Result<(), String> {
    let mut store = neue_store::open(root).map_err(|why| why.to_string())?;
    let few = neue_store::cards::all(&store).map_err(|why| why.to_string())?;
    let more = |i: usize| {
        let mut card: Card = few[i % few.len()].clone();
        if i >= few.len() {
            card.id = CardId(910_000_000 + i as i32);
            card.name = format!("{} {i}", card.name);
        }
        card
    };
    let many: Vec<Card> = (0..CARDS).map(more).collect();
    neue_store::cards::replace_all(&mut store, &many, now).map_err(|why| why.to_string())?;
    let own = neue_store::decks::by_id(&store, seed::DECK_ID).map_err(|why| why.to_string())?.ok_or("no deck")?;
    for n in 1..=DECKS {
        // Another cut of the scene's deck each, and cards of the pool's beyond it.
        let mut deck: Deck = own.entry.deck.clone();
        deck.main.rotate_left(n % 40);
        for (i, card) in deck.main.iter_mut().step_by(4).enumerate() {
            *card = many[(n * 37 + i * 11) % CARDS].id;
        }
        let (id, name, at) = (format!("made-up-{n:03}"), format!("Made-up deck {n:03}"), now - n as i64 * 3_600_000);
        neue_store::decks::save(&store, &id, &name, &deck, own.extended.as_ref(), "", at)
            .map_err(|why| format!("{why:?}"))?;
    }
    let put = |path: &str, bytes: &[u8]| {
        let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
        root.create_dir(folder).and_then(|()| root.write(path, bytes)).map_err(|why| why.to_string())
    };
    let guide = std::fs::read(scene.join("../reader/guide.json")).map_err(|why| why.to_string())?;
    put(&format!("ai/guides/{}.book.json", seed::DECK_ID), &guide)?;
    let entry = |i: usize| {
        let card = &few[i % few.len()].name;
        format!(
            r#"{{"id":"card-{i}","kind":"CARD","title":"{card}, note {i}","body":"It is kept until the second turn, and goes first when nothing else would be answered.","cards":["{card}"],"sources":[{{"ref":"the person"}}]}}"#
        )
    };
    let entries: Vec<String> = (0..120).map(entry).collect();
    let book = format!(r#"{{"deckId":"{}","entries":[{}]}}"#, seed::DECK_ID, entries.join(","));
    let read = playbook::read(Some(&book), seed::DECK_ID).ok_or("the playbook made up does not read")?;
    assert_eq!(read.entries.len(), entries.len());
    put(&format!("ai/{}", playbook::path(seed::DECK_ID)), book.as_bytes())
}

fn main() -> Result<(), String> {
    let folder = std::env::args_os().nth(1).map(PathBuf::from).ok_or("which folder?")?;
    let root = DataRoot::open_at(&folder).map_err(|why| why.to_string())?;
    let scene = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder");
    let since = SystemTime::now().duration_since(UNIX_EPOCH).map_err(|why| why.to_string())?;
    let now = i64::try_from(since.as_millis()).map_err(|why| why.to_string())?;
    let seeded = seed::seed(&root, &scene, now)?;
    let store = neue_store::open(&root).map_err(|why| why.to_string())?;
    let mut settings = neue_store::prefs::neue_ui(&store).map_err(|why| why.to_string())?.value;
    settings.hd_art = false;
    neue_store::prefs::save_neue_ui(&store, &settings).map_err(|why| format!("{why:?}"))?;
    drop(store);
    if std::env::args().nth(2).as_deref() == Some("lived-in") {
        lived_in(&root, &scene, now)?;
        // As busy as a real one to open, and a third of its size: fourteen thousand of them are to fit.
        let image = Image::from_encoded(Data::new_copy(&common::jpeg())).ok_or("a picture")?;
        let small = image.encode(None, EncodedImageFormat::JPEG, Some(30)).ok_or("a picture")?;
        pictured(&root, now, |_| Ok(small.as_bytes().to_vec()))?;
        println!("and {CARDS} cards, {DECKS} decks, a guide and a playbook");
    }
    if std::env::args().nth(2).is_none() {
        let own =
            |card: &Card| std::fs::read(scene.join(format!("art/{}.png", card.id.0))).map_err(|why| why.to_string());
        pictured(&root, now, own)?;
    }
    println!("{} cards, a deck of {}, {} pictures", seeded.cards, seeded.deck, seeded.pictures);
    Ok(())
}
