//! The caret and what is chosen in a field, by the hands and by the keys, on a page, in a dialog and in the palette (B309).

use neue_pages_common as common;

use common::hands::by_words;
use common::window::Window;
use neue_core::world::world::YOU;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};
use neue_pages::menus::Ask;
use neue_pages::shell::{PageId, pasting};
use neue_pages::world::Worlds;

const NAME: &str = "format:name";

/// Format, with a web and its name given the keys.
fn format() -> Window {
    let mut window = Window::desk(PageId::Format);
    window.click(NAME);
    while !said(&window).is_empty() {
        window.key("backspace");
    }
    window.typed("Marsh choir twice");
    window
}

fn said(window: &Window) -> String {
    window.hands.shell.field(&window.hands.app).expect("a field").to_string()
}

fn chord(window: &mut Window, key: &'static str, ctrl: bool, shift: bool) {
    window.hands.dispatch(Input::Key(key, ctrl, shift, false));
}

fn copied(window: &mut Window) -> Option<String> {
    window.asked().into_iter().find_map(|ask| if let Ask::Copy { text, .. } = ask { Some(text) } else { None })
}

/// The point of the field where the caret is before its byte `at`.
fn place(window: &Window, name: &str, at: usize) -> (f32, f32) {
    let [left, top, right, foot] = window.hands.page.press_at(name).expect("the field");
    let y = f32::midpoint(top, foot);
    let mut x = left;
    while x < right && window.hands.page.caret_at(name, x, y).is_some_and(|byte| byte < at) {
        x += 1.0;
    }
    (x, y)
}

fn press(window: &mut Window, at: (f32, f32), shift: bool) {
    window.point(at);
    window.hands.dispatch(Input::Pressed(at.0, at.1, Button::Primary, shift));
}

fn release(window: &mut Window, at: (f32, f32)) {
    window.hands.dispatch(Input::Released(at.0, at.1, Button::Primary));
}

#[test]
fn a_press_puts_the_caret_where_it_is_and_a_drag_chooses() {
    let mut window = format();
    let (sixth, twelfth) = (place(&window, NAME, 6), place(&window, NAME, 11));
    press(&mut window, sixth, false);
    release(&mut window, sixth);
    window.typed("old ");
    assert_eq!(said(&window), "Marsh old choir twice");
    for _ in 0..4 {
        window.key("backspace");
    }
    window.hands.clock += 1_000;
    press(&mut window, sixth, false);
    window.point(twelfth);
    release(&mut window, twelfth);
    // Let go of, the pointer goes on and chooses nothing more.
    window.point(sixth);
    chord(&mut window, "c", true, false);
    assert_eq!(copied(&mut window).as_deref(), Some("choir"));
    window.typed("lantern");
    assert_eq!(said(&window), "Marsh lantern twice");
    assert_eq!(window.web().name, "Marsh lantern twice", "and the page kept it");
}

#[test]
fn a_double_click_chooses_a_word_a_third_all_of_it_and_shift_as_far_as_the_press() {
    let mut window = format();
    let at = place(&window, NAME, 8);
    for (times, chosen) in [(2, "choir"), (3, "Marsh choir twice")] {
        window.hands.clock += 1_000;
        for _ in 0..times {
            press(&mut window, at, false);
            release(&mut window, at);
            window.hands.clock += 80;
        }
        chord(&mut window, "c", true, false);
        assert_eq!(copied(&mut window).as_deref(), Some(chosen));
    }
    window.hands.clock += 1_000;
    let (start, end) = (place(&window, NAME, 0), place(&window, NAME, 5));
    press(&mut window, start, false);
    release(&mut window, start);
    press(&mut window, end, true);
    release(&mut window, end);
    chord(&mut window, "x", true, false);
    assert_eq!((copied(&mut window).as_deref(), said(&window).as_str()), (Some("Marsh"), " choir twice"));
    assert_eq!(window.web().name, said(&window));
}

#[test]
fn a_double_click_s_word_stays_as_the_hand_moves_and_two_slow_clicks_are_two() {
    let mut window = format();
    let (at, start) = (place(&window, NAME, 8), place(&window, NAME, 0));
    window.hands.clock += 1_000;
    press(&mut window, at, false);
    release(&mut window, at);
    window.hands.clock += 80;
    press(&mut window, at, false);
    window.point(start);
    release(&mut window, start);
    chord(&mut window, "c", true, false);
    assert_eq!(copied(&mut window).as_deref(), Some("choir"));
    for _ in 0..2 {
        window.hands.clock += 1_000;
        press(&mut window, at, false);
        release(&mut window, at);
    }
    chord(&mut window, "c", true, false);
    assert_eq!(copied(&mut window), None);
}

