//! The table's one arbiter, pressed as a window presses it: what is pressed is heard once and by one thing, a gesture holds a
//! card and never a place, and nothing done at the window's edges falls through them.

use neue_pages_common as common;

use common::table::{Table, header, onto, zone};
use neue_core::duel::action::{self, DuelAction, Zone};
use neue_core::duel::state::{PileKind, ZoneKind};
use neue_core::duel::verbs::DuelVerb;
use neue_core::layout::duel_focus::FocusSlot;
use neue_core::layout::duel_layout::DuelSpot;
use neue_core::search::card_index::CardIndex;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Holding, Input};
use neue_pages::fingers::FingerPhase;
use neue_pages::pages::duel::duels::Aim;

const CTRL: Holding = Holding { ctrl: true, shift: false, alt: false };
const ALT: Holding = Holding { ctrl: false, shift: false, alt: true };

/// A table with a monster of the near seat in the middle and one of the far seat's across from it.
fn fought(mut t: Table) -> (Table, i32, i32) {
    let mine = t.held(0, true, 0);
    let theirs = t.held(1, true, 0);
    t.put(mine, zone(0, ZoneKind::Monster, 2));
    t.put(theirs, zone(1, ZoneKind::Monster, 2));
    (t, mine, theirs)
}

#[test]
fn a_click_reads_a_card_and_a_verb_over_another_presses_only_itself() {
    let mut t = Table::desk();
    let uid = t.held(0, true, 1);
    let before = t.entries();
    t.click_at(t.card(uid), Button::Primary);
    assert_eq!((t.duel().inspected, t.duel().selection.clone()), (Some(uid), vec![uid]));
    assert!(t.duel().verbs_shown());
    assert_eq!(t.entries(), before, "reading writes nothing");
    let (summoned, foot) = (t.verb("Summon"), t.window.at(&t.verb("Point at it")));
    t.click(&summoned);
    assert_eq!(t.entries(), before + 1, "one press, one move");
    assert_eq!(t.zone(0, ZoneKind::Monster, 2), Some(uid));
    assert!(!t.duel().verbs_shown(), "the menu is put away with the verb it did");
    assert_eq!(t.duel().selection, vec![uid], "and what lies under the menu heard nothing");
    let _ = foot;
}

#[test]
fn a_hand_cards_verbs_stay_where_they_are_as_the_pointer_goes_to_them() {
    let mut t = Table::desk();
    for uid in t.hand(0) {
        t.click_at(t.card(uid), Button::Primary);
        let set = t.verb("Point at it");
        let stood = t.window.at(&set);
        // The pointer leaves the card for the menu.
        t.window.hands.dispatch(Input::Moved(stood.0, stood.1));
        t.still();
        assert_eq!(t.window.at(&t.verb("Point at it")), stood, "the menu does not slide from under the pointer");
        t.key("escape");
    }
}

#[test]
fn a_hand_card_still_rises_under_the_pointer_while_a_field_card_s_verbs_are_open() {
    let (mut t, mine, _) = fought(Table::desk());
    let uid = t.hand(0)[0];
    let lying = t.card(uid);
    t.window.hands.dispatch(Input::Moved(lying.0, lying.1));
    t.still();
    let risen = t.card(uid);
    assert_ne!(risen, lying, "it rises to be read");
    t.click_at(t.card(mine), Button::Primary);
    assert!(t.duel().verbs_shown());
    t.window.hands.dispatch(Input::Moved(lying.0, lying.1));
    t.still();
    assert_eq!(t.card(uid), risen);
}

#[test]
fn a_phase_a_name_and_a_score_are_pressed_without_the_felt_hearing() {
    let mut t = Table::desk();
    let uid = t.held(0, true, 0);
    t.click_at(t.card(uid), Button::Primary);
    t.click("duel:phase:1");
    assert_eq!(t.duel().selection, vec![uid], "a click on the felt lets the selection go; this was not one");
    t.click("duel:score:0");
    assert_eq!((t.duel().lp_pad, t.duel().selection.clone()), (Some(0), vec![uid]));
    let felt = t.at_zone(0, ZoneKind::Monster, 0);
    t.click_at(felt, Button::Primary);
    assert_eq!((t.duel().lp_pad, t.duel().selection.len()), (None, 0), "the felt puts both away");
}

