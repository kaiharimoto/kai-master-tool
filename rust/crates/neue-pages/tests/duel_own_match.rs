//! A match at one table (IMPROVEMENTS 105): the next game where a duel on this screen ends, each deck sided by its plan for the other,
//! the score kept, and each game on Prep with its number.

use neue_pages_common as common;

use common::table::{MOMENT, Table};
use neue_core::duel::action::{self, DuelAction};
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use neue_core::siding::deck_siding::{self, DeckSiding, Matchup, SidePlan};
use neue_core::stored::generated::TestGame;
use neue_pages::prep::Prep;
use neue_pages::shell::PageId;
use neue_specimen::picture::Picture;

const NAMES: [&str; 2] = ["Tin Harbour", "Lantern Parade"];

/// Two decks of the library with a Side Deck each, sat down at one table by New duel; the first has a plan for the second, going second.
fn seated(mut t: Table) -> (Table, [Deck; 2], SidePlan) {
    let app = &mut t.window.hands.app;
    app.update_settings(|s| (s.duel.log_games, s.duel.opening_roll) = (true, false));
    let one = app.builder.deck.clone();
    let spare: Vec<CardId> = app.builder.cards.cards().iter().filter(|c| !c.is_extra_deck()).map(|c| c.id).collect();
    let spare: Vec<CardId> = spare.into_iter().filter(|id| !one.main.contains(id)).collect();
    let mut decks = [one.clone(), one];
    (decks[0].side, decks[1].side) = (spare[..3].to_vec(), spare[3..6].to_vec());
    let main = &mut decks[1].main;
    main.swap(0, 5);
    let plan = SidePlan { out: decks[0].main[..2].to_vec(), into: decks[0].side[..2].to_vec(), ..SidePlan::default() };
    let library = app.library.as_deref().expect("a library");
    let river = Matchup { id: "r".into(), name: "River Clock".into(), first: plan.clone(), ..Matchup::default() };
    let across = Matchup {
        id: "m".into(),
        name: NAMES[1].into(),
        deck_id: Some("d1".into()),
        second: plan.clone(),
        ..Matchup::default()
    };
    let siding = deck_siding::write(None, &DeckSiding { matchups: vec![river, across] });
    for (i, siding) in [siding, None].into_iter().enumerate() {
        neue_store::decks::save(library, &format!("d{i}"), NAMES[i], &decks[i], siding.as_ref(), "", 1).expect("kept");
    }
    app.update_settings(|s| (s.duel.deck_id, s.duel.opponent_deck_id) = (Some("d0".into()), Some("d1".into())));
    t.click("duel:bar:new");
    // New duel begins with the deck in the builder.
    t.click("duel:setup:mine");
    t.choose(NAMES[0]);
    t.click("duel:setup:deal");
    t.still();
    assert_eq!(t.duel().game.as_ref().expect("dealt").header.seats[1].deck_name, NAMES[1]);
    (t, decks, plan)
}

fn table() -> Table {
    Table::bare(neue_pages::builder::Form::Desk, (1920, 1080), 1.0)
}

fn loses(t: &mut Table, seat: i32) {
    t.duels(|d, app| assert!(d.act(app, &[DuelAction::Concede(action::Concede { seat })], Some(seat))));
    t.click("duel:bar:table");
    t.key("escape");
}

fn main_of(t: &Table, seat: usize) -> Vec<CardId> {
    let mut main: Vec<_> =
        t.duel().game.as_ref().expect("a game").header.seats[seat].main.iter().map(|c| CardId(*c)).collect();
    main.sort_unstable();
    main
}

fn sorted(mut ids: Vec<CardId>) -> Vec<CardId> {
    ids.sort_unstable();
    ids
}

fn sided(deck: &Deck, plan: &SidePlan) -> Vec<CardId> {
    let mut main = deck.main.clone();
    for out in &plan.out {
        main.remove(main.iter().position(|id| id == out).expect("there"));
    }
    main.extend(&plan.into);
    sorted(main)
}

fn practised(t: &mut Table) -> Vec<TestGame> {
    t.window.hands.app.with(|prep: &mut Prep, _| prep.doc().games.clone())
}