#[test]
fn the_keys_choose_and_take_out_whole_words() {
    // A Mac's words are Option's.
    let word = |window: &mut Window, key, shift| {
        let mac = cfg!(target_os = "macos");
        window.hands.dispatch(Input::Key(key, !mac, shift, mac));
    };
    let mut window = format();
    word(&mut window, "backspace", false);
    assert_eq!(said(&window), "Marsh choir ");
    word(&mut window, "left", false);
    word(&mut window, "left", true);
    chord(&mut window, "c", true, false);
    assert_eq!(copied(&mut window).as_deref(), Some("Marsh "));
    // Nothing chosen, nothing copied, and what is on the clipboard stays.
    window.key("right");
    chord(&mut window, "c", true, false);
    assert_eq!(copied(&mut window), None);
    chord(&mut window, "a", true, false);
    window.key("delete");
    assert_eq!(said(&window), "");
    chord(&mut window, "v", true, false);
    assert!(window.asked().contains(&Ask::PasteWords));
    // The deck on the builder heard none of it.
    assert!(window.hands.app.builder.selection.is_none());
}

#[test]
fn the_palette_and_a_dialog_are_written_in_the_same_way() {
    let mut window = Window::desk(PageId::Builder);
    chord(&mut window, "k", true, false);
    assert!(window.hands.app.palette.is_some());
    window.typed("format");
    chord(&mut window, "a", true, false);
    window.typed("settings");
    assert_eq!(said(&window), "settings");
    chord(&mut window, "a", true, false);
    chord(&mut window, "x", true, false);
    assert_eq!((copied(&mut window).as_deref(), said(&window).as_str()), (Some("settings"), ""));
}

#[test]
fn a_note_s_lines_are_gone_up_and_down_and_what_is_pasted_keeps_them() {
    let mut window = Window::desk(PageId::Format);
    window.click("format:notes");
    chord(&mut window, "a", true, false);
    window.key("delete");
    for part in pasting("first line\r\nsecond line\nthird", true) {
        window.hands.dispatch(part.input());
    }
    assert_eq!(said(&window), "first line\nsecond line\nthird");
    window.key("up");
    window.typed("|");
    assert_eq!(said(&window), "first line\nseco|nd line\nthird");
    window.key("up");
    window.key("up");
    window.typed("^");
    assert_eq!(said(&window), "^first line\nseco|nd line\nthird", "past the first line is its start");
    chord(&mut window, "down", false, true);
    chord(&mut window, "down", false, true);
    chord(&mut window, "down", false, true);
    window.key("delete");
    assert_eq!(said(&window), "^", "and past the last its end");
}

#[test]
fn a_line_longer_than_its_field_shows_where_its_caret_is() {
    let mut window = Window::over(Form::Desk, (1280, 800), 1.0, PageId::Builder);
    window.go(PageId::Prep);
    window.click("prep:new");
    window.click("prep:in:players");
    window.typed("12");
    window.click("prep:in:check-in");
    window.typed(&"Saturday from nine o\u{2019}clock ".repeat(20));
    let inside = |window: &Window| {
        let [left, _, right, _] = window.hands.page.press_at("prep:in:check-in").expect("the field");
        let [x, ..] = window.hands.page.caret_place().expect("a caret");
        assert!(x >= left - 1.0 && x <= right, "{x} in {left} to {right}");
        x
    };
    assert!(inside(&window) > 400.0);
    window.key("home");
    inside(&window);
    // A press is on the letter that is drawn there.
    window.key("end");
    let at = window.at("prep:in:check-in");
    press(&mut window, at, false);
    release(&mut window, at);
    assert!((inside(&window) - at.0).abs() < 12.0 || inside(&window) >= at.0);
}

