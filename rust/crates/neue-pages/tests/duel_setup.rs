//! New duel: whose decks, whose names and where, each kept as it is chosen, and the duel dealt from them.

use neue_pages_common as common;

use std::sync::Arc;

use common::bench::until;
use common::table::Table;
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::{Deck, DeckEntry};
use neue_core::search::card_index::CardIndex;
use neue_pages::builder::Form;
use neue_pages::effects::Effects;
use neue_store::decks::{self, StoredDeck};

fn app() -> Table {
    Table::bare(Form::Desk, (1920, 1080), 1.0)
}

/// The same over a library: the builder's own deck in it, and another.
fn stocked() -> Table {
    let mut t = app();
    let ids: Vec<CardId> = t.window.hands.app.builder.cards.cards().iter().map(|c| c.id).collect();
    let library = t.window.hands.app.library.as_deref().expect("a library");
    let deck = |from: usize| Deck { main: ids[from..from + 5].repeat(8), extra: vec![ids[from]], ..Deck::default() };
    for (id, name, from) in [("own", "Paper Comet", 0), ("other", "Tin Harbour", 7)] {
        let (id, name, notes) = (id.to_string(), name.to_string(), String::new());
        let entry = DeckEntry { id, name, deck: deck(from), created_at: 1, updated_at: 1, notes };
        decks::put(library, &StoredDeck { entry, extended: None }).expect("kept");
    }
    let builder = &mut t.window.hands.app.builder;
    (builder.deck_id, builder.name) = (Some("own".into()), "Paper Comet".into());
    t
}

fn menu(t: &mut Table, name: &str) -> Vec<String> {
    t.click(name);
    let rows = t.window.menu();
    t.key("escape");
    rows
}

fn seats(t: &Table) -> Vec<neue_core::duel::log::SeatSetup> {
    t.duel().game.as_ref().expect("a duel").header.seats.clone()
}

#[test]
fn each_seat_has_a_deck_of_the_library_and_the_builders_first() {
    let mut t = stocked();
    t.click("duel:bar:new");
    t.click("duel:setup:who:1");
    assert_eq!(menu(&mut t, "duel:setup:mine"), ["Paper Comet (the builder)", "Tin Harbour"], "each once");
    assert_eq!(menu(&mut t, "duel:setup:theirs"), ["Paper Comet (the builder)", "Tin Harbour"]);
    t.click("duel:setup:theirs");
    t.choose("Tin Harbour");
    t.click("duel:setup:theirs");
    assert_eq!(t.window.chosen(), ["Tin Harbour"], "what is chosen is marked in the menu");
    t.key("escape");
    t.click("duel:setup:mine");
    assert_eq!(t.window.chosen(), ["Paper Comet (the builder)"]);
    t.key("escape");
    for words in ["Choose the your deck", "Choose the across the table"] {
        assert!(t.everything().iter().any(|w| w == words), "{words}");
    }
    t.click("duel:setup:deal");
    assert!(!t.window.hands.app.dialog_open());
    let dealt = seats(&t);
    let builder = &t.window.hands.app.builder.deck;
    assert_eq!(dealt[0].main, builder.main.iter().map(|c| c.0).collect::<Vec<_>>());
    assert_eq!(dealt[0].extra, builder.extra.iter().map(|c| c.0).collect::<Vec<_>>());
    assert_eq!((dealt[0].deck_id.as_deref(), dealt[0].deck_name.as_str()), (Some("own"), "Paper Comet"));
    assert_eq!(
        (dealt[1].deck_id.as_deref(), dealt[1].deck_name.as_str(), dealt[1].extra.len()),
        (Some("other"), "Tin Harbour", 1)
    );
    // Kept: the next opens as this one was dealt.
    let duel = &t.window.hands.app.settings().duel;
    assert_eq!((duel.deck_id.as_deref(), duel.opponent_deck_id.as_deref()), (Some("own"), Some("other")));
    t.click("duel:bar:new");
    assert!(t.window.mentions("Tin Harbour") && t.window.mentions("Paper Comet (the builder)"));
    // One player's table is kept too.
    t.click("duel:setup:mine");
    t.choose("Tin Harbour");
    t.click("duel:setup:who:0");
    t.click("duel:setup:deal");
    let header = t.duel().game.as_ref().expect("a duel").header.clone();
    assert!(header.solo && !header.opening_roll && header.seats[1].main.is_empty());
    assert_eq!((header.seats[0].deck_name.as_str(), header.seats[1].name.as_str()), ("Tin Harbour", "Player 2"));
    t.click("duel:bar:new");
    assert!(t.window.mentions("No one is across the table."), "{:?}", t.window.said());
}

