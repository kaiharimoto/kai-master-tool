//! A card opened large, on a window lying down and on one standing up, and what can be done to it there; and the deck's
//! questions, written and counted.

use neue_pages_common as common;

use common::window::Window;
use neue_core::hand::hand_goal::{Ask as Asks, HandGoal};
use neue_core::model::card::{CardCategory, CardId};
use neue_core::model::deck::DeckSection;
use neue_core::update::release_track::{Release, Update};
use neue_kit::kit::Role;
use neue_kit::tokens::{Look, tokens};
use neue_pages::builder::{Form, Selection};
use neue_pages::desk::{Button, Input, Wheel, WheelSystem};
use neue_pages::fingers::FingerPhase;
use neue_pages::menus::Ask;
use neue_pages::shell::PageId;
use neue_pages::{questions, showcase, updates, viewer};

type Over = (Form, (i32, i32), f32);
const DESK: Over = (Form::Desk, (1920, 1080), 1.0);
const PHONE: Over = (Form::Phone { tall: true }, (1080, 2400), 2.625);

fn over((form, size, density): Over) -> Window {
    let mut w = Window::bare(form, size, density);
    w.settled();
    w
}

/// The first card of `section` opened large from the deck.
fn opened(at: Over, section: DeckSection) -> Window {
    let mut w = over(at);
    let id = w.hands.app.builder.deck.section(section)[0];
    w.hands.app.builder.selection = Some(Selection::InDeck(id, section, 0));
    w.key("space");
    w.settled();
    assert_eq!(w.hands.app.desk.viewing, Some(id));
    w
}

/// What is called `name` pressed, the words over it scrolled away first, as a wheel over them does.
fn press(w: &mut Window, name: &str) {
    for _ in 0..60 {
        let r = w.hands.page.press_at(name).unwrap_or_else(|| panic!("nothing called {name}"));
        let b = w.hands.page.targets("scroll:viewer")[0].1;
        if r[1] >= b[1] && r[3] <= b[3] {
            break;
        }
        w.point((b[0] + 4.0, b[1] + 200.0));
        w.hands.dispatch(Input::Wheel(Wheel { notches: 1.0, shift: false, system: WheelSystem::Linux, lines: 3.0 }));
        w.hands.lay_out();
    }
    w.click(name);
}

/// What can be done to it, by the names of its rows.
fn does(w: &Window) -> Vec<String> {
    let presses = w.hands.page.presses();
    presses.iter().filter_map(|(press, _)| press.name.strip_prefix("viewer:do:").map(String::from)).collect()
}

#[test]
fn a_deck_card_opened_large_has_everything_that_can_be_done_to_it() {
    let mut w = opened(DESK, DeckSection::Main);
    assert_eq!(
        does(&w),
        [
            "copy",
            "move",
            "group-g-openers",
            "group-g-extenders",
            "group-g-answers",
            "group-g-toolbox",
            "group-g-siding",
            "group-none",
            "group-new",
            "group-edit",
            "groups",
            "cover",
            "list-new",
            "copy-name",
            "remove",
            "remove-all"
        ]
    );
    assert_eq!(w.why_not("viewer:do:copy").as_deref(), Some("No copies left"));
    assert_eq!(w.why_not("viewer:do:cover").as_deref(), Some("Save the deck first"));
    let before = w.hands.main();
    press(&mut w, "viewer:do:remove");
    assert_eq!((w.hands.main(), w.hands.app.desk.viewing), (before - 1, None), "done, and closed");
}

#[test]
fn each_of_them_does_what_it_says() {
    let mut w = opened(DESK, DeckSection::Main);
    let id = w.hands.app.builder.deck.main[0];
    press(&mut w, "viewer:do:remove-all");
    assert!(!w.hands.app.builder.deck.main.contains(&id));
    let mut w = opened(DESK, DeckSection::Main);
    assert_eq!(w.why_not("viewer:do:move").as_deref(), Some("Side deck is full"));
    w.hands.app.builder.deck.side.pop();
    w.hands.lay_out();
    press(&mut w, "viewer:do:move");
    let deck = &w.hands.app.builder.deck;
    assert_eq!((deck.main.len(), deck.side.len(), deck.side.last()), (39, 15, Some(&id)));
    let mut w = opened(DESK, DeckSection::Main);
    press(&mut w, "viewer:do:group-g-extenders");
    assert_eq!(w.hands.app.builder.groups.groups.group_of(id), Some("g-extenders"));
    w.hands.dispatch(Input::Key("z", true, false, false));
    assert_ne!(w.hands.app.builder.groups.groups.group_of(id), Some("g-extenders"), "one step of undo");
    let mut w = opened(DESK, DeckSection::Main);
    press(&mut w, "viewer:do:copy-name");
    let name = w.hands.app.builder.cards.by_id(id).expect("the card").name.clone();
    assert!(matches!(&w.asked()[..], [Ask::Copy { text, .. }] if *text == name));
    let mut w = opened(DESK, DeckSection::Main);
    press(&mut w, "viewer:do:list-new");
    assert_eq!(w.hands.app.settings().card_lists[0].ids, [id.0]);
    let mut w = opened(DESK, DeckSection::Main);
    press(&mut w, "viewer:do:groups");
    assert!(w.hands.app.builder.groups_on);
}

