//! The finished duels' results: one a duel, under its own id, written as it ends and taken back with the end; what the library
//! counts of them; and the practice game Prep keeps.

use neue_pages_common as common;

use common::table::{MOMENT, Table, header};
use neue_core::duel::action::{self, DuelAction};
use neue_core::duel::record::duel_results::{self, DuelResult};
use neue_pages::builder::Form;
use neue_pages::pages::duel::records::Records;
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
    t.duels(|d, app| d.redo(app));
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
    t.duels(|d, _| assert!(d.open_replay(&format!("r{MOMENT}"), Some(0))));
    assert_eq!(files(&t), ["made-up.json"], "a replay on the table ends nothing");
    t.duels(|d, app| d.branch(app));
    assert_eq!(files(&t), ["made-up.json"], "the duel branched from stays as it ended");
    concede(&mut t, 1);
    let id = format!("made-up-wr{MOMENT}-0-{MOMENT}");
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
        assert!(t.window.says("chessy"), "her line, where Ai's name stands");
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
    assert_eq!(t.note(), "Logged to Prep: a win for Paper Comet against Tin Harbour");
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
    t.duels(|d, _| d.records = Records::default());
    assert_eq!(results(&mut t), ["L"]);
    // Nor another deck's, looked at from the other chair by an app that knows nothing of it.
    t.duels(|d, app| d.swap(app));
    t.duels(|d, _| d.records = Records::default());
    let whose = |t: &mut Table| games(t).iter().map(|g| (g.deck_id.clone(), g.result.clone())).collect::<Vec<_>>();
    assert_eq!(t.bottom(), 1);
    assert_eq!(whose(&mut t), [(Some("a".to_string()), "L".to_string())]);
    // The note's Undo, on another duel.
    let mut t = known();
    t.duels(|d, app| d.swap(app));
    concede(&mut t, 1);
    assert_eq!(
        t.note(),
        "Logged to Prep: a win for Paper Comet against Tin Harbour",
        "the deck it was dealt as theirs, whichever chair they sit in by then (B1895)"
    );
    t.click("shell:note");
    assert!(games(&mut t).is_empty());
    // Nor does it come back when the app opens on that duel again (B140).
    t.duels(|d, _| d.records = Records::default());
    assert!(games(&mut t).is_empty());
    // An end taken back and come to again is another matter.
    t.duels(|d, app| d.undo(app));
    concede(&mut t, 1);
    assert_eq!(games(&mut t).len(), 1);
}

/// The replay's own first moment played on from, `n` minutes later.
fn what_if(t: &mut Table, n: i64) {
    t.pass(n * 60_000);
    t.duels(|d, app| {
        assert!(d.open_replay(&format!("r{MOMENT}"), None));
        d.branch(app);
    });
}

/// One moment of a replay played on from twice, as one practises it: each what if that ended is a result and a game of its own.
#[test]
fn a_second_what_if_from_the_same_moment_leaves_the_first_ones_result() {
    let mut t = known();
    t.duels(|d, app| assert!(d.save_replay(app, "")));
    for n in 1..=2 {
        what_if(&mut t, 1);
        assert_eq!((files(&t).len(), games(&mut t).len()), (n - 1, n - 1), "one begun takes nothing away");
        concede(&mut t, 1);
        assert_eq!((files(&t).len(), games(&mut t).len()), (n, n));
    }
    // Its own end taken back takes its own result alone.
    t.duels(|d, app| d.undo(app));
    assert_eq!((files(&t).len(), games(&mut t).len()), (1, 1));
    t.duels(|d, app| d.redo(app));
    // Found again as the app opens, it is the same one.
    let kept = files(&t);
    assert!(kept.len() == 2 && t.duels(|d, _| d.close()));
    t.opened_again();
    assert_eq!(files(&t), kept);
}

/// A what if an older version began, still on the table: it is not another for having been opened here.
#[test]
fn a_what_if_of_an_older_version_keeps_the_name_it_has() {
    let mut t = known();
    t.duels(|d, app| assert!(d.save_replay(app, "")));
    what_if(&mut t, 1);
    concede(&mut t, 1);
    assert!(t.duels(|d, _| d.close()));
    // As 1.3.9 leaves it: made when its duel was dealt, for all it says, and its result under the moment alone.
    let duel = folder(&t).parent().expect("the duel's folder").to_path_buf();
    let [named] = files(&t).try_into().expect("one result");
    let at = duel.join("current.json");
    let mut left: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&at).expect("read")).expect("JSON");
    let made = left["header"]["created"].take();
    left["header"]["created"] = (MOMENT - 1).into();
    std::fs::write(&at, left.to_string()).expect("written");
    let old = named.replace(&format!("-{made}.json"), ".json");
    assert_ne!(old, named);
    let text = std::fs::read_to_string(folder(&t).join(&named)).expect("read").replace(&format!("-{made}\""), "\"");
    std::fs::write(folder(&t).join(&old), text.replace(&made.to_string(), &(MOMENT - 1).to_string())).expect("written");
    std::fs::remove_file(folder(&t).join(&named)).expect("removed");
    t.opened_again();
    assert_eq!(files(&t), [old]);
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

