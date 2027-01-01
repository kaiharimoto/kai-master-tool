//! From a deck to a hand of it, for somebody who has never done it (IMPROVEMENTS 111): *Test hand* beside the deck, and what is said at a
//! table for one until its first card is moved.

use neue_pages_common as common;

use common::table::{Table, header, onto, zone};
use common::window::Window;
use neue_core::duel::log::{DuelHeader, SeatSetup};
use neue_core::duel::state::{PileKind, ZoneKind};
use neue_pages::builder::Form;
use neue_pages::shell::PageId;

const SAID: &str = "You move the cards and do what they say. Neue keeps the zones and the count.";
const HAND: &str = "action:test-hand";
const UPRIGHT: Form = Form::Phone { tall: true };
const LYING: Form = Form::Phone { tall: false };

/// A hand of the builder's deck, drawn from wherever it is asked for.
fn dealt(form: Form, size: (i32, i32), density: f32, letters: f32) -> Table {
    let mut window = Window::bare(form, size, density);
    window.hands.app.font_scale = letters;
    window.go(PageId::Duel);
    let mut t = Table::over(window);
    t.duels(|d, app| {
        let solo = DuelHeader { solo: true, ..hand_of(app) };
        d.start(app, &solo);
    });
    t.still();
    t
}

/// The builder's deck, with nobody across from it.
fn hand_of(app: &neue_pages::shell::App) -> DuelHeader {
    let main = app.builder.deck.main.iter().map(|id| id.0).collect();
    let mine = SeatSetup { name: "Ash".into(), main, ..Default::default() };
    DuelHeader { id: "d1".into(), seats: vec![mine, SeatSetup::default()], ..Default::default() }
}

#[test]
fn a_table_for_one_says_who_moves_the_cards_until_the_first_is_moved() {
    let sizes = [
        (Form::Desk, (1440, 900), 1.0),
        (Form::Desk, (1000, 720), 1.0),
        (Form::Tablet, (2560, 1600), 2.0),
        (Form::Tablet, (1600, 2560), 2.0),
        (UPRIGHT, (1080, 2340), 3.0),
        (UPRIGHT, (720, 1280), 2.0),
        (LYING, (2340, 1080), 3.0),
    ];
    for (form, size, density) in sizes {
        for letters in [1.0, 2.0] {
            let at = format!("{form:?} {size:?} at {letters}");
            let mut t = dealt(form, size, density, letters);
            assert!(t.window.says(SAID), "{at}: {:?}", t.window.said());
            assert_eq!(t.window.said().iter().filter(|said| *said == SAID).count(), 1, "{at}: once");
            let card = t.hand(0)[0];
            t.put(card, zone(0, ZoneKind::Monster, 1));
            t.still();
            assert!(!t.window.says(SAID), "{at}: whoever moved one knows");
            t.duels(|d, app| d.undo(app));
            t.still();
            assert!(t.window.says(SAID), "{at}: back at the deal it is said again");
            t.put(card, onto(0, PileKind::Gy));
            t.still();
            assert!(!t.window.says(SAID), "{at}");
        }
    }
}

#[test]
fn it_is_said_nowhere_else_and_never_aloud_by_itself() {
    let mut t = dealt(Form::Desk, (1440, 900), 1.0, 1.0);
    t.window.hands.app.listened = true;
    // The turn goes on, a card is drawn, the pointer leaves the table: it stands there to be read, and is told to nobody.
    for press in ["n", "d"] {
        t.key(press);
        t.still();
        assert!(t.window.says(SAID), "{press}: no card was moved by hand");
    }
    let aloud: Vec<String> = t.window.hands.app.aloud.said().into_iter().map(|said| said.name).collect();
    assert!(!aloud.iter().any(|said| said.contains("You move the cards")), "{aloud:?}");

    t.window.hands.app.update_settings(|s| s.duel.auto_effects = true);
    t.still();
    assert!(!t.window.says(SAID), "there cards do play themselves");
    t.window.hands.app.update_settings(|s| s.duel.auto_effects = false);

    // A replay of it, and a duel played on from the middle of one.
    t.duels(|d, app| assert!(d.save_replay(app, "Kept")));
    let id = t.duel().library.replays[0].id.clone();
    assert!(t.duels(|d, _| d.open_replay(&id, None)));
    t.still();
    assert!(!t.window.says(SAID), "a replay is read");
    t.duels(|d, _| d.close_replay());
    t.still();
    assert!(t.window.says(SAID));

    let two = header(&t.window);
    t.duels(|d, app| d.start(app, &two));
    t.still();
    assert!(!t.window.says(SAID), "somebody sits across");
}