#[test]
fn a_carried_card_is_the_card_that_was_picked_up() {
    let mut t = Table::desk();
    let uid = t.held(0, true, 0);
    let to = t.at_zone(0, ZoneKind::Monster, 4);
    t.lift(t.card(uid), to);
    assert!(t.duel().carrying);
    // The hand is another while the card is in the air: what is held is the card, not the place it lay at.
    let moved = t.hand(0).into_iter().find(|u| *u != uid).expect("another");
    t.put(moved, onto(0, PileKind::Gy));
    t.window.hands.dispatch(Input::Released(to.0, to.1, Button::Primary));
    t.still();
    assert_eq!(t.zone(0, ZoneKind::Monster, 4), Some(uid));
    assert!(!t.duel().carrying);
}

/// The button that began a gesture ends it: another, pressed and let go on the way, is not heard.
#[test]
fn a_right_click_on_the_way_does_not_let_go_of_a_card() {
    let mut t = Table::desk();
    let (uid, before) = (t.held(0, true, 0), t.log());
    let (on_the_way, to) = (t.at_zone(0, ZoneKind::Monster, 1), t.at_zone(0, ZoneKind::Monster, 4));
    t.lift(t.card(uid), on_the_way);
    for click in [Input::Pressed, |x, y, button, _| Input::Released(x, y, button)] {
        t.window.hands.dispatch(click(on_the_way.0, on_the_way.1, Button::Secondary, false));
    }
    assert!(t.duel().carrying && t.log() == before, "it is still in the air");
    t.window.hands.dispatch(Input::Moved(to.0, to.1));
    t.window.hands.dispatch(Input::Released(to.0, to.1, Button::Primary));
    t.still();
    assert_eq!((t.zone(0, ZoneKind::Monster, 4), t.duel().carrying), (Some(uid), false));
    // And a right click after it is one again.
    t.click_at(t.at_pile(0, PileKind::Deck), Button::Secondary);
    assert_eq!(t.hand(0).len(), 5, "a card drawn");
}

/// Alt Tab with a card in the air: the button comes up over another window, which this one never hears of.
#[test]
fn a_card_in_the_air_goes_home_when_the_window_loses_the_focus() {
    let mut t = Table::desk();
    let (uid, before) = (t.held(0, true, 0), t.log());
    let to = t.at_zone(0, ZoneKind::Monster, 4);
    t.lift(t.card(uid), to);
    t.window.hands.dispatch(Input::Lost);
    assert!(!t.duel().carrying);
    t.window.hands.dispatch(Input::Moved(to.0, to.1));
    t.window.hands.dispatch(Input::Released(to.0, to.1, Button::Primary));
    t.still();
    assert_eq!((t.log(), t.zone(0, ZoneKind::Monster, 4)), (before, None), "nothing was played");
    // Neither button is held: a right click is one.
    t.lift(t.card(uid), to);
    t.window.hands.dispatch(Input::Lost);
    t.click_at(t.at_pile(0, PileKind::Deck), Button::Secondary);
    assert_eq!(t.hand(0).len(), 6, "a card drawn");
    // The next press is a press again.
    t.carry(t.card(uid), to);
    assert_eq!(t.zone(0, ZoneKind::Monster, 4), Some(uid));
}

#[test]
fn a_card_let_go_off_the_table_or_off_the_window_goes_nowhere() {
    let mut t = Table::desk();
    let (uid, before) = (t.held(0, true, 0), t.log());
    let [left, top, right, bottom] = t.felt();
    for to in [(-40.0, 500.0), (960.0, -30.0), (3000.0, 500.0), (960.0, 1300.0), (left + 1.0, top + 1.0)] {
        t.carry(t.card(uid), to);
        assert!(!t.duel().carrying, "let go at {to:?}");
        assert_eq!(t.log(), before, "nothing written at {to:?}");
    }
    let _ = (right, bottom);
}

