//! What Kotlin's own window tests hold of the builder, by their names: `BuilderDragTest`, `CarryCancelTest`,
//! `DeckAspectTest`, `HoverFrameTest` and `PoolSearchTargetTest`.

use neue_pages_common as common;

use common::hands::Hands;
use common::window::Window;
use neue_core::deck::deck_groups::{DeckGroup, DeckGroups};
use neue_core::deck::deck_groups_codec::StoredGroups;
use neue_core::model::card::CardId;
use neue_core::model::deck::{Deck, DeckSection};
use neue_core::model::unknown_card;
use neue_pages::builder::{self, Arrangement, CARD_RATIO, Form, Places, Selection};
use neue_pages::carry::{Carry, Grid, Preview, Targets};
use neue_pages::desk::{Button, Input};

/// A Main Deck of four: a card, two copies of another, and a third.
fn four(hands: &mut Hands) -> Vec<CardId> {
    let main = &hands.app.builder.deck.main;
    let mut sets: Vec<CardId> = Vec::new();
    for id in main {
        if !sets.contains(id) {
            sets.push(*id);
        }
    }
    let deck = vec![sets[0], sets[1], sets[1], sets[2]];
    hands.app.builder.set_cards(Deck { main: deck.clone(), ..Deck::default() }, "");
    deck
}

/// The Main Deck's four cards in one row of 100 × 140, banded a, a, a, b when `banded`.
fn row(ids: &[CardId], banded: bool, origin: (f32, f32), rests: Vec<(f32, f32)>) -> Targets {
    let keys = ["a", "a", "a", "b"].map(|k| Some(k.to_string())).to_vec();
    let sets = vec![ids[0].0, ids[1].0, ids[3].0];
    let places = Places {
        section: DeckSection::Main,
        card_width: 100.0,
        card_height: 140.0,
        rests,
        ids: ids.iter().map(|id| id.0).collect(),
        band_keys: banded.then_some(keys),
        band_sets: banded.then_some(sets),
    };
    let grid = Grid { places, bounds: [0.0, 0.0, 400.0, 140.0], origin };
    Targets { grids: vec![grid], pool: None, density: 1.0 }
}

fn in_a_row() -> Vec<(f32, f32)> {
    vec![(0.0, 0.0), (100.0, 0.0), (200.0, 0.0), (300.0, 0.0)]
}

#[test]
fn the_same_target_stays_still_through_a_new_layout_and_a_scroll_then_changes_the_order_once() {
    let mut hands = Hands::new(Form::Desk, 1920, 1080, 1.0);
    let ids = four(&mut hands);
    let state = &mut hands.app.builder;
    let was = state.deck.clone();
    let targets = row(&ids, true, (0.0, 0.0), in_a_row());
    let held = (ids[0], Some(DeckSection::Main), 0, (100, 140));
    let mut carry = Carry::start(state, &targets, held, (50.0, 70.0));
    carry.move_to(state, &targets, (150.0, 70.0));
    assert_eq!(carry.mark, Some((2, true)));
    let preview = carry.preview.clone();
    assert!(matches!(preview, Some(Preview::Sets(DeckSection::Main, _))), "{preview:?}");
    // The page laid out again, scrolled, its cards elsewhere: the card is still over what it was over.
    let turned = vec![(300.0, 0.0), (200.0, 0.0), (100.0, 0.0), (0.0, 0.0)];
    let again = row(&ids, true, (0.0, -35.0), turned);
    assert!(!carry.move_to(state, &again, (150.0, 35.0)));
    assert_eq!(carry.preview, preview);
    assert_eq!(carry.mark, Some((2, true)));
    assert!(carry.drop(state));
    assert_eq!(state.groups.groups.fitted, vec![ids[1], ids[0], ids[3]]);
    assert_eq!(state.deck, was, "the deck's own order is not the groups'");
}

