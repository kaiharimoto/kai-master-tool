//! The dice and the coins of the duel's table under a hand: thrown by a drag as the hand threw them, by a click and by a key
//! with none behind them, picked up where they lie, put back by a second click or by being carried home. What a throw reads
//! is the log's; the table lets it land before it says so, and is still once it has.

#![allow(clippy::many_single_char_names)] // Tables, stages and places, each its own letter.

use neue_pages_common as common;

use common::table::{NAMES, Table, header};
use neue_core::duel::action::{Coin, Dice, DuelAction};
use neue_core::duel::dice::math::{Quat, V3};
use neue_core::duel::dice::sim::{ACROSS, reach_for};
use neue_core::duel::dice::stage::DiceStage;
use neue_core::duel::dice::throw::{DiceThrow, HELD};
use neue_core::duel::dice::toss::Toss;
use neue_core::duel::replay::replays::ReplayUnit;
use neue_core::duel::state::Chance;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};
use neue_pages::fingers::FingerPhase;
use neue_pages::pages::duel::dice::{die_home, resting};
use neue_pages::pages::duel::duels::Duels;
use neue_pages::shell::App;

/// A duel whose first turn is rolled for.
fn rolled_for(form: Form, size: (i32, i32), density: f32) -> Table {
    let mut t = Table::bare(form, size, density);
    let mut dealt = header(&t.window);
    dealt.opening_roll = true;
    t.duels(|d, app| d.start(app, &dealt));
    t
}

fn desk() -> Table {
    rolled_for(Form::Desk, (1920, 1080), 1.0)
}

fn stage(t: &Table) -> DiceStage {
    DiceStage::new(t.duel().layout.borrow().as_ref().expect("a table"))
}

/// A point of the table in the window's pixels, and back.
fn seen(t: &Table, (x, y): (f32, f32)) -> (f32, f32) {
    let ([left, top, ..], d) = (t.felt(), t.window.hands.kit.density);
    (left + x * d, top + y * d)
}

/// Between the two resting dice of a seat.
fn at_rest(t: &Table, seat: i32) -> (f32, f32) {
    let s = stage(t);
    let [a, b] = s.arena(seat).expect("a field").rest;
    let p = s.project(s.to_table(seat, a.plus(b).times(0.5)));
    seen(t, (p.x, p.y))
}

fn at_home(t: &Table, seat: i32, coin: bool) -> (f32, f32) {
    let home = stage(t).home(seat).expect("a home");
    seen(t, if coin { home.coin } else { home.die })
}

/// Where a die or coin lying out is drawn.
fn where_it_lies(t: &Table, seat: i32, coin: bool) -> (f32, f32) {
    let (s, c) = (stage(t), lying(t, seat, coin).expect("it lies out"));
    let shape = if coin { neue_core::duel::dice::sim::Shape::Coin } else { neue_core::duel::dice::sim::Shape::Die };
    let rest = neue_core::duel::dice::sim::run(shape, &c.toss.start, c.toss.far());
    let p = s.project(s.to_table(seat, s.shown(seat, rest.rest()[0].p, c.toss.far())));
    seen(t, (p.x, p.y))
}

fn lying(t: &Table, seat: i32, coin: bool) -> Option<Chance> {
    t.state().chance.iter().find(|c| c.seat == seat && c.coin == coin).cloned()
}

fn numbers(t: &Table, seat: usize) -> Vec<i32> {
    t.state().opening.as_ref().expect("a roll").dice[seat].clone()
}

fn thrown(t: &Table, seat: usize) -> DiceThrow {
    t.state().opening.as_ref().expect("a roll").throws[seat].clone().expect("a throw")
}

/// When the window next asks to be woken: `i64::MIN` is the next frame, none is until something is pressed.
fn asks(t: &Table) -> Option<i64> {
    t.window.hands.shell.wakes(&t.window.hands.app, t.window.hands.clock)
}

/// The mouse pressed at a point, moved by steps of 16 ms, and let go where the last one ended.
fn drag(t: &mut Table, from: (f32, f32), steps: &[(f32, f32)]) {
    let hands = &mut t.window.hands;
    hands.dispatch(Input::Moved(from.0, from.1));
    hands.dispatch(Input::Pressed(from.0, from.1, Button::Primary, false));
    let mut at = from;
    for (dx, dy) in steps {
        hands.clock += 16;
        at = (at.0 + dx, at.1 + dy);
        hands.dispatch(Input::Moved(at.0, at.1));
    }
    hands.clock += 16;
    hands.dispatch(Input::Released(at.0, at.1, Button::Primary));
}

