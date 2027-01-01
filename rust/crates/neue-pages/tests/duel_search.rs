//! The app's own search in Ai's seat at the person's table: it plays the seat's turns by itself or when asked, each move made
//! as the table makes any other and stamped as the search's, and it stops when it is told to.

use neue_pages_common as common;

use std::rc::Rc;

use common::bench::{self, until};
use common::table::{Table, zone};
use neue_core::ai::chat::ToolUse;
use neue_core::board::board_card::DuelPhase;
use neue_core::duel::action::{self, DuelAction};
use neue_core::duel::effects::fx_engine::{self, Decision, First, FxMove, FxPlay};
use neue_core::duel::effects::fx_state::FxTable;
use neue_core::duel::effects::{fx_fold, fx_ref};
use neue_core::duel::log::{DuelCodec, DuelGame};
use neue_core::duel::provenance::Provenance;
use neue_core::duel::search::deciders;
use neue_core::duel::state::{PileKind, ZoneKind};
use neue_pages::pages::duel::duels::Duels;
use neue_pages::shell::PageId;
use neue_pages::tools::{Caller, Host};

/// The ladder's cards dealt, the search at the far seat, quick and at once.
fn seated(seed: i64) -> Table {
    let mut t = bench::desk(seed);
    settled(&mut t, true);
    t
}

fn settled(t: &mut Table, plays: bool) {
    t.window.hands.app.update_settings(|s| {
        s.ai.enabled = true;
        s.duel.ai_player = "search".into();
        s.duel.ai_plays = plays;
        s.duel.ai_seat = 1;
        s.duel.ai_strength = "fast".into();
        s.duel.ai_pace = 0;
    });
}

/// A pause before each of its moves, so that it is still at its turn when a test looks: at once, a busy machine may see
/// the whole turn made between two looks.
fn slowly(t: &mut Table) {
    t.window.hands.app.update_settings(|s| s.duel.ai_pace = 300);
}

fn end(t: &mut Table) {
    t.duels(|d, app| assert!(d.act(app, &[DuelAction::EndTurn], Some(0))));
}

/// The same, looked at after every tick until it is seen at its turn. [`Table::duels`] lets the cards come to rest first, two
/// seconds of ticks, and a slow machine may see the whole turn made in them.
fn end_and_look(t: &mut Table) {
    t.window.hands.app.with(|d: &mut Duels, app| assert!(d.act(app, &[DuelAction::EndTurn], Some(0))));
    until(t, "its thinking", |t| t.duel().search.thinking);
}

/// The same once it is turned on again. On a busy machine it may have made a move before it was turned off, which waits on the
/// person's pass, or have ended its turn, which the person hands it again.
fn look_again(t: &mut Table) {
    for _ in 0..40 {
        until(t, "its thinking, or what the person owes", |t| {
            t.duel().search.thinking || (idle(t) && (!t.state().chain.is_empty() || t.state().active == 0))
        });
        let waits = !t.state().chain.is_empty();
        t.window.hands.app.with(|d: &mut Duels, app| match () {
            () if d.search.thinking => (),
            () if waits => assert!(d.pass(app)),
            () => assert!(d.act(app, &[DuelAction::EndTurn], Some(0))),
        });
        if t.duel().search.thinking {
            return;
        }
    }
    panic!("it never thinks");
}

/// Its turn played out, the person passing on each of its links.
fn played_out(t: &mut Table, turn: i32) {
    for _ in 0..40 {
        until(t, "a pass to give, or its turn's end", idle);
        if t.state().turn == turn {
            return;
        }
        assert!(!t.state().chain.is_empty(), "it rests only where the person has something to say");
        t.duels(|d, app| assert!(d.pass(app)));
    }
    panic!("its turn has no end");
}

/// Who made each move of the log, and on which seat, from an entry on.
fn made(t: &Table, from: usize) -> Vec<(Option<i32>, Provenance)> {
    let game = t.duel().game.as_ref().expect("a duel");
    // The deal is nobody's.
    let whose = game.entries[from..].iter().filter_map(|e| Some((e.seat, e.by.clone()?)));
    whose.collect()
}

fn idle(t: &Table) -> bool {
    !t.duel().search.thinking && !t.duel().search.busy()
}

#[test]
fn it_plays_its_turn_and_hands_it_back() {
    let mut t = seated(7);
    assert!(idle(&t), "nothing waits on it in the person's turn");
    // Counted before the turn is handed over, for the search may have made its moves by the time that is done.
    let from = t.entries();
    end(&mut t);
    until(&mut t, "its turn's end", |t| t.state().turn == 3 && idle(t));
    assert_eq!(t.state().active, 0);
    let moves = made(&t, from);
    let its: Vec<_> = moves.iter().filter(|(_, by)| by.by == Provenance::AI).collect();
    assert!(its.len() > 2, "it does more than end the turn: {moves:?}");
    for (seat, by) in &its {
        assert_eq!(*seat, Some(1));
        assert_eq!(
            (by.engine.as_deref(), by.ai_seat, by.ai_knows.as_deref()),
            (Some("search-v0"), Some(1), Some("self"))
        );
    }
    // The person's own draw is the table's, though the search ended the turn before it.
    let (seat, last) = moves.last().expect("a move");
    assert_eq!((*seat, last.by.as_str(), last.engine.as_deref()), (Some(0), Provenance::TABLE, None));
    let tagged = t.duel().game.as_ref().expect("a duel").entries[from..].iter().filter(|e| e.fx.is_some()).count();
    assert!(tagged > 0, "the engine's own moves carry its tags");
    // It rests until the table moves.
    t.pass(4_000);
    let hands = &t.window.hands;
    assert_eq!(hands.shell.wakes(&hands.app, hands.clock), None);
    assert_eq!(t.state().turn, 3);
    // Each of its moves is one the person takes back as any other.
    let was = t.duel().game.as_ref().expect("a duel").cursor;
    t.duels(|d, app| d.undo(app));
    assert!(t.duel().game.as_ref().expect("a duel").cursor < was);
}