#[test]
fn names_are_typed_kept_and_never_the_old_ones() {
    let mut t = app();
    t.window.hands.app.update_settings(|s| s.duel.names = vec!["You".into(), " ".into()]);
    t.click("duel:bar:new");
    t.click("duel:setup:who:1");
    assert!(t.window.says("Player 1") && t.window.says("Player 2"), "{:?}", t.window.said());
    let keys = |t: &mut Table, words: &str| {
        for _ in 0..8 {
            t.window.key("backspace");
        }
        t.window.typed(words);
    };
    t.click("duel:setup:me");
    keys(&mut t, "Robin");
    t.click("duel:setup:them");
    keys(&mut t, "Sam");
    t.window.key("enter");
    t.window.typed("x");
    assert!(t.window.says("Robin") && t.window.says("Sam"), "each its own, and Enter lets the keys go");
    t.click("duel:setup:deal");
    assert_eq!(seats(&t).iter().map(|s| s.name.as_str()).collect::<Vec<_>>(), ["Robin", "Sam"]);
    assert_eq!(t.window.hands.app.settings().duel.names, ["Robin", "Sam"]);
    t.click("duel:bar:new");
    assert!(t.window.says("Robin") && t.window.says("Sam"));
    t.key("escape");
    t.window.hands.app.update_settings(|s| s.duel.names = vec!["OPPONENT".into()]);
    t.click("duel:bar:new");
    assert!(t.window.says("Player 1") && t.window.says("Player 2"));
}

/// B189: a table for one says which deck it deals, where a duel for two says who sits there. A deck with no name leaves the
/// seat's.
#[test]
fn a_test_hand_says_which_deck_it_deals() {
    let mut t = stocked();
    t.click("duel:test");
    assert!(t.window.says("Paper Comet") && !t.window.says("Player 1"), "{:?}", t.window.said());
    t.click("duel:bar:new");
    t.click("duel:setup:who:1");
    t.click("duel:setup:theirs");
    t.choose("Tin Harbour");
    t.click("duel:setup:deal");
    assert!(t.window.says("Player 1") && t.window.says("Player 2"), "{:?}", t.window.said());
    let mut t = stocked();
    t.window.hands.app.builder.name = " ".into();
    t.window.hands.app.update_settings(|s| s.duel.names = vec!["Robin".into()]);
    t.click("duel:test");
    assert!(t.window.says("Robin"), "{:?}", t.window.said());
}

/// Its name goes on under itself where a phone has no room for it beside the table, and is never cut by the window's edge.
#[test]
fn a_long_decks_name_stays_in_the_window() {
    let mut t = Table::bare(Form::Phone { tall: true }, (1080, 2400), 2.625);
    t.window.hands.app.builder.name = "Radiant Lantern Midrange for Sunday".into();
    t.click("duel:test");
    let (width, height) = t.window.hands.size;
    let edge = t.window.cut([width - 8, height * 4 / 5, width, height * 9 / 10]);
    assert!(edge.chunks(4).all(|p| p == &edge[..4]), "nothing is written at the window's edge");
}

/// The last of what waits had no width on a phone, and could not be chosen (B1470).
#[test]
fn every_choice_of_what_waits_has_its_place() {
    for (form, size, density) in [
        (Form::Phone { tall: true }, (360, 740), 1.0),
        (Form::Phone { tall: true }, (1080, 2400), 2.625),
        (Form::Desk, (1920, 1080), 1.0),
    ] {
        let mut t = Table::bare(form, size, density);
        t.click("duel:test");
        t.key("ctrl shift n");
        t.click("duel:setup:who:3");
        t.click("duel:setup:where:1");
        for (i, kept) in ["off", "activations", "summons", "always"].into_iter().enumerate() {
            let name = format!("duel:setup:windows:{i}");
            let at = t.window.hands.page.press_at(&name).expect("it is there");
            assert!((at[2] - at[0]) / density > 60.0 && at[2] <= size.0 as f32, "{size:?}: {name} at {at:?}");
            t.click(&name);
            assert_eq!(t.window.hands.app.settings().duel.windows, kept);
        }
    }
}

