//! The small print of the hands and keys on the duel's table: what each leaves behind it, and what it must not do besides.

use neue_pages_common as common;

use common::bench;
use common::table::{Table, zone};
use neue_core::board::board_card::{CardPosition, DuelPhase};
use neue_core::duel::action::{ChainAdd, DuelAction, Move};
use neue_core::duel::effects::fx_ref;
use neue_core::duel::log::{DuelHeader, SeatSetup};
use neue_core::duel::state::{PileKind, ZoneKind};
use neue_core::duel::verbs::DuelVerb;
use neue_core::layout::duel_focus::FocusSlot;
use neue_core::layout::duel_layout::DuelSpot;
use neue_core::model::card::{Card, CardId};
use neue_core::search::card_index::CardIndex;
use neue_kit::kit::Role;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Holding, Input};
use neue_pages::fingers::FingerPhase;
use neue_pages::pages::duel::duels::{Aim, Duels};
use neue_pages::shell::PageId;

fn down(t: &mut Table, at: (f32, f32)) {
    t.window.point(at);
    t.window.hands.dispatch(Input::Pressed(at.0, at.1, Button::Primary, false));
}

fn up(t: &mut Table, at: (f32, f32)) {
    t.window.hands.dispatch(Input::Released(at.0, at.1, Button::Primary));
    t.window.hands.clock += 1_000;
    t.still();
}

/// A link of the chain with this card behind it.
fn link(t: &mut Table, seat: i32, uid: i32) {
    let link = ChainAdd { seat, uid: Some(uid), note: "".into(), targets: Vec::new() };
    t.duels(|d, app| assert!(d.act(app, &[DuelAction::ChainAdd(link)], Some(seat))));
}

/// A phone lying down, where a Deck laid open is longer than the table: its rows turn.
fn long_pile() -> Table {
    let mut t = Table::new(Form::Phone { tall: false }, (1920, 1080), 3.0);
    t.duels(|d, _| d.open_pile(0, PileKind::Deck));
    t.still();
    assert!(t.window.has("duel:strip:later"), "more rows than are in sight");
    t
}

// ---- a mouse

#[test]
fn a_mouse_held_on_a_card_does_not_begin_picking_several() {
    let mut t = Table::desk();
    let hand = t.hand(0);
    let at = t.card(hand[0]);
    down(&mut t, at);
    t.window.hands.wait(600);
    up(&mut t, at);
    assert!(!t.duel().selecting && t.duel().selection == [hand[0]]);
    t.click_at(t.card(hand[4]), Button::Primary);
    assert_eq!(t.duel().selection, [hand[4]], "a click after it is one card");
}

#[test]
fn a_press_that_trembles_is_still_a_click() {
    let mut t = Table::desk();
    let (uid, log) = (t.held(0, true, 0), t.log());
    let at = t.card(uid);
    down(&mut t, at);
    t.window.hands.dispatch(Input::Moved(at.0 + 2.0, at.1 - 2.0));
    assert!(!t.duel().carrying);
    up(&mut t, (at.0 + 2.0, at.1 - 2.0));
    assert!(t.duel().verbs_shown() && t.duel().selection == [uid] && t.log() == log);
}

#[test]
fn a_carried_card_is_held_where_it_was_pressed() {
    let mut t = Table::desk();
    let uid = t.zone_card();
    let r = t.window.hands.page.whole(&format!("duel:card:{uid}")).expect("the card");
    let at = (r[0] + 12.0, r[1] + 20.0);
    down(&mut t, at);
    // A pointer goes a long way between two frames.
    let to = (at.0 + 160.0, at.1 - 90.0);
    t.window.hands.dispatch(Input::Moved(to.0, to.1));
    t.window.hands.lay_out();
    let now = t.window.hands.page.whole(&format!("duel:card:{uid}")).expect("the card");
    assert!((now[0] - (to.0 - 12.0)).abs() < 1.5 && (now[1] - (to.1 - 20.0)).abs() < 1.5, "{now:?} for {to:?}");
}

#[test]
fn a_box_with_shift_adds_to_what_is_picked() {
    let mut t = Table::desk();
    let uid = t.zone_card();
    t.duels(|d, _| d.selection = vec![uid]);
    let layout = t.duel().layout.borrow().clone().expect("a layout");
    let (d, [left, top, ..]) = (t.window.hands.kit.density, t.felt());
    let near = layout.pile(0, PileKind::Hand).expect("the hand");
    let from = (left + (near.left - 8.0) * d, top + (near.top - 12.0) * d);
    let to = (left + (near.right() + 4.0) * d, top + near.center_y() * d);
    t.window.point(from);
    t.window.hands.dispatch(Input::Pressed(from.0, from.1, Button::Primary, true));
    t.window.hands.dispatch(Input::Moved(to.0, to.1));
    up(&mut t, to);
    let all: Vec<i32> = std::iter::once(uid).chain(t.hand(0)).collect();
    assert_eq!(t.duel().selection, all);
}

#[test]
fn three_quick_clicks_do_the_right_buttons_deed_once() {
    let mut t = Table::desk();
    let uid = t.zone_card();
    let at = t.card(uid);
    t.window.point(at);
    for _ in 0..3 {
        t.window.hands.dispatch(Input::Pressed(at.0, at.1, Button::Primary, false));
        t.window.hands.clock += 40;
        t.window.hands.dispatch(Input::Released(at.0, at.1, Button::Primary));
        t.window.hands.clock += 60;
    }
    t.still();
    assert_eq!(t.state().chain.len(), 1, "activated once");
}

#[test]
fn a_click_past_a_waiting_aim_lets_it_go() {
    let mut t = Table::desk();
    let (trap, other) = (t.held(0, false, 0), t.zone_card());
    link(&mut t, 0, trap);
    t.duels(|d, _| d.link_target = Some(trap));
    t.click_at(t.at_zone(0, ZoneKind::Monster, 0), Button::Primary);
    assert_eq!(t.duel().link_target, None);
    t.click_at(t.card(other), Button::Primary);
    assert!(t.state().arrows.is_empty() && t.duel().inspected == Some(other));
}