#[test]
fn the_felts_last_pixel_is_still_the_felts() {
    for opened in [Table::desk, Table::tablet, Table::phone] {
        let mut t = opened();
        let uid = t.held(0, true, 0);
        let layout = t.duel().layout.borrow().clone().expect("a layout");
        let [left, top, right, _] = t.felt();
        let rail = layout.log.or(layout.inspector).filter(|r| r.left > layout.field.left);
        let edge = rail.map_or(right, |rail| left + rail.left * t.window.hands.kit.density);
        for corner in [(edge - 1.0, top + 1.0), (edge - 1.0, f32::midpoint(top, 700.0))] {
            t.duels(|d, _| d.selection = vec![uid]);
            assert!(t.window.hands.page.pressed(corner.0, corner.1).is_none(), "{corner:?} is bare");
            if t.window.hands.app.builder.form.touch() {
                t.tap_at(corner);
            } else {
                t.click_at(corner, Button::Primary);
            }
            assert!(t.duel().selection.is_empty(), "{corner:?} is the felt's");
        }
    }
}

#[test]
fn menus_beside_a_card_stay_inside_the_window_at_every_corner() {
    for opened in [Table::desk, Table::tablet, Table::phone] {
        let mut t = opened();
        let touch = t.window.hands.app.builder.form.touch();
        let mut at_least = 0;
        let uids: Vec<i32> = t.hand(0);
        for (i, uid) in uids.iter().enumerate() {
            let (kind, index) = [
                (ZoneKind::Monster, 0),
                (ZoneKind::Monster, 4),
                (ZoneKind::Spell, 0),
                (ZoneKind::Spell, 4),
                (ZoneKind::Field, 0),
            ][i];
            t.put(*uid, zone(0, kind, index));
        }
        for uid in uids {
            if touch {
                t.tap_at(t.card(uid));
            } else {
                t.click_at(t.card(uid), Button::Primary);
            }
            let [left, top, right, foot] = t.felt();
            let page = &t.window.hands.page;
            for (press, r) in page.presses().into_iter().filter(|(p, _)| p.name.starts_with("duel:verb:")) {
                assert!(
                    r[0] >= left && r[1] >= top && r[2] <= right && r[3] <= foot,
                    "{} at {r:?} is out of {:?}",
                    press.name,
                    t.felt()
                );
                at_least += 1;
            }
        }
        assert!(at_least > 10, "the menus were there");
    }
}

#[test]
fn the_right_button_does_what_the_caption_says() {
    let mut t = Table::desk();
    let uid = t.held(0, true, 0);
    t.window.point(t.card(uid));
    assert_eq!(t.caption(), "Summon");
    t.click_at(t.card(uid), Button::Secondary);
    assert!(t.stands(0, uid));
    assert!(t.duel().selection.is_empty(), "the right button selects nothing");
    // A Deck draws, a Graveyard opens, and the bare felt is the command line's.
    let deck = t.at_pile(0, PileKind::Deck);
    t.window.point(deck);
    assert_eq!(t.caption(), "Draw");
    let had = t.hand(0).len();
    t.click_at(deck, Button::Secondary);
    assert_eq!(t.hand(0).len(), had + 1);
    t.click_at(t.at_pile(0, PileKind::Gy), Button::Secondary);
    assert_eq!(t.duel().strip, Some((0, PileKind::Gy)));
    t.click_at(t.at_zone(0, ZoneKind::Monster, 0), Button::Secondary);
    assert_eq!(t.duel().strip, None, "a press off an open pile puts it away");
    t.click_at(t.at_zone(0, ZoneKind::Monster, 0), Button::Secondary);
    assert!(t.duel().spot.open.is_some(), "the command line's box");
}

#[test]
fn a_double_click_is_the_right_button_and_a_third_is_a_click() {
    let mut t = Table::desk();
    let uid = t.held(0, true, 0);
    let at = t.card(uid);
    t.window.point(at);
    for _ in 0..2 {
        t.window.hands.dispatch(Input::Pressed(at.0, at.1, Button::Primary, false));
        t.window.hands.clock += 40;
        t.window.hands.dispatch(Input::Released(at.0, at.1, Button::Primary));
        t.window.hands.clock += 60;
    }
    t.still();
    assert!(t.stands(0, uid));
    let before = t.entries();
    t.click_at(t.card(uid), Button::Primary);
    assert_eq!((t.entries(), t.duel().inspected), (before, Some(uid)));
}

