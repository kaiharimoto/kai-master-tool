//! The search pop-out as a person uses it (`SearchStudioTest`): a search of its own, a card picked and read large, and
//! nothing changed but by what says it will.

mod common;

use common::window::Window;
use neue_core::model::deck::DeckSection;
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::{lists, studio};

type Over = (Form, (i32, i32), f32);
const DESK: Over = (Form::Desk, (1920, 1080), 1.0);
const NARROW: Over = (Form::Desk, (900, 800), 1.0);
const TABLET: Over = (Form::Tablet, (2560, 1600), 2.0);
const PHONE: Over = (Form::Phone { tall: true }, (1080, 2400), 2.625);

fn over((form, size, density): Over) -> Window {
    let mut w = Window::bare(form, size, density);
    // The scene's Extra and Side Decks are full: room for a few.
    let deck = &mut w.hands.app.builder.deck;
    deck.extra.truncate(9);
    deck.side.truncate(9);
    w.settled();
    w
}

fn open(at: Over) -> Window {
    let mut w = over(at);
    w.hands.dispatch(Input::Key("f", true, true, false));
    w.settled();
    assert!(w.has(studio::QUERY));
    w
}

/// Its results, by the end of their passcodes, those in sight.
fn rows(w: &Window) -> usize {
    w.hands.page.presses().iter().filter(|(press, _)| press.name.starts_with(studio::ROW)).count()
}

/// Copies of the card numbered `n` in the Main, Extra and Side Deck.
fn copies(w: &Window, n: i32) -> [usize; 3] {
    let state = &w.hands.app.builder;
    let count = |s| state.deck.section(s).iter().filter(|id| id.0 == 900_000_000 + n).count();
    [count(DeckSection::Main), count(DeckSection::Extra), count(DeckSection::Side)]
}

fn field(w: &Window) -> Option<&str> {
    w.hands.shell.field(&w.hands.app)
}

#[test]
fn the_picked_card_is_kept_while_the_pointer_reads_across_the_index() {
    let mut w = open(NARROW);
    w.click("studio:filter:card:2");
    assert_eq!(rows(&w), 10, "the traps");
    w.click("studio:row:1");
    assert!(w.says("Made-up Awning"));
    w.point(w.at("studio:row:2"));
    w.hands.lay_out();
    let before = copies(&w, 58);
    w.click("studio:add");
    assert_eq!(copies(&w, 58), [before[0] + 1, before[1], before[2]], "the one picked, not the one pointed at");
    w.click(studio::QUERY);
    w.typed("lantern");
    w.key("enter");
    assert!(w.says("No matches.") && !w.has("studio:add"), "the filter stands under another search");
    assert_eq!(w.hands.app.builder.query, "", "and the pool's own search is its own");
    assert_eq!(w.hands.app.builder.filter.active_facet_count(), 0);
}

#[test]
fn enter_reads_the_latest_match_and_only_named_actions_change_the_deck_or_the_list() {
    let mut w = over(PHONE);
    let list = lists::new(&mut w.hands.app);
    w.hands.app.update_settings(|s| s.card_lists[0].name = "Candidates".into());
    lists::show(&mut w.hands.app, Some(list));
    w.settled();
    w.tap(lists::ADD);
    assert_eq!(field(&w), None, "a finger's opens without its keyboard");
    assert!(w.says("Add to Candidates"));
    w.tap(studio::QUERY);
    w.typed("lantern");
    assert_eq!(rows(&w), 1);
    w.hands.dispatch(Input::Query("quarry"));
    w.key("enter");
    assert_eq!((field(&w), rows(&w)), (None, 1), "the result has the keys");
    let listed = |w: &Window| w.hands.app.settings().card_lists[0].ids.clone();
    assert!(listed(&w).is_empty() && !w.has("studio:add"), "reading changes nothing");
    let before = copies(&w, 49);
    w.key("enter");
    assert!(w.says("Card") && w.has("studio:results"), "Enter on it reads it");
    w.tap("studio:results");
    w.tap("studio:row:0");
    assert_eq!(w.why_not("studio:add"), None);
    w.tap("studio:add");
    w.tap("studio:list");
    assert_eq!(listed(&w), [900_000_049]);
    assert_eq!(copies(&w, 49), [before[0], before[1] + 1, before[2]]);
    w.tap("studio:results");
    assert!(w.says("On list"));
    w.tap(studio::QUERY);
    w.hands.dispatch(Input::Query("gazebo"));
    w.key("enter");
    w.tap("studio:row:0");
    let before = copies(&w, 14);
    w.tap("studio:add-side");
    assert_eq!(copies(&w, 14), [before[0], before[1], before[2] + 1]);
    assert_eq!(listed(&w), [900_000_049]);
    w.tap("studio:results");
    w.tap(studio::QUERY);
    w.hands.dispatch(Input::Query("definitely absent"));
    w.key("enter");
    assert!(w.says("No matches."));
    assert_eq!(field(&w), Some("definitely absent"), "with nothing found the search keeps the keys");
}

#[test]
fn it_opens_with_the_pools_search_and_with_its_own_after_that() {
    let mut w = over(DESK);
    w.key("slash");
    w.typed("lantern");
    w.click("pool:advanced");
    assert_eq!((field(&w), rows(&w)), (Some("lantern"), 1));
    w.hands.dispatch(Input::Query("tin"));
    let found = rows(&w);
    w.key("enter");
    w.key("down");
    w.key("down");
    w.key("up");
    w.click("studio:done");
    assert!(w.hands.app.top_dialog().is_none());
    assert_eq!(w.hands.app.builder.query, "lantern", "the pool's own is as it was");
    w.click("pool:advanced");
    assert_eq!((field(&w), rows(&w)), (Some("tin"), found), "what it was last asked");
    w.key("escape");
    assert!(w.hands.app.top_dialog().is_none(), "Esc closes it");
}

