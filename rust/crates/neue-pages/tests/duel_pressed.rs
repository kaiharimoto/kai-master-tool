//! A verb offered on the duel's table does what it says, or says why not: every row of a card's menu and every key of the verbs,
//! on a table with a card of every kind, in a small window and on a phone lying down. It comes to a move, a question or words;
//! never to nothing.

use neue_pages_common as common;

use std::collections::BTreeMap;

use common::table::{Table, lane_case};
use neue_core::duel::action::{self, DuelAction, Place};
use neue_core::duel::state::PileKind;
use neue_core::duel::text::letters;
use neue_core::input::desk_shortcuts::{ALL, DeskScope};
use neue_kit::kit::Role;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};

/// `SplitMix64`, so that a run is the same run again.
struct Dice(u64);

impl Dice {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((z ^ (z >> 31)) >> 1) as usize % n
    }
}

/// A press of a row or of a key.
type Presses = Box<dyn Fn(&mut Table)>;

/// What the page holds that a press may move: the log, what it waits for, and what it says.
fn stands(t: &Table) -> (usize, String, Vec<String>) {
    let d = t.duel();
    let waits = format!(
        "{:?} {:?} {:?} {:?} {:?} {:?} {:?}",
        d.attaching, d.attacking, d.link_target, d.strip, d.selection, d.placed, d.problem
    );
    (d.game.as_ref().map_or(0, |g| g.cursor), waits, vec![t.note()])
}

fn place(t: &Table, uid: i32) -> String {
    match t.state().place_of(uid) {
        Some(Place::Zone(z)) => z.kind.serial_name().to_string(),
        Some(Place::Pile(p)) => {
            format!("{}{}", p.kind.serial_name(), if p.seat == t.bottom() { "" } else { " (theirs)" })
        }
        _ => "UNDER".to_string(),
    }
}

/// A table with every kind of card, eight in each hand.
fn table(form: Form, size: (i32, i32), density: f32) -> Table {
    let (case, _) = lane_case("duel-verbs", "every kind in hand");
    let mut t = Table::of_the_lanes(form, size, density, &case);
    for seat in 0..2 {
        t.duels(|d, app| d.act(app, &[DuelAction::Draw(action::Draw { seat, n: 8 })], Some(seat)));
    }
    t.still();
    t
}

/// The rows of the menu beside a card.
fn rows(t: &Table) -> Vec<String> {
    let presses = t.window.hands.page.presses();
    presses.into_iter().filter(|(p, _)| p.name.starts_with("duel:verb:")).map(|(p, _)| p.name.clone()).collect()
}

/// The menu beside a card, as it lies on the window.
fn menu_of(t: &Table) -> [f32; 4] {
    t.window.hands.page.whole(&t.duel().menu_scroll()).expect("the menu")
}

/// The menu slid under a finger until a row of it is whole in sight.
fn scrolled_to(t: &mut Table, row: &str) {
    let menu = menu_of(t);
    let (x, middle, by) = (f32::midpoint(menu[0], menu[2]), f32::midpoint(menu[1], menu[3]), (menu[3] - menu[1]) / 5.0);
    let tall = |t: &Table| t.window.hands.page.press_at(row).map_or(0.0, |at| at[3] - at[1]);
    let whole =
        rows(t).iter().filter_map(|r| t.window.hands.page.press_at(r)).map(|at| at[3] - at[1]).fold(0.0, f32::max);
    for _ in 0..30 {
        if tall(t) + 1.0 >= whole {
            return;
        }
        t.slide((x, middle + by), (x, middle - by));
    }
    panic!("{row} is not to be reached: {} of {whole} in {menu:?}", tall(t));
}

/// A card pressed, any there is: one in a pile once its pile is open.
fn pointed(t: &mut Table, dice: &mut Dice, form: Form) -> Option<i32> {
    for _ in 0..3 {
        let open = t.duel().strip;
        let state = t.state();
        let here = |u: &i32| match (open, state.place_of(*u)) {
            (Some((seat, kind)), Some(Place::Pile(p))) => p.seat == seat && p.kind == kind,
            (Some(_), _) => false,
            _ => true,
        };
        let reach: Vec<i32> = state.cards.values().map(|c| c.uid).filter(|u| t.has_card(*u) && here(u)).collect();
        if reach.is_empty() {
            return None;
        }
        let uid = reach[dice.below(reach.len())];
        let at = t.card(uid);
        if form.phone() {
            t.tap_at(at);
        } else {
            t.click_at(at, Button::Primary);
        }
        if t.duel().inspected == Some(uid) && !rows(t).is_empty() {
            return Some(uid);
        }
    }
    None
}