#[test]
fn the_right_button_puts_a_waiting_attack_away_and_does_nothing_else() {
    let mut t = Table::desk();
    let uid = t.zone_card();
    t.duels(|d, _| d.attacking = Some(uid));
    let log = t.log();
    t.click_at(t.at_pile(0, PileKind::Deck), Button::Secondary);
    assert_eq!((t.duel().attacking, t.log()), (None, log), "no card is drawn");
}

#[test]
fn a_click_on_the_felt_leaves_the_ordering_and_its_cards() {
    let mut t = Table::desk();
    let hand = t.hand(0);
    t.duels(|d, app| {
        d.selection = hand[..2].to_vec();
        d.verb_all(app, DuelVerb::DeckTop, None);
    });
    assert!(!t.duel().ordering.as_ref().expect("the strip").bottom, "to the top, as asked");
    t.click_at(t.bare_felt(), Button::Primary);
    assert!(t.duel().ordering.is_some());
    assert_eq!(t.duel().selection, hand[..2]);
    // The right button on one of its cards drags nothing.
    let r = t.window.hands.page.whole("duel:order:card:0").expect("a card of the strip");
    let at = (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]));
    t.window.point(at);
    t.window.hands.dispatch(Input::Pressed(at.0, at.1, Button::Secondary, false));
    t.window.hands.dispatch(Input::Moved(at.0 + 200.0, at.1));
    t.window.hands.dispatch(Input::Released(at.0 + 200.0, at.1, Button::Secondary));
    t.still();
    assert_eq!(t.duel().ordering.as_ref().expect("the strip").order, hand[..2]);
}

#[test]
fn a_mouse_held_on_the_felt_asks_for_nothing_and_a_finger_for_the_command_line() {
    let mut t = Table::desk();
    let at = t.bare_felt();
    down(&mut t, at);
    t.window.hands.wait(600);
    up(&mut t, at);
    assert!(t.duel().spot.open.is_none());
    let mut t = Table::tablet();
    let at = t.bare_felt();
    t.rest(0, at);
    t.window.hands.finger(0, FingerPhase::Up, at);
    t.still();
    assert!(t.duel().spot.open.is_some());
}

// ---- a finger

#[test]
fn a_finger_across_a_long_open_pile_carries_and_up_it_turns_its_rows() {
    let mut t = long_pile();
    let first = t.pile(0, PileKind::Deck)[1];
    let at = t.card(first);
    t.window.hands.finger(0, FingerPhase::Down, at);
    t.window.hands.finger(0, FingerPhase::Moved, (at.0 + 60.0, at.1 - 20.0));
    assert!(t.duel().carrying, "sideways first");
    t.window.hands.finger(0, FingerPhase::Cancelled, at);
    t.still();
    let r = t.window.hands.page.whole(&format!("duel:card:{first}")).expect("the card");
    t.window.hands.finger(0, FingerPhase::Down, at);
    t.window.hands.finger(0, FingerPhase::Moved, (at.0 + 10.0, at.1 - (r[3] - r[1]) * 1.1));
    assert!(!t.duel().carrying);
    assert_eq!(t.duel().strip_row, 1, "up first");
    t.window.hands.finger(0, FingerPhase::Up, (at.0 + 10.0, at.1 - (r[3] - r[1]) * 1.1));
    t.still();
    assert!(t.duel().strip.is_some());
}

#[test]
fn a_finger_twice_on_the_deck_draws_and_leaves_it_shut() {
    let mut t = Table::tablet();
    let mut few = common::table::header(&t.window);
    few.seats[0].main.truncate(12);
    t.duels(|d, app| d.start(app, &few));
    t.still();
    t.double_tap(t.at_pile(0, PileKind::Deck));
    assert_eq!((t.hand(0).len(), t.duel().strip), (6, None));
}

#[test]
fn a_held_chain_offers_a_finger_the_right_buttons_clear() {
    let mut t = Table::tablet();
    let trap = t.held(0, false, 0);
    link(&mut t, 0, trap);
    let chain = t.spot(DuelSpot::Chain);
    t.rest(0, chain);
    t.window.hands.finger(0, FingerPhase::Up, chain);
    t.still();
    assert!(t.window.says("Clear the chain") && !t.window.says("Resolve the whole chain"), "{:?}", t.window.said());
    let clear = (0..6).map(|i| format!("duel:link:{i}")).find(|n| t.window.has(n) && t.read_in(n) == "Clear the chain");
    t.tap(&clear.expect("its row"));
    assert!(t.state().chain.is_empty());
}

// ---- the keys

#[test]
fn a_number_after_a_card_is_set_among_the_traps_is_one_of_their_zones() {
    let mut t = Table::desk();
    let uid = t.held(0, false, 0);
    t.duels(|d, app| assert!(d.verb(app, uid, DuelVerb::Set, Aim::default())));
    t.key("5");
    assert_eq!(t.zone(0, ZoneKind::Spell, 4), Some(uid));
    // Seconds later the number is no longer the placement's.
    t.pass(3_000);
    t.click_at(t.at_zone(0, ZoneKind::Monster, 0), Button::Primary);
    t.key("1");
    assert_eq!(t.zone(0, ZoneKind::Spell, 4), Some(uid));
}

#[test]
fn a_number_leaves_alone_a_card_put_in_a_zone_by_hand() {
    let mut t = Table::desk();
    let uid = t.held(0, true, 0);
    let two = zone(0, ZoneKind::Monster, 1);
    let aim = |_: &Duels| match two {
        neue_core::duel::action::Place::Zone(z) => Aim { zone: Some(z), ..Aim::default() },
        _ => Aim::default(),
    };
    t.duels(|d, app| assert!(d.verb(app, uid, DuelVerb::Summon, aim(d))));
    assert_eq!(t.zone(0, ZoneKind::Monster, 1), Some(uid));
    t.window.point(t.bare_felt());
    t.key("4");
    assert_eq!(t.zone(0, ZoneKind::Monster, 1), Some(uid));
}