#[test]
fn a_match_is_played_at_one_table() {
    let (mut t, decks, plan) = seated(table());
    assert!(!t.window.has("duel:match:next"));
    loses(&mut t, 1);
    assert!(t.window.says("1\u{2013}0 to Player 1, game 2 of 3"), "{:?}", t.window.said());
    assert!(t.window.says("Player 2 chooses who goes first") && t.window.says("Player 2 first"));
    // The loser goes first, so the first deck's plan for going second is laid out as its board opens; the other matchup's is not offered.
    t.click("duel:match:side");
    assert!(t.window.says("Side for game 2") && t.window.says("Lantern Parade, going second"), "{:?}", t.window.said());
    assert!(!t.window.mentions("River Clock") && t.window.says("2 out \u{b7} 2 in"));
    // The other deck, by hand: a card out and none in is not dealt, and whose it is is said.
    t.click("duel:match:seat:1");
    assert!(t.window.says("No changes") && !t.window.mentions("Lantern Parade, going"));
    t.click("lounge:pile:0:0");
    assert!(t.window.why_not("lounge:side:done").is_some_and(|why| why.starts_with("Player 2: Side card for card")));
    t.click("lounge:pile:2:0");
    let (out, into) = (decks[1].main[0], decks[1].side[0]);
    t.click("lounge:side:done");
    t.still();
    assert_eq!((t.state().active, t.state().turn, t.state().conceded), (1, 1, None));
    assert_eq!(main_of(&t, 0), sided(&decks[0], &plan));
    assert_eq!(main_of(&t, 1), sided(&decks[1], &SidePlan { out: vec![out], into: vec![into], ..SidePlan::default() }));
    assert!(t.window.says("1\u{2013}0 to Player 1, game 2 of 3"), "it stands by the table while it is played");

    // The other way round, and who chooses lets the other begin.
    loses(&mut t, 0);
    assert!(
        t.window.says("1\u{2013}1, game 3 of 3")
            && t.window.says("Player 1's deck is sided: 2 out, 2 in, by its plan for going second")
    );
    t.click("duel:match:first:1");
    // What was sided by hand is what the board opens on, and no plan again.
    t.click("duel:match:side");
    t.click("lounge:side:undo");
    t.key("escape");
    t.click("duel:match:side");
    assert!(t.window.says("No changes"), "{:?}", t.window.said());
    t.click("duel:siding:plan:0");
    t.key("escape");
    t.click("duel:match:next");
    t.still();
    assert_eq!((t.state().active, main_of(&t, 0)), (1, sided(&decks[0], &plan)));
    loses(&mut t, 1);
    assert!(t.window.says("Player 1 won the match 2\u{2013}1") && !t.window.has("duel:match:side"));
    let games = practised(&mut t);
    let of = |g: &TestGame| (g.game, g.result.clone(), g.turn.clone(), g.opponent.clone());
    let row = |n: i32, result: &str, turn: &str| (n, result.to_string(), turn.to_string(), "d1".to_string());
    assert_eq!(
        games.iter().map(of).collect::<Vec<_>>(),
        [row(1, "W", "FIRST"), row(2, "L", "SECOND"), row(3, "W", "SECOND")]
    );
    let brought = games[0].deck_print.clone().expect("a print");
    assert!(
        games.iter().all(|g| g.deck_print.as_ref() == Some(&brought)),
        "each of the deck that was brought, sided or not"
    );
    // Another match, with the decks as they were brought.
    t.click("duel:match:next");
    t.still();
    assert_eq!((main_of(&t, 0), main_of(&t, 1)), (sorted(decks[0].main.clone()), sorted(decks[1].main.clone())));
    assert!(!t.window.mentions("of 3"));
    loses(&mut t, 0);
    assert_eq!(practised(&mut t).last().map(|g| g.game), Some(1));
    // Nothing of the match before: neither what was sided, nor who was let begin.
    assert!(!t.window.mentions("deck is sided") && t.window.says("Player 1 chooses who goes first"));
    t.click("duel:match:next");
    t.still();
    assert_eq!(t.state().active, 0);
}

/// The deck open in the builder is sided as it stands there, saved or not; and a move that is nobody's hand, as Ai's, ends a duel like
/// any other.
#[test]
fn the_builders_deck_is_the_one_it_holds() {
    let (mut t, decks, _) = seated(table());
    let builder = &mut t.window.hands.app.builder;
    (builder.deck_id, builder.deck) =
        (Some("d0".into()), Deck { side: decks[0].side[..1].to_vec(), ..decks[0].clone() });
    t.window.hands.app.with(|d: &mut neue_pages::pages::duel::duels::Duels, app| {
        assert!(d.act(app, &[DuelAction::Concede(action::Concede { seat: 0 })], Some(0)));
    });
    t.window.hands.dispatch(neue_pages::desk::Input::Tick);
    assert!(t.window.has("duel:match:next"));
    t.click("duel:match:side");
    assert!(t.window.has("lounge:pile:2:0") && !t.window.has("lounge:pile:2:1"), "one card in its Side Deck");
}

