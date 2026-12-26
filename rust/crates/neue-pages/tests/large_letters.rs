//! The largest letters the system has, on the smallest phone and a tablet held upright: no word that names a place or an
//! action is cut where it stands in a place that cannot grow (B529, B530, B532, B533, B535, B539).

use neue_pages_common as common;

use common::window::Window;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::input::{desk_touch, desk_words, duel_input, mapper_input, present_input, shootout_input};
use neue_core::kotlinx;
use neue_core::stored::generated::{PrepDoc, TestGame};
use neue_kit::kit::{Kit, Role};
use neue_kit::layout::{Constraints, INFINITY, Property, Reading, measure};
use neue_pages::builder::{ADVANCED, FILTERS, Form, SEARCH, TO_SIDE};
use neue_pages::shell::{Drawn, Note, PageId};
use neue_pages::webs::Webs;

/// Android's largest, and two on the way to it.
const LETTERS: [f32; 4] = [1.0, 1.3, 1.5, 2.0];
const UPRIGHT: (Form, (i32, i32), f32) = (Form::Phone { tall: true }, (1080, 1920), 3.0);
const LYING: (Form, (i32, i32), f32) = (Form::Phone { tall: false }, (1920, 1080), 3.0);

fn over((form, size, density): (Form, (i32, i32), f32), letters: f32, page: PageId) -> Window {
    let mut window = Window::over(form, size, density, PageId::Builder);
    window.hands.app.font_scale = letters;
    window.go(page);
    window
}

/// The kit the page is drawn with: the window's own has its letters at their ordinary size.
fn drawn(window: &Window) -> Kit {
    window.hands.kit.clone().with_text(window.hands.app.text_scale())
}

/// Whether the words of `read`, in `role` whose lines are `line` sp, have the width they ask for at the size they are set.
fn whole(window: &Window, read: &Reading, role: Role, line: f32) -> bool {
    let kit = &window.hands.kit;
    let (wide, tall) = (read.exact[2] - read.exact[0], read.exact[3] - read.exact[1]);
    let set = kit.clone().with_text(tall / kit.density / line);
    // A pixel's rounding of the line's height is a hundredth of a word's width.
    wide + 1.0 >= set.width_of(&read.value, role) as f32 * 0.98
}

fn said(window: &Window, words: &str) -> Vec<Reading> {
    let all = window.hands.page.readings();
    all.into_iter().filter(|r| r.property == Property::Text && r.value == words && r.exact[3] > r.exact[1]).collect()
}

#[test]
fn a_card_sided_out_says_so_whole_on_a_small_card() {
    let tablet = (Form::Tablet, (1_600, 2_560), 2.0);
    for letters in LETTERS {
        for place in [tablet, UPRIGHT] {
            let mut window = over(place, letters, PageId::Format);
            let ids = window.ids();
            window.hands.app.with(|webs: &mut Webs, app| webs.side(app, &ids[0], Some(&ids[1])));
            window.settled();
            let mut marks = Vec::new();
            for step in 0..60 {
                window.hands.app.scrolls.insert("scroll:siding:body".to_string(), step as f32 * 90.0);
                window.hands.lay_out();
                // The plan's own heading says "Out" too, over the cards it takes: a mark is in ink on a card's foot.
                let on_card = |r: &Reading| {
                    let middle = (f32::midpoint(r.exact[0], r.exact[2]), f32::midpoint(r.exact[1], r.exact[3]));
                    window.hands.page.hit("siding:card:main:", middle.0, middle.1).is_some()
                };
                marks = said(&window, "Out").into_iter().filter(on_card).collect();
                if !marks.is_empty() {
                    break;
                }
            }
            assert!(!marks.is_empty(), "x{letters}, {:?}: no card is marked", place.1);
            for mark in marks.iter().filter(|r| r.exact[3] - r.exact[1] > 14.0) {
                assert!(whole(&window, mark, Role::Label, 16.0), "x{letters}, {:?}: {:?}", place.1, mark.exact);
            }
        }
    }
}