fn click(t: &mut Table, at: (f32, f32)) {
    drag(t, at, &[]);
}

fn near(a: V3, b: V3, what: &str) {
    assert!(a.minus(b).length() < 2e-3, "{what}: {a:?} is not {b:?}");
}

// ---- the opening roll

#[test]
fn a_drag_throws_the_dice_as_the_hand_went() {
    for (seat, way) in [(0, (6.0, -14.0)), (1, (-5.0, 12.0))] {
        let mut t = desk();
        let (from, s) = (at_rest(&t, seat), stage(&t));
        drag(&mut t, from, &[way; 9]);
        // Over the last tenth of a second it went a step every 16 ms, and stood still for the one it was let go in.
        let speed = |step: f32| step * 5.0 / 0.096;
        let v = s.velocity(seat, speed(way.0), speed(way.1), HELD);
        let felt = t.felt();
        let at = (from.0 + way.0 * 9.0 - felt[0], from.1 + way.1 * 9.0 - felt[1]);
        let turn = {
            let gone = s.velocity(seat, way.0 * 9.0, way.1 * 9.0, HELD);
            let (axis, half) = (V3::UP.cross(gone), V3::UP.cross(gone).length() * 0.25);
            let n = axis.normalized().times(half.sin());
            Quat { w: half.cos(), x: n.x, y: n.y, z: n.z }
        };
        let held: Vec<Quat> = resting().iter().map(|q| turn.times(*q).normalized()).collect();
        let expected = DiceThrow::from_drag(s.under(seat, at.0, at.1, HELD), &held, v, 0.0);
        for (a, b) in thrown(&t, seat as usize).dice.iter().zip(&expected.dice) {
            near(a.p, b.p, "where it was let go");
            near(a.v, b.v, "how fast");
            near(a.w, b.w, "how it turns");
            near(a.q.rotate(V3::UP), b.q.rotate(V3::UP), "how it was turned in the hand");
        }
        assert_eq!(numbers(&t, seat as usize).len(), 2);
        assert_eq!(numbers(&t, 1 - seat as usize).len(), 0, "the other seat's dice were left alone");
    }
}

#[test]
fn a_drag_that_curves_twists_the_throw() {
    let twist = |steps: &[(f32, f32)], wobble: f64| {
        let mut t = desk();
        let (from, s) = (at_rest(&t, 0), stage(&t));
        drag(&mut t, from, steps);
        let felt = t.felt();
        let end = steps.iter().fold(from, |at, by| (at.0 + by.0, at.1 + by.1));
        let last = &steps[steps.len() - 5..];
        let sum = last.iter().fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
        let v = s.velocity(0, sum.0 / 0.096, sum.1 / 0.096, HELD);
        let from = s.under(0, end.0 - felt[0], end.1 - felt[1], HELD);
        let expected = DiceThrow::from_drag(from, &resting(), v, wobble);
        near(thrown(&t, 0).dice[0].w, expected.dice[0].w, "the twist");
    };
    // Right, then up the window: a quarter turn to the left, three; and the other way round.
    twist(&[(12.0, 0.0), (12.0, 0.0), (12.0, 0.0), (0.0, -12.0), (0.0, -12.0), (0.0, -12.0)], -3.0);
    twist(&[(0.0, -12.0), (0.0, -12.0), (0.0, -12.0), (12.0, 0.0), (12.0, 0.0), (12.0, 0.0)], 3.0);
}

#[test]
fn a_click_and_the_key_throw_with_no_hand_behind_them_and_log_the_same() {
    let mut clicked = desk();
    let at = at_rest(&clicked, 0);
    click(&mut clicked, at);
    let mut keyed = desk();
    keyed.key("shift r");
    assert_eq!(numbers(&clicked, 0).len(), 2);
    assert_eq!(clicked.log(), keyed.log());
    // A hand that shook less than a click's slop is a click.
    let mut shaken = desk();
    drag(&mut shaken, at, &[(3.0, 2.0), (3.0, 2.0)]);
    assert_eq!(shaken.log(), clicked.log());
}

