//! The largest letters the system has, on the smallest phone and a tablet held upright: no word that names a place or an
//! action is cut where it stands in a place that cannot grow (B530).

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
