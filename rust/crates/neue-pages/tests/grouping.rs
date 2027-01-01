//! The deck's groups edited on their rows and drawn up on the deck (`GroupsPanel.kt`), by a mouse, by the keys and by a finger.
#![allow(clippy::expect_used, clippy::panic)] // A test says what is missing by failing.

use neue_pages_common as common;

use common::window::Window;
use neue_core::deck::deck_groups::DeckGroup;
use neue_core::hand::hand_goal::HandGoal;
use neue_core::model::deck::DeckSection;
use neue_kit::layout::Property;
use neue_kit::reader::Does;
use neue_pages::builder::{Form, GROUPS, Selection};
use neue_pages::desk::{Ask, Button, Input};
use neue_pages::drafting::{self, CARDS, DELETE, DOWN, HUE, NAME, ROW, SQUARE, UP};
use neue_pages::fingers::FingerPhase;
use neue_pages::markers;
use neue_pages::panel::{PALETTE, PALETTES};
use neue_pages::shell::PageId;

fn window(form: Form, size: (i32, i32), density: f32) -> Window {
    let mut w = Window::bare(form, size, density);
    w.hands.app.builder.set_groups(true);
    w.settled();
    assert!(groups(&w).len() > 1, "the scene's deck has groups");
    w
}

fn desk() -> Window {
    window(Form::Desk, (1920, 1400), 1.0)
}

/// The groups as they are shown.
fn groups(w: &Window) -> Vec<DeckGroup> {
    w.hands.app.builder.groups.groups.ordered().into_iter().cloned().collect()
}

fn named(what: &str, group: &DeckGroup) -> String {
    format!("{what}{}", group.id)
}

/// Chooses a card of `group`, whose actions stand under it then.
fn choose(w: &mut Window, group: &DeckGroup) {
    let state = &mut w.hands.app.builder;
    let own = |section: DeckSection| {
        let mut cards = state.deck.section(section).iter();
        let at = cards.position(|id| state.groups.groups.group_of(*id) == Some(group.id.as_str()))?;
        Some(Selection::InDeck(state.deck.section(section)[at], section, at))
    };
    let chosen = [DeckSection::Main, DeckSection::Extra, DeckSection::Side].into_iter().find_map(own);
    state.selection = Some(chosen.expect("a card of it"));
    w.settled();
}

/// A press and a lift on a card.
fn press(w: &mut Window, card: &str, button: Button) {
    let at = w.hands.middle(card);
    w.click_at(at, button);
}

fn steps(w: &mut Window) -> usize {
    let state = &mut w.hands.app.builder;
    let steps = state.told().0.len();
    w.settled();
    steps
}

#[test]
fn a_group_is_named_where_it_stands_and_kept_as_its_field_is_left() {
    let mut w = desk();
    let group = groups(&w)[0].clone();
    let before = steps(&mut w);
    let field = named(NAME, &group);
    w.click(&field);
    // The caret is where the press was.
    w.key("end");
    w.typed(" in two");
    w.typed(" words");
    w.settled();
    assert!(w.hands.page.readings().iter().any(|r| r.value == format!("{} in two words", group.name)));
    assert_eq!((groups(&w)[0].name.clone(), steps(&mut w)), (group.name.clone(), before), "not a step a letter");
    // Letters are the name's, and no shortcuts of the deck's.
    assert!(!w.hands.app.zen.deep() && w.hands.app.builder.groups_on);
    w.key("enter");
    assert_eq!((groups(&w)[0].name.clone(), steps(&mut w)), (format!("{} in two words", group.name), before + 1));
    assert_eq!(w.hands.shell.field(&w.hands.app), None);
    // Leaving it keeps it too, by a press elsewhere and by Esc; a blank name is none.
    w.click(&field);
    w.hands.dispatch(Input::Query("Openers "));
    w.click_at((1000.0, 1390.0), Button::Primary);
    assert_eq!(groups(&w)[0].name, "Openers");
    w.click(&field);
    w.hands.dispatch(Input::Query("Kept"));
    w.key("escape");
    assert_eq!(groups(&w)[0].name, "Kept");
    w.click(&field);
    w.hands.dispatch(Input::Query("  "));
    w.key("enter");
    assert_eq!((groups(&w)[0].name.as_str(), steps(&mut w)), ("Kept", before + 3));
    w.hands.app.builder.undo();
    assert_eq!(groups(&w)[0].name, "Openers");
}

