//! The builder's panes put away and brought back by their words, their keys and a press past them, on windows wide and
//! narrow, and every word of the deck's row and the pool's head pressed as a window presses it (`docs/rust/R7.md`).
#![allow(clippy::expect_used, clippy::panic)] // A test says what is missing by failing.

use neue_pages_common as common;

use common::hands::Hands;
use neue_pages::builder::{self, Arrangement, BuilderState, Form, Selection};
use neue_pages::desk::{Button, Input};
use neue_pages::inspector;
use neue_pages::shell::PageId;

/// A window 1,000 wide, where the pool is a layer.
fn narrow() -> Hands {
    Hands::new(Form::Desk, 1000, 800, 1.0)
}

/// One 800 wide, where the side column is one too.
fn narrower() -> Hands {
    Hands::new(Form::Desk, 800, 800, 1.0)
}

/// A card of the pool the deck has room for.
fn roomy(hands: &Hands) -> (f32, f32) {
    let state = &hands.app.builder;
    let at = state.results().0.iter().position(|card| state.remaining(card) > 0).expect("a card with room");
    hands.middle(&format!("card:pool:{at}"))
}

fn press(hands: &mut Hands, at: (f32, f32)) {
    hands.dispatch(Input::Moved(at.0, at.1));
    hands.dispatch(Input::Pressed(at.0, at.1, Button::Primary, false));
    hands.clock += 40;
    hands.dispatch(Input::Released(at.0, at.1, Button::Primary));
    hands.clock += 1_000;
}

fn on(hands: &Hands, name: &str) -> (f32, f32) {
    let r = hands.page.press_at(name).unwrap_or_else(|| panic!("{name} is not on the page"));
    (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]))
}

fn choose(hands: &mut Hands, name: &str) {
    let at = on(hands, name);
    press(hands, at);
}

fn key(hands: &mut Hands, name: &str) {
    hands.dispatch(Input::Key(name, false, false, false));
    hands.clock += 1_000;
}

fn says(hands: &Hands, words: &str) -> bool {
    hands.page.readings().iter().any(|r| r.value == words)
}

#[test]
fn a_narrow_window_brings_the_pool_out_over_the_deck_and_the_deck_stays() {
    let mut hands = narrow();
    let frame = hands.frame();
    assert!(frame.budget.pool_layer && !frame.budget.column_layer, "{:?}", frame.budget);
    let before = hands.rect("card:main:0");
    assert!(hands.page.targets("card:pool:").is_empty(), "the pool is away");
    choose(&mut hands, builder::SHOW_POOL);
    let stands = hands.rect("card:main:0").map(f32::to_bits);
    assert_eq!(stands, before.map(f32::to_bits), "no card of the deck jumps");
    let pool = roomy(&hands);
    // Its cards answer as they do beside the deck: a press picks one out, a right-click adds it.
    press(&mut hands, pool);
    assert!(matches!(hands.app.builder.selection, Some(Selection::InPool(..))));
    let had = hands.total();
    hands.dispatch(Input::Pressed(pool.0, pool.1, Button::Secondary, false));
    hands.dispatch(Input::Released(pool.0, pool.1, Button::Secondary));
    assert_eq!(hands.total(), had + 1);
    // A press past it puts it away, and does nothing to the card it was on.
    let past = hands.middle("card:main:9");
    let r = hands.rect("layer:");
    assert!(past.0 > r[2], "the card stands clear of the pane");
    hands.app.builder.selection = None;
    press(&mut hands, past);
    assert!(!hands.app.builder.layered());
    assert_eq!(hands.app.builder.selection, None);
    press(&mut hands, past);
    assert!(matches!(hands.app.builder.selection, Some(Selection::InDeck(..))), "the deck hears the next");
}