/// B580: Auto save gave a new deck its place in the library while a card was in the air, and the card was dropped on nothing.
#[test]
fn a_card_in_the_air_as_a_new_deck_is_first_saved_lands() {
    let mut hands = Hands::new(Form::Desk, 1920, 1080, 1.0);
    let ids = four(&mut hands);
    let state = &mut hands.app.builder;
    let targets = row(&ids, false, (0.0, 0.0), in_a_row());
    for (was, now, lands) in [(None, Some("a"), true), (Some("a"), Some("a"), true), (Some("a"), Some("b"), false)] {
        state.deck_id = was.map(str::to_string);
        let before = state.deck.clone();
        let held = (ids[0], Some(DeckSection::Main), 0, (100, 140));
        let mut carry = Carry::start(state, &targets, held, (50.0, 70.0));
        carry.move_to(state, &targets, (350.0, 70.0));
        state.deck_id = now.map(str::to_string);
        assert_eq!((carry.drop(state), state.deck != before), (lands, lands), "{was:?} to {now:?}");
        state.set_cards(before, "");
    }
}

#[test]
fn a_finger_s_refusal_and_an_edit_between_never_change_the_deck() {
    let mut hands = Hands::new(Form::Tablet, 2560, 1600, 2.0);
    let ids = four(&mut hands);
    let state = &mut hands.app.builder;
    let was = state.deck.clone();
    let held = (ids[0], Some(DeckSection::Main), 0, (100, 140));
    let targets = row(&ids, true, (0.0, 0.0), in_a_row());
    let mut carry = Carry::start_by(state, &targets, held, (50.0, 152.0), true);
    carry.move_to(state, &targets, (350.0, 152.0));
    carry.move_to(state, &targets, (299.0, 152.0));
    assert!(!carry.drop(state));
    assert_eq!(state.deck, was);
    let targets = row(&ids, false, (0.0, 0.0), in_a_row());
    let mut carry = Carry::start_by(state, &targets, held, (50.0, 152.0), true);
    carry.move_to(state, &targets, (350.0, 152.0));
    let fewer = Deck { main: ids[..3].to_vec(), ..Deck::default() };
    state.set_cards(fewer.clone(), "");
    assert!(!carry.drop(state));
    assert_eq!(state.deck, fewer);
}

/// A card of the Main Deck carried by the mouse, its button still down.
fn carried() -> Hands {
    let mut hands = Hands::new(Form::Desk, 1920, 1080, 1.0);
    let from = hands.middle("card:main:13");
    hands.dispatch(Input::Moved(from.0, from.1));
    hands.dispatch(Input::Pressed(from.0, from.1, Button::Primary, false));
    for k in 1..=6_u8 {
        hands.clock += 16;
        hands.dispatch(Input::Moved(from.0 + f32::from(k) * 8.0, from.1 + f32::from(k) * 6.0));
    }
    assert!(hands.app.builder.carry.is_some(), "the card was not picked up");
    hands
}

#[test]
fn a_carry_whose_card_leaves_goes_home() {
    // The page is turned under it by a key, and by whatever else turns it: its card is on no page.
    let turns: [fn(&mut Hands); 2] = [
        |hands| {
            hands.dispatch(Input::Key("2", true, false, false));
        },
        |hands| {
            hands.app.go(neue_pages::shell::PageId::Decks, None);
            hands.dispatch(Input::Tick);
            hands.lay_out();
        },
    ];
    for turn in turns {
        let mut hands = carried();
        let deck = hands.app.builder.deck.clone();
        turn(&mut hands);
        hands.wait(2_000);
        assert!(hands.app.builder.carry.is_none(), "a carry whose card has left stayed in the air");
        assert_eq!(
            hands.shell.wakes(&hands.app, hands.clock).filter(|at| *at == i64::MIN),
            None,
            "and asks for frames"
        );
        assert_eq!(hands.app.builder.deck, deck);
    }
}