#[test]
fn it_plays_a_turn_when_it_is_asked_to_and_no_other() {
    let mut t = bench::desk(7);
    settled(&mut t, false);
    end(&mut t);
    t.pass(1_000);
    assert!(idle(&t) && t.state().turn == 2, "its turns are not taken by itself");
    t.click("duel:bar:table");
    t.choose("Ai and combos\u{2026}");
    for words in ["Ai at the table", "Player", "Search", "Takes its seat's turns by itself", "Turns", "Combos"] {
        assert!(t.window.says(words), "{words}: {:?}", t.window.said());
    }
    assert!(t.window.mentions("12,000 engine moves over") || t.window.mentions(" engine moves over "));
    t.click("duel:ai:turn");
    assert!(!t.window.hands.app.dialog_open());
    until(&mut t, "its turn's end", |t| t.state().turn == 3 && idle(t));
    end(&mut t);
    t.pass(1_000);
    assert_eq!((t.state().turn, t.state().active), (4, 1), "the next waits to be asked");
    assert!(idle(&t));
}

#[test]
fn the_dialog_sets_how_it_plays() {
    let mut t = bench::desk(7);
    t.click("duel:bar:table");
    t.choose("Ai and combos\u{2026}");
    // Ai itself is asked, and there is no connection to ask on: the search does not play in its place, and it is set up.
    t.click("duel:ai:turn");
    assert!(idle(&t));
    assert!(neue_pages::ai::hands::setting_up(&t.window.hands.app));
    t.key("escape");
    assert!(!neue_pages::ai::hands::setting_up(&t.window.hands.app));
    t.click("duel:bar:table");
    t.choose("Ai and combos\u{2026}");
    for press in ["seat:0", "player:1", "knows:2", "strength:2", "pace:3", "itself:on"] {
        t.click(&format!("duel:ai:{press}"));
    }
    t.click("duel:combo:draw:off");
    let duel = &t.window.hands.app.settings().duel;
    assert_eq!((duel.ai_seat, duel.ai_player.as_str(), duel.ai_knowledge.as_str()), (0, "search", "full"));
    assert_eq!((duel.ai_strength.as_str(), duel.ai_pace, duel.ai_plays, duel.auto_draw), ("max", 900, true, false));
    // With Ai off there is no trace of any of it.
    t.key("escape");
    t.window.hands.app.update_settings(|s| s.ai.enabled = false);
    t.click("duel:bar:table");
    assert!(!t.window.menu().iter().any(|row| row.starts_with("Ai")), "{:?}", t.window.menu());
    t.key("escape");
    t.pass(500);
    assert!(idle(&t), "nor does it play");
}

#[test]
fn a_link_of_its_own_waits_for_the_persons_pass_and_is_then_resolved() {
    let mut t = seated(5);
    end(&mut t);
    until(&mut t, "its link", |t| !t.state().chain.is_empty() && idle(t));
    assert_eq!(t.state().chain[0].seat, 1);
    let was = t.log();
    t.pass(3_000);
    assert_eq!(t.log(), was, "it waits for as long as the person thinks");
    let hands = &t.window.hands;
    assert_eq!(hands.shell.wakes(&hands.app, hands.clock), None, "and asks for no frame");
    t.duels(|d, app| assert!(d.pass(app)));
    until(&mut t, "its link resolved", |t| t.state().chain.is_empty() || t.state().chain.len() > 1);
    played_out(&mut t, 3);
}

#[test]
fn a_word_said_while_it_thinks_does_not_stop_its_move() {
    let mut t = seated(7);
    slowly(&mut t);
    end_and_look(&mut t);
    for n in 0..3 {
        t.duels(|d, app| d.say(app, &format!("Word {n}")));
    }
    until(&mut t, "its turn's end", |t| t.state().turn == 3 && idle(t));
    let log = t.log();
    assert!((0..3).all(|n| log.contains(&format!("Word {n}"))) && log.contains("search-v0"));
}

#[test]
fn it_stops_when_the_page_is_left_and_goes_on_when_it_is_back() {
    let mut t = seated(7);
    slowly(&mut t);
    end_and_look(&mut t);
    t.window.go(PageId::Decks);
    assert!(idle(&t));
    let was = t.log();
    std::thread::sleep(std::time::Duration::from_millis(300));
    t.window.settled();
    assert_eq!(t.log(), was, "nothing is played behind the person's back");
    t.window.go(PageId::Duel);
    until(&mut t, "its turn's end", |t| t.state().turn == 3 && idle(t));
}

#[test]
fn turned_off_or_another_table_shown_it_makes_nothing_more() {
    let mut t = seated(7);
    slowly(&mut t);
    end_and_look(&mut t);
    t.window.hands.app.update_settings(|s| s.duel.ai_player = "model".into());
    t.duels(|_, _| ());
    assert!(idle(&t));
    let was = t.log();
    t.pass(1_000);
    assert_eq!(t.log(), was);
    // Turned on again it is cued again; and a new duel is not played into by what thought of the last.
    settled(&mut t, true);
    slowly(&mut t);
    look_again(&mut t);
    let header = common::table::header(&t.window);
    t.duels(|d, app| d.start(app, &header));
    let was = t.log();
    t.pass(1_000);
    std::thread::sleep(std::time::Duration::from_millis(200));
    t.window.settled();
    assert_eq!(t.log(), was, "it is the person's turn there");
}

#[test]
fn its_seat_is_its_own() {
    let mut t = seated(7);
    t.key("tab");
    assert_eq!(t.bottom(), 0);
    assert!(t.note().contains("sitting there would show you its hand"), "{}", t.note());
    assert!(!t.duel().may_roll(&t.window.hands.app, 1, true));
    slowly(&mut t);
    end_and_look(&mut t);
    let app = &t.window.hands.app;
    assert_eq!(t.duel().solve_refusal(app).as_deref(), Some("It is Ai's turn, and its hand is its own."));
}