#[test]
fn a_pool_card_opened_large_is_added_and_its_copies_are_stepped_without_closing_it() {
    let mut w = over(DESK);
    let row = w
        .hands
        .app
        .builder
        .results()
        .0
        .iter()
        .position(|c| c.id.0 == 900_000_016 || c.id.0 == 900_000_058)
        .expect("the card");
    let at = w.hands.middle(&format!("card:pool:{row}"));
    w.point(at);
    w.hands.dispatch(Input::Pressed(at.0, at.1, Button::Primary, false));
    w.hands.wait(700);
    w.hands.lay_out();
    assert!(w.hands.app.desk.viewing.is_some(), "held, it opens");
    w.hands.dispatch(Input::Released(at.0, at.1, Button::Primary));
    assert!(w.hands.app.desk.viewing.is_some(), "and the hand let go is not a press outside it");
    assert_eq!(does(&w)[..2], ["add", "add-side"]);
    let before = w.hands.main();
    press(&mut w, "viewer:copies:main:more");
    press(&mut w, "viewer:copies:main:more");
    press(&mut w, "viewer:copies:main:less");
    assert_eq!((w.hands.main(), w.hands.app.desk.viewing.is_some()), (before + 1, true));
    press(&mut w, "viewer:do:add");
    assert_eq!((w.hands.main(), w.hands.app.desk.viewing), (before + 2, None));
}

#[test]
fn a_press_outside_it_esc_and_its_cross_close_it_and_nothing_else_hears_them() {
    let deck = over(DESK).hands.app.builder.deck.clone();
    let mut w = opened(DESK, DeckSection::Main);
    w.click_at((6.0, 540.0), Button::Primary);
    assert_eq!(w.hands.app.desk.viewing, None);
    let mut w = opened(DESK, DeckSection::Main);
    w.key("escape");
    assert_eq!(w.hands.app.desk.viewing, None);
    assert!(w.hands.app.builder.selection.is_some(), "Esc puts away one thing");
    let mut w = opened(DESK, DeckSection::Main);
    // On its paper, and between its words, nothing closes.
    let r = w.hands.page.targets("scroll:viewer")[0].1;
    w.click_at((r[0] - 10.0, r[1] + 10.0), Button::Primary);
    assert!(w.hands.app.desk.viewing.is_some());
    w.key("delete");
    w.click("viewer:close");
    assert_eq!((w.hands.app.desk.viewing, &w.hands.app.builder.deck), (None, &deck));
}

#[test]
fn a_card_filed_under_a_kind_searches_the_pool_by_it() {
    let mut w = opened(DESK, DeckSection::Main);
    press(&mut w, "viewer:race");
    assert_eq!(w.hands.app.builder.filter.races, ["Spellcaster"]);
    // A Spell's is its property, which the filters keep apart from the monsters' types.
    let state = &w.hands.app.builder;
    let own = |id: &CardId| state.cards.by_id(*id).filter(|c| c.category() == CardCategory::Spell).cloned();
    let spell = state.deck.main.iter().find_map(own).expect("a Spell in the deck");
    w.hands.app.desk.viewing = Some(spell.id);
    w.hands.lay_out();
    press(&mut w, "viewer:race");
    let filter = &w.hands.app.builder.filter;
    assert_eq!((filter.races.len(), filter.properties.clone()), (0, vec![spell.race.clone().expect("its property")]));
    assert!(filter.matches(&spell));
}