#[test]
fn a_carry_whose_deck_is_emptied_under_it_goes_nowhere() {
    let mut hands = carried();
    hands.app.builder.set_cards(Deck::default(), "");
    hands.dispatch(Input::Tick);
    hands.lay_out();
    hands.dispatch(Input::Released(700.0, 500.0, Button::Primary));
    hands.wait(2_000);
    assert!(hands.app.builder.carry.is_none());
    assert_eq!(hands.total(), 0);
}

/// Every card of the deck a card's shape, over no other and inside the paper, as `DeckAspectTest` lays it out.
fn cards_at(form: Form, (width, height): (i32, i32), density: f32, groups: Option<Arrangement>, main: usize) {
    let mut hands = Hands::new(form, width, height, density);
    let deck = &hands.app.builder.deck;
    let mut some: Vec<CardId> = Vec::new();
    for id in &deck.main {
        if !some.contains(id) && some.len() < 6 {
            some.push(*id);
        }
    }
    let next = Deck {
        main: (0..main).map(|i| some[i % 6]).collect(),
        extra: vec![deck.extra[0]; 15],
        side: (0..15).map(|i| some[(i + 2) % 6]).collect(),
    };
    let state = &mut hands.app.builder;
    state.set_cards(next, "");
    state.groups = StoredGroups::default();
    state.groups_on = groups.is_some();
    if let Some(arrangement) = groups {
        let group = |id: &str, name: &str, at: i32| DeckGroup {
            id: id.to_string(),
            name: name.to_string(),
            color: at,
            order: at,
        };
        state.groups.groups = DeckGroups {
            groups: vec![group("s", "Starters", 0), group("h", "Handtraps", 1)],
            assignments: [(some[0], "h"), (some[1], "h"), (some[4], "s"), (some[5], "s")]
                .map(|(card, group)| (card, group.to_string()))
                .into_iter()
                .collect(),
            ..DeckGroups::default()
        };
        state.prefs.arrangement = arrangement;
    }
    hands.dispatch(Input::Tick);
    hands.lay_out();
    let place = format!("{width}x{height} at {density}, {groups:?}, {form:?}");
    let mut boxes: Vec<(String, [f32; 4])> = Vec::new();
    for section in ["main", "extra", "side"] {
        boxes.extend(hands.page.targets(&format!("card:{section}:")));
    }
    boxes.sort_by(|a, b| a.0.cmp(&b.0));
    boxes.dedup_by(|a, b| a.0 == b.0);
    assert_eq!(boxes.len(), main + 30, "every card of the deck drawn ({place})");
    for (name, b) in &boxes {
        let (w, h) = (b[2] - b[0], b[3] - b[1]);
        let tolerance = 1.5 / h + 1.5 * w / (h * h);
        assert!((w / h - CARD_RATIO).abs() <= tolerance, "{name} drawn {w} x {h}, not a card's shape ({place})");
        assert!(b[0] >= 0.0 && b[2] <= width as f32, "{name} too wide for the window ({place})");
        if form == Form::Desk {
            assert!(b[3] <= height as f32 + 0.5, "{name} hangs out of the window ({place})");
        }
    }
    for (i, (name, a)) in boxes.iter().enumerate() {
        for (other, b) in &boxes[i + 1..] {
            let apart = a[2] - 1.0 <= b[0] + 1.0
                || b[2] - 1.0 <= a[0] + 1.0
                || a[3] - 1.0 <= b[1] + 1.0
                || b[3] - 1.0 <= a[1] + 1.0;
            assert!(apart, "{name} over {other} ({place})");
        }
    }
}

