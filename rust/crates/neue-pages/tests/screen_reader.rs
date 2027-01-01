//! The page as a screen reader has it, and nothing else: every page's controls named and in a state, a dialog that keeps the
//! reader inside it, a list that says where it is in it, and a deck built, searched, saved and put in groups by a hand that
//! sees only the tree.

use neue_pages_common as common;

use std::collections::BTreeSet;

use common::hands::Hands;
use neue_core::settings::settings_catalog::SettingsTopic;
use neue_kit::reader::{Does, PAGE, Said, What};
use neue_pages::builder::Form;
use neue_pages::desk::{Ask, Input};
use neue_pages::shell::PageId;

/// Somebody who hears the page and never sees it.
struct Listener {
    hands: Hands,
}

impl Listener {
    fn at(form: Form, size: (i32, i32), density: f32) -> Self {
        Listener { hands: Hands::on(common::scene(), form, size, density) }
    }

    fn desk() -> Self {
        Self::at(Form::Desk, (1920, 1080), 1.0)
    }

    fn page(&self) -> Said {
        self.hands.page.said()
    }

    /// The only thing of that kind so called; what there is, when there is none.
    fn thing(&self, what: What, name: &str) -> Said {
        let page = self.page();
        let all = page.all();
        let found: Vec<&&Said> = all.iter().filter(|s| s.what == what && s.name == name).collect();
        let there = || all.iter().filter(|s| s.what == what).map(|s| s.name.clone()).collect::<Vec<_>>();
        assert!(!found.is_empty(), "no {what:?} called {name:?}, but {:?}", there());
        (*found[0]).clone()
    }

    fn ask(&mut self, said: &Said, ask: Ask) {
        self.hands.clock += 1_000;
        let outcome = self.hands.dispatch(Input::Asked(&said.does, ask));
        assert!(outcome.handled, "{ask:?} of {:?} {:?} did nothing", said.what, said.name);
        self.hands.lay_out();
    }

    fn press(&mut self, what: What, name: &str) {
        let said = self.thing(what, name);
        assert!(!said.off, "{name:?} cannot be pressed: {:?}", said.more);
        self.ask(&said, Ask::Press);
    }

    /// `topic` opened in Settings, from its index where it is not on the page.
    fn turns(&mut self, topic: SettingsTopic) {
        let entry = |at: Option<usize>| at.expect("an entry");
        let place = entry(SettingsTopic::ENTRIES.iter().position(|t| *t == topic));
        let names = [format!("settings:family:{}", topic.family().ordinal()), format!("settings:topic:{place}")];
        self.hands.app.go(PageId::Settings, None);
        self.hands.lay_out();
        if self.stands(What::Opens, "Topics") {
            self.press(What::Opens, "Topics");
        }
        for name in names {
            // A family that is open has its topics under it already.
            let there = |name: &str| self.hands.page.presses().iter().any(|(press, _)| press.name == name);
            if there(&name) && !(name.contains("family") && there(&format!("settings:topic:{place}"))) {
                self.hands.dispatch(Input::Asked(&Does::Press(name), Ask::Press));
                self.hands.lay_out();
            }
        }
        if self.stands(What::Button, "Done") {
            self.press(What::Button, "Done");
        }
        self.thing(What::Heading, topic.title());
    }

    /// Whether there is one of that kind so called.
    fn stands(&self, what: What, name: &str) -> bool {
        self.page().all().iter().any(|said| said.what == what && said.name == name)
    }

    /// The names in the list called `name`, in order.
    fn listed(&self, name: &str) -> Vec<String> {
        let page = self.page();
        let list = page.all().into_iter().find(|s| s.what == What::List && s.name.starts_with(name));
        let list = list.unwrap_or_else(|| panic!("no list called {name}"));
        list.inside.iter().filter(|s| s.what == What::Item).map(|s| s.name.clone()).collect()
    }
}

