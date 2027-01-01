//! What a phone lying down, or one with large letters, has too little room for: the deck's name in the bar beside *Update*, the
//! pool's tabs, the deck's row, what a search finds over the soft keyboard, and the pool's cards under their own lines (LATER 30 to
//! 32, 48 and 52).
#![cfg(target_os = "linux")]

use neue_pages_common as common;

use common::decks::{settle, shots_of};
use common::window::Window;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::input::desk_words;
use neue_core::layout::phone_deck::PhoneCardSize;
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use neue_kit::kit::{Kit, Role};
use neue_kit::layout::{Constraints, INFINITY, Property, Reading, measure};
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::fingers::{Finger, FingerPhase};
use neue_pages::shell::PageId;

const UPRIGHT: [(i32, i32); 3] = [(320, 640), (360, 740), (412, 892)];
const LYING: [(i32, i32); 3] = [(640, 320), (740, 360), (892, 412)];

fn phone((wide, high): (i32, i32), letters: f32, page: PageId) -> Window {
    let mut w = Window::over(Form::Phone { tall: high > wide }, (wide * 2, high * 2), 2.0, PageId::Builder);
    w.hands.app.font_scale = letters.min(2.0);
    // Android's largest, and the app's own largest over it.
    w.hands.app.update_settings(|s| s.text_scale = (letters > 2.0).then_some(1.3));
    w.go(page);
    still(&mut w);
    w
}

/// What glides has arrived.
fn still(w: &mut Window) {
    for _ in 0..3 {
        w.hands.clock += 3_000;
        w.settled();
    }
}

/// The words `said`, the first there are of them.
fn read(w: &Window, said: &str) -> Option<Reading> {
    let all = w.hands.page.readings();
    all.into_iter().find(|r| r.value == said && r.exact[2] > r.exact[0])
}

/// Whether `read`, in `role` whose lines are `line` sp, has the width it asks for at the size it is set.
fn whole(kit: &Kit, read: &Reading, role: Role, line: f32) -> bool {
    let (wide, tall) = (read.exact[2] - read.exact[0], read.exact[3] - read.exact[1]);
    wide + 1.0 >= kit.clone().with_text(tall / kit.density / line).width_of(&read.value, role) as f32 * 0.98
}

/// *Update* and *More…* are set smaller before the deck's name and whether it is legal go, or the page's title; and neither is
/// smaller than its own size, or gone.
#[test]
fn an_update_leaves_a_phone_s_bar_to_say_where_you_are() {
    for size in UPRIGHT {
        for letters in [2.0, 2.6] {
            for page in [PageId::Builder, PageId::Decks, PageId::Settings] {
                let mut w = phone(size, letters, page);
                w.hands.app.update = Some("9.9.9".into());
                still(&mut w);
                let at = format!("{size:?} x{letters} {page:?}");
                let said: &[(&str, Role, f32)] = match page {
                    PageId::Builder => &[("deck", Role::TextMedium, 20.0), ("Legal in TCG", Role::Label, 16.0)],
                    _ => &[(page.title(), Role::Title, 28.0)],
                };
                for (words, role, line) in said {
                    let own = read(&w, words).unwrap_or_else(|| panic!("{at}: no {words}: {:?}", w.said()));
                    assert!(whole(&w.hands.kit, &own, *role, *line), "{at}: {own:?}");
                    assert!(own.exact[3] - own.exact[1] >= *line * 2.0 - 2.0, "{at}: {words} is under its own size");
                }
                for words in ["Update", "More"] {
                    let own = read(&w, words).unwrap_or_else(|| panic!("{at}: no {words}"));
                    assert!(own.exact[3] - own.exact[1] >= 38.0, "{at}: {own:?}");
                    assert!(whole(&w.hands.kit, &own, Role::Text, 20.0), "{at}: {own:?}");
                }
            }
        }
    }
}