#[test]
fn it_answers_an_ask_and_a_chain_of_the_persons() {
    let mut t = seated(7);
    // An ask of the person's in its own turn: it lets the phase move on.
    settled(&mut t, false);
    end(&mut t);
    t.duels(|d, app| {
        d.act(
            app,
            &[DuelAction::Propose(action::Propose { seat: 0, phase: Some(DuelPhase::Main1), end: false })],
            Some(0),
        )
    });
    assert!(t.state().proposal.is_some());
    settled(&mut t, true);
    t.duels(|_, _| ());
    until(&mut t, "the answer", |t| t.state().proposal.is_none());
    until(&mut t, "its turn's end", |t| t.state().turn == 3 && idle(t));
    // A link of the person's: it answers, or passes; it does not go on to play a turn that is not its own.
    let uid = t.hand(0)[0];
    let link = action::ChainAdd { seat: 0, uid: Some(uid), note: "".into(), targets: Vec::new() };
    let from = t.entries();
    t.duels(|d, app| assert!(d.act(app, &[DuelAction::ChainAdd(link)], Some(0))));
    until(&mut t, "its answer", |t| t.entries() > from + 1 && idle(t));
    let (seat, by) = made(&t, from)[1].clone();
    assert_eq!((seat, by.by.as_str()), (Some(1), Provenance::AI));
    assert_eq!(t.state().active, 0);
}

#[test]
fn it_throws_its_own_dice_and_goes_first_when_it_wins() {
    let mut firsts = Vec::new();
    for seed in 1..7 {
        let mut t = bench::desk(seed);
        settled(&mut t, true);
        let mut header = t.duel().game.as_ref().expect("a duel").header.clone();
        (header.id, header.opening_roll) = (format!("rolled{seed}"), true);
        t.duels(|d, app| d.start(app, &header));
        assert!(t.state().opening.as_ref().is_some_and(|o| o.waits_on(1)));
        t.pass(1_000);
        assert!(t.state().opening.as_ref().is_some_and(|o| o.waits_on(1)), "a moment after it is dealt, not at once");
        t.pass(500);
        while t.state().opening.as_ref().is_some_and(|o| o.winner.is_none()) {
            if t.state().opening.as_ref().is_some_and(|o| o.waits_on(0)) {
                t.duels(|d, app| assert!(d.throw_dice(app, 0, None)));
            }
            t.pass(1_500);
        }
        let winner = t.state().opening.as_ref().and_then(|o| o.winner).expect("one of them");
        if winner == 0 {
            t.duels(|d, app| assert!(d.go_first(app, 0, false)));
        } else {
            t.pass(4_000);
        }
        assert_eq!(t.state().opening.as_ref().and_then(|o| o.first), Some(1));
        firsts.push(winner);
        t.duels(|_, _| ());
        played_out(&mut t, 2);
        let thrown = made(&t, 0).into_iter().find(|(seat, by)| *seat == Some(1) && by.by == Provenance::AI);
        assert_eq!(thrown.expect("its throw").1.engine, None, "the dice are no search's");
        let ours = made(&t, 0).into_iter().filter(|(seat, by)| *seat == Some(0) && by.by == Provenance::AI).count();
        assert_eq!(ours, 0, "nor is a move of the person's Ai's");
    }
    assert!(firsts.contains(&0) && firsts.contains(&1), "both ways are tried: {firsts:?}");
}

/// A table of cards nobody wrote an effect for: it plays by their printed facts, and its attack is fought.
#[test]
fn a_library_with_nothing_in_it_is_enough_to_end_a_turn() {
    let mut t = Table::desk();
    settled(&mut t, true);
    let mine = t.held(0, true, 0);
    t.put(mine, zone(0, ZoneKind::Monster, 2));
    end(&mut t);
    until(&mut t, "its turn's end", |t| t.state().turn == 3 && idle(t));
    t.played("concede");
    let results = &t.duel().records.results;
    assert_eq!(results.len(), 1);
}

/// A table where one of the search's moves comes to a choice of the person's: its card is on the chain, to destroy the
/// person's, whose own effect is then theirs to use or not. The search is at the first seat and the person at the second.
fn asking() -> Table {
    let lane = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../fixtures/parity/search-moves.json");
    let lane: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(lane).expect("the lane")).expect("JSON");
    let cases = lane["cases"].as_array().expect("cases");
    let ember =
        cases.iter().find(|c| c["name"].as_str().is_some_and(|n| n.starts_with("an ember"))).expect("the table");
    let record = DuelCodec::decode(ember["input"]["record"].as_str().expect("a record")).expect("a duel");
    let mut t = bench::desk(7);
    settled(&mut t, true);
    t.window.hands.app.update_settings(|s| s.duel.ai_seat = 0);
    let game = DuelGame::of(&record).expect("a duel");
    let facts = fx_ref::facts();
    let book = fx_ref::book(&facts);
    let fx = fx_fold::fold(&game.header, game.played(), &book, &facts, &game.state);
    let (state, seed) = (game.state.clone(), game.header.seed);
    let table = FxTable { state, fx: Rc::new(fx), book, facts, seed };
    let flash =
        fx_engine::moves(&table, 0).into_iter().find(|m| matches!(m, FxMove::Activate { .. })).expect("its card");
    let FxPlay::Done(done) = fx_engine::play(&table, 0, &flash, &mut First) else { panic!("it is played") };
    let tags: Vec<_> = done.tags.into_iter().map(Some).collect();
    let linked = game.act(&done.actions, Some(0), 0, false, None, &tags).expect("a table").game;
    t.duels(|d, _| (d.game, d.bottom) = (Some(linked), 1));
    assert_eq!(t.state().chain.len(), 1);
    t.duels(|d, app| assert!(d.pass(app)));
    t
}

/// The question put to the person, once it stands.
fn asked(t: &mut Table) {
    until(t, "the question", |t| t.duel().choosing().is_some_and(|c| c.another));
}