/// The builder with `n` cards in its Main Deck, some of them put in since it was kept.
fn builder(form: Form, size: (i32, i32), density: f32, n: usize) -> Window {
    let mut w = Window::over(form, size, density, PageId::Builder);
    let main = &mut w.hands.app.builder.deck.main;
    let card = main[0];
    main.resize(n, card);
    w.hands.app.builder.dirty = true;
    w.settled();
    w
}

#[test]
fn a_deck_of_forty_is_tried_out_from_beside_its_name_and_is_there_as_it_was() {
    for (n, offered) in [(0, false), (39, false), (40, true), (60, true), (61, true)] {
        let mut w = builder(Form::Desk, (1440, 900), 1.0, n);
        assert_eq!(w.has(HAND), offered, "{n} cards");
        if !offered {
            continue;
        }
        let state = |w: &Window| {
            let b = &w.hands.app.builder;
            (b.deck.clone(), b.deck_id.clone(), b.name.clone(), b.dirty)
        };
        let was = state(&w);
        w.click(HAND);
        w.settled();
        assert_eq!(w.hands.app.page(), PageId::Duel);
        let mut t = Table::over(w);
        assert_eq!((t.hand(0).len(), t.pile(0, PileKind::Deck).len()), (5, n - 5), "what is in it now, kept or not");
        assert!(t.state().solo && t.window.says(SAID));
        t.window.go(PageId::Builder);
        assert_eq!(state(&t.window), was, "the deck is as it was left, its changes with it");
    }
}

/// On a phone it is the first row of *More…*, and so on a tablet held upright and in the narrowest window: there is no room before the counts.
#[test]
fn on_a_phone_it_is_the_first_row_of_more() {
    for (form, size, density) in [
        (UPRIGHT, (1080, 2340), 3.0),
        (LYING, (2340, 1080), 3.0),
        (Form::Desk, (1000, 720), 1.0),
        (Form::Tablet, (1600, 2560), 2.0),
    ] {
        for letters in [1.0, 2.0] {
            let mut w = builder(form, size, density, 40);
            w.hands.app.font_scale = letters;
            w.settled();
            assert!(!w.has(HAND), "{form:?}: {:?}", w.set());
            w.click("action:more");
            assert!(w.menu().first().is_some_and(|row| row.starts_with("Test hand")), "{form:?}: {:?}", w.menu());
            let mut w = builder(form, size, density, 39);
            w.click("action:more");
            assert!(!w.menu().iter().any(|row| row.starts_with("Test hand")), "{form:?}");
        }
    }
}

/// It stands before the counts in every window of a desk from 1,100 wide and on a tablet lying down, whatever the deck is called, and comes and goes with the fortieth
/// card without moving a word of the row.
#[test]
fn over_the_deck_it_comes_before_the_counts_and_moves_nothing() {
    let names =
        ["deck", "Paper Lanterns", "Paper Lanterns, second of its name", "Lanterns of the whole long harbour, spring"];
    for (form, size, density) in [
        (Form::Desk, (1920, 1080), 1.0),
        (Form::Desk, (1440, 900), 1.0),
        (Form::Desk, (1366, 768), 1.0),
        (Form::Desk, (1280, 800), 1.0),
        (Form::Desk, (1100, 760), 1.0),
        (Form::Tablet, (2560, 1600), 2.0),
    ] {
        for name in names {
            let at = format!("{size:?} {name}");
            let of = |w: &Window| -> Vec<(String, [f32; 4])> {
                let all = w.hands.page.presses().into_iter().map(|(press, at)| (press.name.clone(), at));
                all.filter(|(name, _)| name.starts_with("deck:")).collect()
            };
            let mut w = builder(form, size, density, 39);
            w.hands.app.builder.name = name.into();
            w.settled();
            let was = of(&w);
            assert!(!w.has(HAND), "{at}");
            let card = w.hands.app.builder.deck.main[0];
            w.hands.app.builder.deck.main.push(card);
            w.settled();
            let hand = w.hands.page.press_at(HAND).unwrap_or_else(|| panic!("{at}: {:?}", w.set()));
            let now = of(&w);
            assert_eq!(was, now, "{at}");
            for (name, b) in now {
                let apart = b[2] <= hand[0] + 0.5 || hand[2] <= b[0] + 0.5 || b[3] <= hand[1] || hand[3] <= b[1];
                assert!(apart, "{at}: {hand:?} over {name} {b:?}");
            }
        }
    }
}
