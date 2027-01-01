//! What a deck that is not saved goes through: every way one is saved, replaced, put back or let go, drawn by a seed one after another, with
//! the disk full now and then. Whatever is done, it is there still: on the builder, in the library, a step of Undo or Redo, or the one a
//! question stands about. And a deck that none of it was about is as it was.

use std::ops::RangeInclusive;

use super::*;
use crate::library;
use crate::pages::decks as page;
use crate::unsaved;

const REFUSES: &str = "CREATE TEMP TRIGGER full_old BEFORE UPDATE ON main.deckEntity BEGIN SELECT RAISE(ABORT, 'database or disk is full'); END;
                       CREATE TEMP TRIGGER full_new BEFORE INSERT ON main.deckEntity BEGIN SELECT RAISE(ABORT, 'database or disk is full'); END;";
const TAKES: &str = "DROP TRIGGER temp.full_old; DROP TRIGGER temp.full_new";

/// What is drawn, by a seed.
struct Draw(u64);

impl Draw {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from((self.0 >> 11) % n as u64).expect("small")
    }

    fn deck(&mut self) -> Deck {
        let size = 1 + self.below(6);
        let card = |draw: &mut Self| CardId(900_000_001 + i32::try_from(draw.below(500)).expect("small"));
        Deck { main: (0..size).map(|_| card(self)).collect(), ..Deck::default() }
    }
}

/// A deck as somebody would know it again.
type Known = (String, Deck);

fn kept(app: &App) -> BTreeMap<String, Known> {
    let all = decks::all(app.library.as_deref().expect("a library")).expect("read");
    all.into_iter().map(|deck| (deck.entry.id, (deck.entry.name, deck.entry.deck))).collect()
}

fn is_there(app: &App, (name, deck): &Known) -> bool {
    let called = |other: &str| library::named(other) == library::named(name);
    let steps = app.builder.history.undo.iter().chain(&app.builder.history.redo);
    (called(&app.builder.name) && app.builder.deck == *deck)
        || kept(app).values().any(|(other, cards)| called(other) && cards == deck)
        || steps.into_iter().any(|step| step.deck == *deck)
}

fn came(app: &mut App, id: &str, draw: &mut Draw) {
    let stored = decks::by_id(app.library.as_deref().expect("a library"), id).expect("read").expect("one");
    let was = neue_core::sync::sha256::hex(window::deck_text(&stored).expect("its text").as_bytes());
    let deck = SyncedDeck::of(&format!("Sent {}", draw.below(1_000)), &draw.deck(), "", stored.extended.as_ref());
    // Refused by a full disk, it waits for the next sync.
    let _ = window::put(app, Came::Deck(id.to_string(), Some(Box::new(deck))), Some(&was), now());
}

/// One thing done to the deck `id`, or to the one on the builder: what, and whether the deck that stood there may be gone by it.
fn does(app: &mut App, draw: &mut Draw, id: &str, full: &mut bool) -> (&'static str, bool) {
    let stood = app.builder.deck_id.as_deref() == Some(id);
    match draw.below(18) {
        0..=3 => {
            app.builder.set_cards(draw.deck(), "Changed");
            return ("changes it", true);
        }
        4 => {
            (app.builder.name, app.builder.dirty) = (format!("Named {}", draw.below(1_000)), true);
            return ("names it", true);
        }
        5 => drop(library::save_builder(app)),
        6 => {
            if app.builder.unkept() && !library::being_saved(app) {
                library::save_away(app, false);
            }
        }
        7 => drop(library::heard(app)),
        8 | 9 => page::open_deck(app, id),
        10 => unsaved::new_deck(app),
        11 => {
            let list: Vec<String> = draw.deck().main.iter().map(|card| card.0.to_string()).collect();
            assert!(crate::imports::pasted(app, &format!("#main\n{}\n", list.join("\n"))).is_some());
        }
        // Nobody reaches them under a question.
        12 if unsaved::asked(app).is_none() => app.builder.undo(),
        13 if unsaved::asked(app).is_none() => app.builder.redo(),
        14 => {
            drop(library::delete(app, id));
            return ("deletes", stood);
        }
        15 => library::duplicates(app, id),
        16 => came(app, id, draw),
        _ if draw.below(3) == 0 => {
            *full = !*full;
            let library = app.library.as_deref().expect("a library");
            library.execute_batch(if *full { REFUSES } else { TAKES }).expect("as told");
        }
        _ => app.builder.prefs.auto_save = !app.builder.prefs.auto_save,
    }
    ("does", false)
}

#[test]
fn a_deck_that_is_not_saved_goes_nowhere_unseen() {
    let times = played(1..=120);
    assert!(times > 1_000, "{times} times one was not saved");
}

#[test]
#[ignore = "minutes: each night, and by hand once a way to save or replace a deck is touched"]
fn a_deck_that_is_not_saved_goes_nowhere_unseen_for_long() {
    println!("{} times one was not saved", played(1_001..=6_000));
}

/// Forty things done from each of these seeds. How often a deck stood there that was not saved.
fn played(seeds: RangeInclusive<u64>) -> usize {
    let mut standing = 0;
    for seed in seeds {
        let mut draw = Draw(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let dir = tempfile::tempdir().expect("a folder");
        let mut app = app(&DataRoot::open_at(&dir.path().join("data")).expect("a data folder"));
        app.builder.prefs.auto_save = draw.below(2) == 0;
        for n in 0..3 {
            let (id, name, library) =
                (format!("d{n}"), format!("Deck {n}"), app.library.as_deref().expect("a library"));
            decks::save(library, &id, &name, &draw.deck(), None, "", 5).expect("saved");
        }
        library::reread(&mut app);
        assert!(library::load(&mut app, "d0"));
        let mut full = false;
        for step in 0..40 {
            let before = kept(&app);
            let Some(id) = before.keys().nth(draw.below(before.len().max(1))).cloned() else { break };
            let (stood, was) = (app.builder.deck_id.clone(), (app.builder.name.clone(), app.builder.deck.clone()));
            let unsaved = app.builder.unkept();
            let (what, mut may_go) = does(&mut app, &mut draw, &id, &mut full);
            if unsaved::asked(&app).is_some() && draw.below(2) == 0 {
                let saves = draw.below(2) == 0;
                may_go |= !saves;
                let press = if saves { "unsaved:save" } else { "unsaved:discard" };
                app.with_dialog(|dialog, app| (dialog.chose(app, press), ()));
            }
            let at = format!("seed {seed}, step {step}, {what} {id}{}", if full { " on a full disk" } else { "" });
            if unsaved && !may_go {
                standing += 1;
                assert!(is_there(&app, &was), "{at}: gone is {was:?}");
            }
            let now = kept(&app);
            for (other, was) in before {
                let about = [Some(&id), stood.as_ref(), app.builder.deck_id.as_ref()].contains(&Some(&other));
                assert!(about || now.get(&other) == Some(&was), "{at}: {other} was {was:?}");
            }
        }
    }
    standing
}
