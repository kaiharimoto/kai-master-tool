//! Many people double-click everything. The second click of two falls where the first did, and where that took away what it was on, or put something
//! over it, it falls on something nobody meant: a card of the plan under a dialog's *Close* (B1816). Each thing of every page, and of what every action
//! opens over it, is clicked twice here and tapped twice, and the second does nothing but where it is on the same thing still.

use std::collections::HashMap;

use neue_pages_common as common;

use common::window::Window;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::model::deck::DeckSection;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};
use neue_pages::fingers::FingerPhase;
use neue_pages::shell::PageId;

const PAGES: [PageId; 9] = [
    PageId::Builder,
    PageId::Decks,
    PageId::Siding,
    PageId::Format,
    PageId::Prep,
    PageId::Present,
    PageId::Duel,
    PageId::Shootout,
    PageId::Settings,
];

/// How long after a click the second of two is, in milliseconds.
const BETWEEN: i64 = 110;

fn what_lies(w: &Window, at: (f32, f32)) -> Option<String> {
    w.hands.page.pressed(at.0, at.1).map(|(press, _)| press.name.clone())
}

/// A point at which `name` is what a press is on: its middle, or wherever nothing stands over it.
fn where_it_lies(w: &Window, name: &str) -> Option<(f32, f32)> {
    let r = w.hands.page.press_at(name)?;
    let along = |from: f32, to: f32, part: f32| from + (to - from) * part;
    let parts = [0.5, 0.02, 0.25, 0.75, 0.98];
    let points = parts.iter().flat_map(|y| parts.iter().map(|x| (along(r[0], r[2], *x), along(r[1], r[3], *y))));
    points.into_iter().find(|at| what_lies(w, *at).as_deref() == Some(name))
}

/// One click or tap, ending the moment it is let go of.
fn pressed(w: &mut Window, at: (f32, f32), touch: bool) {
    if touch {
        w.hands.tap(at);
    } else {
        w.hands.dispatch(Input::Moved(at.0, at.1));
        w.hands.dispatch(Input::Pressed(at.0, at.1, Button::Primary, false));
        w.hands.clock += 40;
        w.hands.dispatch(Input::Released(at.0, at.1, Button::Primary));
    }
}

/// All that a press may change but what is under the pointer: what is said, the deck and what is open.
fn state(w: &Window) -> String {
    let app = &w.hands.app;
    let open = (app.dialog_open(), app.menu.is_some(), app.palette.is_some());
    format!("{:?} {:?} {open:?} {:?} {:?}", w.hands.shell.on(), w.said(), app.builder.deck, app.builder.selection)
}

/// What a hand may press of the window, by name.
fn to_press(w: &Window) -> Vec<String> {
    let shown = |r: &[f32; 4]| r[2] - r[0] > 2.0 && r[3] - r[1] > 2.0;
    let all = w.hands.page.presses().into_iter().filter(|(_, r)| shown(r)).map(|(press, _)| press);
    let all = all.filter(|press| !(press.holds() || press.hands || press.handed || press.off || press.text));
    all.map(|press| press.name.clone()).collect()
}

/// The `i`th thing to press of the window `w`, pressed twice; none where it was there still for the second. Its name, and whether anything went on
/// then.
fn of_two(mut w: Window, i: usize, touch: bool) -> Option<(String, bool)> {
    // By its place: what has a number for a name has another in the next window.
    let name = to_press(&w).into_iter().nth(i)?;
    let at = where_it_lies(&w, &name)?;
    pressed(&mut w, at, touch);
    w.hands.clock += BETWEEN;
    w.hands.dispatch(Input::Tick);
    if what_lies(&w, at).as_ref() == Some(&name) {
        return None;
    }
    // What comes out or goes as the pointer moves there is not the click's.
    if !touch {
        w.hands.dispatch(Input::Moved(at.0, at.1));
    }
    let before = state(&w);
    pressed(&mut w, at, touch);
    Some((name, state(&w) != before))
}

/// Each thing to press of the window `makes`, pressed twice. How many of them had gone by the second, and what went on then.
fn twice(makes: &dyn Fn() -> Window, touch: bool) -> (usize, Vec<String>) {
    let (mut gone, mut wrong) = (0, Vec::new());
    // Of a list of many, a few: they are alike.
    let mut seen = HashMap::<String, usize>::new();
    for (i, name) in to_press(&makes()).into_iter().enumerate() {
        let of = seen.entry(name.trim_end_matches(|c: char| c != ':').to_string()).or_default();
        *of += 1;
        if *of > 2 && !name.starts_with("shell:") {
            continue;
        }
        let Some((name, mut fell)) = of_two(makes(), i, touch) else { continue };
        gone += 1;
        // What the first began on a thread may end between the two: a second that does something does it each time.
        for _ in 0..3 {
            fell = fell && of_two(makes(), i, touch).is_some_and(|(_, fell)| fell);
        }
        if fell {
            wrong.push(name);
        }
    }
    (gone, wrong)
}

