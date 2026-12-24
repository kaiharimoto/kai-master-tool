//! The largest letters the system has, on the smallest phone and a tablet held upright: no word that names a place or an
//! action is cut where it stands in a place that cannot grow (B529, B530, B532, B533).

mod common;

use common::window::Window;
use neue_kit::kit::Role;
use neue_kit::layout::{Property, Reading};
use neue_pages::builder::Form;
use neue_pages::shell::PageId;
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