/// Two duels of one moment are two deals, and the roll is as it is set.
#[test]
fn each_deal_is_its_own() {
    let mut t = app();
    let deal = |t: &mut Table| {
        t.click("duel:bar:new");
        t.click("duel:setup:who:1");
        t.click("duel:setup:deal");
        t.duel().game.as_ref().expect("a duel").header.clone()
    };
    let (one, two) = (deal(&mut t), deal(&mut t));
    assert_ne!(one.seed, two.seed);
    assert!(one.opening_roll && !one.solo && one.id == format!("d{}", one.created) && one.created > 1_700_000_000_000);
    t.window.hands.app.update_settings(|s| s.duel.opening_roll = false);
    assert!(!deal(&mut t).opening_roll);
    // Its key again over the dialog opens no second one.
    t.click("duel:bar:new");
    t.key("ctrl shift n");
    t.key("escape");
    assert!(!t.window.hands.app.dialog_open());
}

#[test]
fn a_deck_with_nothing_to_draw_is_not_dealt() {
    let mut t = app();
    t.window.hands.app.builder.deck = Deck::default();
    t.click("duel:bar:new");
    t.click("duel:setup:deal");
    assert_eq!(t.note(), "That deck has no Main Deck to draw from.");
    assert!(t.window.says("New duel") && t.duel().game.is_none(), "the dialog stays");
    t.click("duel:setup:cancel");
    assert!(!t.window.hands.app.dialog_open());
}

/// Where the duel is changes what is asked; what is chosen is in medium and the rest quiet.
#[test]
fn the_places_and_the_code() {
    let mut t = app();
    t.click("duel:bar:new");
    t.window.is_set(&[("tm", "Test hand"), ("tq", "A friend"), ("tm", "Shuffle and draw"), ("l", "Who you play")]);
    t.click("duel:setup:who:3");
    assert!(!t.window.has("duel:setup:where:3"), "no Lounge where no door can be opened");
    t.window.is_set(&[
        ("l", "Where"),
        ("tm", "Open a table here"),
        ("tq", "Join their table"),
        ("tm", "Their activations wait"),
        ("tm", "Never"),
    ]);
    t.click("duel:setup:windows:2");
    t.click("duel:setup:pass:1");
    t.window.is_set(&[
        ("tm", "Activations and summons wait"),
        ("tq", "Their activations wait"),
        ("tm", "5 s"),
        ("tq", "Never"),
    ]);
    // The last of them ran off the row's end on a phone with larger letters.
    let (form, size) = (t.window.hands.app.builder.form, t.window.hands.size);
    for name in ["duel:setup:where:2", "duel:setup:where:1"] {
        t.window.hands.brings(Form::Phone { tall: true }, (360, 740), 1.3, name);
    }
    (t.window.hands.app.builder.form, t.window.hands.size, t.window.hands.app.font_scale) = (form, size, 1.0);
    t.window.settled();
    t.click("duel:setup:where:2");
    // The code's field alone has the keys, and Enter in it joins.
    t.click("duel:setup:me");
    t.window.key("enter");
    assert_eq!(t.note(), "", "Enter in a name joins nothing");
    t.click("duel:setup:code");
    t.window.hands.typed("k7q");
    t.still();
    assert!(t.window.says("k7q"), "{:?}", t.window.said());
    t.window.key("enter");
    assert_eq!(t.note(), "That is not a table's code");
    t.window.hands.typed("2");
    t.still();
    assert!(t.window.says("k7q2"), "and the keys stay in it");
    let code = neue_core::duel::net::pair_code::encode(&neue_core::duel::net::pair_code::Table {
        host: "192.0.2.7".into(),
        port: 4_321,
        secret: 9,
    });
    for _ in 0..4 {
        t.window.key("backspace");
    }
    t.window.hands.typed(&code.expect("a code"));
    t.still();
    assert_eq!(t.window.why_not("duel:setup:join"), None);
    t.window.key("enter");
    assert_eq!(t.note(), "There is no network here to join a table on");
    t.click("duel:setup:cancel");
    assert!(!t.window.hands.app.dialog_open());
}