#[test]
fn on_a_window_standing_up_the_words_come_first_and_the_picture_has_the_rest() {
    let mut w = over(PHONE);
    let at = w.hands.middle("card:main:0");
    w.hands.tap(at);
    w.hands.wait(600);
    w.hands.lay_out();
    let id = w.hands.app.desk.viewing.expect("a tap opens it");
    let desc = w.hands.app.builder.cards.by_id(id).expect("the card").description.clone();
    let readings = w.hands.page.readings();
    let words = readings.iter().find(|r| r.value == desc).expect("its words").bounds;
    assert!(words.y + words.height <= 2400, "every word is in sight before a scroll: {words:?}");
    let closes = w.at(viewer::CLOSE);
    assert!(closes.1 < 2400.0);
    assert!(w.has("viewer:do:remove"));
    assert!(w.hands.shell.back(&mut w.hands.app) && w.hands.app.desk.viewing.is_none(), "Back closes it");
}

#[test]
fn a_question_is_written_counted_and_kept_with_the_deck() {
    let mut w = over(DESK);
    w.click("deck:groups");
    let steps = w.hands.app.builder.history.undo.len();
    let what = "Ask what an opening hand must hold";
    assert!(w.mentions(what), "with none, what one is for");
    w.click(questions::NEW);
    assert!(w.says("A new question") && w.says("Ask something to see what it comes out at."));
    assert_eq!(w.why_not("goal:save").as_deref(), Some("Ask something of a group, or write a condition"));
    w.click("goal:name");
    w.typed("Opens");
    w.click("goal:ask:0:1");
    assert!(w.mentions("% going first"), "{:?}", w.said());
    w.click("goal:condition");
    w.typed("nothing at all >> 3");
    assert!(w.why_not("goal:save").is_some_and(|why| !why.is_empty()), "a condition that does not read cannot be kept");
    w.hands.dispatch(Input::Query(""));
    w.click("goal:save");
    let goals = &w.hands.app.builder.groups.goals;
    assert_eq!((goals.len(), goals[0].name.as_str(), goals[0].asks.len()), (1, "Opens", 1));
    assert_eq!(w.hands.app.builder.history.undo.len(), steps + 1);
    assert!(!w.mentions(what));
    let line = w.said().into_iter().find(|said| said.starts_with("Opens ")).expect("on the deck's row");
    assert!(line.contains(" \u{b7} "), "{line}");
    let id = format!("question:{}", goals[0].id);
    w.click(&id);
    assert!(w.says("Edit the question"));
    w.click("goal:delete");
    assert!(w.hands.app.builder.groups.goals.is_empty());
    w.hands.dispatch(Input::Key("z", true, false, false));
    assert_eq!(w.hands.app.builder.groups.goals.len(), 1, "and undone");
}

/// The side column's card scrolled down until `seen`.
fn down_the_column(w: &mut Window, seen: impl Fn(&Window) -> bool) {
    let b = w.hands.page.targets("scroll:column-card")[0].1;
    w.point((b[0] + 4.0, b[1] + 100.0));
    for _ in 0..40 {
        if seen(w) {
            return;
        }
        w.hands.dispatch(Input::Wheel(Wheel { notches: 1.0, shift: false, system: WheelSystem::Linux, lines: 3.0 }));
        w.hands.lay_out();
    }
    panic!("never in sight: {:?}", w.said());
}

#[test]
fn an_edit_says_how_far_it_moved_a_question_and_a_card_what_a_copy_more_would() {
    let mut w = over(DESK);
    w.click("deck:groups");
    w.click(questions::NEW);
    w.click("goal:condition");
    w.typed("\"Made-up Lantern\">=1");
    w.click("goal:save");
    let id = w.hands.app.builder.deck.main[0];
    w.hands.app.builder.selection = Some(Selection::InDeck(id, DeckSection::Main, 0));
    w.key("delete");
    w.settled();
    // What it came to as it was written is what the first edit after it is measured from (B602).
    assert!(w.said().iter().any(|said| said.starts_with('\u{2212}') && said.contains('.')));
    w.hands.app.builder.selection = Some(Selection::InDeck(id, DeckSection::Main, 3));
    w.key("delete");
    w.settled();
    let moved = w.said().into_iter().find(|said| said.starts_with('\u{2212}') && said.contains('.'));
    assert!(moved.is_some(), "{:?}", &w.said()[90..]);
    w.click("deck:groups");
    // As Kotlin has it: beside the last copy of a card a question names, the question is not there at all.
    let other = w.hands.app.builder.deck.main[0];
    w.hands.app.builder.selection = Some(Selection::InDeck(other, DeckSection::Main, 0));
    w.settled();
    down_the_column(&mut w, |w| w.says("+1") && w.mentions("in a Main Deck of 38"));
}

