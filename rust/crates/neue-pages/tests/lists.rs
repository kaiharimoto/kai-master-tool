//! The pool as a person narrows it: lists of cards made, filled, shown and deleted, the filters under the search, the words
//! beside it, and the side column's card pressed.

use neue_pages_common as common;

use common::window::Window;
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::DeckSection;
use neue_core::search::card_filter::CardFilter;
use neue_pages::builder::{Form, Selection};
use neue_pages::desk::Input;
use neue_pages::lists;
use neue_pages::shell::PageId;

const DESK: (Form, (i32, i32), f32) = (Form::Desk, (1920, 1080), 1.0);
const TABLET: (Form, (i32, i32), f32) = (Form::Tablet, (2560, 1600), 2.0);

fn over((form, size, density): (Form, (i32, i32), f32)) -> Window {
    let mut w = Window::bare(form, size, density);
    w.settled();
    w
}

/// The cards the pool shows, by the end of their passcodes, in the order of their names.
fn pool(w: &Window) -> Vec<i32> {
    w.hands.app.builder.results().0.iter().map(|card| card.id.0 - 900_000_000).collect()
}

/// The same in the order of their numbers.
fn sorted(w: &Window) -> Vec<i32> {
    let mut ids = pool(w);
    ids.sort_unstable();
    ids
}

/// Every list, its name and its cards, the one the pool shows in brackets.
fn all(w: &Window) -> Vec<(String, Vec<i32>)> {
    let settings = w.hands.app.settings();
    let named = |list: &neue_core::stored::generated::CardList| {
        let shown = settings.pool_list.as_ref() == Some(&list.id);
        let ids = list.ids.iter().map(|id| id - 900_000_000).collect();
        (if shown { format!("[{}]", list.name) } else { list.name.clone() }, ids)
    };
    settings.card_lists.iter().map(named).collect()
}

fn one(name: &str, ids: &[i32]) -> (String, Vec<i32>) {
    (name.to_string(), ids.to_vec())
}

/// The card numbered `n` read under the pointer, where the pool shows it.
fn read(w: &mut Window, n: i32) {
    let row = pool(w).iter().position(|id| *id == n).expect("the card in the pool");
    let at = w.hands.middle(&format!("card:pool:{row}"));
    w.point(at);
    w.hands.lay_out();
}

#[test]
fn a_new_list_is_shown_with_nothing_on_it_and_says_how_to_fill_it() {
    let mut w = over(DESK);
    assert_eq!((pool(&w).len(), w.has(lists::ADD)), (60, false));
    w.click(lists::NEW);
    assert_eq!(all(&w), [one("[Considering]", &[])]);
    assert_eq!(pool(&w).len(), 0);
    assert!(
        w.says("Nothing on it yet.") && w.mentions("Press L on any card, or use its menu, to put it on Considering.")
    );
    w.click(lists::ALL);
    assert_eq!(
        (all(&w), pool(&w).len()),
        (vec![one("Considering", &[])], 60),
        "every card again, and the list is kept"
    );
    w.click("pool:list:list-1");
    assert_eq!(all(&w), [one("[Considering]", &[])]);
    w.click("pool:list:list-1");
    assert_eq!(all(&w), [one("Considering", &[])], "a press on the one shown puts it away");
}

#[test]
fn l_puts_the_card_being_read_on_the_list_and_takes_it_off_again() {
    let mut w = over(DESK);
    read(&mut w, 58);
    w.key("l");
    assert_eq!(all(&w), [one("Considering", &[58])], "with no list there is one");
    assert!(w.says("Put Made-up Awning on Considering"));
    read(&mut w, 8);
    w.key("l");
    w.click(lists::NEW);
    w.click(lists::ALL);
    read(&mut w, 9);
    w.key("l");
    assert_eq!(
        all(&w),
        [one("Considering", &[58, 8]), one("List 2", &[9])],
        "the one last made is the one cards go on"
    );
    read(&mut w, 9);
    w.key("l");
    assert_eq!(all(&w)[1], one("List 2", &[]));
    assert!(w.says("Took Made-up Bellows off List 2"));
    w.click("pool:list:list-1");
    assert_eq!(pool(&w), [8, 58], "shown in the pool's own order");
    read(&mut w, 8);
    w.key("l");
    assert_eq!(
        (pool(&w), all(&w)[0].clone()),
        (vec![58], one("[Considering]", &[58])),
        "and off what is shown at once"
    );
}

