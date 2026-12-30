//! The search pop-out as a person uses it (`SearchStudioTest`): a search of its own, a card picked and read large, and
//! nothing changed but by what says it will.

use neue_pages_common as common;

use common::window::Window;
use neue_core::model::card::{Attribute, Card, CardCategory, CardId};
use neue_core::model::deck::DeckSection;
use neue_core::search::card_index::CardIndex;
use neue_core::stored::generated::CardList;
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
    let text = w.hands.app.builder.cards.by_name("Made-up Awning").expect("one").description.clone();
    assert_eq!(w.drags(&text).as_deref(), Some(&*text));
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

/// What a field says is newer than what was picked out beside it, once the keys are in it, and a dialog takes what was picked out
/// in it with it.
#[test]
fn ctrl_c_is_for_what_was_chosen_last_and_never_for_what_is_out_of_sight() {
    let all = |w: &mut Window| w.hands.dispatch(Input::Key("a", true, false, false));
    let mut w = open(NARROW);
    w.click("studio:filter:card:2");
    w.click("studio:row:1");
    let text = w.hands.app.builder.cards.by_name("Made-up Awning").expect("one").description.clone();
    w.click(studio::QUERY);
    w.typed("made");
    assert_eq!(w.drags(&text).as_deref(), Some(&*text), "newer than what was typed");
    assert_eq!(field(&w), Some("made"), "and the field has the keys still");
    all(&mut w);
    assert_eq!(w.copies().as_deref(), Some("made"));
    assert_eq!(w.drags(&text).as_deref(), Some(&*text));
    w.typed("-");
    assert_eq!(w.copies(), None, "typing lets go of it");
    all(&mut w);
    assert_eq!(w.copies().as_deref(), Some("-"));
    // Shut and opened again, it has nothing picked out, and copies nothing of before.
    assert_eq!(w.drags(&text).as_deref(), Some(&*text));
    for _ in 0..6 {
        if w.has(studio::QUERY) {
            w.key("escape");
            w.settled();
        }
    }
    assert!(!w.has(studio::QUERY));
    w.hands.dispatch(Input::Key("f", true, true, false));
    w.settled();
    assert!(w.has(studio::QUERY));
    assert_eq!(w.copies(), None);
    w.click(studio::QUERY);
    w.typed("lantern");
    all(&mut w);
    assert_eq!(w.copies().as_deref(), Some("-lantern"));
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
    w.hands.chooses("the pop-out's search");
    (0..2).for_each(|_| w.key("backspace"));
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
        for _ in 0..12_000 {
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

/// The card read, by the end of its passcode, as the row in medium ink and the reading pane's adding tell it.
fn read(w: &mut Window) -> i32 {
    let count = |w: &Window| w.hands.app.builder.deck.side.clone();
    let before = count(w);
    w.click("studio:add-side");
    let after = count(w);
    let added = after
        .iter()
        .rev()
        .find(|id| after.iter().filter(|x| x == id).count() > before.iter().filter(|x| x == id).count());
    let added = added.expect("a card was read, and there was room").0;
    w.hands.app.builder.deck.side = before;
    w.settled();
    added - 900_000_000
}

const RESULTS_BOX: &str = "scroll:dialog:studio:results";

#[test]
fn a_new_search_starts_at_the_top_and_reads_its_first_where_the_one_read_has_gone() {
    let mut w = over(DESK);
    w.hands.app.builder.deck.side.clear();
    w.key("slash");
    assert!(w.hands.app.builder.search_focused);
    w.click("pool:advanced");
    assert!(!w.hands.app.builder.search_focused, "the pool's search lets go of the keys");
    w.click("studio:row:5");
    let fifth = read(&mut w);
    let first = w.hands.app.builder.results().0.first().map(|card| card.id.0 - 900_000_000).expect("a card");
    assert_ne!(fifth, first);
    // A facet that leaves it among the results leaves it read; the results are scrolled back to their first.
    let scroll = |w: &mut Window| {
        w.hands.app.scrolls.insert(RESULTS_BOX.into(), 300.0);
        w.settled();
        assert!(w.hands.app.scrolls.contains_key(RESULTS_BOX));
    };
    scroll(&mut w);
    let of = w.hands.app.builder.cards.by_id(CardId(900_000_000 + fifth)).expect("it").category();
    let of = usize::from(of == CardCategory::Spell) + 2 * usize::from(of == CardCategory::Trap);
    w.click(&format!("studio:filter:card:{of}"));
    assert!(!w.hands.app.scrolls.contains_key(RESULTS_BOX), "a new answer starts at the top");
    assert_eq!(read(&mut w), fifth);
    // The arrows are the results' only after a result is pressed: a facet's press leaves them the panel's.
    w.key("down");
    assert_eq!(read(&mut w), fifth);
    w.click(&format!("studio:filter:card:{of}"));
    w.click(&format!("studio:filter:card:{}", (of + 1) % 3));
    let now = read(&mut w);
    assert_ne!(now, fifth, "gone from the results, their first is read");
    w.click("studio:row:0");
    assert_eq!(read(&mut w), now);
    // Enter in the search reads the first even where the last read is still among them.
    w.click("studio:row:3");
    assert_ne!(read(&mut w), now);
    scroll(&mut w);
    w.click(studio::QUERY);
    w.key("enter");
    assert_eq!(read(&mut w), now);
    assert!(!w.hands.app.scrolls.contains_key(RESULTS_BOX));
    // Closed and opened, it starts at the top too.
    scroll(&mut w);
    w.click("studio:done");
    w.click("pool:advanced");
    assert!(!w.hands.app.scrolls.contains_key(RESULTS_BOX));
}

#[test]
fn a_range_typed_narrows_the_results_and_the_search_is_kept_with_it() {
    let mut w = open((Form::Desk, (1920, 2400), 1.0));
    let every = w.said().iter().filter(|s| s.as_str() == "60").count();
    assert!(every > 0, "all sixty: {:?}", w.said());
    w.click("studio:filter:atk:low");
    w.hands.chooses("a filter's field");
    (0..2).for_each(|_| w.key("backspace"));
    w.typed("2000");
    w.settled();
    let few = rows(&w);
    assert!(few > 0 && w.says("Clear 1 filter"), "{few}");
    w.click("studio:done");
    w.click("pool:advanced");
    assert_eq!(rows(&w), few, "its filter is remembered with its words");
    assert_eq!(w.hands.app.builder.filter.active_facet_count(), 0, "and is not the pool's");
}

#[test]
fn a_list_s_choice_of_its_own_cards_is_remembered_and_a_search_there_finds_none_as_anywhere() {
    let mut w = over(DESK);
    w.click(lists::NEW);
    w.click(lists::ADD);
    w.click("studio:row:3");
    w.click("studio:list");
    w.click("studio:only:1");
    w.click("studio:done");
    w.click(lists::ADD);
    assert_eq!(rows(&w), 1, "still those on the list alone");
    w.click(studio::QUERY);
    w.hands.dispatch(Input::Query("definitely absent"));
    w.key("enter");
    assert!(w.says("No matches.") && !w.says("Nothing on it yet."), "the list is not bare");
}

#[test]
fn a_narrow_window_goes_back_to_the_results_once_they_are_narrowed_by_the_card_read() {
    let mut w = open(PHONE);
    w.tap("studio:row:0");
    assert!(w.has("studio:add") && !w.has(studio::QUERY));
    w.tap("studio:by:race");
    assert!(w.has(studio::QUERY) && w.says("Filters (1)"), "{:?}", w.said());
}

#[test]
fn past_a_thousand_it_says_how_many_of_how_many() {
    let mut w = over(DESK);
    let one = w.hands.app.builder.cards.cards()[0].clone();
    let made = |n: i32| Card { id: CardId(900_100_000 + n), name: format!("Made-up {n}"), ..one.clone() };
    w.hands.app.builder.renew_pool(CardIndex::build((0..1_200).map(made).collect()));
    w.settled();
    let pool = w.hands.app.builder.results().0.len();
    assert!(pool < 1_200 && w.says(&format!("{pool} of 1,200")), "{pool}: {:?}", w.said());
    w.hands.dispatch(Input::Key("f", true, true, false));
    w.settled();
    assert!(w.says("1000 of 1,200"), "{:?}", &w.said()[w.said().len() - 40..]);
}

#[test]
fn a_card_read_says_what_it_is_filed_under_and_what_it_does() {
    let mut w = over((Form::Desk, (1920, 2400), 1.0));
    let mut pool = w.hands.app.builder.cards.cards().to_vec();
    let spell = pool.iter().position(|card| card.category() == CardCategory::Spell).expect("a Spell");
    pool[spell].name = "Aaa Made-up".into();
    pool[spell].description = "  ".into();
    let monster = pool.iter().position(|card| card.category() == CardCategory::Monster).expect("a monster");
    pool[monster].name = "Aab Made-up".into();
    pool[monster].attribute = Attribute::Unknown;
    pool[monster].description = "Draw 1 card, then destroy 1 card on the field.".into();
    w.hands.app.builder.renew_pool(CardIndex::build(pool));
    w.hands.dispatch(Input::Key("f", true, true, false));
    w.typed("aaa made");
    w.key("enter");
    w.settled();
    assert!(w.says("No card text.") && w.has("studio:by:race") && !w.has("studio:by:attribute"));
    assert!(!w.says("What it does"));
    w.click("studio:by:race");
    assert!(w.says("Clear 1 filter"), "a Spell is filed by its property: {:?}", w.said());
    w.click("studio:filter:clear");
    w.click(studio::QUERY);
    w.hands.dispatch(Input::Query("aab made"));
    w.key("enter");
    w.settled();
    assert!(!w.has("studio:by:attribute"), "one it does not know is not asked");
    assert!(w.says("What it does") && w.has("studio:by:kind:0"));
    // Pressed twice it is asked once.
    w.click("studio:by:race");
    w.click("studio:by:race");
    assert!(w.says("Clear 1 filter"));
}

#[test]
fn a_card_read_is_put_on_the_list_in_use_and_its_copies_are_stepped_from_here() {
    let mut w = over((Form::Desk, (1920, 2400), 1.0));
    w.hands.app.update_settings(|s| {
        let list = |id: &str, name: &str| CardList { id: id.into(), name: name.into(), ids: Vec::new() };
        s.card_lists = vec![list("list-1", "First"), list("list-2", "Second")];
        s.active_list = Some("list-2".into());
    });
    w.hands.app.builder.deck.main.truncate(20);
    w.settled();
    w.hands.dispatch(Input::Key("f", true, true, false));
    w.settled();
    w.click("studio:row:2");
    let id = w.hands.app.builder.results().0[2].id;
    let of = |w: &Window| w.hands.app.settings().card_lists.iter().map(|list| list.ids.clone()).collect::<Vec<_>>();
    assert!(w.says("Put on Second"));
    w.click("studio:list");
    assert_eq!(of(&w), [vec![], vec![id.0]], "the list cards go on, though the pop-out was opened for the deck");
    assert!(w.says("Take off Second"));
    w.click("studio:list");
    assert_eq!(of(&w), [Vec::<i32>::new(), vec![]]);
    let held = |w: &Window| w.hands.app.builder.deck.main.iter().filter(|c| **c == id).count();
    let before = held(&w);
    let (name, change) = if before == 3 { ("less", -1) } else { ("more", 1) };
    w.click(&format!("studio:copies:main:{name}"));
    assert_eq!(held(&w) as i64 - before as i64, change);
    // The pop-out's arrows stop at either end of the results.
    w.click("studio:row:0");
    w.key("up");
    assert_eq!(read(&mut w), w.hands.app.builder.results().0[0].id.0 - 900_000_000);
    w.click("studio:row:0");
    w.key("down");
    assert_eq!(read(&mut w), w.hands.app.builder.results().0[1].id.0 - 900_000_000);
}

/// What begins with `own` and can be pressed, in order, with what a pointer hears of it, its tip and why it is off.
fn offered(w: &Window, own: &[&str]) -> Vec<String> {
    let presses = w.hands.page.presses();
    let mine = presses.iter().filter(|(press, _)| own.contains(&press.name.as_str()));
    let said = mine.map(|(press, _)| {
        let more = [&press.caption, &press.tip, &press.reason.clone().filter(|_| press.off)];
        let more: Vec<&str> = more.into_iter().flatten().map(String::as_str).collect();
        format!("{} | {}", press.name.trim_start_matches("studio:"), more.join(" | "))
    });
    said.collect()
}

const HEAD: &[&str] =
    &["studio:query", "studio:text", "studio:filters", "studio:only:0", "studio:only:1", "studio:done"];
const ADDS: &[&str] = &["studio:add", "studio:add-side", "studio:list"];

#[test]
fn over_the_results_stands_what_they_are_of_and_beside_them_what_can_be_done() {
    let mut w = open((Form::Desk, (1920, 2400), 1.0));
    w.click("studio:row:0");
    let text = "text | Turn off | Also match the words printed on the card";
    assert_eq!(offered(&w, HEAD), ["query | ", text, "done | "]);
    let card = w.hands.app.builder.results().0[0].clone();
    assert_eq!(offered(&w, ADDS), ["add | ", "add-side | ", "list | "], "the deck's first");
    // The words of the cards turned off are said so, and the pool's search with them.
    w.click("studio:text");
    assert!(offered(&w, HEAD)[1].starts_with("text | Turn on"));
    assert!(!w.hands.app.builder.prefs.search_effects && w.has(studio::QUERY));
    w.click("studio:done");
    w.click(lists::NEW);
    w.click(lists::ADD);
    w.click("studio:row:0");
    assert_eq!(offered(&w, HEAD).len(), 5, "every card, or the list's alone, between them");
    assert_eq!(offered(&w, ADDS), ["list | ", "add | ", "add-side | "], "the list's first where cards are put on one");
    w.hands.app.builder.deck.main = vec![card.id; 3];
    w.hands.lay_out();
    let off = "No copies left";
    assert_eq!(offered(&w, ADDS), ["list | ".to_string(), format!("add | {off}"), format!("add-side | {off}")]);
    let phone = open(PHONE);
    assert_eq!(offered(&phone, HEAD), ["query | ", "done | ", "text | Turn off", "filters | "]);
}

#[test]
fn a_result_pressed_takes_the_keys_from_the_filters_and_is_read_from_its_top() {
    let mut w = open((Form::Desk, (1920, 2400), 1.0));
    w.click("studio:filter:atk:low");
    w.typed("1");
    w.settled();
    let many = rows(&w);
    w.hands.app.scrolls.insert("scroll:dialog:studio:card".into(), 200.0);
    w.click("studio:row:1");
    assert!(!w.hands.app.scrolls.contains_key("scroll:dialog:studio:card"));
    assert_eq!(field(&w), None);
    w.typed("9999");
    w.settled();
    assert_eq!(rows(&w), many, "what is typed is no field's");
    w.click("studio:filter:def:low");
    assert_eq!(field(&w), Some(""));
    w.key("down");
    w.typed("7");
    assert_eq!(field(&w), Some("7"), "the arrows are the field's while it has the keys");
}

#[test]
fn a_card_s_archetype_and_what_it_does_narrow_the_results_too() {
    let mut w = over((Form::Desk, (1920, 2400), 1.0));
    let mut pool = w.hands.app.builder.cards.cards().to_vec();
    for card in &mut pool[..3] {
        card.archetype = Some("Made-up Tale".into());
        card.description = "Draw 1 card, then destroy 1 card on the field.".into();
        card.name = format!("Aaa {}", card.id.0);
    }
    w.hands.app.builder.renew_pool(CardIndex::build(pool));
    w.settled();
    w.hands.dispatch(Input::Key("f", true, true, false));
    w.settled();
    w.click("studio:row:0");
    for name in ["studio:by:archetype", "studio:by:kind:0", "studio:by:kind:1"] {
        w.click(name);
        w.settled();
        assert_eq!(rows(&w), 3, "{name}");
        assert!(w.says("Clear 1 filter"));
        w.click("studio:filter:clear");
        w.settled();
        assert!(rows(&w) > 3);
    }
}