/// The groups alone in the side column, where the window has no width for the card under them: they went the way of the card (B1379).
#[test]
fn the_groups_alone_in_the_column_are_scrolled_to_what_the_window_has_no_room_for() {
    let mut met = 0;
    for width in (900..1_700).step_by(100) {
        let mut w = over((Form::Desk, (width, 300), 1.0));
        w.click("deck:groups");
        w.settled();
        let there = |w: &Window, name: &str| w.hands.page.targets(name).first().map(|(_, r)| *r);
        let (Some(b), None) = (there(&w, "scroll:column-groups"), there(&w, "scroll:column-card")) else { continue };
        met += 1;
        w.point((b[0] + 4.0, b[1] + 100.0));
        w.hands.dispatch(Input::Wheel(Wheel { notches: 1.0, shift: false, system: WheelSystem::Linux, lines: 3.0 }));
        assert!(w.hands.app.scrolls.get("scroll:column-groups").is_some_and(|by| *by > 0.0), "{width}");
    }
    assert!(met > 0, "no window has the groups alone");
}

#[test]
fn the_side_columns_card_is_scrolled_to_what_the_window_has_no_room_for() {
    let mut w = over((Form::Desk, (1920, 700), 1.0));
    let id = w.hands.app.builder.deck.main[0];
    w.hands.app.builder.selection = Some(Selection::InDeck(id, DeckSection::Main, 0));
    w.settled();
    let sight = |w: &Window| w.hands.page.press_at("inspect:like").is_some_and(|r| r[3] > r[1]);
    assert!(!sight(&w), "under the fold");
    down_the_column(&mut w, sight);
}

fn undone(w: &mut Window) {
    w.hands.dispatch(Input::Key("z", true, false, false));
    w.settled();
}

#[test]
fn a_question_s_condition_is_written_a_group_at_a_time_and_cancel_keeps_nothing() {
    let mut w = over(DESK);
    w.click("deck:groups");
    w.click(questions::NEW);
    w.click("goal:name");
    w.typed("  Opens  ");
    w.click("goal:add:0");
    w.click("goal:condition");
    w.typed("  ");
    w.click("goal:add:1");
    let names: Vec<String> = w.hands.app.builder.groups.groups.ordered().into_iter().map(|g| g.name.clone()).collect();
    w.click("goal:save");
    let goal = w.hands.app.builder.groups.goals[0].clone();
    assert_eq!(goal.name, "Opens");
    assert_eq!(goal.condition, format!("\"{}\">=1 & \"{}\">=1", names[0], names[1]));
    let id = format!("question:{}", goal.id);
    // The cards in no group are the last that can be asked of.
    w.click(&id);
    assert!(w.has(&format!("goal:ask:{}:4", names.len())) && !w.has(&format!("goal:ask:{}:0", names.len() + 1)));
    w.click(&format!("goal:ask:{}:1", names.len()));
    w.click("goal:cancel");
    assert!(w.hands.app.top_dialog().is_none());
    assert_eq!(w.hands.app.builder.groups.goals, std::slice::from_ref(&goal), "cancelled, it is as it was");
    w.click(&id);
    w.click(&format!("goal:ask:{}:1", names.len()));
    w.click("goal:save");
    assert_eq!(w.hands.app.builder.groups.goals.len(), 1, "saved in its own place");
    assert_eq!(w.hands.app.builder.groups.goals[0].asks.len(), 1);
    undone(&mut w);
    assert_eq!(w.hands.app.builder.groups.goals, [goal]);
}

