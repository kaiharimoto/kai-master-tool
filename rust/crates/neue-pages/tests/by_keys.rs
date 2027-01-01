//! The whole of the app's work by the keyboard and what is spoken alone, at a desk and on a phone: a deck changed and saved, sided,
//! a game logged, a turn played, Ai asked. Nobody here sees the page or has a pointer: they go by Tab, by the page's own keys and
//! by the name of what they stand on.
#![allow(clippy::expect_used, clippy::panic)] // A test says what is missing by failing.

use neue_pages_common as common;

use common::ai;
use common::decks::shots_of;
use common::window::Window;
use neue_core::ai::chat::SESSION_JSON;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::kotlinx;
use neue_core::model::card::CardId;
use neue_core::start::start_steps::StartStep;
use neue_kit::reader::{Does, Said, What};
use neue_pages::ai::run::{Asked, Told};
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};
use neue_pages::prep::Prep;
use neue_pages::shell::PageId;

const FORMS: [(Form, (i32, i32), f32); 2] =
    [(Form::Desk, (1920, 1080), 1.0), (Form::Phone { tall: true }, (1080, 2400), 2.625)];

/// Somebody at the keyboard, who hears where they stand.
struct Walker(Window);

impl Walker {
    fn over(page: PageId, (form, size, density): (Form, (i32, i32), f32)) -> Self {
        let mut w = Window::over(form, size, density, page);
        w.hands.app.listened = true;
        w.settled();
        Walker(w)
    }

    fn told(&self) -> Vec<Said> {
        self.0.hands.page.said().all().into_iter().cloned().collect()
    }

    fn names(&self) -> Vec<String> {
        self.told().into_iter().map(|s| s.name).filter(|name| !name.is_empty()).collect()
    }

    /// What the keys stand on, as it is told.
    fn on(&self) -> Option<Said> {
        let name = self.0.hands.shell.reads_on(&self.0.hands.app, &self.0.hands.page)?;
        let is = |s: &Said| matches!(&s.does, Does::Press(own) | Does::Hands(own) if *own == name);
        self.told().into_iter().find(is)
    }

    fn chord(&mut self, key: &str, ctrl: bool, shift: bool) {
        self.0.hands.clock += 500;
        self.0.hands.dispatch(Input::Key(key, ctrl, shift, false));
        self.0.hands.lay_out();
        self.0.settled();
    }

    fn key(&mut self, key: &str) {
        self.chord(key, false, false);
    }

    /// Tab until what is called `name` is stood on.
    fn to(&mut self, name: &str) {
        let mut met = Vec::new();
        for _ in 0..200 {
            if self.on().is_some_and(|s| s.name.starts_with(name)) {
                return;
            }
            self.key("tab");
            met.push(self.on().map(|s| s.name));
        }
        met.dedup();
        met.truncate(60);
        panic!("Tab never comes to {name}: {met:?}");
    }

    fn press(&mut self, name: &str) {
        self.to(name);
        self.key("enter");
    }

    fn typed(&mut self, words: &str) {
        self.0.typed(words);
        self.0.settled();
    }

    fn hears(&self, words: &str) -> bool {
        self.names().iter().any(|name| name.contains(words))
    }

    /// What Enter in the field would take, as it is told.
    fn among(&self) -> Option<String> {
        let name = self.0.hands.shell.reads_among(&self.0.hands.app)?;
        let is = |s: &Said| matches!(&s.does, Does::Press(own) | Does::Hands(own) if *own == name);
        self.told().into_iter().find(is).map(|s| s.name)
    }

    fn stands_on(&self) -> String {
        self.on().map(|s| s.name).unwrap_or_default()
    }

    /// What is said without the keys being on it, since it was last asked and of late.
    fn said(&self) -> Vec<String> {
        self.0.hands.app.aloud.said().into_iter().map(|said| said.name).collect()
    }

    /// The same, of all that came by now, once it is waited for.
    fn waited(&mut self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for _ in 0..200 {
            self.0.hands.wait(50);
            for words in self.said() {
                if !out.contains(&words) {
                    out.push(words);
                }
            }
        }
        out
    }

    fn cards(&self) -> usize {
        self.0.hands.app.builder.deck.total_cards()
    }
}