#[test]
fn what_an_empty_siding_page_asks_for_is_reached_by_scrolling() {
    for letters in LETTERS {
        for place in [UPRIGHT, LYING] {
            let mut window = over(place, letters, PageId::Siding);
            for name in ["siding:save", "siding:new"] {
                let found = (0..80).any(|step| {
                    window.hands.app.scrolls.insert("scroll:siding:empty".to_string(), step as f32 * 30.0);
                    window.hands.lay_out();
                    window.hands.page.press_at(name).is_some_and(|at| at[3] - at[1] > 100.0)
                });
                assert!(found, "{name} at x{letters}, {:?}", place.1);
                window.click(name);
                window.settled();
            }
        }
    }
}

#[test]
fn a_menu_names_every_page_and_lets_its_hints_go_first() {
    for letters in LETTERS {
        let mut window = over(UPRIGHT, letters, PageId::Decks);
        window.tap("action:more");
        for name in ["Present", "Duel", "Shootout"] {
            let Some(row) = said(&window, name).into_iter().find(|r| r.exact[1] < 1_700.0) else { continue };
            assert!(whole(&window, &row, Role::Text, 20.0), "{name} at x{letters}: {:?}", row.exact);
        }
        let present = said(&window, "Present");
        assert!(!present.is_empty(), "x{letters}: {:?}", window.said());
        // A hint with room for it is there, and none is a sliver of itself.
        let hints = ["The end boards a deck can make", "Hands judged, cards rated", "The duel simulator", "Search"];
        for hint in hints.iter().flat_map(|hint| said(&window, hint)) {
            let own = window.hands.kit.width_of(&hint.value, Role::Label) as f32;
            assert!(hint.exact[2] - hint.exact[0] >= own.min(40.0 * 3.0) - 1.0, "x{letters}: {hint:?}");
        }
        assert!(letters > 1.0 || !said(&window, "The duel simulator").is_empty(), "x{letters}: {:?}", window.said());
    }
}

#[test]
fn a_phone_s_tabs_say_their_pages_whole_and_inside_the_bar() {
    for letters in LETTERS {
        let window = over(UPRIGHT, letters, PageId::Decks);
        for name in ["Builder", "Decks", "Siding", "Format", "Prep", "Shootout", "Settings"] {
            let tab = said(&window, name).into_iter().rfind(|r| r.exact[1] > 1_920.0 - 56.0 * 3.0);
            let tab = tab.unwrap_or_else(|| panic!("no tab says {name} at x{letters}"));
            assert!(whole(&window, &tab, Role::Label, 16.0), "{name} at x{letters}: {:?}", tab.exact);
            assert!(tab.exact[3] <= 1_920.0, "{name} at x{letters} stands off the window: {:?}", tab.exact);
        }
    }
}

/// On a phone wide enough for its names at any size, it is the bar's height that stops them.
#[test]
fn a_wide_phone_s_tabs_keep_both_their_lines_in_the_bar() {
    let window = over((Form::Phone { tall: true }, (2_700, 2_700), 3.0), 2.0, PageId::Decks);
    let bar = 2_700.0 - 56.0 * 3.0;
    let inside: Vec<Reading> = window
        .hands
        .page
        .readings()
        .into_iter()
        .filter(|r| r.property == Property::Text && r.exact[3] > bar + 1.0)
        .collect();
    let name = inside.iter().find(|r| r.value == "Decks").expect("the tab");
    let numeral = inside.iter().find(|r| r.value == "02").expect("its numeral");
    assert!(name.exact[3] <= 2_700.0 && numeral.exact[1] >= bar, "{:?} {:?}", numeral.exact, name.exact);
    assert!(name.exact[3] - name.exact[1] > 16.0 * 3.0 * 1.3, "and are larger there: {:?}", name.exact);
    // A bar too short for both would squeeze the name, under the numeral, and not the numeral.
    let squeezed = (numeral.exact[3] - numeral.exact[1]) - (name.exact[3] - name.exact[1]);
    assert!(squeezed.abs() < 1.5, "{:?} {:?}", numeral.exact, name.exact);
}