#[test]
fn the_deck_s_row_says_the_first_question_that_reads_and_an_unread_one_is_a_dash() {
    let mut w = over(DESK);
    w.click("deck:groups");
    let ask = |w: &mut Window, id: &str, name: &str, condition: &str| {
        let goal = HandGoal { name: name.into(), condition: condition.into(), ..HandGoal::blank(id) };
        w.hands.app.builder.ask(&goal);
        w.settled();
    };
    ask(&mut w, "q1", "Broken", "\"Nobody\">=1");
    assert!(w.says("\u{2013}") && !w.said().iter().any(|s| s.starts_with("Broken ")), "{:?}", w.said());
    // Forty cards with three of one: 33.8 % in five, 39.4 % in six.
    let main = &mut w.hands.app.builder.deck.main;
    let one = main[0];
    main.retain(|id| *id != one);
    main.truncate(37);
    let filler = main[0];
    main.resize(37, filler);
    main.extend([one; 3]);
    let name = w.hands.app.builder.cards.by_id(one).expect("the card").name.clone();
    ask(&mut w, "q2", " ", &format!("\"{name}\">=1"));
    assert!(w.said().iter().any(|s| s.starts_with("Question 34 \u{b7} 39")), "{:?}", w.said());
    // An Extra Deck card is in no opening hand.
    let extra = w.hands.app.builder.deck.extra[0];
    let beside = |w: &mut Window, id, at| {
        w.hands.app.builder.groups_on = false;
        w.hands.app.builder.selection = Some(Selection::InDeck(id, at, 0));
        w.hands.size.1 = 2400;
        w.settled();
        w.mentions("in a Main Deck of 40")
    };
    assert!(!beside(&mut w, extra, DeckSection::Extra));
    assert!(beside(&mut w, one, DeckSection::Main), "{:?}", w.said());
}

#[test]
fn a_group_gone_takes_what_a_question_asks_of_it_and_undo_brings_both_back() {
    let mut w = over(DESK);
    w.click("deck:groups");
    let first = w.hands.app.builder.groups.groups.ordered()[0].id.clone();
    let goal = HandGoal::blank("q").with(&first, Asks::AtLeast1);
    w.hands.app.builder.ask(&goal);
    let id = w.hands.app.builder.deck.main[0];
    let steps = w.hands.app.builder.history.undo.len();
    let of = w.hands.app.builder.groups.groups.group_of(id).map(str::to_string);
    w.hands.app.builder.assign_card_to_group(id, of.as_deref());
    assert_eq!(w.hands.app.builder.history.undo.len(), steps, "a card in its own group already is no step");
    w.hands.app.builder.assign_card_to_group(id, None);
    assert_eq!(w.hands.app.builder.history.undo.len(), steps + 1);
    assert_eq!(w.hands.app.builder.groups.goals, [goal]);
    undone(&mut w);
    assert_eq!(w.hands.app.builder.groups.groups.group_of(id).map(str::to_string), of);
}

#[test]
fn a_new_question_names_every_group_with_the_largest_letters() {
    for letters in [1.0, 2.0] {
        let mut w = over(PHONE);
        w.hands.app.font_scale = letters;
        questions::write(&mut w.hands.app, None);
        w.settled();
        let groups = w.hands.app.builder.groups.groups.groups.clone();
        assert!(!groups.is_empty());
        let kit = w.hands.kit.clone().with_text(w.hands.app.text_scale());
        for group in groups {
            let read = w.hands.page.readings().into_iter().filter(|r| r.value == group.name);
            let widest = read.map(|r| r.exact[2] - r.exact[0]).fold(0.0, f32::max);
            let asked = kit.width_of(&group.name, Role::Text) as f32;
            assert!(widest + 1.0 >= asked, "x{letters}: {} has {widest} of {asked}", group.name);
        }
    }
}

#[test]
fn a_question_open_is_counted_again_when_the_deck_is_edited_under_it() {
    let mut w = over(DESK);
    w.click("deck:groups");
    w.click(questions::NEW);
    w.click("goal:ask:0:1");
    let odds = |w: &Window| w.said().into_iter().find(|said| said.contains("% going first")).expect("its odds");
    let before = odds(&w);
    // As the phone's window edits it, the question open here.
    let group = w.hands.app.builder.groups.groups.ordered()[0].id.clone();
    let of = w.hands.app.builder.groups.groups.clone();
    w.hands.app.builder.deck.main.retain(|id| of.group_of(*id) != Some(group.as_str()));
    w.hands.lay_out();
    assert_ne!(odds(&w), before);
    assert!(odds(&w).starts_with('0'), "{}", odds(&w));
}