fn every_surface(form: Form, size: (i32, i32), density: f32) {
    let touch = form != Form::Desk;
    let (mut gone, mut wrong) = (0, Vec::new());
    for page in PAGES {
        let bare = move || Window::over(form, size, density, page);
        let (went, fell) = twice(&bare, touch);
        gone += went;
        wrong.extend(fell.into_iter().map(|name| format!("{page:?}: {name}")));
    }
    // What stands over a page, each over the one whose cards a press that fell through would move.
    for action in DeskAction::ENTRIES {
        let opened = move || {
            let mut w = Window::over(form, size, density, PageId::Siding);
            w.hands.app.run(*action);
            w.hands.dispatch(Input::Tick);
            w.settled();
            w
        };
        let w = opened();
        if !(w.hands.app.dialog_open() || w.hands.app.menu.is_some() || w.hands.app.palette.is_some()) {
            continue;
        }
        let (went, fell) = twice(&opened, touch);
        assert!(went > 0, "{}: nothing of it goes away", action.name());
        gone += went;
        wrong.extend(fell.into_iter().map(|name| format!("{}: {name}", action.name())));
    }
    assert!(gone > 60, "{gone}");
    assert!(wrong.is_empty(), "the second click of two did something else: {wrong:#?}");
}

#[test]
fn the_second_click_of_two_falls_on_nothing_else() {
    every_surface(Form::Desk, (1440, 900), 1.0);
}

#[test]
fn nor_does_the_second_tap() {
    every_surface(Form::Phone { tall: true }, (1080, 2400), 2.625);
}

/// What stayed hears each of them, and a press elsewhere or a moment later is a press.
#[test]
fn a_press_that_was_meant_is_heard() {
    let mut w = Window::desk(PageId::Siding);
    w.hands.app.run(DeskAction::Help);
    w.hands.dispatch(Input::Tick);
    w.settled();
    let close = where_it_lies(&w, "shell:veil").expect("the page beside it");
    pressed(&mut w, close, false);
    assert!(!w.hands.app.dialog_open());
    let full = w.at("shell:full");
    w.hands.clock += BETWEEN;
    pressed(&mut w, full, false);
    assert!(w.hands.app.immersive(), "a press elsewhere, however soon");
    // The palette's own way out, and then what lay under it, a moment later.
    let mut w = Window::desk(PageId::Builder);
    let card = w.hands.middle("card:main:0");
    w.hands.app.run(DeskAction::Palette);
    w.hands.dispatch(Input::Tick);
    w.settled();
    assert_eq!(what_lies(&w, card).as_deref(), Some("shell:veil"), "the palette is over it");
    pressed(&mut w, card, false);
    assert!(w.hands.app.palette.is_none());
    w.hands.clock += 400;
    pressed(&mut w, card, false);
    assert!(w.hands.app.builder.selection.is_some());
}

/// What a press changes the words of, and not what it is, hears the next: two edits taken back by two clicks, and one out of sight and in again.
#[test]
fn what_stays_hears_every_press_however_it_is_called() {
    let mut w = Window::desk(PageId::Builder);
    let main = |w: &Window| w.hands.app.builder.deck.main.len();
    let had = main(&w);
    for _ in 0..3 {
        let id = w.hands.app.builder.deck.main[0];
        let card = w.hands.app.builder.cards.by_id(id).expect("a card").clone();
        assert!(w.hands.app.builder.remove_at(&card, DeckSection::Main, 0));
    }
    w.settled();
    let undo = w.at("action:undo");
    for left in [2, 1, 0] {
        pressed(&mut w, undo, false);
        w.hands.clock += BETWEEN;
        assert_eq!(main(&w), had - left);
    }
}

/// A right-click takes a card out and the next slides under the pointer: that is how a deck is thinned, at any speed.
#[test]
fn a_right_click_for_each_card_takes_each_out() {
    let mut w = Window::desk(PageId::Builder);
    let had = w.hands.app.builder.deck.main.len();
    let at = w.hands.middle("card:main:0");
    for gone in 1..=4 {
        w.hands.dispatch(Input::Moved(at.0, at.1));
        w.hands.dispatch(Input::Pressed(at.0, at.1, Button::Secondary, false));
        w.hands.clock += 40;
        w.hands.dispatch(Input::Released(at.0, at.1, Button::Secondary));
        w.hands.clock += 40;
        assert_eq!(w.hands.app.builder.deck.main.len(), had - gone);
    }
}

/// The second press is spent whole: held and carried off it is no drag and opens no menu.
#[test]
fn a_press_that_was_spent_begins_nothing() {
    for touch in [false, true] {
        let form = if touch { Form::Phone { tall: true } } else { Form::Desk };
        let mut w = Window::over(form, (1080, 2400), 2.0, PageId::Siding);
        w.hands.app.run(DeskAction::Help);
        w.hands.dispatch(Input::Tick);
        w.settled();
        let close = where_it_lies(&w, "shell:veil").or_else(|| where_it_lies(&w, "shell:done")).expect("the way out");
        pressed(&mut w, close, touch);
        assert!(!w.hands.app.dialog_open());
        w.hands.clock += BETWEEN;
        let before = state(&w);
        let (x, y) = close;
        if touch {
            w.hands.finger(0, FingerPhase::Down, close);
            w.hands.wait(900);
            w.hands.finger(0, FingerPhase::Moved, (x - 300.0, y - 300.0));
            w.hands.finger(0, FingerPhase::Up, (x - 300.0, y - 300.0));
        } else {
            w.hands.dispatch(Input::Pressed(x, y, Button::Primary, false));
            w.hands.wait(900);
            w.hands.dispatch(Input::Moved(x - 300.0, y - 300.0));
            w.hands.dispatch(Input::Released(x - 300.0, y - 300.0, Button::Primary));
        }
        assert_eq!(state(&w), before, "{touch}");
    }
}