#[test]
fn a_strip_s_words_are_whole() {
    let tablet = (Form::Tablet, (1_600, 2_560), 2.0);
    for letters in LETTERS {
        for place in [LYING, tablet] {
            let window = over(place, letters, PageId::Decks);
            let strip = 56.0 * place.2;
            let search = said(&window, "Search").into_iter().find(|r| r.exact[2] <= strip + 1.0);
            let search = search.unwrap_or_else(|| panic!("no Search in the strip at x{letters}, {:?}", place.1));
            assert!(whole(&window, &search, Role::Label, 16.0), "x{letters}, {:?}: {:?}", place.1, search.exact);
        }
    }
}

/// Two columns of the help with letters twice their size would be as narrow as four: there is one.
#[test]
fn the_help_s_columns_are_counted_by_its_letters() {
    let tablet = (Form::Tablet, (2_560, 1_600), 2.0);
    for (letters, columns) in [(1.0, 3), (2.0, 1)] {
        let mut window = helped(tablet, letters);
        let mut lefts = std::collections::BTreeSet::new();
        for down in (0..4_000).step_by(200) {
            window.hands.app.scrolls.insert("scroll:dialog:help".to_string(), down as f32);
            window.hands.lay_out();
            for words in desk_touch::ALL.iter().map(|b| b.description).chain(["Undo"]) {
                lefts.extend(said(&window, words).iter().map(|r| r.exact[0] as i32));
            }
        }
        assert_eq!(lefts.len(), columns, "x{letters}: {lefts:?}");
    }
}

/// The help opened as the menu opens it.
fn helped(place: (Form, (i32, i32), f32), letters: f32) -> Window {
    let mut window = over(place, letters, PageId::Decks);
    let hands = &mut window.hands;
    let drawn = Drawn { placed: &hands.page, size: hands.size, density: hands.kit.density };
    hands.shell.run(&mut hands.app, &drawn, DeskAction::Help);
    window.settled();
    window
}

#[test]
fn the_help_says_every_gesture_and_what_it_does_whole() {
    let mut said: Vec<(&str, &str)> = desk_touch::ALL.iter().map(|b| (b.description, b.gesture.label())).collect();
    said.extend(desk_touch::WINDOW.iter().map(|b| (b.description, b.gesture.label())));
    said.extend(duel_input::TOUCH.iter().map(|b| (b.description, b.gesture)));
    said.extend(present_input::TOUCH.iter().map(|b| (b.description, b.gesture)));
    said.extend(shootout_input::TOUCH.iter().map(|b| (b.description, b.gesture)));
    said.extend(mapper_input::TOUCH.iter().map(|b| (b.description, b.gesture)));
    for letters in [1.0, 2.0] {
        for place in [UPRIGHT, LYING, (Form::Tablet, (1_600, 2_560), 2.0), (Form::Tablet, (2_560, 1_600), 2.0)] {
            let mut window = helped(place, letters);
            let mut left: Vec<(&str, Role, f32)> = Vec::new();
            for (does, gesture) in &said {
                left.push((does, Role::Text, 20.0));
                left.push((gesture, Role::Label, 16.0));
            }
            for heading in ["Present: making and showing slides", "Gameplay Mapper: the board library"] {
                left.push((heading, Role::Label, 16.0));
            }
            // On a phone upright the pool's drag is said another way.
            left.retain(|(words, ..)| !words.starts_with("Drag it across onto the deck"));
            let (_, most) = window.hands.page.scroll("scroll:dialog:help").expect("its scroll");
            // Each of them where it stands in the whole help: a phone lying down shows less at once than the longest is tall.
            let mut stand: Vec<Reading> = Vec::new();
            for down in (0..=most + 300).step_by(300).map(|down| down.min(most) as f32) {
                window.hands.app.scrolls.insert("scroll:dialog:help".to_string(), down);
                window.hands.lay_out();
                for mut read in window.hands.page.readings() {
                    if read.property != Property::Text || read.exact[3] <= read.exact[1] {
                        continue;
                    }
                    (read.exact[1], read.exact[3]) = (read.exact[1] + down, read.exact[3] + down);
                    let same = |r: &&mut Reading| {
                        let (r, read) = (r.exact, read.exact);
                        (r[0] - read[0]).abs() < 1.0 && r[1] <= read[3] && read[1] <= r[3]
                    };
                    match stand.iter_mut().filter(|r| r.value == read.value).find(same) {
                        Some(r) => {
                            (r.exact[1], r.exact[3]) = (r.exact[1].min(read.exact[1]), r.exact[3].max(read.exact[3]));
                        }
                        None => stand.push(read),
                    }
                }
            }
            // Whole: as many lines, as wide as they are, as the words ask for.
            let kit = drawn(&window);
            left.retain(|(words, role, line)| {
                !stand.iter().filter(|r| r.value == *words).any(|r| {
                    let lines = ((r.exact[3] - r.exact[1]) / (line * kit.sp(*role))).round();
                    (r.exact[2] - r.exact[0] + 1.0) * lines >= kit.width_of(words, *role) as f32
                })
            });
            assert!(left.is_empty(), "x{letters}, {:?}: {} cut, {:?}", place.1, left.len(), &left[..left.len().min(6)]);
        }
    }
}

