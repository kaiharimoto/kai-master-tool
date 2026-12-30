//! The window's own ways, one at a time: what Back puts away, a press let go elsewhere, a note going at its time, the index
//! at the edge, what the palette finds and follows, the words of Update, a dialog taller than the window, and the help's own
//! lists beside the tables they are drawn from.

use neue_pages_common as common;

use std::cell::Cell;
use std::collections::BTreeSet;
use std::rc::Rc;

use common::hands::Hands;
use neue_core::input::desk_mouse::{self, MouseTarget};
use neue_core::input::desk_shortcuts::DeskAction;
use neue_kit::kit::{ActionStyle, Kit};
use neue_kit::layout::{Modifier, Node};
use neue_kit::press::Press;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};
use neue_pages::fingers::FingerPhase;
use neue_pages::shell::{After, App, Dialog, Menu, Note, PageId, Row, Stands};

fn desk() -> Hands {
    Hands::new(Form::Desk, common::WIDTH, common::HEIGHT, 1.0)
}

fn key(h: &mut Hands, name: &'static str, ctrl: bool) {
    h.dispatch(Input::Key(name, ctrl, false, false));
}

fn middle(r: [f32; 4]) -> (f32, f32) {
    (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]))
}

/// The same to a hundredth of a pixel.
fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.01
}

/// What the window says, in the order the page holds it.
fn words(h: &Hands) -> Vec<String> {
    h.page.readings().into_iter().map(|r| r.value).collect()
}

/// A dialog of `lines` lines, with a field that says `field`.
#[derive(Default)]
struct Toy {
    title: &'static str,
    field: Option<&'static str>,
    lines: usize,
    stands: Stands,
}

impl Dialog for Toy {
    fn title(&self, _: &App) -> String {
        self.title.to_string()
    }

    fn describes(&self, _: &App) -> Option<String> {
        Some("What it is for.".to_string())
    }

    fn stands(&self) -> Stands {
        self.stands
    }

    fn body(&self, kit: &Kit, _: &App, _: i32) -> Option<Node> {
        Some(kit.words(&vec!["A line."; self.lines].join("\n"), false, false))
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        vec![kit.action("Do it", ActionStyle::default()).outside(vec![Modifier::Press(Press::new("toy:do"))])]
    }

    fn field(&self) -> Option<&str> {
        self.field
    }
}

#[test]
fn back_puts_away_one_thing_at_a_time_from_the_top() {
    let mut h = Hands::new(Form::Phone { tall: true }, 1080, 2200, 2.625);
    h.shell.go(&mut h.app, PageId::Decks, None);
    h.app.open_dialog(Toy { title: "Under", field: Some("under"), lines: 1, ..Toy::default() });
    h.app.open_dialog(Toy { title: "Over", field: Some("over"), lines: 1, ..Toy::default() });
    let title = |h: &Hands| h.app.top_dialog().map(|dialog| dialog.title(&h.app));
    assert_eq!((title(&h).as_deref(), h.shell.field(&h.app)), (Some("Over"), Some("over")), "the newest has the keys");
    h.app.desk.viewing = h.app.builder.deck.main.first().copied();
    assert!(h.app.desk.viewing.is_some());
    assert!(h.shell.back(&mut h.app));
    assert_eq!(
        (h.app.desk.viewing, title(&h).as_deref()),
        (None, Some("Over")),
        "the card opened large first, and only it"
    );
    assert!(h.shell.back(&mut h.app));
    assert_eq!(title(&h).as_deref(), Some("Under"));
    assert!(h.shell.back(&mut h.app));
    assert_eq!((title(&h), h.shell.page()), (None, PageId::Decks));
    assert!(h.shell.back(&mut h.app));
    assert_eq!(h.shell.page(), PageId::Builder, "then the builder");
    assert!(!h.shell.back(&mut h.app), "then the system's");
}