/// A choice of the person's inside one of its moves is theirs to make, in the Shortcut window: until they do nothing moves,
/// and their answer is the move's.
#[test]
fn a_choice_of_the_persons_is_asked_in_their_window() {
    for (answer, used) in [("y", true), ("n", false)] {
        let mut t = asking();
        let was = t.log();
        asked(&mut t);
        let choosing = t.duel().choosing().expect("a question");
        let Decision::YesNo { effect: Some(of), .. } = &choosing.question else { panic!("{choosing:?}") };
        let (uid, chooser) = (of.uid, choosing.chooser());
        assert_eq!((chooser, t.state().card(uid).map(|c| c.owner)), (1, Some(1)), "the person's own card's");
        // It waits for as long as they think, and asks for no frame meanwhile.
        t.pass(10_000);
        assert_eq!(t.log(), was);
        assert!(t.duel().search.thinking && t.duel().choosing().is_some());
        let hands = &t.window.hands;
        assert_eq!(hands.shell.wakes(&hands.app, hands.clock), None);
        // Nothing of theirs is started over it, and a word said does not take it away.
        let mine = t.hand(1).first().copied().unwrap_or(uid);
        t.duels(|d, app| assert!(!d.use_shortcut(app, mine, None)));
        assert!(t.note().contains("waits on your choice"), "{}", t.note());
        t.duels(|d, app| d.say(app, "Let me see"));
        assert!(t.duel().choosing().is_some_and(|c| c.another));
        let from = t.entries();
        t.key(answer);
        assert!(t.duel().choosing().is_none());
        until(&mut t, "its move", |t| t.entries() > from);
        // Used it goes on the chain; not used, that is written.
        let chained =
            |e: &&neue_core::duel::log::DuelEntry| matches!(&e.action, DuelAction::ChainAdd(c) if c.uid == Some(uid));
        let game = t.duel().game.as_ref().expect("a duel");
        assert_eq!(game.entries[from..].iter().any(|e| chained(&e)), used, "{answer}");
        assert_eq!(t.log().contains("not used"), !used, "{answer}");
        let (_, by) = made(&t, from).into_iter().next().expect("a move");
        assert_eq!((by.by.as_str(), by.engine.as_deref()), (Provenance::AI, Some("search-v0")));
        // It is the search's move, and no use the person is marked to have made.
        assert!(!t.window.dir.path().join("data/effects/played.json").exists());
    }
}

/// Esc lets it go: the first the effect allows is taken, which Kotlin takes too.
#[test]
fn a_choice_let_go_of_is_the_first_its_effect_allows() {
    let mut t = asking();
    asked(&mut t);
    let first = deciders::first(&t.duel().choosing().expect("a question").question);
    let from = t.entries();
    t.key("slash");
    t.key("escape");
    assert!(t.duel().choosing().is_some(), "what is typed goes first");
    t.key("escape");
    assert!(t.duel().choosing().is_none());
    until(&mut t, "its move", |t| t.entries() > from);
    // The whole of that move, and nothing of what it goes on to.
    let of = |t: &Table| {
        let entries = &t.duel().game.as_ref().expect("a duel").entries[from..];
        entries.iter().filter(|e| e.group == entries[0].group).map(|e| format!("{:?}", e.action)).collect::<Vec<_>>()
    };
    let let_go = of(&t);
    let mut t = asking();
    asked(&mut t);
    t.duels(|d, app| assert!(d.answer_choice(app, &first)));
    until(&mut t, "its move", |t| t.entries() > from);
    assert_eq!(of(&t), let_go);
}

/// The table gone from under the question takes it away, and it is asked again on the table as it is then: something of the
/// person's made under it, the page left, another duel.
#[test]
fn a_choice_goes_with_the_table_it_was_asked_on() {
    let gone = |t: &Table| t.duel().choosing().is_none();
    let mut t = asking();
    asked(&mut t);
    let had = t.entries();
    t.duels(|d, app| assert!(d.act(app, &[DuelAction::Lp(action::Lp { seat: 1, delta: -500, set: None })], Some(1))));
    assert!(gone(&t), "it may be another question now");
    asked(&mut t);
    assert_eq!(t.entries(), had + 1);
    t.window.go(PageId::Decks);
    assert!(gone(&t) && idle(&t));
    t.window.go(PageId::Duel);
    asked(&mut t);
    // Asked no more to play by itself, so that what stands on the new duel is the old move's doing or nothing.
    t.window.hands.app.update_settings(|s| s.duel.ai_plays = false);
    let header = common::table::header(&t.window);
    t.duels(|d, app| d.start(app, &header));
    assert!(gone(&t));
    until(&mut t, "it stops", idle);
    assert!(gone(&t) && !t.log().contains("search-v0"), "and nothing of that move is made there");
}

/// It plays on whatever of the person's stands over the table: the box a move is typed into, a dialog, their own Shortcut's
/// window. One it was not yet cued for waits for that window alone (`poke`).
#[test]
fn it_plays_on_under_the_persons_windows() {
    let mut t = seated(7);
    slowly(&mut t);
    end_and_look(&mut t);
    t.key("slash");
    assert!(t.duel().spot.open.is_some());
    until(&mut t, "its turn's end", |t| t.state().turn == 3 && idle(t));
    assert!(t.duel().spot.open.is_some(), "and the box stands");
    t.key("escape");
    end(&mut t);
    t.click("duel:bar:table");
    t.choose("Ai and combos\u{2026}");
    until(&mut t, "its second turn's end", |t| t.state().turn == 5 && idle(t));
    assert!(t.window.hands.app.dialog_open());
    t.key("escape");
}

/// While the person is at a Shortcut of their own the search is not cued, and it is as that window shuts.
#[test]
fn it_waits_for_a_shortcut_of_the_persons_to_be_done() {
    let mut t = seated(7);
    settled(&mut t, false);
    // Its effects were written into the folder after the page was first shown: it looks again as it comes back.
    t.window.go(PageId::Decks);
    t.window.go(PageId::Duel);
    until(&mut t, "the effects", |t| t.duel().shortcuts().is_some());
    // Two to choose between, or it would be aimed at the one unasked.
    for at in [2, 3] {
        let theirs = t.held(1, true, 0);
        t.put(theirs, zone(1, ZoneKind::Monster, at));
    }
    // A question goes with the table it was asked on, so it is asked in the turn the search is to play: of a Quick-Play
    // Spell Set a turn before.
    let uid = t.hand(0).into_iter().find(|uid| t.duel().options(*uid).iter().any(|o| o.label == "Destroy"));
    let uid = uid.expect("a Quick-Play Spell in the hand");
    let at = t.hand(0).iter().position(|it| *it == uid).expect("a place") + 1;
    t.played(&format!("set h{at}"));
    end(&mut t);
    t.duels(|d, app| assert!(d.use_shortcut(app, uid, None), "{:?}", d.problem));
    assert!(t.duel().choosing().is_some_and(|c| !c.another), "{}", t.note());
    settled(&mut t, true);
    t.pass(1_000);
    assert!(idle(&t) && t.state().turn == 2, "it is not cued yet");
    while t.duel().choosing().is_some() {
        t.key("escape");
    }
    until(&mut t, "its turn's end", |t| t.state().turn == 3 && idle(t));
}