#[test]
fn a_mouse_held_on_a_card_shows_its_verbs_and_a_move_from_there_carries_it() {
    let mut t = Table::desk();
    let uid = t.held(0, true, 0);
    let (at, to) = (t.card(uid), t.at_zone(0, ZoneKind::Monster, 1));
    t.window.point(at);
    t.window.hands.dispatch(Input::Pressed(at.0, at.1, Button::Primary, false));
    assert!(!t.duel().verbs_shown());
    t.window.hands.wait(600);
    assert!(t.duel().verbs_shown(), "held still, before it comes up");
    t.window.hands.dispatch(Input::Moved(at.0 + 30.0, at.1 - 60.0));
    assert!(t.duel().carrying && !t.duel().verbs_shown());
    t.window.hands.dispatch(Input::Released(to.0, to.1, Button::Primary));
    t.still();
    assert_eq!(t.zone(0, ZoneKind::Monster, 1), Some(uid), "it goes where it was let go");
}

#[test]
fn a_box_ctrl_and_shift_pick_several_and_the_bar_acts_on_them_all() {
    let mut t = Table::desk();
    let hand = t.hand(0);
    let layout = t.duel().layout.borrow().clone().expect("a layout");
    let (d, [left, top, ..]) = (t.window.hands.kit.density, t.felt());
    let near = layout.pile(0, PileKind::Hand).expect("the hand");
    let (from, to) = (
        (left + (near.left - 8.0) * d, top + (near.top - 12.0) * d),
        (left + (near.right() + 4.0) * d, top + near.center_y() * d),
    );
    t.carry(from, to);
    assert_eq!(t.duel().selection, hand, "the box takes the hand, in its order");
    assert!(t.window.mentions("5 selected"), "{:?}", t.window.said());
    // Ctrl takes one out, and puts it back at the end; Shift takes the run between.
    t.hold(CTRL);
    t.click_at(t.card(hand[1]), Button::Primary);
    assert_eq!(t.duel().selection, vec![hand[0], hand[2], hand[3], hand[4]]);
    t.hold(Holding::default());
    t.click_at(t.card(hand[1]), Button::Primary);
    assert_eq!(t.duel().selection, vec![hand[1]], "a plain click is one card again");
    t.shift_click(t.card(hand[3]));
    assert_eq!(t.duel().selection, vec![hand[1], hand[2], hand[3]]);
    // The bar takes one out by its name, and its verb takes them all.
    t.click("duel:sel:out:2");
    assert_eq!(t.duel().selection, vec![hand[1], hand[2]]);
    let entries = t.entries();
    let grave = (0..12).map(|i| format!("duel:sel:verb:{i}")).find(|n| t.window.has(n) && t.read_in(n) == "Send to GY");
    t.click(&grave.expect("the bar sends them to the Graveyard"));
    assert_eq!(t.pile(0, PileKind::Gy).len(), 2);
    assert_eq!(t.entries(), entries + 2);
    t.key("ctrl z");
    assert!(t.pile(0, PileKind::Gy).is_empty(), "one Undo for all of them");
}

#[test]
fn several_onto_the_deck_are_put_in_order_first() {
    let mut t = Table::desk();
    let hand = t.hand(0);
    let deck = t.pile(0, PileKind::Deck);
    for uid in &hand[..3] {
        t.duels(|d, _| d.toggle_select(*uid));
    }
    // The Deck's upper third is its top.
    let layout = t.duel().layout.borrow().clone().expect("a layout");
    let slot = layout.pile(0, PileKind::Deck).expect("the Deck");
    let (d, [left, top, ..]) = (t.window.hands.kit.density, t.felt());
    let onto = (left + slot.center_x() * d, top + (slot.top + slot.height * 0.15) * d);
    t.carry(t.card(hand[0]), onto);
    let order = t.duel().ordering.clone().expect("the ordering strip");
    assert_eq!((order.order, order.bottom, order.cursor), (hand[..3].to_vec(), false, 0));
    assert_eq!(t.hand(0), hand, "nothing goes until the order is said");
    // Dragged along the strip, stepped by the keys, turned to the bottom and back.
    let at = |t: &Table, i: usize| {
        let r = t.window.hands.page.whole(&format!("duel:order:card:{i}")).expect("a card of the strip");
        (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]))
    };
    t.carry(at(&t, 0), at(&t, 2));
    assert_eq!(t.duel().ordering.clone().expect("open").order, vec![hand[1], hand[2], hand[0]]);
    t.key("alt left");
    assert_eq!(t.duel().ordering.clone().expect("open").order, vec![hand[1], hand[0], hand[2]]);
    t.click("duel:order:bottom");
    assert!(t.duel().ordering.clone().expect("open").bottom);
    t.click("duel:order:top");
    t.click("duel:order:put");
    let mut now = vec![hand[1], hand[0], hand[2]];
    now.extend(deck);
    assert_eq!(t.pile(0, PileKind::Deck), now, "the top card first, the Deck as it was under them");
    assert!(t.duel().ordering.is_none());
}