#[test]
fn a_list_is_shown_by_its_key_and_deleted_from_its_menu() {
    let mut w = over(DESK);
    let turn = |w: &mut Window| {
        w.hands.dispatch(Input::Key("l", false, true, false));
        w.hands.clock += 1_000;
    };
    turn(&mut w);
    assert_eq!(all(&w), [one("[Considering]", &[])], "with no list there is one");
    turn(&mut w);
    assert_eq!(all(&w), [one("Considering", &[])]);
    // Put away, the pool comes back with the list shown in it.
    w.hands.app.builder.prefs.pool_visible = false;
    turn(&mut w);
    assert!(w.hands.app.settings().pool_visible && w.has("pool:list:list-1"));
    turn(&mut w);
    w.right_click("pool:list:list-1");
    let key = if cfg!(target_os = "macos") { "\u{21e7}L" } else { "Shift L" };
    let shows = format!("Show in the pool | {key}");
    assert_eq!(w.menu(), ["Add cards\u{2026}", &shows, "Delete \u{201c}Considering\u{201d}"]);
    w.click("menu:list:show");
    assert_eq!(all(&w), [one("[Considering]", &[])]);
    w.right_click("pool:list:list-1");
    assert_eq!(w.menu()[1], format!("Show every card | {key}"));
    w.click("menu:list:show");
    assert_eq!((all(&w), pool(&w).len()), (vec![one("Considering", &[])], 60));
    w.right_click("pool:list:list-1");
    w.click("menu:list:delete");
    assert_eq!((all(&w), pool(&w).len()), (vec![], 60), "deleted, and every card is shown");
    let kept = w.hands.app.settings();
    assert_eq!((&kept.pool_list, &kept.active_list), (&None, &None));
}

#[test]
fn a_finger_held_on_a_list_has_its_menu() {
    let mut w = over(TABLET);
    w.tap(lists::NEW);
    let at = w.at("pool:list:list-1");
    w.hands.finger(0, neue_pages::fingers::FingerPhase::Down, at);
    w.hands.wait(700);
    w.hands.finger(0, neue_pages::fingers::FingerPhase::Up, at);
    assert_eq!(w.menu().first().map(String::as_str), Some("Add cards\u{2026}"));
}

#[test]
fn the_palette_makes_a_list_puts_a_card_on_it_and_shows_it() {
    let mut w = over(DESK);
    let ask = |w: &mut Window, words: &str| {
        w.hands.dispatch(Input::Key("k", true, false, false));
        w.typed(words);
        w.key("enter");
        w.settled();
    };
    ask(&mut w, "New list of cards");
    assert_eq!(all(&w), [one("[Considering]", &[])]);
    ask(&mut w, "Show every card in the pool");
    assert_eq!(all(&w), [one("Considering", &[])]);
    w.hands.app.builder.selection = Some(Selection::InPool(CardId(900_000_004), 3));
    ask(&mut w, "Put the card on the list");
    assert_eq!(all(&w), [one("Considering", &[4])]);
    ask(&mut w, "Show the list in the pool");
    assert_eq!(pool(&w), [4]);
}