#[test]
fn what_is_under_a_pane_hears_nothing() {
    let mut hands = narrow();
    choose(&mut hands, builder::SHOW_POOL);
    let r = hands.rect("layer:");
    let deck: Vec<(f32, f32)> = hands
        .page
        .targets("card:main:")
        .into_iter()
        .map(|(_, c)| (f32::midpoint(c[0], c[2]), f32::midpoint(c[1], c[3])))
        .collect();
    let pool = hands.page.targets("card:pool:");
    let blank = |at: (f32, f32)| !pool.iter().any(|(_, c)| at.0 >= c[0] && at.0 < c[2] && at.1 >= c[1] && at.1 < c[3]);
    let under = deck.iter().copied().find(|at| at.0 < r[2] && blank(*at));
    let past = deck.iter().copied().find(|at| at.0 > r[2]).expect("a card past the pane");
    let zoom = hands.app.builder.prefs.deck_zoom;
    for at in under.into_iter().chain([past]) {
        hands.dispatch(Input::Moved(at.0, at.1));
        assert_eq!(hands.app.builder.hovered, None, "{at:?}");
        let wheel = neue_pages::desk::Wheel {
            notches: 1.0,
            shift: false,
            system: neue_pages::desk::WheelSystem::Linux,
            lines: 3.0,
        };
        hands.dispatch(Input::Wheel(wheel));
    }
    assert!((hands.app.builder.prefs.deck_zoom - zoom).abs() < f32::EPSILON);
}

#[test]
fn esc_a_key_and_the_width_put_a_pane_away() {
    let mut hands = narrower();
    choose(&mut hands, builder::SHOW_COLUMN);
    assert!(hands.app.builder.column_out);
    let r = hands.rect("layer:");
    assert!((r[2] - 800.0).abs() < 0.5 && (r[3] - 800.0).abs() < 0.5, "at the window's own edge: {r:?}");
    hands.app.builder.selection = Some(Selection::InPool(hands.app.builder.deck.main[0], 0));
    key(&mut hands, "escape");
    assert!(!hands.app.builder.layered() && hands.app.builder.selection.is_some(), "the pane alone goes");
    choose(&mut hands, builder::SHOW_COLUMN);
    choose(&mut hands, inspector::HIDE);
    assert!(!hands.app.builder.column_out && !hands.app.builder.prefs.inspector_visible);
    choose(&mut hands, builder::SHOW_COLUMN);
    assert!(hands.app.builder.prefs.inspector_visible && !hands.app.builder.column_out, "back, and a layer again");
    choose(&mut hands, builder::SHOW_COLUMN);
    // A wider window has it beside the deck again.
    hands.size = (1920, 1080);
    hands.lay_out();
    assert!(!hands.app.builder.layered() && hands.page.targets("layer:").is_empty());
    // And a page turned to leaves none out behind it.
    let mut hands = narrow();
    choose(&mut hands, builder::SHOW_POOL);
    hands.app.go(neue_pages::shell::PageId::Decks, None);
    hands.dispatch(Input::Left);
    assert!(!hands.app.builder.layered());
}

#[test]
fn a_search_asked_for_while_the_pool_is_away_brings_it_out_with_the_keys() {
    // Made a layer by the width, hidden by the person before that, and asked for from another page.
    for from in ["away", "hidden", "elsewhere"] {
        let mut hands = narrow();
        match from {
            "hidden" => hands.app.builder.prefs.pool_visible = false,
            "elsewhere" => hands.app.go(neue_pages::shell::PageId::Decks, None),
            _ => {}
        }
        hands.lay_out();
        hands.dispatch(Input::Key("f", true, false, false));
        let b = &hands.app.builder;
        assert!(b.pool_out && b.search_focused, "{from}: {:?}", (b.pool_out, b.search_focused));
        assert!(!hands.page.targets("card:pool:").is_empty(), "{from}: the pool is there to see");
        hands.dispatch(Input::Typed("a"));
        assert_eq!(hands.app.builder.query, "a", "{from}");
        // Asked for again it stays, and one Escape puts it away.
        hands.dispatch(Input::Key("f", true, false, false));
        assert!(hands.app.builder.pool_out && hands.app.builder.search_focused, "{from}");
        key(&mut hands, "escape");
        assert!(!hands.app.builder.layered() && !hands.app.builder.search_focused, "{from}");
    }
    // Beside the deck there is nothing to bring out.
    let mut wide = Hands::new(Form::Desk, 1920, 1080, 1.0);
    key(&mut wide, "slash");
    assert!(wide.app.builder.search_focused && !wide.app.builder.layered());
}