#[test]
fn either_button_and_a_finger_throw() {
    let mut t = desk();
    let at = at_rest(&t, 0);
    t.click_at(at, Button::Secondary);
    assert_eq!(numbers(&t, 0).len(), 2);
    let mut t = rolled_for(Form::Phone { tall: true }, (1080, 2400), 2.625);
    let at = at_rest(&t, 0);
    t.slide(at, (at.0 + 60.0, at.1 - 300.0));
    let v = thrown(&t, 0).dice[0].v;
    assert!(v.y < -5.0, "away from the hand: {v:?}");
}

/// A phone is told of what a finger does, and lying down the panel stands between the card and the log.
#[test]
fn a_phone_reads_a_fingers_words_between_the_rails() {
    for (tall, size) in [(true, (1080, 2400)), (false, (2400, 1080))] {
        let t = rolled_for(Form::Phone { tall }, size, 2.625);
        let said = t.window.said();
        assert!(!said.iter().any(|w| w.contains("Shift") || w.contains("click")), "tall {tall}: {said:?}");
        assert!(!said.iter().any(|w| w == "Keys" || w.starts_with("Point at")), "tall {tall}: {said:?}");
        let [left, _, right, _] = t.window.hands.rect("duel:opening");
        let [table, ..] = t.window.hands.rect("duel:table");
        let d = t.duel();
        let layout = d.layout.borrow();
        let l = layout.as_ref().expect("a table");
        let (from, to) = (l.inspector.map_or(0.0, |s| s.right()), l.log.map_or(l.width, |s| s.left));
        let (left, right) = ((left - table) / 2.625, (right - table) / 2.625);
        assert!(left >= from && right <= to, "tall {tall}: {left} to {right} within {from} to {to}");
    }
}

#[test]
fn the_numbers_wait_for_the_dice() {
    let mut t = desk();
    let sum = |t: &Table, seat| {
        let n = numbers(t, seat);
        format!("{} + {} = {}", n[0], n[1], n[0] + n[1])
    };
    assert!(t.window.says("To throw") && t.window.mentions("Throw with a drag, a click, or"));
    assert!(t.window.says("Drag to throw"));
    let at = at_rest(&t, 0);
    click(&mut t, at);
    let sum = sum(&t, 0);
    assert!(
        t.window.says("Rolling\u{2026}") && t.window.says("Robin throws the dice\u{2026}"),
        "{:?}",
        t.window.said()
    );
    assert!(!t.window.mentions(&sum) && !t.everything().iter().any(|w| w.contains("rolls ")), "{:?}", t.everything());
    assert_eq!(asks(&t), Some(i64::MIN), "in the air, a frame at a time");
    t.still();
    t.still();
    assert!(t.window.says(&sum) && !t.window.says("Rolling\u{2026}"), "{:?}", t.window.said());
    assert!(!t.window.mentions("throws the dice"), "{:?}", t.window.said());
    assert_eq!(asks(&t), None, "landed, and still");
}

#[test]
fn who_won_is_said_once_both_have_landed() {
    // This duel's first round is a tie, and its second is not.
    let mut t = desk();
    let said = |t: &Table, words: &str| t.window.mentions(words);
    let throw = |t: &mut Table, seat: i32| {
        t.window.hands.app.with(|d: &mut Duels, app| d.throw_dice(app, seat, None));
        t.window.hands.lay_out();
    };
    let lands = |t: &mut Table| {
        t.still();
        t.still();
    };
    throw(&mut t, 0);
    lands(&mut t);
    throw(&mut t, 1);
    assert!(said(&t, "4 + 1 = 5") && !said(&t, "A tie") && said(&t, "Rolling\u{2026}"), "{:?}", t.window.said());
    lands(&mut t);
    assert!(said(&t, "A tie at 5: both throw again."), "{:?}", t.window.said());
    assert!(said(&t, "Drag to throw") && !said(&t, "Rolling\u{2026}"), "{:?}", t.window.said());
    throw(&mut t, 1);
    assert!(said(&t, "Opening roll \u{b7} round 2") && said(&t, "To throw"), "{:?}", t.window.said());
    lands(&mut t);
    throw(&mut t, 0);
    let winner = t.state().opening.as_ref().expect("a roll").winner.expect("won") as usize;
    assert!(!said(&t, "wins the roll") && !t.window.has("duel:opening:first"), "{:?}", t.window.said());
    lands(&mut t);
    assert!(said(&t, &format!("{} wins the roll: first or second?", NAMES[winner])), "{:?}", t.window.said());
    assert!(t.window.has("duel:opening:first"));
}

