//! Ai's panel beside what else the builder does: a narrow window's layers, a group drawn up, and the keys walking.

use neue_pages_common as common;

use common::ai::{ai, draft, open};
use common::hands::by_words;
use common::window::Window;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};
use neue_pages::drafting;
use neue_pages::menus::Ask;
use neue_pages::shell::pasting;

/// A window whose side column gives way and comes out as a layer.
const NARROW: (Form, (i32, i32), f32) = (Form::Desk, (800, 900), 1.0);
const WIDE: (Form, (i32, i32), f32) = (Form::Desk, (1920, 1080), 1.0);

fn does(w: &mut Window, action: DeskAction) {
    w.hands.clock += 1_000;
    w.hands.dispatch(Input::Chosen(action));
    w.settled();
}

#[test]
fn opened_on_a_narrow_window_it_comes_out_over_the_deck_with_the_same_press() {
    let (mut w, _) = open(NARROW);
    assert!(w.hands.app.builder.frame().expect("laid out").budget.column_layer, "too narrow for a side column");
    assert!(w.hands.app.builder.column_out && w.has("ai:chat"), "{:?}", w.said());
    does(&mut w, DeskAction::AiPanel);
    assert!(!w.has("ai:chat"));
    does(&mut w, DeskAction::AiPanel);
    assert!(w.has("ai:chat"), "and again");
}

#[test]
fn a_group_begun_while_it_is_open_has_its_fields_in_its_place() {
    for size in [WIDE, NARROW] {
        let (mut w, _) = open(size);
        assert!(!w.has(drafting::DRAFT_NAME));
        // The box lets the keys go first: until then an N is a letter of the message.
        w.key("escape");
        w.key("n");
        assert!(w.has(drafting::DRAFT_NAME) && w.has("ai:chat"), "{:?}", w.said());
        // What is typed in its name is not the message's.
        w.click(drafting::DRAFT_NAME);
        w.typed("Lanterns");
        assert_eq!(w.hands.app.builder.draft.as_ref().map(|d| d.name.as_str()), Some("Lanterns"));
        w.key("enter");
        assert!(w.hands.app.builder.groups.groups.groups.iter().any(|g| g.name == "Lanterns"));
        assert!(!ai(&w).running(), "nothing was sent");
        w.click("ai:chat");
        assert_eq!(draft(&w), "");
    }
}

#[test]
fn the_groups_in_its_place_have_the_card_read_under_them() {
    let (mut w, _) = open(WIDE);
    let state = &w.hands.app.builder;
    let card = state.cards.by_id(state.deck.main[0]).expect("a card").clone();
    let at = w.hands.middle("card:main:0");
    w.click_at(at, Button::Primary);
    w.click("ai:groups");
    assert!(w.has(drafting::NEW) && !w.has("ai:box"), "{:?}", w.said());
    assert!(w.mentions(&card.description), "{:?}", w.said());
    assert_eq!(
        w.said().iter().filter(|words| *words == "Hide").count(),
        1,
        "the pool's alone: there is no column to hide"
    );
    w.click("ai:chat");
    assert!(w.has("ai:box") && !w.has(drafting::NEW));
}

#[test]
fn enter_presses_what_tab_stands_on_and_not_the_message() {
    let (mut w, made) = open(WIDE);
    w.click("ai:box");
    w.typed("Still being written");
    w.key("tab");
    let on = w.hands.shell.focused().expect("a control").to_string();
    assert_ne!(on, "ai:box");
    w.typed("x");
    assert_eq!(draft(&w), "Still being written", "the box has let the keys go");
    w.key("enter");
    assert!(made.0.borrow().begun.len() <= usize::from(on == "ai:send"), "{on}");
}

/// Its message is written as any other field's words are.
#[test]
fn the_message_is_chosen_copied_and_pasted_into_and_nothing_is_sent() {
    let (mut w, _) = open(WIDE);
    w.click("ai:box");
    w.typed("a lantern here");
    let chord = |w: &mut Window, key: &'static str, ctrl: bool, shift: bool| {
        w.hands.dispatch(Input::Key(key, ctrl, shift, false));
        w.hands.lay_out();
    };
    // With Shift a letter is chosen, with Ctrl too (Option on a Mac) a word, and what is typed takes its place.
    chord(&mut w, "left", false, true);
    w.typed("d");
    assert_eq!(draft(&w), "a lantern herd");
    w.hands.dispatch(by_words("left", true));
    w.hands.lay_out();
    chord(&mut w, "x", true, false);
    assert_eq!(draft(&w), "a lantern ");
    let asked = std::mem::take(&mut w.hands.app.asked);
    let copied = asked.iter().any(|ask| matches!(ask, Ask::Copy { text, .. } if text == "herd"));
    assert!(copied, "{} asked", asked.len());
    chord(&mut w, "v", true, false);
    assert!(matches!(w.hands.app.asked.pop(), Some(Ask::PasteForAi)));
    for part in pasting("one\ntwo", true) {
        w.hands.dispatch(part.input_with(true));
    }
    w.hands.lay_out();
    assert_eq!(draft(&w), "a lantern one\ntwo");
    w.key("up");
    w.typed("|");
    assert_eq!(draft(&w), "a la|ntern one\ntwo", "the line above, under the caret");
    chord(&mut w, "z", true, false);
    assert_eq!(draft(&w), "a lantern one\ntwo");
    chord(&mut w, "a", true, false);
    w.key("delete");
    assert_eq!(draft(&w), "");
    assert!(!ai(&w).running(), "nothing was sent");
}