#[test]
fn a_number_with_a_trap_under_the_focus_is_a_spell_and_trap_zone() {
    let mut t = Table::desk();
    let uid = t.held(0, false, 0);
    t.walk_to(uid);
    t.key("3");
    assert_eq!(t.zone(0, ZoneKind::Spell, 2), Some(uid));
    // The other seat's card is theirs to place.
    let theirs = t.held(1, true, 0);
    let log = t.log();
    t.walk_to(theirs);
    t.key("3");
    assert_eq!((t.note().as_str(), t.log()), ("That card is the other seat's", log));
}

#[test]
fn a_verbs_key_over_a_card_not_picked_is_that_cards_alone() {
    let mut t = Table::desk();
    let hand = t.hand(0);
    t.duels(|d, _| d.selection = hand[..2].to_vec());
    t.window.point(t.card(hand[4]));
    t.key("g");
    assert_eq!(t.pile(0, PileKind::Gy), [hand[4]]);
    t.window.point(t.card(hand[0]));
    t.key("g");
    assert_eq!(t.pile(0, PileKind::Gy).len(), 3, "over one of those picked it is all of them");
    assert!(t.duel().selection.is_empty(), "and they are let go");
}

#[test]
fn space_on_the_other_seats_card_targets_it() {
    let mut t = Table::desk();
    let uid = t.held(1, true, 0);
    t.put(uid, zone(1, ZoneKind::Monster, 2));
    let stood = t.state().card(uid).expect("a card").pos;
    t.window.point(t.card(uid));
    t.key("space");
    assert!(t.state().arrows.iter().any(|a| a.to.contains(&uid)), "{:?}", t.note());
    assert_eq!(t.state().card(uid).expect("a card").pos, stood);
}

#[test]
fn enter_on_a_pile_goes_in_and_esc_comes_out_a_layer_at_a_time() {
    let mut t = Table::desk();
    t.played("send h1 gy; send h1 gy");
    t.walk(|t| t.duel().focus() == Some(FocusSlot::Pile(0, PileKind::Gy)), "the Graveyard");
    t.key("enter");
    assert_eq!(t.duel().strip, Some((0, PileKind::Gy)));
    assert_eq!(t.duel().focus(), Some(FocusSlot::PileCard(0, PileKind::Gy, 0)), "on its first card");
    t.key("enter");
    assert!(t.duel().verbs_shown() && t.duel().verb_cursor == Some(0));
    t.key("escape");
    assert!(!t.duel().verbs_shown() && t.duel().strip.is_some(), "the verbs first");
    t.key("escape");
    assert_eq!(t.duel().strip, None);
}

#[test]
fn a_card_picked_up_by_the_keys_is_put_down_once() {
    let mut t = Table::desk();
    let uid = t.held(0, true, 0);
    t.walk_to(uid);
    t.key("shift enter");
    assert_eq!(t.duel().picked, Some(uid));
    t.walk(|t| matches!(t.duel().focus(), Some(FocusSlot::Zone(z)) if z.index == 1 && z.seat == 0 && z.kind == ZoneKind::Monster), "M2");
    t.key("enter");
    assert_eq!((t.zone(0, ZoneKind::Monster, 1), t.duel().picked), (Some(uid), None));
}

// ---- what a move leaves behind it

#[test]
fn a_word_said_leaves_insert_here_and_an_undo_leaves_the_line_picked() {
    let mut t = Table::desk();
    t.played("lp -100");
    t.played("lp -200");
    let at = i32::try_from(t.entries()).expect("a line") - 2;
    t.duels(|d, _| d.pick_line(at));
    t.duels(|d, _| d.insert_after = Some(at + 1));
    t.duels(|d, app| d.say(app, "a word"));
    assert_eq!(t.duel().insert_after, Some(at + 1), "only a move goes in the past");
    t.duels(|d, app| d.say(app, "and another"));
    t.duels(|d, _| {
        d.insert_after = None;
        d.log_pick = vec![at];
    });
    // Talk stands after the last move, so taking it back sets the lines in another order.
    t.key("ctrl z");
    assert!(t.duel().log_pick.is_empty());
    let mut t = Table::desk();
    t.played("lp -100");
    t.played("lp -200");
    let at = i32::try_from(t.entries()).expect("a line") - 2;
    t.duels(|d, _| d.pick_line(at));
    t.key("ctrl z");
    assert_eq!(t.duel().log_pick, [at], "with no talk between, the lines are the same lines");
}

#[test]
fn an_attack_never_made_ends_with_its_phase() {
    let mut t = Table::desk();
    let uid = t.zone_card();
    t.duels(|d, _| d.attacking = Some(uid));
    t.key("n");
    assert_eq!(t.duel().attacking, None);
}

#[test]
fn a_seat_changed_shuts_the_open_pile_and_a_deck_shut_offers_a_shuffle() {
    let mut t = Table::desk();
    t.played("send h1 gy");
    t.click_at(t.at_pile(0, PileKind::Gy), Button::Primary);
    t.key("tab");
    assert_eq!((t.bottom(), t.duel().strip), (1, None));
    t.key("tab");
    assert!(!t.window.has("duel:shuffle"), "a Graveyard has no order to lose");
    t.click_at(t.at_pile(0, PileKind::Deck), Button::Primary);
    t.click("duel:strip:close");
    let deck = t.pile(0, PileKind::Deck);
    t.click("duel:shuffle");
    assert_ne!(t.pile(0, PileKind::Deck), deck);
    assert!(!t.window.has("duel:shuffle"));
    // Left alone it goes by itself, and the page is drawn again without it.
    t.click_at(t.at_pile(0, PileKind::Deck), Button::Primary);
    t.click("duel:strip:close");
    assert!(t.window.has("duel:shuffle"));
    t.pass(6_100);
    assert!(!t.window.has("duel:shuffle"));
}

