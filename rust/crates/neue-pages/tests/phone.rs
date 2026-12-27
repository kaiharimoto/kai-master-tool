//! A phone's builder under a finger (`TallBuilder.kt`, `DeckColumn.kt`): its dock dragged and thrown, its tabs, its cards'
//! four sizes, and a deck too tall for its room run along and scrolled by a card carried to its edge.
#![allow(clippy::expect_used, clippy::panic)] // A test says what is missing by failing.

use neue_pages_common as common;

use common::hands::Hands;
use neue_pages::builder::{self, DECK_SCROLL, DockPane, Form};
use neue_pages::fingers::FingerPhase;
use neue_pages::panes;
use neue_pages::phone::{PhoneCardSize, PoolStop};

fn upright() -> Hands {
    let mut hands = Hands::new(Form::Phone { tall: true }, 1080, 2400, 2.625);
    hands.wait(1_000);
    hands
}

fn tap(hands: &mut Hands, name: &str) {
    let r = hands.page.press_at(name).unwrap_or_else(|| panic!("{name} is not on the page"));
    hands.tap((f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3])));
    hands.wait(1_000);
}

fn says(hands: &Hands, words: &str) -> bool {
    hands.page.readings().iter().any(|r| r.value == words)
}

/// The dock's top edge.
fn top(hands: &Hands) -> f32 {
    hands.rect("dock:HALF")[1]
}

#[test]
fn a_thumb_drags_the_dock_and_it_goes_to_the_nearest_stop_while_the_deck_stays() {
    let mut hands = upright();
    let (from, deck) = (hands.middle("dock:HALF"), hands.rect("card:main:0"));
    let rest = top(&hands);
    hands.finger(0, FingerPhase::Down, from);
    for step in 1..=10 {
        hands.clock += 16;
        hands.finger(0, FingerPhase::Moved, (from.0, from.1 + 80.0 * step as f32));
    }
    assert!((top(&hands) - rest - (800.0 - 21.0)).abs() < 2.0, "{} {rest}", top(&hands));
    let stands = hands.rect("card:main:0").map(f32::to_bits);
    assert_eq!(stands, deck.map(f32::to_bits), "the deck is not fitted again under a thumb");
    hands.finger(0, FingerPhase::Up, (from.0, from.1 + 800.0));
    let let_go = top(&hands);
    assert_eq!(hands.app.builder.prefs.dock, PoolStop::Peek);
    assert!((let_go - rest).abs() > 700.0, "from where it was let go");
    hands.wait(1_000);
    let low = top(&hands);
    assert!(low > let_go, "it is at its stop");
    assert_eq!(hands.shell.wakes(&hands.app, hands.clock), None, "and asks for no frame there");
    // Thrown up, it goes further than it was dragged.
    let from = hands.middle("dock:HALF");
    hands.finger(0, FingerPhase::Down, from);
    for step in 1..=5 {
        hands.clock += 16;
        hands.finger(0, FingerPhase::Moved, (from.0, from.1 - 100.0 * step as f32));
    }
    hands.finger(0, FingerPhase::Up, (from.0, from.1 - 500.0));
    assert_eq!(hands.app.builder.prefs.dock, PoolStop::Half);
    hands.wait(1_000);
    assert!((top(&hands) - rest).abs() < 1.0);
}

#[test]
fn the_dock_s_tabs_open_what_they_say() {
    let mut hands = upright();
    tap(&mut hands, "dock-pane:details");
    assert!(says(&hands, "Nothing here."));
    let card = hands.app.builder.deck.main[0];
    let name = hands.app.builder.cards.by_id(card).expect("a card").name.clone();
    let at = hands.middle("card:main:0");
    hands.tap(at);
    hands.app.desk.viewing = None;
    hands.wait(2_000);
    hands.app.desk.viewing = None;
    hands.app.builder.selection = None;
    hands.app.builder.hovered = None;
    hands.lay_out();
    assert!(says(&hands, &name) && says(&hands, "Copies in the deck"), "the last card read stays");
    // The groups turned on are the Groups tab, and off, the cards again.
    tap(&mut hands, builder::GROUPS);
    assert_eq!(hands.app.builder.dock_pane(), DockPane::Groups);
    assert!(says(&hands, "Questions"));
    tap(&mut hands, "dock-pane:cards");
    assert!(!says(&hands, "Questions") && !hands.page.targets("card:pool:").is_empty());
    tap(&mut hands, "dock-pane:groups");
    assert!(hands.app.builder.dock_pane() == DockPane::Groups && says(&hands, "Questions"));
    tap(&mut hands, builder::GROUPS);
    assert_eq!(hands.app.builder.dock_pane(), DockPane::Cards);
}