#[test]
fn an_attack_is_aimed_at_what_is_clicked_and_let_go_by_anything_else() {
    let (mut t, mine, theirs) = fought(Table::desk());
    for _ in 0..3 {
        t.key("n");
    }
    let attack = |t: &mut Table| {
        t.click_at(t.card(mine), Button::Primary);
        let verb = t.verb("Attack");
        t.click(&verb);
        assert_eq!(t.duel().attacking, Some(mine));
    };
    attack(&mut t);
    t.window.point(t.card(theirs));
    assert!(t.caption().starts_with("Attack"), "{}", t.caption());
    let entries = t.entries();
    t.click_at(t.at_zone(0, ZoneKind::Spell, 0), Button::Primary);
    assert_eq!((t.duel().attacking, t.entries()), (None, entries), "the felt is nothing to attack");
    attack(&mut t);
    t.key("escape");
    assert_eq!(t.duel().attacking, None);
    attack(&mut t);
    t.click_at(t.card(theirs), Button::Primary);
    assert_eq!((t.duel().attacking, t.entries()), (None, entries + 1));
    let last = t.state().attacks.last().cloned().expect("an attack");
    assert_eq!((last.attacker, last.target), (mine, Some(theirs)));
    // A seat's life points are a direct attack.
    attack(&mut t);
    t.click("duel:score:1");
    assert_eq!(t.state().attacks.last().map(|a| a.target), Some(None));
    assert_eq!(t.duel().lp_pad, None, "and not a press for the pad");
}

/// The coin and the die at home reach into the band that says what an attack waits for: the band is over them, and its words are
/// drawn the same with the two thrown out onto the table (B921).
#[test]
fn what_an_attack_waits_for_is_said_over_the_coin_and_the_die() {
    let mut t = Table::bare(Form::Desk, (1600, 980), 1.0);
    let mut header = header(&t.window);
    (header.solo, header.seats) = (true, header.seats[..1].to_vec());
    t.duels(|d, app| d.start(app, &header));
    let mine = t.held(0, true, 1);
    t.put(mine, zone(0, ZoneKind::Monster, 2));
    t.duels(|d, _| d.attacking = Some(mine));
    t.still();
    let cancel = t.window.hands.page.whole("duel:attack:cancel").expect("a way out");
    let left = t.felt()[0] + t.duel().layout.borrow().as_ref().expect("a layout").field.left;
    let words = [left as i32 + 2, cancel[1] as i32, cancel[0] as i32, cancel[3] as i32];
    let home = t.window.cut(words);
    for coin in [false, true] {
        t.duels(|d, app| d.throw_chance(app, 0, coin, None));
        t.still();
        t.still();
    }
    assert!(home == t.window.cut(words), "something lies over the words");
}

#[test]
fn alt_and_a_click_point_at_a_card_and_do_nothing_to_it() {
    let mut t = Table::desk();
    let uid = t.held(0, true, 0);
    t.put(uid, zone(0, ZoneKind::Monster, 1));
    t.hold(ALT);
    t.click_at(t.card(uid), Button::Primary);
    t.hold(Holding::default());
    assert_eq!(t.duel().pings().len(), 1);
    assert!(t.duel().selection.is_empty());
    assert!(t.window.says("Look"), "{:?}", t.window.said());
    t.pass(4_000);
    assert!(t.duel().pings().is_empty(), "a ping lasts a moment");
}

#[test]
fn a_piles_click_opens_it_and_its_cards_are_carried_out() {
    let mut t = Table::desk();
    let uid = t.held(0, true, 0);
    t.played("send h1 gy; send h1 gy");
    let sent = t.pile(0, PileKind::Gy);
    assert!(!sent.contains(&uid) || sent.len() == 2);
    t.click_at(t.at_pile(0, PileKind::Gy), Button::Primary);
    assert_eq!(t.duel().strip, Some((0, PileKind::Gy)));
    let out = sent[1];
    t.carry(t.card(out), t.spot(DuelSpot::Hand(0)));
    assert!(t.hand(0).contains(&out));
    assert_eq!(t.duel().strip, None, "a card carried out shuts the pile");
}

