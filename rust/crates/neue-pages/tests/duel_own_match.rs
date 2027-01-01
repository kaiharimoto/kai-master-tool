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
    assert_ne!(games[0].deck_print, games[1].deck_print, "each with the deck it was played with");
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

// ---- another duel in its place (B1708)

const STANDS: &str = "Player 1 leads the match 1 to 0. Deal another duel and the match ends.";

/// The match after its first game, won by the first deck.
fn led() -> Table {
    let (mut t, ..) = seated(table());
    loses(&mut t, 1);
    t
}

fn on_the_table(t: &Table) -> String {
    t.duel().game.as_ref().expect("a duel").header.id.clone()
}

/// The same with its second game on the table: a match by what they did.
fn played() -> Table {
    let mut t = led();
    t.click("duel:match:next");
    t.still();
    t
}

/// How the match stands, as the page says it while its table lies there.
fn goes_on(t: &Table) -> bool {
    t.window.says("1\u{2013}0 to Player 1, game 2 of 3")
}

/// Every road that puts another duel on the table, by its name; what else there is lies over it (`what_only_lies_over_it_asks_nothing`).
const ROADS: [&str; 7] = [
    "the builder's Test hand",
    "the palette's",
    "New duel",
    "New duel, against the app",
    "New duel, for one",
    "What if",
    "What if, by its key",
];

fn takes(t: &mut Table, road: &str) {
    match road {
        "the builder's Test hand" => {
            t.window.go(PageId::Builder);
            t.window.click("action:test-hand");
            t.window.settled();
        }
        "the palette's" => {
            t.window.hands.app.go(PageId::Duel, Some("test".into()));
        }
        "New duel" | "New duel, for one" | "New duel, against the app" => {
            t.click("duel:bar:new");
            let who = ["New duel, for one", "New duel", "New duel, against the app"].iter().position(|r| *r == road);
            t.click(&format!("duel:setup:who:{}", who.expect("one of them")));
            t.click("duel:setup:deal");
        }
        _ => {
            t.duels(|d, app| assert!(d.save_replay(app, "")));
            t.duels(|d, _| assert!(d.open_replay(&format!("r{MOMENT}"), Some(0))));
            t.still();
            if road == "What if" { t.click("duel:replay:branch") } else { t.key("enter") }
        }
    }
    t.window.settled();
}

/// A move made on the new one is taken back first, and then what it took the table of is there as it was left.
fn comes_back(t: &mut Table, road: &str, (was, log, games): &(String, String, usize)) {
    t.duels(|d, app| assert!(d.do_one(app, DuelAction::Lp(action::Lp { seat: 0, delta: -500, set: None }))));
    t.click("duel:bar:undo");
    t.still();
    assert!(!goes_on(t), "{road}: one press takes back one thing");
    t.click("duel:bar:undo");
    t.still();
    assert!(goes_on(t) && on_the_table(t) == *was, "{road}: {:?}", t.window.said());
    assert_eq!((t.log(), practised(t).len()), (log.clone(), *games), "{road}: and a game is counted once");
}

fn stands(t: &mut Table) -> (String, String, usize) {
    (on_the_table(t), t.log(), practised(t).len())
}

#[test]
fn no_road_to_another_duel_ends_a_match_without_a_word_and_undo_brings_it_back() {
    for road in ROADS {
        let mut t = played();
        let was = stands(&mut t);
        takes(&mut t, road);
        assert!(t.window.says(STANDS), "{road}: {:?}", t.window.said());
        assert_eq!(on_the_table(&t), was.0, "{road}: nothing is dealt yet");
        t.window.click("confirm:cancel");
        t.duels(|d, _| d.close_replay());
        t.still();
        assert!(goes_on(&t) && stands(&mut t) == was, "{road}: {:?}", t.window.said());

        takes(&mut t, road);
        t.window.click("confirm:do");
        t.still();
        assert!(!goes_on(&t) && t.duel().replay.is_none(), "{road}: {:?}", t.window.said());
        assert!(t.note().contains("The match is put away. Undo brings it back."), "{road}: {}", t.note());
        comes_back(&mut t, road, &was);
        // It is asked of again, and played to its end.
        takes(&mut t, "the palette's");
        assert!(t.window.says(STANDS), "{road}");
        t.window.click("confirm:cancel");
        t.still();
        loses(&mut t, 1);
        assert!(t.window.says("Player 1 won the match 2\u{2013}0"), "{road}");
    }
}

