//! The Prep page pressed as a window presses it, over the made-up web and practice of [`common::demo`]: every field, choice,
//! menu and action does what Kotlin's does (`PrepPage.kt`, `EventOddsView.kt`, `LedgerViews.kt`, `MistakeDrills.kt`), and what
//! is typed is kept as Kotlin keeps it.

use neue_pages_common as common;

use common::demo;
use common::window::Window;
use neue_core::deck::deck_groups_codec::StoredGroups;
use neue_core::kotlinx;
use neue_core::model::deck::Deck;
use neue_core::siding::deck_siding::{SidePlan, Turn};
use neue_core::stored::generated::{PrepDoc, PrepEvent, TestGame};
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input, Wheel, WheelSystem};
use neue_pages::fingers::FingerPhase;
use neue_pages::menus::Ask;
use neue_pages::pages::duel::Duels;
use neue_pages::prep::{self, Prep, Tab};
use neue_pages::shell::{Notes, PageId};
use neue_pages::webs::{self, Webs};

const DAY: i64 = 86_400_000;

fn doc(window: &Window) -> PrepDoc {
    window.hands.app.held::<Prep>().expect("Prep").doc().clone()
}

fn event(window: &Window) -> PrepEvent {
    window.hands.app.held::<Prep>().expect("Prep").active().cloned().expect("an event")
}

/// The document as the library keeps it.
fn kept(window: &Window) -> PrepDoc {
    neue_store::prefs::prep(window.hands.app.library.as_deref().expect("a library")).expect("read").value
}

fn ready(mut window: Window, tab: Tab) -> Window {
    demo::prep(&mut window.hands.app);
    window.hands.app.with(|prep: &mut Prep, _| prep.tab = tab);
    window.go(PageId::Prep);
    window
}

/// The demo's event on a tall window, so a whole tab is in sight.
fn on(tab: Tab) -> Window {
    ready(Window::over(Form::Desk, (1920, 2400), 1.0, PageId::Builder), tab)
}

fn phone(tab: Tab) -> Window {
    ready(Window::over(Form::Phone { tall: true }, (1080, 9000), 2.625, PageId::Builder), tab)
}

fn says(window: &Window, words: &str) {
    assert!(window.mentions(words), "{words:?} is not in {:#?}", window.said());
}

fn never(window: &Window, words: &str) {
    assert!(!window.mentions(words), "{words:?} is in {:#?}", window.said());
}

/// What the field called `name` holds, written over with `words`.
fn write(window: &mut Window, name: &str, words: &str) {
    window.click(name);
    window.hands.dispatch(Input::Query(words));
    window.hands.lay_out();
}

/// What a field says, by its box.
fn field(window: &Window, name: &str) -> String {
    let [left, top, right, foot] = window.hands.page.press_at(name).unwrap_or_else(|| panic!("no {name}"));
    let inside = |r: &[f32; 4]| r[0] >= left - 1.0 && r[1] >= top - 1.0 && r[2] <= right + 1.0 && r[3] <= foot + 1.0;
    let found =
        window.hands.page.readings().into_iter().filter(|r| r.property == neue_kit::layout::Property::EditableText);
    found.filter(|r| inside(&r.exact)).map(|r| r.value).next().unwrap_or_else(|| panic!("{name} is no field"))
}

fn note(window: &Window) -> String {
    window.hands.app.notes.said().map(|n| n.words().to_string()).unwrap_or_default()
}

fn tab(window: &mut Window, at: usize) {
    window.click(&format!("prep:tab:{at}"));
}

// ---- the page and its events -------------------------------------------------------------------------------------------

#[test]
fn an_empty_page_offers_a_first_event_a_fortnight_out_on_the_web_in_view() {
    let mut window = Window::desk(PageId::Prep);
    window.is_set(&[("T", "No event yet."), ("tm", "New event")]);
    says(&window, "Add the event you are preparing for: its date, its size and the field you expect.");
    window.hands.app.with(|prep: &mut Prep, _| prep.clock = || demo::PICTURED);
    window.click("prep:new");
    let made = event(&window);
    let id = made.id.clone();
    assert!(id.starts_with("ev-") && id.split('-').count() == 3, "{id}");
    // The clock's own digits, in base 36: 1,797,300,000,000.
    assert_eq!(id.split('-').nth(1), Some("mxz7w4w0"));
    assert_eq!((made.name.as_str(), made.date.as_str(), made.tier), ("New event", "2027-01-05", 1));
    assert_eq!((made.web_id, made.deck_id), (Some(window.web().id), Some(window.ids()[0].clone())), "the starred deck");
    says(
        &window,
        "2027-01-05 \u{b7} in 14 days \u{b7} Tier 1 \u{b7} field: Winter Regional \u{b7} deck: Lantern Parade",
    );
    assert_eq!(kept(&window), doc(&window), "a click is written at once");
}

#[test]
fn a_new_event_with_no_web_is_the_builder_s_deck() {
    let mut window = Window::bare(Form::Desk, (1920, 1080), 1.0);
    window.keep("own", "One of mine", &[0, 1], None);
    window.hands.app.builder.deck_id = Some("own".to_string());
    window.go(PageId::Prep);
    window.click("prep:new");
    assert_eq!((event(&window).web_id, event(&window).deck_id.as_deref()), (None, Some("own")));
    says(&window, "deck: One of mine");
    never(&window, "field:");
}