#[test]
fn ctrl_z_goes_back_in_the_field_and_the_deck_never_hears_of_it() {
    let mut window = format();
    let deck = window.hands.app.builder.deck.clone();
    // Typed a letter at a time, a step is a word and the space after it.
    window.typed(" over");
    chord(&mut window, "z", true, false);
    assert_eq!((said(&window).as_str(), window.web().name.as_str()), ("Marsh choir twice ", "Marsh choir twice "));
    for left in ["Marsh choir ", "Marsh ", ""] {
        window.hands.dispatch(Input::Again("z", true, false, false));
        assert_eq!(said(&window), left, "held down it goes on");
    }
    chord(&mut window, "z", true, true);
    for _ in 0..3 {
        if cfg!(target_os = "macos") {
            chord(&mut window, "z", true, true);
        } else {
            chord(&mut window, "y", true, false);
        }
    }
    assert_eq!(
        (said(&window).as_str(), window.web().name.as_str()),
        ("Marsh choir twice over", "Marsh choir twice over")
    );

    window.click("format:notes");
    window.typed("ab");
    window.key("enter");
    window.typed("cd");
    let note = said(&window);
    for _ in 0..3 {
        chord(&mut window, "z", true, false);
    }
    assert_eq!((note, window.web().notes), (format!("{}ab\ncd", said(&window)), said(&window)));

    // The palette's rows are for what its field says again.
    chord(&mut window, "k", true, false);
    let rows = |window: &Window| window.hands.page.press_at("shell:command:3").is_some();
    assert!(rows(&window));
    window.typed("zzz");
    assert!(!rows(&window));
    chord(&mut window, "z", true, false);
    assert!(rows(&window) && said(&window).is_empty());
    assert_eq!(window.hands.app.builder.deck, deck);
}

#[test]
fn a_finger_s_tap_puts_the_caret_where_it_is_and_two_choose_a_word() {
    let mut window = Window::over(Form::Tablet, (2560, 1600), 2.0, PageId::Format);
    window.click(NAME);
    chord(&mut window, "a", true, false);
    window.typed("Marsh choir twice");
    let at = place(&window, NAME, 6);
    window.hands.clock += 1_000;
    window.hands.tap(at);
    window.typed("old ");
    assert_eq!(said(&window), "Marsh old choir twice");
    let at = place(&window, NAME, 7);
    window.hands.clock += 1_000;
    window.hands.tap(at);
    window.hands.tap(at);
    window.typed("new");
    assert_eq!(said(&window), "Marsh new choir twice");
    // A finger is not held after it: a pointer that moves chooses nothing.
    window.point(place(&window, NAME, 0));
    window.typed("er");
    assert_eq!(said(&window), "Marsh newer choir twice");
}

#[test]
fn a_question_s_fields_are_chosen_in() {
    let mut window = Window::desk(PageId::Builder);
    window.hands.app.builder.groups_on = true;
    window.settled();
    window.click("question-new");
    for name in ["goal:name", "goal:condition"] {
        window.click(name);
        window.hands.chooses(name);
    }
}

/// `B699`: the pool's search is a field like any other, the most used of them.
#[test]
fn the_pool_s_search_is_written_in_wherever_its_caret_is() {
    const POOL: &str = "field:search";
    let mut window = Window::desk(PageId::Builder);
    let deck = window.hands.app.builder.deck.clone();
    let query = |w: &Window| w.hands.app.builder.query.clone();
    assert!(window.hands.page.caret_place().is_none(), "no caret stands in it before it has the keys");
    window.click(POOL);
    window.hands.chooses("the pool's search");
    chord(&mut window, "a", true, false);
    window.typed("lantern boat");
    assert_eq!(query(&window), "lantern boat");
    // By the keys: along it, by words, and a letter put where the caret is.
    window.key("home");
    window.typed("a");
    window.hands.dispatch(by_words("right", false));
    window.typed("s");
    assert_eq!(query(&window), "alanterns boat");
    window.hands.dispatch(by_words("backspace", false));
    assert_eq!(query(&window), " boat");
    chord(&mut window, "z", true, false);
    assert_eq!((query(&window).as_str(), &window.hands.app.builder.deck), ("alanterns boat", &deck));
    window.key("home");
    window.key("delete");
    window.key("right");
    chord(&mut window, "right", false, true);
    chord(&mut window, "c", true, false);
    assert_eq!((query(&window).as_str(), copied(&mut window).as_deref()), ("lanterns boat", Some("a")));
    // By the pointer: a press, a drag, a double-click.
    let (first, last) = (place(&window, POOL, 0), place(&window, POOL, 8));
    press(&mut window, first, false);
    window.hands.dispatch(Input::Moved(last.0, last.1));
    release(&mut window, last);
    window.typed("reed");
    assert_eq!(query(&window), "reed boat");
    window.hands.wait(1_000);
    let word = place(&window, POOL, 7);
    for _ in 0..2 {
        press(&mut window, word, false);
        release(&mut window, word);
    }
    window.typed("x");
    assert_eq!(query(&window), "reed x");
    // Up and down go through what is found, and the caret moved alone leaves them where they are.
    chord(&mut window, "a", true, false);
    window.key("delete");
    window.key("down");
    window.key("down");
    window.typed("a");
    window.key("down");
    let at = window.hands.app.builder.pool_cursor;
    assert!(at > 0);
    window.key("left");
    assert_eq!(window.hands.app.builder.pool_cursor, at);
    // What is searched for from elsewhere has its caret at the end.
    window.hands.app.builder.query = "reed".into();
    window.settled();
    window.typed("s");
    assert_eq!(query(&window), "reeds");
    // Let go of, it has no caret; its words and its place in them stay.
    window.key("home");
    window.key("escape");
    assert!(window.hands.shell.field(&window.hands.app).is_none() && window.hands.page.caret_place().is_none());
    // Come back to by its key its words are chosen, and an arrow or Home keeps them (LATER 87).
    window.key("slash");
    window.key("home");
    window.typed("o");
    assert_eq!(query(&window), "oreeds");
}

