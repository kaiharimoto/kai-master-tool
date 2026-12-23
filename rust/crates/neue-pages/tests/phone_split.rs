//! The phone's deck and pool side by side (`docs/improve/phone-split.md`): one row of words over the search, the pool begun
//! where the deck ends, and what the pool keeps to itself said only at Pool. None of it is Kotlin's.
#![allow(clippy::expect_used, clippy::panic)] // A test says what is missing by failing.

mod common;

use common::hands::Hands;
use neue_pages::builder::{DockPane, Form};
use neue_pages::fingers::FingerPhase;
use neue_pages::panes;
use neue_pages::phone::PoolStop;

/// Two phones: a tall one, and the narrowest and shortest there is to hold (360 × 640 dp).
const TALL: ((i32, i32), f32) = ((1080, 2400), 2.625);
const SMALL: ((i32, i32), f32) = ((1080, 1920), 3.0);

fn phone(((width, height), density): ((i32, i32), f32)) -> Hands {
    let mut hands = Hands::new(Form::Phone { tall: true }, width, height, density);
    hands.wait(1_000);
    hands
}

fn tap(hands: &mut Hands, name: &str) {
    let at = hands.page.press_at(name).unwrap_or_else(|| panic!("{name} is not on the page"));
    hands.tap((f32::midpoint(at[0], at[2]), f32::midpoint(at[1], at[3])));
    hands.wait(1_000);
}

fn says(hands: &Hands, words: &str) -> bool {
    hands.page.readings().iter().any(|r| r.value == words)
}

/// The pool's rows of cards that are whole on the screen, over the tabs along its foot.
fn rows(hands: &Hands) -> usize {
    let foot = hands.size.1 as f32 - 56.0 * hands.kit.density;
    let cards = hands.page.targets("card:pool:");
    let tall = cards.first().map_or(0.0, |(_, r)| r[3] - r[1]);
    let mut tops: Vec<i32> = cards
        .iter()
        .filter(|(_, r)| r[3] <= foot + 1.0 && r[3] - r[1] >= tall - 1.0)
        .map(|(_, r)| r[1].round() as i32)
        .collect();
    tops.sort_unstable();
    tops.dedup();
    tops.len()
}

#[test]
fn whole_rows_of_the_pool_stand_under_the_whole_deck() {
    for (size, least) in [(TALL, 3), (SMALL, 1)] {
        let hands = phone(size);
        assert!(rows(&hands) >= least, "{size:?}: {}", rows(&hands));
        // Every card of the deck is there, whole, over the dock.
        let top = hands.rect("dock:HALF")[1];
        for (section, count) in [("main", 40), ("extra", 15), ("side", 15)] {
            let cards = hands.page.targets(&format!("card:{section}:"));
            assert_eq!(cards.len(), count);
            assert!(cards.iter().all(|(_, r)| r[3] <= top + 1.0), "{size:?}: {section} goes under the dock");
        }
        // And the dock begins where they end: less than a finger's row of blank paper between them.
        let end = hands.page.targets("card:side:").iter().map(|(_, r)| r[3]).fold(0.0, f32::max);
        assert!(top - end < 48.0 * hands.kit.density, "{size:?}: {}", top - end);
    }
}

#[test]
fn its_one_row_holds_every_tab_and_stop_a_finger_wide() {
    for size in [TALL, SMALL] {
        let mut hands = phone(size);
        for groups in [false, true] {
            hands.app.builder.groups_on = groups;
            hands.lay_out();
            hands.wait(1_000);
            let tabs: &[&str] = if groups { &["cards", "groups", "details"] } else { &["cards", "details"] };
            let names = tabs.iter().map(|tab| format!("{}{tab}", panes::DOCK_PANE));
            let names: Vec<String> = names.chain(["PEEK", "HALF", "FULL"].map(|stop| format!("dock:{stop}"))).collect();
            let at: Vec<[f32; 4]> = names.iter().map(|name| hands.page.press_at(name).expect("there")).collect();
            let finger = 48.0 * hands.kit.density - 1.0;
            for (name, r) in names.iter().zip(&at) {
                assert!(r[2] - r[0] >= finger && r[3] - r[1] >= finger, "{name}: {r:?}");
                assert!(r[0] >= 0.0 && r[2] <= hands.size.0 as f32, "{name}: {r:?}");
                assert_eq!(r[1].to_bits(), at[0][1].to_bits(), "{name} is on the one row");
            }
            assert!(at.windows(2).all(|two| two[0][2] <= two[1][0] + 0.5), "{at:?}");
        }
    }
}

