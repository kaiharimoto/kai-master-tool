//! One opponent for Siding, Format and Prep, wherever it was named (`docs/improve/one-opponent.md`): one made on Siding is the
//! field's, one made before is put there with its plans, and a share is changed where it is read. None of it is Kotlin's.

mod common;

use common::window::Window;
use neue_core::model::card::CardId;
use neue_core::siding::deck_siding::{self, DeckSiding, Matchup};
use neue_pages::builder::Form;
use neue_pages::library;
use neue_pages::prep::{ALL_VERSIONS, Prep, Tab};
use neue_pages::shell::PageId;
use neue_pages::webs::Webs;

/// Siding on the deck called `deck`.
fn side(window: &mut Window, deck: &str) {
    window.hands.app.with(|webs: &mut Webs, app| {
        webs.side(app, deck, None);
        webs.begin(app);
    });
    window.settled();
    assert_eq!(window.hands.shell.page(), PageId::Siding);
}

/// The made-up field, its first deck sided: the person's, with an opponent of its own made by name, River Clock.
fn field() -> Window {
    let mut window = Window::desk(PageId::Format);
    let first = window.ids()[0].clone();
    side(&mut window, &first);
    window
}

fn plans(window: &Window, deck: &str) -> DeckSiding {
    deck_siding::read(window.deck(deck).extended.as_ref())
}

fn river(window: &Window) -> Matchup {
    plans(window, &window.ids()[0]).by_id(Some("m-river")).cloned().expect("the matchup")
}

fn add(window: &mut Window, name: &str) {
    window.click("siding:new");
    window.click("opponent:name");
    window.typed(name);
    window.click("opponent:done");
    window.settled();
}

fn says(window: &Window, words: &str) {
    assert!(window.mentions(words), "{words:?} is not in {:?}", window.said());
}

fn covers(window: &Window, deck: &str) -> Vec<CardId> {
    library::covers(&window.hands.app, deck).iter().map(|id| CardId(*id)).collect()
}

#[test]
fn an_opponent_made_on_siding_is_the_field_s_for_every_deck_and_every_page() {
    let mut window = field();
    let (ids, before) = (window.ids(), plans(&window, &window.ids()[0]));
    add(&mut window, "  Made-up Lantern ");
    let made = window.ids().last().cloned().expect("a deck");
    assert_eq!(window.ids().len(), ids.len() + 1);
    let deck = window.deck(&made).entry;
    assert_eq!((deck.name.as_str(), deck.deck.total_cards()), ("Made-up Lantern", 0));
    let lantern = window.hands.app.builder.cards.by_name("Made-up Lantern").expect("the card").id;
    assert_eq!(covers(&window, &made), [lantern], "what its name suggests");
    assert_eq!(plans(&window, &ids[0]), before, "and nothing kept in the deck sided until something is written");
    says(&window, "vs Made-up Lantern");
    // Another deck of the person's has it too, with no plan of the first's.
    window.click("siding:card:main:0");
    let written = plans(&window, &ids[0]).against(Some(&made), None).cloned().expect("a matchup");
    assert_eq!((written.deck_id.as_deref(), written.first.out.len()), (Some(made.as_str()), 1));
    side(&mut window, &ids[3]);
    window.click(&format!("siding:to:{made}"));
    says(&window, "vs Made-up Lantern");
    assert!(plans(&window, &ids[3]).against(Some(&made), Some("Made-up Lantern")).is_none());
    window.go(PageId::Format);
    says(&window, "Known by 1 card");
}

#[test]
fn a_name_the_field_has_already_is_that_deck() {
    let mut window = field();
    add(&mut window, "Made-up Lantern");
    let (made, known) = (window.ids().last().cloned().expect("a deck"), window.ids().len());
    let three = covers(&window, &made);
    // Said again in other capitals, with other cards: its own stay.
    window.click("siding:new");
    window.click("opponent:name");
    window.typed("made-up LANTERN");
    window.click("opponent:find");
    window.typed("Kettle");
    let kettle = window.hands.app.builder.cards.cards().iter().find(|c| c.name.contains("Kettle")).expect("one").id;
    window.click(&format!("opponent:pick:{}", kettle.0));
    window.click("opponent:done");
    window.settled();
    assert_eq!(window.ids().len(), known);
    assert_eq!(covers(&window, &made), three);
    says(&window, "vs Made-up Lantern");
    // One with a list is known by its list.
    let (listed, name) = (window.ids()[1].clone(), window.names()[1].clone());
    let chosen = covers(&window, &listed);
    add(&mut window, &name);
    assert_eq!((window.ids().len(), covers(&window, &listed)), (known, chosen));
    says(&window, &format!("vs {name}"));
}