/// A press in it puts the caret there, and a double-click chooses the word.
#[test]
fn a_press_in_the_message_puts_the_caret_where_it_is() {
    let (mut w, _) = open(WIDE);
    w.click("ai:box");
    w.typed("lanterns");
    let words = w.hands.page.words_of("ai:box").expect("its words");
    let at = (words[0] + 1.0, f32::midpoint(words[1], words[3]));
    w.click_at(at, Button::Primary);
    w.typed("the ");
    assert_eq!(draft(&w), "the lanterns");
}

/// `B332`: the page under a message being written hears none of its keys: a space opens no card, and a slash is no search.
#[test]
fn what_is_typed_in_the_message_is_none_of_the_page_s() {
    let (mut w, _) = open(WIDE);
    let at = w.hands.middle("card:main:0");
    w.click_at(at, Button::Primary);
    w.click("ai:box");
    let words = "is 3 + 2 / 5 [so], or not?";
    w.typed(words);
    assert_eq!(draft(&w), words);
    assert!(w.hands.app.desk.viewing.is_none() && !w.hands.app.builder.search_focused);
}

/// The search asked for by its key while the panel had them, or while what is behind More stands with none: the keys are the search's
/// alone, and nothing typed after it goes to the message.
#[test]
fn the_search_asked_for_by_its_key_takes_the_keys_from_the_panel() {
    for more in [false, true] {
        let (mut w, _) = open(WIDE);
        w.click("ai:box");
        if more {
            w.click("ai:more");
            w.key("escape");
            w.key("slash");
        } else {
            w.hands.dispatch(Input::Key("f", true, false, false));
        }
        w.hands.lay_out();
        assert!(w.hands.app.builder.search_focused, "behind More: {more}");
        w.typed("lantern");
        assert_eq!((w.hands.app.builder.query.as_str(), draft(&w).as_str()), ("lantern", ""), "behind More: {more}");
        assert_eq!(w.has("ai:directory:back"), more, "nothing behind More is put away for it");
        if more {
            w.click("ai:directory:back");
        }
        // And back: a press in the box takes them from the search.
        w.click("ai:box");
        assert!(!w.hands.app.builder.search_focused);
        w.typed("hello");
        assert_eq!((w.hands.app.builder.query.as_str(), draft(&w).as_str()), ("lantern", "hello"));
    }
}

/// The same where the panel opens over a search that has them, by its key or by a thread's word: its box takes them, and the
/// search asked for again has them back.
#[test]
fn the_panel_opened_takes_the_keys_from_the_search_and_the_search_takes_them_back() {
    for outside in [false, true] {
        let (mut w, _) = open(WIDE);
        neue_pages::ai::hands::set_open(&mut w.hands.app, false);
        w.hands.lay_out();
        let find = Input::Key("f", true, false, false);
        w.hands.dispatch(find);
        w.typed("one");
        if outside {
            neue_pages::ai::hands::set_open(&mut w.hands.app, true);
            w.hands.dispatch(Input::Tick);
        } else {
            w.hands.dispatch(Input::Key("i", true, false, false));
        }
        w.hands.lay_out();
        assert!(!w.hands.app.builder.search_focused, "opened from outside an input: {outside}");
        w.typed("hello");
        w.hands.dispatch(find);
        w.hands.lay_out();
        w.typed("two");
        assert!(w.hands.app.builder.search_focused);
        assert_eq!(draft(&w), "hello", "opened from outside an input: {outside}");
        assert!(w.hands.app.builder.query.contains("two"), "{:?}", w.hands.app.builder.query);
    }
}

/// As Kotlin's `TOGGLE_INSPECTOR` and `showColumn` do with Ai in the side column.
#[test]
fn the_side_column_s_key_and_word_know_that_ai_stands_there() {
    // Beside the deck its key puts Ai away and shows the card, however the column was left.
    for left in [true, false] {
        let (mut w, _) = open(WIDE);
        w.key("escape");
        w.hands.app.builder.prefs.inspector_visible = left;
        does(&mut w, DeskAction::ToggleInspector);
        assert!(!w.has("ai:chat") && w.hands.app.builder.prefs.inspector_visible, "{left}: {:?}", w.said());
    }
    // A layer that is away comes out with one press of either, and leaves the column as it was hidden.
    for by_key in [true, false] {
        let (mut w, _) = open(NARROW);
        w.key("escape");
        w.hands.app.builder.prefs.inspector_visible = false;
        w.hands.app.builder.tuck_away();
        w.settled();
        assert!(!w.has("ai:chat"));
        if by_key {
            does(&mut w, DeskAction::ToggleInspector);
        } else {
            w.click("deck:show-column");
        }
        assert!(w.has("ai:chat") && !w.hands.app.builder.prefs.inspector_visible, "{by_key}: {:?}", w.said());
    }
}