#[test]
fn a_card_chosen_for_the_field_is_named_whole() {
    for letters in LETTERS {
        let mut window = over(UPRIGHT, letters, PageId::Format);
        let ids = window.ids();
        window.hands.app.with(|webs: &mut Webs, app| webs.side(app, &ids[0], Some(&ids[1])));
        window.settled();
        window.hands.app.with(|webs: &mut Webs, _| webs.editor.selected = Some("coverage".to_string()));
        let mut doc: PrepDoc = kotlinx::constant("{}");
        let side = window.deck(&ids[0]).entry.deck.side;
        for k in 0..16 {
            let game = r#"{"id":"","at":0,"deckId":null,"opponent":"","opponentName":"","turn":"","result":""}"#;
            doc.games.push(TestGame {
                id: format!("g{k}"),
                deck_id: Some(ids[0].clone()),
                opponent: ids[1].clone(),
                result: if k < 8 { "W" } else { "L" }.to_string(),
                opening: Some(vec![if k < 8 { side[0].0 } else { 900_000_002 }]),
                ..kotlinx::constant(game)
            });
        }
        window.prepare(doc);
        window.settled();
        for step in 0..100 {
            window.hands.app.scrolls.insert("scroll:siding:body".to_string(), step as f32 * 60.0);
            window.hands.lay_out();
            if window.hands.page.press_at("siding:choose").is_some_and(|at| at[3] - at[1] > 100.0) {
                break;
            }
        }
        window.tap("siding:choose");
        window.settled();
        let named: Vec<Reading> =
            window.hands.page.readings().into_iter().filter(|r| r.value.starts_with("Made-up")).collect();
        assert!(!named.is_empty(), "x{letters}: {:?}", window.said());
        for name in &named {
            assert!(whole(&window, name, Role::Text, 20.0), "x{letters}: {} {:?}", name.value, name.exact);
        }
    }
}