#[test]
fn the_filters_and_a_list_asked_for_by_their_keys_bring_the_pool_out() {
    // The filters come open with it however they were left, and the key turns them once it is there.
    for left in [true, false] {
        let mut hands = narrow();
        hands.app.builder.prefs.filters_open = left;
        hands.dispatch(Input::Key("f", false, false, false));
        assert!(hands.app.builder.prefs.filters_open, "left open: {left}");
        hands.dispatch(Input::Key("f", false, false, false));
        assert!(!hands.app.builder.prefs.filters_open && hands.app.builder.pool_out);
    }
    for (name, shift) in [("f", false), ("l", true)] {
        let mut hands = narrow();
        hands.dispatch(Input::Key(name, false, shift, false));
        assert!(hands.app.builder.pool_out && !hands.page.targets("layer:").is_empty(), "{name}");
    }
}

#[test]
fn no_key_adds_or_walks_to_a_card_nobody_sees() {
    for hidden in [false, true] {
        for (name, shift) in [("enter", false), ("enter", true), ("down", false), ("up", false)] {
            let mut hands = narrow();
            hands.app.builder.prefs.pool_visible = !hidden;
            hands.app.builder.pool_cursor = 1;
            hands.lay_out();
            let had = hands.total();
            hands.dispatch(Input::Key(name, false, shift, false));
            let b = &hands.app.builder;
            assert_eq!(
                (b.pool_out, b.search_focused, b.pool_cursor, hands.total()),
                (true, true, 1, had),
                "{name}, {hidden}"
            );
        }
    }
}

#[test]
fn a_card_chosen_in_a_pool_that_is_away_is_not_walked_from_and_none_unseen_is_listed() {
    for name in ["down", "right"] {
        let mut hands = narrow();
        let card = hands.app.builder.results().0[1].id;
        hands.app.builder.selection = Some(Selection::InPool(card, 1));
        key(&mut hands, name);
        let b = &hands.app.builder;
        assert!(b.pool_out && b.search_focused, "{name}");
        assert_eq!(b.selection, Some(Selection::InPool(card, 1)), "{name}");
    }
    let mut hands = narrow();
    let lists = hands.app.settings().card_lists.clone();
    key(&mut hands, "l");
    assert!(hands.app.builder.pool_out && hands.app.builder.search_focused);
    assert_eq!(hands.app.settings().card_lists, lists);
}

/// Ai's `run_action` and the palette ask for them wherever the person is.
#[test]
fn the_pool_s_keys_asked_for_from_another_page_lead_to_it_and_change_nothing() {
    use neue_core::input::desk_shortcuts::DeskAction;
    for wide in [1000, 1920] {
        for action in [
            DeskAction::PoolAdd,
            DeskAction::PoolAddToSide,
            DeskAction::PoolNext,
            DeskAction::PoolPrevious,
            DeskAction::ListCard,
        ] {
            let mut hands = Hands::new(Form::Desk, wide, 800, 1.0);
            hands.app.builder.pool_cursor = 1;
            hands.app.go(neue_pages::shell::PageId::Decks, None);
            hands.lay_out();
            let (had, lists) = (hands.total(), hands.app.settings().card_lists.clone());
            hands.app.run(action);
            hands.dispatch(Input::Left);
            hands.lay_out();
            let b = &hands.app.builder;
            assert_eq!(hands.app.page(), neue_pages::shell::PageId::Builder, "{action:?}");
            assert_eq!((b.pool_out, b.search_focused, b.pool_cursor), (wide == 1000, true, 1), "{action:?} at {wide}");
            assert_eq!((hands.total(), &hands.app.settings().card_lists), (had, &lists), "{action:?} at {wide}");
        }
    }
}