/// What it leaves of the person's: whose the next move is, and where that move is to go in the log.
#[test]
fn it_puts_back_what_it_borrowed() {
    let mut t = seated(7);
    slowly(&mut t);
    end(&mut t);
    t.duels(|d, _| d.insert_after = Some(3));
    until(&mut t, "its turn's end", |t| t.state().turn == 3 && idle(t));
    assert_eq!(t.duel().insert_after, Some(3), "the person's place in the log is the person's");
    t.duels(|d, _| d.insert_after = None);
    let from = t.entries();
    t.played("lp -100");
    let (_, by) = made(&t, from).remove(0);
    assert_eq!((by.by.as_str(), by.engine.as_deref()), (Provenance::PERSON, None));
    assert_eq!(by.ai_seat, Some(1), "with Ai's seat still held");
}

/// The seat it takes is the one it is given, and with Everything known it says so of every move.
#[test]
fn it_plays_the_first_seat_too_and_with_every_card_open() {
    let mut t = bench::desk(7);
    settled(&mut t, true);
    t.window.hands.app.update_settings(|s| {
        s.duel.ai_seat = 0;
        s.duel.ai_knowledge = "full".into();
    });
    let from = t.entries();
    t.duels(|_, _| ());
    until(&mut t, "its turn's end", |t| t.state().turn == 2 && idle(t));
    let moves = made(&t, from);
    let its: Vec<_> = moves.iter().filter(|(_, by)| by.by == Provenance::AI).collect();
    assert!(its.len() > 1, "{moves:?}");
    assert!(its.iter().all(|(seat, by)| *seat == Some(0)
        && by.ai_seat == Some(0)
        && by.ai_knows.as_deref() == Some("full")
        && by.engine.as_deref() == Some("search-v0")));
}

/// What it may know changes what it does, on one deal or another.
#[test]
fn what_it_knows_is_what_it_plays_by() {
    let played = |seed: i64, knows: &str| {
        let mut t = bench::desk(seed);
        settled(&mut t, true);
        t.window.hands.app.update_settings(|s| s.duel.ai_knowledge = knows.into());
        let from = t.entries();
        end(&mut t);
        until(&mut t, "a rest", |t| idle(t) && t.entries() > from);
        let game = t.duel().game.as_ref().expect("a duel");
        game.entries[from..].iter().map(|e| e.action.clone()).collect::<Vec<_>>()
    };
    let differs = (1..9).filter(|seed| played(*seed, "self") != played(*seed, "full")).count();
    assert!(differs > 0, "with every card open it finds what it could not see");
}

/// Its moves are made at the pace the person chose, so each can be seen.
#[test]
fn it_waits_between_its_moves() {
    let took = |pace: i32| {
        let mut t = seated(7);
        t.window.hands.app.update_settings(|s| s.duel.ai_pace = pace);
        let from = t.entries();
        let begun = std::time::Instant::now();
        end(&mut t);
        until(&mut t, "its turn's end", |t| t.state().turn == 3 && idle(t));
        let game = t.duel().game.as_ref().expect("a duel");
        let groups: std::collections::BTreeSet<i32> =
            game.entries[from..].iter().filter(|e| e.fx.is_some()).map(|e| e.group).collect();
        (begun.elapsed().as_millis(), u128::try_from(groups.len()).expect("a few"))
    };
    // The quicker of two: a machine busy during one of them says nothing of the search's own time.
    let quick = took(0).0.min(took(0).0);
    let (slow, moves) = took(400);
    assert!(moves > 0 && slow >= quick / 2 + moves * 400, "{moves} moves in {slow} ms, {quick} at once");
}

/// An attack stands on the table before what it comes to, or nobody at the table sees which monster struck.
#[test]
fn its_attack_is_seen_before_what_it_comes_to() {
    let mut t = seated(7);
    slowly(&mut t);
    let (made, seen) = (std::cell::Cell::new(0), std::cell::Cell::new(0));
    for turn in [3, 5, 7] {
        end(&mut t);
        until(&mut t, "its turn's end", |t| {
            let game = t.duel().game.as_ref().expect("a duel");
            let attacks =
                |e: &neue_core::duel::log::DuelEntry| matches!(e.action, DuelAction::Attack(_)) && e.seat == Some(1);
            made.set(game.entries.iter().filter(|e| attacks(e)).count());
            let shows = game.entries.last().is_some_and(attacks);
            seen.set(seen.get() + usize::from(shows));
            assert!(!shows || !t.window.has("duel:battle:apply"), "it applies its own battles");
            t.state().turn == turn && idle(t)
        });
    }
    assert!(made.get() > 0, "it attacks in three turns");
    assert!(seen.get() >= made.get(), "{} attacks, looked at {} times", made.get(), seen.get());
}

/// While it plays, the log's foot says whose turn it is, and an End turn pressed once too often does not end it, nor the
/// person's next one with it.
#[test]
fn its_turn_is_said_and_is_its_own_to_end() {
    let mut t = seated(7);
    slowly(&mut t);
    t.window.settled();
    assert!(t.window.says("Your turn") && !t.window.says("Your move"), "{:?}", t.window.said());
    end_and_look(&mut t);
    let mut said = None;
    t.window.hands.app.with(|d: &mut Duels, app| {
        assert!(!d.go_phase(app, None, true));
        said.clone_from(&d.problem);
    });
    assert_eq!(said.as_deref(), Some("Sam is still playing its turn."));
    t.window.hands.lay_out();
    assert!(t.window.says("Sam's turn"), "{:?}", t.window.said());
    until(&mut t, "its turn's end", |t| t.state().turn == 3 && idle(t));
    t.window.settled();
    assert!(t.window.says("Your turn"));
    t.window.hands.app.with(|d: &mut Duels, app| assert!(d.go_phase(app, None, true)));
}

