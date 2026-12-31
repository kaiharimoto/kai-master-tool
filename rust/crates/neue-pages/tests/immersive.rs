//! Immersive mode, the window as the page and nothing else: the ways in and out, the bars reached for at the window's edges
//! and by a finger, and a page that keeps its place through all of it.

use neue_pages_common as common;

use common::window::Window;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input, Wheel, WheelSystem};
use neue_pages::fingers::FingerPhase;
use neue_pages::shell::{App, Menu, PageId, Row};

const FULL: &str = "shell:full";
const DECKS: &str = "shell:go:decks";
/// The corner's words, which hold the index out.
const PLACE: &str = "shell:place";
const WIDE: f32 = 1920.0;
const TALL: f32 = 1080.0;
/// The bar, and how far past it a pointer may wander before it folds.
const BAR: f32 = 48.0;
const SLACK: f32 = 24.0;

fn desk(page: PageId) -> Window {
    let mut window = Window::desk(page);
    window.point((1000.0, 700.0));
    window
}

fn immersive(window: &Window) -> bool {
    window.hands.app.immersive()
}

/// Which of the bars are out: the index and the one along the top.
fn out(window: &Window) -> (bool, bool) {
    let index = window.hands.page.presses().iter().any(|(press, _)| press.name.starts_with("shell:go:"));
    (index, window.has(FULL))
}

/// Every card and every box of the page, where it stands.
fn placed(window: &Window, prefix: &str) -> Vec<(String, [f32; 4])> {
    window.hands.page.targets(prefix)
}

#[test]
fn the_ways_in_and_out_of_it() {
    type Way = fn(&mut Window);
    let into: [(&str, Way); 3] = [
        ("F11", |window| window.key("f11")),
        ("the bar", |window| window.click(FULL)),
        ("asked for", |window| window.hands.app.run(DeskAction::Immersive)),
    ];
    let back: [(&str, Way); 4] = [
        ("F11", |window| window.key("f11")),
        ("Esc", |window| window.key("escape")),
        ("Back", |window| assert!(window.hands.shell.back(&mut window.hands.app))),
        ("the bar", |window| {
            window.point((900.0, 0.0));
            window.click(FULL);
        }),
    ];
    for page in [PageId::Builder, PageId::Decks, PageId::Settings] {
        for (enters, enter) in &into {
            for (leaves, leave) in &back {
                let mut window = desk(page);
                enter(&mut window);
                window.settled();
                assert!(immersive(&window), "{enters}");
                window.point((900.0, 600.0));
                leave(&mut window);
                window.settled();
                assert!(!immersive(&window), "{enters}, then {leaves}");
                assert_eq!(window.hands.shell.page(), page, "and it is still on its page");
            }
        }
    }
}

#[test]
fn the_window_is_the_page_and_comes_back_as_it_was() {
    for page in [PageId::Builder, PageId::Decks, PageId::Format, PageId::Siding, PageId::Prep, PageId::Settings] {
        let mut window = desk(page);
        let before = (placed(&window, ""), window.set());
        window.key("f11");
        assert_eq!(out(&window), (false, false), "{page:?}");
        let page_only = placed(&window, "");
        assert!(page_only.iter().all(|(name, _)| !name.starts_with("shell:")), "{page:?}");
        // Laid out again it is where it was: nothing of the way in is still moving.
        window.settled();
        assert_eq!(placed(&window, ""), page_only);
        // The deck leaning under the pointer comes to rest, and then nothing asks for a frame.
        window.hands.wait(60_000);
        let (app, clock) = (&window.hands.app, window.hands.clock);
        assert_eq!(window.hands.shell.wakes(app, clock), None, "{page:?} asks for a frame");
        window.key("f11");
        assert_eq!((placed(&window, ""), window.set()), before, "{page:?}");
    }
}