/// The keys are in the field last pressed and in no other place.
#[test]
fn a_press_elsewhere_takes_the_keys_from_a_name() {
    let mut t = app();
    t.click("duel:bar:new");
    t.click("duel:setup:who:1");
    for elsewhere in ["duel:setup:mine", "duel:setup:who:1"] {
        t.click("duel:setup:me");
        t.click(elsewhere);
        if t.window.hands.app.menu.is_some() {
            t.key("escape");
        }
        t.window.typed("zz");
        assert!(!t.window.mentions("zz"), "{elsewhere}: {:?}", t.window.said());
    }
    // The deck across the table is the one it was the last time, and the person's own is the builder's.
    let mut t = stocked();
    t.window.hands.app.update_settings(|s| {
        s.duel.deck_id = Some("other".into());
        s.duel.opponent_deck_id = Some("own".into());
    });
    t.click("duel:bar:new");
    for (menu, kept) in [("mine", "Paper Comet (the builder)"), ("theirs", "Paper Comet (the builder)")] {
        t.click(&format!("duel:setup:{menu}"));
        assert_eq!(t.window.chosen(), [kept]);
        t.key("escape");
    }
    t.key("escape");
    t.duels(|_, _| ());
    t.window.hands.app.go(neue_pages::shell::PageId::Duel, Some("test".into()));
    t.window.settled();
    if t.duel().game.is_some() {
        assert_eq!(seats(&t)[1].name, "Player 2");
    }
}

/// B181: Ai was once set to take its seat's turns; a later duel for two says that it still does, and gives a way out.
#[test]
fn a_duel_for_two_dealt_while_ai_still_plays_says_so() {
    let mut t = stocked();
    t.window.hands.app.update_settings(|s| s.ai.enabled = true);
    let deal = |t: &mut Table, across: &str| {
        t.click("duel:bar:new");
        t.click(if across.is_empty() { "duel:setup:who:0" } else { "duel:setup:who:1" });
        if !across.is_empty() {
            t.click("duel:setup:theirs");
            t.choose(across);
        }
        t.click("duel:setup:deal");
        t.window.hands.app.notes.said().map(|n| n.words().to_string())
    };
    assert_eq!(deal(&mut t, "Tin Harbour"), None, "both seats are the person's");
    let ai = t.window.hands.app.assistant().to_string();
    t.window.hands.app.update_settings(|s| (s.duel.ai_player, s.duel.ai_plays) = ("model".into(), true));
    assert_eq!(deal(&mut t, ""), None, "one player's table has no seat for it");
    assert_eq!(deal(&mut t, "Tin Harbour"), Some(format!("{ai} plays Player 2 in this duel.")));
    assert!(t.window.says("Play both seats"), "{:?}", t.window.said());
    t.click("shell:note");
    assert!(!t.window.hands.app.settings().duel.ai_plays);
    // The app's own player is chosen by its name, and goes where both sides are chosen.
    t.window.hands.app.update_settings(|s| (s.duel.ai_player, s.duel.ai_plays) = ("search".into(), true));
    assert_eq!(deal(&mut t, "Tin Harbour"), None);
    assert!(!t.window.hands.app.settings().duel.ai_plays);
    t.window.hands.app.update_settings(|s| (s.ai.enabled, s.duel.ai_plays) = (false, true));
    assert_eq!(deal(&mut t, "Tin Harbour"), None, "Ai is off");
}

/// A pool with monsters that need no effect, beside the ones it had.
fn with_plain_monsters(t: &mut Table) {
    let builder = &mut t.window.hands.app.builder;
    let plain = (1..=14).map(|i| Card {
        id: CardId(900_000_500 + i),
        name: format!("Plain Lamp {i}"),
        type_name: "Normal Monster".into(),
        frame_type: "normal".into(),
        atk: Some(1_000 + i * 50),
        def: Some(1_000),
        level: Some(if i > 12 { 5 } else { 4 }),
        ..Card::default()
    });
    builder.cards = Arc::new(CardIndex::build(builder.cards.cards().iter().cloned().chain(plain).collect()));
}