/// With the groups out the pool has a third tab with a count: the three ran into each other.
#[test]
fn a_phone_s_pool_tabs_stand_apart_with_large_letters() {
    for size in UPRIGHT.into_iter().chain(LYING) {
        for letters in [1.0, 2.0, 2.6] {
            let mut w = phone(size, letters, PageId::Builder);
            w.hands.app.builder.set_groups(true);
            still(&mut w);
            let tab = |words: &str| {
                let own = w.hands.page.press_at(&format!("dock-pane:{}", words.to_lowercase()));
                let own = own.unwrap_or_else(|| panic!("no tab {words}: {:?}", w.does("")));
                let all = w.hands.page.readings();
                let inside = |r: &Reading| {
                    let middle = f32::midpoint(r.exact[1], r.exact[3]);
                    middle > own[1] && middle < own[3] && r.exact[0] < own[2] && r.exact[2] > own[0]
                };
                all.into_iter().filter(|r| r.property == Property::Text && inside(r)).collect::<Vec<_>>()
            };
            for (words, count) in [("Cards", 1), ("Groups", 2), ("Details", 1)] {
                let said = tab(words);
                assert_eq!(said.len(), count, "{size:?} x{letters}: {words} has its own words alone: {said:?}");
                assert!(said.iter().all(|r| whole(&w.hands.kit, r, Role::Text, 20.0)), "{size:?} x{letters}: {said:?}");
            }
        }
    }
}

/// The three words of a phone's deck row are of one size and whole.
#[test]
fn a_phone_s_deck_row_gives_its_letters_before_a_word() {
    for size in UPRIGHT.into_iter().chain(LYING) {
        for letters in [1.0, 2.0, 2.6] {
            let w = phone(size, letters, PageId::Builder);
            let tall = ["Groups", "View", "Fitted"].map(|words| {
                let own = read(&w, words).unwrap_or_else(|| panic!("{size:?} x{letters}: no {words}: {:?}", w.said()));
                assert!(whole(&w.hands.kit, &own, Role::Text, 20.0), "{size:?} x{letters}: {own:?}");
                own.exact[3] - own.exact[1]
            });
            assert!(
                (tall[0] - tall[2]).abs() <= 1.0 && (tall[1] - tall[2]).abs() <= 1.0,
                "{size:?} x{letters}: {tall:?}"
            );
        }
    }
}

/// How much of the first row of the pool's cards is in sight over `foot`, of a whole card.
fn of_a_card(w: &Window, foot: f32) -> f32 {
    let name = "card:pool:0";
    let [_, top, _, low] = w.hands.page.whole(name).unwrap_or_else(|| panic!("no card is found: {:?}", w.said()));
    (low.min(foot) - top).max(0.0) / (low - top)
}

/// Searched lying down, what is found had a hand's breadth of height at the most: it has the bar's too now, and the deck does not move.
#[test]
fn what_a_search_finds_is_seen_over_the_keyboard_of_a_phone_lying_down() {
    for size in LYING {
        for letters in [1.0, 2.0] {
            let mut w = phone(size, letters, PageId::Builder);
            let deck = w.hands.page.whole("card:main:0");
            w.tap("field:search");
            w.hands.app.ime = size.1 * 11 / 10;
            w.typed("a");
            still(&mut w);
            let at = format!("{size:?} x{letters}");
            let clear = (w.hands.size.1 - w.hands.app.ime) as f32;
            assert!(of_a_card(&w, clear) >= 0.7, "{at}: {} of a card", of_a_card(&w, clear));
            let field = w.hands.page.whole("field:search").expect("the field");
            assert!(field[1] >= 0.0 && field[3] <= clear, "{at}: {field:?}");
            assert_eq!(w.hands.page.whole("card:main:0"), deck, "{at}: no card of the deck jumps");
            // What is found over the bar's place is pressed there.
            let middle = w.hands.page.press_at("field:search").expect("it takes the finger");
            assert!(middle[1] < 96.0, "{at}: it stands in the bar's place: {middle:?}");
            // The deck's name is not there to be renamed unseen, nor to be read.
            assert!(!w.has("action:deck-name"), "{at}");
            // The keyboard gone, the deck's name is back and the pool under the bar.
            w.hands.app.ime = 0;
            still(&mut w);
            assert!(w.hands.page.whole("field:search").expect("the field")[1] >= 96.0, "{at}");
        }
    }
}

fn drag(w: &mut Window, (x, from): (f32, f32), to: f32) {
    let finger = |w: &mut Window, phase, y| {
        let time = w.hands.clock;
        w.hands.dispatch(Input::Finger(Finger { id: 1, phase, x, y, time }));
        w.hands.lay_out();
    };
    finger(w, FingerPhase::Down, from);
    for step in 1..=10 {
        w.hands.clock += 16;
        finger(w, FingerPhase::Moved, from + (to - from) * step as f32 / 10.0);
    }
    // It rests, so nothing runs on.
    w.hands.clock += 400;
    finger(w, FingerPhase::Moved, to);
    finger(w, FingerPhase::Up, to);
    still(w);
}