#[test]
fn a_page_scrolled_and_chosen_from_keeps_its_place_through_it() {
    let mut window = Window::over(Form::Desk, (1920, 420), 1.0, PageId::Settings);
    window.click("settings:family:3");
    window.click("settings:family:5");
    window.click("settings:topic:17");
    let wheel = Wheel { notches: 3.0, shift: false, system: WheelSystem::Windows, lines: 3.0 };
    window.point((1000.0, 300.0));
    window.hands.dispatch(Input::Wheel(wheel));
    let detail = "scroll:settings:detail";
    let (words, at) = (window.set(), window.hands.app.scrolled(detail));
    assert!(at > 0);
    window.key("f11");
    assert_eq!(window.hands.app.scrolled(detail), at);
    window.key("f11");
    assert_eq!((window.hands.app.scrolled(detail), window.set()), (at, words));
}

#[test]
fn the_bar_is_reached_for_at_the_top_and_folds_past_its_slack_and_moves_no_card() {
    let mut window = desk(PageId::Builder);
    window.key("f11");
    let cards = placed(&window, "card:");
    assert!(cards.len() > 60);
    for (y, is_out) in [(9.0, false), (8.0, true), (BAR, true), (BAR + SLACK, true), (BAR + SLACK + 1.0, false)] {
        window.point((900.0, y));
        assert_eq!(out(&window), (false, is_out), "{y}");
        assert_eq!(placed(&window, "card:"), cards, "{y}: a bar that comes out moves nothing");
    }
    // It comes back only from the edge.
    window.point((900.0, BAR));
    assert_eq!(out(&window), (false, false));
    // It is the bar: over the page, the window's own width, and what is on it is pressed.
    window.point((900.0, 0.0));
    let full = window.hands.page.press_at(FULL).expect("the bar's own");
    assert!(full[1] >= 0.0 && full[3] <= BAR && full[2] > WIDE - 80.0, "{full:?}");
    window.click("action:export");
    assert!(window.hands.app.menu.is_some(), "its actions do what they do");
    // While a menu is up nothing new comes out, and what is out folds as it did.
    window.point((900.0, 600.0));
    assert_eq!(out(&window), (false, false));
    window.point((900.0, 2.0));
    assert_eq!(out(&window), (false, false), "not while a menu is open");
    window.key("escape");
    window.point((900.0, 3.0));
    assert_eq!(out(&window), (false, true));
}

#[test]
fn the_index_is_reached_for_at_the_left_and_turns_the_page() {
    let mut window = desk(PageId::Builder);
    window.key("f11");
    let cards = placed(&window, "card:");
    let rail = neue_kit::tokens::tokens().grid.rail as f32;
    for (x, is_out) in [(9.0, false), (8.0, true), (rail, true), (rail + SLACK, true), (rail + SLACK + 1.0, false)] {
        window.point((x, 500.0));
        assert_eq!(out(&window), (is_out, false), "{x}");
        assert_eq!(placed(&window, "card:").len(), cards.len());
    }
    assert_eq!(placed(&window, "card:"), cards);
    window.point((0.0, 500.0));
    assert!(!window.has("shell:pin"), "there is nothing to pin it beside");
    window.click(DECKS);
    assert_eq!(window.hands.shell.page(), PageId::Decks);
    assert!(immersive(&window), "a page turned to is as wide as the one before");
    window.point((1000.0, 600.0));
    assert_eq!(out(&window), (false, false));
    // Both at once, in their corner; and a pointer that left the window folds neither.
    window.point((2.0, 2.0));
    assert_eq!(out(&window), (true, true));
    window.hands.dispatch(Input::Left);
    assert_eq!(out(&window), (true, true));
    // The bottom has nothing to bring out.
    window.point((1000.0, 600.0));
    window.point((1000.0, TALL - 1.0));
    assert_eq!(out(&window), (false, false));
}