/// Whoever had chosen how fast and how knowing the other seat is, is told that a duel with the app chose otherwise.
#[test]
fn a_choice_of_ones_own_is_said_to_be_changed_for_the_app() {
    for (pace, told) in [(None, false), (Some(0), true)] {
        let mut t = app();
        t.window.hands.app.update_settings(|s| s.duel.ai_pace = pace.unwrap_or(s.duel.ai_pace));
        t.click("duel:bar:new");
        t.click("duel:setup:who:2");
        t.click("duel:setup:deal");
        assert_eq!(t.note().starts_with("The app plays slowly enough to follow"), told, "{}", t.note());
    }
}

/// The app across the table is one of the four, with a deck it can play, and nothing has to be found on the table: it takes its
/// turns, its hand is not seen, and it plays a card.
#[test]
fn the_app_is_somebody_to_play() {
    let mut t = stocked();
    with_plain_monsters(&mut t);
    neue_pages::effects::start(&mut t.window.hands.app);
    until(&mut t, "the effects read", |t| t.window.hands.app.held::<Effects>().is_some_and(|e| e.loaded));
    t.window.hands.app.update_settings(|s| (s.ai.enabled, s.duel.opening_roll) = (true, false));
    t.click("duel:bar:new");
    t.click("duel:setup:who:2");
    assert!(t.window.mentions("It needs no account and no network."), "{:?}", t.window.said());
    assert!(t.window.says("Plain monsters\u{2026}") && t.window.says("The app can play every card of this deck."));
    // A deck of effects nobody has written is said to be one.
    t.click("duel:setup:theirs");
    t.choose("Tin Harbour");
    assert!(t.window.mentions("The app can play no card of this deck"), "{:?}", t.window.said());
    assert!(
        t.window.mentions("Of the decks here it plays \u{201c}Plain monsters\u{201d} best."),
        "{:?}",
        t.window.said()
    );
    // Each deck says in the list how much of it the app can play (B1876), and in no list of the person's own.
    assert_eq!(
        menu(&mut t, "duel:setup:theirs"),
        ["Paper Comet (the builder) | plays 0 of 55", "Tin Harbour | plays 0 of 41", "Plain monsters | plays 40 of 40"]
    );
    assert_eq!(menu(&mut t, "duel:setup:mine"), ["Paper Comet (the builder)", "Tin Harbour"]);
    // Nothing is said of it while the effects are still being read, as the app starts.
    let read = |t: &mut Table, loaded| {
        t.window.hands.app.with(|effects: &mut Effects, _| effects.loaded = loaded);
        t.window.hands.lay_out();
    };
    read(&mut t, false);
    assert!(t.window.says("Its deck") && !t.window.mentions("The app can play"), "{:?}", t.window.said());
    read(&mut t, true);
    t.click("duel:setup:theirs");
    t.choose("Plain monsters");
    t.click("duel:setup:deal");
    assert_eq!(t.note(), "", "whom one plays was just chosen");
    assert_eq!(t.window.hands.app.settings().duel.ai_pace, 900, "its moves can be watched");
    t.window.hands.app.update_settings(|s| s.duel.ai_pace = 0);
    let across = seats(&t).remove(1);
    assert_eq!((across.name.as_str(), across.deck_id, across.main.len()), ("The app", None, 40));
    assert_eq!(t.duel().viewers(&t.window.hands.app), [0], "its hand is its own");
    t.key("shift n");
    until(&mut t, "its turn", |t| t.state().turn == 3);
    assert!(t.state().seats[1].monsters.iter().any(Option::is_some), "{:?}", t.log());
    // It is there again the next time, and gone once both sides are the person's.
    t.click("duel:bar:new");
    assert!(t.window.says("Its deck") && t.window.says("Plain monsters\u{2026}"));
    t.click("duel:setup:who:1");
    assert!(!menu(&mut t, "duel:setup:theirs").contains(&"Plain monsters".to_string()));
    t.click("duel:setup:deal");
    let duel = &t.window.hands.app.settings().duel;
    assert!(!duel.ai_plays && duel.knowledge == "all" && seats(&t)[1].name == "Player 2");
}

/// A turn it can do nothing in is said, not passed without a word; and with Ai turned off, it is not offered.
#[test]
fn the_app_says_when_it_can_play_nothing_and_is_not_there_with_ai_off() {
    let mut t = stocked();
    t.window.hands.app.update_settings(|s| (s.ai.enabled, s.duel.opening_roll) = (true, false));
    t.click("duel:bar:new");
    t.click("duel:setup:who:2");
    t.click("duel:setup:deal");
    t.key("shift n");
    until(&mut t, "its turn", |t| t.state().turn == 3);
    assert_eq!(t.note(), "The app has nothing it can play, and ends its turn.");
    t.window.hands.app.update_settings(|s| s.ai.enabled = false);
    t.click("duel:bar:new");
    assert!(!t.window.has("duel:setup:who:2") && t.window.has("duel:setup:who:3"));
}