#[test]
fn a_card_is_a_card_s_shape_in_every_window_and_arrangement() {
    cards_at(Form::Desk, (1920, 1080), 1.0, None, 40);
    cards_at(Form::Desk, (1920, 700), 1.0, None, 40);
    cards_at(Form::Desk, (1280, 1080), 1.0, None, 40);
    for arrangement in Arrangement::ALL {
        cards_at(Form::Desk, (1920, 1080), 1.0, Some(arrangement), 40);
        cards_at(Form::Desk, (1920, 1080), 1.0, Some(arrangement), 60);
        cards_at(Form::Tablet, (2560, 1600), 2.0, Some(arrangement), 40);
    }
    let tall = Form::Phone { tall: true };
    cards_at(tall, (1080, 2400), 2.625, None, 40);
    cards_at(tall, (720, 1560), 2.0, Some(Arrangement::Fitted), 40);
    cards_at(tall, (720, 1560), 2.0, Some(Arrangement::Separate), 40);
    cards_at(tall, (720, 1560), 2.0, Some(Arrangement::AsIs), 60);
}

#[test]
fn the_pool_says_a_deck_card_let_go_over_it_leaves_the_deck() {
    let mut w = Window::bare(Form::Desk, (1920, 1080), 1.0);
    let (from, to) = (w.hands.middle("card:main:13"), w.hands.middle("card:pool:6"));
    w.point(from);
    w.hands.dispatch(Input::Pressed(from.0, from.1, Button::Primary, false));
    w.point((from.0 - 60.0, from.1));
    assert!(!w.says("Let go to remove"));
    w.point(to);
    w.hands.lay_out();
    assert!(w.says("Let go to remove"));
    w.hands.dispatch(Input::Released(to.0, to.1, Button::Primary));
    w.settled();
    assert!(!w.says("Let go to remove"));
    // A card of the pool's own over the pool goes nowhere, and is told nothing.
    w.point(to);
    w.hands.dispatch(Input::Pressed(to.0, to.1, Button::Primary, false));
    w.point((to.0 + 40.0, to.1 + 40.0));
    w.hands.lay_out();
    assert!(!w.says("Let go to remove"));
}

#[test]
fn a_tablet_s_pool_says_its_count_beside_its_switches_and_how_a_finger_adds() {
    let mut w = Window::bare(Form::Tablet, (2560, 1600), 2.0);
    assert!(!w.has(builder::ADVANCED));
    assert!(w.at(builder::HIDE).0 < w.at(builder::FILTERS).0, "Hide stands first");
    w.tap(builder::TO_SIDE);
    w.settled();
    assert!(w.says("To side") && w.mentions("double-tap adds to side"));
    w.tap(builder::FILTERS);
    assert!(w.has(builder::ADVANCED), "Advanced is under Filters");
    let phone = Window::bare(Form::Phone { tall: true }, (1080, 2400), 2.625);
    assert!(!phone.has(builder::HIDE), "a phone's dock is put away by its grabber");
}

#[test]
fn a_click_on_the_search_gives_it_the_keys_and_the_other_button_opens_its_menu() {
    let mut w = Window::bare(Form::Desk, (1920, 1080), 1.0);
    let at = w.hands.middle(builder::SEARCH);
    let field = w.hands.rect(builder::SEARCH);
    for beside in [(field[0] - 2.0, at.1), (field[2] + 2.0, at.1), (at.0, field[1] - 2.0), (at.0, field[3] + 2.0)] {
        w.click_at(beside, Button::Primary);
        assert!(!w.hands.app.builder.search_focused, "{beside:?} is beside it");
    }
    w.click_at(at, Button::Primary);
    assert_eq!(w.hands.shell.field(&w.hands.app), Some(""));
    w.typed("lantern");
    assert_eq!(w.hands.shell.field(&w.hands.app), Some("lantern"));
    assert_eq!(w.hands.app.builder.query, "lantern");
    // The other button's menu writes in the field it is over, so that has the keys (B363).
    let mut w = Window::bare(Form::Desk, (1920, 1080), 1.0);
    w.click_at(at, Button::Secondary);
    assert!(w.menu().iter().any(|row| row.contains("Paste")), "{:?}", w.menu());
    assert!(w.hands.app.builder.search_focused);
}