/// What is wrong with a tree by itself: a control with no name, two things with one number, a thing past its list.
fn faults(page: &Said, of: &str) -> Vec<String> {
    let mut wrong = Vec::new();
    let mut ids = BTreeSet::new();
    for said in page.all() {
        if !ids.insert(said.id) || said.id == 0 {
            wrong.push(format!("{of}: {:?} has another's number", said.name));
        }
        let pressed = matches!(said.does, Does::Press(_) | Does::Hands(_));
        if pressed && said.name.trim_matches(' ').is_empty() {
            wrong.push(format!("{of}: {:?} is pressed and has no name", said.does));
        }
        if pressed && ["\u{2212}", "+", "\u{d7}", "\u{2039}", "\u{203a}", "/"].contains(&said.name.as_str()) {
            wrong.push(format!("{of}: {:?} is called {:?}", said.does, said.name));
        }
        let state = matches!(said.what, What::Switch | What::Choice);
        if state && said.on.is_none() {
            wrong.push(format!("{of}: {:?} says neither on nor off", said.name));
        }
        if said.place.is_some_and(|(at, of)| at >= of) {
            wrong.push(format!("{of}: {:?} is past its list", said.name));
        }
        if said.at[2] <= said.at[0] || said.at[3] <= said.at[1] {
            wrong.push(format!("{of}: {:?} stands nowhere", said.name));
        }
    }
    wrong
}

#[test]
fn everything_to_press_on_every_page_has_a_name_and_a_state() {
    let mut wrong = Vec::new();
    let forms = [
        (Form::Desk, (1920, 1080), 1.0),
        (Form::Tablet, (2560, 1600), 2.0),
        (Form::Phone { tall: true }, (1080, 2400), 2.625),
    ];
    for (form, size, density) in forms {
        for page in PageId::ALL {
            let mut at = Listener::at(form, size, density);
            at.hands.app.go(page, None);
            at.hands.dispatch(Input::Tick);
            at.hands.lay_out();
            let said = at.page();
            assert!(!said.inside.is_empty(), "{page:?} says nothing");
            wrong.extend(faults(&said, &format!("{page:?} {}", form.name())));
        }
    }
    let wrong: BTreeSet<String> = wrong.into_iter().collect();
    assert!(wrong.is_empty(), "{} wrong:\n{}", wrong.len(), wrong.into_iter().collect::<Vec<_>>().join("\n"));
}

/// What a finger can press on the page and nobody is told of: its name, where it is on the screen.
fn untold(at: &Listener, of: &str) -> Vec<String> {
    let page = at.page();
    let told: BTreeSet<&str> = page
        .all()
        .iter()
        .filter_map(|said| match &said.does {
            Does::Press(name) | Does::Hands(name) | Does::Scrolls(name) => Some(name.as_str()),
            Does::Nothing | Does::Stands(_) => None,
        })
        .collect();
    let presses = at.hands.page.presses();
    let seen = presses.iter().filter(|(press, [l, t, r, b])| !press.hands && !press.holds() && r > l && b > t);
    let lost = seen.filter(|(press, _)| !told.contains(press.name.as_str()));
    lost.map(|(press, _)| format!("{of}: {}", press.name)).collect()
}

#[test]
fn everything_to_press_on_every_page_and_in_every_setting_is_told() {
    let mut lost = BTreeSet::new();
    let forms = [
        (Form::Desk, (1920, 1080), 1.0),
        (Form::Tablet, (2560, 1600), 2.0),
        (Form::Phone { tall: true }, (1080, 2400), 2.625),
    ];
    for (form, size, density) in forms {
        let mut at = Listener::at(form, size, density);
        for page in PageId::ALL {
            at.hands.app.go(page, None);
            at.hands.dispatch(Input::Tick);
            at.hands.lay_out();
            lost.extend(untold(&at, &format!("{page:?} {}", form.name())));
        }
        for topic in SettingsTopic::ENTRIES {
            at.turns(topic);
            lost.extend(untold(&at, &format!("{topic:?} {}", form.name())));
        }
    }
    assert!(lost.is_empty(), "{} are not told:\n{}", lost.len(), lost.into_iter().collect::<Vec<_>>().join("\n"));
}