/// Who plays single duels means no match by them: none is asked about, and the score is put away in one line.
#[test]
fn after_one_duel_nothing_is_asked_and_its_score_comes_back_by_undo() {
    for road in ROADS {
        let mut t = led();
        let was = stands(&mut t);
        takes(&mut t, road);
        assert!(!t.window.says("End the match?") && on_the_table(&t) != was.0 || road.starts_with("What if"), "{road}");
        assert!(!goes_on(&t) && t.duel().replay.is_none(), "{road}: {:?}", t.window.said());
        assert!(
            t.note().contains("The score of the last duel is put away. Undo brings it back."),
            "{road}: {}",
            t.note()
        );
        comes_back(&mut t, road, &was);
        t.click("duel:match:next");
        t.still();
        assert!(goes_on(&t) && on_the_table(&t) != was.0, "{road}");
    }
    // A deck sided makes it a match before its second game is dealt.
    let mut t = led();
    t.click("duel:match:side");
    t.key("escape");
    takes(&mut t, "the palette's");
    assert!(t.window.says(STANDS), "{:?}", t.window.said());
}

/// The places in the code where the table's duel becomes another: a new one is a new road, and asks first.
#[test]
fn every_road_goes_by_one_place() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = Vec::new();
    let mut folders = vec![folder.clone()];
    while let Some(at) = folders.pop() {
        for entry in std::fs::read_dir(at).expect("a folder").flatten() {
            let path = entry.path();
            if path.is_dir() {
                folders.push(path);
            } else if let Some(n) = std::fs::read_to_string(&path).ok().map(|s| s.matches(".other_duel(").count())
                && n > 0
            {
                let name = path.strip_prefix(&folder).expect("under it").to_string_lossy().replace('\\', "/");
                found.push((name, n));
            }
        }
    }
    found.sort();
    let known = [
        // A table read back from its file; `deals`, which asks; a hand of several at a table for one.
        ("pages/duel/duels.rs", 3),
        // The match itself coming back.
        ("pages/duel/match_stays.rs", 1),
        // `branch`, which asks.
        ("pages/duel/replays.rs", 1),
    ];
    assert_eq!(found, known.map(|(name, n)| (name.to_string(), n)), "does the new one ask `match_waits` first?");
}

#[test]
fn what_only_lies_over_it_asks_nothing() {
    let mut t = led();
    t.duels(|d, app| assert!(d.save_replay(app, "")));
    t.duels(|d, _| assert!(d.open_replay(&format!("r{MOMENT}"), Some(0))));
    t.still();
    assert!(!t.window.says(STANDS));
    t.duels(|d, _| d.close_replay());
    t.still();
    assert!(goes_on(&t) && t.window.has("duel:match:next"), "a replay read");
    t.click("duel:match:next");
    t.still();
    assert!(!t.window.says(STANDS), "its own next game is no other duel");
    // In the middle of the second game it is asked too.
    t.window.hands.app.go(PageId::Duel, Some("test".into()));
    t.window.settled();
    assert!(t.window.says(STANDS), "{:?}", t.window.said());
    t.window.click("confirm:cancel");
    loses(&mut t, 1);
    assert!(t.window.says("Player 1 won the match 2\u{2013}0"));
    t.window.hands.app.go(PageId::Duel, Some("test".into()));
    t.window.settled();
    assert!(!t.window.says("End the match?") && t.state().solo, "one that is over is as quick to leave as ever");

    // No match: a duel in the middle is kept, and that is said.
    let (mut t, ..) = seated(table());
    let card = t.hand(0)[0];
    t.put(card, common::table::onto(0, neue_core::duel::state::PileKind::Gy));
    t.window.hands.app.go(PageId::Duel, Some("test".into()));
    t.window.settled();
    assert!(t.state().solo && t.note().contains("The duel before it is kept under Replays."), "{}", t.note());
}

/// The match's file, as it stands.
fn kept(t: &Table) -> Option<String> {
    std::fs::read_to_string(t.window.dir.path().join("data/duel/net/own.json")).ok()
}

#[test]
fn an_app_that_ends_comes_back_to_the_match() {
    let mut t = led();
    assert!(kept(&t).is_none(), "one duel is no match yet");
    // The second deck by hand, a card for a card, and the next game dealt.
    t.click("duel:match:side");
    t.click("duel:match:seat:1");
    t.click("lounge:pile:0:0");
    t.click("lounge:pile:2:0");
    t.click("lounge:side:done");
    t.still();
    let (main, text) = ([0, 1].map(|seat| main_of(&t, seat)), kept(&t).expect("it is kept"));
    t.opened_again();
    t.still();
    assert!(goes_on(&t) && kept(&t).as_ref() == Some(&text), "{:?}", t.window.said());
    loses(&mut t, 0);
    assert!(t.window.says("1\u{2013}1, game 3 of 3"), "{:?}", t.window.said());
    assert!(t.window.mentions("Player 2's deck is sided: 1 out, 1 in"), "{:?}", t.window.said());
    // And between two games, whose end is read off the table.
    t.opened_again();
    t.still();
    assert!(t.window.says("1\u{2013}1, game 3 of 3"), "{:?}", t.window.said());
    t.click("duel:match:next");
    t.still();
    assert_eq!([0, 1].map(|seat| main_of(&t, seat)), main, "both as they were last sided");
    loses(&mut t, 1);
    assert!(t.window.says("Player 1 won the match 2\u{2013}1") && kept(&t).is_none(), "over, it is let go of");
    t.click("duel:bar:undo");
    t.still();
    assert!(kept(&t).is_some(), "until its end is taken back");

    // Given up it is gone, and with Undo it is there again; the file of another duel is none of this one's.
    takes(&mut t, "the palette's");
    t.window.click("confirm:do");
    t.still();
    assert!(kept(&t).is_none());
    t.click("duel:bar:undo");
    t.still();
    let text = kept(&t).expect("there again");
    takes(&mut t, "the palette's");
    t.window.click("confirm:do");
    t.still();
    std::fs::write(t.window.dir.path().join("data/duel/net/own.json"), text).expect("written");
    t.opened_again();
    t.still();
    assert!(t.state().solo && !t.window.mentions(", game "), "{:?}", t.window.said());
}