#[test]
fn a_deck_is_changed() {
    for at in FORMS {
        let mut w = Walker::over(PageId::Builder, at);
        w.to("Search");
        assert_eq!(w.among(), None, "nothing is sought yet");
        w.typed("made-up c");
        assert_eq!(w.among(), None, "the field alone has the keys while it is typed in");
        let first = w.said().last().cloned().expect("the first result is said");
        w.key("down");
        let second = w.among().expect("the next");
        assert!(first.contains(", 1 of ") && !first.starts_with(&second), "{first}, then {second}");
        w.key("up");
        let first = w.among().expect("the first again");
        w.key("down");
        assert_ne!(first, second);
        assert_eq!(w.stands_on(), "Search 60 cards", "the field keeps the keys");
        // The one there is room for is come to by its name.
        for _ in 0..20 {
            if w.among().as_deref() == Some("Made-up Chisel") {
                break;
            }
            w.key("up");
        }
        assert_eq!(w.among().as_deref(), Some("Made-up Chisel"));
        // Nothing of it is told while something is open over it.
        w.0.hands.app.run(DeskAction::Help);
        w.0.settled();
        assert_eq!(w.among(), None);
        w.key("escape");
        assert_eq!(w.among().as_deref(), Some("Made-up Chisel"));
        let cards = w.cards();
        w.key("enter");
        assert_eq!(w.cards(), cards + 1);
        assert!(w.among().is_some_and(|name| name.ends_with(" in the deck")), "{:?}", w.among());
        // Out of the search, and across into the deck, which no pointer has touched.
        w.key("escape");
        assert_eq!(w.on(), None, "the field let the keys go");
        w.key("right");
        assert_eq!(w.stands_on(), "Made-up Lantern");
        w.key("right");
        assert_eq!(w.stands_on(), "Made-up Heron");
        w.key("delete");
        assert_eq!((w.cards(), w.stands_on().as_str()), (cards, "Made-up Kettle"));
        w.chord("z", true, false);
        assert_eq!(w.cards(), cards + 1);
    }
}

#[test]
fn a_command_is_heard_as_it_is_come_to() {
    let mut w = Walker::over(PageId::Builder, FORMS[0]);
    w.chord("k", true, false);
    assert_eq!(w.among(), None);
    w.key("down");
    assert!(w.among().is_some(), "the next command");
    w.typed("dec");
    assert_eq!(w.among(), None, "what is typed is said, letter by letter");
    let found = w.said().last().cloned().expect("and what it finds");
    assert!(found.starts_with("Decks, Go, 1 of "), "{found}");
    w.key("down");
    assert!(w.among().is_some());
}

#[test]
fn a_turn_is_played() {
    for at in FORMS {
        let mut w = Walker::over(PageId::Duel, at);
        w.press("Test hand");
        for _ in 0..200 {
            w.0.hands.wait(50);
        }
        // Tab is the other seat's once there is one.
        w.key("down");
        w.key("right");
        assert!(w.stands_on().ends_with(", in hand, 2 of 5"), "{}", w.stands_on());
        w.key("enter");
        let verb = w.stands_on();
        while w.stands_on() != "Set" {
            w.key("down");
            assert_ne!(w.stands_on(), verb, "Set is among its verbs");
        }
        w.key("enter");
        for _ in 0..200 {
            w.0.hands.wait(50);
        }
        assert!(w.hears(", in hand, 4 of 4") && !w.hears(", in hand, 5 of 5"));
        assert!(w.names().iter().any(|name| name.contains(", Set, ")), "{:?}", w.names());
    }
}

#[test]
fn it_is_sided() {
    for at in FORMS {
        let mut w = Walker::over(PageId::Format, at);
        w.press("Lantern Parade, 20%, main 40, extra 15, side 15");
        w.0.go(PageId::Siding);
        for field in ["The matchup", "Why, going first"] {
            assert!(w.told().iter().any(|s| s.what == What::Field && s.name == field), "{field}: {:?}", w.names());
        }
        assert!(!w.hears("Side Deck coverage, going first"), "its count is no mark: {:?}", w.names());
        let out = |w: &Walker| w.told().iter().filter(|s| s.more.as_deref() == Some("Take back")).count();
        let before = out(&w);
        let turn = |s: &Said| s.more.as_deref() == Some("Side out");
        for _ in 0..200 {
            if w.on().is_some_and(|s| turn(&s)) {
                break;
            }
            w.key("tab");
        }
        assert!(w.on().is_some_and(|s| turn(&s)), "a card to side out is come to");
        w.key("enter");
        assert!(out(&w) > before);
    }
}

#[test]
fn a_game_is_logged() {
    for at in FORMS {
        let mut w = Walker::over(PageId::Prep, at);
        w.press("New event");
        assert!(w.told().iter().any(|s| s.what == What::Field && s.name == "Notes"));
        w.press("Practice");
        if at.0 != Form::Desk {
            w.press("Log a game");
        }
        w.press("Glass Heron");
        w.press("Going second");
        w.press("Won");
        assert!(w.hears("1-0-0") || w.hears("Won"), "{:?}", w.names());
        let logged = w.0.hands.app.held::<Prep>().map(|prep| prep.doc().games.len());
        assert_eq!(logged, Some(1));
    }
}

#[test]
fn ai_is_opened_and_named() {
    for at in FORMS {
        let mut w = Walker::over(PageId::Builder, at);
        w.press("Ai, idle");
        w.to("Your assistant's name");
        assert_eq!(w.on().map(|s| s.what), Some(What::Field));
        w.press("Not now");
        assert!(w.hears("Main deck, 40 cards"), "and back on the page");
    }
}