/// Lying down the pool's own lines stood over three quarters of a card and stayed there: a finger that draws the cards up folds them
/// away under the search, and draws them out again.
#[test]
fn the_pool_s_cards_rise_over_its_lines_on_a_phone_lying_down() {
    for size in LYING {
        for letters in [1.0, 2.0] {
            let mut w = phone(size, letters, PageId::Builder);
            let at = format!("{size:?} x{letters}");
            let head = |w: &Window| {
                let r = w.hands.page.whole("scroll:pool-head").expect("the lines");
                r[3] - r[1]
            };
            let top = |w: &Window| w.hands.page.whole("card:pool:0").expect("a card")[1];
            let (stood, was) = (head(&w), top(&w));
            let foot = w.hands.size.1 as f32;
            let x = w.hands.page.whole("card:pool:0").map(|r| f32::midpoint(r[0], r[2])).expect("a card");
            drag(&mut w, (x, foot - 20.0), foot - 80.0);
            assert!((was - top(&w) - 60.0).abs() < 34.0, "{at}: the card goes with the finger, {was} to {}", top(&w));
            drag(&mut w, (x, foot - 20.0), 60.0);
            assert!((head(&w) - 112.0).abs() < 2.0, "{at}: the search alone stays, {stood} to {}", head(&w));
            assert!(w.has("field:search"), "{at}");
            for _ in 0..12 {
                drag(&mut w, (x, foot - 100.0), foot - 10.0);
            }
            assert!((head(&w) - stood).abs() < 1.0 && (top(&w) - was).abs() < 1.0, "{at}: they are back");
        }
    }
}

/// What an empty section says on a phone whose pool adds to the Main and Extra Decks.
fn hint_in(section: &str) -> &'static str {
    desk_words::empty_section(true, section != "side")
}

/// How an empty section is filled was cut through a line: a row of cards fifteen across is lower than one line of it, and the Side
/// Deck's takes two (B1739).
#[test]
fn an_empty_section_s_hint_is_read_to_its_last_line() {
    let made_up = |count: usize| (0..count).map(|i| CardId(900_000_001 + (i as i32 % 20))).collect::<Vec<_>>();
    for size in UPRIGHT.into_iter().chain([(411, 914)]).chain(LYING) {
        for letters in [1.0, 1.3, 2.0, 2.6] {
            for (main, extra) in [(0, 0), (9, 0), (60, 0), (40, 15)] {
                for cards in [PhoneCardSize::Overview, PhoneCardSize::Large] {
                    if cards == PhoneCardSize::Large && main != 9 {
                        continue;
                    }
                    let mut w = phone(size, letters, PageId::Builder);
                    w.hands.app.builder.prefs.cards = cards;
                    w.hands.app.builder.deck = Deck { main: made_up(main), extra: made_up(extra), ..Deck::default() };
                    still(&mut w);
                    let at = format!("{size:?} x{letters}, {main} and {extra}, {cards:?}");
                    let empty = usize::from(main == 0) + usize::from(extra == 0) + 1;
                    let said: Vec<_> =
                        w.hands.page.readings().into_iter().filter(|r| r.value.contains("or drag it here")).collect();
                    assert_eq!(said.len(), empty, "{at}: {:?}", w.said());
                    let pane = w.hands.page.whole("pane:side").expect("the Side Deck");
                    let across = (pane[2] - pane[0]) as i32;
                    if cards == PhoneCardSize::Large {
                        // It scrolls, so what is out of sight has no box to read: the section has the room for every line.
                        for (section, hint) in [("main", main == 0), ("extra", extra == 0), ("side", true)] {
                            let Some(hint) = hint.then(|| hint_in(section)) else { continue };
                            let words = w.hands.kit.clone().with_text(letters).words(hint, false, true);
                            let asks = measure(&words, Constraints::up_to(across, INFINITY)).bounds.height as f32;
                            let grid = w.hands.page.whole(&format!("grid:{section}")).expect("the section");
                            assert!(grid[3] - grid[1] + 1.0 >= asks, "{at}: {section} {grid:?} for {asks}");
                        }
                        continue;
                    }
                    for one in said {
                        let box_of = (one.exact[2] - one.exact[0], one.exact[3] - one.exact[1]);
                        // The size they were set at is the one whose lines are as wide as the box.
                        let own = letters;
                        let whole = (0..=8).map(|step| own - (own - 1.0) * step as f32 / 8.0).any(|scale| {
                            let words = w.hands.kit.clone().with_text(scale).words(&one.value, false, true);
                            let asks = measure(&words, Constraints::up_to(across, INFINITY)).bounds;
                            (asks.width as f32 - box_of.0).abs() < 1.5 && (asks.height as f32 - box_of.1).abs() < 1.5
                        });
                        assert!(whole, "{at}: {one:?}");
                    }
                }
            }
        }
    }
}