#[test]
fn a_facet_narrows_the_pool_and_the_words_over_it_say_how_many_are_on() {
    let mut w = over(DESK);
    assert!(!w.has("pool:filter:legal"));
    w.click("pool:filters");
    assert!(w.has("pool:filter:legal") && w.hands.app.settings().filters_open);
    w.click("pool:filter:card:2");
    assert_eq!(sorted(&w), [33, 34, 35, 36, 37, 38, 39, 40, 58, 59], "the traps");
    assert!(w.says("Filters 1"), "{:?}", w.said());
    assert!(!w.has("pool:filter:attribute:0"), "what cannot apply to a trap is not there");
    w.click("pool:filter:property:0");
    let narrowed = pool(&w).len();
    assert!(narrowed < 10 && w.says("Filters 2"));
    w.click("pool:filters");
    assert!(!w.has("pool:filter:legal") && pool(&w).len() == narrowed, "folded, they still hold");
    w.key("f");
    let open = w.hands.app.settings().filters_open;
    w.hands.app.builder.set_filter(CardFilter::NONE);
    w.settled();
    assert!(!w.says("Filters 2") && open == w.hands.app.settings().filters_open);
}

#[test]
fn a_range_is_typed_and_is_not_the_searchs() {
    let mut w = over(DESK);
    w.click("pool:filters");
    let at = |w: &mut Window, name: &str| {
        // Scrolled to, as a wheel over the box would.
        for _ in 0..40 {
            let r = w.hands.page.press_at(name).expect("the field");
            let b = w.hands.page.targets("scroll:pool-filters")[0].1;
            if r[1] >= b[1] && r[3] <= b[3] {
                break;
            }
            w.point((b[0] + 20.0, b[1] + 40.0));
            let system = neue_pages::desk::WheelSystem::Linux;
            w.hands.dispatch(Input::Wheel(neue_pages::desk::Wheel { notches: 1.0, shift: false, system, lines: 3.0 }));
            w.hands.lay_out();
        }
        w.click(name);
    };
    at(&mut w, "pool:filter:atk:low");
    w.typed("1");
    w.typed("5a00");
    let state = &w.hands.app.builder;
    assert_eq!((state.filter.atk_range.clone(), state.query.as_str()), (Some(1500..=99_999), ""));
    assert_eq!(w.hands.shell.field(&w.hands.app), Some("1500"));
    w.key("backspace");
    assert_eq!(w.hands.app.builder.filter.atk_range, Some(150..=99_999));
    w.key("l");
    assert!(all(&w).is_empty(), "a letter in a field is the field's");
    w.key("escape");
    assert_eq!(w.hands.shell.field(&w.hands.app), None, "Esc takes the keys from it");
    assert!(w.hands.app.settings().filters_open);
}

#[test]
fn the_words_beside_the_search_do_what_they_say() {
    let mut w = over(DESK);
    w.click("pool:side");
    assert!(w.hands.app.settings().pool_to_side);
    w.click("pool:text");
    assert!(!w.hands.app.builder.prefs.search_effects);
    w.click("pool:hide");
    assert!(!w.hands.app.settings().pool_visible && !w.has("pool:filters"));
    w.hands.dispatch(Input::Key("f", true, true, false));
    w.settled();
    assert!(w.has("studio:done"), "Ctrl Shift F opens the pop-out");
}

#[test]
fn a_card_read_beside_the_deck_steps_its_copies_and_searches_by_what_it_is_filed_under() {
    let mut w = over(DESK);
    w.hands.app.builder.selection = Some(Selection::InPool(CardId(900_000_014), 13));
    // The scene's Side Deck is full: room for one.
    w.hands.app.builder.deck.side.pop();
    w.settled();
    let held = |w: &Window| {
        let card = w.hands.app.builder.cards.by_id(CardId(900_000_014)).expect("the card").clone();
        let state = &w.hands.app.builder;
        (state.copies_in(&card, DeckSection::Main), state.copies_in(&card, DeckSection::Side))
    };
    let (main, side) = held(&w);
    w.click("inspect:copies:main:more");
    assert_eq!(held(&w), (main + 1, side));
    w.click("inspect:copies:side:more");
    w.click("inspect:copies:main:less");
    assert_eq!(held(&w), (main, side + 1));
    w.click("inspect:race");
    let filter = &w.hands.app.builder.filter;
    assert_eq!((filter.races.clone(), filter.active_facet_count()), (vec!["Fairy".to_string()], 1));
    assert_eq!(sorted(&w), [6, 14, 22, 46, 54]);
    w.click("inspect:fold:details");
    assert!(!w.has("inspect:race"));
    assert_eq!(w.hands.app.settings().inspector_folded, ["details"]);
    w.click("inspect:fold:details");
    assert!(w.has("inspect:race"));
}