/// Its link waits for the person's answer, and nothing it is at is thought of then: the keys that move a turn on end neither its
/// turn nor its phase with the chain open. Put back by Undo, the table is the person's to go on from.
#[test]
fn a_link_of_its_own_is_answered_before_its_turn_moves_on() {
    let mut t = seated(5);
    end(&mut t);
    until(&mut t, "a link of its own", |t| idle(t) && !t.state().chain.is_empty());
    let stood = |t: &Table| (t.state().turn, t.state().phase, t.entries());
    let was = stood(&t);
    for key in ["n", "shift n"] {
        t.key(key);
        assert_eq!(stood(&t), was, "{key}");
        assert_eq!(t.note(), "Sam waits for your answer first: No response, or Respond.", "{key}");
    }
    t.duels(|d, app| assert!(d.pass(app)));
    played_out(&mut t, 3);
    t.key("n");
    assert_ne!(t.state().phase, DuelPhase::Draw, "the person's own turn is theirs");
}

/// A duel that is over waits on nobody.
#[test]
fn it_makes_nothing_of_a_duel_that_has_ended() {
    let mut t = bench::desk(7);
    settled(&mut t, false);
    end(&mut t);
    t.played("concede");
    settled(&mut t, true);
    let was = t.log();
    t.duels(|_, _| ());
    assert!(idle(&t));
    t.pass(1_000);
    assert_eq!(t.log(), was);
}

/// The dialog as it is set: what is chosen in medium, the rest quiet, and what each choice means under it.
#[test]
fn the_dialog_says_what_is_chosen_and_what_it_means() {
    let mut t = bench::desk(7);
    settled(&mut t, false);
    t.window.hands.app.update_settings(|s| s.duel.ai_strength = "strong".into());
    t.click("duel:bar:table");
    t.choose("Ai and combos\u{2026}");
    assert!(t.window.mentions("Strong: 25,000 engine moves over 16 guesses at your hand"), "{:?}", t.window.said());
    let names = common::table::NAMES;
    t.window.is_set(&[
        ("tm", names[1]),
        ("tq", names[0]),
        ("tm", "Search"),
        ("tq", "Ai"),
        ("tm", "Play this turn, Search"),
    ]);
    let each = [
        (
            "knows",
            ["Its seat's eyes", "Auto", "Everything"],
            ["the honest opponent.", "with its reason.", "not for a fair duel."],
        ),
        ("strength", ["Fast", "Strong", "Max"], ["for casual play.", "it plays its best.", "costs the most."]),
    ];
    for (name, words, means) in each {
        for i in 0..3 {
            t.click(&format!("duel:ai:{name}:{i}"));
            for k in 0..3 {
                t.window.is_set(&[(if k == i { "tm" } else { "tq" }, words[k])]);
                assert_eq!(t.window.said().iter().any(|w| w.ends_with(means[k])), k == i, "{name} {i} {k}");
            }
        }
    }
    for (i, (ms, words)) in [(0, "At once"), (250, "Quick"), (450, "Watchable"), (900, "Slow")].into_iter().enumerate()
    {
        t.click(&format!("duel:ai:pace:{i}"));
        assert_eq!(t.window.hands.app.settings().duel.ai_pace, ms);
        t.window.is_set(&[("tm", words)]);
    }
    for (name, field) in
        [("duel:ai:itself:", "Takes its seat's turns by itself"), ("duel:combo:draw:", "Draw for each turn's player")]
    {
        let captions = |t: &Table| {
            let presses = t.window.hands.page.presses();
            ["on", "off"].map(|way| {
                let (press, _) = presses.iter().find(|(p, _)| p.name == format!("{name}{way}")).expect("there");
                assert_eq!(press.label.as_deref(), Some(field));
                press.caption.clone()
            })
        };
        for _ in 0..2 {
            let duel = &t.window.hands.app.settings().duel;
            let on = if name.starts_with("duel:ai:") { duel.ai_plays } else { duel.auto_draw };
            let words = if on { [None, Some("Turn off")] } else { [Some("Turn on"), None] };
            assert_eq!(captions(&t).each_ref().map(Option::as_deref), words, "{field}");
            t.click(&format!("{name}{}", if on { "off" } else { "on" }));
        }
    }
    t.click("duel:combo:draw:off");
    assert!(t.window.mentions("Each turn starts in the Draw Phase with nothing drawn"), "{:?}", t.window.said());
    t.click("duel:combo:draw:on");
    assert!(t.window.mentions("pauses the draw until Ai has answered."));
    t.click("duel:ai:player:0");
    t.window.is_set(&[("tm", "Play this turn, Ai")]);
    // One player's table has no other seat to give away.
    t.key("escape");
    let mut header = t.duel().game.as_ref().expect("a duel").header.clone();
    (header.id, header.solo) = ("alone".into(), true);
    t.duels(|d, app| d.start(app, &header));
    t.click("duel:bar:table");
    t.choose("Ai and combos\u{2026}");
    for gone in ["Plays", "Player", "Takes its seat's turns by itself"] {
        assert!(!t.window.says(gone), "{gone}");
    }
    assert!(t.window.says("Knows") && t.window.says("Strength") && t.window.says("Pace"));
}

/// Kept words nobody knows read as Kotlin reads them: the last of what it may know, and Strong.
#[test]
fn a_setting_of_another_version_is_said_as_kotlin_says_it() {
    let mut t = bench::desk(7);
    settled(&mut t, false);
    t.window.hands.app.update_settings(|s| {
        s.duel.ai_knowledge = "odd".into();
        s.duel.ai_strength = "odd".into();
    });
    t.click("duel:bar:table");
    t.choose("Ai and combos\u{2026}");
    assert!(
        t.window.mentions("not for a fair duel.") && t.window.mentions("it plays its best."),
        "{:?}",
        t.window.said()
    );
}