/// An end undone is no end: the duel goes on, and the score is what the table says when it ends again.
#[test]
fn an_end_undone_is_not_counted() {
    let (mut t, ..) = seated(table());
    loses(&mut t, 1);
    t.click("duel:bar:undo");
    assert!(!t.window.has("duel:match:next") && !t.window.mentions("of 3") && practised(&mut t).is_empty());
    loses(&mut t, 0);
    assert!(t.window.says("1\u{2013}0 to Player 2, game 2 of 3"));
    assert_eq!(practised(&mut t).len(), 1);
    // An app that starts again finds the duel over, and the next game with it.
    t.opened_again();
    t.window.hands.dispatch(neue_pages::desk::Input::Tick);
    t.still();
    assert!(
        t.window.has("duel:match:next") && t.window.says("1\u{2013}0 to Player 2, game 2 of 3"),
        "{:?}",
        t.window.said()
    );
}

/// What the loser chose goes with an end that is undone: when the other player loses instead, they begin with a choice of their own.
#[test]
fn a_choice_goes_with_the_end_it_was_made_at() {
    let (mut t, ..) = seated(table());
    loses(&mut t, 1);
    t.click("duel:match:first:1");
    t.click("duel:bar:undo");
    loses(&mut t, 0);
    assert!(t.window.says("Player 1 chooses who goes first"));
    t.click("duel:match:next");
    t.still();
    assert_eq!(t.state().active, 0, "whoever lost goes first until they say otherwise");
}

/// Where there is no match to go on with, none is offered: one player's table, a branch of a replay, a table that was somebody else's too.
#[test]
fn no_next_game_where_there_is_none() {
    let (mut t, ..) = seated(table());
    loses(&mut t, 1);
    t.duels(|d, app| assert!(d.save_replay(app, "")));
    t.duels(|d, _| assert!(d.open_replay(&format!("r{MOMENT}"), Some(0))));
    t.duels(|d, app| d.branch(app));
    loses(&mut t, 0);
    assert!(!t.window.has("duel:match:next"), "what might have been");
    let mut header = t.duel().game.as_ref().expect("a game").header.clone();
    header.id = "n1800000000005".into();
    t.duels(|d, app| d.start(app, &header));
    loses(&mut t, 1);
    assert!(!t.window.has("duel:match:next"), "a duel two devices played");
    (header.id, header.solo) = ("d5".into(), true);
    t.duels(|d, app| d.start(app, &header));
    t.played("lp -8000");
    assert!(!t.window.has("duel:match:next"), "one player's table");
}

/// A deck changed in the library since it was dealt is played on with, and has nothing to side.
#[test]
fn a_deck_that_is_no_longer_there_is_played_on_with() {
    let (mut t, decks, _) = seated(table());
    for i in 0..2 {
        let library = t.window.hands.app.library.as_deref().expect("a library");
        let other = Deck { main: decks[i].main[1..].to_vec(), ..decks[i].clone() };
        neue_store::decks::save(library, &format!("d{i}"), NAMES[i], &other, None, "", 2).expect("kept");
    }
    loses(&mut t, 1);
    assert!(t.window.has("duel:match:next") && !t.window.has("duel:match:side"));
    t.click("duel:match:next");
    t.still();
    assert_eq!((t.state().active, main_of(&t, 0)), (1, sorted(decks[0].main.clone())));
}

/// On a phone the board's own way on stays on the screen, and so do the presses under who won.
#[test]
fn a_match_is_played_on_a_phone() {
    let phone = Table::bare(neue_pages::builder::Form::Phone { tall: true }, (1080, 2400), 2.625);
    let (mut t, decks, plan) = seated(phone);
    loses(&mut t, 1);
    for name in ["duel:match:first:0", "duel:match:first:1", "duel:match:side", "duel:match:next"] {
        let at = t.window.hands.page.press_at(name).expect(name);
        assert!(at[0] >= 0.0 && at[2] <= 1080.0 && at[3] <= 2400.0, "{name} on the screen: {at:?}");
    }
    t.click("duel:match:side");
    t.click("lounge:side:done");
    t.still();
    assert_eq!(t.window.hands.shell.page(), PageId::Duel);
    assert_eq!((t.state().active, main_of(&t, 0)), (1, sided(&decks[0], &plan)));
}

/// What a person sees of it on both forms, over the made-up cards, written where `NEUE_SHOTS_OUT` says.
#[test]
fn a_match_at_one_table_as_it_is_seen() {
    fn seen(t: Table, size: (i32, i32), form: &str) {
        let (mut t, ..) = seated(t);
        loses(&mut t, 1);
        for (press, name) in [(None, "between"), (Some("duel:match:side"), "siding")] {
            if let Some(press) = press {
                t.click(press);
            }
            t.still();
            let page = &mut t.window.hands.page;
            let pixels = common::window::painted(size, |canvas| page.paint(canvas));
            assert!(pixels.as_chunks::<4>().0.iter().collect::<std::collections::HashSet<_>>().len() > 100);
            if let Ok(out) = std::env::var("NEUE_SHOTS_OUT") {
                let picture = Picture::new(size.0.unsigned_abs(), size.1.unsigned_abs(), pixels).expect("a picture");
                let to = std::path::Path::new(&out).join(format!("one-table-{name}-{form}.png"));
                std::fs::write(to, picture.encode().expect("a PNG")).expect("written");
            }
        }
    }
    let phone = (1080, 2400);
    seen(table(), (1920, 1080), "desk");
    seen(Table::bare(neue_pages::builder::Form::Phone { tall: true }, phone, 2.625), phone, "phone");
}

