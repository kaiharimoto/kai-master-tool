//! The finished duels' results: one a duel, under its own id, written as it ends and taken back with the end; what the library
//! counts of them; and the practice game Prep keeps.

mod common;

use common::table::{MOMENT, Table, header};
use neue_core::duel::action::{self, DuelAction};
use neue_core::duel::record::duel_results::{self, DuelResult};
use neue_pages::builder::Form;
use neue_pages::prep::Prep;
use neue_pages::shell::PageId;

fn folder(t: &Table) -> std::path::PathBuf {
    t.window.dir.path().join("data").join("duel").join("records")
}

fn files(t: &Table) -> Vec<String> {
    let there = std::fs::read_dir(folder(t)).map(|d| d.map(|e| e.expect("a file").file_name()));
    let mut names: Vec<String> = there.into_iter().flatten().map(|n| n.to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

fn on_disk(t: &Table, name: &str) -> DuelResult {
    let text = std::fs::read_to_string(folder(t).join(name)).expect("the result's file");
    duel_results::decode(&text).expect("a result")
}

fn hurt(t: &mut Table, seat: i32, delta: i32) {
    t.duels(|d, app| d.act(app, &[DuelAction::Lp(action::Lp { seat, delta, set: None })], Some(seat)));
}

fn concede(t: &mut Table, seat: i32) {
    t.duels(|d, app| d.act(app, &[DuelAction::Concede(action::Concede { seat })], Some(seat)));
}

#[test]
fn a_finished_duel_leaves_its_result_once_and_undo_takes_it_back() {
    let mut t = Table::desk();
    hurt(&mut t, 1, -3000);
    assert!(files(&t).is_empty(), "nothing while it is played");
    concede(&mut t, 1);
    assert_eq!(files(&t), ["made-up.json"]);
    let r = on_disk(&t, "made-up.json");
    assert_eq!(
        (r.id.as_str(), r.duel.as_str(), r.winner, r.ended, r.what_if),
        ("made-up", "made-up", Some(0), MOMENT, false)
    );
    assert_eq!(r.how, duel_results::CONCEDE);
    // The same end looked at again is not written again, whatever is said across the table after it.
    let path = folder(&t).join("made-up.json");
    std::fs::write(&path, "kept by the test").expect("written");
    t.pass(1_000);
    t.duels(|d, app| d.say(app, "Well played"));
    t.window.go(PageId::Decks);
    t.window.go(PageId::Duel);
    assert_eq!(std::fs::read_to_string(&path).expect("there"), "kept by the test");
    t.duels(|d, app| d.undo(app));
    assert!(files(&t).is_empty(), "the end taken back, the result goes");
    assert!(t.duel().records.results.is_empty());
    t.duels(|d, _| d.redo());
    assert_eq!(on_disk(&t, "made-up.json").winner, Some(0), "and comes with it again");
    // Ended otherwise, it is another result under the same id.
    t.duels(|d, app| d.undo(app));
    hurt(&mut t, 0, -8000);
    let r = on_disk(&t, "made-up.json");
    assert_eq!((r.winner, r.how.as_str()), (Some(1), duel_results::LP));
    assert_eq!(t.duel().records.results.len(), 1);
}

#[test]
fn a_what_if_is_kept_under_an_id_of_its_own_and_marked() {
    let mut t = Table::desk();
    concede(&mut t, 0);
    t.duels(|d, app| assert!(d.save_replay(app, "")));
    t.duels(|d, app| assert!(d.open_replay(app, &format!("r{MOMENT}"), Some(0))));
    assert_eq!(files(&t), ["made-up.json"], "a replay on the table ends nothing");
    t.duels(|d, _| d.branch());
    assert_eq!(files(&t), ["made-up.json"], "the duel branched from stays as it ended");
    concede(&mut t, 1);
    let id = format!("made-up-wr{MOMENT}-0");
    assert_eq!(files(&t), [format!("{id}.json"), "made-up.json".into()]);
    let r = on_disk(&t, &format!("{id}.json"));
    assert!(r.what_if && r.winner == Some(0) && r.id == id);
    assert_eq!(on_disk(&t, "made-up.json").winner, Some(1));
}

/// A record as the app writes one, of a duel against Ai.
fn against_ai(n: i64, person: &str, winner: Option<i32>) -> DuelResult {
    let text = format!(
        r#"{{"id": "d{n}", "duel": "d{n}", "ended": {}, "first": 1, "firstBy": "roll", "eyes": "seat", "ai": {{}},
            "seats": [{{"name": "{person}", "player": "person"}}, {{"name": "Ai", "player": "ai"}}]}}"#,
        MOMENT + n
    );
    DuelResult { winner, ..duel_results::decode(&text).expect("a result") }
}

fn put(t: &Table, r: &DuelResult) {
    std::fs::create_dir_all(folder(t)).expect("a folder");
    let path = t.window.dir.path().join("data").join("duel").join(duel_results::path(&r.id));
    std::fs::write(path, duel_results::encode(r)).expect("written");
}

