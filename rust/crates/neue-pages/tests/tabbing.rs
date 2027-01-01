//! Tab, Shift Tab, Enter and Space from control to control, and what a dialog and a field with the keys make of them.
#![allow(clippy::expect_used, clippy::panic)] // A test says what is missing by failing.

use neue_pages_common as common;

use common::ai;
use common::window::Window;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::stored::generated::NeuePreferences;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Modifier, Node};
use neue_kit::press::Press;
use neue_kit::reader::Does;
use neue_kit::text::Caret;
use neue_pages::builder::{self, Form, SEARCH};
use neue_pages::desk::Input;
use neue_pages::shell::{After, App, Confirm, Dialog};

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
    assert!(w.hands.shell.focus_mark(&w.hands.page).is_none());
    // Enter is the pool's own then, which adds a card: it brings the pool with its search, and adds none that nobody sees (B575).
    let (before, had) = (w.hands.app.settings().clone(), w.hands.total());
    w.key("enter");
    let shown = NeuePreferences { pool_visible: true, ..before };
    assert_eq!((w.hands.app.settings().clone(), w.hands.total()), (shown, had));
    assert!(w.hands.app.builder.search_focused);
}

/// Every control Tab comes to, once round: each is where a press on it would press it, or a thing in it.
fn round(w: &mut Window, what: &str) -> Vec<String> {
    let mut seen: Vec<String> = Vec::new();
    for _ in 0..400 {
        tab(w, false);
        let now = on(w).expect("a stop");
        if seen.contains(&now) {
            break;
        }
        let at = w.hands.page.press_at(&now).unwrap_or_else(|| panic!("{what}: {now} is not there"));
        let under = w.hands.page.pressed(f32::midpoint(at[0], at[2]), f32::midpoint(at[1], at[3]));
        let hit = under.is_some_and(|(press, r)| {
            press.name == now || !press.holds() && r[0] >= at[0] && r[1] >= at[1] && r[2] <= at[2] && r[3] <= at[3]
        });
        assert!(hit, "{what}: {now} lies under {:?}", under.map(|(press, _)| press.name.clone()));
        seen.push(now);
    }
    seen
}

#[test]
fn what_lies_over_the_whole_window_keeps_the_keys_from_what_is_under_it() {
    let sizes = [
        (Form::Desk, (1920, 1080), 1.0),
        (Form::Desk, (900, 640), 1.0),
        (Form::Tablet, (2560, 1600), 2.0),
        (Form::Phone { tall: true }, (1080, 2400), 2.625),
    ];
    for (form, size, density) in sizes {
        let mut w = Window::bare(form, size, density);
        w.hands.app.version = "0.4.0".into();
        neue_pages::start::offer(&mut w.hands.app, false);
        w.settled();
        let what = format!("the setup on {form:?}");
        let all = round(&mut w, &what);
        assert!(all.iter().all(|name| name.starts_with("start:")), "{what}: {all:?}");
        reach(&mut w, "start:next");
        w.key("enter");
        w.settled();
        assert!(w.has("start:play:0") && !w.has("start:theme:0"), "{what}: Enter goes on");
    }
}

#[test]
fn a_card_read_large_and_one_shown_full_screen_keep_the_keys_and_the_reader() {
    let forms = [
        (Form::Desk, (1366, 768), 1.0),
        (Form::Phone { tall: true }, (1080, 2400), 2.625),
        (Form::Phone { tall: false }, (2400, 1080), 2.625),
        (Form::Tablet, (2560, 1600), 2.0),
    ];
    for (form, size, density) in forms {
        for full in [false, true] {
            let mut w = Window::bare(form, size, density);
            let card = w.hands.app.builder.cards.cards()[0].clone();
            if full {
                neue_pages::showcase::open(&mut w.hands.app, &card);
            } else {
                w.hands.app.desk.viewing = Some(card.id);
            }
            w.settled();
            let page = |name: &str| ["action:", "deck:", "pool:", "shell:"].iter().any(|of| name.starts_with(of));
            let all = round(&mut w, &format!("{form:?}, full screen {full}"));
            assert!(!all.is_empty() && !all.iter().any(|name| page(name)), "{form:?} {full}: {all:?}");
            let told = w.hands.page.said();
            let under = told.all().into_iter().find(|said| matches!(&said.does, Does::Press(name) if page(name)));
            assert!(under.is_none(), "{form:?} {full}: told of {under:?}");
            w.key("escape");
            w.settled();
            tab(&mut w, false);
            assert!(on(&w).is_some_and(|name| page(&name)), "the page has them again");
        }
    }
}