#[test]
fn beside_the_deck_the_pool_says_only_what_is_not_as_it_was_and_all_of_it_at_pool() {
    let mut hands = phone(TALL);
    let height = |hands: &Hands| hands.page.targets("card:pool:")[0].1[1];
    let (first, all) = (height(&hands), ["All cards", "New list", "Text", "Side"]);
    assert!(all.iter().all(|words| !says(&hands, words)) && !says(&hands, "60"));
    // Fewer cards than there are: how many.
    hands.app.builder.query = "Lantern".into();
    hands.lay_out();
    let found = hands.page.targets("card:pool:").len();
    assert!(found > 0 && found < 10 && says(&hands, &found.to_string()), "{found}");
    assert!(!says(&hands, "Text") && height(&hands) > first);
    hands.app.builder.query.clear();
    hands.lay_out();
    // A switch turned is in sight, to be turned back.
    for turn in [panes::POOL_SIDE, panes::POOL_TEXT] {
        tap(&mut hands, "dock:FULL");
        assert!(all.iter().all(|words| says(&hands, words)) && says(&hands, "60"));
        tap(&mut hands, turn);
        tap(&mut hands, "dock:HALF");
        assert!(says(&hands, "All cards"), "{turn}");
        tap(&mut hands, turn);
        assert!(!says(&hands, "All cards"), "{turn}");
    }
    assert!((height(&hands) - first).abs() < 1.0);
}

#[test]
fn a_tab_pressed_at_deck_brings_up_what_it_names() {
    let mut hands = phone(SMALL);
    tap(&mut hands, "dock:PEEK");
    assert_eq!(hands.app.builder.prefs.dock, PoolStop::Peek);
    assert!(hands.page.targets("card:pool:").is_empty());
    tap(&mut hands, "dock-pane:details");
    assert_eq!((hands.app.builder.prefs.dock, hands.app.builder.dock_pane()), (PoolStop::Half, DockPane::Details));
    tap(&mut hands, "dock:FULL");
    tap(&mut hands, "dock-pane:cards");
    assert_eq!((hands.app.builder.prefs.dock, hands.app.builder.dock_pane()), (PoolStop::Full, DockPane::Cards));
}

/// A card carried down out of the deck: the search's place says what letting go does, and the cards under it stand still.
#[test]
fn a_card_carried_over_the_pool_moves_nothing_in_it() {
    let mut hands = phone(TALL);
    let stood = hands.page.targets("card:pool:");
    let had = hands.app.builder.deck.main.len();
    let from = hands.middle("card:main:2");
    let to = hands.middle("card:pool:7");
    hands.finger(0, FingerPhase::Down, from);
    // A press held picks the card up, whichever way it goes after.
    for step in 0..=12 {
        hands.clock += 16;
        let t = step as f32 / 12.0;
        let across = if step < 3 { 60.0 * step as f32 } else { (to.0 - from.0) * t };
        let down = if step < 3 { 0.0 } else { (to.1 - from.1) * t };
        hands.finger(0, FingerPhase::Moved, (from.0 + across, from.1 + down));
    }
    assert!(hands.app.builder.carry.is_some() && says(&hands, "Let go to remove"), "{:?}", hands.app.builder.carry);
    let stands = hands.page.targets("card:pool:");
    let at =
        |cards: &[(String, [f32; 4])]| cards.iter().map(|(n, r)| (n.clone(), r.map(f32::to_bits))).collect::<Vec<_>>();
    assert_eq!(at(&stands), at(&stood));
    hands.finger(0, FingerPhase::Up, to);
    hands.wait(1_000);
    assert_eq!(hands.app.builder.deck.main.len(), had - 1);
    assert!(!says(&hands, "Let go to remove"));
}