#[test]
fn a_card_is_carried_from_the_pane_to_the_deck() {
    let mut hands = narrow();
    choose(&mut hands, builder::SHOW_POOL);
    let had = hands.total();
    let (from, to) = (roomy(&hands), hands.middle("card:main:9"));
    hands.dispatch(Input::Pressed(from.0, from.1, Button::Primary, false));
    for step in 1..=8 {
        let t = step as f32 / 8.0;
        hands.dispatch(Input::Moved(from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t));
    }
    hands.dispatch(Input::Released(to.0, to.1, Button::Primary));
    assert_eq!(hands.total(), had + 1);
}

#[test]
fn every_word_of_the_row_and_the_pool_s_head_does_what_it_says() {
    let mut hands = Hands::new(Form::Desk, 1920, 1080, 1.0);
    choose(&mut hands, builder::GROUPS);
    assert!(hands.app.builder.groups_on);
    choose(&mut hands, builder::GROUPS);
    assert!(!hands.app.builder.groups_on);
    for how in Arrangement::ALL {
        choose(&mut hands, &format!("{}:{}", builder::ARRANGE, how.key()));
        assert_eq!((hands.app.builder.prefs.arrangement, hands.app.builder.groups_on), (how, true));
        choose(&mut hands, builder::GROUPS);
    }
    let of = |hands: &Hands| {
        let p = &hands.app.builder.prefs;
        [p.foil, p.extra_visible, p.side_visible, p.search_effects, p.pool_to_side]
    };
    let names = [builder::FOIL, builder::EXTRA, builder::SIDE, builder::TEXT, builder::TO_SIDE];
    for (at, name) in names.into_iter().enumerate() {
        let before = of(&hands);
        choose(&mut hands, name);
        let mut changed = before;
        changed[at] = !before[at];
        assert_eq!(of(&hands), changed, "{name}");
        choose(&mut hands, name);
        assert_eq!(of(&hands), before, "{name}");
    }
    choose(&mut hands, builder::HIDE);
    assert!(!hands.app.builder.prefs.pool_visible && says(&hands, "Show cards"));
    choose(&mut hands, builder::SHOW_POOL);
    assert!(hands.app.builder.prefs.pool_visible && !says(&hands, "Show cards"));
    choose(&mut hands, inspector::HIDE);
    assert!(says(&hands, "Show card"));
    choose(&mut hands, builder::GROUPS);
    assert!(says(&hands, "Show groups"));
    // The search takes the keys at a press.
    choose(&mut hands, "field:search");
    assert!(hands.app.builder.search_focused);
}

#[test]
fn a_tight_row_chooses_how_the_groups_stand_from_a_menu() {
    let mut hands = narrow();
    // The rows are tight under 720 of the deck's own width.
    hands.size = (720, 800);
    hands.lay_out();
    choose(&mut hands, builder::ARRANGE);
    let menu = hands.app.menu.as_ref().expect("the menu");
    let words: Vec<String> = menu.rows.iter().map(|row| row.entry.label.clone()).collect();
    assert_eq!(words, ["As is", "Fitted", "Separate"]);
    let at = hands.page.readings().into_iter().find(|r| r.value == "Separate").expect("its row").bounds;
    press(&mut hands, ((at.x + 4) as f32, (at.y + 4) as f32));
    assert_eq!(hands.app.builder.prefs.arrangement, Arrangement::Separate);
    assert!(hands.app.builder.groups_on);
}