#[test]
fn an_index_pinned_beside_the_page_folds_for_it_and_stands_again() {
    let mut window = desk(PageId::Builder);
    window.hands.app.update_settings(|s| s.rail_pinned = true);
    window.settled();
    assert_eq!(out(&window), (true, true));
    let before = placed(&window, "");
    window.key("f11");
    assert_eq!(out(&window), (false, false));
    assert!(window.hands.app.settings().rail_pinned, "it is the person's still");
    window.key("f11");
    assert_eq!((out(&window), placed(&window, "")), ((true, true), before));
    // Standing there, the corner's words go home; put away for this mode, they bring it out over the page (B114).
    window.go(PageId::Decks);
    window.key("f11");
    window.point((900.0, 0.0));
    let said = |window: &Window, words: &str| window.said().iter().any(|s| s.ends_with(words));
    assert!(said(&window, "Open the index") && !said(&window, "Go to the Builder"), "{:?}", window.said());
    window.click(PLACE);
    window.point((900.0, 700.0));
    assert_eq!((window.hands.shell.page(), out(&window).0), (PageId::Decks, true));
    window.key("f11");
    assert!(said(&window, "Go to the Builder"));
    window.click(PLACE);
    assert_eq!(window.hands.shell.page(), PageId::Builder);
}

#[test]
fn an_index_held_out_folds_at_a_press_past_it_and_at_no_other() {
    let rail = neue_kit::tokens::tokens().grid.rail as f32;
    for wide in [false, true] {
        let mut window = desk(PageId::Builder);
        if wide {
            window.key("f11");
            window.point((900.0, 0.0));
        }
        window.click(PLACE);
        window.point((1000.0, 700.0));
        assert!(out(&window).0, "it is held, wherever the pointer goes");
        window.click_at((rail - 2.0, TALL - 200.0), Button::Primary);
        assert!(out(&window).0, "a press on it is its own");
        // A press on the bar is the bar's, before this mode was ever used too (B115).
        if wide {
            window.point((900.0, 0.0));
        }
        window.click_at((900.0, BAR - 2.0), Button::Primary);
        window.point((1000.0, 700.0));
        assert!(out(&window).0, "and one on the bar is the bar's");
        window.click_at((rail + 40.0, TALL - 10.0), Button::Primary);
        window.point((1000.0, 700.0));
        assert!(!out(&window).0, "one past it folds it");
    }
}

#[test]
fn what_is_typed_on_the_bar_holds_it_out_until_the_page_is_pressed() {
    let mut window = desk(PageId::Format);
    window.key("f11");
    window.click("format:name");
    assert!(window.hands.shell.field(&window.hands.app).is_some());
    assert_eq!(out(&window), (false, false), "it brings nothing out by itself");
    window.point((900.0, 0.0));
    window.point((900.0, 800.0));
    assert_eq!(out(&window), (false, true), "the caret is in it");
    window.typed("x");
    assert_eq!(out(&window), (false, true));
    window.click_at((900.0, BAR - 2.0), Button::Primary);
    assert!(window.hands.shell.field(&window.hands.app).is_some(), "a press on the bar is no press on the page");
    window.click_at((900.0, 1070.0), Button::Primary);
    assert!(window.hands.shell.field(&window.hands.app).is_none());
    window.point((900.0, 1069.0));
    assert_eq!(out(&window), (false, false));
    // The pool's search is no field of the bar's: it holds nothing out.
    let mut pool = desk(PageId::Builder);
    pool.key("f11");
    pool.key("slash");
    assert!(pool.hands.app.builder.search_focused);
    pool.point((900.0, 0.0));
    pool.point((900.0, 800.0));
    assert_eq!(out(&pool), (false, false));
    // Esc lets go of the field, and only then of the mode.
    window.click("format:name");
    window.key("escape");
    assert!(immersive(&window) && window.hands.shell.field(&window.hands.app).is_none());
    window.key("escape");
    assert!(!immersive(&window));
}