/// A page of Settings had 124 dp of a phone lying down, under its own name said twice.
#[test]
fn settings_are_named_once_on_a_phone_lying_down() {
    for size in LYING {
        let w = phone(size, 1.0, PageId::Settings);
        // On the page: the bar says it, and the index.
        let named = |r: &Reading| r.value == "Settings" && r.exact[0] > 112.0 && r.exact[1] > 96.0;
        assert!(!w.hands.page.readings().iter().any(named), "{size:?}: {:?}", w.said());
        assert!(read(&w, "Settings").is_some_and(|r| r.exact[1] < 96.0));
        assert!(!w.mentions("Stored on this phone"));
    }
}

/// An event's odds and its rounds stand two screens under its form on a phone held upright, and its first line goes there (B182).
#[test]
fn a_plan_s_odds_are_one_tap_from_its_top() {
    for size in UPRIGHT {
        for letters in [1.0, 2.0] {
            let shots = shots_of("prep");
            let mut scene = shots.iter().find(|shot| shot.name == "plan-phone").expect("the shot").scene();
            let w = &mut scene.framed;
            (w.size, w.density, w.app.font_scale) = ((size.0 * 2, size.1 * 2), 2.0, letters);
            settle(w);
            settle(w);
            let at = format!("{size:?} x{letters}");
            let placed = w.lay_out();
            let foot = w.size.1 as f32;
            assert!(placed.whole("prep:odds").expect("the odds")[1] > foot, "{at}: they are out of sight");
            let press = placed.press_at("prep:down").unwrap_or_else(|| panic!("{at}: nothing goes there"));
            assert!(press[3] < foot && press[3] - press[1] >= 80.0, "{at}: {press:?}");
            drop(placed);
            w.press("prep:down");
            settle(w);
            let placed = w.lay_out();
            let (odds, page) = (placed.whole("prep:odds").expect("it"), placed.whole("scroll:prep").expect("it"));
            assert!((odds[1] - page[1]).abs() < 2.0, "{at}: {odds:?} on {page:?}");
        }
    }
}

/// What a tap on a siding's cards does is read to its last word, under its section's title where it has no room beside it (LATER 52).
#[test]
fn what_a_tap_sides_is_read_to_its_end_with_large_letters() {
    for (wide, _) in UPRIGHT {
        for letters in [1.3, 2.0] {
            let shots = shots_of("siding");
            let mut scene = shots.iter().find(|shot| shot.name == "siding-phone").expect("the shot").scene();
            let w = &mut scene.framed;
            // High enough for the whole of the page to be read at once.
            (w.size, w.density, w.app.font_scale) = ((wide * 2, 12_000), 2.0, letters);
            settle(w);
            settle(w);
            let (kit, all) = (w.kit(), w.lay_out().readings());
            let hints: Vec<_> = all.iter().filter(|r| r.value.starts_with("tap to ")).collect();
            assert!(hints.len() >= 2, "{wide} x{letters}: {hints:?}");
            for hint in hints {
                // Under its title it has as many lines as it asks for; beside it, one.
                let lines = hint.exact[3] - hint.exact[1] > 40.0 * letters * 1.5;
                assert!(lines || whole(&kit, hint, Role::Text, 20.0), "{wide} x{letters}: {hint:?}");
            }
        }
    }
}

/// *Filters…* opened while the pool's lines are folded away, all of them or some, has them back in sight.
#[test]
fn the_pool_s_lines_come_back_for_its_filters() {
    for size in LYING {
        for all in [false, true] {
            let mut w = phone(size, 1.0, PageId::Builder);
            let foot = w.hands.size.1 as f32;
            let x = w.hands.page.whole("card:pool:0").map(|r| f32::midpoint(r[0], r[2])).expect("a card");
            drag(&mut w, (x, foot - 20.0), if all { 60.0 } else { foot - 60.0 });
            assert!(w.hands.app.builder.pool_lift > 0.0, "{size:?}: they fold away");
            if all {
                w.hands.dispatch(Input::Chosen(DeskAction::ToggleFilters));
            } else {
                w.tap("pool:filters");
            }
            still(&mut w);
            assert!(w.hands.app.builder.prefs.filters_open, "{size:?} {all}");
            assert!(w.hands.app.builder.pool_lift.abs() < 0.5, "{size:?} {all}: they are in sight");
        }
    }
}