// ---- fingers

#[test]
fn a_finger_reads_holds_drags_and_double_taps() {
    for opened in [Table::tablet, Table::phone] {
        let mut t = opened();
        // The verbs of a card in the hand may lie over its neighbours, so the other card stands on the field.
        let (uid, two) = (t.held(0, true, 0), t.held(0, true, 1));
        t.put(two, zone(0, ZoneKind::Spell, 4));
        t.tap_at(t.card(uid));
        assert_eq!(t.duel().inspected, Some(uid));
        assert!(t.duel().verbs_shown());
        t.tap_at(t.bare_felt());
        assert!(!t.duel().verbs_shown() && t.duel().selection.is_empty());
        // Held, it begins picking: a tap after that takes more.
        let one = t.card(uid);
        t.rest(0, one);
        assert!(t.duel().selecting);
        t.window.hands.finger(0, FingerPhase::Up, one);
        t.still();
        t.tap_at(t.card(two));
        assert_eq!(t.duel().selection, vec![uid, two]);
        t.tap("duel:sel:clear");
        assert!(t.duel().selection.is_empty() && !t.duel().selecting);
        t.double_tap(t.card(uid));
        assert!(t.stands(0, uid));
    }
}

/// The menu a tap brings never lies over its card, wherever it is and whichever way the phone is held, so a second tap there is
/// the card's.
#[test]
fn a_cards_menu_is_never_over_it() {
    let screens = [(true, (1080, 2400)), (true, (945, 1680)), (false, (2400, 1080)), (false, (1680, 945))];
    for (tall, size) in screens {
        let mut t = Table::new(Form::Phone { tall }, size, 2.625);
        for (n, index) in [0, 2, 4].into_iter().enumerate() {
            t.put(t.held(0, true, n % 2), zone(0, ZoneKind::Monster, index));
        }
        t.duels(|d, app| d.act(app, &[DuelAction::Draw(action::Draw { seat: 0, n: 3 })], Some(0)));
        let field = [0, 2, 4].map(|i| t.zone(0, ZoneKind::Monster, i).expect("there"));
        for uid in t.hand(0).into_iter().chain(field) {
            t.tap_at(t.card(uid));
            assert!(t.duel().verbs_shown(), "{size:?} {uid} at {:?}, {:?}", t.card(uid), t.duel().inspected);
            let menu = t.window.hands.page.whole(&t.duel().menu_scroll()).expect("its menu");
            let (x, y) = t.card(uid);
            assert!(
                !(menu[0] < x && x < menu[2] && menu[1] < y && y < menu[3]),
                "{size:?} {uid}: {menu:?} over {x} {y}"
            );
            assert!(menu[1] >= 0.0 && menu[3] <= size.1 as f32 && menu[3] - menu[1] >= 200.0, "{size:?}: {menu:?}");
            t.key("escape");
            assert!(!t.duel().verbs_shown());
        }
    }
}

#[test]
fn a_finger_cut_off_or_joined_by_another_does_nothing() {
    let mut t = Table::tablet();
    let (uid, before) = (t.held(0, true, 0), t.log());
    let (at, to) = (t.card(uid), t.at_zone(0, ZoneKind::Monster, 2));
    t.window.hands.finger(0, FingerPhase::Down, at);
    for step in 1..=4_u8 {
        let part = f32::from(step) / 4.0;
        t.window.hands.clock += 30;
        let on = (at.0 + (to.0 - at.0) * part, at.1 + (to.1 - at.1) * part);
        t.window.hands.finger(0, FingerPhase::Moved, on);
    }
    assert!(t.duel().carrying);
    t.window.hands.finger(0, FingerPhase::Cancelled, to);
    t.still();
    assert!(!t.duel().carrying);
    assert_eq!(t.log(), before);
    // Two fingers undo and three redo, wherever on the table they come down, and neither presses what is under it.
    t.double_tap(t.card(uid));
    assert!(t.stands(0, uid));
    let (a, b) = (t.card(uid), t.at_zone(0, ZoneKind::Monster, 4));
    t.duels(|d, _| d.clear_selection());
    t.two_tap(a, b);
    assert!(t.hand(0).contains(&uid), "taken back");
    assert!(t.duel().selection.is_empty());
}