#[test]
fn a_press_let_go_off_what_it_was_on_does_nothing() {
    let mut h = desk();
    h.app.update_settings(|s| s.rail_pinned = true);
    h.lay_out();
    let decks = middle(h.page.press_at("shell:go:decks").expect("the index's row"));
    let format = middle(h.page.press_at("shell:go:format").expect("another"));
    let page = h.middle("card:main:2");
    assert!(h.page.pressed(page.0, page.1).is_none(), "nothing to press there");
    for elsewhere in [format, page] {
        h.dispatch(Input::Pressed(decks.0, decks.1, Button::Primary, false));
        h.dispatch(Input::Released(elsewhere.0, elsewhere.1, Button::Primary));
        assert_eq!(h.shell.page(), PageId::Builder);
    }
    h.dispatch(Input::Pressed(decks.0, decks.1, Button::Primary, false));
    h.dispatch(Input::Released(decks.0, decks.1, Button::Primary));
    assert_eq!(h.shell.page(), PageId::Decks);
}

#[test]
fn a_note_goes_at_its_time_and_not_before() {
    let mut h = desk();
    h.app.notes.say(Note::new("One moment").lasting(1_000));
    h.dispatch(Input::Tick);
    h.clock += 999;
    h.dispatch(Input::Tick);
    assert!(h.app.notes.said().is_some(), "a millisecond too soon");
    h.clock += 1;
    h.dispatch(Input::Tick);
    assert!(h.app.notes.said().is_none(), "its time is up");
}

#[test]
fn the_index_comes_out_at_the_left_edge_at_once_and_goes_again() {
    let mut h = desk();
    h.app.update_settings(|s| s.rail_pinned = false);
    h.lay_out();
    let out = |h: &Hands| h.page.press_at("shell:go:decks").is_some();
    assert!(!out(&h));
    assert!(h.dispatch(Input::Moved(0.0, 400.0)).redraw, "the window is drawn again");
    assert!(out(&h));
    assert!(h.dispatch(Input::Moved(900.0, 400.0)).redraw);
    assert!(!out(&h));
    // Never under a card in the air.
    let from = h.middle("card:main:5");
    h.dispatch(Input::Moved(from.0, from.1));
    h.dispatch(Input::Pressed(from.0, from.1, Button::Primary, false));
    for x in [from.0 - 40.0, from.0 - 80.0, 0.0] {
        h.dispatch(Input::Moved(x, 400.0));
    }
    assert!(h.app.builder.carry.is_some() && !out(&h));
}

#[test]
fn the_palette_finds_a_row_by_any_word_it_also_answers_to_and_offers_what_is_not_played() {
    for (query, finds) in
        [("region", vec!["Play OCG"]), ("points", vec!["Play Genesys"]), ("format", vec!["Play OCG", "Play Genesys"])]
    {
        let mut h = desk();
        key(&mut h, "k", true);
        h.typed(query);
        let said = words(&h);
        for row in finds {
            assert!(said.iter().any(|w| w == row), "{query} does not find {row}: {said:?}");
        }
        assert!(!said.iter().any(|w| w == "Play TCG"), "TCG is what is played");
    }
}

/// B46: a card is added and everything else is run, whatever their groups are called.
#[test]
fn a_card_of_the_palette_is_added_and_a_command_is_run() {
    let says = |query: &str| {
        let mut h = desk();
        let card = h.app.builder.cards.cards()[0].name.clone();
        key(&mut h, "k", true);
        h.typed(if query.is_empty() { &card } else { query });
        let row = |(press, _): (&neue_kit::press::Press, [f32; 4])| {
            press.name.starts_with("shell:command:").then(|| press.caption.clone())
        };
        h.page.presses().into_iter().filter_map(row).flatten().collect::<Vec<_>>()
    };
    assert_eq!(says("").last().map(String::as_str), Some("Add"));
    let commands = says("Advanced search");
    assert!(!commands.is_empty() && commands.iter().all(|says| says == "Run"), "{commands:?}");
}