#[test]
fn ai_is_asked_and_its_answer_heard() {
    let (w, made) = ai::window(FORMS[0]);
    let mut w = Walker(w);
    w.0.hands.app.listened = true;
    w.press("Ai, idle");
    w.to("Ask Ai");
    w.typed("What does the deck want?");
    w.key("enter");
    assert!(w.hears("What does the deck want?"));
    assert!(w.said().iter().any(|said| said.ends_with(" is working.")), "{:?}", w.said());
    assert_eq!(ai::draft(&w.0), "", "it is sent");
    let mut session = made.0.borrow().begun.last().expect("begun").session.clone();
    let turn = r#"{"role":"ASSISTANT","parts":[{"type":"text","text":"It wants **two** more [[Made-up Kettle]]."}]}"#;
    session.turns.push(kotlinx::decode(turn, &SESSION_JSON).expect("a turn"));
    let over = Told::Over { problem: None, out_of_steps: false };
    ai::tell(&mut w.0, &made, [Told::Session(Box::new(session)), over]);
    assert!(w.said().iter().any(|said| said == "Ai: It wants two more Made-up Kettle."), "{:?}", w.said());
    // A question of its own, with what it heard and the cards it shows (LATER 85).
    w.to("Ask Ai");
    w.typed("Side it for me");
    w.key("enter");
    let cards = ["Made-up Kettle", "Made-up Heron"];
    let index = w.0.hands.app.builder.cards.clone();
    let ids = cards.map(|name| index.cards().iter().find(|card| card.name == name).expect("a card").id);
    let asks = |id: u64, heard: &[&str], cards: &[CardId], options: &[&str]| {
        let words = |all: &[&str]| all.iter().map(ToString::to_string).collect::<Vec<_>>();
        let (question, options, heard) = ("Which goes **out**?".into(), words(options), words(heard));
        Told::Asks { id, what: Asked::Question { question, options, multiple: false, cards: cards.to_vec(), heard } }
    };
    ai::tell(
        &mut w.0,
        &made,
        [asks(1, &["You go **first**", "They side in traps."], &ids, &["The Kettle", "The Heron"])],
    );
    let all = "Ai asks: What I heard: You go first. They side in traps. Cards: Made-up Kettle, Made-up Heron. Which goes out? The Kettle, The Heron";
    assert!(w.said().iter().any(|said| said == all), "{:?}", w.said());
    ai::tell(&mut w.0, &made, [asks(2, &[], &[], &[])]);
    assert!(w.said().iter().any(|said| said == "Ai asks: Which goes out?"), "{:?}", w.said());
    drop(made);
    let told = |name: &str| {
        let shot = shots_of("ai").into_iter().find(|shot| shot.name == name).expect("a talk");
        let (mut w, _made) = ai::open(FORMS[0]);
        ai::talk(&shot, &mut w.hands.app);
        w.settled();
        w.settled();
        Walker(w)
    };
    // A chart is heard by its values, and a card named in the words by its name.
    let charts = told("charts");
    assert!(charts.hears("Chart. 9: First 78%, Second 83%; 12: First 88%, Second 91%; 15: First 94%, Second 96%"));
    let words = told("words");
    let names: Vec<String> = words.told().into_iter().filter(|s| s.what == What::Button).map(|s| s.name).collect();
    assert!(!names.iter().any(|name| name == "Open"), "{names:?}");
    assert!(names.iter().filter(|name| *name == "Made-up Kettle").count() >= 2, "{names:?}");
}

#[test]
fn what_is_one_of_several_says_which_and_what_is_alike_says_whose() {
    let w = Walker::over(PageId::Builder, FORMS[1]);
    let dock: Vec<(String, Option<bool>)> = w
        .told()
        .into_iter()
        .filter(|s| ["Deck", "Split", "Pool", "Cards", "Details"].contains(&s.name.as_str()))
        .map(|s| (s.name, s.on))
        .collect();
    assert_eq!(dock.iter().filter(|(_, on)| *on == Some(true)).count(), 2, "{dock:?}");
    assert_eq!(dock.iter().filter(|(_, on)| on.is_none()).count(), 0, "{dock:?}");
    let w = Walker::over(PageId::Format, FORMS[1]);
    for name in ["Mine, Glass Heron", "More for Glass Heron", "Glass Heron, 15%, main 40, extra 12, side 6"] {
        assert_eq!(w.names().iter().filter(|own| *own == name).count(), 1, "{name}: {:?}", w.names());
    }
    let w = Walker::over(PageId::World, FORMS[0]);
    assert!(w.hears("Files") && !w.names().iter().any(|name| name == "files Files"));
}