/// The search asked for by its keys takes the letters from a group's name, and another page takes the field with it: what was
/// typed is kept either way.
#[test]
fn a_name_left_by_the_keys_or_for_another_page_is_kept() {
    let mut w = desk();
    let group = groups(&w)[0].clone();
    let field = named(NAME, &group);
    w.click(&field);
    w.hands.dispatch(Input::Query("Kept"));
    w.hands.dispatch(Input::Key("f", true, false, false));
    w.settled();
    assert_eq!(groups(&w)[0].name, "Kept");
    w.typed("zz");
    assert_eq!((w.hands.app.builder.query.as_str(), groups(&w)[0].name.as_str()), ("zz", "Kept"));
    w.click(&field);
    w.hands.dispatch(Input::Query("Kept too"));
    w.go(PageId::Decks);
    assert_eq!(groups(&w)[0].name, "Kept too");
    w.go(PageId::Builder);
    assert_eq!(w.hands.shell.field(&w.hands.app), None, "and the field is not typed in again");
}

#[test]
fn the_colours_come_out_under_the_pointer_and_stay_a_moment() {
    let mut w = desk();
    let group = groups(&w)[0].clone();
    choose(&mut w, &group);
    let hue = |h: i32| format!("{HUE}{h}:{}", group.id);
    assert!(w.has(&named(CARDS, &group)) && !w.has(&hue(0)));
    w.point(w.at(&named(SQUARE, &group)));
    w.hands.lay_out();
    assert!(w.has(&hue(0)) && !w.has(&named(CARDS, &group)), "in the actions' place");
    // Across the gap between them they stay, and on them.
    let away = w.at(&named(NAME, &group));
    w.point(away);
    w.hands.wait(300);
    assert!(w.has(&hue(0)));
    w.point(w.at(&hue(5)));
    w.hands.wait(2_000);
    assert!(w.has(&hue(5)));
    w.click(&hue(5));
    assert_eq!(groups(&w)[0].color, 5);
    w.point(away);
    w.hands.wait(600);
    assert!(!w.has(&hue(0)) && w.has(&named(CARDS, &group)));
    assert_ne!(w.hands.shell.wakes(&w.hands.app, w.hands.clock), Some(i64::MIN), "and nothing moves");
}

#[test]
fn a_group_is_moved_and_deleted_and_the_ends_say_why_not() {
    let mut w = desk();
    let all = groups(&w);
    let (first, last) = (all[0].clone(), all[all.len() - 1].clone());
    choose(&mut w, &first);
    assert_eq!(w.why_not(&named(UP, &first)).as_deref(), Some("Already first"));
    w.click(&named(DOWN, &first));
    assert_eq!(groups(&w)[1].id, first.id);
    w.click(&named(UP, &first));
    assert_eq!(groups(&w)[0].id, first.id);
    choose(&mut w, &last);
    assert_eq!(w.why_not(&named(DOWN, &last)).as_deref(), Some("Already last"));
    let cards = w.hands.app.builder.deck.clone();
    w.click(&named(DELETE, &last));
    assert_eq!(groups(&w).len(), all.len() - 1);
    assert_eq!(w.hands.app.builder.deck, cards);
    let said = format!("Deleted {}. Its cards stay in the deck", last.name);
    assert_eq!(w.hands.app.builder.said(), Some(said.as_str()));
    w.hands.app.builder.take_back();
    assert_eq!(groups(&w), all);
}

#[test]
fn a_group_seen_alone_leaves_the_others_faint_until_esc() {
    let mut w = desk();
    let group = groups(&w)[1].clone();
    let plain = w.picture();
    w.click(&named(SQUARE, &group));
    w.settled();
    assert_eq!(w.hands.app.builder.alone.as_ref(), Some(&group.id));
    let alone = w.picture() == plain;
    assert!(!alone, "the others are faint");
    // Its actions stand under it, though no card of it is chosen.
    w.hands.dispatch(Input::Left);
    w.hands.wait(600);
    assert!(w.has(&named(CARDS, &group)));
    w.key("escape");
    assert_eq!(w.hands.app.builder.alone, None);
    w.click(&named(SQUARE, &group));
    w.click(&named(SQUARE, &group));
    assert_eq!(w.hands.app.builder.alone, None, "and again for every one");
    w.click(&named(SQUARE, &group));
    w.click(GROUPS);
    assert_eq!(w.hands.app.builder.alone, None, "nor with the groups put away");
}