#[test]
fn a_ping_stands_three_seconds() {
    let mut t = Table::desk();
    let uid = t.zone_card();
    t.hold(Holding { alt: true, ..Holding::default() });
    t.click_at(t.card(uid), Button::Primary);
    t.hold(Holding::default());
    assert_eq!(t.duel().pings().len(), 1);
    t.pass(2_900);
    assert_eq!(t.duel().pings().len(), 1);
    t.pass(200);
    assert!(t.duel().pings().is_empty());
}

#[test]
fn a_card_taken_over_is_its_controllers_and_goes_back_to_its_owner() {
    let mut t = Table::desk();
    let uid = t.held(1, true, 0);
    t.put(uid, zone(1, ZoneKind::Monster, 2));
    // Carried over to the near side, the near seat controls it.
    t.carry(t.card(uid), t.at_zone(0, ZoneKind::Monster, 2));
    assert!(t.stands(0, uid), "{:?}", t.note());
    assert_eq!(t.duel().seat_for(uid), 0);
    t.duels(|d, app| assert!(d.verb(app, uid, DuelVerb::Grave, Aim::default())));
    assert_eq!(t.pile(1, PileKind::Gy), [uid], "its owner's Graveyard");
    assert_eq!(t.duel().seat_for(uid), 1);
}

#[test]
fn a_turn_that_opens_by_itself_is_the_tables_and_a_move_is_the_persons() {
    let mut t = Table::desk();
    t.key("shift n");
    let game = t.duel().game.clone().expect("a duel");
    let by = |a: &dyn Fn(&DuelAction) -> bool| {
        let e = game.entries.iter().rfind(|e| a(&e.action)).expect("such a move");
        e.by.as_ref().expect("whose it was").by.clone()
    };
    assert_eq!(by(&|a| matches!(a, DuelAction::EndTurn)), "person");
    assert_eq!(by(&|a| matches!(a, DuelAction::Draw(_))), "table");
}

#[test]
fn a_finger_picking_stops_with_the_move_it_led_to() {
    let mut t = Table::tablet();
    let uid = t.zone_card();
    let at = t.card(uid);
    t.rest(0, at);
    t.window.hands.finger(0, FingerPhase::Up, at);
    t.still();
    assert!(t.duel().selecting);
    t.duels(|d, app| assert!(d.verb(app, uid, DuelVerb::Grave, Aim::default())));
    assert!(!t.duel().selecting && t.duel().selection.is_empty());
}

#[test]
fn a_card_carried_from_the_hand_with_alt_is_set() {
    let mut t = Table::desk();
    let uid = t.held(0, true, 0);
    t.hold(Holding { alt: true, ..Holding::default() });
    t.carry(t.card(uid), t.at_zone(0, ZoneKind::Monster, 1));
    t.hold(Holding::default());
    let card = t.state().card(uid).expect("a card").clone();
    assert_eq!(card.pos, CardPosition::FaceDownDef, "Alt sets it");
    t.carry(t.card(uid), t.at_pile(0, PileKind::Gy));
    assert_eq!(t.pile(0, PileKind::Gy), [uid]);
}

// ---- what stands over the table

#[test]
fn a_battle_let_go_stays_unapplied_until_the_next_move() {
    let mut t = Table::desk();
    let (mine, theirs) = (t.zone_card(), t.held(1, true, 0));
    t.put(theirs, zone(1, ZoneKind::Monster, 2));
    t.played("bp");
    t.duels(|d, app| {
        d.attacking = Some(mine);
        assert!(d.attack(app, Some(theirs)));
    });
    t.still();
    assert!(t.window.has("duel:battle:apply"), "{:?}", t.window.said());
    let log = t.log();
    t.click("duel:battle:no");
    assert!(!t.window.has("duel:battle:apply"));
    assert_eq!(t.log(), log);
    t.duels(|d, app| d.say(app, "a word"));
    t.click("duel:battle:apply");
    assert!(t.pile(0, PileKind::Gy).contains(&mine) || t.pile(1, PileKind::Gy).contains(&theirs));
}

#[test]
fn a_press_on_the_table_lets_the_logs_box_go_and_still_does_its_own() {
    let mut t = Table::desk();
    let uid = t.zone_card();
    t.key("ctrl enter");
    assert!(t.duel_writing().is_some());
    t.click_at(t.card(uid), Button::Primary);
    assert!(t.duel_writing().is_none() && t.duel().selection == [uid]);
}

#[test]
fn a_card_in_the_hand_when_the_page_is_left_goes_nowhere() {
    let mut t = Table::desk();
    let (uid, log) = (t.held(0, true, 0), t.log());
    let to = t.at_zone(0, ZoneKind::Monster, 1);
    t.lift(t.card(uid), to);
    assert!(t.duel().carrying);
    t.window.go(PageId::Decks);
    t.window.go(PageId::Duel);
    t.still();
    assert!(!t.duel().carrying);
    t.window.hands.dispatch(Input::Released(to.0, to.1, Button::Primary));
    t.still();
    assert_eq!(t.log(), log);
}

#[test]
fn a_hand_parts_round_the_card_read_and_closes_as_it_is_lifted() {
    let mut t = Table::desk();
    let hand = t.hand(0);
    t.window.point(t.bare_felt());
    t.still();
    let rest: Vec<f32> = hand.iter().map(|u| t.card(*u).0).collect();
    t.window.point(t.card(hand[2]));
    t.still();
    let parted: Vec<f32> = hand.iter().map(|u| t.card(*u).0).collect();
    let to = t.at_zone(1, ZoneKind::Monster, 1);
    t.lift(t.card(hand[2]), to);
    t.still();
    for i in [0, 1, 3, 4] {
        assert!((t.card(hand[i]).0 - rest[i]).abs() < 0.6, "card {i}");
    }
    assert!(parted != rest || t.duel().hovered == Some(hand[2]));
}

