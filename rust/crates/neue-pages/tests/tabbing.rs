//! Tab, Shift Tab, Enter and Space from control to control, and what a dialog and a field with the keys make of them.
#![allow(clippy::expect_used, clippy::panic)] // A test says what is missing by failing.

mod common;

use common::window::Window;
use neue_pages::builder::{self, Form, SEARCH};
use neue_pages::desk::Input;
use neue_pages::shell::Confirm;

fn desk() -> Window {
    Window::bare(Form::Desk, (1920, 1080), 1.0)
}

fn on(w: &Window) -> Option<String> {
    w.hands.shell.focused().map(str::to_string)
}

fn tab(w: &mut Window, back: bool) {
    w.hands.dispatch(Input::Key("tab", false, back, false));
    w.hands.lay_out();
}

/// Tabs until the keys are on `name`.
fn reach(w: &mut Window, name: &str) {
    for _ in 0..300 {
        if on(w).as_deref() == Some(name) {
            return;
        }
        tab(w, false);
    }
    panic!("no way to {name}");
}

#[test]
fn what_cannot_be_pressed_is_no_stop() {
    let mut w = desk();
    let off: Vec<String> =
        w.hands.page.presses().into_iter().filter(|(p, _)| p.off).map(|(p, _)| p.name.clone()).collect();
    assert!(!off.is_empty(), "Redo has nothing to put back");
    let mut seen = Vec::new();
    for _ in 0..300 {
        tab(&mut w, false);
        let now = on(&w).expect("a stop");
        if seen.first() == Some(&now) {
            break;
        }
        seen.push(now);
    }
    assert!(seen.len() > 20 && seen.iter().all(|name| !off.contains(name) && !name.is_empty()), "{seen:?}");
}

#[test]
fn a_dialog_keeps_the_keys_and_the_page_under_it_its_field() {
    let mut w = desk();
    w.click(SEARCH);
    w.settled();
    assert!(w.hands.app.builder.search_focused);
    w.hands.app.open_dialog(Confirm {
        title: "Made up?".into(),
        words: "Only this.".into(),
        does: "Go on".into(),
        width: 384.0,
        deed: std::rc::Rc::new(|_| {}),
    });
    w.settled();
    let own: Vec<String> = (0..6)
        .map(|_| {
            tab(&mut w, false);
            on(&w).expect("a stop")
        })
        .collect();
    let page = [builder::GROUPS, builder::FOIL, SEARCH, "shell:palette"];
    assert!(own.iter().all(|name| !page.contains(&name.as_str()) && !name.is_empty()), "{own:?}");
    assert_eq!((own[0] == own[2], own[0] == own[1]), (true, false), "round its two actions: {own:?}");
    assert!(w.hands.app.builder.search_focused, "what is typed after it goes on where it was");
}

#[test]
fn a_field_is_let_go_of_as_the_keys_leave_it_and_enter_on_it_is_its_own() {
    let mut w = desk();
    reach(&mut w, SEARCH);
    assert!(w.hands.app.builder.search_focused);
    assert!(w.hands.shell.focus_mark(&w.hands.page).is_none(), "its mark is its caret");
    w.key("enter");
    assert!(w.hands.app.builder.search_focused || on(&w).as_deref() == Some(SEARCH));
    tab(&mut w, false);
    assert!(!w.hands.app.builder.search_focused);
    assert!(w.hands.shell.focus_mark(&w.hands.page).is_some());
}

#[test]
fn enter_presses_once_however_long_it_is_held_and_not_what_has_gone() {
    let mut w = desk();
    reach(&mut w, builder::GROUPS);
    w.key("space");
    assert!(w.hands.app.builder.groups_on, "Space presses as Enter does");
    w.hands.dispatch(Input::Again("space", false, false, false));
    assert!(w.hands.app.builder.groups_on, "a key held down presses once");
    // Put away by its own word, the pool has nothing left for Enter to press.
    reach(&mut w, builder::HIDE);
    w.key("enter");
    w.settled();
    assert!(!w.hands.app.builder.prefs.pool_visible);
    let before = w.hands.app.settings().clone();
    w.key("enter");
    assert_eq!(*w.hands.app.settings(), before);
    assert!(w.hands.shell.focus_mark(&w.hands.page).is_none());
}