#[test]
fn one_made_before_is_put_in_the_field_with_all_that_was_written() {
    let mut window = field();
    let first = window.ids()[0].clone();
    window.click("siding:to:m:m-river");
    let (was, count) = (river(&window), window.ids().len());
    assert!(was.first.sided() || was.second.sided(), "it has a plan to keep");
    window.click("siding:join");
    window.settled();
    let joined = window.ids().last().cloned().expect("a deck");
    let now = river(&window);
    assert_eq!(now, Matchup { deck_id: Some(joined.clone()), ..was.clone() }, "only who it is against changed");
    assert_eq!((window.ids().len(), covers(&window, &joined)), (count + 1, was.covers.clone()));
    assert_eq!(plans(&window, &first).matchups.iter().filter(|m| m.name == "River Clock").count(), 1);
    says(&window, "vs River Clock");
    assert!(!window.has("siding:join"), "it is there");
    // Its tile shows the cards it is known by, though it holds none.
    window.go(PageId::Format);
    let tile = window.hands.page.press_at(&format!("format:tile:{joined}")).expect("its tile");
    let readings = window.hands.page.readings();
    for id in &was.covers {
        let face = &window.hands.app.builder.cards.by_id(*id).expect("a card").name;
        let on = |b: [f32; 4]| b[0] >= tile[0] && b[1] >= tile[1] && b[2] <= tile[2] && b[3] <= tile[3];
        assert!(readings.iter().any(|r| r.value.contains(face) && on(r.exact)), "{face} is not on its tile");
    }
    side(&mut window, &first);
    says(&window, "\u{201c}River Clock\u{201d} is in");
}

#[test]
fn one_with_a_list_brings_a_copy_of_its_list() {
    let mut window = field();
    window.keep("clock", "A clock of mine", &[0, 1, 1], None);
    window.click("siding:to:m:m-river");
    let was = river(&window);
    window.click("siding:link");
    window.click("menu:link:clock");
    window.settled();
    window.click("siding:join");
    window.settled();
    let joined = window.ids().last().cloned().expect("a deck");
    let deck = window.deck(&joined).entry;
    assert_eq!((deck.name.as_str(), deck.deck.main.len()), ("A clock of mine", 3));
    assert_ne!(joined, "clock", "the library keeps its own");
    assert_eq!(window.deck("clock").entry.deck, deck.deck);
    assert_eq!(river(&window), Matchup { deck_id: Some(joined.clone()), ..was });
    assert!(covers(&window, &joined).is_empty(), "it is known by its own cards");
    window.go(PageId::Format);
    says(&window, "3 \u{b7} 0 \u{b7} 0");
    assert!(!window.mentions("Name only"));
}

#[test]
fn one_known_by_its_name_is_named_again_and_given_its_cards_later() {
    let mut window = field();
    let web = window.web().id;
    let id = window.hands.app.with(|webs: &mut Webs, app| webs.expect(app, &web, " Kettles ", None)).expect("a deck");
    window.settled();
    assert_eq!(window.deck(&id).entry.name, "Kettles");
    window.click(&format!("siding:to:{id}"));
    assert!(!window.has("siding:remove") && !window.has("siding:link"), "Format's to take out, and to give a list");
    window.click("siding:edit");
    says(&window, "Edit opponent");
    says(&window, "Its cards, 0 of 3");
    window.click("opponent:name");
    window.typed(" 2");
    window.click("opponent:find");
    window.typed("Kettle");
    let kettle = window.hands.app.builder.cards.cards().iter().find(|c| c.name.contains("Kettle")).expect("one").id;
    window.click(&format!("opponent:pick:{}", kettle.0));
    window.click("opponent:done");
    window.settled();
    assert_eq!((window.deck(&id).entry.name.as_str(), covers(&window, &id)), ("Kettles 2", vec![kettle]));
    says(&window, "vs Kettles 2");
    // Every card taken out again leaves none chosen, and an edit with none picked takes none by itself.
    window.click("siding:edit");
    window.click(&format!("opponent:take:{}", kettle.0));
    window.click("opponent:name");
    for _ in 0.."Kettles 2".len() {
        window.key("backspace");
    }
    window.typed("Made-up Lantern");
    says(&window, "Suggested for");
    window.click("opponent:done");
    window.settled();
    assert!(covers(&window, &id).is_empty(), "no suggestion is taken for one made already");
    assert!(!window.hands.app.settings().covers.0.iter().any(|(deck, _)| *deck == id), "and nothing is kept of it");
    // A deck with a list is the builder's to change.
    let listed = window.ids()[1].clone();
    window.click(&format!("siding:to:{listed}"));
    assert!(!window.has("siding:edit"));
}