#[test]
fn at_rest_it_asks_for_no_frame() {
    for size in [TALL, SMALL] {
        let hands = phone(size);
        assert_eq!(hands.shell.wakes(&hands.app, hands.clock), None);
    }
}

/// A card of the pool for the main deck that the deck has none of: what it is called, and its middle.
fn new_card(hands: &Hands) -> (String, (f32, f32)) {
    let state = &hands.app.builder;
    let cards = &state.results().0;
    let first = cards.iter().position(|card| !state.deck.main.contains(&card.id) && !card.is_extra_deck());
    let name = format!("card:pool:{}", first.expect("a card"));
    let at = hands.middle(&name);
    (name, at)
}

/// The critic's: a card tapped twice in its middle and twice again, with a deck that starts a row between them. Both were meant
/// for the one card, and it is under the finger still.
#[test]
fn the_pool_stands_still_under_a_finger_that_is_adding_cards() {
    for size in [TALL, SMALL] {
        for had in [0, 9, 10, 19, 20, 29, 30, 39, 40, 49, 50] {
            let mut hands = phone(size);
            let deck = &mut hands.app.builder.deck;
            // None of them is the card to be added, which may be there three times.
            deck.main = (0..had).map(|n| deck.main[n % 40]).collect();
            hands.lay_out();
            hands.wait(1_000);
            let (name, at) = new_card(&hands);
            // The card tapped rises a little, being the one chosen. One beside it does not.
            let beside = if name == "card:pool:0" { "card:pool:1" } else { "card:pool:0" };
            let stands = |hands: &Hands| [hands.rect(beside)[1], hands.rect("dock:HALF")[1]].map(f32::to_bits);
            let stood = stands(&hands);
            for more in 1..=2 {
                hands.double_tap(at, at);
                hands.wait(1_000);
                assert_eq!(hands.app.builder.deck.main.len(), had + more, "{size:?} from {had}, the {more}. time");
                assert_eq!(stands(&hands), stood, "{size:?} from {had}");
            }
            let main = &hands.app.builder.deck.main;
            assert_eq!(main[had], main[had + 1]);
            // Up to forty the deck has its room already, and its cards are as large as they will be.
            if size == TALL && had + 2 <= 40 {
                let wide = |hands: &Hands| hands.frame().fit.fit.sections[0].card_width;
                assert!((wide(&hands) - wide(&phone(size))).abs() < 0.5, "from {had}: {}", wide(&hands));
            }
        }
    }
}

/// Past forty the deck wants a row more. It has it once something else is touched, and the pool begins where it ends again.
#[test]
fn a_deck_that_outgrew_its_room_has_it_once_something_else_is_touched() {
    let mut hands = phone(TALL);
    let end = |hands: &Hands| hands.page.targets("card:side:").iter().map(|(_, r)| r[3]).fold(0.0, f32::max);
    let wide = |hands: &Hands| {
        let r = hands.rect("card:main:1");
        r[2] - r[0]
    };
    let (dock, card) = (hands.rect("dock:HALF")[1], wide(&hands));
    let (_, at) = new_card(&hands);
    hands.double_tap(at, at);
    hands.wait(1_000);
    assert_eq!(hands.app.builder.deck.main.len(), 41);
    assert!((hands.rect("dock:HALF")[1] - dock).abs() < 0.5 && wide(&hands) < card && end(&hands) <= dock);
    // A finger on the deck itself.
    let at = hands.middle("card:main:2");
    hands.tap(at);
    hands.wait(1_000);
    assert!(hands.rect("dock:HALF")[1] > dock + 40.0 && (wide(&hands) - card).abs() < 0.5);
}

#[test]
fn a_window_of_another_size_has_its_own_room() {
    let mut hands = phone(TALL);
    let (_, at) = new_card(&hands);
    hands.double_tap(at, at);
    hands.wait(1_000);
    hands.size.1 -= 300;
    hands.lay_out();
    hands.wait(1_000);
    let held = hands.rect("dock:HALF")[1];
    let at = hands.middle("card:main:2");
    hands.tap(at);
    hands.wait(1_000);
    assert!((hands.rect("dock:HALF")[1] - held).abs() < 0.5, "it was worked out for this window already");
}