/// One deck in both the person's hands is nobody's win, and would count as the deck's loss against itself (B705). With Ai across it
/// is a game like any other.
#[test]
fn a_deck_against_itself_is_a_game_only_with_ai_across() {
    let mirror = |ai: bool| {
        let mut t = known();
        t.window.hands.app.update_settings(|s| {
            s.ai.enabled = ai;
            s.duel.ai_player = "search".into();
            s.duel.ai_plays = ai;
            s.duel.ai_seat = 1;
        });
        let mut dealt = t.duel().game.as_ref().expect("a duel").header.clone();
        dealt.seats[1] = dealt.seats[0].clone();
        t.duels(|d, app| d.start(app, &dealt));
        concede(&mut t, 0);
        (games(&mut t).len(), files(&t).len())
    };
    assert_eq!(mirror(false), (0, 1), "its result is kept all the same");
    assert_eq!(mirror(true), (1, 1));
}

/// Two decks known, and what the person's side of a finished duel tells Prep.
#[test]
fn a_practice_game_says_what_was_played_and_when() {
    use neue_core::ai::evidence::ledger;
    use neue_core::model::card::CardId;
    use neue_core::model::deck::Deck;
    let print = |t: &Table, seat: usize| {
        let cards = &t.window.hands.app.builder.cards;
        let ids = |codes: &[i32]| codes.iter().map(|c| CardId(*c)).collect::<Vec<_>>();
        let seats = &t.duel().game.as_ref().expect("a duel").header.seats;
        let deck = Deck { main: ids(&seats[seat].main), extra: ids(&seats[seat].extra), ..Deck::default() };
        ledger::fingerprint(&deck, Some(&|id| cards.by_id(id)))
    };
    let mut t = known();
    t.pass(1_000);
    concede(&mut t, 1);
    let game = games(&mut t).remove(0);
    assert_eq!((game.at, game.opponent_name.as_str()), (MOMENT + 1_000, "Tin Harbour"));
    assert_eq!(game.deck_print, Some(print(&t, 0)));
    // The search in the first seat: the person is in the other, and the game is one against Ai.
    let mut t = known();
    t.window.hands.app.update_settings(|s| {
        s.ai.enabled = true;
        s.duel.ai_player = "search".into();
        s.duel.ai_plays = true;
        s.duel.ai_seat = 0;
    });
    concede(&mut t, 0);
    let game = games(&mut t).remove(0);
    assert_eq!((game.result.as_str(), game.opponent.as_str(), game.source.as_deref()), ("W", "a", Some("ai")));
    assert_eq!((game.deck_id.as_deref(), &game.deck_print), (Some("b"), &Some(print(&t, 1))));
    // A deck of no list has no print, and a hand never dealt is none.
    let mut t = known();
    let mut header = t.duel().game.as_ref().expect("a duel").header.clone();
    header.id = "listless".into();
    (header.seats[0].main, header.seats[0].extra) = (Vec::new(), Vec::new());
    t.duels(|d, app| d.start(app, &header));
    concede(&mut t, 1);
    let game = games(&mut t).remove(0);
    assert_eq!((game.deck_print, game.opening), (None, None));
    // Nor is a table for one, or one with another player, anybody's practice.
    let mut t = known();
    let mut header = t.duel().game.as_ref().expect("a duel").header.clone();
    (header.id, header.solo) = ("alone".into(), true);
    t.duels(|d, app| d.start(app, &header));
    concede(&mut t, 0);
    assert!(games(&mut t).is_empty());
    let mut t = known();
    t.duels(|d, _| d.net.role = Some(neue_pages::pages::duel::net::Role::Host));
    t.duels(|d, app| d.act(app, &[DuelAction::Concede(action::Concede { seat: 0 })], Some(0)));
    assert!(games(&mut t).is_empty());
}

/// What two sessions of Ai made of a duel is theirs: the table's own reading of it never stands in its place.
#[test]
fn a_match_of_ais_keeps_its_own_record() {
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    let theirs = DuelResult {
        id: "made-up".into(),
        kind: Some(duel_results::AI_VS_AI.into()),
        said: Some("the judge's own".into()),
        ..against_ai(1, "Robin", Some(0))
    };
    put(&t, &theirs);
    let dealt = header(&t.window);
    t.duels(|d, app| d.start(app, &dealt));
    assert_eq!(on_disk(&t, "made-up.json"), theirs, "a duel still going takes nothing back of it");
    concede(&mut t, 0);
    assert_eq!(on_disk(&t, "made-up.json"), theirs);
    assert_eq!(t.duel().records.results, [theirs]);
}

