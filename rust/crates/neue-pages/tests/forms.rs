//! The builder laid out for a tablet and a phone (`NEUE.md` §1b–§1c): which form a window is, the panes `PaneBudget`
//! gives a finger's page, a phone lying down, and an upright phone's dock under the deck, with the finger's taps that
//! move it and give the search the keys.

use neue_pages_common as common;

use common::hands::Hands;
use neue_core::layout::pane_budget;
use neue_pages::builder::{DOCK, Form, SEARCH};
use neue_pages::fingers::FingerPhase;
use neue_pages::phone::PoolStop;

/// A Pixel Tablet lying down, a Pixel 7 upright and lying down: their windows in pixels and their densities.
const TABLET: (i32, i32, f32) = (2560, 1600, 2.0);
const PHONE_UPRIGHT: (i32, i32, f32) = (1080, 2400, 2.625);
const PHONE_LYING: (i32, i32, f32) = (2400, 1080, 2.625);
/// What the window keeps of itself on a finger's screen, in dp: a tablet's strip and a phone's tabs, beside the page or
/// under it (`IndexStrip`, `SideTabs`, `TabBar`).
const TABS: f32 = 56.0;

fn hands((width, height, density): (i32, i32, f32)) -> Hands {
    Hands::new(Form::of(width as f32 / density, height as f32 / density, true), width, height, density)
}

#[test]
fn a_window_s_form_is_its_smallest_width_and_its_posture() {
    for ((width, height, density), form) in [
        (TABLET, Form::Tablet),
        (PHONE_UPRIGHT, Form::Phone { tall: true }),
        (PHONE_LYING, Form::Phone { tall: false }),
        // A tablet held upright is a tablet: a phone is told by its smallest width.
        ((1600, 2560, 2.0), Form::Tablet),
    ] {
        assert_eq!(Form::of(width as f32 / density, height as f32 / density, true), form, "{width}x{height}");
    }
    assert_eq!(Form::of(411.0, 914.0, false), Form::Desk, "no touch is the desk, whatever its size");
}

#[test]
fn a_tablet_shares_its_page_by_pane_budget_s_touch_rules() {
    let hands = hands(TABLET);
    let (width, height, density) = TABLET;
    let under = height - (48.0 * density) as i32;
    let want = pane_budget::solve(
        (width as f32 / density - TABS) as i32,
        (under as f32 / density) as i32,
        pane_budget::Choices {
            touch: true,
            groups_on: false,
            ai_docked: false,
            pool_hidden: false,
            column_hidden: false,
        },
    );
    assert_eq!(hands.frame().budget, want);
    assert!(want.deck >= pane_budget::DECK_FLOOR, "{want:?}");
    // The deck's row over it is a touch row and a gap.
    let deck = hands.rect("wheel:deck");
    let main = hands.rect("pane:main");
    assert!(main[1] - deck[1] >= pane_budget::TOUCH_ROW as f32 * density - 1.0, "{deck:?} {main:?}");
    // Its bar has the middle's room, its words set a size up; one wide enough for every action has no picture of the deck
    // yet (`NEUE.md` §1b).
    let said =
        |hands: &Hands| -> Vec<String> { common::ours(&hands.page).into_iter().map(|(_, words, _)| words).collect() };
    let words = said(&hands);
    assert!(words.iter().any(|w| w == "More") && !words.iter().any(|w| w == "Export"), "{words:?}");
    let words = said(&self::hands((3400, 1600, 2.0)));
    assert!(words.iter().any(|w| w == "Export") && !words.iter().any(|w| w == "Picture"), "{words:?}");
}

#[test]
fn a_phone_lying_down_is_its_pool_a_rule_and_the_deck_with_no_column() {
    let hands = hands(PHONE_LYING);
    let (width, _, density) = PHONE_LYING;
    let panes = pane_budget::phone(width as f32 / density - TABS, false, true);
    let pool = hands.rect("pool");
    assert!((pool[2] - pool[0] - panes.pool * density).abs() <= 1.0, "{pool:?} {panes:?}");
    let deck = hands.rect("wheel:deck");
    assert!((deck[0] - pool[2] - pane_budget::RULE * density).abs() <= 1.0);
    assert!((deck[2] - width as f32).abs() < 0.5, "the deck takes the rest");
    assert!(
        hands.page.targets("card:main:").len() == hands.app.builder.deck.main.len(),
        "every Main Deck card in view"
    );
}