#[test]
fn a_held_pile_is_pointed_at_and_a_held_chain_opens_its_menu() {
    let mut t = Table::tablet();
    let trap = t.held(0, false, 0);
    t.duels(|d, app| {
        d.verb(app, trap, neue_core::duel::verbs::DuelVerb::Activate, neue_pages::pages::duel::duels::Aim::default())
    });
    assert_eq!(t.state().chain.len(), 1);
    let chain = t.spot(DuelSpot::Chain);
    t.rest(0, chain);
    assert_eq!(t.duel().chain_menu, Some(0));
    t.window.hands.finger(0, FingerPhase::Up, chain);
    t.still();
    assert_eq!(t.state().chain.len(), 1, "the lift resolves nothing");
    let grave = t.at_pile(1, PileKind::Gy);
    t.rest(0, grave);
    assert_eq!(t.duel().pings().len(), 1);
    t.window.hands.finger(0, FingerPhase::Up, grave);
    assert_eq!(t.duel().strip, None, "and the pile it pointed at stays shut");
}

/// A Trap carried from the hand to the Spell & Trap row is Set there, as a right-click sets it, and the words in the air say
/// so: by the mouse, by a finger, and by the keys that pick a card up and put it down. A monster put there is as it was.
#[test]
fn a_trap_from_the_hand_is_set_in_the_spell_and_trap_row() {
    let is_set = |t: &Table, uid: i32| {
        assert_eq!(t.zone(0, ZoneKind::Spell, 2), Some(uid));
        assert!(!t.state().card(uid).expect("a card").face_up(), "face-down");
        assert!(t.state().chain.is_empty(), "and nothing is activated");
    };
    let mut t = Table::desk();
    let (trap, to) = (t.held(0, false, 0), t.at_zone(0, ZoneKind::Spell, 2));
    t.lift(t.card(trap), to);
    t.window.hands.lay_out();
    assert!(t.everything().contains(&"Set in S/T 3".to_string()), "{:?}", t.everything());
    t.window.hands.dispatch(Input::Released(to.0, to.1, Button::Primary));
    t.still();
    is_set(&t, trap);
    // A monster is only placed there, face-up: activating it is a step of its own.
    let monster = t.held(0, true, 0);
    t.lift(t.card(monster), t.at_zone(0, ZoneKind::Spell, 3));
    t.window.hands.lay_out();
    assert!(t.everything().contains(&"Place in S/T 4".to_string()), "{:?}", t.everything());
    let to = t.at_zone(0, ZoneKind::Spell, 3);
    t.window.hands.dispatch(Input::Released(to.0, to.1, Button::Primary));
    t.still();
    assert!(t.state().card(monster).expect("a card").face_up() && t.state().chain.is_empty());
    t.click_at(t.card(monster), Button::Primary);
    let activate = t.verb("Activate");
    t.click(&activate);
    assert_eq!(t.state().chain.len(), 1);

    for opened in [Table::tablet, Table::phone] {
        let mut t = opened();
        let trap = t.held(0, false, 0);
        t.slide(t.card(trap), t.at_zone(0, ZoneKind::Spell, 2));
        is_set(&t, trap);
    }

    let mut t = Table::desk();
    let trap = t.held(0, false, 0);
    t.walk_to(trap);
    t.key("shift enter");
    t.walk(|t| t.duel().focus() == Some(FocusSlot::Zone(Zone { seat: 0, kind: ZoneKind::Spell, index: 2 })), "S/T 3");
    assert!(t.everything().iter().any(|w| w.contains("Enter: Set in S/T 3")), "{:?}", t.everything());
    t.key("enter");
    is_set(&t, trap);
}