fn pressed(form: Form, size: (i32, i32), density: f32, steps: usize, keys: bool) -> BTreeMap<String, usize> {
    let mut t = table(form, size, density);
    let mut dice = Dice(7);
    let mut silent = BTreeMap::new();
    let mut tried = 0;
    for _ in 0..steps {
        for _ in 0..3 {
            t.key("escape");
        }
        let Some(uid) = pointed(&mut t, &mut dice, form) else { continue };
        let (words, does): (String, Presses) = if keys {
            let (verb, key) = letters::keys()[dice.below(letters::keys().len())];
            let row = ALL.iter().find(|r| r.scope == DeskScope::Duel && r.action == key).expect("a row");
            let c = row.chord;
            let press = move |t: &mut Table| {
                t.window.hands.dispatch(Input::Key(c.key, c.ctrl, c.shift, c.alt));
                t.still();
            };
            (format!("key {}", verb.serial_name()), Box::new(press))
        } else {
            let rows = rows(&t);
            let row = rows[dice.below(rows.len())].clone();
            let words = t.window.does(&row).join(" / ");
            let phone = form.phone();
            let press = move |t: &mut Table| {
                if phone {
                    scrolled_to(t, &row);
                    t.tap(&row);
                } else {
                    t.click(&row);
                }
            };
            (format!("row {words}"), Box::new(press))
        };
        let was = place(&t, uid);
        let before = stands(&t);
        does(&mut t);
        tried += 1;
        if stands(&t) == before {
            *silent.entry(format!("{words} on a {} in {was}", t.name(uid))).or_default() += 1;
        }
    }
    assert!(tried * 3 > steps * 2, "{tried} of {steps} tried");
    silent
}

/// Every row of a card's menu is read to its end, and the last is come to by the arrows, in small windows too (B1874).
#[test]
fn a_card_s_menu_is_whole_and_walked_to_its_end() {
    for size in [(1024, 702), (1280, 720), (1440, 900), (1920, 1080)] {
        let mut t = table(Form::Desk, size, 1.0);
        let hand = t.hand(0);
        let pile = t.at_pile(0, PileKind::Deck);
        for at in (0..hand.len()).map(Some).chain([None]) {
            t.key("escape");
            let at = at.map_or(pile, |n| t.card(hand[n]));
            t.click_at(at, Button::Primary);
            let all = rows(&t);
            if all.is_empty() {
                continue;
            }
            for name in &all {
                let named = t.window.hands.page.presses().into_iter().find(|(p, _)| p.name == *name);
                let words = named.and_then(|(p, _)| p.label.clone()).expect("its words");
                let cut = !t.whole(&words, Role::Text) && !t.whole(&words, Role::TextMedium);
                assert!(!cut, "{size:?}: {words} is cut");
            }
            let menu = menu_of(&t);
            assert!(menu[0] >= 0.0 && menu[2] <= size.0 as f32 && menu[3] <= size.1 as f32, "{size:?}: {menu:?}");
        }
        // By the keys alone: down to the last, each in sight as it is come to.
        t.key("escape");
        t.walk_to(hand[0]);
        t.key("enter");
        let all = rows(&t);
        assert!(all.len() > 3, "{all:?}");
        for name in &all {
            let (at, menu) = (t.window.hands.page.press_at(name).expect("in sight"), menu_of(&t));
            assert!(at[3] - at[1] > 20.0 && at[3] <= menu[3] + 0.5, "{size:?}: {name} at {at:?} in {menu:?}");
            t.key("down");
        }
    }
}

/// A menu longer than its room begins at its top, whatever the last card's was slid to (B239).
#[test]
fn a_menu_begins_at_its_top() {
    let mut t = table(Form::Phone { tall: false }, (2_400, 1_080), 2.625);
    let hand = t.hand(0);
    let first = |t: &Table| t.window.hands.page.press_at("duel:verb:0").map_or(0.0, |at| at[3] - at[1]);
    t.tap_at(t.card(hand[0]));
    let whole = first(&t);
    assert!(whole > 20.0, "{whole}");
    // Pressed while the first's stands, and once it has been put away.
    for shut in [false, true] {
        let last = rows(&t).last().expect("rows").clone();
        scrolled_to(&mut t, &last);
        assert!(first(&t) < whole, "the menu is longer than its room");
        if shut {
            t.key("escape");
        }
        t.tap_at(t.card(hand[1 + usize::from(shut)]));
        assert!((first(&t) - whole).abs() < 1.0, "shut {shut}: {} of {whole}", first(&t));
    }
}

#[test]
fn nothing_offered_in_a_small_window_does_nothing() {
    for keys in [false, true] {
        assert_eq!(pressed(Form::Desk, (1_000, 720), 1.0, 90, keys), BTreeMap::new(), "keys {keys}");
    }
}

#[test]
fn nothing_offered_on_a_phone_lying_down_does_nothing() {
    assert_eq!(pressed(Form::Phone { tall: false }, (2_400, 1_080), 2.625, 90, false), BTreeMap::new());
}