#[test]
fn a_line_has_a_menu_of_its_own_and_no_press() {
    let mut w = desk();
    let group = groups(&w)[0].clone();
    // Between the name's field and the count, and on the square.
    let row = w.hands.page.press_at(&named(ROW, &group)).expect("its line");
    let at = (row[2] - 2.0, row[1] + 4.0);
    w.click_at(at, Button::Primary);
    assert!(w.hands.app.menu.is_none());
    w.click_at(at, Button::Secondary);
    let edit = format!("Edit cards in \u{201c}{}\u{201d}", group.name);
    assert_eq!(w.menu(), [edit.as_str(), "See it alone", "More like these", "Delete group"]);
    w.key("escape");
    w.right_click(&named(SQUARE, &group));
    w.click("menu:group-row:alone");
    assert!(w.hands.app.builder.alone.is_some());
    w.right_click(&named(ROW, &group));
    assert_eq!(w.menu()[1], "Show every group");
    w.click("menu:group-row:cards");
    assert_eq!(w.hands.app.builder.draft.as_ref().and_then(|d| d.editing.clone()), Some(group.id));
    assert!(w.says("Edit group"));
}

#[test]
fn a_group_is_drawn_up_by_clicking_the_deck_s_cards() {
    let mut w = desk();
    // A card chosen is not in the group the row begins.
    let first = groups(&w).remove(0);
    choose(&mut w, &first);
    let (deck, before) = (w.hands.app.builder.deck.clone(), groups(&w));
    w.click(drafting::NEW);
    assert!(w.says("New group") && w.says("0 cards"));
    w.hands.app.builder.selection = None;
    // Kotlin has no key for it, and says the click alone (B1611).
    let key = if cfg!(target_os = "macos") { "\u{21e7}Space" } else { "Shift Space" };
    let how = "Click cards in the deck \u{2014} main, extra or side \u{2014} to add or remove them";
    assert!(w.says(&format!("{how}, or {key} on the card picked")), "{:?}", w.said());
    // A click is a vote for every copy of the card, a second takes it back; nothing else edits the deck.
    let (one, other) = ("card:main:0", "card:side:0");
    press(&mut w, one, Button::Primary);
    assert!(w.says("1 card") && w.hands.app.builder.selection.is_none());
    press(&mut w, one, Button::Primary);
    assert!(w.says("0 cards"));
    press(&mut w, one, Button::Primary);
    press(&mut w, other, Button::Secondary);
    press(&mut w, other, Button::Primary);
    assert!(w.says("2 cards"));
    assert_eq!(w.hands.app.builder.deck, deck);
    w.click(&format!("{}4", drafting::DRAFT_HUE));
    w.click(drafting::DRAFT_NAME);
    w.typed("Lanterns ");
    assert!(w.hands.page.readings().iter().any(|r| r.property == Property::EditableText && r.value == "Lanterns "));
    let steps_before = steps(&mut w);
    w.click(drafting::DRAFT_SAVE);
    assert_eq!(w.hands.app.builder.said(), Some("Lanterns \u{2014} 2 cards."));
    let after = groups(&w);
    let made = after.iter().find(|g| before.iter().all(|old| old.id != g.id)).expect("a new group");
    assert_eq!((made.name.as_str(), made.color, after.len()), ("Lanterns", 4, before.len() + 1));
    assert_eq!(
        (w.hands.app.builder.groups.groups.group_of(deck.main[0]).map(str::to_string), steps(&mut w)),
        (Some(made.id.clone()), steps_before + 1)
    );
    // Opened again, one of its cards out, and let go of: nothing is another.
    w.hands.app.builder.edit_group(&made.id);
    w.settled();
    press(&mut w, one, Button::Primary);
    w.click(drafting::DRAFT_CANCEL);
    assert_eq!(groups(&w), after);
    w.hands.app.builder.edit_group(&made.id);
    w.settled();
    w.key("escape");
    assert!(w.hands.app.builder.draft.is_none(), "Esc lets go of it too");
    w.hands.app.builder.edit_group(&made.id);
    w.settled();
    w.click(drafting::DRAFT_DELETE);
    assert_eq!((groups(&w), w.hands.app.builder.said()), (before, Some("Deleted Lanterns.")));
}