/// What Tab was at before a field took the keys is pressed no more: Enter and the space are the field's (B1477).
#[test]
fn a_field_that_took_the_keys_has_enter_and_the_space() {
    let mut w = desk();
    reach(&mut w, builder::GROUPS);
    let (groups, had) = (w.hands.app.builder.groups_on, w.hands.total());
    w.key("slash");
    assert!(w.hands.app.builder.search_focused);
    assert_eq!(w.hands.shell.reads_on(&w.hands.app, &w.hands.page).as_deref(), Some(SEARCH), "and a reader is told");
    w.typed("made-up");
    w.key("space");
    w.key("enter");
    w.settled();
    assert_eq!(w.hands.app.builder.groups_on, groups, "the button it was at is not pressed");
    assert_eq!(w.hands.total(), had + 1, "Enter is the search's own");

    // Left by Tab and come back to, it takes them again.
    reach(&mut w, builder::GROUPS);
    assert!(!w.hands.app.builder.search_focused);
    w.key("slash");
    w.key("space");
    assert_eq!(w.hands.app.builder.groups_on, groups);

    let (mut w, _made) = ai::window((Form::Desk, (1920, 1080), 1.0));
    reach(&mut w, builder::GROUPS);
    let groups = w.hands.app.builder.groups_on;
    w.hands.dispatch(Input::Key("i", true, false, false));
    w.settled();
    for word in ["how", "many"] {
        w.typed(word);
        w.key("space");
        w.typed(" ");
    }
    assert_eq!(w.hands.app.builder.groups_on, groups, "a space in a message is a space");
    assert_eq!(ai::draft(&w), "how many ");
    // Its panel closed, they are back on the button, and marked there.
    w.hands.dispatch(Input::Chosen(DeskAction::AiPanel));
    w.settled();
    assert!(w.hands.page.caret_name().is_none());
    assert_eq!(w.hands.shell.focus_mark(&w.hands.page), w.hands.page.press_at(builder::GROUPS));
    w.key("space");
    assert_ne!(w.hands.app.builder.groups_on, groups);
}

/// A dialog's field has the caret as it opens, and Tab goes on from it to every one of its actions and round, whatever the field
/// goes on showing; Enter presses the one it is at.
#[test]
fn the_keys_go_on_from_a_dialogs_field_to_its_actions() {
    let mut w = desk();
    w.hands.dispatch(Input::Chosen(DeskAction::Palette));
    w.settled();
    w.typed("Rename this set of groups");
    w.key("enter");
    w.settled();
    assert!(w.hands.app.dialog_open());
    let field = w.hands.page.caret_name().expect("its field has the caret");
    let all = round(&mut w, "a dialog with a field");
    assert!(all.len() >= 3 && all.contains(&field), "{all:?}");
    let last = w.hands.page.presses().into_iter().filter(|(p, _)| all.contains(&p.name)).map(|(p, _)| p.name.clone());
    let cancel = last.into_iter().find(|name| name.ends_with("cancel")).unwrap_or_else(|| panic!("{all:?}"));
    reach(&mut w, &cancel);
    w.key("enter");
    assert!(!w.hands.app.dialog_open(), "Enter presses what the keys are at");
}

/// What Tab was at before something with a field opened over it has the keys and its mark again once that is closed: Enter
/// presses it, and is not the page's own, which would add a card.
#[test]
fn the_keys_are_back_on_the_button_once_a_field_over_it_has_closed() {
    let mut w = desk();
    for walked in [false, true] {
        reach(&mut w, builder::GROUPS);
        let (groups, had) = (w.hands.app.builder.groups_on, w.hands.total());
        w.hands.dispatch(Input::Chosen(DeskAction::Palette));
        w.settled();
        assert_eq!(w.hands.shell.focus_mark(&w.hands.page), None, "the palette's field has them");
        if walked {
            tab(&mut w, false);
        }
        w.key("escape");
        w.hands.lay_out();
        assert!(w.hands.shell.focus_mark(&w.hands.page).is_some(), "walked {walked}");
        w.key("enter");
        w.settled();
        assert_eq!((w.hands.app.builder.groups_on, w.hands.total()), (!groups, had), "walked {walked}");
    }

    // A field the keys are given as it closes has them all the same.
    reach(&mut w, builder::GROUPS);
    let groups = w.hands.app.builder.groups_on;
    w.hands.dispatch(Input::Chosen(DeskAction::Palette));
    w.settled();
    w.key("escape");
    w.hands.app.builder.search_focused = true;
    w.hands.lay_out();
    w.key("space");
    assert_eq!((w.hands.app.builder.groups_on, on(&w).as_deref()), (groups, Some(SEARCH)));
}