#[test]
fn the_size_of_the_interface_grows_what_is_in_the_panes_and_never_the_panes() {
    let plain = Hands::new(Form::Desk, 1920, 1080, 1.0);
    let mut large = Hands::new(Form::Desk, 1920, 1080, 1.0);
    large.app.update_settings(|s| s.scale = 1.25);
    large.kit = neue_kit::kit::Kit::new(
        neue_kit::fonts::Fonts::new().expect("the fonts"),
        *neue_kit::tokens::tokens().colors(neue_kit::tokens::Look::Light, false),
        1.25,
    );
    large.lay_out();
    let (a, b) = (plain.frame(), large.frame());
    assert_eq!((a.budget.pool, a.budget.column), (b.budget.pool, b.budget.column));
    assert_eq!((a.deck_left, a.deck_width), (b.deck_left, b.deck_width));
}

#[test]
fn tab_goes_from_control_to_control_and_enter_presses_the_one_it_is_on() {
    let mut hands = Hands::new(Form::Desk, 1920, 1080, 1.0);
    let mark = |hands: &Hands| hands.shell.focus_mark(&hands.page);
    let on = |hands: &Hands| hands.shell.focused().map(str::to_string).expect("a control");
    assert_eq!(mark(&hands), None);
    let mut seen = Vec::new();
    loop {
        key(&mut hands, "tab");
        let now = on(&hands);
        if seen.first() == Some(&now) {
            break;
        }
        assert!(!seen.contains(&now), "{now} twice");
        // The search and the deck's name are typed into while the keys are on them, and their mark is their caret.
        assert_eq!(hands.app.builder.search_focused, now == "field:search");
        let field = ["field:search", "action:deck-name"].contains(&now.as_str());
        assert_eq!((mark(&hands).is_none(), hands.shell.field(&hands.app).is_some()), (field, field), "{now}");
        seen.push(now);
        assert!(seen.len() < 200, "round and round");
    }
    for name in [builder::GROUPS, builder::FOIL, builder::EXTRA, builder::TEXT, builder::HIDE, inspector::HIDE] {
        assert!(seen.iter().any(|own| own == name), "{name} is on no way: {seen:?}");
    }
    // Back the way it came, from the first to the last.
    hands.dispatch(Input::Key("tab", false, true, false));
    assert_eq!(Some(&on(&hands)), seen.last());
    while on(&hands) != builder::GROUPS {
        key(&mut hands, "tab");
    }
    key(&mut hands, "enter");
    assert!(hands.app.builder.groups_on && on(&hands) == builder::GROUPS);
    // A press of the pointer takes the mark away, and Enter presses nothing then.
    press(&mut hands, (900.0, 1070.0));
    assert_eq!(mark(&hands), None);
    key(&mut hands, "enter");
    assert!(hands.app.builder.groups_on);
}

#[test]
fn the_keys_stay_within_what_is_open_over_the_page() {
    let mut hands = narrow();
    hands.size = (720, 800);
    hands.lay_out();
    choose(&mut hands, builder::ARRANGE);
    let mut rows = Vec::new();
    for _ in 0..4 {
        key(&mut hands, "tab");
        rows.push(hands.shell.focused().expect("a row").to_string());
    }
    assert!(rows.iter().all(|row| row.contains("arrange:")), "{rows:?}");
    assert_eq!((rows[0] == rows[3], rows[0] == rows[1]), (true, false));
    key(&mut hands, "enter");
    assert_eq!(hands.app.builder.prefs.arrangement, Arrangement::AsIs);
    assert!(hands.app.menu.is_none() && hands.shell.focus_mark(&hands.page).is_none());
}

/// A deck of one card has one card, and a deck of two has two (B922).
#[test]
fn the_opening_hands_deck_is_counted_in_words_that_fit_it() {
    let mut hands = Hands::new(Form::Desk, 1920, 1080, 1.0);
    let at = roomy(&hands);
    press(&mut hands, at);
    let id = hands.app.builder.inspected().expect("the card read").id;
    for (deck, words) in [(1, "Opening hand in 1 card \u{b7}"), (2, "Opening hand in 2 cards \u{b7}")] {
        hands.app.builder.deck.main = vec![id; deck];
        hands.lay_out();
        assert!(hands.page.readings().iter().any(|r| r.value.starts_with(words)), "{words}");
    }
}