#[test]
fn a_finger_puts_the_caret_in_the_pool_s_search_and_leaves_the_dock_where_it_was() {
    const POOL: &str = "field:search";
    for (form, size, density) in [(Form::Tablet, (2560, 1600), 2.0), (Form::Phone { tall: true }, (1080, 2400), 2.625)]
    {
        let mut window = Window::over(form, size, density, PageId::Builder);
        let dock = window.hands.app.builder.prefs.dock;
        window.tap(POOL);
        window.typed("reed boat");
        window.hands.wait(1_000);
        let at = place(&window, POOL, 4);
        window.hands.tap(at);
        assert_eq!(window.hands.app.builder.prefs.dock, dock, "{form:?}");
        window.typed("s");
        assert_eq!(window.hands.app.builder.query, "reeds boat", "{form:?}");
        // An input method says the whole of it, and then where its caret is.
        window.hands.dispatch(Input::Query("reeds boats"));
        let (shell, app) = (&mut window.hands.shell, &mut window.hands.app);
        assert!(shell.put_caret(app, neue_kit::text::Caret { at: 5, from: 5 }));
        window.key("backspace");
        assert_eq!(window.hands.app.builder.query, "reed boats", "{form:?}");
    }
}
/// `page` over the made-up field, with a world open.
fn over(form: Form, page: PageId) -> Window {
    let (size, density) = if form == Form::Desk { ((1920, 2400), 1.0) } else { ((1080, 2400), 2.625) };
    let mut w = Window::over(form, size, density, PageId::Builder);
    if page == PageId::World {
        w.hands.app.with(|x: &mut Worlds, app| x.create(app, "Ponds", None, YOU));
    }
    w.go(page);
    w
}