#[test]
fn the_cards_like_one_stand_in_the_pool_until_they_are_put_away() {
    let mut w = over(DESK);
    w.hands.app.builder.selection = Some(Selection::InPool(CardId(900_000_001), 0));
    w.settled();
    w.click("inspect:like");
    for _ in 0..200 {
        if w.has(lists::LIKE) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
        w.settled();
    }
    let like = w.hands.app.builder.likeness.clone().expect("cards like it");
    assert_eq!(like.label, "Like Made-up Lantern");
    assert_eq!(pool(&w), like.ids.iter().map(|id| id - 900_000_000).collect::<Vec<_>>(), "the likest first");
    assert!(!like.ids.is_empty() && !like.ids.contains(&900_000_001));
    w.click(lists::LIKE);
    assert_eq!((pool(&w).len(), w.hands.app.builder.likeness.clone()), (60, None));
    assert!(w.hands.app.settings().card_lists.is_empty(), "it was never a list");
}

#[test]
fn a_window_searches_away_from_its_frame_and_shows_the_last_asked() {
    let searched = || {
        let mut w = over(DESK);
        w.hands.app.builder.away = Some(w.hands.app.waker.clone());
        w.settled();
        w.key("slash");
        for letter in ["l", "a", "n", "t"] {
            w.typed(letter);
        }
        let stood = pool(&w).len() == 60;
        for _ in 0..4_000 {
            std::thread::sleep(std::time::Duration::from_millis(5));
            w.settled();
            if pool(&w).len() == 1 {
                break;
            }
        }
        assert_eq!(pool(&w), [1], "the last asked is the one shown");
        assert_eq!(w.hands.app.builder.query, "lant");
        stood
    };
    // On a busy machine the search may be done before the last letter is typed: it is given more goes.
    assert!((0..20).any(|_| searched()), "what was found stands while the next is looked for");
}

#[test]
fn the_lists_and_the_filters_are_the_settings_an_older_app_reads() {
    let mut w = over(DESK);
    w.click(lists::NEW);
    w.click("pool:filters");
    let text = stored(&w);
    for says in [
        r#""cardLists":[{"id":"list-1","name":"Considering","ids":[]}]"#,
        r#""poolList":"list-1""#,
        r#""filtersOpen":true"#,
    ] {
        assert!(text.contains(says), "{says} in {text}");
    }
    w.go(PageId::Decks);
    w.go(PageId::Builder);
    assert!(w.has("pool:filter:legal"), "and stand as they were on coming back");
}

fn stored(w: &Window) -> String {
    let settings = w.hands.app.settings();
    neue_core::stored::documents::neue_ui_text(settings).expect("written")
}