/// What a hand walked to before a field took the keys is pressed no more: Enter and a space are the field's.
#[test]
fn a_field_that_took_the_keys_has_enter_and_the_space() {
    let mut w = Walker::over(PageId::Builder, FORMS[0]);
    w.to("format, TCG");
    w.key("slash");
    assert_eq!(w.stands_on(), "Search 60 cards");
    w.typed("made-up chisel");
    let cards = w.cards();
    w.key("enter");
    assert!(w.0.hands.app.menu.is_none(), "the button it was at is not pressed");
    assert_eq!(w.cards(), cards + 1);
    w.key("space");
    assert!(w.0.hands.app.menu.is_none());

    let (w, _made) = ai::window(FORMS[0]);
    let mut w = Walker(w);
    w.0.hands.app.listened = true;
    w.0.settled();
    w.to("format, TCG");
    w.chord("i", true, false);
    for word in ["how", "many"] {
        w.typed(word);
        w.key("space");
        w.typed(" ");
        assert!(w.0.hands.app.menu.is_none(), "a space in a message is a space");
    }
    assert_eq!(ai::draft(&w.0), "how many ");
}

/// What nobody's keys are on is said as it comes, once each, and gone again: nothing is kept for nobody.
#[test]
fn what_comes_by_itself_is_said() {
    let mut w = Walker::over(PageId::Builder, FORMS[0]);
    w.to("Search");
    w.typed("made-up chisel");
    w.key("enter");
    assert_eq!(w.said().last().map(String::as_str), Some("Added Made-up Chisel. 71 cards"), "{:?}", w.said());
    w.key("escape");
    w.chord("z", true, false);
    assert!(w.said().iter().any(|said| said.starts_with("Removed Made-up Chisel")), "{:?}", w.said());
    w.waited();
    assert!(w.said().is_empty());
    w.0.hands.app.listened = false;
    w.chord("y", true, false);
    assert!(w.said().is_empty());

    // The groups shown or put away changes no card, and their switch says it.
    let mut w = Walker::over(PageId::Builder, FORMS[0]);
    w.press("Groups");
    assert!(w.said().is_empty(), "{:?}", w.said());

    let mut w = Walker::over(PageId::Duel, FORMS[0]);
    w.press("Test hand");
    assert_eq!(w.waited(), ["Turn 1"]);
    w.key("d");
    let drawn = w.waited();
    w.key("n");
    let phase = w.waited();
    w.chord("z", true, false);
    let back = w.waited();
    assert!(matches!(&drawn[..], [one] if one.starts_with("Player 1 draws ")), "{drawn:?}");
    assert_eq!((phase, back), (vec!["Standby Phase".to_string()], vec!["Taken back: Standby Phase".to_string()]));
}

/// A menu goes by its arrows, round at its ends, and one is chosen by Enter.
#[test]
fn a_menu_goes_by_the_arrows() {
    let mut w = Walker::over(PageId::Builder, FORMS[0]);
    w.press("format, TCG");
    assert!(w.0.hands.app.menu.is_some());
    w.key("down");
    let first = w.stands_on();
    w.key("down");
    let second = w.stands_on();
    assert!(!first.is_empty() && first != second, "{first} {second}");
    w.key("up");
    assert_eq!(w.stands_on(), first);
    w.key("down");
    w.key("enter");
    assert!(w.0.hands.app.menu.is_none());
    assert_eq!(w.stands_on(), "format, OCG");
}

/// How many settings are found is said while the search has the keys, as Kotlin says it.
#[test]
fn what_the_settings_search_finds_is_said() {
    let mut w = Walker::over(PageId::Settings, FORMS[0]);
    w.to("Find a setting");
    let notes =
        |w: &Walker| -> Vec<String> { w.told().into_iter().filter(|s| s.what == What::Note).map(|s| s.name).collect() };
    w.typed("foil");
    assert!(notes(&w).iter().any(|note| note.contains(" matching setting")), "{:?}", notes(&w));
    // And walked: down to the first, on to the next, and opened.
    w.key("down");
    let first = w.stands_on();
    w.key("tab");
    assert!(!first.is_empty() && !w.stands_on().is_empty() && w.stands_on() != first, "{first} {}", w.stands_on());
    w.key("enter");
    assert!(w.said().iter().any(|said| w.names().iter().any(|name| said.ends_with(name.as_str()))), "{:?}", w.said());
    w.key("slash");
    w.typed("zzz");
    assert!(notes(&w).iter().any(|note| note.starts_with("No settings match")), "{:?}", notes(&w));
}

/// On the pages of an event no two buttons are called alike that do another thing, and what is chosen says so.
#[test]
fn an_events_controls_say_what_they_are_of() {
    let mut w = Walker::over(PageId::Format, FORMS[0]);
    for (view, name) in [("The event", "Siding against Glass Heron, "), ("Matchups", " siding against Glass Heron")] {
        w.press(view);
        assert_eq!(w.names().iter().filter(|own| own.contains(name)).count(), 1, "{view}: {:?}", w.names());
    }
    let web = |s: &Said| s.what == What::Choice && s.on == Some(true) && s.name == "Winter Regional, 5 decks";
    assert!(w.told().iter().any(web), "{:?}", w.names());
    w.press("The field");
    w.press("Lantern Parade, 20%, main 40, extra 15, side 15");
    w.0.go(PageId::Siding);
    let turns: Vec<Option<bool>> =
        w.told().iter().filter(|s| s.name.starts_with("Going ") && s.what == What::Choice).map(|s| s.on).collect();
    assert_eq!(turns, [Some(true), Some(false)]);
}

