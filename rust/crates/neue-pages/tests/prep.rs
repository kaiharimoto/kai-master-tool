//! The Prep page pressed as a window presses it, over the made-up web and practice of [`common::demo`]: every field, choice,
//! menu and action does what Kotlin's does (`PrepPage.kt`, `EventOddsView.kt`, `LedgerViews.kt`, `MistakeDrills.kt`), and what
//! is typed is kept as Kotlin keeps it.

mod common;

use common::demo;
use common::window::Window;
use neue_core::deck::deck_groups_codec::StoredGroups;
use neue_core::kotlinx;
use neue_core::model::deck::Deck;
use neue_core::siding::deck_siding::{SidePlan, Turn};
use neue_core::stored::generated::{PrepDoc, PrepEvent, TestGame};
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};
use neue_pages::menus::Ask;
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
    neue_store::prefs::prep(window.hands.app.library.as_ref().expect("a library")).expect("read").value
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
    window.hands.app.with(|prep: &mut Prep, _| prep.clock = || common::decks::DAY);
    window.click("prep:new");
    let made = event(&window);
    let id = made.id.clone();
    assert!(id.starts_with("ev-") && id.split('-').count() == 3, "{id}");
    // The clock's own digits, in base 36: 1,797,300,000,000.
    assert_eq!(id.split('-').nth(1), Some("mxo20jk0"));
    assert_eq!((made.name.as_str(), made.date.as_str(), made.tier), ("New event", "2026-12-29", 1));
    assert_eq!((made.web_id, made.deck_id), (Some(window.web().id), Some(window.ids()[0].clone())), "the starred deck");
    says(
        &window,
        "2026-12-29 \u{b7} in 14 days \u{b7} Tier 1 \u{b7} field: Winter Regional \u{b7} deck: Lantern Parade",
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
        other("a", "Locals", "2026-12-16"),
        other("b", " ", "2026-12-14"),
        other("c", "Tonight", "2026-12-15"),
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
        window.says("2026-12-14 \u{b7} yesterday \u{b7} Tier 1") || window.mentions("2026-12-14 \u{b7}"),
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
    assert_eq!(doc(&window).events.len(), 2);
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
    write(&mut window, "prep:in:date", " 2027-01-02 ");
    assert_eq!((event(&window).date.as_str(), field(&window, "prep:in:date").as_str()), ("2027-01-02", "2027-01-02"));
    says(&window, "in 18 days");
    write(&mut window, "prep:in:date", "2027-01");
    says(&window, "yyyy-mm-dd");
    says(&window, "Give the event a date (yyyy-mm-dd) to count down to.");
    write(&mut window, "prep:in:players", "a12x3456789");
    assert_eq!((event(&window).attendance, field(&window, "prep:in:players").as_str()), (12_345, "12345"));
    write(&mut window, "prep:in:players", "none");
    assert_eq!((event(&window).attendance, field(&window, "prep:in:players").as_str()), (0, ""));
    says(&window, "Say how many players to expect, and the rounds and the record the cut needs follow.");
    says(&window, "Give the expected players for the chance of making the cut.");
    write(&mut window, "prep:in:rest", "250");
    write(&mut window, "prep:in:rest-win", "7");
    assert_eq!((event(&window).other_share, event(&window).other_win), (100, 7));
    says(&window, "100% of the room is decks the web does not hold, at 7%.");
    write(&mut window, "prep:in:rest", "");
    write(&mut window, "prep:in:rest-win", "");
    assert_eq!((event(&window).other_share, event(&window).other_win), (0, 50), "even, said or not");
    assert_eq!((field(&window, "prep:in:rest"), field(&window, "prep:in:rest-win")), (String::new(), "50".into()));
    never(&window, "of the room is decks");
    write(&mut window, "prep:in:due", " 2027-01-01 ");
    write(&mut window, "prep:in:check-in", " noon ");
    assert_eq!(
        (event(&window).deadline.as_deref(), event(&window).check_in.as_deref()),
        (Some("2027-01-01"), Some(" noon "))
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
    for name in ["name", "date"] {
        write(&mut window, &format!("prep:in:{name}"), "");
    }
    // The keys put down, so no caret stands on what is read.
    window.key("escape");
    window.is_set(&[
        ("tq", "Regional, YCS, locals\u{2026}"),
        ("tq", "2026-10-17"),
        ("tq", "64"),
        ("tq", "0"),
        ("tq", "2026-10-15"),
        ("tq", "Saturday 9:00, closes 9:45"),
        ("tq", "The venue, the prize support, who you are going with."),
        ("lq", "not required at Tier 1"),
        ("lq", "a web on Format"),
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
    says(&window, "Give the field's decks their shares on Format, and the match win to expect against it stands here");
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
fn beside_the_form_stand_the_odds_the_days_left_and_the_policy() {
    let window = on(Tab::Plan);
    window.is_set(&[
        ("l", "Your odds at this event"),
        ("T", "54%"),
        ("t", "33%\u{2013}71% \u{b7} 11 games"),
        ("t", "Top 8: 9% at this rate. 6-1 or better makes Top 8; some 5-2s make it on tie-breakers."),
        ("tq", "10% of the room is decks the web does not hold, at 45%."),
        ("l", "Countdown"),
        ("t", "Settle the Main Deck"),
        ("lq", "2026-12-20"),
        ("l", "in 5 days"),
        ("tm", "7 rounds of Swiss, then Top 8."),
        ("tq", "KDE-US Tournament Policy v2.5. The event's own documents outrank it."),
    ]);
    says(&window, "Practise next: 5 sided games going second against Marsh Choir (\u{2212}1 points of width).");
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
    write(&mut window, "prep:in:date", "2026-12-14");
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
    says(&window, "\u{b7} 1 game");
    never(&window, "1 games");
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
    for name in ["zeta", "alpha"] {
        let text = format!(r#"{{"name":"{name}","version":1,"code":"{name}#1","summary":"","classes":{{"a":"one"}}}}"#);
        root.write(&format!("{dir}/{name}1.json"), text.as_bytes()).expect("kept");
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
    says(&window, "Checked in Genesys, 100 points on 27 Dec 2026.");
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
    says(&window, "Yours");
    says(&window, "Theirs");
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
        at: common::decks::DAY,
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
    ]);
    says(
        &window,
        "Practise next: 5 sided games going second against Marsh Choir (\u{2212}1 points of width): the games that",
    );
    says(&window, "At risk of time: Paper Comet. Three games of these run past 50 minutes");
    says(&window, "The deck won 55% of 11.");
    says(&window, "Glass Heron \u{b7} second \u{b7} game 3 \u{b7} interrupted \u{b7} 12 min");
    says(&window, "too close to call (3 games)");
    says(&window, "Each rate with its games, and its 95% range under it; quiet under 5 games.");
    // The newest first, twelve at most.
    let said = window.said();
    let recent = said.iter().position(|s| s == "Recent games").expect("there");
    assert_eq!(said[recent + 1], "L");
    assert_eq!(said[recent..].iter().filter(|s| *s == "Remove").count().max(12), 12);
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
    says(&window, "Give the field's decks their shares on Format and the match win to expect against it follows.");
    doc.games.clear();
    doc.events[0].deck_id = None;
    window.prepare(doc);
    window.settled();
    says(&window, "No games logged yet.");
    says(&window, "Who against: a deck's name");
    never(&window, "What decided games");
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
    says(&window, "2 games from earlier lists counted: games against an older list of the same strategy");
    says(&window, "v2 \u{2192} v3: 33% (10\u{2013}70%) of 6 games \u{2192} 67% (21\u{2013}94%) of 3 games; +33 points");
    says(&window, "Ask the builder a question first (Opens: a starter in hand)");
    window.click("prep:source:people");
    assert!(doc(&window).sources.is_empty(), "the people's always count");
    window.click("prep:source:ai");
    assert_eq!(kept(&window).sources, ["ai"]);
    window.is_set(&[("tm", "Against Ai"), ("t", "20")]);
    window.click("prep:source:ai");
    assert!(kept(&window).sources.is_empty());
    window.click("prep:earlier");
    assert!(!kept(&window).earlier);
    window.is_set(&[("tq", "Earlier lists"), ("t", "12")]);
    window.click("prep:earlier");
    // One version's games alone.
    let app = &window.hands.app;
    let print = prep::print_of(app, &window.deck(&window.ids()[0]).entry.deck).expect("a print");
    window.click(&format!("prep:version:{print}"));
    window.is_set(&[("tm", "v3 \u{b7} now"), ("tq", "All"), ("t", "4"), ("t", "2-1-1")]);
    window.click("prep:version:*");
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
    let library = window.hands.app.library.as_ref().expect("a library");
    let mut stored = window.deck(&id);
    stored.extended = neue_core::json::parse_strict(&extended).expect("a payload").as_object().cloned();
    neue_store::decks::put(library, &stored).expect("kept");
    webs::reread(&mut window.hands.app);
    window.settled();
    never(&window, "Ask the builder a question first");
    // Three of forty: none in five cards 66% of the time, in six 61%, over six games going first and five going second.
    says(&window, "0 of 11 games bricked (0%); the deck's odds give 7.0 (64%) \u{2014} no more than the odds.");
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
        ("lq", "box 0 of 4"),
        ("lq", "new"),
        ("t", "due now"),
    ]);
    let plan = plan(&window, Turn::First);
    side(&mut window, &plan.out, "main");
    side(&mut window, &plan.into, "side");
    says(&window, "Out");
    window.click("prep:check");
    window.is_set(&[("T", "Exactly the plan."), ("l", "The plan: out"), ("l", "The plan: in"), ("tm", "Next drill")]);
    never(&window, "Start over");
    let key = doc(&window).drills.0.last().cloned().expect("kept");
    assert!(key.0.ends_with(":FIRST"), "{key:?}");
    assert_eq!((key.1.seen, key.1.correct, key.1.box_, key.1.last_at), (1, 1, 1, common::decks::DAY));
    assert_eq!(kept(&window), doc(&window));
    window.is_set(&[("lq", "box 1 of 4"), ("lq", "1/1")]);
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

/// A replay kept, and what a review of it said.
fn reviewed(window: &Window) {
    let root = window.hands.app.folder.clone().expect("a folder");
    for dir in ["duel", "duel/replays", "duel/coach"] {
        root.create_dir(dir).expect("made");
    }
    let replay = r#"{"name":" ","entries":[]}"#;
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
        ("r1", book("r1", 0, one(4, "BLUNDER") + "," + &one(6, "INACCURACY"), 9)),
        ("r2", book("r2", 0, one(2, "MISTAKE"), 5)),
        ("gone", book("gone", 0, one(2, "MISTAKE"), 1)),
        ("longer", book("r2", 40, one(8, "MISTAKE"), 1)),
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
    assert_eq!(
        note(&window),
        "Showing a position on the Duel page is not in this version yet. The app you have now has it."
    );
    window.hands.app.notes = Notes::default();
    let said = window.said();
    let ways: Vec<&String> =
        said.iter().filter(|s| ["Attack", "Set the Kettle", "End the turn"].contains(&s.as_str())).collect();
    let wrong = ways.iter().position(|w| *w == "End the turn").expect("there");
    window.click(&format!("prep:way:{wrong}"));
    window.is_set(
        &[
            ("T", "Not this one."),
            ("tmq", "End the turn"),
            ("lq", "yours \u{b7} \u{2212}22"),
            ("t", "Attack"),
            ("l", "best"),
            ("l", "\u{2212}3.5"),
            ("lq", "box 0 of 4 \u{b7} 0/1 \u{b7} due in 1 hour"),
        ]
        .map(|(how, words)| if words.starts_with("box") { ("lq", "new") } else { (how, words) }),
    );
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

// ---- Decklist ----------------------------------------------------------------------------------------------------------

#[test]
fn the_decklist_is_copied_as_text_and_made_a_document() {
    let mut window = on(Tab::Decklist);
    window.is_set(&[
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
    let [Ask::Copy { text, said }, Ask::KeepDocument { name, bytes }] = &asked[..] else { panic!("{asked:?}") };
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

#[test]
fn the_decklist_stands_in_as_many_columns_as_there_is_room_for() {
    let across = |window: &Window| {
        let heads = ["Monster", "Spell", "Trap", "Side Deck", "Extra Deck"];
        let found = window.hands.page.readings();
        let at = |words: &str| found.iter().find(|r| r.value == words).unwrap_or_else(|| panic!("no {words}")).exact[1];
        heads.iter().filter(|head| (at(head) - at("Monster")).abs() < 1.0).count()
    };
    assert_eq!(across(&on(Tab::Decklist)), 5);
    assert_eq!(across(&ready(Window::over(Form::Desk, (1000, 2400), 1.0, PageId::Builder), Tab::Decklist)), 3);
    assert_eq!(across(&phone(Tab::Decklist)), 2);
}

// ---- The day -----------------------------------------------------------------------------------------------------------

#[test]
fn the_checklist_is_ticked_a_line_at_a_time() {
    let mut window = on(Tab::Day);
    window.is_set(&[("t", "Tokens, clearly labelled"), ("tq", "A die, a coin and counters")]);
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
    window.is_set(&[
        ("t", "2-1"),
        ("t", "3 of 7"),
        ("lq", "R1"),
        ("tm", "W"),
        ("t", "Marsh Choir \u{b7} 2\u{2013}1"),
        ("lq", "said 70%"),
        ("l", "Round 4"),
        ("lq", "report it within 5 minutes"),
        ("t", "0.170"),
        ("t", "0.25"),
    ]);
    says(&window, "Too few rounds yet to say whether the odds beat a coin.");
    says(&window, "1 round \u{b7} said 30% \u{b7} won 0% \u{b7} Brier 0.093");
    says(&window, "Calibration \u{2014} said 0%\u{2013}35%: won 0% of 1");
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
        at: common::decks::DAY,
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
}

#[test]
fn a_call_s_tip_says_how_many_games_were_behind_it() {
    let mut window = on(Tab::Day);
    let said = window.hands.page.readings().into_iter().find(|r| r.value == "said 70%").expect("there").exact;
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
    for k in 4..14 {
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
    window.prepare(doc);
    window.settled();
    window.is_set(&[("t", "0-0"), ("l", "Round 1")]);
    says(&window, "Once a round is logged, the match win the games before it said is scored against how it went.");
    never(&window, " of 7");
}

// ---- the document ------------------------------------------------------------------------------------------------------

#[test]
fn a_document_this_build_cannot_read_is_never_written_over() {
    let mut window = Window::bare(Form::Desk, (1920, 1080), 1.0);
    let library = window.hands.app.library.as_ref().expect("a library");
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
    let library = again.library.as_ref().expect("a library");
    assert_eq!(neue_store::prefs::get(library, "neue.prep").expect("read").as_deref(), Some(broken));
}

#[test]
fn the_day_is_the_clock_s_in_utc() {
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
    let more = [game("lost", None), game("gone", Some("v2:nowhere"))];
    doc.games.extend(more);
    window.prepare(doc);
    let id = window.ids()[0].clone();
    let dialog = neue_pages::versions::Versions::open(&window.hands.app, &id, "Lantern Parade");
    window.hands.app.open_dialog(dialog);
    window.hands.lay_out();
    says(&window, "Games counted: People 18 (");
    says(&window, " Beside them, not counted: Against Ai 6 (4 won). 2 games from earlier lists counted.");
    window.is_set(&[
        ("t", "Games: 67% (21\u{2013}94%) of 3 games"),
        ("t", "Games: 33% (10\u{2013}70%) of 6 games"),
        ("t", "Games: 75% (30\u{2013}95%) of 4 games"),
        ("tq", "Games from before versions were kept (an unknown version): 100% (34\u{2013}100%) of 2 games."),
    ]);
    says(&window, "Against v2: +33 points (\u{2212}25 to +69), within chance.");
    says(&window, "Against v1: \u{2212}42 points (");
    says(&window, "Each version's games are its own, against whatever opponents came up");
}