#[test]
fn what_a_card_is_filed_under_is_asked_of_the_pool_and_its_group_is_chosen_beside_the_deck() {
    let mut w = over((Form::Desk, (1920, 2400), 1.0));
    let mut pool = w.hands.app.builder.cards.cards().to_vec();
    pool[13].archetype = Some("Made-up Tale".into());
    w.hands.app.builder.renew_pool(neue_core::search::card_index::CardIndex::build(pool));
    let beside = |w: &mut Window| {
        w.hands.app.builder.selection = Some(Selection::InPool(CardId(900_000_014), 13));
        w.settled();
    };
    let kept = |w: &Window| w.hands.app.builder.filter.clone();
    beside(&mut w);
    w.click("inspect:archetype");
    assert_eq!(
        (kept(&w).archetypes.clone(), w.hands.app.builder.filter.active_facet_count()),
        (vec!["Made-up Tale".into()], 1)
    );
    beside(&mut w);
    w.click("inspect:attribute");
    let card = w.hands.app.builder.cards.by_id(CardId(900_000_014)).expect("the card").clone();
    assert_eq!((kept(&w).attributes.clone(), kept(&w).archetypes.len()), (vec![card.attribute], 0));
    beside(&mut w);
    w.click("inspect:group");
    let groups = w.hands.app.builder.groups.groups.ordered().into_iter().map(|g| g.name.clone());
    let names: Vec<String> = std::iter::once("No group".to_string()).chain(groups).collect();
    assert_eq!(w.menu(), names);
    let current = w.hands.app.builder.groups.groups.group_of(card.id).map(str::to_string);
    let group = |w: &Window, id: Option<&str>| {
        id.and_then(|id| w.hands.app.builder.groups.groups.by_id(id)).map_or("No group".into(), |g| g.name.clone())
    };
    assert_eq!(w.chosen(), [group(&w, current.as_deref())]);
    let does = w.hands.app.menu.as_ref().and_then(|menu| menu.rows[2].does.clone()).expect("a group's row");
    does(&mut w.hands.app);
    let now = w.hands.app.builder.groups.groups.group_of(card.id).map(str::to_string);
    assert_eq!(group(&w, now.as_deref()), names[2]);
}

#[test]
fn a_field_of_the_filters_lets_go_of_the_keys_to_whatever_is_pressed_next() {
    let mut w = over((Form::Desk, (1920, 2400), 1.0));
    w.key("f");
    assert!(w.hands.app.settings().filters_open);
    let atk = |w: &mut Window| {
        // Down to where its field is in sight.
        for by in 0..200_u16 {
            let shown = w.hands.page.press_at("pool:filter:atk:low").is_some_and(|r| r[3] - r[1] > 20.0);
            if shown {
                break;
            }
            w.hands.app.scrolls.insert("scroll:pool-filters".into(), f32::from(by) * 20.0);
            w.settled();
        }
        w.click("pool:filter:atk:low");
        assert!(!w.hands.app.builder.search_focused && w.hands.shell.field(&w.hands.app).is_some());
    };
    atk(&mut w);
    w.typed("1000");
    let range = |w: &Window| w.hands.app.builder.filter.atk_range.clone().map(|r| *r.start());
    assert_eq!(range(&w), Some(1000));
    // A press on the search has the keys from there.
    w.click_at(w.hands.middle("field:search"), neue_pages::desk::Button::Primary);
    w.typed("2");
    assert_eq!((range(&w), w.hands.app.builder.query.as_str()), (Some(1000), "2"));
    atk(&mut w);
    w.hands.dispatch(Input::Key("f", true, false, false));
    w.typed("3");
    assert_eq!((range(&w), w.hands.app.builder.query.as_str()), (Some(1000), "23"), "Ctrl F as well");
    w.key("escape");
    w.key("escape");
    // With the pool put away F brings it back with its filters in the other state.
    w.hands.app.builder.prefs.pool_visible = false;
    w.settled();
    w.key("f");
    assert!(w.hands.app.settings().pool_visible);
}