#[test]
fn hovering_a_control_changes_none_of_its_pixels_and_asks_for_no_frame() {
    let mut w = Window::bare(Form::Desk, (1920, 1080), 1.0);
    w.hands.app.go(neue_pages::shell::PageId::Settings, None);
    w.settled();
    let still = w.picture();
    let names: Vec<String> = w.hands.page.presses().iter().map(|(press, _)| press.name.clone()).collect();
    assert!(names.len() > 20, "{names:?}");
    // The index comes out for a pointer at the window's edge: it is asked for there, and nowhere else.
    let over = names.iter().filter(|name| w.at(name).0 > 200.0).cloned().collect::<Vec<_>>();
    for name in over {
        w.point(w.at(&name));
        assert!(w.picture() == still, "hovering {name} changed the page");
        w.hands.dispatch(Input::Left);
        w.hands.wait(2_000);
        assert!(w.picture() == still, "leaving {name} changed the page");
        assert_ne!(w.hands.shell.wakes(&w.hands.app, w.hands.clock), Some(i64::MIN), "after {name} it asks for frames");
    }
}

/// The search's field and the words beside it, in a window whose pool is about `dp` across.
fn search_takes_a_finger(form: Form, (width, height): (i32, i32), density: f32) -> ([f32; 4], [f32; 4]) {
    let mut w = Window::bare(form, (width, height), density);
    let place = format!("{width}x{height} at {density}, {form:?}");
    let field = w.hands.rect(builder::SEARCH);
    assert!((field[2] - field[0]) / density >= 120.0 - 0.5, "the field is {field:?} ({place})");
    if form != Form::Desk {
        assert!((field[3] - field[1]) / density >= 44.0 - 0.5, "the field is {field:?} ({place})");
    }
    let beside = w.hands.page.press_at(builder::FILTERS).unwrap_or(field);
    let was = (w.hands.app.builder.prefs.filters_open, w.hands.app.builder.prefs.pool_visible);
    w.hands.tap((f32::midpoint(field[0], field[2]), f32::midpoint(field[1], field[3])));
    assert!(w.hands.app.builder.search_focused, "the tap gave it no keys ({place})");
    assert_eq!((w.hands.app.builder.prefs.filters_open, w.hands.app.builder.prefs.pool_visible), was, "{place}");
    assert!(!w.hands.app.dialog_open(), "{place}");
    (field, beside)
}

#[test]
fn the_pool_s_search_takes_a_finger_at_every_width() {
    let same_line = |(field, beside): ([f32; 4], [f32; 4])| {
        (f32::midpoint(field[1], field[3]) - f32::midpoint(beside[1], beside[3])).abs() < 2.0
    };
    // The emulator's tablet: its words stand under the field.
    assert!(!same_line(search_takes_a_finger(Form::Tablet, (1280, 800), 1.0)));
    search_takes_a_finger(Form::Tablet, (2560, 1600), 2.0);
    search_takes_a_finger(Form::Phone { tall: true }, (720, 1560), 2.0);
    search_takes_a_finger(Form::Phone { tall: true }, (1080, 2400), 2.625);
    // Kotlin's test lays the desk's in 372 dp, on one line; a desk's pool is 312 now, and `builder`'s own test holds the line.
    assert!(!same_line(search_takes_a_finger(Form::Desk, (1920, 1080), 1.0)));
}