#[test]
fn the_palettes_list_follows_the_keys_three_rows_behind_at_the_list_s_top() {
    let mut h = desk();
    key(&mut h, "k", true);
    let tall = |h: &Hands, i: usize| {
        let r = h.page.press_at(&format!("shell:command:{i}")).expect("a row");
        r[3] - r[1]
    };
    let whole = tall(&h, 0);
    let mut followed = 0;
    for at in 1..60_usize {
        key(&mut h, "down", false);
        let (here, most) = h.page.scroll("scroll:palette").expect("the list scrolls");
        if here == most {
            break;
        }
        let first = at.saturating_sub(3);
        assert!(near(tall(&h, first), whole), "{at} down: row {first} is whole");
        if first > 0 {
            assert!(near(tall(&h, first - 1), 0.0), "{at} down: the row before it is out of sight");
            followed += 1;
        }
    }
    assert!(followed > 10, "only {followed} rows were followed");
}

#[test]
fn update_says_its_version_but_on_a_narrow_builder() {
    for (page, width, says) in [
        (PageId::Builder, 1499, "Update"),
        (PageId::Builder, 1500, "Update 9.9.9"),
        (PageId::Decks, 1499, "Update 9.9.9"),
    ] {
        let mut h = Hands::new(Form::Desk, width, 1000, 1.0);
        h.app.update = Some("9.9.9".to_string());
        h.shell.go(&mut h.app, page, None);
        h.lay_out();
        let said: Vec<String> = words(&h).into_iter().filter(|w| w.starts_with("Update")).collect();
        assert!(said.iter().any(|w| w == says), "{page:?} at {width}: {said:?}");
    }
}

#[test]
fn a_dialog_taller_than_the_window_keeps_its_buttons_on_the_screen() {
    for (form, width, height, density) in
        [(Form::Desk, 1280, 720, 1.0), (Form::Phone { tall: false }, 2200, 1080, 2.625)]
    {
        let mut h = Hands::new(form, width, height, density);
        h.app.open_dialog(Toy { title: "Long", field: None, lines: 200, ..Toy::default() });
        h.lay_out();
        let r = h.page.press_at("toy:do").expect("its button");
        assert!(r[1] > 0.0 && r[3] <= height as f32 && r[3] - r[1] >= 24.0 * density, "{form:?}: {r:?}");
    }
}

#[test]
fn the_help_says_what_it_is_and_every_way_of_the_mouse_under_its_own_heading() {
    let mut h = desk();
    key(&mut h, "f1", false);
    let said = words(&h);
    let start = |words: &str| said.iter().rposition(|w| w == words).unwrap_or_else(|| panic!("no {words}: {said:?}"));
    assert!(said.iter().any(|w| w.starts_with("Every shortcut in Neue Master Tool")), "what it is");
    for target in MouseTarget::ENTRIES {
        let rows: Vec<_> = desk_mouse::ALL.iter().filter(|b| b.target == *target).collect();
        let from = start(target.heading()) + 1;
        let theirs: BTreeSet<&str> = rows.iter().flat_map(|b| [b.description, b.gesture.label()]).collect();
        let ours: BTreeSet<&str> = said[from..].iter().take(rows.len() * 2).map(String::as_str).collect();
        assert_eq!(ours, theirs, "{}", target.heading());
    }
}

#[test]
fn a_menu_opened_near_the_window_s_foot_stands_on_it_whole() {
    let mut h = desk();
    let rows = || (0..5).map(|i| Row::new(format!("{i}"), format!("Row {i}"), |_: &mut App| ())).collect::<Vec<_>>();
    let (across, foot) = (300.0, common::HEIGHT as f32);
    let at = |h: &mut Hands, down: f32| {
        h.app.menu = Some(Menu::new("toy", (across, down), rows()));
        h.lay_out();
        let r = |i: usize| h.page.press_at(&format!("menu:toy:{i}")).expect("a row");
        (r(0), r(4))
    };
    let (first, last) = at(&mut h, 200.0);
    assert!((200.0..=216.0).contains(&first[1]), "where it was asked for: {first:?}");
    let tall = last[3] - first[1];
    let (first, last) = at(&mut h, foot - 30.0);
    assert!(near(last[3] - first[1], tall), "all of it");
    assert!(last[3] <= foot && last[3] > foot - 24.0, "on the foot: {last:?}");
}

#[test]
fn a_field_takes_no_control_character_even_among_letters() {
    let mut h = desk();
    key(&mut h, "k", true);
    h.typed("dec");
    h.dispatch(Input::Typed("k\u{8}"));
    h.dispatch(Input::Typed(""));
    assert_eq!(h.shell.field(&h.app), Some("dec"));
}