#[test]
fn a_deck_in_no_field_keeps_its_own() {
    let mut window = field();
    window.keep("mine", "A deck of mine", &[0, 0, 1], None);
    side(&mut window, "mine");
    let count = window.kept().len();
    add(&mut window, "Made-up Lantern");
    let made = plans(&window, "mine").matchups.last().cloned().expect("a matchup");
    assert_eq!((made.name.as_str(), made.deck_id.as_deref(), window.kept().len()), ("Made-up Lantern", None, count));
    assert!(!window.has("siding:join"), "there is nowhere to put it");
}

/// The field of the event prepared for is every deck's of the person's that is in no web, the one taken there or not.
#[test]
fn an_event_s_field_is_there_whichever_deck_is_sided() {
    let mut window = Window::desk(PageId::Format);
    window.keep("one", "One of mine", &[0, 0, 1], None);
    window.keep("two", "Another of mine", &[2, 2, 3], None);
    let web = window.web().id;
    let event = format!(r#"{{"id":"e","name":"Winter Regional","date":"","deckId":"one","webId":"{web}"}}"#);
    let doc = format!(r#"{{"events":[{event}],"active":"e"}}"#);
    window.prepare(neue_core::kotlinx::constant(&doc));
    side(&mut window, "one");
    says(&window, "The field of Winter Regional");
    add(&mut window, "Made-up Lantern");
    let made = window.ids().last().cloned().expect("a deck");
    side(&mut window, "two");
    says(&window, "The field of Winter Regional");
    window.click(&format!("siding:to:{made}"));
    says(&window, "vs Made-up Lantern");
    // A deck of the field says Matchups, as it did; and with no event a loose deck has none again.
    let first = window.ids()[0].clone();
    side(&mut window, &first);
    says(&window, "Matchups");
    window.prepare(neue_core::kotlinx::constant("{}"));
    side(&mut window, "two");
    says(&window, "No matchups yet.");
}

#[test]
fn a_share_is_changed_where_it_is_read() {
    let mut window = Window::desk(PageId::Format);
    let (first, second) = (window.ids()[0].clone(), window.ids()[1].clone());
    window.click("format:view:1");
    window.settled();
    let share = |window: &Window| window.web().entry(&second).and_then(|e| e.share);
    let was = share(&window);
    let name = format!("format:room:{second}");
    window.click(&name);
    assert_eq!(window.hands.app.menu.as_ref().map(|menu| menu.name.as_str()), Some("share"));
    let now = if was == Some(35) { 40 } else { 35 };
    window.click(&format!("menu:share:{now}"));
    window.settled();
    assert_eq!(share(&window), Some(now));
    says(&window, &format!("{now}%"));
    // And the odds read it: the reading is of the shares as they are.
    let app = &window.hands.app;
    let (webs, prep) = (app.held::<Webs>().expect("webs"), app.held::<Prep>().expect("prep"));
    let event = neue_core::kotlinx::constant(r#"{"id":"","name":"","date":""}"#);
    let read = prep.odds(app, webs.deck(&first), webs.selected(), &event, ALL_VERSIONS);
    assert!(read.shares.contains(&(second.clone(), now)), "{:?}", read.shares);
}

#[test]
fn a_phone_s_event_changes_it_too() {
    let mut window = Window::over(Form::Phone { tall: true }, (1080, 7000), 2.625, PageId::Format);
    let second = window.ids()[1].clone();
    window.hands.app.with(|webs: &mut Webs, _| webs.view = neue_pages::webs::View::Event);
    window.settled();
    let name = format!("format:room:{second}");
    window.tap(&name);
    assert_eq!(window.hands.app.menu.as_ref().map(|menu| menu.name.as_str()), Some("share"));
}

/// A `.ydkw` has such decks, their shares and the plans against them, and is the same web when it is opened again.
#[test]
fn a_file_of_the_field_brings_them_back() {
    let mut window = field();
    window.click("siding:to:m:m-river");
    window.click("siding:join");
    window.settled();
    let joined = window.ids().last().cloned().expect("a deck");
    let web = window.web();
    window.hands.app.with(|webs: &mut Webs, app| webs.share(app, &web.id, &joined, Some(15)));
    let (names, plan) = (window.names(), river(&window));
    let text = window.hands.app.held::<Webs>().map(|webs| webs.file_text(&window.web()).expect("written"));
    window.hands.app.with(|webs: &mut Webs, app| {
        webs.open(app, &text.expect("a file")).expect("kept").expect("a web");
    });
    window.settled();
    assert_ne!(window.web().id, web.id, "a web of its own");
    assert_eq!(window.names(), names);
    let again = window.ids().last().cloned().expect("a deck");
    assert_eq!(window.deck(&again).entry.deck.total_cards(), 0);
    assert_eq!(window.web().entry(&again).and_then(|e| e.share), Some(15));
    let own = plans(&window, &window.ids()[0]);
    let against = own.against(Some(&again), None).expect("its plan");
    assert_eq!((&against.first, &against.second), (&plan.first, &plan.second));
}

// ---- what its critic and the first stranger met ----------------------------------------------------------------------

/// Two decks of the person's in no web, and an event on `date` that `one` is taken to, on the field `web`.
fn event(window: &mut Window, date: &str, web: Option<&str>) {
    window.keep("one", "One of mine", &[0, 0, 1], None);
    window.keep("two", "Another of mine", &[2, 2, 3], None);
    let web = web.map_or("null".to_string(), |id| format!("\"{id}\""));
    let one = format!(r#"{{"id":"e","name":"Winter Regional","date":"{date}","deckId":"one","webId":{web}}}"#);
    let doc = format!(r#"{{"events":[{one}],"active":"e"}}"#);
    window.prepare(neue_core::kotlinx::constant(&doc));
}

/// Keeps `siding` with the deck, as if it had been written before.
fn hold(window: &mut Window, deck: &str, siding: &DeckSiding) {
    window.hands.app.with(|webs: &mut Webs, app| webs.save_siding(app, deck, siding)).expect("kept");
    window.settled();
}

/// The field with a River Clock of its own, which the deck sided has `m-field` against, before or after `m-river` in its file.
fn two_rivers(written: bool, river_last: bool) -> (Window, String) {
    let mut window = field();
    let (first, web) = (window.ids()[0].clone(), window.web().id);
    let there = window.hands.app.with(|webs: &mut Webs, app| webs.expect(app, &web, "River Clock", None));
    let there = there.expect("a deck");
    let (mut siding, river) = (plans(&window, &first), river(&window));
    let blank = Matchup { id: "m-field".into(), deck_id: Some(there.clone()), ..Matchup::default() };
    let other = if written { Matchup { first: river.second.clone(), ..blank } } else { blank };
    siding.matchups.push(Matchup { name: "River Clock".into(), ..other });
    if river_last {
        siding.matchups.reverse();
    }
    hold(&mut window, &first, &siding);
    window.click("siding:to:m:m-river");
    (window, there)
}

#[test]
fn a_plan_is_never_put_beside_another_against_the_same_deck() {
    for river_last in [false, true] {
        let (mut window, there) = two_rivers(true, river_last);
        let first = window.ids()[0].clone();
        let (before, decks) = (plans(&window, &first), window.ids());
        window.click("siding:join");
        window.settled();
        says(&window, "This deck has a plan against \u{201c}River Clock\u{201d} in Winter Regional already.");
        assert_eq!((plans(&window, &first), window.ids()), (before, decks), "nothing was touched");
        assert!(window.has("siding:join") && window.has(&format!("siding:to:{there}")));
        // One with nothing written gives its place.
        let (mut window, there) = two_rivers(false, river_last);
        let was = river(&window);
        window.click("siding:join");
        window.settled();
        let against: Vec<Matchup> = plans(&window, &window.ids()[0])
            .matchups
            .into_iter()
            .filter(|m| m.deck_id.as_deref() == Some(&*there))
            .collect();
        assert_eq!(against, [Matchup { deck_id: Some(there), ..was }]);
    }
}

#[test]
fn a_mirror_is_a_deck_of_its_own() {
    let mut window = field();
    let (first, mine, count) = (window.ids()[0].clone(), window.names()[0].clone(), window.ids().len());
    add(&mut window, &mine);
    let mirror = window.ids().last().cloned().expect("a deck");
    assert_eq!((window.ids().len(), window.deck(&mirror).entry.deck.total_cards()), (count + 1, 0));
    assert_ne!(mirror, first);
    says(&window, &format!("vs {mine}"));
    // The same for one made by that name before.
    let mut window = field();
    let mut siding = plans(&window, &first_of(&window));
    for m in siding.matchups.iter_mut().filter(|m| m.id == "m-river") {
        m.name.clone_from(&mine);
    }
    let first = first_of(&window);
    hold(&mut window, &first, &siding);
    window.click("siding:to:m:m-river");
    window.click("siding:join");
    window.settled();
    let against = river(&window).deck_id.expect("a deck");
    assert_ne!(against, first);
    assert_eq!((window.ids().len(), window.deck(&against).entry.name), (count + 1, mine));
    assert!(!window.has("siding:to:m:m-river"));
}

fn first_of(window: &Window) -> String {
    window.ids()[0].clone()
}

#[test]
fn a_field_whose_day_is_past_is_only_the_deck_s_that_was_taken_there() {
    let mut window = Window::desk(PageId::Format);
    let web = window.web().id;
    let today = window.hands.app.with(|prep: &mut Prep, _| prep.today());
    for (date, there) in [("2020-01-04", false), (today.as_str(), true), ("2120-01-04", true), ("", true)] {
        event(&mut window, date, Some(&web));
        let count = window.ids().len();
        side(&mut window, "two");
        assert_eq!(window.mentions("The field of Winter Regional"), there, "{date:?}");
        add(&mut window, &format!("Made-up of {date}"));
        assert_eq!(window.ids().len(), count + usize::from(there), "{date:?}");
        side(&mut window, "one");
        says(&window, "The field of Winter Regional");
        assert!(!window.mentions("The event is set to"), "it is this one");
    }
}

/// The likely order: met at locals and written on Siding, then an event, then the name again on Prep.
#[test]
fn one_made_on_siding_comes_with_its_plans_and_cards_when_prep_names_it() {
    let mut window = Window::desk(PageId::Format);
    event(&mut window, "2120-01-04", None);
    side(&mut window, "one");
    add(&mut window, "Made-up Lantern");
    window.click("siding:card:main:0");
    let was = plans(&window, "one").matchups.first().cloned().expect("a matchup");
    assert_eq!((was.deck_id.as_deref(), was.covers.len(), was.first.out.len()), (None, 1, 1));
    window.hands.app.with(|prep: &mut Prep, _| prep.tab = Tab::Plan);
    window.go(PageId::Prep);
    window.click("prep:in:foe");
    window.typed("made-up lantern");
    window.key("enter");
    window.settled();
    let now = plans(&window, "one").matchups;
    let deck = now[0].deck_id.clone().expect("the field's deck");
    assert_eq!(now, [Matchup { deck_id: Some(deck.clone()), ..was.clone() }]);
    assert_eq!(covers(&window, &deck), was.covers);
    says(&window, "1 card");
    // Pressed, it is where its name and its cards are changed; and Siding has them.
    window.click(&format!("prep:foe:known:{deck}"));
    says(&window, "Edit opponent");
    says(&window, "Its cards, 1 of 3");
    window.click("opponent:done");
    window.settled();
    assert_eq!(window.hands.shell.page(), PageId::Prep);
    side(&mut window, "one");
    window.click(&format!("siding:to:{deck}"));
    says(&window, "vs made-up lantern");
}

#[test]
fn a_name_changed_loses_no_plan_of_any_deck() {
    let mut window = Window::desk(PageId::Format);
    let web = window.web().id;
    event(&mut window, "2120-01-04", Some(&web));
    // Another deck's plan stands against the name alone, as one made before the field was does.
    let siding = DeckSiding { matchups: vec![Matchup { note: "Kept".into(), ..named("Kettles") }] };
    hold(&mut window, "two", &siding);
    let id = window.hands.app.with(|webs: &mut Webs, app| webs.expect(app, &web, "Kettles", Some("one")));
    let id = id.expect("a deck");
    window.hands.app.with(|webs: &mut Webs, app| webs.rename_deck(app, &id, "Copper Kettles")).expect("renamed");
    let kept = plans(&window, "two").against(Some(&id), Some("Copper Kettles")).cloned().expect("its plan");
    assert_eq!((kept.note.as_str(), kept.id.as_str()), ("Kept", "m-named"));
}

#[test]
fn its_cards_changed_alone_write_to_no_other_deck() {
    let mut window = Window::desk(PageId::Format);
    let web = window.web().id;
    event(&mut window, "2120-01-04", Some(&web));
    let siding = DeckSiding { matchups: vec![named("Kettles")] };
    hold(&mut window, "two", &siding);
    let id = window.hands.app.with(|webs: &mut Webs, app| webs.expect(app, &web, "Kettles", None)).expect("a deck");
    side(&mut window, "one");
    let before = window.kept();
    window.click(&format!("siding:to:{id}"));
    window.click("siding:edit");
    window.click("opponent:find");
    window.typed("Kettle");
    let kettle = window.hands.app.builder.cards.cards().iter().find(|c| c.name.contains("Kettle")).expect("one").id;
    window.click(&format!("opponent:pick:{}", kettle.0));
    window.click("opponent:done");
    window.settled();
    assert_eq!(covers(&window, &id), [kettle]);
    assert_eq!(window.kept(), before, "every deck as it was, its time too");
}

/// Two made by one name: the one pressed goes in, and the other stays.
#[test]
fn of_two_by_a_name_the_one_pressed_is_put_in_the_field() {
    for twin_first in [true, false] {
        let mut window = field();
        let first = first_of(&window);
        let mut siding = plans(&window, &first);
        let twin = Matchup { note: "The twin".into(), ..named("River Clock") };
        siding.matchups.insert(if twin_first { 0 } else { siding.matchups.len() }, twin.clone());
        hold(&mut window, &first, &siding);
        window.click("siding:to:m:m-river");
        let was = river(&window);
        window.click("siding:join");
        window.settled();
        let joined = window.ids().last().cloned().expect("a deck");
        assert_eq!(river(&window), Matchup { deck_id: Some(joined.clone()), ..was });
        assert_eq!(plans(&window, &first).by_id(Some("m-named")), Some(&twin), "{twin_first}");
        assert!(window.has("siding:to:m:m-named") && window.has(&format!("siding:to:{joined}")));
        // And pressed in its turn, the twin is refused, since the other has its plan there.
        window.click("siding:to:m:m-named");
        window.click("siding:join");
        window.settled();
        assert_eq!(plans(&window, &first).by_id(Some("m-named")), Some(&twin));
        says(&window, "Remove one of the two first.");
    }
}

fn named(name: &str) -> Matchup {
    Matchup { id: "m-named".into(), name: name.into(), ..Matchup::default() }
}

#[test]
fn the_deck_sided_is_changed_among_the_person_s_own() {
    let mut window = Window::desk(PageId::Format);
    let web = window.web().id;
    event(&mut window, "2120-01-04", Some(&web));
    side(&mut window, "one");
    add(&mut window, "Made-up Lantern");
    window.click("siding:as");
    let menu = window.menu();
    let at =
        |words: &str| menu.iter().position(|row| row.contains(words)).unwrap_or_else(|| panic!("{words}: {menu:?}"));
    let heads =
        [at("Your decks"), at("Another of mine"), at("One of mine"), at("In Winter Regional"), at("Marsh Choir")];
    assert!(heads.is_sorted(), "{menu:?}");
    assert!(!menu.iter().any(|row| row.contains("Made-up Lantern")), "a name has nothing to side: {menu:?}");
    window.click("menu:sideas:two");
    window.settled();
    says(&window, "The event is set to One of mine.");
    says(&window, "Another of mine");
    // Among the decks of a web of no event it is as it was.
    window.prepare(neue_core::kotlinx::constant("{}"));
    let first = first_of(&window);
    side(&mut window, &first);
    window.click("siding:as");
    assert!(!window.menu().iter().any(|row| row.contains("Your decks")));
}

#[test]
fn an_opponent_put_in_one_event_s_field_is_not_in_another_s() {
    let mut window = Window::desk(PageId::Format);
    let web = window.web().id;
    event(&mut window, "2120-01-04", Some(&web));
    side(&mut window, "one");
    add(&mut window, "Made-up Lantern");
    let count = window.ids().len();
    // A new event has no field of its own until one is written for it.
    window.hands.app.with(|prep: &mut Prep, app| prep.new_event(app));
    window.go(PageId::Prep);
    side(&mut window, "one");
    assert!(!window.mentions("The field of") && !window.mentions("Made-up Lantern"), "{:?}", window.said());
    window.go(PageId::Prep);
    window.click("prep:in:foe");
    window.typed("Paper Comet");
    window.key("enter");
    window.settled();
    side(&mut window, "one");
    add(&mut window, "Salt Clock");
    let webs = window.hands.app.held::<Webs>().expect("webs");
    let of = |web: &neue_core::stored::generated::DeckWeb| -> Vec<String> {
        webs.decks_of(web).iter().map(|d| d.entry.name.clone()).collect()
    };
    let first = webs.library().by_id(Some(&web)).expect("the first field");
    let second = webs.library().webs.iter().find(|w| w.id != web).expect("the second");
    assert_eq!((first.entries.len(), of(second)), (count, vec!["Paper Comet".to_string(), "Salt Clock".to_string()]));
    assert!(!of(first).iter().any(|name| name == "Salt Clock" || name == "Paper Comet"));
}

/// The second stranger's way into a page with nothing on it: an opponent known by its name, opened as if it were a deck.
#[test]
fn a_name_is_never_sided_and_never_opened_as_a_deck() {
    let mut window = Window::desk(PageId::Format);
    let web = window.web().id;
    event(&mut window, "2120-01-04", Some(&web));
    let id = window.hands.app.with(|webs: &mut Webs, app| webs.expect(app, &web, "Copper Kettles", Some("one")));
    let id = id.expect("a deck");
    window.settled();
    // Its tile opens what there is of it, and the builder keeps its deck.
    let caption = |window: &Window, id: &str| {
        let name = format!("format:tile:{id}");
        window.hands.page.presses().into_iter().find(|(p, _)| p.name == name).and_then(|(p, _)| p.caption.clone())
    };
    assert_eq!(caption(&window, &id).as_deref(), Some("Name and cards"));
    assert_eq!(caption(&window, &first_of(&window)).as_deref(), Some("Open"));
    let on = window.hands.app.builder.deck_id.clone();
    window.click(&format!("format:tile:{id}"));
    says(&window, "Edit opponent");
    window.click("opponent:cancel");
    assert_eq!((window.hands.shell.page(), &window.hands.app.builder.deck_id), (PageId::Format, &on));
    // Opened on the builder from its menu all the same, Siding sides the deck taken to the event, against it.
    library::load(&mut window.hands.app, &id);
    window.go(PageId::Siding);
    says(&window, "One of mine");
    says(&window, "vs Copper Kettles");
    // And the deck sided is changed from there, with something in the menu.
    window.click("siding:as");
    assert!(window.menu().iter().any(|row| row.contains("Another of mine")), "{:?}", window.menu());
    window.click("menu:sideas:two");
    window.settled();
    says(&window, "Another of mine");
    // From a deck of the field itself the person's own are there too.
    let first = first_of(&window);
    side(&mut window, &first);
    window.click("siding:as");
    assert!(window.menu().iter().any(|row| row.contains("One of mine")), "{:?}", window.menu());
}

#[test]
fn an_event_is_read_as_the_deck_taken_there_when_none_of_the_field_is_the_person_s() {
    let mut window = Window::desk(PageId::Format);
    let (web, ids) = (window.web().id, window.ids());
    event(&mut window, "2120-01-04", Some(&web));
    window.hands.app.with(|webs: &mut Webs, app| {
        for id in &ids {
            webs.star(app, &web, id, false);
        }
    });
    window.settled();
    for view in [1, 2] {
        window.click(&format!("format:view:{view}"));
        window.settled();
        assert!(!window.mentions("None of these decks is marked as yours."), "{view}: {:?}", window.said());
    }
    // Another field than the event's still asks whose it is.
    let other = window.hands.app.with(|webs: &mut Webs, app| webs.create(app, "Another Field"));
    window.hands.app.with(|webs: &mut Webs, app| webs.expect(app, &other, "Copper Kettles", None)).expect("a deck");
    window.settled();
    says(&window, "None of these decks is marked as yours.");
}

#[test]
fn a_share_on_a_tile_is_pressed_and_one_typed_on_prep_is_written_over() {
    let mut window = Window::desk(PageId::Format);
    let web = window.web();
    let (id, was) = web.entries.iter().find_map(|e| e.share.map(|s| (e.deck_id.clone(), s))).expect("a share");
    let share = |window: &Window| window.web().entry(&id).and_then(|e| e.share);
    let on = window.hands.app.builder.deck_id.clone();
    window.click(&format!("format:room:{id}"));
    let now = if was == 25 { 30 } else { 25 };
    window.click(&format!("menu:share:{now}"));
    window.settled();
    assert_eq!((share(&window), &window.hands.app.builder.deck_id), (Some(now), &on), "and no deck was opened");
    event(&mut window, "2120-01-04", Some(&web.id));
    window.hands.app.with(|prep: &mut Prep, _| prep.tab = Tab::Plan);
    window.go(PageId::Prep);
    window.click(&format!("prep:in:share:{id}"));
    assert_eq!(share(&window), Some(now), "a press changes nothing");
    window.typed("40");
    assert_eq!(share(&window), Some(40));
    window.key("enter");
    // Expected again by its name, its share is asked for as it is for a new one: written over.
    let name = window.hands.app.held::<Webs>().and_then(|w| w.deck(&id)).expect("it").entry.name.clone();
    window.click("prep:in:foe");
    window.typed(&name);
    window.key("enter");
    window.typed("15");
    assert_eq!(share(&window), Some(15));
    window.key("enter");
    window.click(&format!("prep:in:share:{id}"));
    window.key("escape");
    assert_eq!(share(&window), Some(15), "and neither does leaving it");
}

#[test]
fn a_card_to_pick_says_its_name() {
    let mut window = field();
    window.click("siding:new");
    window.click("opponent:find");
    window.typed("Kettle");
    let card = window.hands.app.builder.cards.cards().iter().find(|c| c.name.contains("Kettle")).expect("one").clone();
    let caption = |window: &Window, name: &str| {
        window.hands.page.presses().into_iter().find(|(p, _)| p.name == name).and_then(|(p, _)| p.caption.clone())
    };
    let pick = format!("opponent:pick:{}", card.id.0);
    assert_eq!(caption(&window, &pick), Some(format!("Add {}", card.name)));
    window.click(&pick);
    assert_eq!(caption(&window, &pick), Some(format!("Remove {}", card.name)));
    assert_eq!(caption(&window, &format!("opponent:take:{}", card.id.0)), Some(format!("Remove {}", card.name)));
}

/// The critic's: a deck of the person's own, expected by its name and not built yet, is a deck to build and no opponent.
#[test]
fn a_deck_of_one_s_own_with_no_cards_yet_is_built_and_never_sided_against() {
    let mut window = Window::desk(PageId::Format);
    let web = window.web().id;
    event(&mut window, "2120-01-04", Some(&web));
    let id = window.hands.app.with(|webs: &mut Webs, app| {
        let id = webs.expect(app, &web, "Copper Kettles", Some("one")).expect("a deck");
        webs.star(app, &web, &id, true);
        id
    });
    window.settled();
    says(&window, "No cards yet");
    window.click(&format!("format:tile:{id}"));
    window.settled();
    assert_eq!(window.hands.shell.page(), PageId::Builder);
    assert_eq!(window.hands.app.builder.deck_id.as_deref(), Some(&*id));
    window.go(PageId::Siding);
    assert!(!window.mentions("vs Copper Kettles"), "{:?}", window.said());
}

#[test]
fn the_person_s_decks_keep_their_order_and_a_phone_says_which_the_event_is_set_to() {
    let mut window = Window::phone(PageId::Format);
    let web = window.web().id;
    event(&mut window, "2120-01-04", Some(&web));
    side(&mut window, "one");
    add(&mut window, "Made-up Lantern");
    says(&window, "Nothing yet: tap a card below");
    assert!(!window.mentions("The event is set to"));
    let decks = |window: &mut Window| {
        window.click("siding:as");
        let rows: Vec<String> = window.menu().iter().filter(|r| r.contains("of mine")).cloned().collect();
        window.key("escape");
        rows
    };
    let before = decks(&mut window);
    window.click("siding:as");
    window.click("menu:sideas:two");
    window.settled();
    says(&window, "The event is set to One of mine.");
    assert_eq!(decks(&mut window), before);
}

/// A newcomer's: another deck sided, then the first opened from Decks again. It was on the builder all along, and Siding went on
/// siding the other.
#[test]
fn a_deck_opened_is_the_one_sided_even_where_the_builder_had_it() {
    let mut window = Window::desk(PageId::Format);
    let web = window.web().id;
    event(&mut window, "2120-01-04", Some(&web));
    library::load(&mut window.hands.app, "one");
    window.go(PageId::Siding);
    window.click("siding:as");
    window.click("menu:sideas:two");
    window.settled();
    says(&window, "The event is set to One of mine.");
    // Turned away from and back to, it is kept; a deck opened ends it.
    window.go(PageId::Prep);
    window.go(PageId::Siding);
    says(&window, "The event is set to One of mine.");
    library::load(&mut window.hands.app, "one");
    window.go(PageId::Siding);
    assert!(!window.mentions("The event is set to"), "{:?}", window.said());
    window.click("siding:as");
    window.click("menu:sideas:two");
    window.settled();
    library::open_kept(&mut window.hands.app, "one");
    window.go(PageId::Siding);
    assert!(!window.mentions("The event is set to"), "{:?}", window.said());
}

#[test]
fn an_opponent_given_another_name_is_drilled_by_it() {
    let mut window = Window::desk(PageId::Format);
    let web = window.web().id;
    event(&mut window, "2120-01-04", Some(&web));
    side(&mut window, "one");
    add(&mut window, "Copper Kettles");
    window.click("siding:card:main:0");
    let id = window.ids().last().cloned().expect("it");
    window.hands.app.with(|webs: &mut Webs, app| webs.rename_deck(app, &id, "Tin Kettles")).expect("renamed");
    window.hands.app.with(|prep: &mut Prep, _| prep.tab = Tab::Drills);
    window.go(PageId::Prep);
    says(&window, "vs Tin Kettles");
    assert!(!window.mentions("Copper Kettles"), "{:?}", window.said());
}

#[test]
fn a_new_opponent_s_name_is_typed_at_once_at_a_desk_and_asked_for_on_a_phone() {
    for desk in [true, false] {
        let mut window = if desk { Window::desk(PageId::Format) } else { Window::phone(PageId::Format) };
        let first = first_of(&window);
        side(&mut window, &first);
        window.click("siding:new");
        let field = window.hands.shell.field(&window.hands.app).map(str::to_string);
        assert_eq!(field.as_deref(), desk.then_some(""));
        if desk {
            window.typed("Copper Kettles");
            window.click("opponent:done");
            window.settled();
            says(&window, "vs Copper Kettles");
        }
    }
}