#[test]
fn esc_puts_away_what_is_open_before_it_leaves() {
    let mut window = desk(PageId::Builder);
    window.key("f11");
    window.click_at((1000.0, 400.0), Button::Primary);
    window.hands.app.run(DeskAction::Help);
    window.settled();
    assert!(window.hands.app.dialog_open());
    window.key("escape");
    assert!(!window.hands.app.dialog_open() && immersive(&window));
    let mut pressed = 0;
    while immersive(&window) {
        window.key("escape");
        pressed += 1;
        assert!(pressed < 4);
    }
    assert_eq!(window.hands.shell.page(), PageId::Builder);
}

#[test]
fn its_words_say_which_way_it_goes() {
    let caption = |window: &mut Window| {
        window.point((900.0, 0.0));
        window.point(window.at(FULL));
        window.hands.shell.caption(&window.hands.app).map(|caption| caption.words.clone()).unwrap_or_default()
    };
    let mut window = desk(PageId::Builder);
    assert!(caption(&mut window).starts_with("Full screen"), "{}", caption(&mut window));
    window.key("f11");
    assert!(caption(&mut window).starts_with("Leave full screen"));
}

/// A finger's, whose way to an edge the system takes: a tap on the paper there.
fn touched(form: Form, size: (i32, i32), density: f32) -> Window {
    let mut window = Window::over(form, size, density, PageId::Builder);
    window.hands.app.run(DeskAction::Immersive);
    window.settled();
    assert!(immersive(&window) && out(&window) == (false, false));
    window
}

fn tap(window: &mut Window, at: (f32, f32)) {
    window.hands.clock += 1_000;
    window.hands.tap(at);
}

#[test]
fn a_finger_taps_the_paper_at_the_edges_for_the_bars() {
    let mut window = touched(Form::Tablet, (2560, 1600), 2.0);
    let cards = placed(&window, "card:");
    // The paper along the top is 32 dp.
    tap(&mut window, (1200.0, 65.0));
    assert_eq!(out(&window), (false, false));
    tap(&mut window, (1200.0, 63.0));
    assert_eq!(out(&window), (false, true));
    assert_eq!(placed(&window, "card:"), cards);
    // One on the bar is the bar's, and one on the page folds it.
    tap(&mut window, (1200.0, 1590.0));
    assert_eq!(out(&window), (false, false));
    tap(&mut window, (40.0, 1200.0));
    assert_eq!(out(&window), (true, false));
    tap(&mut window, (1200.0, 1590.0));
    assert_eq!(out(&window), (false, false));
    // It is the first finger that taps, wherever another one rests.
    window.hands.clock += 1_000;
    window.hands.finger(0, FingerPhase::Down, (1200.0, 40.0));
    window.hands.finger(1, FingerPhase::Down, (1500.0, 1000.0));
    window.hands.finger(1, FingerPhase::Moved, (1502.0, 1000.0));
    window.hands.wait(40);
    window.hands.finger(0, FingerPhase::Up, (1200.0, 40.0));
    assert_eq!(out(&window), (false, true));
    window.hands.finger(1, FingerPhase::Up, (1502.0, 1000.0));
    // Its index is as wide as a finger's strip: a finger that comes down on it leaves it, and one past its slack folds it.
    // The slack is Kotlin's: pixels of the glass, whatever its density.
    let strip = neue_kit::tokens::tokens().grid.strip as f32 * 2.0;
    for (x, stays) in [(strip + SLACK - 1.0, true), (strip + SLACK + 1.0, false)] {
        tap(&mut window, (40.0, 1_200.0));
        assert_eq!(out(&window), (true, false));
        window.hands.clock += 1_000;
        window.hands.finger(0, FingerPhase::Down, (x, 1_400.0));
        assert_eq!(out(&window), (stays, false), "{x}");
        window.hands.finger(0, FingerPhase::Up, (x, 1_400.0));
        tap(&mut window, (1200.0, 1590.0));
    }
    // A finger drawn along the edge, or resting on it, is no tap.
    window.hands.clock += 1_000;
    window.hands.drag((1200.0, 40.0), (1300.0, 40.0), 6);
    assert_eq!(out(&window), (false, false));
    window.hands.clock += 1_000;
    window.hands.finger(0, FingerPhase::Down, (1200.0, 40.0));
    window.hands.wait(400);
    window.hands.finger(0, FingerPhase::Up, (1200.0, 40.0));
    assert_eq!(out(&window), (false, false));
    // The bar's own way out.
    tap(&mut window, (1200.0, 20.0));
    let full = window.at(FULL);
    tap(&mut window, full);
    window.settled();
    assert!(!immersive(&window));
}