/// One result a duel, whatever its end becomes, and what ended last before what ended first.
#[test]
fn an_end_that_changes_is_still_one_result() {
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    // A winner past the last seat is no result that can be counted; the last seat is.
    put(&t, &against_ai(1, "Robin", Some(2)));
    put(&t, &against_ai(2, "Robin", Some(1)));
    put(&t, &against_ai(4, "Robin", Some(0)));
    put(&t, &against_ai(3, "Robin", Some(1)));
    let dealt = header(&t.window);
    t.duels(|d, app| d.start(app, &dealt));
    t.pass(1_000);
    hurt(&mut t, 0, -8000);
    let ids = |t: &Table| t.duel().records.results.iter().map(|r| r.id.clone()).collect::<Vec<_>>();
    assert_eq!(ids(&t), ["made-up", "d4", "d3", "d2"]);
    assert_eq!(t.duel().records.unread(), 1);
    assert_eq!(on_disk(&t, "made-up.json").winner, Some(1));
    hurt(&mut t, 1, -8000);
    assert_eq!(on_disk(&t, "made-up.json").winner, None, "both at nothing");
    assert_eq!(ids(&t), ["made-up", "d4", "d3", "d2"]);
}

#[test]
fn a_result_the_folder_does_not_take_is_said() {
    let mut t = Table::desk();
    std::fs::write(folder(&t), "a file where the folder goes").expect("written");
    concede(&mut t, 1);
    assert!(t.note().starts_with("The duel's result could not be kept: "), "{}", t.note());
    assert_eq!(t.duel().records.results.len(), 1, "it is counted for as long as the app is open");
}

/// The tallies as they are set: what is counted in ink, the rest quiet, and only the tables there are games for.
#[test]
fn the_tallies_stand_in_their_columns() {
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    let moved = DuelResult { ai: None, ..against_ai(3, "Robin", Some(1)) };
    put(&t, &against_ai(1, "Robin", Some(1)));
    put(&t, &moved);
    t.click("duel:bar:replays");
    assert!(!t.window.says("Ai vs Ai"));
    t.window.is_set(&[("t", "Robin"), ("tq", "Won 1 of 1"), ("l", "Against"), ("l", "Result")]);
    let left = |t: &Table, words: &str| {
        let page = &t.window.hands.page;
        page.readings().into_iter().find(|r| r.value == words).unwrap_or_else(|| panic!("{words}")).exact[0]
    };
    for (head, cell) in [("Against", "Robin"), ("Result", "Won 1 of 1")] {
        assert!((left(&t, head) - left(&t, cell)).abs() < 1.0, "{cell} stands under {head}");
    }
    t.key("escape");
    // Only matches of Ai's own: no table of people, and a name over it still.
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    let mut own = DuelResult { kind: Some(duel_results::AI_VS_AI.into()), ..against_ai(1, "Ai", Some(1)) };
    own.seats[0].player = "ai".into();
    put(&t, &own);
    t.click("duel:bar:replays");
    assert!(t.window.says("Ai vs Ai") && !t.window.says("Against"), "{:?}", t.window.said());
}

/// The app opened again on a duel that had ended: its result is the one written then.
#[test]
fn a_result_keeps_the_day_it_ended() {
    let mut t = Table::desk();
    concede(&mut t, 1);
    let was = std::fs::read_to_string(folder(&t).join("made-up.json")).expect("a result");
    let kept = t.window.hands.app.folder.clone();
    let mut hands = common::hands::Hands::new(Form::Desk, 1920, 1080, 1.0);
    hands.app.folder = kept;
    t.window.hands = hands;
    t.window.go(PageId::Duel);
    t.window.settled();
    assert_eq!(t.duel().game.as_ref().expect("the duel, back").header.id, "made-up");
    assert_eq!(std::fs::read_to_string(folder(&t).join("made-up.json")).expect("a result"), was);
}

/// With the search across the table, the person's side of a finished duel is the near one.
#[test]
fn the_persons_side_is_the_one_ai_does_not_play() {
    let mut t = known();
    t.window.hands.app.update_settings(|s| {
        s.ai.enabled = true;
        s.duel.ai_player = "search".into();
        s.duel.ai_plays = true;
        s.duel.ai_seat = 1;
    });
    concede(&mut t, 1);
    let game = games(&mut t).remove(0);
    assert_eq!((game.deck_id.as_deref(), game.opponent.as_str(), game.result.as_str()), (Some("a"), "b", "W"));
}

/// A game the other side had a hand in is counted with a word that it was.
#[test]
fn a_tally_says_where_a_seat_was_moved_by_the_other_side() {
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    let mut helped = against_ai(1, "Robin", Some(1));
    helped.ai.as_mut().expect("Ai's part").helped = 2;
    put(&t, &helped);
    t.click("duel:bar:replays");
    t.window.is_set(&[("tq", "A seat was moved by the other side at times.")]);
}