/// A card's words are picked out by dragging, beside the deck and opened large; what was picked out on the page waits while
/// something is over it, and another card's words were never picked out.
#[test]
fn a_cards_words_are_picked_out_by_dragging() {
    let mut w = over(DESK);
    let ids = w.hands.app.builder.deck.main.clone();
    let words = |w: &Window, at: usize| w.hands.app.builder.cards.by_id(ids[at]).expect("one").description.clone();
    let (first, last) = (words(&w, 0), words(&w, ids.len() - 1));
    assert!(first != last && !first.is_empty() && !last.is_empty());
    let read = |w: &mut Window, at: usize| {
        w.hands.dispatch(Input::Left);
        w.hands.app.builder.selection = Some(Selection::InDeck(ids[at], DeckSection::Main, at));
        w.settled();
    };
    read(&mut w, 0);
    assert_eq!(w.drags(&first).as_deref(), Some(&*first));
    // A dialog over it has the keys: its own words are what is copied there.
    updates::offer(&mut w.hands.app, newer("One line."));
    w.settled();
    assert_eq!(w.copies(), None, "what is under it is not copied");
    assert_eq!(w.drags("One line.").as_deref(), Some("One line."));
    w.click("update:later");
    // Opened large, its words are its own there too.
    for at in [DESK, PHONE] {
        let mut w = opened(at, DeckSection::Main);
        assert_eq!(w.drags(&first).as_deref(), Some(&*first));
        w.key("escape");
        w.settled();
        assert_eq!(w.copies(), None, "closed, they are gone with it");
    }
    // Something written in over them leaves them as they are, and they go with their page.
    let mut w = over(DESK);
    read(&mut w, 0);
    w.drags(&first);
    w.hands.dispatch(Input::Key("k", true, false, false));
    w.typed("lantern");
    assert!(w.hands.app.palette.is_some());
    assert_eq!(w.copies(), None, "nothing is chosen in the palette");
    w.hands.dispatch(Input::Key("k", true, false, false));
    w.settled();
    assert!(w.hands.app.palette.is_none());
    assert_eq!(w.copies().as_deref(), Some(&*first));
    w.go(PageId::Decks);
    assert_eq!(w.copies(), None, "out of sight, they are not copied");
    let mut w = over(DESK);
    read(&mut w, 0);
    w.drags(&first);
    let plain = w.hands.app.builder.selection;
    read(&mut w, ids.len() - 1);
    assert!(w.hands.app.builder.selection != plain && w.says(&last));
    assert_eq!(w.drags(&last).as_deref(), Some(&*last));
}

/// A finger held still on them opens what a right-click does.
#[test]
fn a_finger_held_still_on_a_cards_words_offers_to_copy_them() {
    let mut w = opened(PHONE, DeckSection::Main);
    let id = w.hands.app.desk.viewing.expect("one");
    let words = w.hands.app.builder.cards.by_id(id).expect("one").description.clone();
    let at = w.hands.page.readings().into_iter().rev().find(|r| r.value == words).expect("its words").exact;
    w.hands.finger(0, FingerPhase::Down, (at[0] + 6.0, at[1] + 8.0));
    w.hands.wait(1_000);
    assert_eq!(w.menu(), ["Copy", "Select all"]);
}

fn newer(notes: &str) -> Update {
    let release = Release {
        version_name: "neue-rs-v9.0.0".into(),
        tag_name: "neue-rs-v9.0.0".into(),
        notes: notes.into(),
        html_url: "https://example.invalid/releases/9.0.0".into(),
        pre_release: true,
        assets: Vec::new(),
    };
    Update { version_name: "9.0.0".into(), release, installer: None }
}

/// Its art alone, a card is drawn several times the window's size, for the art to cover it. Held to the window's size it stood
/// above it, and on a desk the page was empty (B880, `ShowcaseTest.kt`).
#[test]
fn a_cards_art_alone_covers_the_window_whatever_its_shape() {
    let upright = (Form::Phone { tall: true }, (1080, 2400), 2.625);
    let lying = (Form::Phone { tall: false }, (2400, 1080), 2.625);
    for at in [(Form::Desk, (1920, 1080), 1.0), upright, lying] {
        let mut w = over(at);
        let id = w.hands.app.builder.deck.main[0];
        let card = w.hands.app.builder.cards.by_id(id).expect("in the pool").clone();
        showcase::open(&mut w.hands.app, &card);
        w.hands.wait(400);
        w.settled();
        w.click("showcase:art");
        let (wide, high) = w.hands.size;
        let mut surface = skia_safe::surfaces::raster_n32_premul((wide, high)).expect("a surface");
        w.hands.page.paint(surface.canvas());
        // It stands in the other look, on that look's paper.
        let paper = tokens().colors(Look::Dark, false).paper;
        let pixels = surface.peek_pixels().expect("its pixels");
        // Under the controls in the corner, which stand on paper.
        let points = (1..10).flat_map(|i| (2..10).map(move |j| (wide * i / 10, high * j / 10)));
        let bare: Vec<_> = points.filter(|at| pixels.get_color(*at) == paper).collect();
        assert_eq!(bare, Vec::new(), "nothing of the card there, of {wide} by {high}");
    }
}