#[test]
fn a_phone_folds_its_tabs_and_its_bar() {
    let mut window = Window::phone(PageId::Builder);
    let tabs = placed(&window, "shell:");
    assert!(window.hands.page.press_at(DECKS).is_some(), "{tabs:?}");
    window.hands.app.run(DeskAction::Immersive);
    window.settled();
    assert!(window.hands.page.press_at(DECKS).is_none(), "its tabs are bars too");
    assert!(window.hands.shell.back(&mut window.hands.app));
    window.settled();
    assert!(!immersive(&window) && window.hands.page.press_at(DECKS).is_some());
    assert_eq!(placed(&window, "shell:"), tabs);
}

#[test]
fn the_wheel_moves_nothing_that_stands_under_an_open_menu() {
    let mut window = Window::over(Form::Desk, (1920, 420), 1.0, PageId::Settings);
    window.click("settings:family:3");
    window.click("settings:family:5");
    window.click("settings:topic:17");
    let detail = "scroll:settings:detail";
    let turned = |window: &mut Window| {
        window.point((1000.0, 300.0));
        let wheel = Wheel { notches: 3.0, shift: false, system: WheelSystem::Windows, lines: 3.0 };
        window.hands.dispatch(Input::Wheel(wheel));
        window.hands.lay_out();
        window.hands.app.scrolled(detail)
    };
    let row = Row::new("one", "One", |_: &mut App| ());
    window.hands.app.menu = Some(Menu::new("toy", (1300.0, 100.0), vec![row]));
    window.hands.lay_out();
    assert_eq!(turned(&mut window), 0);
    window.hands.app.menu = None;
    window.hands.lay_out();
    assert!(turned(&mut window) > 0, "with the menu away it is the page's again");
}

/// One key hears each press once: only the system's menu can say a press again (B111).
#[test]
fn a_key_pressed_twice_in_a_moment_is_two_presses() {
    let mut window = desk(PageId::Builder);
    let zoom = |window: &Window| window.hands.app.settings().scale;
    let whole = zoom(&window);
    let press = |window: &mut Window| window.hands.dispatch(Input::Key("equals", true, false, false));
    press(&mut window);
    let once = zoom(&window);
    window.hands.clock += 10;
    press(&mut window);
    let twice = zoom(&window);
    assert!(once > whole && twice > once, "{whole}, {once}, {twice}");
}

/// A tablet's index is its strip: the bar's subject starts after that, not after a whole index (B75).
#[test]
fn a_page_s_name_on_a_tablet_starts_after_the_strip() {
    let grid = neue_kit::tokens::tokens().grid;
    let edge = (grid.margin + 3 * grid.module + 2 * grid.gutter + grid.pane) as f32;
    for (form, index) in [(Form::Desk, 0), (Form::Tablet, grid.strip)] {
        let window = Window::over(form, (1920, 1200), 1.0, PageId::Settings);
        let subject = window.hands.page.readings().into_iter().filter(|r| r.value == "Settings" && r.exact[1] < BAR);
        let left = subject.map(|r| r.exact[0]).fold(0.0, f32::max);
        assert!((left - edge - index as f32).abs() < 3.0, "{left} on {form:?}, not {}", edge + index as f32);
    }
}