/// A monster carried over the Field Zone lights nothing and says nothing, and goes home; a key that names the zone is refused in
/// a sentence.
#[test]
fn the_field_zone_takes_no_monster() {
    let mut t = Table::desk();
    let (uid, to, before) = (t.held(0, true, 0), t.at_zone(0, ZoneKind::Field, 0), t.entries());
    t.lift(t.card(uid), to);
    t.window.hands.lay_out();
    let said = t.everything();
    assert!(!said.iter().any(|w| w.contains("Place in") || w.contains("Activate in")), "{said:?}");
    t.window.hands.dispatch(Input::Released(to.0, to.1, Button::Primary));
    t.still();
    assert_eq!((t.entries(), t.zone(0, ZoneKind::Field, 0)), (before, None));
    assert!(t.hand(0).contains(&uid));
    let zone = Some(Zone { seat: 0, kind: ZoneKind::Field, index: 0 });
    assert!(!t.duels(|d, app| d.verb(app, uid, DuelVerb::Place, Aim { zone, ..Aim::default() })));
    assert_eq!(t.note(), "A monster can't go in the Field Zone");
    // Nor by the number pressed after it was put somewhere else.
    assert!(t.duels(|d, app| d.verb(app, uid, DuelVerb::Summon, Aim::default())));
    assert!(!t.duels(|d, app| d.replace(app, ZoneKind::Field, 0)));
    assert_eq!(t.zone(0, ZoneKind::Field, 0), None);
}

/// One's own Deck, open, is read card by card: its cards are carried and offered as what they are.
#[test]
fn a_card_of_ones_own_open_deck_is_what_it_is() {
    let mut t = Table::desk();
    t.duels(|d, _| d.open_pile(0, PileKind::Deck));
    let shown = |t: &Table, monster: bool| {
        let deck = t.pile(0, PileKind::Deck);
        deck.into_iter().find(|u| t.is_monster(*u) == monster && t.has_card(*u)).expect("one in sight")
    };
    let (monster, trap) = (shown(&t, true), shown(&t, false));
    assert!(t.duel().shows(&t.window.hands.app, monster) && !t.duel().sees(&t.window.hands.app, monster));
    // A Trap out of the Deck is activated by the drop, as it was: Set is for one from the hand. Its pile steps
    // aside for a card carried off it.
    let to = t.at_zone(0, ZoneKind::Spell, 2);
    t.lift(t.card(trap), t.at_zone(1, ZoneKind::Spell, 0));
    t.window.hands.dispatch(Input::Moved(to.0, to.1));
    t.window.hands.lay_out();
    let said: Vec<String> = t.everything().into_iter().filter(|w| w.contains("S/T") || w.contains("Field")).collect();
    assert_eq!(said, ["Activate in S/T 3"], "{:?}", t.name(trap));
    t.window.hands.dispatch(Input::Released(to.0, to.1, Button::Primary));
    t.still();
    assert_eq!(t.zone(0, ZoneKind::Spell, 2), Some(trap));
    assert!(t.duel().strip.is_none());
    t.duels(|d, _| d.open_pile(0, PileKind::Deck));
    t.click_at(t.card(monster), Button::Primary);
    let special = t.verb("Special Summon");
    assert!(!special.is_empty());
}

/// A card the library does not know may be a Field Spell too new for it: the Field Zone takes it, by the hand and by a key that
/// names it, and the Spell & Trap row activates it as it did.
#[test]
fn a_card_the_library_does_not_know_is_refused_nothing() {
    let unknown = || {
        let mut t = Table::desk();
        let uid = t.held(0, true, 0);
        let code = t.state().card(uid).expect("a card").code;
        let builder = &mut t.window.hands.app.builder;
        let rest = builder.cards.cards().iter().filter(|c| c.id.0 != code).cloned().collect();
        builder.renew_pool(CardIndex::build(rest));
        t.still();
        (t, uid)
    };
    for (kind, index, says) in
        [(ZoneKind::Field, 0, "Activate in the Field Zone"), (ZoneKind::Spell, 2, "Activate in S/T 3")]
    {
        let (mut t, uid) = unknown();
        let to = t.at_zone(0, kind, index);
        t.lift(t.card(uid), to);
        t.window.hands.lay_out();
        assert!(t.everything().iter().any(|w| w == says), "{:?}", t.everything());
        t.window.hands.dispatch(Input::Released(to.0, to.1, Button::Primary));
        t.still();
        assert_eq!((t.zone(0, kind, index), t.state().chain.len()), (Some(uid), 1));
    }
    let (mut t, uid) = unknown();
    let zone = Some(Zone { seat: 0, kind: ZoneKind::Field, index: 0 });
    assert!(t.duels(|d, app| d.verb(app, uid, DuelVerb::Place, Aim { zone, ..Aim::default() })), "{}", t.note());
    assert_eq!(t.zone(0, ZoneKind::Field, 0), Some(uid));
}