/// A note read "Tap reads a car\u{2026}" beside All gestures, and one says why something was not done as well.
#[test]
fn a_note_is_read_to_its_end() {
    let kept = "Your settings and your decks could not be kept: the disk is full. They will be tried again.";
    let small = (Form::Phone { tall: true }, (640, 1422), 2.0);
    let tablet = (Form::Tablet, (2_048, 1_280), 2.0);
    for letters in LETTERS.into_iter().chain([2.6]) {
        for place in [small, UPRIGHT, LYING, tablet] {
            for (words, action) in
                [(desk_words::TOUCH_INTRO, Some("All gestures")), (kept, None), ("Imported 60 cards", Some("Undo"))]
            {
                let mut window = over(place, letters, PageId::Builder);
                let note = Note::new(words);
                window.hands.app.notes.say(action.iter().fold(note, |note, action| note.with(action, |_| {})));
                window.settled();
                let read = said(&window, words).pop().expect("the note");
                let (wide, tall) = (read.exact[2] - read.exact[0], read.exact[3] - read.exact[1]);
                let asked = drawn(&window).words(words, false, false);
                let asked = measure(&asked, Constraints::up_to(wide.ceil() as i32, INFINITY)).bounds;
                assert!(tall + 1.0 >= asked.height as f32, "x{letters} {place:?}: {tall} of {}", asked.height);
                let Some(action) = action else { continue };
                let pressed = said(&window, action).into_iter().max_by(|a, b| a.exact[1].total_cmp(&b.exact[1]));
                let pressed = pressed.expect("its action");
                assert!(whole(&window, &pressed, Role::TextMedium, 20.0), "x{letters} {place:?}: {:?}", pressed.exact);
            }
        }
    }
}

/// B1059: on a phone lying down the pool's own lines took all of its height, at 360 dp with ordinary letters and past it with larger
/// ones, and it had no card to add. A row of cards stays, and a finger draws the lines over it.
#[test]
fn a_row_of_the_pool_s_cards_stays_on_a_phone_lying_down() {
    for (size, letters) in
        [((640, 308), 1.0), ((640, 360), 1.0), ((800, 360), 1.3), ((800, 360), 2.0), ((640, 308), 2.6)]
    {
        let mut window = over((Form::Phone { tall: false }, size, 1.0), letters, PageId::Builder);
        let row = |window: &Window| {
            let cards = window.hands.page.targets("card:pool:");
            cards.into_iter().map(|(_, r)| r[3] - r[1]).fold(0.0_f32, f32::max)
        };
        assert!(row(&window) >= 48.0, "{size:?}, x{letters}: {} dp of a card", row(&window));
        // A finger on the search, drawn up a little at a time.
        let at = window.at(SEARCH);
        for name in [ADVANCED, TO_SIDE] {
            let tall = |window: &Window| window.hands.page.press_at(name).map_or(0.0, |r| r[3] - r[1]);
            let whole = window.hands.page.whole(name).map(|r| r[3] - r[1]).expect("a word");
            for _ in 0..12 {
                if tall(&window) >= whole - 1.0 {
                    break;
                }
                window.hands.drag(at, (at.0, at.1 - 40.0), 5);
                window.hands.wait(700);
                window.settled();
            }
            assert!(tall(&window) >= whole - 1.0, "{size:?}, x{letters}: {} of {name}", tall(&window));
            assert!(row(&window) >= 48.0, "{size:?}, x{letters}: {} dp of a card by {name}", row(&window));
        }
        // Asked for, and typed in from wherever the lines stand, the search is in sight.
        let sought = |window: &Window| window.hands.page.press_at(SEARCH).map_or(0.0, |r| r[3] - r[1]);
        assert!(sought(&window) < 40.0, "{size:?}, x{letters}: the search never left");
        window.hands.app.builder.focus_search();
        window.settled();
        assert!(sought(&window) >= 40.0, "{size:?}, x{letters}: {} dp of it, asked for", sought(&window));
        for _ in 0..4 {
            window.hands.drag(at, (at.0, at.1 - 40.0), 5);
            window.hands.wait(700);
        }
        window.settled();
        assert!(sought(&window) < 40.0, "{size:?}, x{letters}: it stays where a finger puts it");
        window.typed("a");
        window.settled();
        assert!(sought(&window) >= 40.0, "{size:?}, x{letters}: {} dp of it, typed in", sought(&window));
        // And the filters come into sight as they open, over the same row.
        window.tap(FILTERS);
        window.settled();
        assert!(!said(&window, "Order").is_empty(), "{size:?}, x{letters}: {:?}", window.said());
        assert!(row(&window) >= 48.0, "{size:?}, x{letters}: {} dp of a card by the filters", row(&window));
    }
}