/// Who plays is chosen in one place, whatever was chosen before: a second press lands on a choice, and not on what came there (B1875).
#[test]
fn who_plays_keeps_its_place_whatever_is_chosen() {
    for (form, size, density) in [
        (Form::Desk, (1440, 900), 1.0),
        (Form::Desk, (1024, 702), 1.0),
        (Form::Tablet, (2560, 1600), 2.0),
        (Form::Phone { tall: true }, (720, 1600), 2.0),
        (Form::Phone { tall: false }, (1600, 720), 2.0),
    ] {
        for letters in [1.0, 2.0] {
            let mut t = Table::bare(form, size, density);
            t.window.hands.app.font_scale = letters;
            t.window.hands.app.update_settings(|s| s.ai.enabled = true);
            t.click("duel:bar:new");
            let who = |t: &Table| [0, 1, 2, 3].map(|i| t.window.hands.page.whole(&format!("duel:setup:who:{i}")));
            let was = who(&t);
            assert!(was.iter().all(Option::is_some));
            for next in [1, 2, 3, 0, 3, 1, 0, 2] {
                t.click(&format!("duel:setup:who:{next}"));
                assert_eq!(who(&t), was, "{form:?} {size:?}, letters {letters}: {next}");
            }
        }
    }
}

/// Dealt from New duel with `who` across the table.
fn dealt_with(t: &mut Table, who: usize) {
    t.click("duel:bar:new");
    t.click(&format!("duel:setup:who:{who}"));
    t.click("duel:setup:deal");
}

/// That each sees their own hand is so in a duel against the app, and no setting's: two people at one screen find theirs as they
/// left it, and Ai's knowledge is as it was chosen for Ai.
#[test]
fn a_duel_against_the_app_changes_no_setting_of_two_people_or_ai() {
    let turns = |t: &Table| t.duel().takes_turns(&t.window.hands.app);
    let eyes = |t: &Table| t.duel().viewers(&t.window.hands.app);
    for (chosen, shown) in [("seat", vec![0]), ("all", vec![0, 1])] {
        let mut t = stocked();
        with_plain_monsters(&mut t);
        t.window.hands.app.update_settings(|s| {
            (s.ai.enabled, s.duel.opening_roll, s.duel.knowledge) = (true, false, chosen.into());
            s.duel.ai_knowledge = "full".into();
        });
        let kept = |t: &Table| {
            let duel = &t.window.hands.app.settings().duel;
            (duel.knowledge.clone(), duel.ai_knowledge.clone())
        };
        dealt_with(&mut t, 1);
        assert_eq!((eyes(&t), turns(&t)), (shown.clone(), chosen == "seat"));
        dealt_with(&mut t, 2);
        assert_eq!(eyes(&t), [0], "its hand is its own");
        assert_eq!(t.duel().ai_knows(&t.window.hands.app), "self", "and so is the person's");
        // The same once the app was closed and the duel is taken up again.
        t.opened_again();
        assert_eq!((eyes(&t), t.duel().ai_knows(&t.window.hands.app)), (vec![0], "self"));
        // Both hands opened from Table, in this duel alone.
        t.click("duel:bar:table");
        t.choose("Both hands face-up");
        assert_eq!(eyes(&t), [0, 1]);
        t.click("duel:bar:table");
        t.choose("Only this seat's eyes");
        assert_eq!(eyes(&t), [0]);
        t.click("duel:bar:table");
        t.choose("Both hands face-up");
        dealt_with(&mut t, 2);
        assert_eq!(eyes(&t), [0], "the next one begins as they all do");
        dealt_with(&mut t, 1);
        assert_eq!((eyes(&t), turns(&t)), (shown, chosen == "seat"), "as the two had it");
        assert_eq!(kept(&t), (chosen.to_string(), "full".to_string()));
        assert_eq!(t.duel().ai_knows(&t.window.hands.app), "full");
    }
}