/// A card the pool does not know keeps its place in the deck and says its number there (B872).
#[test]
fn a_card_the_pool_does_not_know_keeps_its_place_and_says_its_number() {
    let mut window = Window::bare(Form::Desk, (1920, 1080), 1.0);
    window.hands.app.given("Brought.ydk", b"#main\n900000001\n12345\n12345\n900000002\n");
    window.settled();
    let numbers = |window: &Window| window.said().iter().filter(|said| *said == "12345").count();
    assert_eq!(numbers(&window), 2, "{:?}", window.said());
    // Between the two it knows, each to be pressed as they are.
    let placed = |at: usize| window.hands.page.whole(&format!("card:main:{at}")).is_some();
    assert_eq!([0, 1, 2, 3].map(placed), [true; 4]);
    // Each number is written where its card would lie, in a row of four.
    let [first, last] = [0, 3].map(|at| window.hands.rect(&format!("card:main:{at}")));
    let step = (last[0] - first[0]) / 3.0;
    for at in [1.0, 2.0] {
        let [left, top, right, bottom] = first.map(|edge| edge as i32);
        let over = (step * at) as i32;
        assert!(window.dark([left + over, top, right + over, bottom]) > 0, "nothing at {at}");
    }
}

/// The line round the card a finger just left is round that one, and nothing else of the page moves for it.
#[test]
fn the_card_a_finger_left_has_the_line_and_no_other() {
    let mut window = Window::bare(Form::Tablet, (1280, 800), 1.0);
    let of = |window: &Window, at: usize| {
        let [left, top, right, bottom] = window.hands.rect(&format!("card:main:{at}")).map(|edge| edge as i32);
        window.cut([left + 6, top - 7, right - 6, bottom + 7])
    };
    let before = [2, 3, 4].map(|at| of(&window, at));
    window.hands.app.builder.ringed = Some((DeckSection::Main, 3));
    window.hands.lay_out();
    let after = [2, 3, 4].map(|at| of(&window, at));
    assert_eq!([0, 1, 2].map(|at| before[at] == after[at]), [true, false, true]);
}

/// A card taken hold of is picked out: dragged, it left the raised place to another card, and Delete took that one out (B15).
#[test]
fn delete_after_a_drag_takes_out_the_card_that_was_picked_out() {
    let mut w = Window::bare(Form::Desk, (1920, 1080), 1.0);
    let main = w.hands.app.builder.deck.main.clone();
    let mine = main[0];
    let to = (3..8).find(|i| main[*i] != mine && main[i + 1] != mine).expect("a place among others");
    let (from, to) = (w.hands.middle("card:main:0"), w.hands.middle(&format!("card:main:{to}")));
    w.point(from);
    w.hands.dispatch(Input::Pressed(from.0, from.1, Button::Primary, false));
    w.point((from.0 + 20.0, from.1));
    w.point(to);
    w.hands.dispatch(Input::Released(to.0, to.1, Button::Primary));
    w.settled();
    let now = w.hands.app.builder.deck.main.clone();
    assert!(now != main && now[0] != mine, "the drag moved it, and another card stands where it did");
    let Some(Selection::InDeck(id, DeckSection::Main, i)) = w.hands.app.builder.selection else { panic!("let go of") };
    assert_eq!((id, now[i]), (mine, mine), "raised and read alike");
    let count = |deck: &[CardId]| deck.iter().filter(|c| **c == mine).count();
    w.key("delete");
    assert_eq!(count(&w.hands.app.builder.deck.main), count(&main) - 1);
    // Its last copy gone some other way, nothing is picked out.
    let state = &mut w.hands.app.builder;
    let card = state.cards.by_id(mine).expect("a card").clone();
    state.selection = Some(Selection::InDeck(mine, DeckSection::Main, 0));
    for section in [DeckSection::Main, DeckSection::Extra, DeckSection::Side] {
        state.remove_all_copies(&card, section);
    }
    w.point((5.0, 500.0));
    assert_eq!(w.hands.app.builder.selection, None);
}

/// A deck of two cards the list knows, a number it does not between them, `form`'s window over it.
fn with_a_stranger(form: Form, size: (i32, i32), density: f32) -> (Window, Vec<CardId>) {
    let mut w = Window::bare(form, size, density);
    w.hands.app.given("Brought.ydk", b"#main\n900000001\n12345\n900000002\n");
    w.settled();
    let main = w.hands.app.builder.deck.main.clone();
    assert_eq!(main[1], CardId(12345));
    (w, main)
}