/// What was moved last has the keys, by the arrows as by Tab (B1505): a card the arrows pick lets the button go that Tab was at, so
/// the space opens the card; and Tab goes on from where the button was. In Kotlin the space is the card's from the first, and nothing
/// Tab reaches can be pressed by it: the departure is Tab's alone.
#[test]
fn an_arrow_takes_the_keys_from_the_button_tab_was_at() {
    for at in FORMS {
        let mut w = Walker::over(PageId::Builder, at);
        w.to("Legal in TCG");
        w.key("right");
        assert_eq!(w.stands_on(), "Made-up Lantern", "and a reader is told");
        assert_eq!(w.0.hands.shell.focus_mark(&w.0.hands.page), None);
        w.key("space");
        assert!(w.0.hands.app.desk.viewing.is_some() && !w.0.hands.app.dialog_open(), "the card is opened large");
        w.key("escape");
        assert!(w.0.hands.app.desk.viewing.is_none());
        assert_eq!(w.stands_on(), "Made-up Lantern", "and has the keys again");
        // The same at the deck's end, where the arrow finds no other card.
        w.to("Legal in TCG");
        w.key("left");
        assert_eq!(w.stands_on(), "Made-up Lantern");
        w.key("tab");
        let on = w.stands_on();
        w.to("Legal in TCG");
        w.key("tab");
        assert_eq!(w.stands_on(), on, "Tab goes on from the button");
    }
}

/// A field keeps its name once something is written in it (B1510): Ai's box, whose words were its name while it was empty.
#[test]
fn a_field_that_is_written_in_keeps_its_name() {
    let (w, _made) = ai::window(FORMS[0]);
    let mut w = Walker(w);
    w.0.hands.app.listened = true;
    w.0.settled();
    // From a card the arrows picked, which has the keys no more.
    w.key("right");
    assert_eq!(w.stands_on(), "Made-up Lantern");
    w.chord("i", true, false);
    assert_eq!(w.stands_on(), "Ask Ai");
    w.typed("What does the deck want?");
    assert_eq!(w.stands_on(), "Ask Ai");
}

/// An event made is said (B1508): the page turns to it, and the keys stay on the button.
#[test]
fn an_event_that_is_made_is_said() {
    let mut w = Walker::over(PageId::Prep, FORMS[0]);
    w.press("New event");
    assert_eq!(w.said(), ["New event, a fortnight out."]);
}

/// What a dialog says as it opens is what it is for: the first start its question and not first the list of its steps (B1514), and the
/// help its sentence and not every key there is (B1511), which are lists to be gone into.
#[test]
fn a_long_dialog_says_what_it_is_for() {
    let mut w = Walker::over(PageId::Builder, FORMS[0]);
    let says = |w: &Walker| {
        let dialogs: Vec<String> = w.told().iter().filter(|s| s.what == What::Dialog).map(Said::words).collect();
        dialogs.last().cloned().expect("a dialog")
    };
    w.0.hands.app.run(DeskAction::Help);
    w.0.settled();
    assert!(says(&w).ends_with("reaches every shortcut by name."), "{}", says(&w));
    assert!(w.hears("Command palette"), "each key is there to be read");
    assert!(
        w.told().len() < 200,
        "and no more of them than are in view, or a reader is seconds about it: {}",
        w.told().len()
    );
    w.key("pagedown");
    assert!(!w.hears("Command palette"), "the next are told as they come into view");
    w.key("escape");
    neue_pages::start::show(&mut w.0.hands.app, StartStep::ENTRIES.to_vec(), 0);
    w.0.settled();
    let said = says(&w);
    assert!(said.contains("1 of 11. ") && said.contains("Light or dark. ") && !said.contains("Offline art"), "{said}");
}