#[test]
fn n_begins_one_with_the_chosen_card_and_enter_in_its_name_keeps_it() {
    let mut w = desk();
    w.hands.app.builder.set_groups(false);
    w.settled();
    press(&mut w, "card:main:3", Button::Primary);
    w.key("n");
    w.settled();
    assert!(w.hands.app.builder.groups_on && w.says("1 card"));
    w.click(drafting::DRAFT_NAME);
    w.typed("n");
    w.key("enter");
    assert!(w.hands.app.builder.draft.is_none());
    assert!(groups(&w).iter().any(|g| g.name == "n"));
    // Another deck, or the groups put away, ends one.
    w.hands.app.builder.start_draft(None);
    w.hands.app.builder.undo();
    assert!(w.hands.app.builder.draft.is_none());
    w.hands.app.builder.start_draft(None);
    w.settled();
    w.click(GROUPS);
    assert!(w.hands.app.builder.draft.is_none() && !w.hands.app.builder.groups_on);
}

#[test]
fn a_finger_taps_the_colours_out_and_holds_a_line_for_its_menu() {
    for (form, size, density) in [
        (Form::Tablet, (2560, 1600), 2.0),
        (Form::Phone { tall: true }, (1080, 2400), 2.625),
        (Form::Phone { tall: false }, (2400, 1080), 2.625),
    ] {
        let mut w = window(form, size, density);
        let group = groups(&w)[0].clone();
        let square = named(SQUARE, &group);
        let hue = |h: i32| format!("{HUE}{h}:{}", group.id);
        w.tap(&square);
        assert!(w.has(&hue(3)) && w.hands.app.builder.alone.is_none(), "{form:?}");
        // Under a phone's dock they may stand lower than it shows.
        w.hands.dispatch(Input::Asked(&Does::Press(hue(3)), Ask::Show));
        w.settled();
        w.tap(&hue(3));
        assert_eq!((groups(&w)[0].color, w.has(&hue(3))), (3, false), "{form:?}");
        w.tap(&square);
        w.tap(&square);
        assert!(!w.has(&hue(3)), "{form:?}");
        let at = w.at(&square);
        w.hands.finger(0, FingerPhase::Down, at);
        w.hands.wait(700);
        w.hands.finger(0, FingerPhase::Up, at);
        assert_eq!(w.menu().len(), 4, "{form:?}");
        w.key("escape");
        // Two quick taps are two votes: the second takes back the first.
        w.hands.app.builder.edit_group(&group.id);
        w.settled();
        let deck = w.hands.app.builder.deck.clone();
        let picked = |w: &Window| w.hands.app.builder.draft.as_ref().expect("a draft").selection.len();
        let before = picked(&w);
        let at = w.hands.middle("card:main:0");
        w.hands.tap(at);
        assert_ne!(picked(&w), before, "{form:?}");
        w.hands.tap(at);
        assert_eq!((picked(&w), &w.hands.app.builder.deck), (before, &deck), "{form:?}");
        assert!(w.hands.app.desk.viewing.is_none(), "{form:?}");
    }
}

#[test]
fn a_finger_s_second_tap_on_a_square_puts_its_colours_away() {
    let mut w = window(Form::Tablet, (2560, 1600), 2.0);
    let group = groups(&w).remove(0);
    let square = named(SQUARE, &group);
    let hue = format!("{HUE}3:{}", group.id);
    let tap = |w: &mut Window| {
        w.tap(&square);
        w.hands.clock += 1_000;
        w.settled();
    };
    assert!(!w.has(&hue));
    tap(&mut w);
    assert!(w.has(&hue));
    tap(&mut w);
    assert!(!w.has(&hue));
    assert!(w.hands.app.builder.alone.is_none(), "a finger's tap shows no group alone");
}

#[test]
fn more_like_these_goes_by_the_cards_of_that_group_alone() {
    let mut w = desk();
    let all = groups(&w);
    let mut like = |group: &DeckGroup| {
        w.hands.app.builder.likeness = None;
        w.right_click(&named(SQUARE, group));
        w.click("menu:group-row:like");
        w.until("cards like them", |w| w.hands.app.builder.likeness.is_some());
        let like = w.hands.app.builder.likeness.clone().expect("cards like them");
        assert_eq!(like.label, format!("Like {}", group.name));
        let state = &w.hands.app.builder;
        let own =
            |id: &i32| state.groups.groups.group_of(neue_core::model::card::CardId(*id)) == Some(group.id.as_str());
        assert!(!like.ids.iter().any(own), "none of its own");
        like.ids
    };
    let (one, other) = (like(&all[0]), like(&all[1]));
    assert_ne!(one, other);
}