/// A number the card list does not know could not be read, moved or taken out (B923): a right-click takes it out, a click picks
/// it out and says what it is, Delete takes it out, and Undo puts it back.
#[test]
fn a_number_nobody_knows_is_taken_out_and_read_as_a_card_is() {
    let (mut w, main) = with_a_stranger(Form::Desk, (1920, 1080), 1.0);
    let without = vec![main[0], main[2]];
    let at = w.hands.middle("card:main:1");
    w.click_at(at, Button::Secondary);
    assert_eq!(w.hands.app.builder.deck.main, without);
    w.hands.app.builder.undo();
    w.hands.lay_out();
    assert_eq!(w.hands.app.builder.deck.main, main);
    w.click_at(at, Button::Primary);
    assert_eq!(w.hands.app.builder.selection, Some(Selection::InDeck(main[1], DeckSection::Main, 1)));
    w.point((5.0, 500.0));
    assert!(w.mentions(unknown_card::WORDS) && w.has("inspect:update-cards"), "{:?}", w.said());
    // Opened large, it has all a card has but a cover and a list.
    w.key("space");
    assert!(w.mentions("Remove this copy") && w.mentions("Copy number") && w.mentions("New group from this card"));
    assert!(!w.mentions("cover") && !w.has("viewer:full"), "{:?}", w.said());
    w.key("escape");
    w.key("delete");
    assert_eq!(w.hands.app.builder.deck.main, without);
    // The next card is picked out in its place.
    assert_eq!(w.hands.app.builder.selection, Some(Selection::InDeck(main[2], DeckSection::Main, 1)));
}

/// It is dragged among the cards, let go where a card is, and takes a group.
#[test]
fn a_number_nobody_knows_is_dragged_and_grouped() {
    let (mut w, main) = with_a_stranger(Form::Desk, (1920, 1080), 1.0);
    let (from, to) = (w.hands.middle("card:main:1"), w.hands.middle("card:main:0"));
    w.point(from);
    w.hands.dispatch(Input::Pressed(from.0, from.1, Button::Primary, false));
    w.point((from.0 - 20.0, from.1));
    w.point(to);
    w.hands.dispatch(Input::Released(to.0, to.1, Button::Primary));
    w.settled();
    let state = &mut w.hands.app.builder;
    assert_eq!(state.deck.main, vec![main[1], main[0], main[2]]);
    // Nobody can say where it belongs, so it may go anywhere, and is at home where it stands.
    let number = state.card_of(main[1]).expect("a number").into_owned();
    assert!(DeckSection::ENTRIES.iter().all(|to| state.can_drop(&number, Some(DeckSection::Main), *to)));
    assert!(state.move_card_to(&number, DeckSection::Main, 0, DeckSection::Extra, 0));
    assert_eq!(state.card_of(main[1]).expect("a number").required_section(), DeckSection::Extra);
    state.start_draft(Some(main[1]));
    assert!(state.card_of(CardId(54321)).is_none(), "a number the deck does not hold is nothing");
}

/// By a finger: a double tap takes it out, and a press held opens it.
#[test]
fn a_number_nobody_knows_answers_a_finger() {
    let (mut w, main) = with_a_stranger(Form::Phone { tall: true }, (1080, 2400), 2.625);
    let at = w.hands.middle("card:main:1");
    w.hands.double_tap(at, at);
    assert_eq!(w.hands.app.builder.deck.main, vec![main[0], main[2]]);
    let (mut w, main) = with_a_stranger(Form::Phone { tall: true }, (1080, 2400), 2.625);
    w.hands.tap(at);
    w.hands.wait(1_000);
    w.settled();
    assert_eq!(w.hands.app.desk.viewing, Some(main[1]));
    assert!(w.mentions(unknown_card::WORDS), "{:?}", w.said());
}