#[test]
fn a_card_carried_out_of_a_pile_leaves_no_pile_over_the_table() {
    let mut t = Table::desk();
    t.played("send h1 gy; send h1 gy");
    t.click_at(t.at_pile(0, PileKind::Gy), Button::Primary);
    let [other, out] = t.pile(0, PileKind::Gy)[..] else { panic!("two cards") };
    let open = t.card(other);
    t.lift(t.card(out), t.at_zone(0, ZoneKind::Monster, 0));
    t.still();
    assert!(!t.has_card(other) || t.card(other) != open, "the rest of the pile is put by");
    assert!(!t.window.has("duel:strip:close"));
}

#[test]
fn several_picked_have_the_bar_and_no_verbs_beside_one_of_them() {
    let mut t = Table::desk();
    let hand = t.hand(0);
    t.click_at(t.card(hand[0]), Button::Primary);
    assert!(t.window.has("duel:verb:0"));
    t.duels(|d, _| d.selection = hand[..2].to_vec());
    t.still();
    assert!(!t.window.has("duel:verb:0") && t.window.has("duel:sel:verb:0"));
}

#[test]
fn several_of_the_other_seats_are_its_own_move_and_what_cannot_go_is_said() {
    let mut t = Table::desk();
    let theirs = t.hand(1);
    t.duels(|d, app| {
        d.selection = theirs[..2].to_vec();
        assert!(d.verb_all(app, DuelVerb::Grave, None));
    });
    let game = t.duel().game.clone().expect("a duel");
    assert_eq!(game.entries.last().expect("a move").seat, Some(1));
    // A Link Monster has no place in the Deck.
    let (extra, card) = (t.pile(0, PileKind::Extra)[0], t.hand(0)[0]);
    t.put(extra, zone(0, ZoneKind::Monster, 0));
    t.duels(|d, app| {
        d.selection = vec![extra, card];
        d.verb_all(app, DuelVerb::DeckTop, None);
        assert_eq!(d.ordering.as_ref().expect("the strip").order, [card]);
        assert_eq!(d.problem.as_deref(), Some("1 of them do not go into the Deck: left out"));
    });
}

#[test]
fn a_links_menu_is_inside_the_table_on_every_screen() {
    for (form, size, density) in [
        (Form::Desk, (1920, 1080), 1.0),
        (Form::Desk, (1280, 720), 1.0),
        (Form::Tablet, (2560, 1600), 2.0),
        (Form::Phone { tall: true }, (1080, 2400), 2.625),
        (Form::Phone { tall: false }, (2400, 1080), 2.625),
    ] {
        let mut t = Table::new(form, size, density);
        for uid in [t.held(0, false, 0), t.held(1, false, 0)] {
            link(&mut t, 0, uid);
        }
        t.duels(|d, _| (d.chain_menu, d.chain_menu_by_hold) = (Some(1), true));
        t.still();
        let [left, top, right, foot] = t.felt();
        let rows: Vec<_> = t.window.hands.page.presses();
        let rows: Vec<_> = rows.into_iter().filter(|(p, _)| p.name.starts_with("duel:link:")).collect();
        assert_eq!(rows.len(), 6);
        for (press, r) in rows {
            let inside = r[0] >= left && r[1] >= top && r[2] <= right && r[3] <= foot;
            assert!(inside, "{form:?} {size:?}: {} at {r:?} of {:?}", press.name, t.felt());
        }
    }
}

/// B1065: what each plate of a row of four monsters shows in a window, and where its words stand; the third lies in Defense
/// Position. None where no plate is drawn.
fn plates(form: Form, size: (i32, i32), letters: f32) -> Vec<(&'static str, [f32; 4])> {
    const MONSTERS: [(i32, i32); 4] = [(2650, 1050), (650, 1450), (950, 2150), (150, 250)];
    const BOTH: [&str; 4] = ["2650 / 1050", "650 / 1450", "950 / 2150", "150 / 250"];
    let mut t = Table::bare(form, size, 1.0);
    t.window.hands.app.font_scale = letters;
    let mut cards = t.window.hands.app.builder.cards.cards().to_vec();
    let like = cards.iter().find(|c| c.type_name == "Effect Monster").expect("a monster").clone();
    let codes = [900_004_100, 900_004_101, 900_004_102, 900_004_103];
    cards.extend(codes.iter().zip(MONSTERS).map(|(code, (atk, def))| Card {
        id: CardId(*code),
        name: format!("Made-up Lantern {code}"),
        atk: Some(atk),
        def: Some(def),
        ..like.clone()
    }));
    t.window.hands.app.builder.cards = CardIndex::build(cards).into();
    let main: Vec<i32> = codes.iter().copied().cycle().take(40).collect();
    let seat = |name: &str| SeatSetup { name: name.into(), main: main.clone(), ..SeatSetup::default() };
    let header =
        DuelHeader { id: "plates".into(), seed: 3, seats: vec![seat("One"), seat("Two")], ..DuelHeader::default() };
    t.duels(|d, app| d.start(app, &header));
    for (index, code) in (0..).zip(codes) {
        let s = t.state();
        let mine = t.hand(0).into_iter().chain(t.pile(0, PileKind::Deck));
        let uid = mine.into_iter().find(|uid| s.card(*uid).is_some_and(|c| c.code == code)).expect("a copy");
        let pos = if index == 2 { CardPosition::FaceUpDef } else { CardPosition::FaceUpAtk };
        let put = Move { uid, to: zone(0, ZoneKind::Monster, index), pos: Some(pos), how: None, over: false };
        t.duels(|d, app| assert!(d.act(app, &[DuelAction::Move(put)], Some(0)), "{:?}", d.problem));
    }
    t.still();
    let read = t.window.hands.page.readings();
    let at = |words: &str| read.iter().find(|r| r.value == words).map(|r| r.exact);
    let one = |((atk, def), both): ((i32, i32), &'static str)| {
        let (first, second) = (at(&atk.to_string()), at(&def.to_string()));
        let told = at(&format!("{atk} ATK, {def} DEF"));
        assert_eq!(
            told.is_none(),
            first.is_some() && second.is_some(),
            "{both}: a number is not shown, and both are not told"
        );
        let shows = if told.is_none() {
            both
        } else if first.is_some() {
            atk_alone(both)
        } else {
            def_alone(both)
        };
        first.or(second).map(|at| (shows, at))
    };
    MONSTERS.into_iter().zip(BOTH).filter_map(one).collect()
}