/// The seat Ai takes the turns of is no seat to sit at, and Ai throws for itself: nothing sends the person there.
#[test]
fn nobody_is_sent_to_the_seat_ai_plays() {
    let mut t = desk();
    t.window.hands.app.update_settings(|s| {
        s.duel.knowledge = "seat".into();
        s.duel.ai_plays = true;
        s.duel.ai_seat = 1;
    });
    t.window.hands.app.with(|d: &mut Duels, app| d.throw_dice(app, 0, None));
    t.still();
    t.still();
    assert!(!numbers(&t, 0).is_empty() && numbers(&t, 1).is_empty());
    assert!(t.window.says("Opening roll") && !t.window.has("duel:opening:across"), "{:?}", t.window.said());
}

/// At one screen with one seat's eyes the other player's dice answer only from their own seat: it is said, and one press sits there. The table
/// is covered as it turns, and the same person takes that off.
#[test]
fn what_waits_for_the_other_seat_says_so_and_leads_there() {
    const ACROSS: &str = "duel:opening:across";
    let looks = |t: &mut Table| {
        t.window.hands.lay_out();
        if t.window.has("duel:cover") {
            t.window.click("duel:cover");
        }
    };
    for (form, size, density) in [
        (Form::Desk, (1920, 1080), 1.0),
        (Form::Phone { tall: true }, (1080, 2400), 2.625),
        (Form::Phone { tall: false }, (2400, 1080), 2.625),
    ] {
        let mut t = rolled_for(form, size, density);
        t.window.hands.app.update_settings(|s| s.duel.knowledge = "seat".into());
        t.window.hands.lay_out();
        let throw = |t: &mut Table, seat: i32| {
            t.window.hands.app.with(|d: &mut Duels, app| d.throw_dice(app, seat, None));
            t.still();
            t.still();
        };
        assert!(!t.window.has(ACROSS), "{form:?}: the near seat's own dice are thrown first");
        t.window.hands.app.with(|d: &mut Duels, app| d.throw_dice(app, 0, None));
        t.window.hands.lay_out();
        assert!(!t.window.has(ACROSS), "{form:?}: they are still rolling");
        t.still();
        t.still();
        assert!(t.window.says(&format!("{} throws from the other seat.", NAMES[1])), "{form:?}: {:?}", t.window.said());
        t.window.click(ACROSS);
        assert_eq!(t.duel().bottom, 1, "{form:?}");
        assert!(t.window.has("duel:cover"), "{form:?}: {:?}", t.window.said());
        looks(&mut t);
        // Until there is a winner, and it is the one across.
        for _ in 0..20 {
            let o = t.state().opening.clone().expect("a roll");
            match (o.winner, t.duel().bottom) {
                (Some(winner), bottom) if winner != bottom => break,
                (Some(_), _) => t.duels(|d, app| d.swap(app)),
                (None, _) => {
                    let next = (0..2).find(|seat| o.waits_on(*seat)).expect("somebody throws");
                    throw(&mut t, next);
                }
            }
        }
        let winner = t.state().opening.as_ref().and_then(|o| o.winner).expect("a winner");
        t.still();
        looks(&mut t);
        assert!(t.window.says(&format!("{} chooses.", NAMES[winner as usize])), "{form:?}: {:?}", t.window.said());
        assert!(!t.window.has("duel:opening:first"));
        t.window.click(ACROSS);
        looks(&mut t);
        assert!(t.window.has("duel:opening:first") && !t.window.has(ACROSS), "{form:?}");
        // With both seats' eyes both are thrown and chosen from here, and nothing sends elsewhere.
        t.window.hands.app.update_settings(|s| s.duel.knowledge = "all".into());
        t.duels(|d, app| d.swap(app));
        looks(&mut t);
        assert!(t.window.has("duel:opening:first") && !t.window.has(ACROSS), "{form:?}");
    }
}