/// The first deck with a plan for each turn; how it stands, and whose main it is dealt.
fn with_both_plans() -> (Table, [Deck; 2], [SidePlan; 2]) {
    let (t, decks, second) = seated(table());
    let first =
        SidePlan { out: decks[0].main[3..4].to_vec(), into: decks[0].side[2..].to_vec(), ..SidePlan::default() };
    let across = Matchup {
        id: "m".into(),
        name: NAMES[1].into(),
        deck_id: Some("d1".into()),
        first: first.clone(),
        second: second.clone(),
        ..Matchup::default()
    };
    let siding = deck_siding::write(None, &DeckSiding { matchups: vec![across] });
    let library = t.window.hands.app.library.as_deref().expect("a library");
    neue_store::decks::save(library, "d0", NAMES[0], &decks[0], siding.as_ref(), "", 2).expect("kept");
    (t, decks, [first, second])
}

/// A plan laid out is for a turn: whoever goes the other way round gets the plan for that, as it is chosen and as the next game ends.
#[test]
fn a_plan_follows_the_turn_it_is_for() {
    let (mut t, decks, plans) = with_both_plans();
    loses(&mut t, 1);
    assert!(t.window.says("Player 1's deck has a plan for going second here"), "{:?}", t.window.said());
    t.click("duel:match:side");
    t.key("escape");
    assert!(
        t.window.says("Player 1's deck is sided: 2 out, 2 in, by its plan for going second"),
        "{:?}",
        t.window.said()
    );
    t.click("duel:match:first:1");
    assert!(
        t.window.says("Player 1's deck is sided: 1 out, 1 in, by its plan for going first"),
        "{:?}",
        t.window.said()
    );
    t.click("duel:match:next");
    t.still();
    assert_eq!((t.state().active, main_of(&t, 0)), (0, sided(&decks[0], &plans[0])));
    // Into the third the same way, with nothing pressed: who lost goes first, and that is the other player.
    loses(&mut t, 1);
    t.click("duel:match:next");
    t.still();
    // That was the match; the second one again, and a deck changed by hand since is left alone.
    assert!(!t.window.mentions("of 3"));
    loses(&mut t, 1);
    assert!(t.window.says("Player 1's deck has a plan for going second here") && !t.window.mentions("is sided"));
    t.click("duel:match:side");
    t.click("lounge:pile:0:9");
    t.click("lounge:pile:2:0");
    t.key("escape");
    let hand =
        |t: &Table| t.window.said().iter().any(|w| w.starts_with("Player 1's deck is sided") && !w.contains("plan"));
    assert!(hand(&t));
    t.click("duel:match:first:1");
    assert!(hand(&t));
}

/// As a game ends the next one's turn is another, and the plan with it; one pressed for the other turn on purpose stays.
#[test]
fn a_plan_pressed_on_purpose_stays() {
    let (mut t, decks, plans) = with_both_plans();
    loses(&mut t, 1);
    t.click("duel:match:side");
    t.click("lounge:side:done");
    t.still();
    assert_eq!(main_of(&t, 0), sided(&decks[0], &plans[1]));
    loses(&mut t, 0);
    assert!(
        t.window.says("Player 1's deck is sided: 1 out, 1 in, by its plan for going first"),
        "{:?}",
        t.window.said()
    );
    t.click("duel:match:side");
    t.click("duel:siding:plan:1");
    t.key("escape");
    for way in ["1", "0"] {
        t.click(&format!("duel:match:first:{way}"));
        assert!(t.window.says("Player 1's deck is sided: 2 out, 2 in, by its plan for going second"), "{way}");
    }
}

/// A duel with one seat in it, as a table of long ago may have, has no match, and ends as it did.
#[test]
fn a_duel_of_one_seat_ends_quietly() {
    let mut t = Table::desk();
    let mut header = t.duel().game.as_ref().expect("a game").header.clone();
    header.seats.truncate(1);
    header.id = "alone".into();
    t.duels(|d, app| d.start(app, &header));
    loses(&mut t, 0);
    t.window.hands.dispatch(neue_pages::desk::Input::Tick);
    t.still();
    assert!(t.window.mentions("conceded") && !t.window.has("duel:match:next"), "{:?}", t.window.said());
}