fn atk_alone(both: &str) -> &str {
    both.split(" / ").next().expect("its ATK")
}

fn def_alone(both: &str) -> &str {
    both.split(" / ").last().expect("its DEF")
}

/// On a phone a plate cut its second number away. Where both do not fit, the number that battles stands alone.
#[test]
fn a_plate_shows_both_numbers_where_there_is_room_and_else_the_one_that_battles() {
    let shown = |form, size, letters| plates(form, size, letters).into_iter().map(|(says, _)| says).collect::<Vec<_>>();
    let phone = Form::Phone { tall: true };
    assert_eq!(shown(phone, (411, 890), 1.0), ["2650", "650", "2150", "150"]);
    assert_eq!(shown(phone, (360, 700), 1.0), [""; 0], "a card narrower than a plate is drawn on");
    let (wide, all) = ((1440, 950), ["2650 / 1050", "650 / 1450", "950 / 2150", "150 / 250"]);
    assert_eq!(shown(Form::Tablet, wide, 1.0), ["2650", all[1], all[2], all[3]]);
    assert_eq!(shown(Form::Tablet, wide, 1.3), ["2650", "650", all[2], "150"], "larger letters need more");
    assert_eq!(shown(Form::Desk, (1920, 1080), 1.0), all);
}

/// The size is the row's, never a card's: its plates are of one height, and those of the cards that stand are on one line.
#[test]
fn a_row_s_plates_are_of_one_size_and_on_one_line() {
    let phone = Form::Phone { tall: true };
    for (form, size, letters) in [
        (phone, (411, 890), 1.0),
        (phone, (411, 890), 1.3),
        (Form::Tablet, (1280, 800), 1.0),
        (Form::Tablet, (1280, 800), 1.3),
        (Form::Tablet, (800, 1280), 1.3),
        (Form::Desk, (1920, 1080), 1.0),
    ] {
        let found = plates(form, size, letters);
        assert_eq!(found.len(), 4, "{size:?}, {letters}");
        let lines: Vec<_> = [0, 1, 3].map(|i| (found[i].1[1].round(), found[i].1[3].round())).into();
        assert!(lines.iter().all(|line| *line == lines[0]), "{size:?}, {letters}: {found:?}");
        let high = |at: [f32; 4]| (at[3] - at[1]).round();
        assert!(
            found.iter().all(|(_, at)| (high(*at) - high(found[0].1)).abs() < 0.5),
            "{size:?}, {letters}: {found:?}"
        );
    }
}

/// One way a person does it to a card.
type Way<'a> = &'a dyn Fn(&mut Table, i32);

/// B1192: a Field Spell carried onto one's own, pressed by its key's verb or typed goes there, the old one to the GY; both are
/// said in the log, and one Undo takes both back.
#[test]
fn another_field_spell_goes_over_ones_own_and_one_undo_takes_it_back() {
    const GROUNDS: i32 = 900_000_051;
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    t.window.hands.app.builder.renew_pool(CardIndex::build(fx_ref::cards()));
    let seat = || SeatSetup { main: vec![GROUNDS; 40], ..SeatSetup::default() };
    let header = DuelHeader { id: "fields".into(), seed: 3, seats: vec![seat(), seat()], ..DuelHeader::default() };
    t.duels(|d, app| d.start(app, &header));
    t.still();
    let hand = t.hand(0);
    let field = zone(0, ZoneKind::Field, 0);
    t.put(hand[0], field);
    let there = |t: &Table| (t.zone(0, ZoneKind::Field, 0), t.pile(0, PileKind::Gy), t.hand(0).len());
    let before = there(&t);
    let each: [Way<'_>; 3] = [
        &|t, uid| t.carry(t.card(uid), t.at_zone(0, ZoneKind::Field, 0)),
        &|t, uid| assert!(t.duels(|d, app| d.verb(app, uid, DuelVerb::Set, Aim::default()))),
        &|t, uid| {
            let line = format!("place h{} in fz", t.hand(0).iter().position(|u| *u == uid).expect("held") + 1);
            t.played(&line);
        },
    ];
    for (i, way) in each.iter().enumerate() {
        let cursor = |t: &Table| t.duel().game.as_ref().map_or(0, |g| g.cursor);
        let was = cursor(&t);
        way(&mut t, hand[1]);
        t.still();
        assert_eq!(there(&t), (Some(hand[1]), vec![hand[0]], before.2 - 1), "way {i}: {}", t.note());
        assert!(cursor(&t) >= was + 2, "both are in the log");
        t.duels(|d, app| d.undo(app));
        t.still();
        assert_eq!(there(&t), before, "way {i}, taken back by one Undo");
    }
}

/// Every screen the duel's table is looked at on, and one that is played by a finger.
const SCREENS: [(Form, (i32, i32), f32); 8] = [
    (Form::Desk, (1920, 1080), 1.0),
    (Form::Desk, (1280, 720), 1.0),
    (Form::Desk, (900, 800), 1.0),
    (Form::Tablet, (2560, 1600), 2.0),
    (Form::Tablet, (1600, 2560), 2.0),
    (Form::Phone { tall: true }, (1080, 2400), 2.625),
    (Form::Phone { tall: true }, (720, 1280), 2.0),
    (Form::Phone { tall: false }, (2400, 1080), 2.625),
];