#[test]
fn a_deck_is_built_by_the_tree_alone() {
    let mut at = Listener::desk();
    // A new deck, from the commands.
    at.hands.dispatch(Input::Key("n", true, false, false));
    at.hands.lay_out();
    assert_eq!(at.listed("Main deck"), Vec::<String>::new());
    // The pool says how many there are and which this is.
    let pool = at.listed("Card pool");
    let first = at.thing(What::Item, &pool[0]);
    let (place, of) = first.place.expect("a place in the pool");
    assert!(place == 0 && of > pool.len(), "{place} of {of}, {} heard", pool.len());
    // Picked out, it says so, and what is written on it is read beside the deck.
    at.ask(&first, Ask::Press);
    assert_eq!(at.thing(What::Item, &pool[0]).on, Some(true));
    // Added by its own other press, and again by the button beside its count.
    assert_eq!(first.also.as_deref(), Some("Add to the deck"));
    at.ask(&first, Ask::Other);
    let name = pool[0].clone();
    assert_eq!(at.listed("Main deck, 1 card"), std::slice::from_ref(&name));
    let one = at.thing(What::Item, &format!("{name}, 1 in the deck"));
    at.ask(&one, Ask::Press);
    let more = at.page();
    let more = more
        .all()
        .into_iter()
        .find(|s| s.does == Does::Press("inspect:copies:main:more".into()))
        .cloned()
        .expect("One more");
    at.ask(&more, Ask::Press);
    assert_eq!(at.listed("Main deck, 2 cards").len(), 2);
    // One further down the pool: the list moved on until it is heard.
    let list = at.thing(What::List, "Card pool");
    let (by, most) = list.scrolled.expect("a list says where it is");
    assert!(by == 0 && most > 0);
    at.ask(&list, Ask::On);
    let later = at.listed("Card pool");
    assert!(!later.iter().any(|own| own.starts_with(&name)), "it moved on: {later:?}");
    assert!(at.thing(What::List, "Card pool").scrolled.expect("still").0 > 0);
    let other = at.thing(What::Item, &later[3]);
    at.ask(&other, Ask::Other);
    let list = at.thing(What::List, "Card pool");
    at.ask(&list, Ask::Back);
    assert_eq!(at.listed("Card pool")[0], format!("{name}, 2 in the deck"));
    // Taken out where it stands in the deck.
    let mut deck = at.listed("Main deck");
    deck.extend(at.listed("Extra deck"));
    assert_eq!(deck.len(), 3);
    let own = at.page();
    let own =
        own.all().into_iter().find(|s| s.also.as_deref() == Some("Remove from the deck")).cloned().expect("a card");
    at.ask(&own, Ask::Other);
    assert_eq!(at.hands.app.builder.deck.total_cards(), 2);
    // And taken back.
    at.press(What::Button, "Undo");
    assert_eq!(at.hands.app.builder.deck.total_cards(), 3);
}

#[test]
fn the_search_is_a_field_that_says_what_is_in_it() {
    let mut at = Listener::desk();
    let field = at.page();
    let field =
        field.all().into_iter().find(|s| s.what == What::Field && s.name != "Deck name").cloned().expect("the search");
    assert_eq!((field.name.as_str(), field.value.as_deref()), ("Search 60 cards", Some("")));
    at.ask(&field, Ask::Focus);
    assert!(at.hands.app.builder.search_focused, "the keys are in it");
    at.hands.typed("heron");
    let page = at.page();
    let field = page.find(field.id).expect("the same field");
    assert_eq!((field.name.as_str(), field.value.as_deref()), ("Search 60 cards", Some("heron")));
    assert!(at.listed("Card pool").iter().all(|name| name.contains("Heron")));
}

#[test]
fn a_dialog_keeps_the_reader_inside_it_and_a_menu_does() {
    let mut at = Listener::desk();
    let page = at.page();
    at.hands.app.run(neue_core::input::desk_shortcuts::DeskAction::Help);
    at.hands.dispatch(Input::Tick);
    at.hands.lay_out();
    let help = at.page();
    assert_eq!(help.inside[0].what, What::Dialog, "{:?}", help.inside.iter().map(|s| &s.name).collect::<Vec<_>>());
    assert!(!help.inside[0].name.is_empty());
    assert!(help.inside[1..].iter().all(|s| s.what == What::Note), "nothing under it is told");
    assert!(help.all().into_iter().any(|s| s.what == What::Heading));
    let list =
        help.all().into_iter().find(|s| s.what == What::List && s.scrolled.is_some()).cloned().expect("its list");
    at.ask(&list, Ask::On);
    let moved = at.page();
    assert!(moved.find(list.id).and_then(|s| s.scrolled).expect("the same list").0 > 0);
    at.hands.dispatch(Input::Key("escape", false, false, false));
    at.hands.lay_out();
    assert_eq!(at.page().inside.len(), page.inside.len(), "and the page again");
    // A menu, opened by the control that says it opens one, its lines each a line of a menu.
    at.press(What::Opens, "Export");
    let menu = at.page();
    assert_eq!(menu.inside[0].what, What::Menu);
    let lines = menu.all().into_iter().filter(|s| s.what == What::MenuItem).count();
    assert!(lines > 3, "{lines}");
}