#[test]
fn the_card_read_is_folded_and_its_copies_stepped() {
    let mut hands = Hands::new(Form::Desk, 1920, 1080, 1.0);
    let at = roomy(&hands);
    press(&mut hands, at);
    hands.dispatch(Input::Left);
    let card = hands.app.builder.inspected().map(std::borrow::Cow::into_owned).expect("the card read");
    let home = card.required_section();
    let held = |hands: &Hands| hands.app.builder.copies_in(&card, home);
    let before = held(&hands);
    let place = if home == neue_core::model::deck::DeckSection::Extra { "extra" } else { "main" };
    let (more, less) = (format!("inspect:copies:{place}:more"), format!("inspect:copies:{place}:less"));
    // The keys bring what is below the column's foot into view.
    for _ in 0..200 {
        if hands.shell.focused() == Some(more.as_str()) {
            break;
        }
        key(&mut hands, "tab");
    }
    let r = hands.shell.focus_mark(&hands.page).expect("in view");
    assert!(r[3] <= 1080.0 && r[1] >= 48.0, "{r:?}");
    key(&mut hands, "enter");
    assert_eq!(held(&hands), before + 1, "{:?} {:?}", hands.app.builder.said(), hands.shell.take_chosen());
    choose(&mut hands, &less);
    assert_eq!(held(&hands), before);
    // The Side Deck is full, so one more goes nowhere until there is room.
    choose(&mut hands, "inspect:copies:side:more");
    assert_eq!(hands.app.builder.copies_in(&card, neue_core::model::deck::DeckSection::Side), 0);
    hands.app.builder.deck.side.pop();
    choose(&mut hands, "inspect:copies:side:more");
    assert_eq!(hands.app.builder.copies_in(&card, neue_core::model::deck::DeckSection::Side), 1);
    assert!(says(&hands, "Opening hand") || says(&hands, "Side deck"));
    choose(&mut hands, "inspect:fold:deck");
    assert!(!says(&hands, "Side deck") && hands.app.settings().inspector_folded == ["deck"]);
    choose(&mut hands, "inspect:fold:deck");
    assert!(says(&hands, "Side deck") && hands.app.settings().inspector_folded.is_empty());
}

#[test]
fn a_card_in_the_air_says_where_it_would_land() {
    let mut hands = Hands::new(Form::Desk, 1920, 1080, 1.0);
    let (from, to) = (roomy(&hands), hands.middle("card:main:9"));
    let name = |hands: &Hands, at: usize| {
        let id = hands.app.builder.deck.main[at];
        hands.app.builder.cards.by_id(id).expect("a card").name.clone()
    };
    let lift = |hands: &mut Hands, from: (f32, f32), to: (f32, f32)| {
        hands.dispatch(Input::Pressed(from.0, from.1, Button::Primary, false));
        hands.dispatch(Input::Moved(from.0 + 8.0, from.1));
        hands.dispatch(Input::Moved(to.0, to.1));
    };
    lift(&mut hands, from, to);
    let beside = [name(&hands, 8), name(&hands, 9), name(&hands, 10)];
    let words: Vec<String> = beside
        .iter()
        .flat_map(|card| [format!("Main \u{b7} After {card}"), format!("Main \u{b7} Before {card}")])
        .collect();
    assert!(words.iter().any(|w| says(&hands, w)), "{words:?}");
    assert!(!says(&hands, "Groups"), "the row gives its place up to the words");
    hands.dispatch(Input::Moved(960.0, 60.0));
    assert!(says(&hands, "Choose a drop position"));
    hands.dispatch(Input::Released(960.0, 60.0, Button::Primary));
    assert!(says(&hands, "Groups"));
    // A copy of the deck's over the pool.
    lift(&mut hands, to, from);
    assert!(says(&hands, "Release to remove this copy") && says(&hands, "Let go to remove"));
    let had = hands.total();
    hands.dispatch(Input::Released(from.0, from.1, Button::Primary));
    assert_eq!(hands.total(), had - 1);
    // An empty section says how a card comes into it.
    hands.app.builder.deck.side.clear();
    hands.lay_out();
    assert!(says(&hands, "Shift right-click a card in the pool, or drag it here"));
}