#[test]
fn an_upright_phone_s_dock_stops_where_a_finger_taps_and_typing_takes_the_screen() {
    let mut hands = hands(PHONE_UPRIGHT);
    let (_, height, density) = PHONE_UPRIGHT;
    let split = hands.frame().dock.expect("an upright phone's dock");
    assert_eq!(split.stop, PoolStop::Half);
    let deck = hands.rect("wheel:deck");
    let above = height as f32 - TABS * density;
    assert!((deck[3] + split.height as f32 - above).abs() <= 1.0, "the deck over the dock, over the tabs: {deck:?}");
    assert!(!hands.page.targets("card:pool:").is_empty(), "Split shows the pool's cards");
    // A tap on Deck brings the dock down to its stops alone; the deck takes the room.
    let at = hands.middle(&format!("{DOCK}PEEK"));
    hands.finger(0, FingerPhase::Down, at);
    hands.finger(0, FingerPhase::Up, at);
    hands.wait(1_000);
    assert_eq!(hands.app.builder.prefs.dock, PoolStop::Peek);
    assert!(hands.page.targets("card:pool:").is_empty(), "at Deck, no results");
    assert!(hands.rect("wheel:deck")[3] > deck[3]);
    // Pool takes the screen.
    let at = hands.middle(&format!("{DOCK}FULL"));
    hands.finger(0, FingerPhase::Down, at);
    hands.finger(0, FingerPhase::Up, at);
    hands.wait(1_000);
    assert_eq!(hands.frame().dock.map(|d| d.stop), Some(PoolStop::Full));
    // Back to Deck, then the search: it takes the screen while it has the keys, and lets go to Split, never Deck.
    let at = hands.middle(&format!("{DOCK}PEEK"));
    hands.finger(0, FingerPhase::Down, at);
    hands.finger(0, FingerPhase::Up, at);
    hands.wait(1_000);
    assert_eq!(hands.app.builder.prefs.dock, PoolStop::Peek);
    // At Deck the field is not in view: the stop it remembers is Deck while a search from Split goes on.
    let at = hands.middle(&format!("{DOCK}HALF"));
    hands.finger(0, FingerPhase::Down, at);
    hands.finger(0, FingerPhase::Up, at);
    hands.wait(1_000);
    hands.app.builder.prefs.dock = PoolStop::Peek;
    hands.app.builder.search_focused = true;
    hands.lay_out();
    hands.wait(1_000);
    assert_eq!(hands.frame().dock.map(|d| d.stop), Some(PoolStop::Full), "typing means the pool");
    // The dock covers the deck whole: nothing of the deck is laid out under it, to be drawn or touched (the first walk
    // drew the deck squeezed into the dock's top), and the field stands near the top of the page.
    assert!(hands.page.targets("wheel:deck").is_empty() && hands.page.targets("card:main:").is_empty());
    let field = hands.middle(SEARCH);
    assert!(field.1 < (height / 4) as f32, "the field near the top: {field:?}");
    hands.app.builder.let_go_of_search();
    assert_eq!(hands.app.builder.prefs.dock, PoolStop::Half, "never closing over the answer");
}

#[test]
fn a_finger_on_the_deck_lets_go_of_the_search() {
    let mut hands = hands(TABLET);
    let field = hands.middle(SEARCH);
    hands.finger(0, FingerPhase::Down, field);
    hands.finger(0, FingerPhase::Up, field);
    assert!(hands.app.builder.search_focused);
    hands.clock += 1_000;
    let card = hands.middle("card:main:0");
    hands.finger(0, FingerPhase::Down, card);
    assert!(!hands.app.builder.search_focused);
    hands.finger(0, FingerPhase::Up, card);
}
