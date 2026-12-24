//! The gate on a deck's own playbook (`PlaybookSeries`): what a run would play is said first, it is judged only whole, and the
//! table's seat reads the lines only after a pass and on the person's switch.

mod common;

use common::bench::{self, until};
use common::said::stored;
use common::table::Table;
use neue_core::ai::playbook::playbook::{self, Check, Play, Playbook};
use neue_core::duel::matches::series::playbook_series_record as record;
use neue_core::duel::search::ladder::bench as ladder;
use neue_core::model::card::CardId;
use neue_core::model::deck::{Deck, DeckEntry};
use neue_core::stored::generated::WebLibrary;
use neue_pages::library;
use neue_pages::playbook_series::{self, PlaybookSeries};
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
    decks::put(app.library.as_ref().unwrap(), &StoredDeck { entry, extended: None }).expect("kept");
    // Put there behind the pages' backs, so they are told.
    app.with(|webs: &mut Webs, app| webs.reread(app));
}

fn webs(app: &mut App, entries: &str) {
    let webs: WebLibrary = stored(&format!(r#"{{"webs":[{{"id":"w","name":"Field","entries":[{entries}]}}]}}"#));
    prefs::save_webs(app.library.as_ref().unwrap(), &webs).expect("kept");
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

/// A line of the first deck's, checked as it stands or not.
fn plays(app: &App, checked: bool) {
    let pool = &app.builder.cards;
    let name = |code: i32| pool.by_id(CardId(code)).expect("a card").name.clone();
    let main = &ladder::decks()[0].main;
    let (one, two) = (name(main[0]), name(main[3]));
    let line = format!(
        r#"{{"id":"l1","kind":"LINE","title":"The first","needs":["{one}"],"steps":[{{"card":"{one}","action":"Summon it."}},{{"card":"{two}","action":"Then it."}}]}}"#
    );
    let mut line: Play = stored(&line);
    if checked {
        let entry = playbook::line_print(&line);
        line.check = Some(Check { entry, ..stored(r#"{"tool":"playbook_check","at":1}"#) });
    }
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
    plays(app, true);
    t
}

fn series<R>(t: &mut Table, does: impl FnOnce(&mut PlaybookSeries, &mut App) -> R) -> R {
    t.window.hands.app.with(does)
}

fn its(t: &Table) -> &PlaybookSeries {
    t.window.hands.app.held::<PlaybookSeries>().expect("begun")
}

/// Prepared: its problem, when there is no plan.
fn prepared(t: &mut Table, deck: &str) -> Option<String> {
    series(t, |s, app| s.prepare(app, deck));
    until(t, "a plan", |t| its(t).plan.is_some() || its(t).problem.is_some());
    its(t).problem.clone()
}

#[test]
fn a_run_is_said_before_it_starts_or_why_there_is_none() {
    let mut t = desk();
    assert_eq!(prepared(&mut t, "gone").as_deref(), Some("Open a saved deck in a web."));
    assert_eq!(prepared(&mut t, MINE), None);
    let plan = its(&t).plan.clone().expect("a plan");
    assert!(plan.words.contains("the same search reading the deck's 1 checked lines"), "{}", plan.words);
    assert!(plan.deals.len() >= 24 && plan.deals.iter().all(|d| d.opponent == 0));
    let minutes = (plan.deals.len() as f64 * 2.0 * 2.5 * 7.0 / 60.0).ceil();
    let cost = playbook_series::cost(&plan);
    let said =
        format!("About {minutes} minutes on this desk ({} deals by both arms, about 2.5 games", plan.deals.len());
    assert!(cost.starts_with(&said) && cost.ends_with("No model is called and nothing is spent."), "{cost}");
    // A plan is of the deck it was made for.
    series(&mut t, |s, app| s.start(app, "theirs"));
    assert!(!its(&t).runs());

    plays(&t.window.hands.app, false);
    let why = prepared(&mut t, MINE).expect("none");
    assert!(why.starts_with("No line of this deck's playbook is checked yet"), "{why}");
    webs(&mut t.window.hands.app, r#"{"deckId":"mine","mine":true}"#);
    let why = prepared(&mut t, MINE).expect("none");
    assert!(why.starts_with("The deck is in no web with other decks"), "{why}");
}

#[test]
fn a_run_stopped_is_never_judged_and_one_played_out_is_kept_with_its_version() {
    let mut t = desk();
    assert_eq!(prepared(&mut t, MINE), None);
    series(&mut t, |s, app| s.start(app, MINE));
    assert!(its(&t).runs());
    let plan = its(&t).plan.clone().expect("a plan");
    let other = series(&mut t, |s, app| s.start_declared(app, MINE, plan.clone()));
    assert_eq!(other, Err("a series is already playing on this desk".into()));
    // Heavy Swarm turned off leaves the person's run playing.
    series(&mut t, |s, _| s.stop_declared());
    assert!(its(&t).runs());
    series(&mut t, |s, _| s.stop());
    until(&mut t, "its stop", |t| !its(t).runs());
    let why = its(&t).problem.clone().expect("why");
    assert!(why.starts_with("Stopped before every deal was played") && its(&t).verdict.is_none(), "{why}");
    assert_eq!(reads(&t.window.hands.app, &record::path(MINE)), None);

    // One deal, played out by both: with six cards each a game is over in a few turns.
    let app = &mut t.window.hands.app;
    saves(app, MINE, "Mine", 0, ladder::decks()[0].main.len() - 6);
    saves(app, "theirs", "Theirs", 1, ladder::decks()[1].main.len() - 6);
    let mut one = plan;
    one.deals.truncate(1);
    series(&mut t, |s, app| s.start_declared(app, MINE, one)).expect("begun");
    until(&mut t, "its end", |t| !its(t).runs());
    let (verdict, print) = its(&t).declared.clone().expect("what it came to");
    let verdict = verdict.expect("a verdict");
    assert_eq!((verdict.ahead + verdict.behind + verdict.even, its(&t).played), (1, 1));
    let kept = record::read(reads(&t.window.hands.app, &record::path(MINE)).as_deref()).expect("kept");
    assert_eq!((kept.print.as_str(), kept.pass, kept.words.as_str()), (print.as_str(), verdict.pass, &*verdict.words));
    assert_eq!((kept.in_use, record::next(Some(&kept), Some(&print))), (false, 2));
    let words = reads(&t.window.hands.app, "brain/mine/playbook-series.txt").expect("its words");
    assert!(words.starts_with(&format!("{}\n", verdict.words)), "{words}");
}

#[test]
fn the_table_reads_the_lines_on_the_persons_switch_alone() {
    let mut t = desk();
    let app = &mut t.window.hands.app;
    assert_eq!(playbook_series::set_use(app, MINE, true), Err("No run has been judged for this deck.".into()));
    let stored = decks::by_id(app.library.as_ref().unwrap(), MINE).unwrap().unwrap().entry.deck;
    let pool = app.builder.cards.clone();
    let print = neue_core::ai::evidence::ledger::fingerprint(&stored, Some(&|id| pool.by_id(id)));
    let keep = |app: &App, pass: bool| {
        writes(app, &record::path(MINE), &record::write(&record::after(None, MINE, &print, pass, "words", 5)));
    };
    keep(app, false);
    assert!(playbook_series::set_use(app, MINE, true).expect_err("no pass").contains("did not pass"));
    keep(app, true);
    playbook_series::set_use(app, MINE, true).expect("offered");
    assert!(playbook_series::record_of(app, MINE).expect("kept").in_use);
    playbook_series::set_use(app, MINE, false).expect("turned off");
    assert!(!playbook_series::record_of(app, MINE).expect("kept").in_use);
    playbook_series::set_use(app, MINE, true).expect("offered");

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
    until(&mut t, "its turn", |t| playbook_series::record_of(&t.window.hands.app, MINE).is_some_and(|r| !r.in_use));
    assert!(!playbook_series::record_of(&t.window.hands.app, MINE).expect("kept").in_use, "withdrawn");
    let said = t.window.hands.app.notes.said().map(|n| n.words().to_string()).unwrap_or_default();
    assert!(said.contains("Use it at the table") && said.contains("changed"), "{said:?}");
}