#[test]
fn the_library_counts_the_duels_against_ai() {
    for (form, size, density) in [(Form::Desk, (1920, 1080), 1.0), (Form::Phone { tall: true }, (1080, 2400), 2.625)] {
        let mut t = Table::bare(form, size, density);
        for (n, winner) in [Some(1), Some(1), Some(0), None].into_iter().enumerate() {
            put(&t, &against_ai(i64::try_from(n).expect("a few"), "Robin", winner));
        }
        t.click("duel:bar:replays");
        if form.phone() {
            assert!(t.window.says("Against people"), "{:?}", t.window.said());
            assert!(t.window.mentions("Ai won 2 of 4 against Robin, 1 drawn."), "{:?}", t.window.said());
        } else {
            for words in ["Against", "Result", "Ai saw", "They saw", "First", "Robin", "Won 2 of 4, 1 drawn"] {
                assert!(t.window.says(words), "{words:?} in {:?}", t.window.said());
            }
        }
        t.key("escape");
        t.window.hands.app.update_settings(|s| s.ai.persona = "chessy".into());
        t.click("duel:bar:replays");
        assert!(t.window.says("Chessy"));
    }
}

#[test]
fn a_result_that_cannot_be_read_is_left_and_never_written_over() {
    let mut t = Table::desk();
    std::fs::create_dir_all(folder(&t)).expect("a folder");
    // One from a later build, for this very duel; and one whose winner is no seat of it.
    std::fs::write(folder(&t).join("made-up.json"), "[\"a later shape\"]").expect("written");
    let lost = DuelResult { kind: Some(duel_results::AI_VS_AI.into()), ..against_ai(7, "Robin", Some(5)) };
    put(&t, &lost);
    // The app opened again over the folder.
    let folder_of = t.window.hands.app.folder.clone();
    let mut hands = common::hands::Hands::new(Form::Desk, 1920, 1080, 1.0);
    hands.app.folder = folder_of;
    t.window.hands = hands;
    t.window.go(PageId::Duel);
    concede(&mut t, 1);
    assert_eq!(std::fs::read_to_string(folder(&t).join("made-up.json")).expect("there"), "[\"a later shape\"]");
    assert!(t.note().starts_with("This duel's result is not kept"), "{}", t.note());
    t.window.hands.app.notes = neue_pages::shell::Notes::default();
    t.click("duel:bar:replays");
    let words = "Some results in duel/records cannot be read by this version (2). Each file is left as it is.";
    assert!(t.window.says(words), "{:?}", t.window.said());
}

/// The table with a deck known on each side.
fn known() -> Table {
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    let mut dealt = header(&t.window);
    for (seat, (id, name)) in dealt.seats.iter_mut().zip([("a", "Paper Comet"), ("b", "Tin Harbour")]) {
        (seat.deck_id, seat.deck_name) = (Some(id.into()), name.into());
    }
    t.duels(|d, app| d.start(app, &dealt));
    t
}

fn games(t: &mut Table) -> Vec<neue_core::stored::generated::TestGame> {
    t.window.hands.app.with(|prep: &mut Prep, _| prep.doc().games.clone())
}

#[test]
fn a_duel_between_known_decks_is_a_practice_game_on_prep_once_and_undo_takes_it_out() {
    let mut t = known();
    concede(&mut t, 1);
    assert_eq!(t.note(), "Logged to Prep: a win against Tin Harbour");
    let logged = games(&mut t);
    let [game] = logged.as_slice() else { panic!("one game: {logged:?}") };
    assert_eq!((game.opponent.as_str(), game.deck_id.as_deref(), game.result.as_str()), ("b", Some("a"), "W"));
    assert_eq!((game.source.as_deref(), game.note.as_str()), (Some("self"), "From the Duel page, turn 1"));
    assert_eq!(game.opening.as_ref().map(Vec::len), Some(5));
    // Undone it is no game; and conceded by the other seat, the same duel's one game says so.
    t.duels(|d, app| d.undo(app));
    assert!(games(&mut t).is_empty());
    concede(&mut t, 0);
    let results = |t: &mut Table| games(t).iter().map(|g| g.result.clone()).collect::<Vec<_>>();
    assert_eq!(results(&mut t), ["L"]);
    // Still on the table when the page comes up afresh, it is not another.
    t.duels(|d, _| d.records = neue_pages::pages::duel::records::Records::default());
    assert_eq!(results(&mut t), ["L"]);
    // Nor another deck's, looked at from the other chair by an app that knows nothing of it.
    t.duels(|d, app| d.swap(app));
    t.duels(|d, _| d.records = neue_pages::pages::duel::records::Records::default());
    let whose = |t: &mut Table| games(t).iter().map(|g| (g.deck_id.clone(), g.result.clone())).collect::<Vec<_>>();
    assert_eq!(t.bottom(), 1);
    assert_eq!(whose(&mut t), [(Some("a".to_string()), "L".to_string())]);
    // The note's Undo, on another duel.
    let mut t = known();
    t.duels(|d, app| d.swap(app));
    concede(&mut t, 1);
    assert_eq!(t.note(), "Logged to Prep: a loss against Paper Comet", "from the chair the person sits in");
    t.click("shell:note");
    assert!(games(&mut t).is_empty());
}

#[test]
fn nothing_is_logged_of_a_table_for_one_an_unknown_deck_or_with_the_setting_off() {
    let mut t = Table::desk();
    concede(&mut t, 1);
    assert!(games(&mut t).is_empty(), "a deck of no library");
    let mut t = known();
    t.window.hands.app.update_settings(|s| s.duel.log_games = false);
    concede(&mut t, 1);
    assert!(games(&mut t).is_empty());
    assert_eq!(files(&t), ["made-up.json"], "its result is kept all the same");
}