#[test]
fn a_switch_says_which_it_is_and_what_cannot_be_pressed_why() {
    let mut at = Listener::desk();
    let foil = at.thing(What::Switch, "Foil");
    at.ask(&foil, Ask::Press);
    let after = at.thing(What::Switch, "Foil");
    assert_eq!((after.on, after.id), (foil.on.map(|on| !on), foil.id), "the same switch, the other way");
    let chosen: Vec<Option<bool>> =
        ["As is", "Fitted", "Separate"].map(|name| at.thing(What::Choice, name).on).to_vec();
    assert_eq!(chosen.iter().filter(|on| **on == Some(true)).count(), usize::from(at.hands.app.builder.groups_on));
    // Three copies are all there may be, so there is not one more.
    let card = at.listed("Main deck").into_iter().find(|name| {
        at.hands
            .app
            .builder
            .deck
            .main
            .iter()
            .filter(|id| at.hands.app.builder.cards.by_id(**id).is_some_and(|c| c.name == *name))
            .count()
            == 3
    });
    let card = at.thing(What::Item, &card.expect("a card with all its copies in the deck"));
    at.ask(&card, Ask::Press);
    let page = at.page();
    let more =
        page.all().into_iter().find(|s| s.off && s.does == Does::Press("inspect:copies:main:more".into())).cloned();
    let more = more.expect("One more, not to be pressed");
    let before = at.hands.app.builder.deck.clone();
    assert!(!at.hands.dispatch(Input::Asked(&more.does, Ask::Press)).handled);
    assert_eq!(at.hands.app.builder.deck, before);
}

#[test]
fn deep_zen_tells_of_the_deck_and_nothing_that_has_faded() {
    let mut at = Listener::desk();
    at.hands.app.run(neue_core::input::desk_shortcuts::DeskAction::Zen);
    at.hands.dispatch(Input::Tick);
    at.hands.wait(4_000);
    assert!(at.hands.app.zen.deep());
    let page = at.page();
    let kinds: BTreeSet<What2> = page.all().iter().map(|s| What2(format!("{:?}", s.what))).collect();
    assert!(!page.all().iter().any(|s| s.name.starts_with("Card pool") || s.what == What::Field), "{kinds:?}");
    assert_eq!(at.listed("Main deck").len(), at.hands.main());
    assert_eq!(page.id, PAGE);
}

/// A kind by its word, to be put in order.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct What2(String);

/// A card opened large is read a thing at a time, headed by its name, and what lies behind it is no button that says all of it.
#[test]
fn a_card_shown_large_is_headed_by_its_name() {
    let forms = [
        (Form::Desk, (1920, 1080), 1.0),
        (Form::Tablet, (2560, 1600), 2.0),
        (Form::Phone { tall: true }, (1080, 2400), 2.625),
    ];
    for (form, size, density) in forms {
        let mut at = Listener::at(form, size, density);
        let id = at.hands.app.builder.deck.main[0];
        let name = at.hands.app.builder.cards.by_id(id).expect("a card").name.clone();
        at.hands.app.desk.viewing = Some(id);
        at.hands.lay_out();
        at.thing(What::Heading, &name);
        let page = at.page();
        let veil = page.all().into_iter().find(|said| said.does == Does::Press("viewer:outside".into()));
        assert!(veil.is_none(), "{}: {veil:?}", form.name());
    }
}

/// A reader (`VoiceOver`) has what it comes to brought into sight, the field the keys have just gone to as well: that takes the keys from no field, or the
/// letters typed next are the page's own keys.
#[test]
fn what_is_only_looked_at_takes_the_keys_from_no_field() {
    let mut at = Listener::desk();
    at.hands.app.listened = true;
    at.hands.dispatch(Input::Key("slash", false, false, false));
    at.hands.lay_out();
    let page = at.page();
    let pressed = |said: &&Said| matches!(said.does, Does::Press(_)) && !said.off;
    let all: Vec<Said> = page.all().into_iter().filter(pressed).cloned().collect();
    assert!(all.iter().any(|said| said.what == What::Field) && all.len() > 10);
    for said in all {
        at.ask(&said, Ask::Show);
        assert_eq!(at.hands.shell.field(&at.hands.app), Some(""), "{:?} {}", said.what, said.name);
    }
    at.hands.dispatch(Input::Key("a", false, false, false));
    at.hands.dispatch(Input::Typed("a"));
    at.hands.lay_out();
    assert_eq!(at.hands.shell.field(&at.hands.app), Some("a"));
}