#[test]
fn esc_folds_the_palettes_and_the_groups_stay_out() {
    let mut w = window(Form::Phone { tall: true }, (1080, 4800), 2.625);
    let press = neue_kit::reader::Does::Press(PALETTES.to_string());
    assert!(w.hands.dispatch(Input::Asked(&press, neue_pages::desk::Ask::Press)).handled);
    w.settled();
    let one = format!("{PALETTE}{}", markers::PALETTES[1].id);
    assert!(w.has(&one));
    w.key("escape");
    assert!(!w.has(&one) && w.hands.app.builder.groups_on, "one thing an Esc");
}

#[test]
fn the_palettes_unfold_and_the_one_pressed_is_in_use() {
    let mut w = window(Form::Phone { tall: true }, (1080, 4800), 2.625);
    // Pressed by its name: it may stand below what the dock shows.
    let press = |w: &mut Window, name: &str| {
        let does = neue_kit::reader::Does::Press(name.to_string());
        assert!(w.hands.dispatch(Input::Asked(&does, neue_pages::desk::Ask::Press)).handled);
        w.hands.lay_out();
        w.settled();
    };
    let rows = |w: &Window| markers::PALETTES.iter().filter(|p| w.has(&format!("{PALETTE}{}", p.id))).count();
    let said = |w: &Window, name: &str| {
        let presses = w.hands.page.presses();
        presses.into_iter().find(|(press, _)| press.name == name).and_then(|(press, _)| press.caption.clone())
    };
    assert_eq!((rows(&w), said(&w, PALETTES).as_deref()), (0, Some("Palettes")));
    press(&mut w, PALETTES);
    assert_eq!((rows(&w), said(&w, PALETTES).as_deref()), (markers::PALETTES.len(), Some("Fold")));
    let now = w.hands.app.builder.prefs.group_palette.clone();
    let other = markers::PALETTES.iter().find(|p| p.id != now && p.id != markers::PALETTES[0].id).expect("another");
    let name = format!("{PALETTE}{}", other.id);
    assert_eq!(said(&w, &name).as_deref(), Some("Use"));
    press(&mut w, &name);
    assert_eq!(w.hands.app.builder.prefs.group_palette, other.id);
    if !w.has(&name) {
        press(&mut w, PALETTES);
    }
    assert_eq!(said(&w, &name).as_deref(), Some("In use"));
    press(&mut w, PALETTES);
    assert_eq!(rows(&w), 0);
}

/// What stands on the line of the one question asked, from its name on.
fn question(w: &Window) -> Vec<String> {
    let page = &w.hands.page;
    let (_, line) = page.presses().into_iter().find(|(p, _)| p.name.starts_with("question:")).expect("a question");
    let on = |r: &[f32; 4]| r[1] >= line[1] - 1.0 && r[3] <= line[3] + 1.0 && r[0] >= line[0] - 1.0;
    page.readings().into_iter().filter(|r| on(&r.exact) && r.exact[0] < line[2]).map(|r| r.value).collect()
}

/// A question is not lost with the last copy of a card it names (B601), and the first edit after it is asked says what it did,
/// as every later one does (B602).
#[test]
fn a_question_outlives_the_card_it_names_and_says_what_the_first_edit_did() {
    let mut w = desk();
    w.hands.app.builder.groups.goals.clear();
    w.settled();
    let main = w.hands.app.builder.deck.main.clone();
    let id = main[0];
    let name = w.hands.app.builder.cards.by_id(id).expect("a card").name.clone();
    let goal = HandGoal { name: "Opens".into(), condition: format!("\"{name}\">=1"), ..HandGoal::blank("q") };
    w.hands.app.builder.ask(&goal);
    w.settled();
    let asked = question(&w);
    assert_eq!((asked.len(), asked[0].as_str()), (3, "Opens"), "{asked:?}");
    // Its copies out, one after another, until there is none.
    let copies = main.iter().filter(|c| **c == id).count();
    for left in (0..copies).rev() {
        let state = &mut w.hands.app.builder;
        let at = state.deck.main.iter().position(|c| *c == id).expect("a copy");
        state.deck.main.remove(at);
        w.settled();
        let said = question(&w);
        assert!(said.iter().any(|s| s.starts_with('\u{2212}')), "{left} left: {said:?}");
        let none = format!("Opens \u{b7} {name}: no copy in this deck");
        assert_eq!(said[0], if left == 0 { none.as_str() } else { "Opens" });
    }
    assert_eq!(question(&w).last().map(String::as_str), Some("0"));
}