#[test]
fn a_panes_key_and_its_word_do_what_the_width_makes_of_it() {
    // Beside the deck a pane is hidden and shown; where the width made it a layer, it comes out over the deck and goes.
    let is = |hands: &Hands| {
        let b = &hands.app.builder;
        [(b.prefs.pool_visible, b.pool_out), (b.prefs.inspector_visible, b.column_out)]
    };
    let mut wide = Hands::new(Form::Desk, 1920, 1080, 1.0);
    let mut tight = narrower();
    assert!(tight.frame().budget.pool_layer && tight.frame().budget.column_layer);
    let both = |hands: &mut Hands, does: fn(&mut BuilderState)| {
        does(&mut hands.app.builder);
        hands.lay_out();
        is(hands)
    };
    for expected in [[(false, false), (false, false)], [(true, false), (true, false)]] {
        let now = both(&mut wide, |b| (b.toggle_pool(), b.toggle_column()).0);
        assert_eq!(now, expected);
    }
    assert_eq!(both(&mut wide, |b| (b.show_pool(), b.show_column()).0), [(true, false); 2], "there already");
    assert_eq!(both(&mut wide, |b| (b.hide_pool(), b.hide_column()).0), [(false, false); 2]);
    assert_eq!(both(&mut wide, |b| (b.show_pool(), b.show_column()).0), [(true, false); 2]);
    assert_eq!(both(&mut tight, BuilderState::toggle_pool), [(true, true), (true, false)]);
    assert_eq!(both(&mut tight, BuilderState::toggle_pool), [(true, false); 2]);
    assert_eq!(both(&mut tight, BuilderState::show_column), [(true, false), (true, true)]);
    assert_eq!(both(&mut tight, BuilderState::toggle_column), [(true, false); 2]);
    assert_eq!(both(&mut tight, BuilderState::show_pool), [(true, true), (true, false)]);
}

/// A pane out over the deck covers the deck's row from its edge on: the counts stand whole beside it, or are left out. Half a digit stood
/// there, cut (B1406's own fault). Whoever hears the page is told them all the same.
#[test]
fn a_pane_out_over_the_deck_cuts_no_count() {
    let (mut covered, mut beside) = (0, 0);
    for wide in (620..1_260).step_by(8) {
        for (pool, column) in [(true, false), (false, true)] {
            let mut window = common::window::Window::over(Form::Desk, (wide, 800), 1.0, PageId::Builder);
            let deck = &mut window.hands.app.builder;
            deck.set_groups(true);
            (deck.pool_out, deck.column_out) = (pool, column);
            window.settled();
            let Some(over) = window.hands.page.whole("layer:") else { continue };
            let told: Vec<_> =
                window.hands.page.readings().into_iter().filter(|r| r.value.starts_with("Main 40, ")).collect();
            assert_eq!(told.len(), 1, "{wide}: {told:?}");
            let at = told[0].exact;
            // One of no width is told alone.
            if at[2] - at[0] < 2.0 {
                covered += 1;
                continue;
            }
            let crosses = |edge: f32| at[0] < edge && edge < at[2];
            assert!(!crosses(over[0]) && !crosses(over[2]), "{wide}: {at:?} is cut by {over:?}");
            beside += 1;
        }
    }
    assert!(covered > 0 && beside > 0, "{covered} left out and {beside} whole");
}