// ---- one match, each way it is written down -------------------------------------------------------------------------------

/// The match of [`a_match_is_played_at_one_table`]: Tin Harbour wins 2-1, sided for games 2 and 3. Its decks are in a web, and Prep's event
/// is for it.
fn two_one() -> Table {
    use neue_core::stored::generated::{DeckWeb, PrepEvent, WebEntry};
    use neue_pages::webs::Webs;
    let (mut t, ..) = seated(Table::bare(neue_pages::builder::Form::Desk, (1920, 4000), 1.0));
    loses(&mut t, 1);
    t.click("duel:match:side");
    t.click("lounge:side:done");
    t.still();
    loses(&mut t, 0);
    t.click("duel:match:first:1");
    t.click("duel:match:next");
    t.still();
    loses(&mut t, 1);
    let app = &mut t.window.hands.app;
    let entry =
        |id: &str, share| WebEntry { deck_id: id.into(), mine: share == 0, share: Some(share), share_source: None };
    let entries = vec![entry("d0", 0), entry("d1", 100)];
    let web =
        DeckWeb { id: "w".into(), name: "The room".into(), notes: String::new(), entries, updated_at_epoch_ms: 1 };
    app.with(|webs: &mut Webs, app| (webs.adopt(app, web), webs.reread(app)));
    app.with(|prep: &mut Prep, app| {
        let mut doc = prep.doc().clone();
        let mut event: PrepEvent = neue_core::kotlinx::constant(r#"{"id":"e","name":"Regional","date":"2027-02-01"}"#);
        (event.web_id, event.deck_id) = (Some("w".into()), Some("d0".into()));
        (doc.events, doc.active) = (vec![event], Some("e".into()));
        prep.commit(app, doc, false);
    });
    t
}

/// The records of the match written over as `change` has them, a moment old.
fn records(t: &Table, change: impl Fn(&mut neue_core::duel::record::duel_results::DuelResult)) {
    use neue_core::duel::record::duel_results;
    let root = t.window.hands.app.folder.clone().expect("a folder");
    for (i, file) in (0_i64..).zip(root.files("duel/records").expect("listed")) {
        let text = String::from_utf8(root.read(&file).expect("read")).expect("words");
        let mut r = duel_results::decode(&text).expect("a record");
        change(&mut r);
        r.ended = neue_pages::library::now() - 100_000 + i;
        root.write(&file, duel_results::encode(&r).as_bytes()).expect("written");
    }
}

fn counted(t: &mut Table) -> Vec<TestGame> {
    t.window.hands.app.with(|prep: &mut Prep, app| {
        prep.look_again();
        prep.read_ledger(app, Some("d0"), None).games
    })
}

/// A match in the Lounge is games 1, 2 and 3 of the deck that was brought, as it is when it is written down by hand.
#[test]
fn a_match_in_the_lounge_has_its_games_by_number_and_by_the_deck_brought() {
    let mut t = two_one();
    t.window.hands.app.with(|prep: &mut Prep, app| {
        let doc = neue_core::stored::generated::PrepDoc { games: Vec::new(), ..prep.doc().clone() };
        prep.commit(app, doc, false);
    });
    // As the Lounge's host keeps one: the same record, and no library but the person's own.
    records(&t, |r| {
        r.kind = Some("lounge".into());
        (r.seats[0].player, r.seats[1].player, r.seats[1].deck_id) = ("person".into(), "guest".into(), None);
    });
    let games = counted(&mut t);
    assert_eq!(games.len(), 3);
    let same = games.iter().all(|g| g.deck_print == games[0].deck_print);
    assert_eq!((games.iter().map(|g| g.game).collect::<Vec<_>>(), same), (vec![1, 2, 3], true));
}

/// Games with one person at both seats are beside the people's on Prep, and so they are on a slide and in Ai World.
#[test]
fn what_prep_does_not_count_is_on_no_slide() {
    let mut t = two_one();
    assert!(counted(&mut t).is_empty(), "Prep counts none of them");
    let app = &mut t.window.hands.app;
    let (rows, _) = neue_pages::present::module_data::practice(app, Some("d0"), Some(NAMES[0]));
    assert_eq!(rows.iter().map(|r| r.games).sum::<i32>(), 0);
}

/// What the Lounge keeps of a match counts wherever Prep counts it: on a slide, in what Ai reads of Prep and as the call of a
/// round after it. With both seats one person's it counts in none of them.
#[test]
fn every_page_counts_the_games_prep_counts() {
    let mut t = two_one();
    for lounge in [false, true] {
        if lounge {
            t.window.hands.app.with(|prep: &mut Prep, app| {
                let doc = neue_core::stored::generated::PrepDoc { games: Vec::new(), ..prep.doc().clone() };
                prep.commit(app, doc, false);
            });
            records(&t, |r| {
                r.kind = Some("lounge".into());
                (r.seats[0].player, r.seats[1].player, r.seats[1].deck_id) = ("person".into(), "guest".into(), None);
            });
        }
        let n = if lounge { 3 } else { 0 };
        assert_eq!(counted(&mut t).len(), n);
        let app = &mut t.window.hands.app;
        let (rows, _) = neue_pages::present::module_data::practice(app, Some("d0"), Some(NAMES[0]));
        let of = rows.iter().map(|r| (r.name.as_str(), r.games, r.game1_games, r.post_side_games)).collect::<Vec<_>>();
        assert_eq!(of, if lounge { vec![(NAMES[1], 3, 1, 2)] } else { Vec::new() });
        let (_, said) = common::mapper::asked(&mut t.window, "prep_state", "{}");
        assert!(said.contains(&format!("Practice: {n} games, ")), "{said}");
        assert_eq!(said.contains("not counted: Both seats yourself 3 (2 won)"), !lounge, "{said}");
        // A round against the same deck, played after them, was called from them.
        let app = &mut t.window.hands.app;
        let scored = app.with(|prep: &mut Prep, app| {
            let was = prep.doc().clone();
            let round = TestGame {
                id: "round".into(),
                at: neue_pages::library::now(),
                deck_id: Some("d0".into()),
                opponent: "d1".into(),
                opponent_name: NAMES[1].into(),
                result: "W".into(),
                event_id: Some("e".into()),
                round: Some(1),
                ..common::demo::bare()
            };
            prep.log(app, round);
            let scored = prep.scored(app);
            prep.commit(app, was, false);
            scored
        });
        assert_eq!(scored.calls.iter().map(|c| (c.round, c.before)).collect::<Vec<_>>(), [(1, n)]);
    }
}

/// A game with cards that no version has is not one from before versions were kept, and each is said as what it is.
#[test]
fn a_game_with_cards_no_version_has_is_said_as_that() {
    let mut t = two_one();
    t.window.hands.app.with(|prep: &mut Prep, app| {
        let mut doc = prep.doc().clone();
        for (g, print) in doc.games.iter_mut().zip([None, Some("a-list-of-no-version"), Some("a-list-of-no-version")]) {
            (g.source, g.deck_print) = (None, print.map(String::from));
        }
        prep.commit(app, doc, false);
    });
    let (_, said) = common::mapper::asked(&mut t.window, "compare_versions", r#"{"deck_id":"d0"}"#);
    let line = |what: &str| {
        said.lines().find(|l| l.contains(what)).unwrap_or_else(|| panic!("no {what} in {said}")).to_string()
    };
    assert!(line("with cards no kept version has").contains("of 2 games"), "{said}");
    assert!(line("from before versions were kept").contains("of 1 game"), "{said}");
}

/// A duel against Ai is on Prep and among the duels' records, and is one game in the list of what is weak.
#[test]
fn a_duel_against_ai_is_lost_once() {
    use neue_core::duel::record::duel_results;
    use neue_core::settings::settings_catalog::SettingsTopic;
    let mut t = two_one();
    records(&t, |r| {
        (r.seats[0].player, r.seats[1].player, r.winner) = ("person".into(), "ai".into(), Some(0));
        r.ai = Some(neue_core::kotlinx::constant(r#"{"seat":1}"#));
    });
    t.window.hands.app.with(|prep: &mut Prep, app| {
        let mut doc = prep.doc().clone();
        for g in &mut doc.games {
            (g.source, g.result, g.at) = (Some("ai".into()), "W".into(), neue_pages::library::now() - 100_000);
        }
        // Three are too few to say that a deck is weak: as many again.
        doc.games.extend(doc.games.clone().into_iter().map(|g| TestGame { id: format!("{}-b", g.id), ..g }));
        prep.commit(app, doc, false);
    });
    let root = t.window.hands.app.folder.clone().expect("a folder");
    for file in root.files("duel/records").expect("listed") {
        let text = String::from_utf8(root.read(&file).expect("read")).expect("words");
        let mut r = duel_results::decode(&text).expect("a record");
        r.id += "-b";
        root.write(&format!("duel/{}", duel_results::path(&r.id)), duel_results::encode(&r).as_bytes())
            .expect("written");
    }
    root.create_dir("ai/run").expect("a folder");
    root.write("ai/run/better.json", b"{\"weak\":true}").expect("written");
    let (w, topic) = (&mut t.window, SettingsTopic::Runs);
    w.go(PageId::Settings);
    let place = SettingsTopic::ENTRIES.iter().position(|t| *t == topic).expect("a topic");
    w.click(&format!("settings:family:{}", topic.family().ordinal()));
    w.click(&format!("settings:topic:{place}"));
    w.click("settings:weak:on:on");
    w.click("settings:weak");
    w.until("the list", |w| !w.says("Reading\u{2026}") && w.says("What proven things cost"));
    if w.has("ai:weak:small:0") {
        w.click("ai:weak:small:0");
    }
    let said = w.said();
    assert!(!said.iter().any(|s| s.contains("of 12 in")), "{said:?}");
    assert!(said.iter().any(|s| s.starts_with("6 of 6 in")), "{said:?}");
}

/// A drawn game decides nothing, and the next is still of the same match: no game is the fourth of three.
#[test]
fn a_drawn_game_makes_no_fourth_of_three() {
    let (mut t, ..) = seated(table());
    let draws = |t: &mut Table| {
        let lp = |seat| DuelAction::Lp(action::Lp { seat, delta: 0, set: Some(0) });
        t.duels(|d, app| assert!(d.act(app, &[lp(0), lp(1)], Some(0))));
        t.click("duel:bar:table");
        t.key("escape");
    };
    loses(&mut t, 1);
    t.click("duel:match:next");
    t.still();
    draws(&mut t);
    t.click("duel:match:next");
    t.still();
    loses(&mut t, 0);
    assert!(t.window.says("1\u{2013}1, game 4, best of three"), "{:?}", t.window.said());
    let said: Vec<_> = t.window.said().into_iter().filter(|s| s.contains(" of 3")).collect();
    t.click("duel:match:next");
    t.still();
    loses(&mut t, 0);
    assert!(!said.iter().any(|s| s.contains("game 4 of 3")), "{said:?}");
    assert_eq!(
        practised(&mut t).iter().map(|g| (g.game, g.result.as_str())).collect::<Vec<_>>(),
        [(1, "W"), (2, "D"), (3, "L"), (4, "L")]
    );
}

/// Written by hand too: the form and Ai's tool take a fourth game after a drawn one, and no other.
#[test]
fn a_fourth_game_is_logged_only_after_a_drawn_one() {
    let mut t = two_one();
    let logs = |t: &mut Table, game: i32, result: &str| {
        let input = format!(r#"{{"against":"d1","turn":"first","game":{game},"result":"{result}","deck_id":"d0"}}"#);
        common::mapper::asked(&mut t.window, "log_game", &input)
    };
    // Each later than the last, whatever this computer's clock does.
    let next = |t: &mut Table| {
        t.window.hands.app.with(|prep: &mut Prep, app| {
            let mut doc = prep.doc().clone();
            doc.games.iter_mut().for_each(|g| g.at -= 1_000);
            prep.commit(app, doc, false);
        });
    };
    t.window.hands.app.with(|prep: &mut Prep, app| {
        let doc = neue_core::stored::generated::PrepDoc { games: Vec::new(), ..prep.doc().clone() };
        prep.commit(app, doc, false);
    });
    let (failed, why) = logs(&mut t, 4, "win");
    assert!(failed && why.contains("no game past the third"), "{why}");
    for (game, result) in [(1, "win"), (2, "draw"), (3, "loss")] {
        next(&mut t);
        assert!(!logs(&mut t, game, result).0);
    }
    t.window.go(PageId::Prep);
    t.window.click("prep:tab:1");
    t.window.click("prep:foe:0");
    assert!(t.window.says("Game 4") && !t.window.says("Game 5"), "{:?}", t.window.said());
    let (failed, why) = logs(&mut t, 5, "win");
    assert!(failed && why.contains("4 games at the most"), "{why}");
    next(&mut t);
    assert!(!logs(&mut t, 4, "win").0);
    assert!(logs(&mut t, 5, "win").0, "won two: the match is over");
}

/// A game dealt at one shared screen begins covered, with whoever goes first at the bottom.
#[test]
fn the_next_game_at_one_shared_screen_begins_covered() {
    let (mut t, ..) = seated(table());
    t.window.hands.app.update_settings(|s| s.duel.knowledge = "seat".into());
    t.still();
    t.click("duel:bar:seat");
    t.click("duel:cover");
    t.duels(|d, app| assert!(d.act(app, &[DuelAction::Concede(action::Concede { seat: 1 })], Some(1))));
    t.click("duel:match:next");
    assert!(t.window.has("duel:cover"), "{:?}", t.window.said());
    assert_eq!((t.state().active, t.duel().bottom), (1, 1), "the loser chose to go first");
    let held = |t: &Table, seat: usize| -> Vec<String> {
        let name = |uid: &i32| {
            let code = CardId(t.state().card(*uid).expect("a card").code);
            t.window.hands.app.builder.cards.by_id(code).expect("in the pool").name.clone()
        };
        t.state().seats[seat].hand.iter().map(name).collect()
    };
    for name in [held(&t, 0), held(&t, 1)].concat() {
        assert!(!t.window.mentions(&name), "{name} under the cover");
    }
    t.click("duel:cover");
    let (mine, theirs) = (held(&t, 1), held(&t, 0));
    for name in theirs.iter().filter(|name| !mine.contains(name)) {
        assert!(!t.window.mentions(name), "{name} is the other player's");
    }
}

/// There each player sides behind the cover too, one after the other, and how many went is all that is said of it.
#[test]
fn at_one_shared_screen_each_sides_behind_the_cover() {
    let (mut t, decks, _) = seated(table());
    t.window.hands.app.update_settings(|s| s.duel.knowledge = "seat".into());
    t.still();
    loses(&mut t, 1);
    t.click("duel:match:side");
    assert!(t.window.says("Player 1, take the screen to side."), "{:?}", t.window.said());
    assert!(
        !t.window.has("lounge:pile:0:0") && !t.window.has("duel:match:seat:1") && !t.window.has("lounge:side:done")
    );
    t.click("duel:match:takes");
    assert!(t.window.has("lounge:pile:0:0") && !t.window.has("duel:match:seat:1"), "{:?}", t.window.said());
    t.click("duel:match:done");
    assert!(t.window.says("Player 2, take the screen to side.") && !t.window.has("lounge:pile:0:0"));
    t.click("duel:match:takes");
    t.click("lounge:pile:0:0");
    t.click("lounge:pile:2:0");
    t.click("lounge:side:done");
    assert!(t.window.has("duel:cover") && t.state().turn == 1);
    assert_ne!(main_of(&t, 1), sorted(decks[1].main.clone()));
}

fn shared_by_two() -> Table {
    let (mut t, ..) = seated(table());
    t.window.hands.app.update_settings(|s| s.duel.knowledge = "seat".into());
    t.still();
    t
}

/// A deck that cannot be played is its own player's to mend: once they are done, nobody can come back to it.
#[test]
fn nobody_is_done_siding_with_a_deck_that_cannot_be_played() {
    let mut t = shared_by_two();
    loses(&mut t, 1);
    t.click("duel:match:side");
    t.click("duel:match:takes");
    t.click("lounge:pile:0:0");
    assert!(t.window.why_not("duel:match:done").is_some(), "{:?}", t.window.said());
}

/// Of two plans against one deck every page sides by the one made last (B23), and so does the next game.
#[test]
fn the_plan_laid_out_is_the_one_siding_counts() {
    let (mut t, decks, _) = seated(table());
    let app = &mut t.window.hands.app;
    let plan =
        |at: usize| SidePlan { out: vec![decks[0].main[at]], into: vec![decks[0].side[at]], ..SidePlan::default() };
    let made = |id: &str, at: usize| Matchup {
        id: id.into(),
        name: NAMES[1].into(),
        deck_id: Some("d1".into()),
        second: plan(at),
        ..Matchup::default()
    };
    let siding = DeckSiding { matchups: vec![made("before", 0), made("last", 1)] };
    assert_eq!(siding.against(Some("d1"), Some(NAMES[1])).map(|m| m.id.as_str()), Some("last"));
    let library = app.library.as_deref().expect("a library");
    neue_store::decks::save(library, "d0", NAMES[0], &decks[0], deck_siding::write(None, &siding).as_ref(), "", 2)
        .expect("kept");
    loses(&mut t, 1);
    t.click("duel:match:side");
    t.click("lounge:side:done");
    t.still();
    assert_eq!(main_of(&t, 0), sided(&decks[0], &plan(1)));
}

/// Found again as the app opens, the game of two who share a screen is covered for whoever's turn it is.
#[test]
fn a_game_at_one_shared_screen_is_covered_as_it_comes_back() {
    for turns in [0, 1] {
        let mut t = shared_by_two();
        for _ in 0..turns {
            t.duels(|d, app| assert!(d.act(app, &[DuelAction::EndTurn], None)));
        }
        let (id, whose) = (t.duel().game.as_ref().expect("a duel").header.id.clone(), t.state().active);
        t.opened_again();
        assert_eq!(t.duel().game.as_ref().expect("the same duel").header.id, id);
        assert!(t.window.has("duel:cover"), "{:?}", t.window.said());
        assert_eq!((t.bottom(), t.state().active), (whose, whose));
        t.click("duel:cover");
        assert!(!t.window.has("duel:cover"));
    }
    // Where both hands are open to whoever sits there, nothing is covered.
    let (mut t, ..) = seated(table());
    t.opened_again();
    assert!(!t.window.has("duel:cover"));
}
