//! One opponent for Siding, Format and Prep, wherever it was named (`docs/improve/one-opponent.md`): one made on Siding is the
//! field's, one made before is put there with its plans, and a share is changed where it is read. None of it is Kotlin's.

mod common;

use common::window::Window;
use neue_core::model::card::CardId;
use neue_core::siding::deck_siding::{self, DeckSiding, Matchup};
use neue_pages::builder::Form;
use neue_pages::library;
use neue_pages::prep::{ALL_VERSIONS, Prep};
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
    says(&window, "Name only");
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
    let id = window.hands.app.with(|webs: &mut Webs, app| webs.expect(app, &web, " Kettles ")).expect("a deck");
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