#[test]
fn a_drawer_says_what_it_is_for_as_a_dialog_does() {
    for stands in [Stands::Middle, Stands::Right] {
        let mut h = desk();
        h.app.open_dialog(Toy { title: "Toy", lines: 1, stands, ..Toy::default() });
        h.lay_out();
        assert!(words(&h).iter().any(|w| w == "What it is for."), "{stands:?}");
    }
}

#[test]
fn a_row_that_cannot_be_chosen_keeps_its_reason() {
    let mut h = desk();
    let row = |off| Row::new("one", "Row", |_: &mut App| ()).unless(off, "Not yet");
    for (off, why) in [(true, Some("Not yet")), (false, None)] {
        h.app.menu = Some(Menu::new("toy", (300.0, 200.0), vec![row(off)]));
        h.lay_out();
        let at = middle(h.page.press_at("menu:toy:one").expect("the row"));
        let (press, _) = h.page.pressed(at.0, at.1).expect("a press");
        assert_eq!((press.off, press.reason.as_deref()), (off, why));
    }
}

#[test]
fn a_finger_that_strays_off_a_control_chooses_nothing() {
    let mut h = Hands::new(Form::Tablet, 1920, 1200, 1.5);
    let at = middle(h.page.press_at("shell:go:decks").expect("the index stands for a finger"));
    h.finger(0, FingerPhase::Down, at);
    h.finger(0, FingerPhase::Moved, (at.0 + 60.0, at.1));
    h.finger(0, FingerPhase::Moved, at);
    h.finger(0, FingerPhase::Up, at);
    assert_eq!(h.shell.page(), PageId::Builder, "it moved, so it is no tap");
    h.finger(0, FingerPhase::Down, at);
    h.finger(0, FingerPhase::Up, at);
    assert_eq!(h.shell.page(), PageId::Decks);
}

#[test]
fn the_page_on_show_offers_its_own_commands_before_the_rest_and_another_page_s_say_where_they_are() {
    let at =
        |said: &[String], words: &str| said.iter().rposition(|w| w == words).unwrap_or_else(|| panic!("no {words}"));
    let theirs = "Begin a session, or carry on";
    for (page, first) in [(PageId::Shootout, true), (PageId::Builder, false)] {
        let mut h = desk();
        h.shell.go(&mut h.app, page, None);
        h.lay_out();
        key(&mut h, "k", true);
        let said = words(&h);
        assert_eq!(at(&said, theirs) < at(&said, "Switch to ink (dark)"), first, "on {page:?}");
        assert_eq!(said.iter().any(|w| w == "on Shootout"), !first, "on {page:?}");
    }
}

#[test]
fn the_groups_say_how_they_stand_when_that_is_what_was_asked() {
    let mut h = desk();
    let said = |h: &Hands| h.app.notes.said().map(|n| n.words().to_string());
    let mut told = Vec::new();
    for _ in 0..3 {
        h.dispatch(Input::Key("k", false, true, false));
        told.push(said(&h).unwrap_or_default());
    }
    told.sort_unstable();
    assert_eq!(told, ["Groups as is", "Groups fitted", "Groups separate"]);
}

/// Two controls, one of which cannot be pressed now, and what was pressed.
struct Two(Rc<Cell<usize>>);

impl Dialog for Two {
    fn title(&self, _: &App) -> String {
        "Two controls".to_string()
    }

    fn footer(&self, kit: &Kit, _: &App) -> Vec<Node> {
        let action = |words, press| kit.action(words, ActionStyle::default()).outside(vec![Modifier::Press(press)]);
        let off = Press::new("two:off").unless(true, Some("Choose a deck first"));
        vec![action("Compare", off), action("Do it", Press::new("two:do"))]
    }

    fn chose(&mut self, _: &mut App, name: &str) -> After {
        self.0.set(self.0.get() + usize::from(name == "two:do"));
        After::Stays
    }
}

