//! Two versions of a deck compared by simulated matches (`Series.kt`, `SeriesPanel.kt`): the field read off the deck's web, the
//! matches played on threads of their own and kept one by one, Stop, and what the dialog says at each step.

mod common;

use std::fs;
use std::path::PathBuf;

use common::bench::{self, until};
use common::table::Table;
use neue_core::duel::effects::fx_ref;
use neue_core::duel::matches::series::series_compare::decode;
use neue_core::model::deck::Deck;
use neue_pages::compare;
use neue_pages::series::Series;
use neue_pages::webs::Webs;
use neue_store::decks;

/// Forty monsters that do nothing but stand and fight: a match between two of them is quick to search.
fn deck(at: usize) -> Deck {
    let cards = fx_ref::cards();
    let plain: Vec<_> = cards.iter().filter(|c| c.type_name == "Normal Monster").map(|c| c.id).collect();
    assert!(!plain.is_empty(), "a Normal Monster among them");
    Deck { main: (0..40).map(|i| plain[(i / 3 + at) % plain.len()]).collect(), ..Deck::default() }
}

/// The builder's deck in a web with one other at a share of 3, over the ladder's own cards, every one of them written.
fn in_a_web() -> Table {
    let mut t = bench::desk(7);
    let app = &mut t.window.hands.app;
    let library = app.library.as_ref().expect("a library");
    for (id, name, at) in [("mine", "Paper Comet", 0), ("theirs", "Tin Harbour", 1), ("spare", "Glass Orchard", 1)] {
        decks::save(library, id, name, &deck(at), None, "", 1).expect("saved");
    }
    (app.builder.deck_id, app.builder.name, app.builder.deck) = (Some("mine".into()), "Paper Comet".into(), deck(0));
    app.with(|webs: &mut Webs, app| {
        webs.reread(app);
        let web = webs.create(app, "Autumn field");
        webs.add_from_library(app, &web, "mine").expect("added");
        webs.add_from_library(app, &web, "theirs").expect("added");
    });
    t.window.settled();
    t
}

fn series(t: &Table) -> &Series {
    t.window.hands.app.held::<Series>().expect("made")
}

fn folder(t: &Table) -> PathBuf {
    t.window.dir.path().join("data").join("duel").join("series")
}

/// The id a deck has once it is in the web: what was added is a copy, or the deck itself.
fn members(t: &Table) -> Vec<(String, bool)> {
    let webs = t.window.hands.app.held::<Webs>().expect("webs");
    let web = webs.library().webs.first().expect("a web");
    web.entries.iter().map(|e| (e.deck_id.clone(), e.mine)).collect()
}

#[test]
fn a_change_is_played_against_the_field_and_every_match_is_kept() {
    let mut t = in_a_web();
    // The builder holds the web's own copy of the deck.
    let mine = members(&t)[0].0.clone();
    t.window.hands.app.builder.deck_id = Some(mine);
    compare::open(&mut t.window.hands.app);
    t.window.settled();
    assert!(t.window.says("Choose the change, or the deck."), "{:?}", t.window.said());
    let cut = deck(0).main[0].0;
    t.reach(&format!("compare:cut:{cut}"));
    t.click(&format!("compare:cut:{cut}"));
    until(&mut t, "the field", |t| series(t).field.is_some());
    let met = series(&t).field.clone().expect("read");
    assert_eq!(met.web.as_deref(), Some("Autumn field"));
    assert_eq!(met.opponents.iter().map(|o| o.deck.name.as_str()).collect::<Vec<_>>(), ["Tin Harbour"]);
    assert_eq!(met.other.as_ref().map(|d| d.deck.main.len()), Some(deck(0).main.len() - 1));
    assert_eq!((met.refusal(), met.unwritten), (None, None));
    for words in ["The field \u{b7} Autumn field", "100% of the field", "16 matches, 8 each version"] {
        assert!(t.window.mentions(words), "{words}: {:?}", t.window.said());
    }
    t.reach("compare:play");
    t.click("compare:play");
    assert!(series(&t).running.is_some());
    assert!(t.window.mentions("No pair of matches played yet."), "{:?}", t.window.said());
    until(&mut t, "its first match", |t| series(t).runs[0].played() > 0);
    t.window.settled();
    t.reach("compare:stop");
    t.click("compare:stop");
    until(&mut t, "its end", |t| series(t).running.is_none());
    t.window.settled();
    let run = series(&t).runs[0].clone();
    assert!(run.played() >= 1 && !run.complete, "{} of {}", run.played(), run.total());
    assert!(run.opponents[0].a.iter().chain(&run.opponents[0].b).all(|m| !m.games.is_empty()), "whole matches alone");
    let file = folder(&t).join(format!("{}.json", run.id));
    let text = fs::read_to_string(&file).expect("kept");
    assert_eq!(decode(&text).as_ref(), Some(&run));
    assert!(t.window.has("compare:again") && !t.window.has("compare:stop"));
    assert!(series(&t).problem.is_none());
    // None of it is a game of the person's: no result is kept, and nothing is logged.
    assert!(t.duel().records.results.is_empty());
    assert!(!t.window.dir.path().join("data").join("duel").join("records").exists());
    t.click("compare:again");
    assert!(t.window.says("Measured by"));
    t.window.key("escape");
    assert!(!t.window.hands.app.dialog_open() && series(&t).field.is_none());
}

#[test]
fn a_deck_with_no_web_is_sent_to_one_and_another_deck_is_offered() {
    let mut t = in_a_web();
    // The library's own deck, which is in no web.
    t.window.hands.app.builder.deck_id = Some("spare".into());
    compare::open(&mut t.window.hands.app);
    t.window.settled();
    t.click("compare:against:deck");
    assert!(!t.window.has("compare:other:spare"), "never itself");
    let other = members(&t)[1].0.clone();
    t.reach(&format!("compare:other:{other}"));
    t.click(&format!("compare:other:{other}"));
    until(&mut t, "the field", |t| series(t).field.is_some());
    let why = t.window.why_not("compare:play").expect("refused");
    assert!(why.starts_with("Put the deck in a web"), "{why}");
    // Another chosen while one is read: only the last is shown.
    t.click("compare:against:change");
    assert!(series(&t).field.is_none() && !series(&t).reads());
}

#[test]
fn what_another_build_kept_is_read_and_what_cannot_be_is_left() {
    let mut t = in_a_web();
    fs::create_dir_all(folder(&t)).expect("a folder");
    fs::write(folder(&t).join("s9.json"), "not one").expect("written");
    compare::open(&mut t.window.hands.app);
    assert_eq!((series(&t).runs.len(), series(&t).unread), (0, 1));
    t.window.hands.app.with(|s: &mut Series, _| s.delete("../current"));
    assert!(
        t.window.dir.path().join("data/duel/current.json").exists(),
        "an id is put in a path only when it is plain"
    );
    assert_eq!(fs::read_to_string(folder(&t).join("s9.json")).expect("there"), "not one");
}