/// Every field a page shows as it opens, and those one press away from it, are worked as every other is, a click in one that
/// has the keys keeping what may be taken back in it (B673). A page added to the index is walked with the rest.
#[test]
fn every_page_s_fields_are_worked_as_every_field_is() {
    let mut walked: Vec<String> = Vec::new();
    let mut walk = |w: &mut Window, page: PageId| {
        let shown = |r: &[f32; 4]| r[2] - r[0] > 2.0 && r[3] - r[1] > 2.0;
        let presses = w.hands.page.presses();
        let fields = presses.into_iter().filter(|(press, r)| press.text && !press.off && shown(r));
        let names: Vec<String> = fields.map(|(press, _)| press.name.clone()).collect();
        for name in names {
            let known = format!("{page:?} {name}");
            // An empty chance is said to be an even one, so it is never empty.
            if walked.contains(&known) || !w.has(&name) || name.ends_with(":rest-win") {
                continue;
            }
            // A number and a day are kept as such.
            let words = if [":low", ":high", ":players", ":rest"].iter().any(|end| name.ends_with(end)) {
                "25"
            } else if name.ends_with(":date") || name.ends_with(":due") {
                "2026-12-24"
            } else {
                "reed pond"
            };
            w.works_with(&name, words);
            walked.push(known);
        }
    };
    for form in [Form::Desk, Form::Phone { tall: true }] {
        for page in PageId::ALL {
            let mut first = over(form, page);
            let presses = first.hands.page.presses();
            let opens =
                presses.into_iter().filter(|(press, r)| !press.off && !press.text && !press.holds() && r[2] > r[0]);
            let names: Vec<String> = opens.map(|(press, _)| press.name.clone()).collect();
            walk(&mut first, page);
            for name in names.iter().filter(|_| form == Form::Desk) {
                let mut w = over(form, page);
                if w.has(name) {
                    w.click(name);
                    w.settled();
                    walk(&mut w, page);
                }
            }
        }
    }
    // The pool's own facets are further down than its panel is tall.
    let mut w = over(Form::Desk, PageId::Builder);
    w.click("pool:filters");
    let low = "pool:filter:atk:low";
    for down in (0..4_000).step_by(100) {
        w.hands.app.scrolls.insert("scroll:pool-filters".into(), down as f32);
        w.settled();
        if w.hands.page.press_at(low).is_some_and(|r| r[3] - r[1] > 20.0) {
            break;
        }
    }
    walk(&mut w, PageId::Builder);
    for field in [
        "Builder field:search",
        "Builder studio:query",
        "Builder studio:filter:atk:low",
        "Builder pool:filter:atk:low",
        "Decks decks:find",
        "Format format:notes",
        "Prep prep:in:date",
        "Duel duel:say",
        "World world:field:code",
        "World world:field:address",
        "Settings settings:find",
    ] {
        assert!(walked.iter().any(|name| name == field), "{field} was not met: {walked:#?}");
    }
}

/// What a page or a dialog says its field reads, it hands to the window too: without that a field has no caret to put, nothing
/// chosen in it, no Undo and no paste.
#[test]
fn whatever_has_a_field_hands_it_to_the_window() {
    fn files(folder: &std::path::Path, all: &mut Vec<std::path::PathBuf>) {
        for entry in std::fs::read_dir(folder).expect("the sources") {
            let path = entry.expect("a file").path();
            if path.is_dir() { files(&path, all) } else { all.push(path) }
        }
    }
    let (mut all, mut met) = (Vec::new(), 0);
    files(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut all);
    for path in all {
        let text = std::fs::read_to_string(&path).expect("text");
        for (at, _) in text.match_indices("\nimpl ") {
            let block = text[at + 1..].split("\n}\n").next().unwrap_or_default();
            let head = block.lines().next().unwrap_or_default();
            if (head.contains("Page for ") || head.contains("Dialog for ")) && block.contains("fn field") {
                met += 1;
                assert!(block.contains("fn edits"), "{}: {head} has a field and no `edits`", path.display());
            }
        }
    }
    assert!(met > 20, "{met} looked at");
}

/// A right-click in a field: Cut, Copy, Paste and Select all, on what is chosen or on the word under the pointer (B363).
#[test]
fn a_right_click_in_a_field_offers_what_its_keys_do() {
    let mut window = format();
    let second = |window: &mut Window, at: (f32, f32)| {
        window.point(at);
        window.hands.dispatch(Input::Pressed(at.0, at.1, Button::Secondary, false));
        window.hands.dispatch(Input::Released(at.0, at.1, Button::Secondary));
        window.settled();
        window.menu()
    };
    let on_choir = place(&window, NAME, 8);
    assert_eq!(second(&mut window, on_choir), ["Cut", "Copy", "Paste", "Select all"]);
    window.click("menu:field:c");
    assert_eq!((copied(&mut window).as_deref(), window.menu().len()), (Some("choir"), 0), "the word there");
    // What is chosen stays chosen under the press.
    chord(&mut window, "a", true, false);
    assert_eq!(second(&mut window, on_choir), ["Cut", "Copy", "Paste"], "all of it is chosen");
    window.click("menu:field:x");
    assert_eq!((copied(&mut window).as_deref(), said(&window).as_str()), (Some("Marsh choir twice"), ""));
    assert_eq!(second(&mut window, on_choir), ["Paste"], "nothing to cut");
    window.click("menu:field:v");
    assert!(window.asked().contains(&Ask::PasteWords));
    window.typed("Marsh choir");
    second(&mut window, on_choir);
    window.click("menu:field:a");
    window.typed("Reed");
    assert_eq!(said(&window), "Reed");
}