#[test]
fn a_throw_cut_off_or_left_with_the_page_is_no_throw() {
    let mut t = rolled_for(Form::Tablet, (2560, 1600), 2.0);
    let (at, before) = (at_rest(&t, 0), t.log());
    t.window.hands.finger(1, FingerPhase::Down, at);
    t.window.hands.clock += 16;
    t.window.hands.finger(1, FingerPhase::Moved, (at.0 + 90.0, at.1 - 90.0));
    assert!(t.duel().dice_carry.is_some() && t.duel().carrying);
    t.window.hands.finger(1, FingerPhase::Cancelled, at);
    assert!(t.duel().dice_carry.is_none() && !t.duel().carrying);
    assert_eq!(t.log(), before);
    t.window.hands.finger(1, FingerPhase::Down, at);
    t.window.go(neue_pages::shell::PageId::Decks);
    t.window.go(neue_pages::shell::PageId::Duel);
    assert!(t.duel().dice_carry.is_none() && !t.duel().carrying);
    assert_eq!(t.log(), before);
}

#[test]
fn a_hand_that_leaves_the_window_still_throws() {
    let mut t = desk();
    let at = at_rest(&t, 0);
    let way = (-at.0 - 40.0) / 8.0;
    drag(&mut t, at, &[(way, 30.0); 8]);
    let throw = thrown(&t, 0);
    assert!(throw.dice.iter().all(|d| d.p.x >= 0.0 && d.p.y >= 0.0), "from inside the field: {throw:?}");
    assert!(throw.dice[0].v.x < 0.0, "the way the hand went");
}

#[test]
fn the_panel_stands_clear_of_the_dice() {
    let panel = |t: &Table| t.window.hands.page.whole("duel:opening").expect("a panel");
    let mut stepped_aside = 0;
    for hard in 16..30 {
        let mut t = desk();
        let toss = DiceThrow::from_drag(V3::of(9.4, 7.0, 0.0), &resting(), V3::of(0.5, -f64::from(hard), 0.0), 1.0);
        let before = panel(&t);
        t.duels(|d, app| d.throw_dice(app, 0, Some(toss.clone())));
        let (after, s) = (panel(&t), stage(&t));
        stepped_aside += i32::from(before[..2] != after[..2]);
        t.still();
        t.still();
        assert_eq!(panel(&t)[..2], after[..2], "it stands where it will from the first");
        for pose in neue_core::duel::dice::sim::run_throw(&toss).rest() {
            let p = s.project(s.to_table(0, pose.p));
            let (x, y) = seen(&t, (p.x, p.y));
            assert!(
                !(after[0]..after[2]).contains(&x) || !(after[1]..after[3]).contains(&y),
                "{after:?} over {x}, {y}"
            );
        }
    }
    assert!(stepped_aside > 0, "no throw came to rest where the panel stands");
}

// ---- the table's own die and coin

#[test]
fn at_a_seats_own_eyes_only_its_own_are_its_to_throw() {
    let mut t = Table::desk();
    t.window.hands.app.update_settings(|s| s.duel.knowledge = "seat".into());
    t.still();
    let theirs = at_home(&t, 1, false);
    let before = t.entries();
    click(&mut t, theirs);
    t.still();
    assert_eq!(t.entries(), before);
    let ours = at_home(&t, 0, false);
    click(&mut t, ours);
    assert!(lying(&t, 0, false).is_some());
    let mut t = desk();
    t.window.hands.app.update_settings(|s| s.duel.knowledge = "seat".into());
    t.still();
    let theirs = at_rest(&t, 1);
    drag(&mut t, theirs, &[(8.0, 8.0); 6]);
    assert!(numbers(&t, 1).is_empty());
}