/// The same of a dialog over a dialog, each with a field that shows its caret.
#[test]
fn the_keys_are_back_in_the_dialog_under_one_that_has_closed() {
    let mut w = desk();
    w.hands.app.open_dialog(Asks("first"));
    w.settled();
    reach(&mut w, "first:more");
    w.key("enter");
    w.settled();
    assert_eq!(w.hands.page.caret_name().as_deref(), Some("second:field"));
    w.key("escape");
    w.hands.lay_out();
    assert_eq!(w.hands.shell.reads_on(&w.hands.app, &w.hands.page).as_deref(), Some("first:more"));
    assert!(w.hands.shell.focus_mark(&w.hands.page).is_some());
    w.key("enter");
    w.settled();
    assert_eq!(w.hands.page.caret_name().as_deref(), Some("second:field"), "Enter presses it again");
}

/// A dialog of one field, and of one action that opens another such.
struct Asks(&'static str);

impl Dialog for Asks {
    fn title(&self, _: &App) -> String {
        self.0.into()
    }

    fn body(&self, kit: &Kit, _: &App, _: i32) -> Option<Node> {
        let field = kit.field_typed("", Some("Name"), "", Some(Caret::at(0)), None);
        let press = Press::field(format!("{}:field", self.0));
        Some(field.outside(vec![Modifier::FillMaxWidth, Modifier::Press(press)]))
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        vec![kit.action("More", ActionStyle::default()).pressing(Press::new(format!("{}:more", self.0)))]
    }

    fn chose(&mut self, app: &mut App, name: &str) -> After {
        if name == "first:more" {
            app.open_dialog(Asks("second"));
        }
        After::Stays
    }

    fn key(&mut self, _: &mut App, key: &str) -> bool {
        key == "enter"
    }

    fn field(&self) -> Option<&str> {
        Some("")
    }
}

/// Ai's box took the keys beside what they were on, and a dialog opened over both: as it closes they are the box's again, and
/// once its panel is closed too, back on what Tab was at.
#[test]
fn what_opened_over_a_field_gives_the_keys_back_to_the_field_first() {
    for (field, walked) in [(false, true), (false, false), (true, false), (true, true)] {
        let (mut w, _made) = ai::window((Form::Desk, (1920, 1080), 1.0));
        reach(&mut w, builder::GROUPS);
        let groups = w.hands.app.builder.groups_on;
        w.hands.dispatch(Input::Key("i", true, false, false));
        w.settled();
        w.typed("how");
        if field {
            w.hands.app.open_dialog(Asks("first"));
        } else {
            w.hands.app.open_dialog(Confirm {
                title: "Made up?".into(),
                words: "Only this.".into(),
                does: "Go on".into(),
                width: 384.0,
                deed: std::rc::Rc::new(|_| {}),
            });
        }
        w.settled();
        if walked {
            tab(&mut w, false);
        }
        w.key("escape");
        w.settled();
        let what = format!("a field {field}, walked {walked}");
        assert!(!w.hands.app.dialog_open(), "{what}");
        let reads = w.hands.shell.reads_on(&w.hands.app, &w.hands.page);
        assert_eq!(reads, w.hands.page.caret_name(), "{what}");
        w.key("space");
        assert_eq!(w.hands.app.builder.groups_on, groups, "{what}: a space in a message is a space");
        w.hands.dispatch(Input::Chosen(DeskAction::AiPanel));
        w.settled();
        assert_eq!(w.hands.shell.focus_mark(&w.hands.page), w.hands.page.press_at(builder::GROUPS), "{what}");
    }
}

/// A dialog longer than its room goes by the keys as by the wheel (B1506): the help, which has nothing to press and so nothing to
/// come to by Tab. Kotlin's goes by the wheel alone.
#[test]
fn a_long_dialog_is_scrolled_by_the_keys() {
    let mut w = desk();
    w.hands.dispatch(Input::Chosen(DeskAction::Help));
    w.settled();
    let at = |w: &Window| w.hands.app.scrolled("scroll:dialog:help");
    let most = w.hands.page.scroll("scroll:dialog:help").expect("it scrolls").1;
    assert!(most > 1_000);
    w.key("down");
    let line = at(&w);
    assert!(line > 0);
    w.key("up");
    assert_eq!(at(&w), 0);
    w.key("pagedown");
    let page = at(&w);
    assert!(page > 5 * line && page < 520, "a line is kept in sight: {page}");
    w.key("end");
    assert_eq!(at(&w), most);
    w.key("pageup");
    assert_eq!(at(&w), most - page);
    w.key("home");
    assert_eq!(at(&w), 0);
    // A field in a dialog has them for itself, and a page under none is as it was.
    w.key("escape");
    assert!(!w.hands.app.dialog_open());
    w.key("end");
    assert!(w.hands.app.scrolls.keys().all(|name| !name.starts_with("scroll:dialog")) || at(&w) == 0);
}
