//! The table's seat reads its deck's playbook on the person's switch alone, and the switch goes with the version it was judged on:
//! the deck changed, it is off and the person told. The run itself is `ai_series.rs`'s.

use neue_pages_common as common;

use common::bench::{self, until};
use common::said::stored;
use common::table::Table;
use neue_core::ai::playbook::playbook::{self, Check, Play, Playbook};
use neue_core::duel::matches::series::playbook_series_record::{self as record, PlaybookSeriesRecord};
use neue_core::duel::search::ladder::bench as ladder;
use neue_core::model::card::CardId;
use neue_core::model::deck::{Deck, DeckEntry};
use neue_core::stored::generated::WebLibrary;
use neue_pages::library;
use neue_pages::shell::{App, Held};
use neue_pages::webs::Webs;
use neue_store::decks::{self, StoredDeck};
use neue_store::prefs;

const MINE: &str = "mine";

fn saves(app: &mut App, id: &str, name: &str, of: usize, less: usize) {
    let bench = &ladder::decks()[of];
    let ids = |all: &[i32]| all.iter().map(|c| CardId(*c)).collect::<Vec<_>>();
    let main = ids(&bench.main[less..]);
    let deck = Deck { main, extra: ids(&bench.extra), side: Vec::new() };
    let at = library::now();
    let entry =
        DeckEntry { id: id.into(), name: name.into(), deck, created_at: at, updated_at: at, notes: String::new() };
    decks::put(app.library.as_deref().unwrap(), &StoredDeck { entry, extended: None }).expect("kept");
    // Put there behind the pages' backs, so they are told.
    app.with(|webs: &mut Webs, app| webs.reread(app));
}

fn webs(app: &mut App, entries: &str) {
    let webs: WebLibrary = stored(&format!(r#"{{"webs":[{{"id":"w","name":"Field","entries":[{entries}]}}]}}"#));
    prefs::save_webs(app.library.as_deref().unwrap(), &webs).expect("kept");
    app.with(|webs: &mut Webs, app| *webs = Held::make(app));
}

fn writes(app: &App, path: &str, text: &str) {
    let root = app.folder.clone().expect("a folder");
    let path = format!("ai/{path}");
    root.create_dir(path.rsplit_once('/').unwrap().0).expect("made");
    root.write(&path, text.as_bytes()).expect("written");
}

fn reads(app: &App, path: &str) -> Option<String> {
    app.folder.as_ref()?.read(&format!("ai/{path}")).ok().map(|b| String::from_utf8(b).expect("text"))
}

/// A line of the first deck's, checked as it stands.
fn plays(app: &App) {
    let pool = &app.builder.cards;
    let name = |code: i32| pool.by_id(CardId(code)).expect("a card").name.clone();
    let main = &ladder::decks()[0].main;
    let (one, two) = (name(main[0]), name(main[3]));
    let line = format!(
        r#"{{"id":"l1","kind":"LINE","title":"The first","needs":["{one}"],"steps":[{{"card":"{one}","action":"Summon it."}},{{"card":"{two}","action":"Then it."}}]}}"#
    );
    let mut line: Play = stored(&line);
    let entry = playbook::line_print(&line);
    line.check = Some(Check { entry, ..stored(r#"{"tool":"playbook_check","at":1}"#) });
    let book: Playbook = stored(&format!(r#"{{"deckId":"{MINE}"}}"#));
    let book = Playbook { entries: vec![line], ..book };
    writes(app, &playbook::path(MINE), &playbook::write(&book).expect("written"));
}

fn desk() -> Table {
    let mut t = bench::desk(3);
    let app = &mut t.window.hands.app;
    saves(app, MINE, "Mine", 0, 0);
    saves(app, "theirs", "Theirs", 1, 0);
    webs(app, r#"{"deckId":"mine","mine":true},{"deckId":"theirs","share":20}"#);
    plays(app);
    t
}

#[test]
fn the_table_reads_the_lines_on_the_persons_switch_alone() {
    let mut t = desk();
    let app = &mut t.window.hands.app;
    let stored = decks::by_id(app.library.as_deref().unwrap(), MINE).unwrap().unwrap().entry.deck;
    let pool = app.builder.cards.clone();
    let print = neue_core::ai::evidence::ledger::fingerprint(&stored, Some(&|id| pool.by_id(id)));
    let passed = record::after(None, MINE, &print, true, "words", 5);
    writes(app, &record::path(MINE), &record::write(&PlaybookSeriesRecord { in_use: true, ..passed }));
    let on = |t: &Table| record::read(reads(&t.window.hands.app, &record::path(MINE)).as_deref()).expect("kept").in_use;

    // The seat's deck is this one, and it plays with its lines; the deck changed, the switch is off and the person told.
    app.update_settings(|s| {
        s.ai.enabled = true;
        s.duel.ai_player = "search".into();
        s.duel.ai_plays = true;
        s.duel.ai_seat = 1;
        s.duel.ai_strength = "fast".into();
        s.duel.ai_pace = 0;
    });
    let seat = |i: usize| {
        let deck = &ladder::decks()[i];
        let deck_id = (i == 1).then(|| MINE.to_string());
        let (main, extra) = (deck.main.clone(), deck.extra.clone());
        neue_core::duel::log::SeatSetup { name: format!("S{i}"), main, extra, deck_id, ..Default::default() }
    };
    let header = neue_core::duel::log::DuelHeader {
        id: "b2".into(),
        seed: 5,
        seats: vec![seat(0), seat(1)],
        ..Default::default()
    };
    let ends = |t: &mut Table| {
        t.duels(|d, app| assert!(d.act(app, &[neue_core::duel::action::DuelAction::EndTurn], Some(0))));
    };
    t.duels(|d, app| d.start(app, &header));
    saves(&mut t.window.hands.app, MINE, "Mine", 0, 1);
    ends(&mut t);
    until(&mut t, "its turn", |t| !on(t));
    let said = t.window.hands.app.notes.said().map(|n| n.words().to_string()).unwrap_or_default();
    assert!(said.contains("Use it at the table") && said.contains("changed"), "{said:?}");
}