#[test]
fn a_click_throws_the_die_and_the_coin_from_their_corner() {
    let mut t = Table::desk();
    for (seat, coin) in [(0, false), (0, true), (1, false), (1, true)] {
        let at = at_home(&t, seat, coin);
        click(&mut t, at);
        let c = lying(&t, seat, coin).expect("thrown");
        assert!(c.toss.from_corner(), "{c:?}");
        let words = if coin { "tosses a coin\u{2026}" } else { "rolls a die\u{2026}" };
        assert!(t.window.mentions(words), "{:?}", t.window.said());
        let read = format!("{} {}: ", NAMES[seat as usize], if coin { "tosses a coin" } else { "rolls a die" });
        assert!(!t.everything().iter().any(|w| w.contains(&read)), "{:?}", t.everything());
        t.still();
        t.still();
        assert!(!t.window.mentions(words), "{:?}", t.window.said());
        assert_eq!(asks(&t), None);
    }
    assert_eq!(t.state().chance.len(), 4);
}

#[test]
fn a_drag_throws_it_from_where_it_was_let_go() {
    for (coin, way) in [(false, (14.0, -16.0)), (true, (16.0, -12.0))] {
        let mut t = Table::desk();
        let (from, s, felt) = (at_home(&t, 0, coin), stage(&t), t.felt());
        drag(&mut t, from, &[way; 10]);
        let reach = reach_for(t.state().solo);
        let at =
            s.unshown(0, s.under(0, from.0 + way.0 * 10.0 - felt[0], from.1 + way.1 * 10.0 - felt[1], HELD), reach);
        let v = s.velocity(0, way.0 * 5.0 / 0.096, way.1 * 5.0 / 0.096, HELD);
        let expected =
            if coin { Toss::coin(at, Quat::IDENTITY, v, 0.0, reach) } else { Toss::die(at, die_home(), v, 0.0, reach) };
        let toss = lying(&t, 0, coin).expect("thrown").toss;
        near(toss.start.p, expected.start.p, "where from");
        near(toss.start.v, expected.start.v, "how fast");
        near(toss.start.w, expected.start.w, "how it turns");
        assert_eq!(toss.reach, expected.reach);
    }
}

#[test]
fn one_lying_out_is_thrown_again_by_a_click_and_put_back_by_two() {
    for coin in [false, true] {
        let mut t = Table::desk();
        let home = at_home(&t, 0, coin);
        click(&mut t, home);
        t.still();
        t.still();
        let (at, first, entries) = (where_it_lies(&t, 0, coin), lying(&t, 0, coin).expect("out"), t.entries());
        click(&mut t, at);
        assert_eq!(t.entries(), entries, "it waits to see whether it is clicked twice");
        t.window.hands.wait(300);
        assert_eq!(t.entries(), entries);
        t.window.hands.wait(60);
        assert_eq!(t.entries(), entries + 1);
        let again = lying(&t, 0, coin).expect("out");
        assert_ne!(again.toss, first.toss);
        let rest = neue_core::duel::dice::sim::run(
            if coin { neue_core::duel::dice::sim::Shape::Coin } else { neue_core::duel::dice::sim::Shape::Die },
            &first.toss.start,
            first.toss.far(),
        );
        let from = rest.rest()[0].p;
        assert!((again.toss.start.p.x - from.x).hypot(again.toss.start.p.y - from.y) < 1e-3, "from where it lay");
        t.still();
        t.still();
        // Twice, quickly: back beside the Extra Deck, and nothing thrown.
        let at = where_it_lies(&t, 0, coin);
        click(&mut t, at);
        t.window.hands.clock += 90;
        click(&mut t, at);
        assert_eq!(t.entries(), entries + 2);
        assert!(lying(&t, 0, coin).is_none());
        t.still();
        assert_eq!(t.entries(), entries + 2, "and it stays there");
        assert_eq!(asks(&t), None);
    }
}

#[test]
fn a_second_press_somewhere_else_is_that_places_and_the_die_is_thrown() {
    let mut t = Table::desk();
    let home = at_home(&t, 0, false);
    click(&mut t, home);
    t.still();
    t.still();
    let (at, entries) = (where_it_lies(&t, 0, false), t.entries());
    let uid = t.hand(0)[1];
    let card = t.card(uid);
    click(&mut t, at);
    t.window.hands.clock += 60;
    t.window.hands.dispatch(Input::Moved(card.0, card.1));
    click(&mut t, card);
    assert_eq!(t.entries(), entries + 1, "thrown again at once");
    assert_eq!(t.duel().selection, [uid], "and the card is clicked");
}