#[test]
fn the_events_down_the_left_say_how_far_off_they_are_and_a_press_opens_one() {
    let mut window = on(Tab::Practice);
    let mut doc = doc(&window);
    let other = |id: &str, name: &str, date: &str| -> PrepEvent {
        PrepEvent {
            name: name.into(),
            date: date.into(),
            ..kotlinx::constant(&format!(r#"{{"id":"{id}","name":"","date":""}}"#))
        }
    };
    doc.events.extend([
        other("a", "Locals", "2026-12-23"),
        other("b", " ", "2026-12-21"),
        other("c", "Tonight", "2026-12-22"),
        other("d", "Some day", "soon"),
    ]);
    window.prepare(doc);
    window.settled();
    window.is_set(&[
        ("l", "Events"),
        ("t", "Regional Qualifier"),
        ("l", "12 days"),
        ("tq", "Locals"),
        ("lq", "1 day"),
        ("tq", "Untitled event"),
        ("lq", "past"),
        ("lq", "0 days"),
        ("tq", "Some day"),
    ]);
    window.click("prep:event:b");
    assert_eq!(kept(&window).active.as_deref(), Some("b"));
    assert!(
        window.says("2026-12-21 \u{b7} yesterday \u{b7} Tier 1") || window.mentions("2026-12-21 \u{b7}"),
        "{:?}",
        window.said()
    );
    // The bar says it, with the tabs after it.
    let bar: Vec<String> = window.said().into_iter().take(9).collect();
    assert!(bar.contains(&"Untitled event".to_string()) && bar.contains(&"The day".to_string()), "{bar:?}");
}

#[test]
fn on_a_phone_the_events_are_a_line_and_the_tabs_stand_on_the_page() {
    let mut window = phone(Tab::Plan);
    window.is_set(&[("tm", "Regional Qualifier"), ("T", "Regional Qualifier"), ("tm", "Plan"), ("tq", "The day")]);
    never(&window, "Events");
    window.tap("prep:new");
    assert_eq!((doc(&window).events.len(), event(&window).name.as_str()), (2, "New event"), "and it is the one open");
    window.tap("prep:event:ev-demo");
    assert_eq!(event(&window).id, "ev-demo");
    window.tap("prep:tab:4");
    says(&window, "Bring and do");
    let at = |name: &str| window.hands.page.press_at(name).expect("there");
    assert!((at("prep:tab:0")[0] - 42.0).abs() < 1.0 && (at("prep:event:ev-demo")[0] - 21.0).abs() < 1.0, "flush");
}

#[test]
fn the_tab_is_kept_while_another_page_is_looked_at_and_what_was_chosen_on_it_is_not() {
    let mut window = on(Tab::Practice);
    window.click("prep:foe:1");
    window.click("prep:turn:1");
    window.go(PageId::Builder);
    window.go(PageId::Prep);
    assert_eq!(window.why_not("prep:result:0").as_deref(), Some("Choose who it was against"));
    window.is_set(&[("tm", "Practice"), ("tm", "Going first"), ("tq", "Going second")]);
}

// ---- Plan --------------------------------------------------------------------------------------------------------------

#[test]
fn every_field_of_the_event_is_kept_as_it_is_typed_and_written_a_moment_later() {
    let mut window = on(Tab::Plan);
    window.click("prep:in:name");
    window.typed(" North");
    assert_eq!(event(&window).name, "Regional Qualifier North");
    assert_eq!(kept(&window).events[0].name, "Regional Qualifier", "not yet");
    assert!(prep::typed(&mut window.hands.app) && !prep::typed(&mut window.hands.app), "the window is told once");
    window.typed("!");
    assert!(prep::typed(&mut window.hands.app), "and again after another key");
    assert!(prep::keep(&mut window.hands.app));
    assert_eq!(kept(&window).events[0].name, "Regional Qualifier North!");
    assert!(!prep::keep(&mut window.hands.app), "once");
    write(&mut window, "prep:in:date", " 2027-01-09 ");
    assert_eq!((event(&window).date.as_str(), field(&window, "prep:in:date").as_str()), ("2027-01-09", "2027-01-09"));
    says(&window, "in 18 days");
    // As people write it, and its spaces with it: it is a day as its year is whole.
    write(&mut window, "prep:in:date", "23 January");
    assert_eq!(field(&window, "prep:in:date"), "23 January");
    for said in ["23 January 2027", "January 23, 2027", "23/01/2027"] {
        write(&mut window, "prep:in:date", said);
        assert_eq!(
            (event(&window).date.as_str(), field(&window, "prep:in:date").as_str()),
            ("2027-01-23", "2027-01-23")
        );
    }
    write(&mut window, "prep:in:date", "3/4/2027");
    says(&window, "day or month first? Write the month's name");
    write(&mut window, "prep:in:date", "2027-01");
    says(&window, "not a date yet: as in 23 January 2027");
    says(&window, "Give the event a date to count down to.");
    write(&mut window, "prep:in:players", "a12x3456789");
    assert_eq!((event(&window).attendance, field(&window, "prep:in:players").as_str()), (12_345, "12345"));
    write(&mut window, "prep:in:players", "none");
    assert_eq!((event(&window).attendance, field(&window, "prep:in:players").as_str()), (0, ""));
    says(&window, "Say how many players to expect, and the rounds and the record the cut needs follow.");
    says(&window, "Give the expected players for the chance of making the cut.");
    write(&mut window, "prep:in:rest", "250");
    write(&mut window, "prep:in:rest-win", "7");
    assert_eq!((event(&window).other_share, event(&window).other_win), (100, 7));
    says(&window, "100% of the room is decks you have not named, at 7%.");
    write(&mut window, "prep:in:rest", "");
    write(&mut window, "prep:in:rest-win", "");
    assert_eq!((event(&window).other_share, event(&window).other_win), (0, 50), "even, said or not");
    assert_eq!((field(&window, "prep:in:rest"), field(&window, "prep:in:rest-win")), (String::new(), "50".into()));
    never(&window, "of the room is decks");
    write(&mut window, "prep:in:due", " 2027-01-01 at noon");
    write(&mut window, "prep:in:check-in", " noon ");
    assert_eq!(
        (event(&window).deadline.as_deref(), event(&window).check_in.as_deref()),
        (Some("2027-01-01 at noon"), Some(" noon ")),
        "a space stays for the word after it (B775)"
    );
    write(&mut window, "prep:in:due", " ");
    write(&mut window, "prep:in:check-in", " ");
    assert_eq!((event(&window).deadline, event(&window).check_in), (None, None));
    window.click("prep:in:notes");
    window.typed("Bring");
    window.key("enter");
    window.typed("dice");
    assert_eq!(event(&window).notes, "Bring\ndice");
    // Enter ends a line of one, and Escape lets go of the field and no more.
    window.click("prep:in:name");
    window.key("enter");
    window.typed("x");
    window.click("prep:in:name");
    window.key("escape");
    window.typed("x");
    window.click("prep:in:name");
    window.click_at((1_900.0, 2_390.0), Button::Primary);
    window.typed("x");
    assert_eq!(event(&window).name, "Regional Qualifier North!");
}

#[test]
fn an_empty_event_s_fields_say_what_they_want() {
    let mut window = Window::over(Form::Desk, (1920, 2400), 1.0, PageId::Prep);
    window.click("prep:new");
    // The name it is given is written over from the start, so clearing it takes a name typed and taken away.
    write(&mut window, "prep:in:name", "x");
    for name in ["name", "date"] {
        write(&mut window, &format!("prep:in:{name}"), "");
    }
    // The keys put down, so no caret stands on what is read.
    window.key("escape");
    window.is_set(&[
        ("tq", "Regional, YCS, locals\u{2026}"),
        ("tq", "Such as 23 January 2027"),
        ("tq", "How many are expected"),
        ("tq", "0"),
        ("tq", "Friday at midnight"),
        ("tq", "Saturday 9:00, closes 9:45"),
        ("tq", "The venue, the prize support, who you are going with."),
        ("lq", "not required at Tier 1"),
        ("lq", "55% of the room not said yet"),
        ("lq", "Konami's"),
        ("tq", "Its games stay in the log."),
    ]);
    says(&window, "Untitled event");
}

#[test]
fn the_choices_of_the_event_are_each_a_press() {
    let mut window = on(Tab::Plan);
    for (at, tier) in [(0, 1), (3, 4), (2, 3)] {
        window.click(&format!("prep:tier:{at}"));
        assert_eq!(event(&window).tier, tier);
    }
    window.is_set(&[("tm", "3 \u{b7} YCS"), ("tq", "2 \u{b7} Regional")]);
    for (at, method) in [(1, "NEURON"), (2, "ONLINE"), (0, "PAPER")] {
        window.click(&format!("prep:method:{at}"));
        assert_eq!(event(&window).decklist, method);
    }
    never(&window, "A match too long for the round counts as the loss it is.");
    window.click("prep:clock:1");
    assert!(event(&window).count_time);
    says(&window, "A match too long for the round counts as the loss it is.");
    window.click("prep:clock:0");
    assert!(!event(&window).count_time);
    window.is_set(&[("tm", "Leave the clock out"), ("tq", "Count long matches as losses")]);
}

#[test]
fn the_field_and_the_deck_are_chosen_from_menus_the_web_s_own_deck_first() {
    let mut window = on(Tab::Plan);
    window.keep("z", "aardvark", &[0], None);
    let ids = window.ids();
    window.click("prep:deck");
    let named = |i: usize| window.deck(&ids[i]).entry.name;
    let rows = [
        "None".to_string(),
        "Lantern Parade \u{b7} yours".into(),
        format!("{} \u{b7} yours", named(3)),
        "aardvark".into(),
        "Glass Heron".into(),
        "Marsh Choir".into(),
        "Quiet Harbour".into(),
    ];
    assert_eq!((window.menu(), window.chosen()), (rows.to_vec(), vec![rows[1].clone()]));
    window.click("menu:prepdeck:z");
    window.settled();
    assert_eq!(event(&window).deck_id.as_deref(), Some("z"));
    window.is_set(&[("t", "aardvark\u{2026}")]);
    window.click("prep:field");
    assert_eq!(
        (window.menu(), window.chosen()),
        (vec!["None".into(), "Winter Regional".into()], vec!["Winter Regional".to_string()])
    );
    let web = window.web().id;
    window.click("menu:prepfield:none");
    window.settled();
    assert_eq!((event(&window).web_id, event(&window).deck_id.as_deref()), (None, Some("z")), "the deck stays");
    says(&window, "Give each deck of the field its share, and the match win to expect against it stands here");
    window.click("prep:field");
    assert_eq!(window.chosen(), ["None"]);
    window.click(&format!("menu:prepfield:{web}"));
    window.settled();
    assert_eq!(
        (event(&window).web_id, event(&window).deck_id),
        (Some(web), Some(ids[0].clone())),
        "and its starred deck"
    );
    window.click("prep:deck");
    window.click("menu:prepdeck:none");
    window.settled();
    assert_eq!(event(&window).deck_id, None);
    says(&window, "Choose your deck, and it is checked here: its legality on the day and every siding plan.");
    never(&window, "deck: ");
}

#[test]
fn an_event_goes_and_its_games_stay() {
    let mut window = on(Tab::Plan);
    let games = doc(&window).games.len();
    window.click("prep:remove");
    assert_eq!((kept(&window).events.len(), kept(&window).games.len()), (0, games));
    says(&window, "No event yet.");
}

#[test]
fn the_room_nobody_has_said_is_everyone_elses_in_one_press() {
    let mut window = on(Tab::Plan);
    window.click("prep:everyone");
    assert_eq!((event(&window).other_share, event(&window).other_win), (55, 45));
    says(&window, "55% of the room is decks you have not named, at 45%.");
    assert!(!window.has("prep:everyone") && !window.mentions("is not said yet"));
}

#[test]
fn beside_the_form_stand_the_odds_the_days_left_and_the_policy() {
    let window = on(Tab::Plan);
    window.is_set(&[
        ("l", "Your odds at this event"),
        ("T", "54%"),
        ("t", "to win a match \u{b7} 33%\u{2013}71% \u{b7} 11 practice games"),
        ("t", "Top 8: 9% at this rate. 6-1 or better makes Top 8; some 5-2s make it on tie-breakers."),
        ("tq", "10% of the room is decks you have not named, at 45%."),
        ("tq", "45% of the room is not said yet, and is not counted."),
        ("t", "Count it as everyone else"),
        ("l", "Countdown"),
        ("t", "Settle the Main Deck"),
        ("lq", "2026-12-27"),
        ("l", "in 5 days"),
        ("tm", "7 rounds of Swiss, then Top 8."),
        ("t", "6-1 or better makes Top 8; some 5-2s make it on tie-breakers."),
        ("tq", "KDE-US Tournament Policy v2.5. The event's own documents outrank it."),
    ]);
    says(
        &window,
        "Practise to know your chances. These tell you the most: 5 Game 1s going first against Lantern Parade.",
    );
    says(&window, "At 50 minutes the match is over");
    // The day the days are counted from is the app's clock's.
    let form = window.at("prep:in:name").0;
    let odds = window.hands.page.readings().into_iter().find(|r| r.value == "Countdown").expect("there").exact[0];
    assert!(form < 1_000.0 && odds > 1_050.0, "side by side: {form} {odds}");
}

#[test]
fn a_big_event_takes_two_days_and_one_gone_by_is_quiet() {
    let mut window = on(Tab::Plan);
    write(&mut window, "prep:in:players", "2000");
    window.click("prep:tier:2");
    says(&window, " on Day 1, ");
    write(&mut window, "prep:in:date", "2026-12-21");
    window.is_set(&[("tq", "Regional Qualifier North")].map(|_| ("tq", "Settle the Main Deck")));
    let set = window.set();
    assert!(
        set.iter().any(|s| s.starts_with("lq 8 days ago") || s.starts_with("lq ") && s.contains("ago")),
        "{set:#?}"
    );
}

#[test]
fn one_game_is_one_game_and_none_need_no_shares() {
    let mut window = on(Tab::Plan);
    let mut doc = doc(&window);
    doc.games.truncate(1);
    window.prepare(doc.clone());
    window.settled();
    says(&window, "\u{b7} 1 practice game");
    never(&window, "1 practice games");
    doc.events[0].other_share = 0;
    window.prepare(doc);
    window.settled();
    never(&window, "of the room is decks");
}

#[test]
fn a_reading_of_ai_s_code_stands_beside_the_odds_said_to_be_no_part_of_them() {
    let mut window = on(Tab::Plan);
    let deck = window.ids()[0].clone();
    never(&window, "Readings of Ai's code");
    let root = window.hands.app.folder.clone().expect("a folder");
    let dir = format!("ai/{}", neue_core::ai::code::code_reading::dir(&deck));
    root.create_dir(&dir).expect("made");
    // By their names, whatever their files are called.
    for (file, name) in [("1", "zeta"), ("2", "alpha")] {
        let text = format!(r#"{{"name":"{name}","version":1,"code":"{name}#1","summary":"","classes":{{"a":"one"}}}}"#);
        root.write(&format!("{dir}/{file}.json"), text.as_bytes()).expect("kept");
    }
    root.write(&format!("{dir}/broken.json"), b"{").expect("kept");
    window.settled();
    window.is_set(&[("l", "Readings of Ai's code \u{b7} not part of your odds")]);
    let said = window.said();
    let at = |name: &str| said.iter().position(|s| s.contains(name)).unwrap_or_else(|| panic!("{name}: {said:?}"));
    assert!(at("alpha") < at("zeta"));
}

#[test]
fn whether_the_deck_is_ready_is_said_line_by_line() {
    let mut window = on(Tab::Plan);
    window.is_set(&[
        ("l", "Ready to register"),
        ("l", "Done"),
        ("t", "The deck is legal"),
        ("l", "Not yet"),
        ("tm", "Plans that are not card for card"),
        ("l", "To do"),
        ("t", "A decklist is required"),
    ]);
    says(&window, "Checked in ");
    // Genesys goes by no list, and says the day.
    window.hands.app.update_settings(|s| s.genesys = true);
    window.settled();
    says(&window, "Checked in Genesys, 100 points on 3 Jan 2027.");
    // With no day there is nothing to check it on but the pool's own list.
    write(&mut window, "prep:in:date", "soon");
    says(&window, "Checked against the Forbidden & Limited List the card pool knows today; the list in force");
    let id = window.ids()[0].clone();
    window.hands.app.with(|webs: &mut Webs, app| {
        let none = neue_core::siding::deck_siding::DeckSiding::default();
        webs.save_siding(app, &id, &none).expect("kept");
        webs.reread(app);
    });
    window.settled();
    says(&window, "No siding plans yet");
}

/// With no card pool every card of the deck was an issue of its own, and the deck "not legal" (B1014).
#[test]
fn a_deck_whose_cards_have_not_come_is_not_said_to_fail() {
    let mut window = on(Tab::Plan);
    let empty = neue_core::search::card_index::CardIndex::build(Vec::new());
    window.hands.app.builder.renew_pool(empty);
    window.settled();
    window.is_set(&[
        ("l", "Ready to register"),
        ("l", "To do"),
        ("t", "The deck is not checked yet"),
        ("tq", "No cards yet."),
    ]);
    never(&window, "The deck is not legal");
    never(&window, "Passcode");
    let (_, said) = common::mapper::asked(&mut window, "prep_state", "{}");
    assert!(said.contains("\u{b7} The deck is not checked yet: No cards yet.") && !said.contains("Passcode"), "{said}");
    tab(&mut window, 3);
    never(&window, "The deck is not legal");
}

// ---- Practice ----------------------------------------------------------------------------------------------------------

#[test]
fn a_game_is_logged_in_two_presses_and_taken_back_from_its_note() {
    let mut window = on(Tab::Practice);
    let before = doc(&window).games.len();
    assert_eq!(window.why_not("prep:result:0").as_deref(), Some("Choose who it was against"));
    window.click("prep:foe:1");
    window.is_set(&[("tm", "Glass Heron")]);
    window.click("prep:turn:1");
    window.click("prep:game:2");
    window.click("prep:why:3");
    write(&mut window, "prep:in:minutes", "1x2345");
    assert_eq!(field(&window, "prep:in:minutes"), "123");
    window.click("prep:cards");
    window.is_set(&[("lq", "Yours"), ("lq", "Theirs")]);
    assert!(!prep::typed(&mut window.hands.app), "what a game took is no part of the document yet");
    let ids = window.ids();
    let deck = window.deck(&ids[0]).entry.deck;
    let (one, two) = (deck.main[0].0, deck.side[0].0);
    for id in [one, two, one, one] {
        window.click(&format!("prep:card:{id}"));
    }
    window.is_set(&[("tm", "Key cards"), ("lq", "2")]);
    window.click("prep:result:1");
    let games = kept(&window).games;
    assert_eq!(games.len(), before + 1);
    let game = games.last().expect("a game").clone();
    let app = &window.hands.app;
    let their = &window.deck(&ids[2]).entry.deck;
    let mut cards: Vec<i32> = their.main.iter().chain(&their.extra).map(|id| id.0).collect();
    cards.sort_unstable();
    cards.dedup();
    let print = prep::print_of(app, &deck);
    assert!(print.is_some() && game.id.starts_with("g-"));
    let expected = TestGame {
        id: game.id.clone(),
        at: demo::PICTURED,
        deck_id: Some(ids[0].clone()),
        opponent: ids[2].clone(),
        opponent_name: "Glass Heron".to_string(),
        turn: "SECOND".to_string(),
        game: 3,
        result: "L".to_string(),
        reason: Some("TIME".to_string()),
        key_cards: vec![two, one],
        minutes: Some(123),
        deck_print: print,
        source: Some("person".to_string()),
        opponent_cards: Some(cards),
        ..demo::bare()
    };
    assert_eq!(game, expected);
    assert_eq!(note(&window), "Logged: lost against Glass Heron, going second");
    // The next is against the same deck, with nothing else said of it yet.
    window.is_set(&[
        ("tm", "Glass Heron"),
        ("tq", "Time"),
        ("tq", "Key cards"),
        ("tm", "Going second"),
        ("tm", "Game 3"),
    ]);
    assert_eq!(field(&window, "prep:in:minutes"), "");
    never(&window, "Yours");
    window.click("shell:note");
    assert_eq!(kept(&window).games.len(), before);
    window.click("prep:foe:1");
    assert!(window.why_not("prep:result:0").is_some(), "a second press puts it back");
}

#[test]
fn a_game_against_a_name_is_kept_under_it() {
    let mut window = on(Tab::Practice);
    window.click("prep:foe:0");
    write(&mut window, "prep:in:against", " ");
    window.is_set(&[("tm", "Marsh Choir")]);
    write(&mut window, "prep:in:against", " Paper Comet ");
    window.is_set(&[("tq", "Marsh Choir")]);
    window.click("prep:why:0");
    window.click("prep:why:0");
    window.click("prep:result:2");
    let game = doc(&window).games.last().cloned().expect("a game");
    assert_eq!((game.opponent.as_str(), game.opponent_name.as_str()), ("Paper Comet", "Paper Comet"));
    assert_eq!((game.result.as_str(), game.turn.as_str(), game.game), ("D", "FIRST", 1));
    assert_eq!((game.reason, game.minutes, game.opponent_cards, game.key_cards), (None, None, None, vec![]));
    assert_eq!(field(&window, "prep:in:against"), " Paper Comet ", "to log the next against it too");
    window.click("prep:foe:4");
    window.click("prep:result:0");
    let game = doc(&window).games.last().cloned().expect("a game");
    assert_eq!(
        (game.opponent.as_str(), game.result.as_str()),
        ("River Clock", "W"),
        "a matchup of the deck's own siding"
    );
}

#[test]
fn the_practice_is_read_against_the_field() {
    let window = on(Tab::Practice);
    window.is_set(&[
        ("lq", "Counted"),
        ("tm", "People"),
        ("lq", "14"),
        ("tm", "All"),
        ("tq", "Unknown"),
        ("lq", "Expected match win"),
        ("t", "54% (33%\u{2013}71%)"),
        ("lq", "Games"),
        ("t", "12"),
        ("lq", "Record"),
        ("t", "6-5-1"),
        ("l", "Games 2\u{2013}3"),
        ("l", "Minutes"),
        ("t", "Paper Comet \u{b7} time"),
        ("t", "19"),
        ("lq", "Win the roll"),
        ("l", "What decided games"),
        ("l", "Recent games"),
        ("tm", "D"),
        ("t", "\u{d7}"),
        ("tq", "100% \u{b7} 2"),
        ("lq", "34%\u{2013}100%"),
        ("lq", "Version"),
    ]);
    assert!(window.set().iter().any(|s| s.starts_with("tm At risk of time: Paper Comet.")));
    // The table's columns by their shares of the page, 1624 wide, and the rates' own widths from its right edge.
    stand(
        &window,
        &[
            ("Share", 682.0),
            ("First", 831.0),
            ("Games 2\u{2013}3", 1503.0),
            ("34%\u{2013}100%", 1352.0),
            ("Win the roll", 1696.0),
        ],
        &[],
    );
    says(
        &window,
        "Practise to know your chances. These tell you the most: 5 Game 1s going first against Lantern Parade.",
    );
    says(&window, "At risk of time: Paper Comet. Three games of these run past 50 minutes");
    says(&window, "The deck won 55% of 11.");
    says(&window, "Glass Heron \u{b7} second \u{b7} game 3 \u{b7} interrupted \u{b7} 12 min");
    says(&window, "too close to call (3 games)");
    says(&window, "Each rate with its games, and its 95% range under it; quiet under 5 games.");
    // The newest first.
    let said = window.said();
    let recent = said.iter().position(|s| s == "Recent games").expect("there");
    assert_eq!(said[recent + 1], "L");
}

#[test]
fn a_game_is_taken_out_of_the_log() {
    let mut window = on(Tab::Practice);
    window.click("prep:unlog:g11");
    assert!(!kept(&window).games.iter().any(|g| g.id == "g11"));
    says(&window, "6-4-1");
}

#[test]
fn a_rate_of_five_games_is_said_in_ink_and_a_clear_one_calls_the_roll() {
    let mut window = on(Tab::Practice);
    let mut doc = doc(&window);
    let foe = doc.games[0].clone();
    doc.games = (0..24)
        .map(|k| TestGame {
            id: format!("n{k}"),
            turn: if k < 12 { "FIRST" } else { "SECOND" }.into(),
            result: if k < 12 || k == 20 { "W" } else { "L" }.into(),
            game: 1,
            ..foe.clone()
        })
        .collect();
    window.prepare(doc);
    window.settled();
    window.is_set(&[("t", "100% \u{b7} 12"), ("t", "8% \u{b7} 12"), ("t", "100% (12)")]);
    says(&window, "go first (");
}

#[test]
fn with_no_field_there_is_no_match_win_and_with_no_games_no_table() {
    let mut window = on(Tab::Practice);
    let mut doc = doc(&window);
    doc.events[0].web_id = None;
    window.prepare(doc.clone());
    window.settled();
    window.is_set(&[("t", "--"), ("tq", "Or another deck, by name")]);
    says(&window, "Give each deck of the field its share on Plan and the match win to expect against it follows.");
    let mut games: Vec<TestGame> = doc.games.drain(..).filter(|g| g.round.is_none()).collect();
    doc.events[0].deck_id = None;
    window.prepare(doc);
    window.settled();
    says(&window, "No games logged yet.");
    never(&window, "What decided games");
    says(&window, "Who against: a deck's name");
    games.push(TestGame { id: "none".into(), deck_id: None, ..games[0].clone() });
    let with = PrepDoc { games, ..self::doc(&window) };
    window.prepare(with);
    window.settled();
    // With no deck chosen, every deck's.
    window.is_set(&[("t", "13"), ("t", "Marsh Choir \u{b7} first \u{b7} game 1 \u{b7} 12 min")]);
    window.click("prep:cards");
    says(&window, "Choose your deck for the event, and its cards are listed here to pick from.");
}

#[test]
fn the_ledger_s_sources_versions_and_earlier_lists_are_each_a_press() {
    let mut window = on(Tab::Practice);
    demo::ledger(&mut window.hands.app);
    window.go(PageId::Builder);
    window.go(PageId::Prep);
    window.is_set(&[
        ("tm", "People"),
        ("lq", "16"),
        ("tq", "Against Ai"),
        ("lq", "6"),
        ("tm", "Earlier lists"),
        ("tm", "All"),
        ("tq", "v3 \u{b7} now"),
        ("tq", "v2"),
        ("tq", "v1"),
        ("lq", "Opened"),
    ]);
    let listed = window.hands.page.presses().iter().filter(|(p, _)| p.name.starts_with("prep:unlog:")).count();
    assert_eq!(listed, 12, "the last twelve games, and no more");
    says(&window, "2 games from earlier lists counted: games against an older list of the same strategy");
    says(&window, "v2 \u{2192} v3: 33% (10\u{2013}70%) of 6 games \u{2192} 67% (21\u{2013}94%) of 3 games; +33 points");
    says(&window, "Ask the builder a question first (Opens: a starter in hand)");
    window.is_set(&[("lq", "Card"), ("lq", "Decided"), ("tq", "--"), ("t", "Made-up Lantern")]);
    stand(&window, &[("Card", 272.0), ("Opened", 1644.0), ("Decided", 1776.0)], &[]);
    let told = |w: &Window, of: &str| caption(w, &format!("prep:{of}"));
    assert_eq!(
        (told(&window, "source:people"), told(&window, "source:ai")),
        ("Always counted".into(), "Count beside".into())
    );
    assert_eq!((told(&window, "earlier"), told(&window, "version:*")), ("Leave out".into(), "Every version".into()));
    window.click("prep:source:people");
    assert!(doc(&window).sources.is_empty(), "the people's always count");
    window.click("prep:source:ai");
    assert_eq!(kept(&window).sources, ["ai"]);
    window.is_set(&[("tm", "Against Ai"), ("t", "20")]);
    assert_eq!(told(&window, "source:ai"), "Leave out");
    window.click("prep:source:ai");
    assert!(kept(&window).sources.is_empty());
    window.click("prep:earlier");
    assert!(!kept(&window).earlier);
    window.is_set(&[("tq", "Earlier lists"), ("t", "12")]);
    assert_eq!(told(&window, "earlier"), "Count");
    window.click("prep:earlier");
    // One version's games alone.
    let app = &window.hands.app;
    let print = prep::print_of(app, &window.deck(&window.ids()[0]).entry.deck).expect("a print");
    window.click(&format!("prep:version:{print}"));
    window.is_set(&[("tm", "v3 \u{b7} now"), ("tq", "All"), ("t", "4"), ("t", "2-1-1")]);
    window.click("prep:version:*");
    window.is_set(&[("tm", "All"), ("t", "14")]);
    // Ai gives the event another deck while the page is open, and the first again: every version of it is read.
    window.click(&format!("prep:version:{print}"));
    let (first, other) = (window.ids()[0].clone(), window.ids()[3].clone());
    for deck in [other, first] {
        let event = PrepEvent { deck_id: Some(deck), ..event(&window) };
        window.hands.app.with(|prep: &mut Prep, app| prep.put_event(app, event, false, false));
        window.settled();
    }
    window.is_set(&[("tm", "All"), ("t", "14")]);
}

#[test]
fn the_bricks_logged_are_read_against_the_deck_s_first_question() {
    let mut window = on(Tab::Practice);
    let id = window.ids()[0].clone();
    let main = window.deck(&id).entry.deck.main[0];
    let extended = format!(
        r#"{{"groups":{{"cards":{{"{}":"g"}},"defs":[{{"color":0,"id":"g","name":"Starters","order":0}}],"goals":[{{"id":"o","name":"Opens","asks":{{"g":"AT_LEAST_1"}}}}]}}}}"#,
        main.0
    );
    let library = window.hands.app.library.as_deref().expect("a library");
    let mut stored = window.deck(&id);
    stored.extended = neue_core::json::parse_strict(&extended).expect("a payload").as_object().cloned();
    neue_store::decks::put(library, &stored).expect("kept");
    webs::reread(&mut window.hands.app);
    window.settled();
    never(&window, "Ask the builder a question first");
    // Three of forty: none in five cards 66% of the time, in six 61%, over six games going first and five going second.
    says(&window, "0 of 11 games bricked (0%); the deck's odds give 7.0 (64%) \u{2014} no more than the odds.");
    // Every game a brick is past chance, and in medium.
    let mut doc = doc(&window);
    for g in &mut doc.games {
        g.reason = Some("BRICK".into());
        g.result = "L".into();
    }
    window.prepare(doc);
    window.settled();
    let set = window.set();
    assert!(set.iter().any(|s| s.starts_with("tm 12 of 12 games bricked (100%)")), "{set:#?}");
    says(&window, "The deck won 0% of 12.");
}

#[test]
fn a_phone_s_answer_comes_first_and_its_form_waits_behind_a_press() {
    let mut window = phone(Tab::Practice);
    never(&window, "Bricked");
    window.is_set(&[("l", "Min"), ("lq", "Second"), ("tm", "Log a game")]);
    never(&window, "Games 2\u{2013}3");
    says(&window, "Win the roll: too close to call (3 games)");
    window.tap("prep:logging");
    says(&window, "Bricked");
    window.tap("prep:foe:0");
    window.tap("prep:result:0");
    says(&window, "7-5-1");
    says(&window, "Bricked");
}

// ---- Drills ------------------------------------------------------------------------------------------------------------

/// The deck's own plan against the first deck of its siding.
fn plan(window: &Window, turn: Turn) -> SidePlan {
    let siding = webs::siding_of(&window.hands.app, &window.deck(&window.ids()[0]));
    siding.matchups[0].plan(turn).clone()
}

fn side(window: &mut Window, cards: &[neue_core::model::card::CardId], section: &str) {
    let deck = window.deck(&window.ids()[0]).entry.deck;
    let of = if section == "side" { &deck.side } else { &deck.main };
    let mut used = Vec::new();
    for card in cards {
        let at = (0..of.len()).find(|i| of[*i] == *card && !used.contains(i)).expect("held");
        used.push(at);
        window.click(&format!("siding:card:{section}:{at}"));
    }
}

#[test]
fn a_plan_is_sided_from_memory_and_checked() {
    let mut window = on(Tab::Drills);
    window.is_set(&[
        ("T", "vs Marsh Choir"),
        ("t", "Going first \u{b7} 3 out, 3 in"),
        ("T", "3:00"),
        ("tm", "Check"),
        ("l", "How each plan is going"),
        ("t", "Marsh Choir, going first"),
        ("lq", "learnt 0 of 4"),
        ("lq", "new"),
        ("t", "due now"),
    ]);
    stand(&window, &[("learnt 0 of 4", 1634.0), ("new", 1726.0), ("due now", 1786.0)], &[("3:00", 1896.0)]);
    let plan = plan(&window, Turn::First);
    side(&mut window, &plan.out, "main");
    side(&mut window, &plan.into, "side");
    says(&window, "Out");
    window.click("prep:check");
    window.is_set(&[("T", "Exactly the plan."), ("l", "The plan: out"), ("l", "The plan: in"), ("tm", "Next drill")]);
    never(&window, "Start over");
    let key = doc(&window).drills.0.last().cloned().expect("kept");
    assert!(key.0.ends_with(":FIRST"), "{key:?}");
    assert_eq!((key.1.seen, key.1.correct, key.1.box_, key.1.last_at), (1, 1, 1, demo::PICTURED));
    assert_eq!(kept(&window), doc(&window));
    window.is_set(&[("lq", "learnt 1 of 4"), ("lq", "1/1")]);
    // A picture for every copy under each, 56 wide and 4 apart: what goes out dimmed, what comes in as it is.
    for (title, copies) in [("The plan: out", plan.out.len()), ("The plan: in", plan.into.len())] {
        let [left, _, _, foot] = placed(&window, title).map(|v| v as i32);
        let copy = |n: usize| [left + 60 * n as i32, foot + 6, left + 60 * n as i32 + 56, foot + 80];
        for n in 0..copies {
            assert!(window.dark(copy(n)) > 0, "{title}: copy {n} of {copies}");
        }
        assert_eq!(window.dark(copy(copies)), 0, "{title}: and no more");
        // Something of a picture as it is stands in ink; nothing of a dimmed one does.
        let faint = window.darkest_of(copy(0));
        assert_eq!(faint < 60, title.ends_with("in"), "{title}: {faint}");
    }
    window.click("prep:next");
    window.is_set(&[("T", "vs Marsh Choir"), ("T", "3:00")]);
    says(&window, "Going second \u{b7}");
    never(&window, "The plan: out");
}

#[test]
fn what_was_missed_is_said_and_a_board_can_be_started_over() {
    let mut window = on(Tab::Drills);
    let plan = plan(&window, Turn::First);
    side(&mut window, &plan.out[..1], "main");
    window.click("prep:start-over");
    never(&window, "Out");
    side(&mut window, &plan.out[..1], "main");
    let deck = window.deck(&window.ids()[0]).entry.deck;
    let wrong = deck.main.iter().position(|id| !plan.out.contains(id)).expect("one");
    window.click(&format!("siding:card:main:{wrong}"));
    let brought = deck.side.iter().position(|id| !plan.into.contains(id)).expect("one");
    window.click(&format!("siding:card:side:{brought}"));
    // A right-click takes one back, and a press puts it out again.
    window.right_click(&format!("siding:card:side:{brought}"));
    window.right_click(&format!("siding:card:side:{brought}"));
    window.click(&format!("siding:card:side:{brought}"));
    window.click("prep:check");
    says(&window, "% right");
    let said = "2 to side out you kept \u{b7} 1 sided out that the plan keeps \u{b7} 3 to bring in you left \u{b7} 1 brought in \
                that the plan leaves";
    says(&window, said);
    assert_eq!(doc(&window).drills.0.last().map(|(_, s)| (s.seen, s.correct, s.box_)), Some((1, 0, 0)));
    if !plan.note.is_empty() {
        says(&window, &format!("Why: {}", plan.note));
    }
}

/// The plan on show gone, as Ai may take it (B778): what was sided of it is not of the next.
#[test]
fn a_drill_whose_plan_goes_leaves_the_next_with_nothing_sided_and_its_time_whole() {
    let mut window = on(Tab::Drills);
    let plan = plan(&window, Turn::First);
    side(&mut window, &plan.out[..1], "main");
    says(&window, "Out");
    window.settled();
    window.hands.wait(3_000);
    never(&window, "3:00");
    let me = window.ids()[0].clone();
    let mut siding = webs::siding_of(&window.hands.app, &window.deck(&me));
    siding.matchups[0].first = SidePlan::default();
    window.hands.app.with(|webs: &mut Webs, app| webs.save_siding(app, &me, &siding)).expect("kept");
    window.settled();
    says(&window, "Going second \u{b7}");
    never(&window, "Out");
    says(&window, "3:00");
}

#[test]
fn the_three_minutes_run_a_second_at_a_time_until_the_plan_is_checked() {
    let mut window = on(Tab::Drills);
    let wakes = |w: &Window| w.hands.shell.wakes(&w.hands.app, w.hands.clock);
    window.settled();
    let first = wakes(&window).expect("the clock runs");
    assert!(first > window.hands.clock && first <= window.hands.clock + 1_000);
    window.hands.wait(1_000);
    window.hands.lay_out();
    says(&window, "2:59");
    window.hands.wait(400);
    window.hands.lay_out();
    says(&window, "2:59");
    window.hands.wait(600);
    window.hands.lay_out();
    says(&window, "2:58");
    window.click("prep:check");
    assert_eq!(wakes(&window), None, "it stops once it is checked");
    window.click("prep:next");
    says(&window, "3:00");
    for _ in 0..181 {
        window.hands.wait(1_000);
    }
    window.hands.lay_out();
    window.is_set(&[("Tq", "0:00")]);
    // A second that comes late counts once, and the next is a second after it.
    window.click("prep:check");
    window.click("prep:next");
    window.settled();
    window.hands.clock += 10_000;
    window.settled();
    says(&window, "2:59");
    assert_eq!(wakes(&window), Some(window.hands.clock + 1_000));
    for _ in 0..181 {
        window.hands.wait(1_000);
    }
    window.hands.lay_out();
    window.hands.app.notes = Notes::default();
    assert_eq!(wakes(&window), None, "nor past nothing");
    // It is not asked for by a tab that has none.
    tab(&mut window, 0);
    assert_eq!(wakes(&window), None);
}

#[test]
fn a_deck_with_no_plans_is_sent_to_siding_and_none_to_plan() {
    let mut window = on(Tab::Drills);
    let ids = window.ids();
    let mut doc = doc(&window);
    doc.events[0].deck_id = Some(ids[2].clone());
    window.prepare(doc.clone());
    window.settled();
    says(&window, "No siding plans to drill yet. Plan each matchup on the Siding page, going first and going second.");
    window.click("prep:siding");
    window.settled();
    assert_eq!(window.hands.shell.page(), PageId::Siding);
    assert_eq!(window.hands.app.held::<Webs>().and_then(|w| w.asked.deck.clone()), Some(ids[2].clone()));
    doc.events[0].deck_id = None;
    window.prepare(doc);
    window.go(PageId::Prep);
    says(&window, "Choose your deck on Plan, and its siding plans are drilled here.");
}

#[test]
fn on_a_phone_the_board_runs_down_the_page() {
    let mut window = phone(Tab::Drills);
    let card = window.hands.page.press_at("siding:card:main:0").expect("a card");
    assert!(card[2] - card[0] < 130.0, "{card:?}");
    window.tap("siding:card:main:0");
    says(&window, "Out");
    let going = |words: &str| window.hands.page.readings().into_iter().find(|r| r.value == words).expect("there").exact;
    assert!(going("due now")[1] > going("Marsh Choir, going first")[1] + 20.0, "under its name");
}

#[test]
fn on_an_upright_tablet_every_card_of_the_side_deck_can_be_pressed() {
    let mut window = Window::over(Form::Tablet, (1600, 2560), 2.0, PageId::Builder);
    demo::prep(&mut window.hands.app);
    window.hands.app.with(|p: &mut Prep, _| p.tab = Tab::Drills);
    window.go(PageId::Prep);
    window.hands.app.scrolls.insert("scroll:prep".to_string(), 100_000.0);
    window.hands.lay_out();
    let side: Vec<f32> = (0..15)
        .filter_map(|i| window.hands.page.press_at(&format!("siding:card:side:{i}")))
        .map(|at| (at[2] - at[0]) / 2.0)
        .collect();
    let main = window.hands.page.press_at("siding:card:main:0").expect("a card");
    let main = (main[2] - main[0]) / 2.0;
    assert!(!side.is_empty() && side.iter().all(|w| (w - main).abs() < 1.0), "{main}: {side:?}");
}

/// A replay kept, and what a review of it said.
fn reviewed(window: &Window) {
    let root = window.hands.app.folder.clone().expect("a folder");
    for dir in ["duel", "duel/replays", "duel/coach"] {
        root.create_dir(dir).expect("made");
    }
    // Two steps by a seat, and the table's own, which a review counts too.
    let step = |seat: &str| format!(r#"{{"i":0,"at":0,{seat}"group":1,"action":{{"t":"draw"}}}}"#);
    let entries = [step(r#""seat":0,"#), step(""), step(r#""seat":0,"#)].join(",");
    let replay = format!(r#"{{"name":" ","entries":[{entries}]}}"#);
    root.write("duel/replays/r1.json", replay.as_bytes()).expect("kept");
    root.write("duel/replays/r2.json", replay.replace("\" \"", "\"The second\"").as_bytes()).expect("kept");
    let way = |words: &str, drop: f64| format!(r#"{{"words":"{words}","drop":{drop:?}}}"#);
    let ways = [way("Attack", 0.0), way("Set the Kettle", 3.5), way("End the turn", 22.0)].join(",");
    let one = |at: i32, mark: &str| {
        format!(
            r#"{{"at":{at},"seat":0,"by":"person","played":"End the turn","best":"Attack","drop":22.0,"mark":"{mark}","turn":3,"phase":"Main 1","line":["Attack","End"],"ways":[{ways}]}}"#
        )
    };
    let book = |replay: &str, steps: i32, decisions: String, played: i32| {
        format!(r#"{{"replay":"{replay}","steps":{steps},"played":{played},"decisions":[{decisions}]}}"#)
    };
    let books = [
        ("r1", book("r1", 3, one(4, "BLUNDER") + "," + &one(6, "INACCURACY"), 9)),
        ("r2", book("r2", 0, one(2, "MISTAKE"), 5)),
        ("gone", book("gone", 0, one(2, "MISTAKE"), 1)),
        ("longer", book("r2", 2, one(8, "MISTAKE"), 1)),
    ];
    for (name, text) in books {
        root.write(&format!("duel/coach/{name}.json"), text.as_bytes()).expect("kept");
    }
}

#[test]
fn the_mistakes_a_review_found_are_drilled_too() {
    let mut window = on(Tab::Drills);
    never(&window, "Your mistakes");
    reviewed(&window);
    window.go(PageId::Builder);
    window.go(PageId::Prep);
    window.is_set(&[("tm", "Siding plans"), ("tq", "Your mistakes \u{b7} 2")]);
    window.click("prep:drills:1");
    window.settled();
    window.is_set(&[
        ("T", "Turn 3, Main 1, in \u{201c}The second\u{201d}: which way is better?"),
        ("l", "How your mistakes are going"),
    ]);
    says(&window, "? mistake in your review \u{b7} due now");
    says(&window, "?? Turn 3, Main 1, in \u{201c}Untitled duel\u{201d}");
    assert_eq!(window.hands.shell.wakes(&window.hands.app, window.hands.clock), None, "no clock");
    window.click("prep:show");
    // Its replay is on the Duel page, at the step it was.
    let duels = window.hands.app.held::<Duels>().expect("the Duel page");
    let (name, at) = duels.replay.as_ref().map(|r| (r.name().to_string(), r.at)).expect("its replay");
    assert_eq!((window.hands.shell.on(), name.as_str(), at), (PageId::Duel, "The second", 2));
    window.go(PageId::Prep);
    window.settled();
    // One that no longer reads is said, and the drill stays where it is.
    let root = window.hands.app.folder.clone().expect("a folder");
    let kept = root.read("duel/replays/r2.json").expect("kept");
    root.write("duel/replays/r2.json", b"{ lost").expect("spoilt");
    window.click("prep:show");
    assert_eq!((window.hands.shell.on(), note(&window)), (PageId::Prep, "That replay could not be read".into()));
    root.write("duel/replays/r2.json", &kept).expect("back");
    window.hands.app.notes = Notes::default();
    let said = window.said();
    let ways: Vec<&String> =
        said.iter().filter(|s| ["Attack", "Set the Kettle", "End the turn"].contains(&s.as_str())).collect();
    let wrong = ways.iter().position(|w| *w == "End the turn").expect("there");
    window.click(&format!("prep:way:{wrong}"));
    window.is_set(&[
        ("T", "Not this one."),
        ("tmq", "End the turn"),
        ("lq", "yours \u{b7} \u{2212}22"),
        ("t", "Attack"),
        ("l", "best"),
        ("l", "\u{2212}3.5"),
        ("lq", "new"),
    ]);
    says(&window, "learnt 0 of 4 \u{b7} 0/1 \u{b7} due");
    stand(&window, &[("How your mistakes are going", 272.0)], &[("new", 1896.0), ("best", 1896.0)]);
    says(&window, "Not this one: End the turn gives up 22 points of win chance.");
    assert_eq!(
        doc(&window).drills.0.last().map(|(k, s)| (k.as_str(), s.seen, s.correct)),
        Some(("misplay:r2:2", 1, 0))
    );
    window.click("prep:next");
    window.settled();
    says(&window, "?? blunder in your review");
    let said = window.said();
    let ways: Vec<&String> =
        said.iter().filter(|s| ["Attack", "Set the Kettle", "End the turn"].contains(&s.as_str())).collect();
    let near = ways.iter().position(|w| *w == "Set the Kettle").expect("there");
    window.click(&format!("prep:way:{near}"));
    window.is_set(&[("T", "Right."), ("tm", "Set the Kettle"), ("l", "yours \u{b7} \u{2212}3.5")]);
    window.click("prep:drills:0");
    window.settled();
    window.is_set(&[("T", "3:00"), ("tm", "Siding plans")]);
}

/// B89: with no game against a deck yet, what to practise next named it by its id.
#[test]
fn a_deck_no_game_has_named_is_said_by_its_own_name() {
    let mut window = on(Tab::Plan);
    let mut doc = doc(&window);
    doc.games.clear();
    window.prepare(doc);
    window.settled();
    let decks = window.hands.app.held::<Webs>().expect("webs").saved().to_vec();
    let line = window.said().into_iter().find(|s| s.contains("know your chances")).expect("what to practise");
    assert!(decks.iter().any(|d| line.contains(&format!("against {}.", d.entry.name))), "{line}");
    assert!(decks.iter().all(|d| !line.contains(&d.entry.id)), "{line}");
}

/// B984: the event was moved to the web's copy of a deck, called the same, and nothing said so.
#[test]
fn a_field_that_brings_its_own_deck_says_so_and_gives_the_other_back() {
    let mut window = on(Tab::Plan);
    let web = window.web().id;
    let starred = event(&window).deck_id;
    window.keep("own", "Lantern Parade", &[0, 1], None);
    let as_if = |window: &mut Window, deck: Option<&str>| {
        let mut doc = doc(window);
        (doc.events[0].web_id, doc.events[0].deck_id) = (None, deck.map(str::to_string));
        window.prepare(doc);
        window.hands.app.notes = Notes::default();
        window.settled();
        window.click("prep:field");
        window.click(&format!("menu:prepfield:{web}"));
        window.settled();
    };
    as_if(&mut window, Some("own"));
    assert_eq!(event(&window).deck_id, starred);
    assert_eq!(note(&window), "The event now goes by Lantern Parade in Winter Regional, a deck of its own");
    window.click("shell:note");
    assert_eq!((event(&window).deck_id.as_deref(), event(&window).web_id.as_deref()), (Some("own"), Some(&*web)));
    // The deck it had already, or none before it, is nothing to say.
    for deck in [starred.as_deref(), None] {
        as_if(&mut window, deck);
        assert_eq!((event(&window).deck_id.as_deref(), note(&window)), (starred.as_deref(), String::new()));
    }
}

/// Two strangers had lost twice going second and were told to play going first. Both are said, each for what it is.
#[test]
fn where_one_loses_most_is_said_before_what_the_app_knows_least() {
    for tab in [Tab::Plan, Tab::Practice] {
        let mut window = on(tab);
        let foe = window.ids()[1].clone();
        let mut doc = doc(&window);
        let kept = doc.games.iter().find(|g| g.round.is_none()).expect("a game").clone();
        let game = |at: i64, turn: &str, result: &str| TestGame {
            id: format!("g{at}"),
            at,
            opponent: foe.clone(),
            opponent_name: "Marsh Choir".into(),
            turn: turn.into(),
            game: 1,
            result: result.into(),
            ..kept.clone()
        };
        doc.games = vec![game(1, "FIRST", "W"), game(2, "SECOND", "L"), game(3, "SECOND", "L")];
        window.prepare(doc);
        window.settled();
        says(&window, "Practise to get better: going second against Marsh Choir, where you are 0\u{2013}2.");
        let said = window.said();
        let at = |words: &str| said.iter().position(|s| s.starts_with(words)).expect("said");
        assert!(at("Practise to get better") < at("Practise to know your chances"), "{tab:?}");
    }
}

/// A shorter tab forgets how far down a longer one stood (`ScrollState`): each game logged slid the page up a line, and the
/// next press on *Won* fell beside it.
#[test]
fn a_tab_grown_longer_stays_where_it_is_after_a_longer_one_was_scrolled() {
    let mut window = ready(Window::over(Form::Desk, (1440, 860), 1.0, PageId::Builder), Tab::Plan);
    window.hands.dispatch(Input::Moved(900.0, 700.0));
    for _ in 0..30 {
        let turned = Wheel { notches: 1.0, shift: false, system: WheelSystem::Linux, lines: 3.0 };
        window.hands.dispatch(Input::Wheel(turned));
        window.hands.lay_out();
    }
    assert!(window.hands.app.scrolled("scroll:prep") > 100, "{}", window.hands.app.scrolled("scroll:prep"));
    let mut doc = doc(&window);
    let games = std::mem::take(&mut doc.games);
    window.prepare(doc.clone());
    tab(&mut window, 1);
    window.settled();
    assert_eq!(window.hands.app.scrolled("scroll:prep"), 0, "an empty log fits the window");
    doc.games = games;
    window.prepare(doc);
    window.settled();
    assert_eq!(window.hands.app.scrolled("scroll:prep"), 0);
}

// ---- Decklist ----------------------------------------------------------------------------------------------------------

#[test]
fn the_decklist_is_copied_as_text_and_made_a_document() {
    let mut window = on(Tab::Decklist);
    stand(
        &window,
        &[("CARD GAME ID", 900.0), ("Country", 1527.0), ("Monster", 288.0), ("Spell", 609.0), ("Trap", 930.0)],
        &[("as on your ID", 888.0), ("26", 593.0)],
    );
    window.is_set(&[
        ("t", "3"),
        ("tm", "Decklist \u{b7} PDF"),
        ("tm", "Lantern Parade \u{b7} Main Deck 40"),
        ("l", "Extra Deck"),
        ("lq", "26"),
    ]);
    never(&window, "Your name and CARD GAME ID are printed on the sheet");
    assert_eq!(field(&window, "prep:in:player"), "Robin Example");
    write(&mut window, "prep:in:game-id", "12 34-5678901234567");
    assert_eq!(field(&window, "prep:in:game-id"), "123456789012");
    write(&mut window, "prep:in:country", "Canada");
    write(&mut window, "prep:in:player", " ");
    let profile = doc(&window).profile;
    assert_eq!(
        (profile.name.as_str(), profile.card_game_id.as_str(), profile.country.as_str()),
        (" ", "123456789012", "Canada")
    );
    says(&window, "Your name and CARD GAME ID are printed on the sheet: fill them in above, or write them in by hand.");
    write(&mut window, "prep:in:player", "Robin Q Example");
    window.click("prep:copy");
    window.click("prep:pdf");
    let asked = window.asked();
    let [Ask::Copy { text, said }, Ask::KeepDocument { name, bytes, .. }] = &asked[..] else { panic!("{asked:?}") };
    assert_eq!(
        (said.as_str(), name.as_str()),
        ("The decklist is on the clipboard", "Lantern Parade \u{b7} decklist.pdf")
    );
    assert!(text.contains("3 Made-up Lantern") || text.contains("3x Made-up Lantern"), "{text}");
    assert!(
        bytes.starts_with(b"%PDF-") && bytes.trim_ascii_end().ends_with(b"%%EOF") && bytes.len() > 10_000,
        "{}",
        bytes.len()
    );
    let mut doc = doc(&window);
    doc.events[0].deck_id = None;
    window.prepare(doc);
    window.settled();
    says(&window, "Choose your deck on Plan to make its decklist.");
    assert!(!window.has("prep:pdf"));
}

/// The sheet a judge is handed was made of a deck that is not legal, and only Plan said so.
#[test]
fn the_decklist_says_when_the_deck_is_not_legal() {
    let mut window = on(Tab::Decklist);
    never(&window, "The deck is not legal");
    window.keep("own", "One of mine", &[0, 1], None);
    let mut doc = doc(&window);
    doc.events[0].deck_id = Some("own".to_string());
    window.prepare(doc);
    window.settled();
    window.is_set(&[("tm", "The deck is not legal")]);
    assert!(window.has("prep:pdf"), "it can still be made: the day's list may yet change");
}

#[test]
fn the_decklist_stands_in_as_many_columns_as_there_is_room_for() {
    let across = |window: &Window| {
        let heads = ["Monster", "Spell", "Trap", "Side Deck", "Extra Deck"];
        let found = window.hands.page.readings();
        let at = |words: &str| found.iter().find(|r| r.value == words).unwrap_or_else(|| panic!("no {words}")).exact[1];
        heads.iter().filter(|head| (at(head) - at("Monster")).abs() < 1.0).count()
    };
    let wide = |width: i32| ready(Window::over(Form::Desk, (width, 2400), 1.0, PageId::Builder), Tab::Decklist);
    assert_eq!(across(&on(Tab::Decklist)), 5);
    // The list, the page's edges and the sheet's own: 900 are left of 1,228.
    assert_eq!((across(&wide(1_227)), across(&wide(1_228))), (3, 5));
    // A line that is not full keeps its columns.
    let three = wide(1_100);
    let left = |words: &str| placed(&three, words)[0];
    assert_eq!((left("Side Deck"), left("Extra Deck")), (left("Monster"), left("Spell")));
    assert_eq!(across(&ready(Window::over(Form::Desk, (1000, 2400), 1.0, PageId::Builder), Tab::Decklist)), 3);
    assert_eq!(across(&phone(Tab::Decklist)), 2);
}

// ---- The day -----------------------------------------------------------------------------------------------------------

#[test]
fn the_checklist_is_ticked_a_line_at_a_time() {
    let mut window = on(Tab::Day);
    window.is_set(&[
        ("l", "Bring and do"),
        ("t", "Tokens, clearly labelled"),
        ("tq", "A die, a coin and counters"),
        ("tm", "Done"),
        ("tq", "Done"),
        ("tm", "To do"),
        ("tq", "To do"),
    ]);
    stand(&window, &[("Bring and do", 272.0), ("Rounds", 1096.0)], &[("To do", 1064.0), ("odds said 70%", 1872.0)]);
    let told = |of: &str| caption(&window, &format!("prep:tick:{of}"));
    assert_eq!(
        [told("on:tokens"), told("off:tokens"), told("on:id"), told("off:id")],
        ["It is done", "", "", "It is still to do"]
    );
    window.click("prep:tick:on:tokens");
    assert_eq!(kept(&window).events[0].checked, ["id", "dice", "tokens"]);
    window.click("prep:tick:off:id");
    assert_eq!(kept(&window).events[0].checked, ["dice", "tokens"]);
    window.click("prep:tick:off:id");
    window.click("prep:tick:on:dice");
    let mut now = kept(&window).events[0].checked.clone();
    now.sort();
    assert_eq!(now, ["dice", "tokens"], "once each");
}

#[test]
fn a_round_is_logged_as_it_ended_and_the_next_is_the_one_after_it() {
    let mut window = on(Tab::Day);
    never(&window, "drawn and not counted");
    window.is_set(&[
        ("t", "2-1"),
        ("t", "3 of 7"),
        ("lq", "R1"),
        ("tm", "W"),
        ("t", "Marsh Choir \u{b7} 2\u{2013}1"),
        ("lq", "odds said 70%"),
        ("l", "Round 4"),
        ("lq", "report it within 5 minutes"),
        ("t", "Win all 4 left for Top 8."),
        ("lq", "1 round \u{b7} said 30% \u{b7} won 0% \u{b7} score 0.093"),
        ("t", "0.170"),
        ("t", "0.25"),
    ]);
    says(&window, "Too few rounds yet to say whether the odds beat a coin.");
    says(&window, "1 round \u{b7} said 30% \u{b7} won 0% \u{b7} score 0.093");
    says(&window, "After each round, take the side cards back out: the deck must match its registered list");
    // The bins with a round in them, and no other.
    says(
        &window,
        "When it said so, how often it was so: said 0%\u{2013}35%: won 0% of 1 \u{b7} said 35%\u{2013}50%: won 100% of 1 \u{b7} said \
         65%\u{2013}100%: won 100% of 1",
    );
    window.click("prep:round-foe:0");
    assert_eq!(field(&window, "prep:in:round"), "Marsh Choir");
    window.click("prep:round-foe:0");
    assert_eq!(field(&window, "prep:in:round"), "");
    window.click("prep:round-foe:1");
    window.click("prep:round:4");
    let ids = window.ids();
    let game = kept(&window).games.last().cloned().expect("a round");
    assert!(game.id.starts_with("r-"));
    let expected = TestGame {
        id: game.id.clone(),
        at: demo::PICTURED,
        deck_id: Some(ids[0].clone()),
        opponent: ids[2].clone(),
        opponent_name: "Glass Heron".into(),
        result: "D".into(),
        note: "Draw".into(),
        event_id: Some("ev-demo".into()),
        round: Some(4),
        source: Some("person".into()),
        deck_print: prep::print_of(&window.hands.app, &window.deck(&ids[0]).entry.deck),
        opponent_cards: game.opponent_cards.clone(),
        ..demo::bare()
    };
    assert_eq!(game, expected);
    assert_eq!(note(&window), "Round 4: Draw. Restore the deck to its registered list before the next.");
    window.is_set(&[("t", "2-1-1"), ("l", "Round 5")]);
    says(&window, "1 round drawn and not counted.");
    write(&mut window, "prep:in:round", " Paper Comet ");
    window.click("prep:round:5");
    let game = doc(&window).games.last().cloned().expect("a round");
    assert_eq!((game.opponent.as_str(), game.opponent_name.as_str()), ("Paper Comet", "Paper Comet"));
    assert_eq!((game.result.as_str(), game.reason.as_deref(), game.note.as_str()), ("L", Some("TIME"), "Time"));
    assert_eq!(field(&window, "prep:in:round"), "");
    window.click("prep:round:0");
    let game = doc(&window).games.last().cloned().expect("a round");
    assert_eq!((game.opponent.as_str(), game.opponent_name.as_str(), game.round), ("", "Unknown", Some(6)));
    let (id, rounds) = (game.id, doc(&window).games.iter().filter(|g| g.round.is_some()).count());
    window.click(&format!("prep:unlog:{id}"));
    assert_eq!(doc(&window).games.iter().filter(|g| g.round.is_some()).count(), rounds - 1);
    assert_eq!(note(&window), "Round 6 against Unknown is taken out");
}

/// One tap where a thumb goes by took a round out for good, and one taken out of the middle had no way back to its place.
#[test]
fn a_round_taken_out_comes_back_as_it_was_and_one_written_wrong_is_written_again() {
    let mut window = on(Tab::Day);
    let was = doc(&window);
    let second = was.games.iter().find(|g| g.round == Some(2)).cloned().expect("a second round");
    window.click(&format!("prep:unlog:{}", second.id));
    assert!(!kept(&window).games.contains(&second));
    window.is_set(&[("l", "Round 2")]);
    window.click("shell:note");
    assert_eq!(kept(&window).games, was.games, "as it was, and in the library");
    window.is_set(&[("l", "Round 4")]);
    window.click(&format!("prep:unlog:{}", second.id));
    window.click("prep:round-foe:0");
    window.click("prep:round:0");
    window.is_set(&[("l", "Round 4")]);
    window.click("shell:note");
    assert_eq!(kept(&window).games.iter().filter(|g| g.round.is_some()).count(), 2);
    assert_eq!(field(&window, "prep:in:round"), "Marsh Choir", "who it was against is still chosen");
}

#[test]
fn a_call_s_tip_says_how_many_games_were_behind_it() {
    let mut window = on(Tab::Day);
    let said = window.hands.page.readings().into_iter().find(|r| r.value == "odds said 70%").expect("there").exact;
    window.point((f32::midpoint(said[0], said[2]), f32::midpoint(said[1], said[3])));
    window.hands.wait(2_000);
    let tips: Vec<String> = window.hands.page.presses().into_iter().filter_map(|(p, _)| p.tip.clone()).collect();
    let words = "What the odds said before this round: the match win from the 3 games logged against them by then";
    assert!(tips.iter().any(|t| t == words), "{tips:?}");
    assert!(tips.iter().any(|t| t.contains("the 2 games")), "{tips:?}");
}

#[test]
fn ten_rounds_are_enough_to_say_whether_the_odds_beat_a_coin() {
    let mut window = on(Tab::Day);
    let mut doc = doc(&window);
    let round = doc.games.iter().find(|g| g.id == "r1").cloned().expect("a round");
    for k in 4..11 {
        doc.games.push(TestGame { id: format!("m{k}"), at: 99_900 + i64::from(k), round: Some(k), ..round.clone() });
    }
    window.prepare(doc.clone());
    window.settled();
    window.is_set(&[("l", "Rounds"), ("t", "Marsh Choir")]);
    // Ten are enough, and nine are not.
    says(&window, "Better than a coin by ");
    let ten = doc.clone();
    doc.games.pop();
    window.prepare(doc.clone());
    window.settled();
    says(&window, "Too few rounds yet to say whether the odds beat a coin.");
    doc = ten;
    for k in 11..14 {
        doc.games.push(TestGame { id: format!("m{k}"), at: 99_900 + i64::from(k), round: Some(k), ..round.clone() });
    }
    window.prepare(doc.clone());
    window.settled();
    says(&window, "Better than a coin by ");
    says(&window, "rounds \u{b7} said 70%");
    for g in doc.games.iter_mut().filter(|g| g.round.is_some_and(|r| r > 3)) {
        g.result = "L".into();
    }
    window.prepare(doc.clone());
    window.settled();
    says(&window, "No better than a coin yet: more games against the field sharpen it.");
    doc.games.retain(|g| g.round.is_none());
    doc.events[0].attendance = 0;
    window.prepare(doc.clone());
    window.settled();
    window.is_set(&[("t", "0-0"), ("l", "Round 1")]);
    says(&window, "Once a round is logged, the match win the games before it said is scored against how it went.");
    never(&window, " of 7");
    never(&window, "0 of ");
    // One round's calls all in one bin say no calibration.
    doc = self::doc(&window);
    doc.games.push(round);
    window.prepare(doc);
    window.settled();
    says(&window, "Too few rounds yet");
    never(&window, "Calibration");
}

// ---- the document ------------------------------------------------------------------------------------------------------

#[test]
fn a_document_this_build_cannot_read_is_never_written_over() {
    let mut window = Window::bare(Form::Desk, (1920, 1080), 1.0);
    let library = window.hands.app.library.as_deref().expect("a library");
    let broken = r#"{"events":[{"id":"e","name":"One","date":"2027-01-01","tier":"four"}]}"#;
    neue_store::prefs::upsert(library, "neue.prep", broken).expect("kept");
    // The app opened on it anew.
    let mut again = neue_pages::shell::App::new(
        neue_pages::builder::BuilderState::new(vec![], Deck::default(), "", StoredGroups::default(), common::TODAY),
        neue_pages::faces::Faces::new(),
    );
    again.library = window.hands.app.library.take();
    webs::start(&mut again);
    again.with(|prep: &mut Prep, app| prep.new_event(app));
    let said = again.notes.said().map(|n| n.words().to_string()).unwrap_or_default();
    assert!(said.starts_with("Prep was not saved: "), "{said}");
    assert_eq!(again.notes.said().map(neue_pages::shell::Note::lasts), Some(20_000));
    let library = again.library.as_ref().expect("a library");
    assert_eq!(neue_store::prefs::get(library, "neue.prep").expect("read").as_deref(), Some(broken));
}

#[test]
fn the_day_turns_at_the_person_s_midnight() {
    let mut window = Window::bare(Form::Desk, (1920, 1080), 1.0);
    let today = |w: &mut Window, clock: fn() -> i64| {
        w.hands.app.with(|p: &mut Prep, _| {
            p.clock = clock;
            p.today()
        })
    };
    assert_eq!(today(&mut window, || 20_000 * DAY - 1), "2024-10-03");
    assert_eq!(today(&mut window, || 20_000 * DAY), "2024-10-04");
    assert_eq!(today(&mut window, || -1), "1969-12-31");
    // Nine in the evening in New York is not tomorrow, and eight in the morning in Tokyo is not yesterday.
    window.hands.app.with(|p: &mut Prep, _| p.zone = |_| -5 * 3_600_000);
    assert_eq!(today(&mut window, || 20_000 * DAY + 2 * 3_600_000), "2024-10-03");
    assert_eq!(today(&mut window, || 20_000 * DAY + 5 * 3_600_000), "2024-10-04");
    window.hands.app.with(|p: &mut Prep, _| p.zone = |_| 9 * 3_600_000);
    assert_eq!(today(&mut window, || 20_000 * DAY - 3_600_000), "2024-10-04");
}

thread_local! {
    /// The clock of a page that is left open; each test has its own thread, and so its own.
    static OPEN: std::cell::Cell<i64> = const { std::cell::Cell::new(0) };
}

/// Prep left open over midnights: each day it says how far off the event is then, and what was being typed, the event and its day stay.
#[test]
fn a_page_left_open_says_the_new_day_and_keeps_what_was_being_typed() {
    for (of, lists) in [(on as fn(Tab) -> Window, true), (phone, false)] {
        let mut window = of(Tab::Plan);
        OPEN.set(20_000 * DAY - 60_000);
        let dated = PrepEvent { date: "2024-10-04".to_string(), ..event(&window) };
        window.hands.app.with(|prep: &mut Prep, app| {
            (prep.clock, prep.zone) = (|| OPEN.get(), |_| 0);
            prep.put_event(app, dated, true, false);
        });
        window.settled();
        window.click("prep:in:name");
        window.typed("Half a na");
        let days = ["tomorrow", "today", "yesterday", "2 days ago"];
        for (gone, words) in (0..).zip(days) {
            OPEN.set(20_000 * DAY - 60_000 + gone * DAY);
            // Nothing is pressed: the window is only drawn again, as it is when the day turns under it.
            window.hands.lay_out();
            says(&window, &format!("2024-10-04 \u{b7} {words} \u{b7} Tier 2"));
            for other in days.iter().filter(|other| **other != words) {
                never(&window, &format!("2024-10-04 \u{b7} {other} \u{b7}"));
            }
            // A phone has no list of them.
            assert_eq!(window.says("past"), gone > 1 && lists, "in the list of events");
            let event = event(&window);
            assert!(event.name.ends_with("Half a na") && event.date == "2024-10-04", "{event:?}");
        }
        window.typed("me");
        assert!(event(&window).name.ends_with("Half a name"), "the keys were still its own");
    }
}

#[test]
fn a_rate_is_quiet_until_five_games_and_a_card_s_too() {
    let mut window = on(Tab::Practice);
    let mut doc = doc(&window);
    let foe = doc.games[0].clone();
    let card = window.deck(&window.ids()[0]).entry.deck.main[0].0;
    let game = |k: i32, turn: &str| TestGame {
        id: format!("n{turn}{k}"),
        turn: turn.into(),
        result: "W".into(),
        opening: (turn == "FIRST").then(|| vec![card]),
        key_cards: if turn == "SECOND" { vec![card] } else { vec![] },
        ..foe.clone()
    };
    doc.games = (0..5).map(|k| game(k, "FIRST")).chain((0..4).map(|k| game(k, "SECOND"))).collect();
    window.prepare(doc);
    window.settled();
    window.is_set(&[("t", "100% \u{b7} 5"), ("tq", "100% \u{b7} 4")]);
    assert_eq!(window.said().iter().filter(|s| *s == "100% \u{b7} 5").count(), 2, "the turn's and the card's");
    assert!(!window.set().contains(&"tq 100% \u{b7} 5".to_string()), "neither quiet");
}

#[test]
fn another_event_s_games_are_against_nobody_yet() {
    let mut window = on(Tab::Practice);
    let mut doc = doc(&window);
    let other = PrepEvent { id: "two".into(), ..doc.events[0].clone() };
    doc.events.push(other);
    window.prepare(doc);
    window.settled();
    window.click("prep:foe:0");
    window.click("prep:turn:1");
    window.click("prep:event:two");
    assert!(window.why_not("prep:result:0").is_some());
    window.is_set(&[("tm", "Going second")]);
}

#[test]
fn a_version_only_drawn_at_is_no_side_of_a_change_and_no_earlier_list_is_no_choice() {
    let mut window = on(Tab::Practice);
    demo::ledger(&mut window.hands.app);
    let mut doc = doc(&window);
    let id = window.ids()[0].clone();
    let print = prep::print_of(&window.hands.app, &window.deck(&id).entry.deck);
    for g in doc.games.iter_mut().filter(|g| g.deck_print == print && g.source.is_none()) {
        g.result = "D".into();
    }
    doc.games.retain(|g| !g.id.starts_with("old"));
    window.prepare(doc);
    window.go(PageId::Builder);
    window.go(PageId::Prep);
    says(&window, "v1 \u{2192} v2: ");
    assert!(!window.has("prep:earlier"));
}

#[test]
fn a_plan_that_only_takes_out_says_what_comes_in_is_nothing_and_another_deck_s_board_is_its_own() {
    let mut window = on(Tab::Drills);
    window.is_set(&[("tq", "Extra Deck 15")]);
    window.click("siding:card:main:0");
    says(&window, "Out");
    let mut other = doc(&window);
    let mine = other.events[0].deck_id.replace(window.ids()[3].clone());
    window.prepare(other.clone());
    window.settled();
    other.events[0].deck_id = mine;
    window.prepare(other);
    window.settled();
    never(&window, "Out");
    let id = window.ids()[0].clone();
    window.hands.app.with(|webs: &mut Webs, app| {
        let siding = webs::siding_of(app, webs.deck(&id).expect("kept"));
        let mut matchup = siding.matchups[0].clone();
        matchup.first = SidePlan { out: matchup.first.out, ..SidePlan::default() };
        webs.save_siding(app, &id, &siding.with_matchup(matchup)).expect("kept");
        webs.reread(app);
    });
    window.go(PageId::Builder);
    window.go(PageId::Prep);
    window.click("prep:check");
    window.is_set(&[("tq", "Nothing")]);
}

#[test]
fn a_section_with_nothing_in_it_says_none() {
    let mut window = on(Tab::Decklist);
    never(&window, "None");
    window.keep("bare", "Bare", &[0, 0, 1], None);
    let mut doc = doc(&window);
    doc.events[0].deck_id = Some("bare".into());
    window.prepare(doc);
    window.settled();
    window.is_set(&[("tq", "None"), ("tm", "Bare \u{b7} Main Deck 3")]);
    assert_eq!(window.said().iter().filter(|s| *s == "None").count(), 4);
}

// ---- a deck's versions ---------------------------------------------------------------------------------------------------

#[test]
fn a_deck_s_versions_say_the_games_played_at_each_and_whether_the_change_moved_the_rate() {
    let mut window = on(Tab::Practice);
    demo::ledger(&mut window.hands.app);
    let mut doc = doc(&window);
    let game = |id: &str, print: Option<&str>| TestGame {
        id: id.into(),
        deck_print: print.map(String::from),
        ..doc.games[0].clone()
    };
    let drawn = TestGame { result: "D".into(), source: Some("ai-vs-ai".into()), ..game("drawn", None) };
    let more = [game("lost", None), game("gone", Some("v2:nowhere")), drawn];
    doc.games.extend(more);
    window.prepare(doc);
    let id = window.ids()[0].clone();
    let dialog = neue_pages::versions::Versions::open(&window.hands.app, &id, "Lantern Parade");
    window.hands.app.open_dialog(dialog);
    window.hands.lay_out();
    says(&window, "Games counted: People 18 (");
    never(&window, "Ai vs Ai 0");
    says(&window, " Beside them, not counted: Against Ai 6 (4 won). 2 games from earlier lists counted.");
    window.is_set(&[
        ("t", "Games: 67% (21\u{2013}94%) of 3 games"),
        ("t", "Games: 33% (10\u{2013}70%) of 6 games"),
        ("t", "Games: 75% (30\u{2013}95%) of 4 games"),
        ("tq", "Games with cards no kept version has: 100% (21\u{2013}100%) of 1 game."),
        ("tq", "Games from before versions were kept: 100% (21\u{2013}100%) of 1 game."),
        ("l", "v3"),
        ("tm", "Now"),
        ("lq", "2026-12-20"),
        ("t", "Against v2: +33 points (\u{2212}25 to +69), within chance."),
        ("l", "v2"),
        ("t", "Saved"),
        ("t", "The first version kept."),
    ]);
    let starts = |how: &str| window.set().iter().any(|s| s.starts_with(how));
    assert!(starts("t Games counted: People 18 (") && starts("t From v2: \u{2212}1 Made-up Gazebo"));
    assert!(starts("tq Each version's games are its own"));
    says(&window, "Against v2: +33 points (\u{2212}25 to +69), within chance.");
    says(&window, "Against v1: \u{2212}42 points (");
    says(&window, "Each version's games are its own, against whatever opponents came up");
}

/// A duplicate's first version has its source's print, and so its own parent's: it is never measured against itself (B74).
#[test]
fn a_duplicate_with_games_is_not_measured_against_itself() {
    let mut window = on(Tab::Practice);
    demo::ledger(&mut window.hands.app);
    let id = window.ids()[0].clone();
    let copy = neue_pages::library::duplicate(&mut window.hands.app, &id).expect("a copy");
    let dialog = neue_pages::versions::Versions::open(&window.hands.app, &copy, "Lantern Parade copy");
    window.hands.app.open_dialog(dialog);
    window.hands.lay_out();
    says(&window, "The list it was duplicated as.");
    says(&window, "Games: 67% (");
    never(&window, "Against v");
}

// ---- where it all stands -------------------------------------------------------------------------------------------------

/// What the pointer is told of the thing to press called `name`.
fn caption(window: &Window, name: &str) -> String {
    let found = window.hands.page.presses().into_iter().find(|(p, _)| p.name == name);
    found.unwrap_or_else(|| panic!("nothing called {name}")).0.caption.clone().unwrap_or_default()
}

/// The box of the first `words` in sight.
fn placed(window: &Window, words: &str) -> [f32; 4] {
    let found = window.hands.page.readings().into_iter().find(|r| r.value == words);
    found.unwrap_or_else(|| panic!("no {words:?} in {:#?}", window.said())).exact
}

/// Each of `words` starts at, or ends at, a place across the window.
fn stand(window: &Window, starts: &[(&str, f32)], ends: &[(&str, f32)]) {
    for (words, at) in starts {
        let left = placed(window, words)[0];
        assert!((left - at).abs() <= 1.0, "{words:?} starts at {left}, not {at}");
    }
    for (words, at) in ends {
        let right = placed(window, words)[2];
        assert!((right - at).abs() <= 1.0, "{words:?} ends at {right}, not {at}");
    }
}

#[test]
fn the_plan_stands_in_two_columns_beside_the_events() {
    // The list is two columns of the grid and a margin wide, 248; the page's edges are 24, and 24 are between its halves.
    let window = on(Tab::Plan);
    stand(
        &window,
        &[("Events", 24.0), ("Date", 272.0), ("Countdown", 1096.0), ("The deck is legal", 1172.0)],
        &[("12 days", 248.0), ("expected", 1072.0), ("in 5 days", 1896.0), ("2026-12-27", 1792.0)],
    );
    // A line whose detail is empty is a line high.
    let items = ["Done", "To do", "Not yet"].map(|w| placed(&window, w));
    assert!(items.iter().all(|r| (r[0] - 1096.0).abs() <= 1.0), "{items:?}");
}

#[test]
fn one_column_holds_both_under_nine_hundred() {
    let narrow = ready(Window::over(Form::Desk, (1_195, 3_000), 1.0, PageId::Builder), Tab::Plan);
    stand(&narrow, &[("Date", 272.0), ("Countdown", 272.0)], &[("expected", 1171.0)]);
    let wide = ready(Window::over(Form::Desk, (1_196, 3_000), 1.0, PageId::Builder), Tab::Plan);
    stand(&wide, &[("Countdown", 734.0)], &[]);
}

#[test]
fn the_day_itself_is_in_ink_and_an_event_with_no_cut_names_none() {
    let mut window = on(Tab::Plan);
    write(&mut window, "prep:in:date", "2026-12-22");
    window.key("escape");
    window.is_set(&[("l", "today")]);
    window.click("prep:tier:0");
    write(&mut window, "prep:in:players", "6");
    says(&window, " rounds of Swiss.");
    never(&window, "Top 0");
}

#[test]
fn an_event_nobody_chose_is_changed_and_still_not_chosen() {
    let mut window = on(Tab::Plan);
    let mut doc = doc(&window);
    doc.active = None;
    window.prepare(doc);
    window.settled();
    window.click("prep:tier:0");
    window.hands.app.with(|prep: &mut Prep, app| prep.check(app, "ev-demo", "deck", true));
    assert_eq!((kept(&window).active, kept(&window).events[0].tier), (None, 1));
}

#[test]
fn who_a_round_is_against_stays_while_a_plan_is_looked_up_and_a_deck_saved_elsewhere_is_there() {
    let mut window = on(Tab::Day);
    write(&mut window, "prep:in:round", "Paper Comet");
    tab(&mut window, 0);
    tab(&mut window, 4);
    assert_eq!(field(&window, "prep:in:round"), "Paper Comet");
    window.go(PageId::Siding);
    window.go(PageId::Prep);
    assert_eq!(field(&window, "prep:in:round"), "Paper Comet");
    // At another event the round is against nobody yet; back at this one it is as it was.
    let event = doc(&window).active.expect("an event");
    window.hands.app.with(|prep: &mut Prep, app| prep.new_event(app));
    tab(&mut window, 4);
    assert_eq!(field(&window, "prep:in:round"), "");
    window.hands.app.with(|prep: &mut Prep, app| prep.select(app, &event));
    window.settled();
    assert_eq!(field(&window, "prep:in:round"), "Paper Comet");
    window.go(PageId::Builder);
    let mut other = window.deck(&window.ids()[1]);
    (other.entry.id, other.entry.name) = ("new".into(), "Kept elsewhere".into());
    neue_store::decks::put(window.hands.app.library.as_deref().expect("a library"), &other).expect("kept");
    window.go(PageId::Prep);
    tab(&mut window, 0);
    window.click("prep:deck");
    assert!(window.menu().contains(&"Kept elsewhere".to_string()), "{:?}", window.menu());
}

#[test]
fn a_card_the_pool_has_not_got_keeps_its_place_by_its_passcode() {
    let mut window = on(Tab::Drills);
    let mut deck = window.deck(&window.ids()[0]);
    deck.entry.deck.main[0] = neue_core::model::card::CardId(900_009_999);
    neue_store::decks::put(window.hands.app.library.as_deref().expect("a library"), &deck).expect("kept");
    window.go(PageId::Builder);
    window.go(PageId::Prep);
    window.is_set(&[("lq", "#900009999")]);
    let (card, words) =
        (window.hands.page.press_at("siding:card:main:0").expect("there"), placed(&window, "#900009999"));
    assert!((card[0] + card[2] - words[0] - words[2]).abs() <= 2.0, "in its middle: {card:?} {words:?}");
}

#[test]
fn the_deck_is_checked_by_the_region_played_when_that_changes() {
    let mut window = on(Tab::Plan);
    says(&window, "The TCG lists could not be read");
    window.hands.app.builder.format = neue_core::model::card::Format::Ocg;
    window.go(PageId::Builder);
    window.go(PageId::Prep);
    says(&window, "The OCG lists could not be read");
}

#[test]
fn a_version_no_game_was_played_at_and_the_list_a_deck_was_duplicated_as_say_so() {
    let mut window = on(Tab::Practice);
    demo::ledger(&mut window.hands.app);
    let mut doc = doc(&window);
    doc.games = Vec::new();
    window.prepare(doc);
    let id = window.ids()[0].clone();
    let dialog = neue_pages::versions::Versions::open(&window.hands.app, &id, "Lantern Parade");
    window.hands.app.open_dialog(dialog);
    window.hands.lay_out();
    window.is_set(&[("tq", "No games at this version.")]);
    never(&window, "Against v2");
}

#[test]
fn a_screen_reader_is_told_each_event_by_its_name_and_what_the_two_menus_choose() {
    let window = on(Tab::Plan);
    let told: Vec<String> = window
        .hands
        .page
        .readings()
        .into_iter()
        .filter(|r| r.property == neue_kit::layout::Property::ContentDescription)
        .map(|r| r.value)
        .collect();
    for name in ["Regional Qualifier", "field", "deck"] {
        assert!(told.iter().any(|said| said == name), "{name:?} is not in {told:?}");
    }
}

#[test]
fn the_bricks_are_read_against_the_list_they_were_drawn_from() {
    let mut window = on(Tab::Practice);
    demo::ledger(&mut window.hands.app);
    let id = window.ids()[0].clone();
    // The card at the deck's foot is what the first version kept had fewest of.
    let mut stored = window.deck(&id);
    let extended = format!(
        r#"{{"groups":{{"cards":{{"{}":"g"}},"defs":[{{"color":0,"id":"g","name":"Starters","order":0}}],"goals":[{{"id":"o","name":"Opens","asks":{{"g":"AT_LEAST_1"}}}}]}}}}"#,
        stored.entry.deck.main.last().expect("a card").0
    );
    stored.extended = neue_core::json::parse_strict(&extended).expect("a payload").as_object().cloned();
    neue_store::decks::put(window.hands.app.library.as_deref().expect("a library"), &stored).expect("kept");
    webs::reread(&mut window.hands.app);
    window.settled();
    let given = |window: &Window| {
        let said = window.said().into_iter().find(|s| s.contains(" games bricked (")).expect("the bricks");
        let (_, after) = said.split_once(" the deck's odds give ").expect("against the odds");
        let (_, percent) = after.split_once('(').expect("a share");
        percent.split_once('%').expect("of the games").0.parse::<i32>().expect("a number")
    };
    let now = given(&window);
    let root = window.hands.app.folder.as_ref().expect("a folder");
    let oldest = neue_pages::library::versions(root, &id).into_iter().min_by_key(|v| v.at).expect("a version").print;
    window.click(&format!("prep:version:{oldest}"));
    let first = given(&window);
    assert_eq!((now, first), (87, 100));
    window.click("prep:version:*");
    window.is_set(&[("t", "Paper Comet")]);
    says(&window, "The deck won 54% of 13.");
}

#[test]
fn the_versions_are_offered_once_there_is_more_than_the_list_as_it_is() {
    let mut window = on(Tab::Practice);
    let deck = window.deck(&window.ids()[0]).entry.deck;
    let print = prep::print_of(&window.hands.app, &deck);
    let mut doc = doc(&window);
    for g in &mut doc.games {
        g.deck_print.clone_from(&print);
    }
    window.prepare(doc.clone());
    window.settled();
    assert!(!window.has("prep:version:*"), "every game is of the deck as it is");
    let first = doc.games.iter_mut().find(|g| g.round.is_none()).expect("a game");
    first.deck_print = Some("v2:earlier".into());
    window.prepare(doc);
    window.settled();
    assert!(window.has("prep:version:*") && window.has("prep:version:v2:earlier"));
}

/// Every box that scrolls round a field shows its caret (`BringIntoView`), the page as well as the note.
#[test]
fn the_page_follows_a_note_that_grows_past_its_foot() {
    let mut window = ready(Window::over(Form::Desk, (1280, 760), 1.0, PageId::Builder), Tab::Plan);
    window.hands.app.scrolls.insert("scroll:prep".into(), 700.0);
    window.settled();
    window.click("prep:in:notes");
    for line in ["one", "two", "three", "four", "five", "six", "seven", "eight"] {
        window.typed(line);
        window.key("enter");
        window.hands.lay_out();
        let boxes = window.hands.page.caret_in();
        assert_eq!(boxes.iter().map(|b| b.name.as_str()).collect::<Vec<_>>(), ["scroll:prep:in:notes", "scroll:prep"]);
        for held in boxes {
            let at = window.hands.app.scrolled(&held.name);
            assert!(held.top >= at && held.foot <= at + held.room, "{line}: {held:?} at {at}");
        }
    }
}

/// A field scrolled out of sight stays there while it is only looked past, and comes back as it is written in (B1585): the page's own
/// scroll never moves the caret in the page, so a letter that leaves it on its line was followed by nothing.
#[test]
fn a_field_scrolled_out_of_sight_comes_back_as_it_is_written_in() {
    let mut window = ready(Window::over(Form::Desk, (1280, 460), 1.0, PageId::Builder), Tab::Plan);
    window.hands.app.scrolls.insert("scroll:prep".into(), 600.0);
    window.settled();
    window.click("prep:in:notes");
    window.typed("Bring dice");
    window.settled();
    let sees = |window: &Window| {
        let held = window.hands.page.caret_in().into_iter().find(|b| b.name == "scroll:prep").expect("the page");
        let at = window.hands.app.scrolled("scroll:prep");
        held.top >= at && held.foot <= at + held.room
    };
    let away = |window: &mut Window| {
        let (_, most) = window.hands.page.scroll("scroll:prep").expect("the page");
        let at = window.hands.app.scrolled("scroll:prep");
        let to = if at > most / 2 { 0 } else { most };
        window.hands.app.scrolls.insert("scroll:prep".into(), to as f32);
        window.settled();
        window.settled();
        assert_eq!(window.hands.app.scrolled("scroll:prep"), to, "a scroll alone is left where it was put");
        assert!(!sees(window), "the note is still on show at {to}");
    };
    for key in ["a letter", "backspace", "left", "delete"] {
        away(&mut window);
        if key == "a letter" {
            window.typed("s");
        } else {
            window.key(key);
        }
        window.settled();
        assert!(sees(&window), "{key}");
    }
}

#[test]
fn a_field_stays_in_sight_over_a_phones_keyboard() {
    let mut window = ready(Window::over(Form::Phone { tall: true }, (1080, 2400), 2.625, PageId::Builder), Tab::Plan);
    let keyboard = 950;
    for field in ["prep:in:players", "prep:in:check-in", "prep:in:notes"] {
        // Low on the screen, where the keyboard comes up over it.
        let [_, top, ..] = window.hands.page.whole(field).expect("the field");
        window.hands.app.scrolls.insert("scroll:prep".into(), (top - 2000.0).max(0.0));
        window.settled();
        window.tap(field);
        assert!(window.hands.shell.field(&window.hands.app).is_some(), "{field}");
        assert_eq!(window.hands.shell.many_lines(), field == "prep:in:notes");
        window.hands.app.ime = keyboard;
        window.settled();
        let [_, top, _, foot] = window.hands.page.whole(field).expect("the field");
        assert!(top > 0.0 && foot <= (2400 - keyboard) as f32, "{field} at {top} to {foot}");
        // What is read away from it stays read.
        window.hands.app.scrolls.insert("scroll:prep".into(), 0.0);
        window.settled();
        assert_eq!(window.hands.app.scrolled("scroll:prep"), 0);
        window.key("escape");
        window.hands.app.ime = 0;
        window.settled();
    }
}

/// A tablet's keyboard lying down is taller than half the page (716 of 1336 pixels on the emulator's), and stands over the index,
/// which stays as it is.
#[test]
fn a_keyboard_taller_than_half_the_page_leaves_the_field_whole_and_the_index_alone() {
    let mut window = ready(Window::over(Form::Tablet, (2560, 1432), 2.0, PageId::Builder), Tab::Plan);
    let index = |window: &Window| {
        let presses = window.hands.page.presses();
        let mut own: Vec<_> =
            presses.into_iter().filter(|(press, r)| r[0] < 120.0 && press.name.starts_with("shell:")).collect();
        own.sort_by(|a, b| a.0.name.cmp(&b.0.name));
        own.into_iter().map(|(press, r)| (press.name.clone(), r.map(f32::round).map(|v| v as i32))).collect::<Vec<_>>()
    };
    for field in ["prep:in:check-in", "prep:in:notes"] {
        window.hands.app.scrolls.remove("scroll:prep");
        window.settled();
        let [_, top, ..] = window.hands.page.whole(field).expect("the field");
        window.hands.app.scrolls.insert("scroll:prep".into(), (top - 1_200.0).max(0.0));
        window.settled();
        let before = index(&window);
        assert!(before.len() > 5, "{before:?}");
        window.tap(field);
        // It comes up in two steps, as one with a strip of its own does.
        for keyboard in [600, 716] {
            window.hands.app.ime = keyboard;
            window.settled();
            let [_, top, _, foot] = window.hands.page.whole(field).expect("the field");
            assert!(top > 96.0 && foot <= (1432 - keyboard) as f32, "{field} at {top} to {foot} over {keyboard}");
        }
        assert_eq!(index(&window), before);
        window.key("escape");
        window.hands.app.ime = 0;
        window.settled();
    }
}

/// A page is drawn up by a finger wherever on it the finger comes down, on a row that goes across too.
#[test]
fn a_finger_on_a_row_that_goes_across_still_draws_the_page_up() {
    let mut window = ready(Window::over(Form::Phone { tall: true }, (1080, 2201), 2.625, PageId::Builder), Tab::Plan);
    let most = window.hands.page.scroll("scroll:prep").expect("the page scrolls").1;
    let across: Vec<_> = window.hands.page.targets("scroll:across:").into_iter().collect();
    assert!(across.len() > 1);
    // A short note is a box of its own that has nowhere to go.
    let note = window.hands.page.whole("prep:in:notes").expect("the note")[1] as i32;
    for start in [0, 300, 546, 700, note - 900, most - 250] {
        for y in (300..1900).step_by(40) {
            window.hands.app.scrolls.insert("scroll:prep".into(), start as f32);
            window.settled();
            for (phase, y) in [
                (FingerPhase::Down, y),
                (FingerPhase::Moved, y - 80),
                (FingerPhase::Moved, y - 200),
                (FingerPhase::Up, y - 200),
            ] {
                window.hands.finger(0, phase, (540.0, y as f32));
                window.hands.clock += 60;
            }
            let at = window.hands.app.scrolled("scroll:prep");
            assert!(at > start, "from {start} of {most} at {y}: {at}");
            window.hands.clock += 1_000;
        }
    }
}

// ---- The field, written where the event is ------------------------------------------------------------------------------

fn typed(window: &mut Window, words: &str) {
    window.hands.dispatch(Input::Typed(words));
    window.hands.lay_out();
}

/// The event on no field at all, and no web anywhere.
fn on_no_field() -> Window {
    let mut window = Window::over(Form::Desk, (1920, 2400), 1.0, PageId::Builder);
    let deck = window.hands.app.builder.deck.clone();
    let library = window.hands.app.library.as_ref().expect("a library");
    neue_store::decks::save(library, "mine", "Made-up Lanterns", &deck, None, "", 5).expect("saved");
    window.hands.app.with(|webs: &mut Webs, app| {
        for web in webs.library().webs.clone() {
            webs.delete(app, &web.id).expect("deleted");
        }
    });
    window.go(PageId::Prep);
    window.click("prep:new");
    window.hands.app.with(|prep: &mut Prep, app| {
        let event = prep.active().cloned().expect("an event");
        prep.put_event(app, PrepEvent { deck_id: Some("mine".into()), ..event }, true, false);
    });
    window.hands.lay_out();
    window
}

fn field_of(window: &Window) -> Vec<(String, Option<i32>)> {
    let webs = window.hands.app.held::<Webs>().expect("Webs");
    let web = webs.library().by_id(event(window).web_id.as_deref());
    let entries = web.map(|w| w.entries.clone()).unwrap_or_default();
    entries.iter().map(|e| (webs.deck(&e.deck_id).expect("a deck").entry.name.clone(), e.share)).collect()
}

#[test]
fn a_field_is_a_name_and_a_share_a_deck_and_no_list() {
    let mut window = on_no_field();
    assert!(!window.has("prep:field"), "no field kept on Format, so none to choose");
    write(&mut window, "prep:in:name", "Made-up City Regional");
    window.click("prep:in:foe");
    for (name, share) in [("Made-up Herons", "30"), ("Made-up Kettles", "20"), ("Made-up Anchors", "10")] {
        typed(&mut window, name);
        window.key("enter");
        typed(&mut window, share);
        window.key("enter");
    }
    let wanted = [("Made-up Herons", 30), ("Made-up Kettles", 20), ("Made-up Anchors", 10)];
    assert_eq!(field_of(&window), wanted.map(|(name, share)| (name.to_string(), Some(share))));
    says(&window, "40% of the room not said yet");
    says(&window, "name only");
    // The field is kept on Format too, under the event's name, and the odds stand.
    let webs = window.hands.app.held::<Webs>().expect("Webs");
    assert_eq!(webs.library().webs[0].name, "Made-up City Regional");
    never(&window, "Give each deck of the field its share");
    // Before any game, what to practise next is said by the deck's name and not by its id.
    let next = window
        .said()
        .into_iter()
        .find(|said| said.starts_with("Practise to know your chances. "))
        .expect("a next step");
    assert!(next.contains("against Made-up "), "{next}");
    write(&mut window, "prep:in:rest", "40");
    says(&window, "the whole room");
}

#[test]
fn a_deck_named_with_the_mouse_is_added_by_its_word_and_never_twice() {
    let mut window = on_no_field();
    assert!(!window.has("prep:foe:add"));
    window.click("prep:in:foe");
    typed(&mut window, "Made-up Herons");
    // A press elsewhere keeps what was typed.
    window.click("prep:in:check-in");
    assert_eq!(field(&window, "prep:in:foe"), "Made-up Herons");
    window.click("prep:foe:add");
    typed(&mut window, "25");
    write(&mut window, "prep:in:foe", " made-up herons ");
    window.click("prep:foe:add");
    assert_eq!(field_of(&window), [("Made-up Herons".to_string(), Some(25))], "the one there, and its share kept");
}

#[test]
fn a_name_goes_out_of_the_field_and_a_list_does_not() {
    let mut window = on(Tab::Plan);
    let before = field_of(&window);
    window.click("prep:in:foe");
    typed(&mut window, "Made-up Herons");
    window.key("enter");
    assert_eq!(field_of(&window).len(), before.len() + 1);
    let presses = window.hands.page.presses();
    let out: Vec<String> =
        presses.iter().map(|(p, _)| p.name.clone()).filter(|name| name.starts_with("prep:foe:out:")).collect();
    assert_eq!(out.len(), 1, "a deck with its cards is Format's to remove");
    window.typed("25");
    window.click(&out[0]);
    assert_eq!(field_of(&window), before);
    // A second press on Add took it out again, and nothing said so.
    let note = window.hands.app.notes.said().map(|n| n.words().to_string());
    assert_eq!(note.as_deref(), Some("Made-up Herons is taken out of the field"));
    window.click("shell:note");
    assert!(field_of(&window).contains(&("Made-up Herons".to_string(), Some(25))), "{:?}", field_of(&window));
}

/// A name given its cards since its cross was drawn is a deck, and stays: its cross forgets a name alone.
#[test]
fn a_name_that_has_its_cards_by_now_is_not_forgotten() {
    let mut window = on_no_field();
    window.click("prep:in:foe");
    typed(&mut window, "Made-up Herons");
    window.key("enter");
    let presses = window.hands.page.presses();
    let cross = presses.iter().map(|(p, _)| p.name.clone()).find(|name| name.starts_with("prep:foe:out:"));
    let cross = cross.expect("its cross");
    let deck = Deck { main: window.hands.app.builder.deck.main.clone(), ..Deck::default() };
    let library = window.hands.app.library.as_ref().expect("a library");
    neue_store::decks::save(library, cross.trim_start_matches("prep:foe:out:"), "Made-up Herons", &deck, None, "", 9)
        .expect("saved");
    webs::reread(&mut window.hands.app);
    window.click(&cross);
    assert_eq!(field_of(&window), [("Made-up Herons".to_string(), None)], "{:?}", window.said());
}

/// A name with a game against it is not taken out by one press beside where another was: an Undo writes a name, and no game.
#[test]
fn a_name_with_more_to_it_is_asked_for_before_it_goes() {
    let mut window = on_no_field();
    window.click("prep:in:foe");
    typed(&mut window, "Made-up Herons");
    window.key("enter");
    let out = |w: &Window| {
        let presses = w.hands.page.presses();
        presses.iter().map(|(p, _)| p.name.clone()).find(|name| name.starts_with("prep:foe:out:")).expect("its cross")
    };
    let name = out(&window);
    let key = name.trim_start_matches("prep:foe:out:").to_string();
    let mut kept = doc(&window);
    let mut game = kept.games.first().cloned().unwrap_or_else(|| {
        neue_core::kotlinx::constant(
            r#"{"id":"g","at":0,"deckId":null,"opponent":"","opponentName":"","turn":"FIRST","result":"W"}"#,
        )
    });
    (game.id, game.opponent) = ("against".into(), key);
    kept.games.push(game);
    window.prepare(kept);
    window.settled();
    window.click(&name);
    assert!(window.hands.app.dialog_open() && field_of(&window).len() == 1, "{:?}", window.said());
    says(&window, "This cannot be undone.");
}

/// Who the next round is against stands where it was written once a round before it is mended.
#[test]
fn a_name_written_for_the_next_round_waits_while_another_is_mended() {
    let mut window = on(Tab::Day);
    window.hands.app.with(|prep: &mut Prep, _| prep.set_against("Somebody new"));
    let round = doc(&window).games.iter().find(|g| g.round.is_some()).expect("a round").id.clone();
    let against = |w: &Window| w.hands.app.held::<Prep>().expect("Prep").against().to_string();
    window.click(&format!("prep:mend:{round}"));
    assert_ne!(against(&window), "Somebody new");
    window.click(&format!("prep:mend:{round}"));
    assert_eq!(against(&window), "Somebody new");
}

#[test]
fn the_field_of_an_event_is_who_its_deck_is_sided_against() {
    let mut window = on_no_field();
    window.click("prep:in:foe");
    typed(&mut window, "Made-up Herons");
    window.key("enter");
    let mine = event(&window).deck_id.expect("a deck");
    window.hands.app.with(|webs: &mut Webs, app| webs.side(app, &mine, None));
    window.go(PageId::Siding);
    says(&window, "Made-up Herons");
    never(&window, "No matchups yet.");
    window.click("siding:back");
    assert_eq!(window.hands.shell.page(), PageId::Prep, "back to the event it came from");
}

#[test]
fn a_new_event_s_name_is_written_over_and_one_given_is_not() {
    let mut window = on_no_field();
    window.click("prep:in:name");
    typed(&mut window, "Made-up City Regional");
    assert_eq!(event(&window).name, "Made-up City Regional");
    window.click("prep:in:date");
    window.click("prep:in:name");
    typed(&mut window, "s");
    assert_eq!(event(&window).name, "Made-up City Regionals");
}

#[test]
fn a_round_just_logged_is_taken_back_from_its_note() {
    let mut window = on(Tab::Day);
    let games = doc(&window).games;
    window.click("prep:round:1");
    assert_eq!(doc(&window).games.len(), games.len() + 1);
    window.click("shell:note");
    assert_eq!(doc(&window).games, games);
}

#[test]
fn a_round_taken_out_comes_back_from_its_note() {
    let mut window = on(Tab::Day);
    let games = doc(&window).games;
    let round = games.iter().find(|g| g.round.is_some()).expect("a round").clone();
    window.click(&format!("prep:unlog:{}", round.id));
    assert_eq!(doc(&window).games.len(), games.len() - 1);
    let note = window.hands.app.notes.said().map(|n| n.words().to_string());
    assert_eq!(note, Some(format!("Round {} against {} is taken out", round.round.unwrap_or(0), round.opponent_name)));
    window.click("shell:note");
    assert!(doc(&window).games.contains(&round) && doc(&window).games.len() == games.len());
}

#[test]
fn a_decklist_of_a_deck_that_is_not_legal_says_so_where_it_is_printed() {
    let mut window = on_no_field();
    window.hands.app.with(|prep: &mut Prep, _| prep.tab = Tab::Decklist);
    window.hands.lay_out();
    never(&window, "The deck is not legal");
    // No list of any day is kept in this test's folder, and it is not said that one was looked at.
    never(&window, "legal on the day");
    says(&window, "The list for the day of the event could not be read");
    // The same deck, a few cards short.
    let mine = event(&window).deck_id.expect("a deck");
    let library = window.hands.app.library.as_ref().expect("a library");
    let mut stored = neue_store::decks::by_id(library, &mine).expect("read").expect("a deck");
    stored.entry.deck.main.truncate(30);
    neue_store::decks::save(library, &mine, "Made-up", &stored.entry.deck, None, "", 5).expect("saved");
    window.hands.app.builder.deck.main.truncate(30);
    window.hands.app.with(|webs: &mut Webs, app| webs.reread(app));
    window.hands.lay_out();
    says(&window, "The deck is not legal");
    window.click("prep:mend-deck");
    window.settled();
    assert_eq!(window.hands.shell.page(), PageId::Builder);
    assert_eq!(window.hands.app.builder.deck_id.as_deref(), Some("mine"));
}

#[test]
fn a_new_event_has_a_field_of_its_own() {
    let mut window = on_no_field();
    window.click("prep:in:foe");
    typed(&mut window, "Made-up Herons");
    window.key("enter");
    let first = event(&window);
    assert!(first.web_id.is_some());
    window.click("prep:new");
    assert_eq!(event(&window).web_id, None, "not on the first event's");
    window.click("prep:in:foe");
    typed(&mut window, "Made-up Lanterns");
    window.key("enter");
    assert_eq!(field_of(&window), [("Made-up Lanterns".to_string(), None)]);
    window.click(&format!("prep:event:{}", first.id));
    assert_eq!(field_of(&window), [("Made-up Herons".to_string(), None)], "and the first is as it was");
}

#[test]
fn a_date_that_is_none_is_said() {
    let mut window = on_no_field();
    for (date, said) in [("2027-01-062027-01-23", true), ("next week", true), ("2027-01-23", false), ("", false)] {
        write(&mut window, "prep:in:date", date);
        assert_eq!(window.mentions("not a date"), said, "{date:?}");
    }
}

#[test]
fn on_a_phone_the_rounds_follow_the_players_and_the_odds_are_a_press_away() {
    let window = phone(Tab::Plan);
    let top = |words: &str| {
        let said = window.hands.page.readings();
        said.iter().find(|r| r.value.starts_with(words)).unwrap_or_else(|| panic!("no {words}")).exact[1]
    };
    let order = ["Players", "7 rounds of Swiss", "The field", "Everyone else", "Your odds at this event", "Countdown"];
    let tops = order.map(top);
    assert!(tops.is_sorted(), "{order:?} at {tops:?}");
    assert_eq!(window.said().iter().filter(|said| *said == "Your odds at this event").count(), 1);
}

#[test]
fn a_finger_on_nothing_lets_a_field_go() {
    let mut window = phone(Tab::Plan);
    window.click("prep:in:name");
    assert!(window.hands.shell.field(&window.hands.app).is_some());
    let [_, top, _, foot] = window.hands.page.press_at("prep:in:name").expect("the field");
    window.hands.tap((1075.0, foot + (foot - top) * 0.1));
    assert!(window.hands.shell.field(&window.hands.app).is_none());
}

#[test]
fn nothing_is_better_than_winning_every_round() {
    let mut window = phone(Tab::Plan);
    window.click("prep:in:players");
    for _ in 0..4 {
        window.key("backspace");
    }
    window.typed("250");
    assert!(window.mentions("8-0 makes Top 8") && !window.mentions("8-0 or better"), "{:?}", window.said());
}

/// Prep's tab `tab` in a window `dp` wide, its event with a name longer than any bar.
fn narrow(dp: i32, tab: Tab) -> Window {
    let form = if dp < 1_000 { Form::Tablet } else { Form::Desk };
    let mut window = Window::over(form, (dp, 4_000), 1.0, PageId::Builder);
    demo::prep(&mut window.hands.app);
    let mut doc = doc(&window);
    for event in &mut doc.events {
        event.name = "The Made-up Winter Regional of the Northern Halls".into();
    }
    window.prepare(doc);
    window.hands.app.with(|p: &mut Prep, _| p.tab = tab);
    window.go(PageId::Prep);
    window
}

/// On an upright tablet and in a small window the bar had no room for the tabs, and most of them no width (B301).
#[test]
fn every_tab_is_there_to_press_in_a_window_of_any_width() {
    let across = |window: &Window, at: usize| {
        let r = window.hands.page.press_at(&format!("prep:tab:{at}")).unwrap_or_else(|| panic!("no tab {at}"));
        assert!(r[0] >= 0.0 && r[2] <= window.hands.size.0 as f32, "tab {at}: {r:?}");
        r[2] - r[0]
    };
    let whole: Vec<f32> = (0..5).map(|at| across(&narrow(1_920, Tab::Plan), at)).collect();
    for dp in [800, 900, 1_000, 1_100, 1_200, 1_300, 1_400, 1_500] {
        let mut window = narrow(dp, Tab::Plan);
        let now: Vec<f32> = (0..5).map(|at| across(&window, at)).collect();
        assert!(now.iter().zip(&whole).all(|(a, b)| *a > b - 1.0), "{dp}: {now:?}, whole {whole:?}");
        window.click("prep:tab:4");
        assert_eq!(window.hands.app.held::<Prep>().expect("it").tab, Tab::Day, "{dp}");
    }
}

/// The columns of the rates took the whole width there, and left the names none (B302).
#[test]
fn who_a_rate_is_against_is_named_in_a_window_of_any_width() {
    for dp in [800, 900, 1_000, 1_100, 1_300, 1_920] {
        let window = narrow(dp, Tab::Practice);
        let all = window.hands.page.readings();
        // The table's own head, beside its columns; the log's form asks who it was against too.
        let columns = |r: &&neue_kit::layout::Reading| ["Second", "Going second"].contains(&r.value.as_str());
        let columns: Vec<_> = all.iter().filter(columns).collect();
        let level = |r: &&neue_kit::layout::Reading| columns.iter().any(|c| (r.exact[1] - c.exact[1]).abs() < 1.0);
        // The matchups' own table, and the rates under it.
        let heads: Vec<_> = all.iter().filter(|r| r.value == "Against").filter(level).collect();
        assert_eq!(heads.len(), 2, "{dp}");
        for head in heads {
            let wide = head.exact[2] - head.exact[0];
            assert!(wide > 40.0, "{dp}: the names have {wide}");
            let under =
                |r: &&neue_kit::layout::Reading| (r.exact[0] - head.exact[0]).abs() < 1.0 && r.exact[1] > head.exact[3];
            let name = all.iter().filter(under).min_by(|a, b| a.exact[1].total_cmp(&b.exact[1])).expect("a name");
            assert!(name.exact[2] - name.exact[0] > 60.0, "{dp}: {} has {:?}", name.value, name.exact);
        }
    }
}

/// A deck that stands in a web of its own, taken to an event on another field: Prep counts its plans against the decks expected
/// there, and the plan asked for against one of them is the one that opens.
#[test]
fn a_deck_of_one_web_is_sided_at_an_event_against_the_event_s_field() {
    let mut window = on_no_field();
    window.hands.app.with(|webs: &mut Webs, app| {
        let id = webs.create(app, "Locals");
        webs.add(app, &id, "Made-up Kettles", &neue_core::ydk::ydk_codec::YdkDocument::default(), "").expect("added");
        let web = webs.library().by_id(Some(&id)).cloned().expect("a web");
        webs.adopt(app, web.with(neue_core::web::deck_web::entry_of("mine", true, None)));
    });
    window.click("prep:in:foe");
    for words in ["Made-up Herons", "30"] {
        typed(&mut window, words);
        window.key("enter");
    }
    assert_eq!(field_of(&window), [("Made-up Herons".to_string(), Some(30))]);
    let kettles = window.said().into_iter().filter(|said| said.contains("Kettles")).collect::<Vec<_>>();
    let web = event(&window).web_id;
    let herons = window.hands.app.held::<Webs>().and_then(|webs| webs.library().by_id(web.as_deref()).cloned());
    let herons = herons.expect("a field").entries[0].deck_id.clone();
    window.hands.app.with(|webs: &mut Webs, app| webs.side(app, "mine", Some(&herons)));
    window.go(PageId::Siding);
    assert!(window.says("vs Made-up Herons"), "{:?}", window.said());
    assert!(kettles.is_empty(), "nobody expects it there: {kettles:?}");
}

/// A deck in no web, taken to an event: the Side Deck is chosen for the field the page shows (B1775), and with no game logged Ai is told
/// what the page says of the cut, and no percentage (B1774).
#[test]
fn a_deck_of_no_web_goes_by_the_event_s_field_and_ai_is_told_what_the_page_says() {
    let mut window = on_no_field();
    window.click("prep:in:foe");
    for words in ["Made-up Herons", "30"] {
        typed(&mut window, words);
        window.key("enter");
    }
    window.hands.app.with(|prep: &mut Prep, app| {
        let event = prep.active().cloned().expect("an event");
        prep.put_event(app, PrepEvent { attendance: 300, ..event }, true, false);
    });
    window.hands.lay_out();
    let page = window.said().into_iter().find(|said| said.contains("too early to say")).expect("the page says so");
    let (_, told) = common::mapper::asked(&mut window, "expected_winrate", "{}");
    assert!(told.contains(&page), "{told}");
    assert!(!told.contains("at this rate"), "{told}");
    window.hands.app.with(|webs: &mut Webs, app| webs.side(app, "mine", Some("coverage")));
    window.go(PageId::Siding);
    window.click("siding:choose");
    assert!(window.says("Made-up Herons"), "{:?}", window.said());
    assert!(window.has("choice:close"));
}

/// The bricks are held against the deck's first question over every copy of its starters, whatever artwork each is of, and a starter the deck
/// has lost is no copy and not no question (B1796).
#[test]
fn bricks_are_held_against_every_copy_of_a_starter() {
    use neue_core::model::card::{Card, CardId};
    use neue_core::search::card_index::CardIndex;
    let mut window = on(Tab::Practice);
    demo::ledger(&mut window.hands.app);
    let id = window.ids()[0].clone();
    let mut stored = window.deck(&id);
    let mut cards: Vec<Card> = window.hands.app.builder.cards.cards().to_vec();
    let other = CardId(900_500_001);
    let at = cards.iter().position(|card| card.id == stored.entry.deck.main[0]).expect("its card");
    let (own, name) = (cards[at].id, cards[at].name.clone());
    cards[at].alternate_ids = vec![own, other];
    let lost = cards.iter().find(|card| !card.is_extra_deck() && !stored.entry.deck.main.contains(&card.id)).cloned();
    window.hands.app.builder.renew_pool(CardIndex::build(cards));
    let copies: Vec<usize> = (0..stored.entry.deck.main.len()).filter(|i| stored.entry.deck.main[*i] == own).collect();
    assert!(copies.len() > 1, "{name}");
    let mut line = |group: CardId, held: CardId, asks: &str| {
        for at in &copies {
            stored.entry.deck.main[*at] = held;
        }
        let text = format!(
            r#"{{"groups":{{"cards":{{"{}":"g"}},"defs":[{{"color":0,"id":"g","name":"Starters","order":0}}],"goals":[{{"id":"q","name":"Opens","hand":5,"asks":{{}},"condition":{}}}]}}}}"#,
            group.0,
            neue_core::json::write(&neue_core::json::Element::string(asks)).expect("words")
        );
        let Ok(neue_core::json::Element::Object(extended)) = neue_core::json::parse_strict(&text) else {
            panic!("{text}")
        };
        stored.extended = Some(extended);
        neue_store::decks::put(window.hands.app.library.as_deref().expect("a library"), &stored).expect("kept");
        webs::reread(&mut window.hands.app);
        window.go(PageId::Builder);
        window.go(PageId::Prep);
        window.settled();
        let said = window.said().into_iter().find(|said| said.contains("games bricked"));
        said.unwrap_or_else(|| panic!("no bricks in {:#?}", window.said()))
    };
    let whole = line(own, own, "Starters>=1");
    assert_eq!(line(own, own, &format!("\"{name}\">=1")), whole);
    // The version that was played holds the one artwork, and the group or the deck as it is now the other.
    assert_eq!(line(other, own, "Starters>=1"), whole, "in its group by another artwork");
    assert_eq!(line(other, other, "Starters>=1"), whole, "and the deck changed to that one since");
    if let Some(lost) = lost {
        assert!(line(own, own, &format!("\"{}\">=1", lost.name)).contains("(100%)"), "none of it in the deck");
    }
}

fn on_no_field_of_a_phone() -> Window {
    let mut window = Window::over(Form::Phone { tall: true }, (1080, 9000), 2.625, PageId::Builder);
    let deck = window.hands.app.builder.deck.clone();
    let library = window.hands.app.library.as_ref().expect("a library");
    neue_store::decks::save(library, "mine", "Made-up Lanterns", &deck, None, "", 5).expect("saved");
    window.hands.app.with(|webs: &mut Webs, app| {
        for web in webs.library().webs.clone() {
            webs.delete(app, &web.id).expect("deleted");
        }
    });
    window.go(PageId::Prep);
    window.click("prep:new");
    window.hands.app.with(|prep: &mut Prep, app| {
        let event = prep.active().cloned().expect("an event");
        prep.put_event(app, PrepEvent { deck_id: Some("mine".into()), ..event }, true, false);
    });
    window.hands.lay_out();
    window
}

/// Made-up Lanterns, of a web with Made-up Kettles, at an event whose field is Made-up Herons; its siding opened for a round against `name`.
fn sided_for_a_round_against(name: &str) -> Window {
    let mut window = on_no_field_of_a_phone();
    window.hands.app.with(|webs: &mut Webs, app| {
        let id = webs.create(app, "Locals");
        webs.add(app, &id, "Made-up Kettles", &neue_core::ydk::ydk_codec::YdkDocument::default(), "").expect("added");
        let web = webs.library().by_id(Some(&id)).cloned().expect("a web");
        webs.adopt(app, web.with(neue_core::web::deck_web::entry_of("mine", true, None)));
    });
    window.click("prep:in:foe");
    for words in ["Made-up Herons", "30"] {
        typed(&mut window, words);
        window.key("enter");
    }
    window.hands.app.with(|prep: &mut Prep, _| prep.set_against(name));
    tab(&mut window, 4);
    window.settled();
    window.click("prep:round-siding");
    window.settled();
    window
}

/// A deck of the library that the event's field does not hold, and one's own deck in the other player's hands, are decks that are here.
#[test]
fn a_deck_that_is_here_is_not_said_to_be_missing() {
    for name in ["Made-up Kettles", "Made-up Lanterns"] {
        let said = note(&sided_for_a_round_against(name));
        assert!(!said.contains("No deck here"), "{name}: {said}");
    }
}

/// The event given another field since is sided in that one.
#[test]
fn siding_goes_by_the_field_the_event_has_now() {
    let mut window = sided_for_a_round_against("Made-up Herons");
    window.go(PageId::Prep);
    window.hands.app.with(|webs: &mut Webs, app| {
        let id = webs.create(app, "Another room");
        webs.add(app, &id, "Made-up Teapots", &neue_core::ydk::ydk_codec::YdkDocument::default(), "").expect("added");
        app.with(|prep: &mut Prep, app| {
            let event = prep.active().cloned().expect("an event");
            prep.put_event(app, PrepEvent { web_id: Some(id), ..event }, true, false);
        });
    });
    window.settled();
    window.go(PageId::Siding);
    assert!(window.mentions("Made-up Teapots"), "{:?}", window.said());
}
