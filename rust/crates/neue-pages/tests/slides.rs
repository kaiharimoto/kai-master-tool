//! The deck's groups in numbers: opened from Groups' own menu, turned by hand, and turning by themselves only while that is
//! on, nobody points at them and somebody is there.

use neue_pages_common as common;

use common::window::Window;
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::slides::TURN_MS;

const FIRST: &str = "Share of the main deck";
const SECOND: &str = "Going first and second";

/// The slides open over the scene's groups, the pointer off them.
fn open(auto: bool) -> Window {
    let mut w = Window::bare(Form::Desk, (1920, 1080), 1.0);
    w.hands.app.update_settings(|s| s.slides_autoplay = auto);
    w.settled();
    w.click("deck:groups");
    w.click("groups:more");
    w.click("menu:groups:share");
    away(&mut w);
    // The gaps between the groups have opened.
    w.hands.wait(500);
    w
}

fn away(w: &mut Window) {
    w.point((960.0, 700.0));
}

fn wakes(w: &Window) -> Option<i64> {
    w.hands.shell.wakes(&w.hands.app, w.hands.clock)
}

#[test]
fn groups_own_menu_has_the_share_and_every_palette() {
    let mut w = Window::bare(Form::Desk, (1920, 1080), 1.0);
    w.settled();
    w.click("deck:groups");
    w.click("groups:more");
    let rows = w.menu();
    assert_eq!(rows[..3], ["Share of the deck | Each group's count and share", "Palette: Prism", "Prism"]);
    assert_eq!((rows.len(), w.chosen()), (9, vec!["Prism".to_string()]));
    let at = w.hands.page.press_at("groups:more").expect("More");
    let menu = w.hands.app.menu.as_ref().expect("the menu").at;
    assert_eq!(menu, (at[0], at[3]), "right under its word");
    w.click("menu:groups:ocean");
    assert_eq!(w.hands.app.settings().group_palette, "ocean", "kept");
    w.click("groups:more");
    assert_eq!(w.chosen(), ["Ocean"]);
}

#[test]
fn each_slide_says_every_group_in_figures() {
    let mut w = open(false);
    assert!(w.says(FIRST) && w.says("1 / 4") && w.says("Ungrouped is what no group claims."));
    let main = w.hands.app.builder.deck.main.len();
    let of = |w: &Window, id: &str| {
        let groups = &w.hands.app.builder.groups.groups;
        w.hands.app.builder.deck.main.iter().filter(|c| groups.group_of(**c) == Some(id)).count()
    };
    assert_eq!((main, of(&w, "g-openers")), (40, 16));
    assert!(w.says("16 \u{b7} 40%"), "{:?}", w.said());
    assert!(w.says("Ungrouped"));
    w.click("slides:next");
    assert!(w.says(SECOND) && w.says("2 / 4") && !w.says("Ungrouped"));
    // One of 16 in 40 at least: five cards, then six.
    assert!(w.says("94% \u{b7} 96%"), "{:?}", w.said());
    w.click("slides:next");
    assert!(w.says("Expected in a hand") && w.says("2.00"), "{:?}", w.said());
    w.click("slides:next");
    assert!(w.says("Two or more") && w.says("4 / 4") && w.says("68%"), "{:?}", w.said());
    w.click("slides:next");
    assert!(w.says(FIRST), "round the end");
    w.click("slides:previous");
    assert!(w.says("Two or more"), "and round the start");
}

#[test]
fn with_auto_off_nothing_asks_for_a_frame() {
    let mut w = open(false);
    w.hands.wait(20_000);
    assert_eq!(wakes(&w), None);
    w.hands.wait(TURN_MS * 3);
    assert!(w.says(FIRST));
    w.click("slides:auto");
    assert!(w.hands.app.settings().slides_autoplay, "kept");
}

#[test]
fn they_turn_by_themselves_and_stand_still_under_the_pointer() {
    let mut w = open(true);
    let due = wakes(&w).expect("a turn to come");
    assert!((due - w.hands.clock - TURN_MS).abs() <= 1_000, "{due} at {}", w.hands.clock);
    w.hands.wait(TURN_MS);
    assert!(w.says(SECOND));
    w.hands.wait(TURN_MS);
    assert!(w.says("3 / 4"));
    // The pointer comes to rest on them, and leaves after a while.
    w.point(w.at("slides:auto"));
    w.hands.wait(TURN_MS * 2);
    assert!(w.says("3 / 4"));
    away(&mut w);
    w.hands.wait(TURN_MS - 100);
    assert!(w.says("3 / 4"), "its whole time again");
    w.hands.wait(100);
    assert!(w.says("4 / 4"));
}

#[test]
fn with_nobody_there_they_hold_and_turn_once_somebody_is_back() {
    let mut w = open(true);
    w.hands.app.ambient.input(w.hands.clock);
    w.hands.app.ambient.rest();
    assert_eq!(wakes(&w).filter(|at| *at < w.hands.clock + 30_000 && w.hands.app.ambient.awake(*at)), None);
    w.hands.clock += TURN_MS * 5;
    w.hands.dispatch(Input::Tick);
    assert!(w.says(FIRST), "a tick for something else turns nothing");
    w.hands.app.ambient.input(w.hands.clock);
    w.hands.dispatch(Input::Tick);
    assert!(w.says(SECOND), "the turn that was owed");
}

#[test]
fn a_press_anywhere_else_or_escape_puts_them_away_and_does_nothing_more() {
    let mut w = open(false);
    let on = w.hands.app.builder.prefs.extra_visible;
    // Over the deck's own row: the press is spent on closing.
    let at = w.hands.page.press_at("deck:extra").expect("its word");
    w.click_at((at[0] + 4.0, at[1] + 4.0), neue_pages::desk::Button::Primary);
    assert!(!w.says(FIRST));
    assert_eq!(w.hands.app.builder.prefs.extra_visible, on);
    w.click("groups:more");
    w.click("menu:groups:share");
    w.key("escape");
    assert!(!w.says(FIRST) && w.hands.app.builder.groups_on);
}

#[test]
fn they_stay_inside_the_window_and_a_deck_with_no_groups_has_none() {
    let mut w = Window::bare(Form::Desk, (1280, 700), 1.0);
    w.settled();
    w.click("deck:groups");
    w.click("groups:more");
    w.click("menu:groups:share");
    let auto = w.hands.page.press_at("slides:auto").expect("in sight");
    assert!(auto[2] <= 1280.0 && auto[3] <= 700.0);
    let note = w.hands.page.readings().into_iter().find(|r| r.value.starts_with("Ungrouped is")).expect("its foot");
    assert!(note.exact[3] <= 700.0);
    w.key("escape");
    w.hands.app.builder.add_group_set(false);
    w.hands.lay_out();
    w.click("groups:more");
    w.click("menu:groups:share");
    assert!(!w.says(FIRST));
}