/// Who plays is chosen with the new duel: where it is not dealt, or Undo brings the match back, the match is played as it was.
#[test]
fn a_match_kept_is_played_by_whoever_played_it() {
    for (now, then) in [("model", 2), ("search", 1)] {
        for word in ["cancel", "do"] {
            let mut t = played();
            t.window.hands.app.update_settings(|s| {
                s.ai.enabled = true;
                (s.duel.ai_player, s.duel.ai_plays) = (now.into(), now == "search");
            });
            let was = t.window.hands.app.settings().duel.clone();
            t.click("duel:bar:new");
            t.click(&format!("duel:setup:who:{then}"));
            t.click("duel:setup:deal");
            t.window.settled();
            assert!(t.window.says(STANDS), "{:?}", t.window.said());
            t.window.click(&format!("confirm:{word}"));
            t.still();
            if word == "do" {
                t.click("duel:bar:undo");
                t.still();
            }
            assert!(goes_on(&t), "{now} {word}: {:?}", t.window.said());
            let is = &t.window.hands.app.settings().duel;
            let plays = |d: &neue_core::stored::generated::DuelPrefs| (d.ai_player.clone(), d.ai_plays, d.ai_seat);
            assert_eq!(plays(is), plays(&was), "{now} {word}");
        }
    }
}
/// Hands dealt one after another where the match was: Undo goes back to it from each that nothing was done on.
#[test]
fn another_hand_keeps_the_way_back() {
    let mut t = played();
    let was = stands(&mut t);
    takes(&mut t, "the palette's");
    t.window.click("confirm:do");
    t.still();
    t.played("lp -500");
    for _ in 0..2 {
        t.click("duel:bar:hand");
        t.still();
    }
    assert!(t.state().solo && !goes_on(&t));
    t.click("duel:bar:undo");
    t.still();
    assert!(goes_on(&t) && stands(&mut t) == was, "{:?}", t.window.said());
}

/// What the person chose on purpose in between stays as they chose it.
#[test]
fn what_was_chosen_since_is_not_given_back() {
    let mut t = played();
    let pace = t.window.hands.app.settings().duel.ai_pace;
    takes(&mut t, "New duel, against the app");
    t.window.click("confirm:do");
    t.still();
    assert!(t.window.hands.app.settings().duel.ai_plays && t.window.hands.app.settings().duel.ai_pace > pace);
    t.window.hands.app.update_settings(|s| s.duel.ai_pace = 2_000);
    t.click("duel:bar:undo");
    t.still();
    let now = t.window.hands.app.settings().duel.clone();
    assert!(goes_on(&t) && !now.ai_plays && now.ai_pace == 2_000, "{now:?}");
}

/// One duel that ended, its score put away unasked: brought back, its next game is played by who played the first.
#[test]
fn a_single_duel_comes_back_with_who_played_it() {
    for (now, then) in [("model", 2), ("search", 1)] {
        let mut t = led();
        t.window.hands.app.update_settings(|s| {
            s.ai.enabled = true;
            (s.duel.ai_player, s.duel.ai_plays) = (now.into(), now == "search");
        });
        let was = t.window.hands.app.settings().duel.clone();
        t.click("duel:bar:new");
        t.click(&format!("duel:setup:who:{then}"));
        t.click("duel:setup:deal");
        t.window.settled();
        t.still();
        assert!(!t.window.says(STANDS));
        t.click("duel:bar:undo");
        t.still();
        t.click("duel:match:next");
        t.still();
        assert!(goes_on(&t), "{now}: {:?}", t.window.said());
        assert_eq!(t.window.hands.app.settings().duel, was, "{now}");
        // The word given for one duel is not the word for the next.
        takes(&mut t, "New duel, against the app");
        assert!(t.window.says(STANDS), "{now}");
        t.window.click("confirm:do");
        t.still();
        t.click("duel:bar:undo");
        t.still();
        assert_eq!(t.window.hands.app.settings().duel, was, "{now}");
        takes(&mut t, "the palette's");
        assert!(t.window.says(STANDS), "{now}: it asks again");
    }
}