/// Whose an arrow is after Tab (B1505), in every place where it is not the deck's: the button keeps the keys in a menu, a dialog,
/// the palette, Ai's box and an empty deck; what opened over a picked card gives them back to the card.
#[test]
fn an_arrow_that_picks_nothing_leaves_the_button_the_keys() {
    let desk = || Walker::over(PageId::Builder, FORMS[0]);
    let marked = |w: &Walker| w.0.hands.shell.focus_mark(&w.0.hands.page).is_some();
    for key in ["left", "right", "up", "down"] {
        let mut w = desk();
        w.key("right");
        w.to("Groups");
        assert!(marked(&w));
        w.key(key);
        assert!(!marked(&w), "{key}");
        let card = w.stands_on();
        assert!(card.starts_with("Made-up "), "{key}: {card}");
        // The palette and back: the card's still.
        w.chord("k", true, false);
        w.key("escape");
        assert_eq!((w.stands_on(), marked(&w)), (card.clone(), false), "{key}");
        // Enter is the page's own, as it is where nobody pressed Tab.
        let groups = w.0.hands.app.builder.groups_on;
        w.key("space");
        assert!(w.0.hands.app.desk.viewing.is_some(), "{key}");
        w.key("escape");
        w.key("enter");
        assert_eq!(w.0.hands.app.builder.groups_on, groups, "{key}");
    }
    // Tab goes on from the button, and Shift Tab back from it.
    let mut w = desk();
    w.to("Groups");
    w.chord("tab", false, true);
    let before = w.stands_on();
    w.key("tab");
    w.key("right");
    w.chord("tab", false, true);
    assert_eq!((w.stands_on(), marked(&w)), (before, true));
    // A menu's arrows are the menu's, and the button has the keys again.
    let mut w = desk();
    w.press("format, TCG");
    w.key("down");
    w.key("escape");
    assert_eq!((w.stands_on(), marked(&w)), ("format, TCG".into(), true));
    // A dialog's, with no field and with one.
    w.press("Legal in TCG");
    w.key("tab");
    let on = w.stands_on();
    w.key("down");
    assert_eq!((w.stands_on(), marked(&w)), (on, true));
    w.key("escape");
    assert_eq!((w.stands_on(), marked(&w)), ("Legal in TCG".into(), true));
    w.chord("k", true, false);
    w.key("down");
    w.key("escape");
    assert_eq!((w.stands_on(), marked(&w)), ("Legal in TCG".into(), true), "the palette's");
    // An empty deck has no card to pick.
    let mut w = desk();
    w.0.hands.app.builder.deck = neue_core::model::deck::Deck::default();
    w.0.settled();
    w.to("Groups");
    w.key("right");
    assert_eq!((w.stands_on(), marked(&w)), ("Groups".into(), true), "an empty deck");
    // Ai's box: its arrows are its own.
    let (own, _made) = ai::window(FORMS[0]);
    let mut w = Walker(own);
    w.0.hands.app.listened = true;
    w.0.settled();
    w.to("Groups");
    w.chord("i", true, false);
    w.typed("how");
    w.key("left");
    assert_eq!(w.stands_on(), "Ask Ai");
    w.chord("i", true, false);
    assert_eq!((w.stands_on(), marked(&w)), ("Groups".into(), true));
    // A page with nothing to pick.
    let mut w = Walker::over(PageId::Decks, FORMS[0]);
    w.to("New deck");
    w.key("down");
    assert_eq!((w.stands_on(), marked(&w)), ("New deck".into(), true));
}

/// Only an arrow that walks the page has its keys: one with Alt is the web's, and the control Tab was at keeps them.
#[test]
fn an_arrow_that_is_another_things_key_leaves_the_button_its_keys() {
    for key in ["left", "right"] {
        let mut w = Walker::over(PageId::Builder, FORMS[0]);
        w.key("right");
        w.to("Legal in TCG");
        w.0.alt(key);
        w.0.hands.lay_out();
        assert_eq!(w.stands_on(), "Legal in TCG", "{key}");
        assert!(w.0.hands.shell.focus_mark(&w.0.hands.page).is_some(), "{key}");
    }
}

/// The card let go of, a reader is told of the button Tab was at: so Enter and the space are that button's again.
#[test]
fn a_card_let_go_of_gives_the_keys_back_to_the_button() {
    let mut w = Walker::over(PageId::Builder, FORMS[0]);
    w.to("Legal in TCG");
    w.key("right");
    w.key("escape");
    assert!(w.0.hands.app.builder.selection.is_none());
    assert_eq!(w.stands_on(), "Legal in TCG");
    assert!(w.0.hands.shell.focus_mark(&w.0.hands.page).is_some());
    w.key("space");
    assert!(w.0.hands.app.desk.viewing.is_none(), "no card is opened");
    assert!(w.0.hands.app.dialog_open() || w.0.hands.app.menu.is_some(), "what the button opens is");
}

/// While the pool is searched away from the frame nothing is said to be found: what stands there is of the words before.
#[test]
fn only_what_was_found_of_the_words_is_said() {
    let mut w = Walker::over(PageId::Builder, FORMS[0]);
    w.0.hands.app.builder.away = Some(w.0.hands.app.waker.clone());
    w.0.settled();
    w.to("Search");
    w.0.typed("made-up chisel");
    for _ in 0..12_000 {
        if !w.said().is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
        w.0.settled();
    }
    assert_eq!(w.said(), ["Made-up Chisel"]);
}