/// A monster of the near seat's in the middle, and its Battle Phase.
fn in_battle(form: Form, size: (i32, i32), density: f32) -> (Table, i32) {
    let mut t = Table::new(form, size, density);
    let mine = t.zone_card();
    bench::phase(&mut t, DuelPhase::Battle);
    t.still();
    (t, mine)
}

/// The middle of the other seat's life points.
fn life(t: &Table) -> (f32, f32) {
    let slot = t.duel().layout.borrow().as_ref().and_then(|l| l.score_of(1)).expect("their life points");
    let ([left, top, ..], d) = (t.felt(), t.window.hands.kit.density);
    (left + slot.center_x() * d, top + slot.center_y() * d)
}

/// Where these words stand in the window.
fn stand(t: &Table, words: &str) -> [f32; 4] {
    let readings = t.window.hands.page.readings();
    let all: Vec<_> = readings.into_iter().filter(|r| r.value == words).map(|r| r.exact).collect();
    assert_eq!(all.len(), 1, "{words:?} is said once");
    all[0]
}

/// B1076: a monster carried onto the other player's life points says what letting go does, whole, inside the table and its
/// rails, clear of the card and of the finger that carries it.
#[test]
fn what_letting_go_does_is_read_whole_over_their_life_points_on_every_screen() {
    for (form, size, density) in SCREENS {
        let (mut t, mine) = in_battle(form, size, density);
        let (from, to) = (t.card(mine), life(&t));
        let whole = {
            let kit = &t.window.hands.kit;
            kit.width_of("Attack directly", Role::Label) as f32
        };
        if form == Form::Desk {
            t.lift(from, to);
        } else {
            t.window.hands.finger(0, FingerPhase::Down, from);
            for i in 1..=8_u8 {
                t.window.hands.clock += 16;
                let part = f32::from(i) / 8.0;
                let at = (from.0 + (to.0 - from.0) * part, from.1 + (to.1 - from.1) * part);
                t.window.hands.finger(0, FingerPhase::Moved, at);
            }
        }
        t.window.hands.lay_out();
        let r = stand(&t, "Attack directly");
        let card = t.window.hands.page.whole(&format!("duel:card:{mine}")).expect("the card carried");
        let told = format!("{form:?} {size:?}: the words at {r:?}, the card at {card:?}, the finger at {to:?}");
        assert!(r[2] - r[0] >= whole - 0.5, "cut: {told}");
        let [left, top, right, foot] = t.felt();
        let (left, right) = {
            let layout = t.duel().layout.borrow();
            let l = layout.as_ref().expect("a layout");
            let at = |x: f32| left + x * density;
            (l.inspector.map_or(left, |s| at(s.right())), l.log.map_or(right, |s| at(s.left)))
        };
        assert!(r[0] >= left && r[1] >= top && r[2] <= right + 1.0 && r[3] <= foot, "outside: {told}");
        assert!(r[2] <= card[0] || r[0] >= card[2] || r[3] <= card[1] || r[1] >= card[3], "under the card: {told}");
        let under = r[0] < to.0 && to.0 < r[2] && r[1] < to.1 + 22.0 * density && r[3] > to.1 - 22.0 * density;
        assert!(!under, "under the finger: {told}");
    }
}

/// B1077: the attack's arrow lies over their life points until its damage is applied, and then goes; an Undo brings it back.
#[test]
fn the_attacks_arrow_goes_as_its_battle_is_applied() {
    let (mut t, mine) = in_battle(Form::Desk, (1920, 1080), 1.0);
    let (from, (x, y)) = (t.card(mine), life(&t));
    // A little of the table two thirds of the way.
    let (over, down) = ((from.0 + (x - from.0) * 0.7) as i32, (from.1 + (y - from.1) * 0.7) as i32);
    let area = [over - 30, down - 30, over + 30, down + 30];
    let clear = t.window.dark(area);
    t.carry(from, (x, y));
    assert_eq!(t.state().attacks.len(), 1);
    let arrow = t.window.dark(area);
    assert!(arrow > clear + 1_000, "{arrow} {clear}");
    t.click("duel:battle:apply");
    assert_eq!((t.state().phase, t.state().attacks.len()), (DuelPhase::Battle, 1));
    assert!(t.state().seats[1].lp < 8_000);
    assert_eq!(t.window.dark(area), clear);
    t.duels(|d, app| d.undo(app));
    t.still();
    assert_eq!(t.window.dark(area), arrow);
}

/// Ai's panel has the whole page of a tablet 600 dp wide, and is on top of it: Back puts it away (B1112, with B1111).
#[test]
fn two_fingers_on_ai_s_panel_take_back_nothing_of_the_duel_it_covers() {
    let mut t = Table::new(Form::Tablet, (600, 960), 1.0);
    let connection = r#"{"id":"one","provider":"anthropic","model":"made-up"}"#;
    t.window.hands.app.update_settings(|s| {
        (s.ai.enabled, s.ai.panel_open, s.ai.active) = (true, true, Some("one".into()));
        s.ai.connections = vec![neue_core::kotlinx::constant(connection)];
    });
    let uid = t.hand(0)[0];
    t.put(uid, common::table::onto(0, PileKind::Gy));
    t.still();
    let clock = t.window.hands.clock;
    for (phase, at) in [(FingerPhase::Down, 0), (FingerPhase::Up, 60)] {
        t.window.hands.clock = clock + at;
        for id in 0..2 {
            t.window.hands.finger(id, phase, (300.0 + 80.0 * id as f32, 500.0));
        }
    }
    t.still();
    assert_eq!(t.pile(0, PileKind::Gy), [uid]);
    assert!(t.window.hands.shell.back(&mut t.window.hands.app));
    t.still();
    let hands = &t.window.hands;
    assert_eq!(
        (hands.shell.page(), hands.app.settings().ai.panel_open),
        (PageId::Duel, false),
        "and the duel under it stays"
    );
}