#[test]
fn the_arrows_walk_the_results_and_keep_the_one_read_in_sight() {
    let mut w = open((Form::Desk, (1920, 500), 1.0));
    w.key("enter");
    let sight = rows(&w);
    assert!(sight < 20, "only the rows in sight are laid out: {sight}");
    for _ in 0..30 {
        w.key("down");
    }
    let shown = |w: &Window, at: usize| w.has(&format!("studio:row:{at}"));
    assert!(shown(&w, 30) && !shown(&w, 0));
    let r = w.hands.page.press_at("studio:row:30").expect("the row");
    let over = w.hands.page.targets("scroll:dialog:studio:results")[0].1;
    assert!(r[1] < over[3] && r[3] > over[1], "{r:?} in {over:?}");
    for _ in 0..40 {
        w.key("up");
    }
    assert!(shown(&w, 0));
    for _ in 0..80 {
        w.key("down");
    }
    assert!(shown(&w, 59) && !shown(&w, 60), "the last is the last");
}

#[test]
fn a_result_has_the_pools_menu_and_nothing_under_the_pop_out_hears_it() {
    let mut w = open(DESK);
    w.right_click("studio:row:0");
    let menu = w.menu();
    assert_eq!(menu[..2], ["Add to main deck | Right-click", "Add to side deck | Shift right-click"], "{menu:?}");
    assert!(menu.contains(&"Copy name".to_string()) && menu.contains(&"Put on a new list | L".to_string()));
    w.key("escape");
    assert!(w.has(studio::QUERY), "Esc closes the menu alone");
    let deck = w.hands.app.builder.deck.clone();
    w.key("enter");
    w.key("delete");
    w.key("g");
    let state = &w.hands.app.builder;
    assert_eq!((&state.deck, state.groups_on, state.hovered), (&deck, false, None));
}

#[test]
fn what_the_card_is_filed_under_narrows_the_results_here_and_not_the_pool() {
    let mut w = open(DESK);
    w.click(studio::QUERY);
    w.typed("ledger");
    w.key("enter");
    w.click("studio:by:race");
    w.click(studio::QUERY);
    w.hands.dispatch(Input::Query(""));
    assert_eq!(rows(&w), 5, "the Fairies");
    w.click("studio:filter:clear");
    assert_eq!(w.hands.app.builder.results().1, 60);
    w.click("studio:row:0");
    w.click("studio:by:attribute");
    assert!(w.has("studio:filter:clear"));
    assert_eq!(w.hands.app.builder.results().1, 60);
}

#[test]
fn only_the_lists_cards_are_shown_where_that_is_asked() {
    let mut w = over(DESK);
    w.click(lists::NEW);
    w.click(lists::ADD);
    assert!(w.says("Adding to Considering") && field(&w).is_some());
    w.click("studio:only:1");
    assert!(w.says("Nothing on it yet.") && w.mentions("put it on the list from the reading pane"));
    w.click("studio:only:0");
    w.click("studio:row:3");
    w.click("studio:list");
    w.click("studio:only:1");
    assert_eq!(rows(&w), 1);
    assert!(w.says("On the list \u{b7} 1") && w.says("On list"));
    w.click("studio:list");
    assert_eq!(rows(&w), 0, "taken off, it is not among them");
}

#[test]
fn a_narrow_windows_filters_come_up_over_the_results() {
    let mut w = over(PHONE);
    w.settled();
    w.hands.dispatch(Input::Key("f", true, true, false));
    w.settled();
    assert!(!w.has("studio:filter:legal"));
    w.tap("studio:filters");
    assert!(w.has("studio:filter:legal") && !w.has(studio::QUERY) && w.says("Filters"));
    w.tap("studio:filter:card:0");
    w.tap("studio:results");
    assert!(w.says("Filters (1)") && rows(&w) > 0);
}

#[test]
fn a_tablet_opens_it_from_advanced_with_no_keyboard_up() {
    let mut w = over(TABLET);
    // A tablet's stands under Filters.
    w.tap("pool:filters");
    w.tap("pool:advanced");
    assert!(w.has(studio::QUERY) && field(&w).is_none());
    let count = rows(&w);
    assert!(count > 5);
    w.tap("studio:row:1");
    assert!(w.has("studio:add"));
}

#[test]
fn it_searches_away_from_the_frame_and_says_so() {
    let mut w = over(DESK);
    w.hands.app.builder.away = Some(w.hands.app.waker.clone());
    w.hands.dispatch(Input::Key("f", true, true, false));
    w.settled();
    let until = |w: &mut Window, done: &dyn Fn(&Window) -> bool| {
        for _ in 0..600 {
            if done(w) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
            w.settled();
        }
        panic!("never found: {:?}", w.said());
    };
    until(&mut w, &|w| rows(w) > 0);
    for letter in ["l", "a", "n", "t"] {
        w.typed(letter);
        assert!(w.says("Searching\u{2026}") && rows(&w) == 0, "nothing is shown that was not asked");
    }
    w.key("enter");
    until(&mut w, &|w| rows(w) > 0);
    assert_eq!((rows(&w), field(&w)), (1, None), "the last asked, and it has the keys");
    assert!(w.mentions("Made-up Lantern"));
}