/// A list walked by the arrows is walked no more once anything is typed, though it be what was written then, or its field closed.
#[test]
fn a_list_is_walked_only_from_an_arrow_on() {
    let mut w = Walker::over(PageId::Builder, FORMS[0]);
    w.chord("k", true, false);
    w.key("down");
    assert!(w.among().is_some());
    w.key("escape");
    w.chord("k", true, false);
    assert_eq!(w.among(), None, "opened again");
    w.typed("de");
    w.key("down");
    assert!(w.among().is_some());
    w.key("backspace");
    w.typed("e");
    assert_eq!(w.among(), None, "the letter is said, not the row");
}

/// The deck steps back where it is seen to, on the builder: on a page that has no steps of its own Ctrl Z and the palette's Undo take
/// nothing, and say so (B1564).
#[test]
fn ctrl_z_takes_no_step_of_a_deck_that_is_not_on_the_page() {
    let pages = [
        PageId::Decks,
        PageId::Format,
        PageId::Prep,
        PageId::World,
        PageId::Shootout,
        PageId::Mapper,
        PageId::Settings,
    ];
    for page in pages {
        let mut w = Walker::over(PageId::Builder, FORMS[0]);
        w.key("right");
        w.key("delete");
        let deck = w.0.hands.app.builder.deck.clone();
        w.0.hands.app.go(page, None);
        w.0.settled();
        w.waited();
        for (shift, words) in [(false, "Nothing to undo on this page."), (true, "Nothing to redo on this page.")] {
            w.0.hands.app.notes = neue_pages::shell::Notes::default();
            w.chord("z", true, shift);
            assert!(w.names().iter().any(|name| name == words), "{page:?}: {:?}", w.names());
            assert_eq!(w.0.hands.app.builder.deck, deck, "{page:?}");
        }
        w.0.hands.app.notes = neue_pages::shell::Notes::default();
        w.0.hands.app.run(DeskAction::Undo);
        w.0.settled();
        assert!(w.names().iter().any(|name| name == "Nothing to undo on this page."), "{page:?}: {:?}", w.names());
        assert_eq!(w.0.hands.app.builder.deck, deck, "{page:?}");
        // On the builder it is as it was.
        w.0.hands.app.go(PageId::Builder, None);
        w.0.settled();
        w.chord("z", true, false);
        assert_ne!(w.0.hands.app.builder.deck, deck);
    }
}

/// Whoever makes an opponent by ear hears what the name suggests as the letters make it another, that it suggests nothing, what the
/// search finds, and what was taken or given back (B1565).
#[test]
fn what_an_opponents_name_suggests_is_said() {
    let mut w = Walker::over(PageId::Format, FORMS[0]);
    w.press("Lantern Parade, 20%, main 40, extra 15, side 15");
    w.0.go(PageId::Siding);
    w.to("New opponent");
    w.key("enter");
    w.waited();
    w.typed("Zzzzz");
    // "Z" suggests some, "Zz" none, and the letters after it say nothing new.
    let said = w.waited();
    assert!(
        matches!(&said[..], [some, none] if some.starts_with("Suggested: ") && none.starts_with("No archetype")),
        "{said:?}"
    );
    for _ in 0..5 {
        w.key("backspace");
    }
    w.waited();
    w.typed("Made-up Lantern");
    let said = w.waited().join(" / ");
    assert!(said.contains("Suggested: Made-up Lantern"), "{said}");
    w.to("Or search the pool");
    w.typed("qqq");
    assert_eq!(w.waited().last().map(String::as_str), Some("No card by that name."));
    for _ in 0..3 {
        w.key("backspace");
    }
    w.waited();
    w.typed("Made-up A");
    let said = w.waited().join(" / ");
    assert!(said.contains("Found: Made-up A"), "{said}");
    w.key("tab");
    let card = w.stands_on();
    w.key("enter");
    assert_eq!(w.waited(), [format!("{card} added, 1 of 3")]);
    w.key("enter");
    assert_eq!(w.waited(), [format!("{card} taken out, 0 of 3")]);
}

/// A group's line says whose it is, its colour in a word and its figures, and each of the six colours which it is and whether it is
/// the one chosen (B1612).
#[test]
fn a_group_and_its_colours_are_told_apart_by_ear() {
    let mut w = Walker::over(PageId::Builder, FORMS[0]);
    if !w.0.hands.app.settings().groups_panel {
        w.key("g");
    }
    let group = w.0.hands.app.builder.groups.groups.groups.first().expect("a group").name.clone();
    w.to(&format!("{group}, red, "));
    let said = w.on().expect("the group's square").name;
    assert!(said.contains(" cards, opens ") && said.ends_with("% going second"), "{said}");
    w.0.hands.app.run(DeskAction::NewGroup);
    w.0.settled();
    let colours: Vec<(String, Option<bool>)> =
        w.told().into_iter().filter(|s| s.name.contains(", colour ")).map(|s| (s.name, s.on)).collect();
    assert_eq!(colours.len(), 6, "{colours:?}");
    assert_eq!(colours[0].0, "Red, colour 1 of 6");
    assert_eq!(colours.iter().filter(|(_, on)| *on == Some(true)).count(), 1);
}