#[test]
fn carried_home_it_is_put_back_and_one_that_never_left_is_only_set_down() {
    for coin in [false, true] {
        let mut t = Table::desk();
        let home = at_home(&t, 0, coin);
        let before = t.entries();
        // Out and back in one press: nothing.
        drag(&mut t, home, &[(60.0, -60.0), (-60.0, 60.0)]);
        t.still();
        assert_eq!(t.entries(), before);
        click(&mut t, home);
        t.still();
        t.still();
        let at = where_it_lies(&t, 0, coin);
        let hands = &mut t.window.hands;
        hands.dispatch(Input::Moved(at.0, at.1));
        hands.dispatch(Input::Pressed(at.0, at.1, Button::Primary, false));
        hands.clock += 100;
        hands.dispatch(Input::Moved(home.0, home.1));
        assert!(t.window.says("Put back"), "{:?}", t.window.said());
        t.window.hands.dispatch(Input::Released(home.0, home.1, Button::Primary));
        assert!(lying(&t, 0, coin).is_none());
        assert_eq!(t.entries(), before + 2);
        t.still();
        assert!(!t.window.says("Put back"));
    }
}

#[test]
fn a_finger_throws_puts_back_and_reaches_past_the_middle_row() {
    let mut t = Table::phone();
    let home = at_home(&t, 0, false);
    t.slide(home, (home.0 + 200.0, home.1 - 500.0));
    t.still();
    t.still();
    let c = lying(&t, 0, false).expect("thrown");
    assert!((c.toss.far() - ACROSS).abs() < 1e-9, "both fields are its own to cross");
    let at = where_it_lies(&t, 0, false);
    t.double_tap(at);
    assert!(lying(&t, 0, false).is_none());
}

#[test]
fn the_keys_put_both_back() {
    let mut t = Table::desk();
    for coin in [false, true] {
        let at = at_home(&t, 0, coin);
        click(&mut t, at);
        t.still();
        t.still();
    }
    t.duels(|d, app| d.throw_chance(app, 1, false, None));
    t.key("alt r");
    assert!(lying(&t, 0, false).is_none() && lying(&t, 0, true).is_none());
    assert!(lying(&t, 1, false).is_some(), "the other seat's stays");
}

#[test]
fn the_pointer_is_told_what_a_press_does() {
    let mut t = Table::desk();
    let says = |t: &mut Table, at: (f32, f32)| {
        t.window.point(at);
        t.still();
        t.caption()
    };
    let (die, coin) = (at_home(&t, 0, false), at_home(&t, 0, true));
    assert_eq!((says(&mut t, die), says(&mut t, coin)), ("Roll".into(), "Flip".into()));
    t.duels(|d, app| d.throw_chance(app, 0, true, None));
    t.still();
    let at = where_it_lies(&t, 0, true);
    assert_eq!(says(&mut t, at), "Flip again \u{b7} double-click puts it back");
    let mut t = desk();
    let at = at_rest(&t, 1);
    assert_eq!(says(&mut t, at), "Throw");
}

#[test]
fn what_was_thrown_before_the_page_opened_lies_still() {
    let mut t = Table::desk();
    let thrown = [
        DuelAction::Dice(Box::new(Dice { seat: 0, value: 4, toss: None })),
        DuelAction::Coin(Box::new(Coin { seat: 1, heads: true, toss: None })),
    ];
    t.duels(|d, app| thrown.iter().for_each(|a| assert!(d.act(app, std::slice::from_ref(a), None))));
    t.window.go(neue_pages::shell::PageId::Decks);
    t.window.go(neue_pages::shell::PageId::Duel);
    assert_eq!(asks(&t), None, "nothing is thrown again");
    assert!(!t.window.mentions("tosses a coin\u{2026}") && !t.window.mentions("rolls a die\u{2026}"));
    // Taken back and made again, it lies where it lay: one toss, one place.
    let at = where_it_lies(&t, 0, false);
    t.key("ctrl z");
    t.key("ctrl z");
    assert!(t.state().chance.is_empty());
    t.key("ctrl shift z");
    t.key("ctrl shift z");
    assert_eq!(where_it_lies(&t, 0, false), at);
}

// ---- over a replay

/// Something done to the duel, and the window drawn once after it: what is thrown is in the air.
fn now(t: &mut Table, does: impl FnOnce(&mut Duels, &App)) {
    t.window.hands.app.with(|d: &mut Duels, app| does(d, app));
    t.window.settled();
}