#[test]
fn the_cards_have_four_sizes_from_the_view_menu_and_a_pinch() {
    let mut hands = upright();
    let small = hands.rect("card:main:0");
    tap(&mut hands, panes::VIEW);
    let labels: Vec<String> =
        hands.app.menu.as_ref().expect("View").rows.iter().map(|row| row.entry.label.clone()).collect();
    let all = ["Overview", "Compact cards", "Standard cards", "Large cards", "Extra deck", "Side deck", "Foil"];
    assert_eq!(labels, all);
    let row = hands.page.readings().into_iter().find(|r| r.value == "Large cards").expect("its row").bounds;
    hands.tap(((row.x + 4) as f32, (row.y + 4) as f32));
    hands.wait(1_000);
    assert_eq!(hands.app.builder.prefs.cards, PhoneCardSize::Large);
    let large = hands.rect("card:main:0");
    assert!(large[2] - large[0] > 2.0 * (small[2] - small[0]));
    assert_eq!(hands.app.settings().phone_card_size, "LARGE");
    // Two fingers together are one size smaller as they lift, and nothing before.
    let (x, y) = hands.middle("wheel:deck");
    hands.finger(0, FingerPhase::Down, (x - 300.0, y));
    hands.finger(1, FingerPhase::Down, (x + 300.0, y));
    for step in 1..=8 {
        hands.finger(0, FingerPhase::Moved, (x - 300.0 + 20.0 * step as f32, y));
        hands.finger(1, FingerPhase::Moved, (x + 300.0 - 20.0 * step as f32, y));
    }
    assert_eq!(hands.app.builder.prefs.cards, PhoneCardSize::Large);
    hands.finger(0, FingerPhase::Up, (x - 140.0, y));
    hands.finger(1, FingerPhase::Up, (x + 140.0, y));
    assert_eq!(hands.app.builder.prefs.cards, PhoneCardSize::Standard);
}

#[test]
fn a_deck_too_tall_is_run_along_and_keeps_its_row_when_the_size_changes() {
    let mut hands = upright();
    hands.app.builder.prefs.cards = PhoneCardSize::Standard;
    hands.lay_out();
    hands.wait(1_000);
    let had = hands.app.builder.deck.clone();
    let from = hands.middle("card:main:7");
    hands.drag(from, (from.0, from.1 - 400.0), 10);
    assert!((hands.app.builder.deck_scroll - 400.0).abs() < 1.0, "{}", hands.app.builder.deck_scroll);
    assert_eq!(hands.app.builder.deck, had, "and no card is moved");
    // Past the end it stops there.
    for _ in 0..20 {
        let r = hands.rect(DECK_SCROLL);
        hands.drag((r[0] + 60.0, r[3] - 20.0), (r[0] + 60.0, r[1] + 20.0), 6);
    }
    let (_, most) = hands.page.scroll(DECK_SCROLL).expect("it scrolls");
    assert!((hands.app.builder.deck_scroll - most as f32).abs() < 1.0);
    // Smaller cards: what was being read is still in view, and the deck stands within its new ends.
    hands.app.builder.prefs.cards = PhoneCardSize::Compact;
    hands.lay_out();
    let (_, most) = hands.page.scroll(DECK_SCROLL).expect("it scrolls");
    assert!(hands.app.builder.deck_scroll > 0.0 && hands.app.builder.deck_scroll <= most as f32);
    // And one that fits stands at its top.
    hands.app.builder.prefs.cards = PhoneCardSize::Overview;
    hands.lay_out();
    assert!(hands.app.builder.deck_scroll.abs() < f32::EPSILON);
}

#[test]
fn a_card_carried_to_the_deck_s_edge_scrolls_it_and_stops_when_it_is_let_go() {
    let mut hands = upright();
    hands.app.builder.prefs.cards = PhoneCardSize::Standard;
    hands.lay_out();
    hands.wait(1_000);
    let from = hands.middle("card:main:2");
    let r = hands.rect(DECK_SCROLL);
    hands.finger(0, FingerPhase::Down, from);
    hands.clock += 16;
    // Across first: along the deck a finger runs it.
    hands.finger(0, FingerPhase::Moved, (from.0 + 120.0, from.1));
    assert!(hands.app.builder.carry.is_some());
    let mut y = from.1;
    while hands.app.builder.deck_scroll <= 0.0 && y < r[3] + 400.0 {
        y += 20.0;
        hands.clock += 16;
        hands.finger(0, FingerPhase::Moved, (from.0 + 120.0, y));
        if hands.shell.wakes(&hands.app, hands.clock) == Some(i64::MIN) {
            hands.wait(200);
        }
    }
    let gone = hands.app.builder.deck_scroll;
    assert!(gone > 0.0, "the deck runs under it");
    hands.wait(200);
    assert!(hands.app.builder.deck_scroll > gone, "for as long as it is there");
    hands.finger(0, FingerPhase::Up, (from.0 + 120.0, y));
    hands.wait(100);
    let at = hands.app.builder.deck_scroll;
    hands.wait(500);
    assert!((hands.app.builder.deck_scroll - at).abs() < f32::EPSILON);
    assert_eq!(hands.shell.wakes(&hands.app, hands.clock), None);
}

#[test]
fn the_dock_glides_to_its_stop_and_a_throw_carries_it_further_than_a_push() {
    let mut hands = upright();
    let rest = top(&hands);
    // The same short way down, thrown and pushed.
    let go = |hands: &mut Hands, each: i64| {
        let from = hands.middle("dock:HALF");
        hands.finger(0, FingerPhase::Down, from);
        for step in 1..=5 {
            hands.clock += each;
            hands.finger(0, FingerPhase::Moved, (from.0, from.1 + 64.0 * step as f32));
        }
        hands.finger(0, FingerPhase::Up, (from.0, from.1 + 320.0));
        hands.app.builder.prefs.dock
    };
    assert_eq!(go(&mut hands, 400), PoolStop::Half, "pushed, it comes back");
    let let_go = top(&hands);
    assert!(let_go - rest > 150.0);
    hands.wait(60);
    let between = top(&hands);
    assert!(rest < between && between < let_go, "on its way: {rest} {between} {let_go}");
    hands.wait(1_000);
    assert!((top(&hands) - rest).abs() < 1.0);
    assert_eq!(go(&mut hands, 16), PoolStop::Peek, "thrown, it goes on");
}