/// A finger has no caption to read why a control cannot be pressed, so a tap on it says why (B365), and one that rested is
/// no tap.
#[test]
fn a_tap_on_what_cannot_be_pressed_says_why() {
    let mut h = Hands::new(Form::Tablet, 1920, 1200, 1.5);
    h.app.open_dialog(Two(Rc::default()));
    h.lay_out();
    let said = |h: &Hands| h.app.notes.said().map(|n| n.words().to_string());
    let at = middle(h.page.press_at("two:off").expect("its button"));
    h.finger(0, FingerPhase::Down, at);
    h.wait(1_000);
    h.finger(0, FingerPhase::Up, at);
    assert_eq!(said(&h), None, "a resting finger asks nothing");
    h.clock += 1_000;
    h.finger(0, FingerPhase::Down, at);
    h.finger(0, FingerPhase::Moved, (at.0, at.1 - 200.0));
    h.finger(0, FingerPhase::Up, (at.0, at.1 - 200.0));
    assert_eq!(said(&h), None, "nor does one that went elsewhere");
    h.clock += 1_000;
    h.tap(at);
    assert_eq!(said(&h).as_deref(), Some("Choose a deck first"));
    // A mouse on a tablet has no caption either, and its other button asks nothing.
    let mut h = Hands::new(Form::Tablet, 1920, 1200, 1.5);
    h.app.open_dialog(Two(Rc::default()));
    h.lay_out();
    let at = middle(h.page.press_at("two:off").expect("its button"));
    for (button, says) in [(Button::Secondary, None), (Button::Primary, Some("Choose a deck first"))] {
        h.dispatch(Input::Pressed(at.0, at.1, button, false));
        h.dispatch(Input::Released(at.0, at.1, button));
        assert_eq!(said(&h).as_deref(), says, "{button:?}");
    }
    // On a desk it reads it in the caption.
    let mut h = desk();
    h.app.open_dialog(Two(Rc::default()));
    h.lay_out();
    let at = middle(h.page.press_at("two:off").expect("its button"));
    h.dispatch(Input::Pressed(at.0, at.1, Button::Primary, false));
    h.dispatch(Input::Released(at.0, at.1, Button::Primary));
    assert_eq!(said(&h), None);
}

/// `restingFingerFiresNothing`: a thumb that lay on a control and lets go pressed nothing (B366).
#[test]
fn a_finger_that_rested_on_a_control_presses_nothing() {
    let mut h = Hands::new(Form::Tablet, 1920, 1200, 1.5);
    let pressed = Rc::new(Cell::new(0));
    h.app.open_dialog(Two(Rc::clone(&pressed)));
    h.lay_out();
    let at = middle(h.page.press_at("two:do").expect("its button"));
    for (ms, many) in [(3_000, 0), (300, 1), (3_000, 1)] {
        h.finger(0, FingerPhase::Down, at);
        h.wait(ms);
        h.finger(0, FingerPhase::Up, at);
        assert_eq!(pressed.get(), many, "after {ms} ms");
        h.clock += 1_000;
    }
}

/// A dialog with no action of its own has nothing on a phone that closes it, where Esc is not and a tall one leaves no veil: it has
/// *Done* there, and nowhere else, and one with actions has its own alone (LATER 49).
#[test]
fn a_dialog_with_no_action_has_done_on_a_phone() {
    const DONE: &str = "shell:done";
    let phone = || Hands::new(Form::Phone { tall: true }, 1080, 2400, 2.625);
    for toy in [false, true] {
        let mut h = phone();
        if toy {
            h.app.open_dialog(Toy { title: "Long", lines: 200, ..Toy::default() });
        } else {
            h.app.run(DeskAction::Help);
            h.dispatch(Input::Tick);
        }
        h.lay_out();
        assert!(h.app.dialog_open() && h.page.press_at(DONE).is_some() != toy, "its own actions: {toy}");
        if let Some(done) = h.page.press_at(DONE) {
            h.tap(middle(done));
            assert!(!h.app.dialog_open(), "it is closed");
        }
    }
    let mut h = desk();
    key(&mut h, "f1", false);
    assert!(h.app.dialog_open() && h.page.press_at(DONE).is_none(), "Esc and the veil are there");
}