/// When the window next asks to be woken once the cards have slid to their places, which takes far less than a throw.
fn asks_soon(t: &mut Table) -> Option<i64> {
    t.window.hands.wait(700);
    t.window.hands.lay_out();
    asks(t)
}

/// The table's duel as it stands, kept, and its replay's id.
fn kept(t: &mut Table) -> String {
    t.duels(|d, app| {
        assert!(d.save_replay(app, "The dice"));
        format!("r{}", d.now())
    })
}

#[test]
fn what_lies_in_a_replay_or_under_it_lies_still_and_a_step_onto_a_throw_plays_it() {
    let mut t = Table::desk();
    t.still();
    let throws = |t: &mut Table| {
        let die = DuelAction::Dice(Box::new(Dice { seat: 0, value: 1, toss: None }));
        now(t, |d, app| assert!(d.act(app, &[die], Some(0))));
        assert_eq!(asks(t), Some(i64::MIN), "thrown now");
        t.still();
        t.still();
        lying(t, 0, false)
    };
    let in_the_air = |t: &mut Table| {
        let said = t.window.mentions("rolls a die\u{2026}");
        assert!(said || asks_soon(t).is_none(), "nothing is thrown, and nothing asks for a frame");
        said
    };
    let first = throws(&mut t);
    let id = kept(&mut t);
    let second = throws(&mut t);
    assert_ne!(first, second);
    let far = Some(usize::MAX);
    now(&mut t, |d, _| assert!(d.open_replay(&id, far)));
    assert_eq!(lying(&t, 0, false), first);
    assert!(!in_the_air(&mut t), "it lay there when the replay was opened");
    // The die is a record: no hand and no key throws it.
    assert!([0, 1].iter().all(|seat| !t.duel().may_roll(&t.window.hands.app, *seat, true)));
    let steps = |t: &Table| t.duel().replay.as_ref().expect("a replay").record.entries.len();
    let was = steps(&t);
    for at in [where_it_lies(&t, 0, false), at_home(&t, 0, true), at_home(&t, 1, false)] {
        t.window.point(at);
        assert!(!t.caption().contains("oll") && !t.caption().contains("lip"), "{:?}", t.caption());
        click(&mut t, at);
        drag(&mut t, at, &[(12.0, -12.0); 6]);
        t.still();
    }
    t.key("shift r");
    assert!(!in_the_air(&mut t));
    assert_eq!(steps(&t), was);
    // Stepped back off the throw and on to it again, it is thrown.
    now(&mut t, |d, _| d.step(ReplayUnit::Group, false));
    assert!(lying(&t, 0, false).is_none() && !in_the_air(&mut t));
    now(&mut t, |d, _| d.step(ReplayUnit::Group, true));
    assert!(lying(&t, 0, false).is_some() && in_the_air(&mut t));
    t.still();
    t.still();
    assert!(!in_the_air(&mut t));
    // The duel in play comes back as it was left: its own die, still.
    now(&mut t, |d, _| d.close_replay());
    assert_eq!(lying(&t, 0, false), second);
    assert!(!in_the_air(&mut t), "it was not thrown a moment ago");
    throws(&mut t);
}

#[test]
fn a_replay_of_the_opening_roll_shows_no_dice_and_asks_for_no_frames() {
    let mut t = desk();
    t.key("shift r");
    t.still();
    let id = kept(&mut t);
    now(&mut t, |d, _| assert!(d.open_replay(&id, Some(usize::MAX))));
    for on in [false, true] {
        now(&mut t, |d, _| d.step(ReplayUnit::Group, on));
        assert_eq!(asks_soon(&mut t), None);
        assert!(
            !t.window.mentions("throws the dice\u{2026}") && !t.window.says("Opening roll"),
            "{:?}",
            t.window.said()
        );
    }
    assert!(t.window.mentions("rolls "), "the log has the numbers: {:?}", t.window.said());
    // Back at the table, the roll goes on where it was left.
    now(&mut t, |d, _| d.close_replay());
    assert_eq!(asks_soon(&mut t), None);
    assert!(t.window.says("Opening roll") && t.window.says("To throw"));
}
