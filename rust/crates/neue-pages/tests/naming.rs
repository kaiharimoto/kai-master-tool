//! The deck's name typed where it stands in the bar (`DeckNameField`), as a window's hands type it.

use neue_pages_common as common;

use common::hands::Hands;
use neue_kit::reader::What;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};

const NAME: &str = "action:deck-name";

fn hands(form: Form, size: (i32, i32), density: f32) -> Hands {
    let mut hands = Hands::on(common::scene(), form, size, density);
    hands.app.builder.dirty = false;
    hands
}

fn click(at: &mut Hands, (x, y): (f32, f32)) {
    for input in
        [Input::Moved(x, y), Input::Pressed(x, y, Button::Primary, false), Input::Released(x, y, Button::Primary)]
    {
        at.dispatch(input);
    }
    at.lay_out();
}

fn middle(hands: &Hands, name: &str) -> (f32, f32) {
    let r = hands.page.press_at(name).unwrap_or_else(|| panic!("no {name}"));
    (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]))
}

#[test]
fn a_new_name_is_typed_in_the_bar_and_the_letters_are_no_shortcuts() {
    let mut at = hands(Form::Desk, (1920, 1080), 1.0);
    let (deck, was) = (at.app.builder.deck.clone(), at.app.builder.name.clone());
    let undo = at.app.builder.history.can_undo();
    let (x, y) = middle(&at, NAME);
    click(&mut at, (x, y));
    assert_eq!(at.shell.field(&at.app), Some(was.as_str()));
    // The caret is where the press was.
    at.dispatch(Input::Key("end", false, false, false));
    for letter in ["g", "z", " ", "2"] {
        // A window gives the key first, then its words where nothing took the key.
        if !at.dispatch(Input::Key(if letter == " " { "space" } else { letter }, false, false, false)).handled {
            at.dispatch(Input::Typed(letter));
        }
        at.lay_out();
    }
    assert_eq!(at.app.builder.name, format!("{was}gz 2"));
    assert!(!at.app.builder.groups_on && !at.app.zen.deep(), "a letter is a letter");
    at.dispatch(Input::Key("backspace", false, false, false));
    at.dispatch(Input::Key("home", false, false, false));
    at.dispatch(Input::Typed("A "));
    assert_eq!(at.app.builder.name, format!("A {was}gz "));
    // The name is no step to undo, and is something to save (B157).
    let after = (at.app.builder.dirty, at.app.builder.history.can_undo(), at.app.builder.deck == deck);
    assert_eq!(after, (true, undo, true));
    at.dispatch(Input::Key("enter", false, false, false));
    assert_eq!(at.shell.field(&at.app), None, "Enter is done");
    at.dispatch(Input::Typed("x"));
    assert_eq!(at.app.builder.name, format!("A {was}gz "));
}

#[test]
fn a_press_elsewhere_lets_go_of_the_name_and_is_what_it_is_there() {
    let mut at = hands(Form::Desk, (1920, 1080), 1.0);
    let (x, y) = middle(&at, NAME);
    click(&mut at, (x, y));
    let first = at.app.builder.deck.main[0];
    let on = at.middle("card:main:0");
    click(&mut at, on);
    assert_eq!(at.shell.field(&at.app), None);
    assert_eq!(at.app.builder.inspected().map(|card| card.id), Some(first), "the card was pressed as well");
    // The search takes the keys from it, and it takes them back.
    let (sx, sy) = middle(&at, neue_pages::builder::SEARCH);
    click(&mut at, (x, y));
    click(&mut at, (sx, sy));
    assert_eq!(at.shell.field(&at.app), Some(""));
    click(&mut at, (x, y));
    assert!(!at.app.builder.search_focused);
    at.dispatch(Input::Key("escape", false, false, false));
    assert_eq!(at.shell.field(&at.app), None);
}

#[test]
fn another_deck_opened_meanwhile_is_not_given_the_old_ones_name() {
    let mut at = hands(Form::Desk, (1920, 1080), 1.0);
    let (x, y) = middle(&at, NAME);
    click(&mut at, (x, y));
    at.app.builder.name = "Another".into();
    at.lay_out();
    at.dispatch(Input::Typed("!"));
    assert_eq!(at.app.builder.name, "Another!");
}

#[test]
fn a_phones_bar_has_the_same_field_and_a_reader_writes_in_it() {
    let mut at = hands(Form::Phone { tall: true }, (1080, 2400), 2.625);
    let page = at.page.said();
    let field = page.all().into_iter().find(|said| said.what == What::Field && said.name == "Deck name");
    let field = field.expect("the deck's name").clone();
    assert_eq!(field.value.as_deref(), Some(at.app.builder.name.as_str()));
    at.dispatch(Input::Asked(&field.does, neue_pages::desk::Ask::Focus));
    at.dispatch(Input::Query("Spring list"));
    assert_eq!(at.app.builder.name, "Spring list");
}