/// What it guesses the person holds, it guesses from what its seat has seen: dealt other cards face down, the person's hand and
/// Deck change nothing it does; with every card open to it, they do.
#[test]
fn it_plays_the_same_whatever_the_person_holds_unseen() {
    let played = |seed: i64, turned: usize, knows: &str| {
        let mut t = bench::desk(seed);
        t.window.hands.app.update_settings(|s| s.duel.ai_knowledge = knows.into());
        t.duels(|d, _| {
            let game = d.game.as_ref().expect("a duel");
            let mut record = game.record("", None, None, 0);
            record.header.seats[0].main.rotate_left(turned);
            d.game = Some(DuelGame::of(&record).expect("it is dealt"));
        });
        let state = t.state();
        let codes = state.seats[0].pile(PileKind::Hand).iter().map(|uid| state.card(*uid).expect("a card").code);
        let hand: Vec<i32> = codes.collect();
        settled(&mut t, true);
        let from = t.entries();
        end(&mut t);
        until(&mut t, "a rest", |t| idle(t) && t.entries() > from);
        let game = t.duel().game.as_ref().expect("a duel");
        let moves: Vec<_> = game.entries[from..]
            .iter()
            .filter(|e| e.seat == Some(1))
            .map(|e| (e.action.clone(), e.fx.clone()))
            .collect();
        (hand, moves)
    };
    let mut open = 0;
    for seed in 1..7 {
        let (hand, moves) = played(seed, 0, "self");
        for turned in [5, 17] {
            let (other, its) = played(seed, turned, "self");
            assert_ne!(hand, other, "the person holds other cards");
            assert_eq!(its, moves, "seed {seed}: it can have seen neither hand");
        }
        open += usize::from(played(seed, 0, "full").1 != played(seed, 17, "full").1);
    }
    assert!(open > 0, "with every card open it plays by what it sees");
}

// ---- two monsters of equal ATK --------------------------------------------------------------------------------------

/// The attack of `by`'s monster on one of equal ATK is declared, at the person's own table; the attacker and its target.
fn even(t: &mut Table, by: i32) -> (i32, i32) {
    if by == 1 {
        t.duels(|d, app| assert!(d.act(app, &[DuelAction::EndTurn], Some(0))));
    } else {
        // Nobody attacks in the first turn.
        for seat in [0, 1] {
            t.duels(|d, app| assert!(d.act(app, &[DuelAction::EndTurn], Some(seat))));
        }
    }
    let atk = |code: i32| fx_ref::cards().iter().find(|c| c.id.0 == code).and_then(|c| c.atk).filter(|n| *n > 0);
    let s = t.state().clone();
    let of = |seat: i32| s.cards.values().filter(move |c| c.owner == seat).filter_map(|c| Some((c.uid, atk(c.code)?)));
    let extra = |uid: i32| s.seats.iter().any(|x| x.extra.contains(&uid));
    let main = |seat: i32| of(seat).filter(|(uid, _)| !extra(*uid)).collect::<Vec<_>>();
    let mut pairs = main(by).into_iter().flat_map(|a| main(1 - by).into_iter().map(move |b| (a, b)));
    let ((mine, _), (theirs, _)) = pairs.find(|(a, b)| a.1 == b.1).expect("two of equal ATK");
    for (uid, seat) in [(mine, by), (theirs, 1 - by)] {
        let to = zone(seat, ZoneKind::Monster, 2);
        let up = Some(neue_core::board::board_card::CardPosition::FaceUpAtk);
        let put = DuelAction::Move(action::Move { uid, to, pos: up, how: None, over: false });
        t.duels(|d, app| assert!(d.act(app, &[put], Some(seat))));
    }
    bench::phase(t, DuelPhase::Battle);
    let attack = DuelAction::Attack(action::Attack { seat: by, attacker: mine, target: Some(theirs) });
    t.duels(|d, app| assert!(d.act(app, &[attack], Some(by))));
    (mine, theirs)
}

fn both_gone(t: &Table, (mine, theirs): (i32, i32), who: &str) {
    for uid in [mine, theirs] {
        let at = t.state().place_of(uid);
        assert!(
            at.as_ref().is_some_and(|p| matches!(p, action::Place::Pile(p) if p.kind == PileKind::Gy)),
            "{who}: {uid} is at {at:?}"
        );
    }
}

/// At the person's table both are destroyed, whoever attacked and whoever settles it: the search, the person's press and the
/// person's line.
#[test]
fn two_monsters_of_equal_atk_both_go_at_the_persons_table() {
    let mut t = bench::desk(5);
    settled(&mut t, false);
    let fought = even(&mut t, 1);
    settled(&mut t, true);
    until(&mut t, "the battle fought", |t| !t.stands(1, fought.0));
    until(&mut t, "its rest", idle);
    both_gone(&t, fought, "the search attacked");
    for by_line in [false, true] {
        let mut t = bench::desk(5);
        settled(&mut t, false);
        let fought = even(&mut t, 0);
        if by_line {
            t.spot_line("g m3; g om3");
        } else {
            t.click("duel:battle:apply");
        }
        both_gone(&t, fought, "the person attacked");
    }
}

/// The same with Ai in the seat, by the moves it types, its own monster first and the person's first.
#[test]
fn ai_sends_both_of_equal_atk_whichever_it_names_first() {
    for ops in [r#"["g m3; g om3"]"#, r#"["g m3", "g om3"]"#, r#"["g om3", "g m3"]"#] {
        for by in [1, 0] {
            let mut t = bench::desk(5);
            settled(&mut t, false);
            let fought = even(&mut t, by);
            let said = ai_acts(&mut t, ops);
            // The person's own attack is the person's to settle, but a player may send what is destroyed to the GY.
            both_gone(&t, fought, &format!("{ops}, seat {by} attacked: {said}"));
        }
    }
}