#[test]
fn a_list_shown_puts_the_likes_away_and_nothing_like_one_says_so() {
    let mut w = over(DESK);
    w.click(lists::NEW);
    let like = |w: &mut Window| {
        w.hands.app.builder.selection = Some(Selection::InPool(CardId(900_000_001), 0));
        w.settled();
        w.click("inspect:like");
    };
    let wait = |w: &mut Window| {
        for _ in 0..200 {
            if w.hands.app.builder.likeness.is_some() {
                return true;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
            w.settled();
        }
        false
    };
    like(&mut w);
    assert!(wait(&mut w) && w.has(lists::LIKE));
    assert!(w.has(lists::ADD), "the list stays chosen under them");
    w.click("pool:list:list-1");
    assert!(w.hands.app.builder.likeness.is_none() && w.hands.app.builder.filter.ranked.is_none());
    // Asked and at once put away, what comes of it is not shown.
    like(&mut w);
    lists::show(&mut w.hands.app, None);
    for _ in 0..20 {
        std::thread::sleep(std::time::Duration::from_millis(5));
        w.settled();
    }
    assert!(w.hands.app.builder.likeness.is_none());
    // Alone in the pool, a card is like none.
    let one = w.hands.app.builder.cards.by_id(CardId(900_000_001)).expect("it").clone();
    w.hands.app.builder.renew_pool(neue_core::search::card_index::CardIndex::build(vec![one]));
    like(&mut w);
    assert!(wait(&mut w));
    assert!(w.says("Nothing like it that the rules in force let in"), "{:?}", w.said());
    assert!(w.says("No matches.") && !w.says("Nothing on it yet."));
}

#[test]
fn a_menu_open_is_the_only_one_and_nothing_under_a_dialog_opens_one() {
    let mut w = over(DESK);
    w.click(lists::NEW);
    w.click(lists::NEW);
    let (first, second) = (w.at("pool:list:list-1"), w.at("pool:list:list-2"));
    w.right_click("pool:list:list-1");
    let has = |w: &Window, name: &str| w.menu().last().is_some_and(|row| row.contains(name));
    assert!(has(&w, "Considering"));
    w.click_at(second, neue_pages::desk::Button::Secondary);
    assert!(!has(&w, "List 2"), "the press puts the first away and opens nothing");
    w.key("escape");
    w.hands.dispatch(Input::Key("k", true, false, false));
    w.settled();
    w.click_at(first, neue_pages::desk::Button::Secondary);
    assert!(w.menu().is_empty(), "nor under the palette");
}

#[test]
fn a_card_over_a_deck_it_cannot_go_in_says_so_and_goes_home() {
    let mut w = over(DESK);
    let (from, to) = (w.hands.middle("card:main:13"), w.hands.middle("card:extra:3"));
    let deck = w.hands.app.builder.deck.clone();
    w.point(from);
    w.hands.dispatch(Input::Pressed(from.0, from.1, neue_pages::desk::Button::Primary, false));
    w.point((from.0 + 60.0, from.1));
    w.hands.lay_out();
    assert!(!w.says("Not here"));
    w.point(to);
    w.hands.lay_out();
    assert!(w.says("Not here"));
    w.hands.dispatch(Input::Released(to.0, to.1, neue_pages::desk::Button::Primary));
    w.settled();
    assert_eq!(w.hands.app.builder.deck, deck);
}

#[test]
fn the_count_says_how_many_were_found_by_their_text_and_the_words_beside_the_search_what_is_on() {
    let mut w = over(DESK);
    let mut pool = w.hands.app.builder.cards.cards().to_vec();
    pool[20].description = "It speaks of a Lantern and of nothing else.".into();
    w.hands.app.builder.renew_pool(neue_core::search::card_index::CardIndex::build(pool));
    w.key("slash");
    w.typed("lantern");
    w.settled();
    assert!(w.says("2 \u{b7} 1 by text"), "{:?}", w.said());
    w.click("pool:text");
    w.settled();
    assert!(w.hands.app.builder.results().0.len() == 1 && !w.mentions("by text"));
    let caption = |w: &Window, name: &str| {
        let found = w.hands.page.presses().into_iter().find(|(press, _)| press.name == name).expect("a press");
        (
            found.0.caption.clone().unwrap_or_default(),
            found.0.tip.as_ref().map(|tip| format!("{tip:?}")).unwrap_or_default(),
        )
    };
    assert_eq!(caption(&w, "pool:text").0, "Turn on");
    assert!(caption(&w, "pool:side").1.contains("Add to the side deck with right-click and Enter"));
    w.click("pool:side");
    assert_eq!(caption(&w, "pool:side").0, "Turn off");
    assert!(caption(&w, "pool:side").1.contains("Adding to the side deck. Shift adds to the main"));
    assert_eq!(caption(&w, "pool:filters").0, "Every filter, under the search");
    w.click("pool:filters");
    assert_eq!(caption(&w, "pool:filters").0, "Fold the filters");
    w.click("pool:filter:legal");
    assert!(w.says("Filters 1"));
}

#[test]
fn a_card_says_its_own_figures_and_removing_every_copy_offers_it_back() {
    let mut w = over((Form::Desk, (1920, 2400), 1.0));
    let mut pool = w.hands.app.builder.cards.cards().to_vec();
    let at = |n: i32| pool.iter().position(|card| card.id.0 == 900_000_000 + n).expect("the card");
    let (xyz, link, plain) = (at(1), at(2), at(3));
    let made = |pool: &mut Vec<Card>, at: usize, frame: &str, level: Option<i32>, value: Option<i32>| {
        let card = &mut pool[at];
        (card.frame_type, card.type_name) = (frame.into(), "Effect Monster".into());
        (card.level, card.link_value, card.pendulum_scale) = (level, value, None);
        (card.atk, card.def) = (None, Some(1_700));
    };
    made(&mut pool, xyz, "xyz", Some(4), None);
    made(&mut pool, link, "link", None, Some(3));
    made(&mut pool, plain, "effect_pendulum", Some(7), None);
    pool[plain].pendulum_scale = Some(0);
    w.hands.app.builder.renew_pool(neue_core::search::card_index::CardIndex::build(pool));
    let read = |w: &mut Window, n: i32| {
        w.hands.app.builder.selection = Some(Selection::InPool(CardId(900_000_000 + n), 0));
        w.settled();
        w.key("space");
        w.settled();
        let figures = ["Rank", "Level", "Link", "ATK", "DEF", "Scale", "?", "1700"].map(|words| w.says(words));
        w.key("escape");
        w.settled();
        assert!(!w.says("ATK"), "closed");
        figures
    };
    assert_eq!(read(&mut w, 1), [true, false, false, true, true, false, true, true]);
    assert_eq!(read(&mut w, 2), [false, false, true, true, false, false, true, false]);
    assert_eq!(read(&mut w, 3), [false, true, false, true, true, true, true, true]);
    let id = w.hands.app.builder.deck.main[0];
    let deck = w.hands.app.builder.deck.clone();
    let card = w.hands.app.builder.cards.by_id(id).expect("the card").clone();
    w.hands.app.builder.remove_all_copies(&card, DeckSection::Main);
    w.settled();
    let said = format!("Removed every copy of {} from Main.", card.name);
    assert!(w.says(&said) && w.says("Undo"), "{:?}", w.said());
    w.hands.dispatch(Input::Key("z", true, false, false));
    assert_eq!(w.hands.app.builder.deck, deck);
}

#[test]
fn each_list_says_what_a_press_does_and_which_is_shown() {
    let mut w = over(DESK);
    let heard = |w: &Window, name: &str| {
        let found = w.hands.page.presses().into_iter().find(|(press, _)| press.name == name).expect(name);
        (found.0.caption.clone().unwrap_or_default(), found.0.tip.clone().unwrap_or_default(), found.0.menu)
    };
    assert!(!w.has(lists::ADD), "no list is shown to be added to");
    w.click(lists::NEW);
    w.click(lists::NEW);
    let tip = "Right-click to add cards to it or delete it. L puts the card you are reading on it";
    assert_eq!(heard(&w, "pool:list:list-2"), ("Every card".into(), tip.into(), true));
    assert_eq!(heard(&w, "pool:list:list-1"), ("Show".into(), tip.into(), true));
    // Shown and put away again, it is the one cards go on.
    w.click("pool:list:list-1");
    w.click(lists::ALL);
    assert!(!w.has(lists::ADD));
    read(&mut w, 8);
    w.key("l");
    assert_eq!(all(&w), [one("Considering", &[8]), one("List 2", &[])]);
    // A list chosen for the pop-out from its own menu.
    w.right_click("pool:list:list-2");
    w.click("menu:list:add");
    assert!(w.says("Adding to List 2"), "{:?}", w.said());
    w.key("escape");
    // With no list the last one used, the first is.
    w.hands.app.update_settings(|s| s.active_list = None);
    read(&mut w, 9);
    w.key("l");
    assert_eq!(all(&w)[0].1, [8, 9]);
    w.hands.app.builder.form = Form::Tablet;
    w.settled();
    assert_eq!(heard(&w, "pool:list:list-1").1, "Hold to add cards to it or delete it");
}

#[test]
fn a_range_replaced_from_elsewhere_leaves_nothing_in_its_fields() {
    let mut w = over((Form::Desk, (1920, 3000), 1.0));
    w.key("f");
    w.hands.app.scrolls.insert("scroll:pool-filters".into(), 1_000.0);
    w.settled();
    w.click("pool:filter:atk:low");
    w.typed("1500");
    w.key("enter");
    w.hands.app.builder.selection = Some(Selection::InPool(CardId(900_000_014), 13));
    w.settled();
    w.click("inspect:race");
    assert_eq!(w.hands.app.builder.filter.atk_range, None);
    w.click("pool:filter:atk:high");
    w.typed("9");
    assert_eq!(w.hands.app.builder.filter.atk_range, Some(0..=9));
    // The figures of another script are figures (B1200).
    w.key("backspace");
    w.typed("\u{0668}");
    assert_eq!(w.hands.app.builder.filter.atk_range, Some(0..=8));
}

#[test]
fn the_end_of_a_range_beside_the_one_typed_is_kept_as_it_reads() {
    let mut w = over((Form::Desk, (1920, 3000), 1.0));
    let mut filter = (*w.hands.app.builder.filter).clone();
    filter.atk_range = Some(1_500..=20_000);
    w.hands.app.builder.set_filter(filter);
    w.key("f");
    w.hands.app.scrolls.insert("scroll:pool-filters".into(), 1_000.0);
    w.settled();
    let reads = |w: &mut Window, end: &str| {
        w.click(&format!("pool:filter:atk:{end}"));
        w.hands.shell.field(&w.hands.app).map(str::to_string).expect("the field")
    };
    assert_eq!((reads(&mut w, "high"), reads(&mut w, "low")), ("20000".into(), "1500".into()));
    w.typed("0");
    // The far end was never typed, only read off the filter; it stays.
    assert_eq!(w.hands.app.builder.filter.atk_range, Some(15_000..=20_000));
    for _ in 0..5 {
        w.key("backspace");
    }
    w.typed("0");
    assert_eq!(w.hands.app.builder.filter.atk_range, Some(0..=20_000));
    assert_eq!(reads(&mut w, "high"), "20000");
    assert_eq!(reads(&mut w, "low"), "0", "as it was typed, though the filter's own nought reads as nothing");
}

#[test]
fn a_list_with_cards_searched_for_another_has_no_matches() {
    let mut w = over(DESK);
    w.click(lists::NEW);
    w.click(lists::ALL);
    read(&mut w, 9);
    w.key("l");
    w.click("pool:list:list-1");
    assert_eq!(pool(&w), [9]);
    w.key("slash");
    w.typed("qqqq");
    for _ in 0..200 {
        std::thread::sleep(std::time::Duration::from_millis(5));
        w.settled();
        if pool(&w).is_empty() {
            break;
        }
    }
    assert_eq!((w.hands.app.builder.query.as_str(), pool(&w).len()), ("qqqq", 0));
    assert!(w.says("No matches.") && !w.says("Nothing on it yet."));
}

#[test]
fn the_likes_put_away_by_their_own_tag_give_the_list_back() {
    let mut w = over(DESK);
    w.click(lists::NEW);
    w.click("pool:list:list-1");
    w.hands.app.builder.selection = Some(Selection::InPool(CardId(900_000_001), 0));
    w.settled();
    w.key("l");
    w.click("pool:list:list-1");
    w.click("inspect:like");
    for _ in 0..400 {
        if w.has(lists::LIKE) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
        w.settled();
    }
    assert!(pool(&w).len() > 1);
    w.click(lists::LIKE);
    assert_eq!((pool(&w), all(&w)), (vec![1], vec![one("[Considering]", &[1])]));
}