/// A group is drawn up by the keys alone (B1611): it opens with the keys in its name, Down leaves that for the deck, and Shift Space
/// puts the card picked in it or takes it out, said each time. In the name it is a space.
#[test]
fn a_group_is_drawn_up_by_the_keys() {
    let mut w = Walker::over(PageId::Builder, FORMS[0]);
    let groups = |w: &Walker| w.0.hands.app.builder.groups.groups.clone();
    let drawn = |w: &Walker| {
        let draft = w.0.hands.app.builder.draft.as_ref().expect("a group being drawn up");
        (draft.name.clone(), draft.selection.len())
    };
    let before = groups(&w);
    w.key("n");
    w.typed("Two");
    // The window types the letter of a key nobody took.
    w.chord("space", false, true);
    w.typed(" words");
    assert_eq!(drawn(&w), ("Two words".to_string(), 0), "every letter is the name's, and a space a space");
    w.key("down");
    let first = w.stands_on();
    assert!(w.0.hands.app.builder.selection.is_some() && w.0.hands.shell.field(&w.0.hands.app).is_none());
    let news = |w: &mut Walker| {
        w.chord("space", false, true);
        w.0.hands.app.aloud.said().last().expect("said").name.clone()
    };
    assert!(news(&mut w).ends_with(&format!("{first}, in the group. 1 card.")));
    assert!(news(&mut w).ends_with(&format!("{first}, taken out of the group. 0 cards.")));
    assert!(news(&mut w).ends_with("1 card."));
    w.to("Save group");
    w.key("enter");
    let after = groups(&w);
    assert_eq!(after.groups.len(), before.groups.len() + 1);
    assert_eq!(after.groups.last().expect("the new one").name, "Two words");
    // With none being drawn up it is no key of the page's.
    w.key("right");
    let stood = groups(&w);
    w.chord("space", false, true);
    assert!(groups(&w) == stood && w.0.hands.app.desk.viewing.is_none());
}

/// The keys in a new group's name are nobody's obstacle: a click on a card puts it in and leaves the name as it was typed.
#[test]
fn a_click_puts_a_card_in_the_group_whose_name_is_being_written() {
    let mut w = Window::over(Form::Desk, (1920, 1080), 1.0, PageId::Builder);
    w.key("n");
    w.typed("Half a na");
    let at = w.hands.middle("card:main:0");
    w.click_at(at, Button::Primary);
    let draft = w.hands.app.builder.draft.as_ref().expect("still being drawn up");
    assert_eq!((draft.name.as_str(), draft.selection.len()), ("Half a na", 1));
}

/// A search come back to by its key has its words chosen, and what is typed begins anew; an arrow keeps them, along the field or down what was
/// found (LATER 87). Pressed where they stand, the caret goes there and nothing is chosen.
#[test]
fn a_search_come_back_to_begins_anew() {
    let says = |w: &Window| w.hands.shell.field(&w.hands.app).map(str::to_string);
    let chosen = |w: &mut Window| w.hands.shell.caret(&mut w.hands.app).map(|caret| (caret.from, caret.at));
    let slash = |w: &mut Window| {
        w.key("escape");
        w.key("slash");
        w.settled();
    };
    let mut w = Window::over(Form::Desk, (1920, 1080), 1.0, PageId::Builder);
    w.key("slash");
    w.typed("kettle");
    slash(&mut w);
    assert_eq!((says(&w).as_deref(), chosen(&mut w)), (Some("kettle"), Some((0, 6))));
    w.typed("her");
    assert_eq!(says(&w).as_deref(), Some("her"));
    for arrow in ["right", "left", "down"] {
        slash(&mut w);
        w.key(arrow);
        w.typed("o");
        let now = if arrow == "left" { "oher" } else { "hero" };
        assert_eq!(says(&w).as_deref(), Some(now), "{arrow}");
        slash(&mut w);
        w.typed("her");
    }
    w.key("escape");
    let at = w.hands.middle("field:search");
    w.click_at(at, Button::Primary);
    w.settled();
    assert!(chosen(&mut w).is_some_and(|(from, at)| from == at), "a press puts the caret where it is");
    // From another page by its key, the advanced search, and the one in Settings.
    w.key("escape");
    w.hands.dispatch(Input::Key("f", true, true, false));
    w.settled();
    assert_eq!((says(&w).as_deref(), chosen(&mut w)), (Some("her"), Some((0, 3))));
    w.key("escape");
    w.key("escape");
    w.go(PageId::Settings);
    w.key("slash");
    w.typed("foil");
    w.hands.dispatch(Input::Key("f", true, false, false));
    w.settled();
    assert_eq!((says(&w).as_deref(), chosen(&mut w)), (Some("foil"), Some((0, 4))));
    w.typed("b");
    assert_eq!(says(&w).as_deref(), Some("b"));
}