fn ai_acts(t: &mut Table, ops: &str) -> String {
    let calls = t.window.hands.app.with(|host: &mut Host, _| host.calls());
    let input = neue_core::json::parse(&format!(r#"{{"ops": {ops}, "pace_ms": 0}}"#)).expect("JSON");
    let input = input.as_object().expect("an object").clone();
    let call = ToolUse { id: "c".into(), name: "duel_act".into(), input, extra: None, extra_from: String::new() };
    let waiting = calls.ask(call, Caller::default);
    let said = std::cell::RefCell::new(None);
    until(t, "its answer", |_| {
        if said.borrow().is_none() {
            *said.borrow_mut() = waiting.now();
        }
        said.borrow().is_some()
    });
    t.still();
    said.into_inner().expect("an answer").content
}

/// B1035 at the person's own table: the attack on their Set monster is fought, and not left behind as the search goes on.
#[test]
fn an_attack_on_the_persons_set_monster_is_fought() {
    use neue_core::board::board_card::CardPosition::{FaceDownDef, FaceUpAtk};
    let mut t = bench::desk(5);
    settled(&mut t, false);
    t.duels(|d, app| assert!(d.act(app, &[DuelAction::EndTurn], Some(0))));
    let atk = |code: i32| fx_ref::cards().iter().find(|c| c.id.0 == code).and_then(|c| c.atk).unwrap_or(0);
    let s = t.state().clone();
    let one = |seat: i32, of: std::ops::Range<i32>| {
        let extra = |uid: i32| s.seats.iter().any(|x| x.extra.contains(&uid));
        s.cards.values().find(|c| c.owner == seat && !extra(c.uid) && of.contains(&atk(c.code))).expect("a monster").uid
    };
    let (theirs, mine) = (one(0, 1..1400), one(1, 2100..9000));
    for (uid, seat, pos) in [(mine, 1, FaceUpAtk), (theirs, 0, FaceDownDef)] {
        let to = zone(seat, ZoneKind::Monster, 2);
        let put = DuelAction::Move(action::Move { uid, to, pos: Some(pos), how: None, over: false });
        t.duels(|d, app| assert!(d.act(app, &[put], Some(seat))));
    }
    settled(&mut t, true);
    bench::phase(&mut t, DuelPhase::Battle);
    let attacked = |t: &Table| {
        t.duel().game.as_ref().is_some_and(|g| g.played().iter().any(|e| matches!(e.action, DuelAction::Attack(_))))
    };
    until(&mut t, "its attack", attacked);
    // Whoever turns the monster up, the turn does not go on before the battle.
    until(&mut t, "the battle, or the turn gone on without it", |t| {
        !t.stands(0, theirs) || t.state().phase != DuelPhase::Battle
    });
    assert!(!t.stands(0, theirs), "it left the Battle Phase with its attack never fought");
}

/// An attack the person answered by hand with a card that has no written effect: the search does not fight it, says so once in
/// the log beside it, and goes on with its turn.
#[test]
fn an_attack_answered_by_an_unwritten_card_is_left_to_the_person() {
    let mut t = bench::desk(5);
    settled(&mut t, false);
    let (mine, theirs) = even(&mut t, 1);
    let written = t.duel().effects.written().expect("the bench's effects").book.clone();
    let s = t.state().clone();
    let blank = |u: &&i32| s.card(**u).is_some_and(|c| !written.has(c.code));
    let hand = s.seats[0].hand.iter().chain(s.seats[0].deck.iter()).find(blank).copied();
    let link = action::ChainAdd { seat: 0, uid: hand, note: "it is negated".into(), targets: Vec::new() };
    for a in [DuelAction::ChainAdd(link), DuelAction::ChainResolve] {
        t.duels(|d, app| assert!(d.act(app, &[a], Some(0)), "{:?}", d.problem));
    }
    let says = |t: &Table| {
        let g = t.duel().game.as_ref().expect("a duel");
        let held = |a: &DuelAction| matches!(a, DuelAction::Note(n) if n.text.contains("is not written here"));
        g.played().iter().filter(|e| held(&e.action)).count()
    };
    settled(&mut t, true);
    until(&mut t, "the turn handed back", |t| t.state().active == 0 && idle(t));
    assert_eq!(says(&t), 1);
    for uid in [mine, theirs] {
        assert!(!matches!(t.state().place_of(uid), Some(action::Place::Pile(p)) if p.kind == PileKind::Gy), "{uid}");
    }
}

/// A direct attack answered by a card that has no written effect, whose damage the person has already taken by hand: nothing is owed,
/// so nobody is asked to apply that battle.
#[test]
fn a_battle_the_person_already_applied_is_not_asked_for_again() {
    let mut t = bench::desk(5);
    settled(&mut t, false);
    t.duels(|d, app| assert!(d.act(app, &[DuelAction::EndTurn], Some(0))));
    let written = t.duel().effects.written().expect("the bench's effects").book.clone();
    let s = t.state().clone();
    let atk = |code: i32| fx_ref::cards().iter().find(|c| c.id.0 == code).and_then(|c| c.atk).filter(|n| *n > 0);
    let main = |u: &&i32| s.card(**u).is_some_and(|c| atk(c.code).is_some());
    let mine = s.seats[1].hand.iter().chain(s.seats[1].deck.iter()).find(main).copied().expect("a monster");
    let damage = s.card(mine).and_then(|c| atk(c.code)).expect("its ATK");
    let up = Some(neue_core::board::board_card::CardPosition::FaceUpAtk);
    let to = zone(1, ZoneKind::Monster, 2);
    let put = DuelAction::Move(action::Move { uid: mine, to, pos: up, how: None, over: false });
    t.duels(|d, app| assert!(d.act(app, &[put], Some(1))));
    bench::phase(&mut t, DuelPhase::Battle);
    let attack = DuelAction::Attack(action::Attack { seat: 1, attacker: mine, target: None });
    t.duels(|d, app| assert!(d.act(app, &[attack], Some(1))));
    let blank = |u: &&i32| s.card(**u).is_some_and(|c| !written.has(c.code));
    let hand = s.seats[0].hand.iter().chain(s.seats[0].deck.iter()).find(blank).copied();
    let link = action::ChainAdd { seat: 0, uid: hand, note: "I draw".into(), targets: Vec::new() };
    let lp = DuelAction::Lp(action::Lp { seat: 0, delta: -damage, set: None });
    for a in [DuelAction::ChainAdd(link), DuelAction::ChainResolve, lp] {
        t.duels(|d, app| assert!(d.act(app, &[a], Some(0)), "{:?}", d.problem));
    }
    let left = t.state().seats[0].lp;
    settled(&mut t, true);
    until(&mut t, "the turn handed back", |t| t.state().active == 0 && idle(t));
    let g = t.duel().game.as_ref().expect("a duel");
    let held = |a: &DuelAction| matches!(a, DuelAction::Note(n) if n.text.contains("is not written here"));
    assert_eq!(g.played().iter().filter(|e| held(&e.action)).count(), 0);
    assert_eq!(t.state().seats[0].lp, left);
}