/// B1248: the phase moved on, or the turn ended, with an attack's battle not applied goes on, and the note says what was
/// left. One applied, or let go with its cross, is nothing to say.
#[test]
fn a_battle_left_unapplied_is_said_as_its_phase_ends() {
    const LEFT: &str = "The last attack\u{2019}s battle was not applied:";
    let ways = [
        ("end", true),
        ("ep", true),
        ("ep; say a word", true),
        ("spot end", true),
        ("spot ep; say a word", true),
        ("end key", true),
        ("apply", false),
        ("let go", false),
    ];
    for (way, left) in ways {
        let (mut t, mine) = in_battle(Form::Desk, (1920, 1080), 1.0);
        let (from, to) = (t.card(mine), life(&t));
        t.carry(from, to);
        assert_eq!(t.state().attacks.len(), 1);
        let turn = t.state().turn;
        match way {
            "end" | "ep" | "ep; say a word" => t.played(way),
            "spot end" | "spot ep; say a word" => {
                t.key("slash");
                t.spot_types(&way[5..]);
                t.key("enter");
            }
            "end key" => {
                t.duels(|d, app| d.go_phase(app, None, true));
            }
            "apply" => t.click("duel:battle:apply"),
            _ => t.click("duel:battle:no"),
        }
        if !left {
            t.duels(|d, app| d.go_phase(app, None, true));
        }
        t.still();
        assert!(t.state().turn > turn || t.state().phase == DuelPhase::End, "{way}: it goes on");
        assert_eq!(t.note().starts_with(LEFT), left, "{way}: {:?}", t.note());
        if left {
            assert!(
                t.note().contains(" damage to ") && t.note().ends_with(". Undo goes back to it."),
                "{:?}",
                t.note()
            );
            let mut undone = 0;
            while !t.window.has("duel:battle:apply") && undone < 3 {
                t.duels(|d, app| d.undo(app));
                t.still();
                undone += 1;
            }
            assert!(t.window.has("duel:battle:apply"), "{way}: Undo goes back to it");
            // To the End Phase no turn is opened, and a line of several moves is taken back whole.
            assert_eq!(
                undone,
                if way.contains("ep") { 1 } else { 2 },
                "{way}: its own step, and the next turn's opening"
            );
        }
    }
}

/// On a phone the word on the Deck's foot, and the one over the open Deck, are whole at every size of letters, and in the window: they
/// read "S…", or nothing (B1403).
#[test]
fn a_phone_reads_shuffle_whole() {
    let small = [
        (true, (1080, 2400), 2.625),
        (true, (945, 1680), 2.625),
        (false, (2400, 985), 2.625),
        (false, (1680, 945), 2.625),
    ];
    for (tall, size, density) in small {
        for letters in [1.0, 1.3, 2.0] {
            let mut t = Table::new(Form::Phone { tall }, size, density);
            t.window.hands.app.font_scale = letters;
            t.still();
            t.duels(|d, _| d.open_pile(0, PileKind::Deck));
            t.still();
            let whole = |t: &Table, name: &str, words: &[&str]| {
                let at = t.window.hands.page.press_at(name).unwrap_or_else(|| panic!("no {name}"));
                let read = t.window.hands.page.readings().into_iter().find(|r| {
                    words.contains(&&*r.value)
                        && r.exact[0] >= at[0] - 1.0
                        && r.exact[2] <= at[2] + 1.0
                        && r.exact[1] < at[3]
                        && r.exact[3] > at[1]
                });
                let read = read.unwrap_or_else(|| panic!("{size:?} x{letters}: no words in {name} at {at:?}"));
                // At the size it is set, which a narrow place may keep under the letters asked for.
                let kit = &t.window.hands.kit;
                let set = kit.clone().with_text((read.exact[3] - read.exact[1]) / kit.density / 20.0);
                let wide = set.width_of(&read.value, Role::Text) as f32;
                assert!(
                    read.exact[2] - read.exact[0] + 2.0 >= wide * 0.97,
                    "{size:?} x{letters}: {} has {:?} of {wide}",
                    read.value,
                    read.exact
                );
                assert!(
                    at[0] >= 0.0 && at[2] <= size.0 as f32 && at[3] <= size.1 as f32,
                    "{size:?} x{letters}: {at:?}"
                );
            };
            whole(&t, "duel:strip:shuffle", &["Shuffle and close", "Shuffle"]);
            assert!(t.window.has("duel:strip:close"));
            t.tap("duel:strip:close");
            t.still();
            whole(&t, "duel:shuffle", &["Shuffle"]);
            let deck = t.pile(0, PileKind::Deck);
            t.tap("duel:shuffle");
            assert_ne!(t.pile(0, PileKind::Deck), deck);
        }
    }
}

/// The keys that move the card just placed stand in the free zones where there are keys: on a phone each was "Sh…".
#[test]
fn the_zones_say_their_keys_only_where_there_are_keys() {
    for (form, size, density, keyboard, told) in [
        (Form::Desk, (1920, 1080), 1.0, false, true),
        (Form::Phone { tall: true }, (720, 1600), 2.0, false, false),
        (Form::Phone { tall: true }, (720, 1600), 2.0, true, true),
    ] {
        let mut t = Table::new(form, size, density);
        t.window.hands.app.keyboard = keyboard;
        let trap = t.held(0, false, 0);
        t.click_at(t.card(trap), Button::Primary);
        let set = t.verb("Set");
        t.click(&set);
        assert_eq!(t.window.says("Shift 2"), told, "{form:?}, keys {keyboard}: {:?}", t.window.said());
    }
}