/// Few cards found are drawn up no further than they are to be seen for: the lines over them stay.
#[test]
fn the_pool_s_lines_stay_over_few_cards() {
    for size in LYING {
        let mut w = phone(size, 1.0, PageId::Builder);
        w.tap("field:search");
        w.typed("lantern");
        still(&mut w);
        assert_eq!(w.hands.app.builder.results().0.len(), 1, "{size:?}: one is found");
        let foot = w.hands.size.1 as f32;
        let x = w.hands.page.whole("card:pool:0").map(|r| f32::midpoint(r[0], r[2])).expect("a card");
        drag(&mut w, (x, foot - 20.0), 60.0);
        let (lift, card) = (w.hands.app.builder.pool_lift, w.hands.page.whole("card:pool:0").expect("it"));
        assert!(
            lift.abs() < 0.5 || card[3] >= foot - 40.0,
            "{size:?}: {lift} up, and the card ends at {} of {foot}",
            card[3]
        );
    }
}

/// The day of an event with one thumb: the next round stands in the first screen however many are written, and its siding plan
/// and its clock are a tap from it.
#[test]
fn a_round_is_written_from_the_first_screen_of_the_day() {
    for size in UPRIGHT {
        let shots = shots_of("prep");
        let mut scene = shots.iter().find(|shot| shot.name == "day-phone").expect("the shot").scene();
        let w = &mut scene.framed;
        (w.size, w.density) = ((size.0 * 2, size.1 * 2), 2.0);
        settle(w);
        settle(w);
        let foot = (w.size.1 - 112) as f32;
        let at = |w: &neue_pages_common::frame::Framed, name: &str| w.lay_out().whole(name).expect("it is there");
        assert!(at(w, "prep:round-foe:0")[3] < foot, "{size:?}: who it is against");
        let stood = at(w, "prep:round:0");
        assert!(size.1 < 700 || stood[3] < foot, "{size:?}: how it ended, {stood:?}");
        w.app.scrolls.insert("scroll:prep".into(), 200.0);
        w.press("prep:round-foe:0");
        w.press("prep:round:0");
        settle(w);
        w.app.scrolls.insert("scroll:prep".into(), 0.0);
        settle(w);
        assert_eq!(at(w, "prep:round:0").map(f32::to_bits), stood.map(f32::to_bits), "{size:?}: it is where it was");
        // Its clock is the Duel Companion's.
        w.app.scrolls.insert("scroll:prep".into(), 400.0);
        w.press("prep:round-foe:1");
        w.press("prep:round-clock");
        assert!(w.app.asked.contains(&neue_pages::menus::Ask::Companion), "{size:?}");
        w.press("prep:round-siding");
        settle(w);
        assert_eq!(w.shell.page(), PageId::Siding, "{size:?}");
        let read = w.lay_out().readings();
        assert!(read.iter().any(|r| r.value == "vs Glass Heron"), "{size:?}: the plan against them");
    }
}

/// A judge asks for the list: it is a tap from the first screen, upright and lying down, and has the whole window.
#[test]
fn a_decklist_is_shown_alone_from_the_first_screen() {
    for size in UPRIGHT.into_iter().chain(LYING) {
        let shots = shots_of("prep");
        let mut scene = shots.iter().find(|shot| shot.name == "decklist-phone").expect("the shot").scene();
        let w = &mut scene.framed;
        (w.size, w.density) = ((size.0 * 2, size.1 * 2), 2.0);
        w.app.builder.form = Form::Phone { tall: size.1 > size.0 };
        settle(w);
        settle(w);
        let asks = w.lay_out().press_at("prep:list-alone").unwrap_or_else(|| panic!("{size:?}: it is in sight"));
        assert!(asks[3] - asks[1] >= 88.0, "{size:?}: a finger's own height, {asks:?}");
        w.press("prep:list-alone");
        settle(w);
        let placed = w.lay_out();
        let list = placed.whole("scroll:prep:list").expect("the list");
        assert!(list[3] >= w.size.1 as f32 - 1.0 && list[1] <= 112.0, "{size:?}: {list:?}");
        assert!(placed.readings().iter().any(|r| r.value == "Made-up Lantern"), "{size:?}");
        drop(placed);
        assert!(neue_pages::pages::prep_list_is_alone(&w.app));
        w.press("prep:list-close");
        settle(w);
        assert!(!neue_pages::pages::prep_list_is_alone(&w.app));
    }
}
