//! The life points, the phases and End turn beside the duel's table, at Android's largest letters (B1241).
use neue_pages_common as common;

use common::decks::{Scene, settle, shots_of};
use neue_kit::kit::Role;
use neue_kit::layout::Property;
use neue_pages::builder::Form;

const WORDS: [&str; 12] =
    ["8000", "6500", "Turn 1", "Main 1…", "Next", "End turn", "Draw", "Standby", "Main 1", "Battle", "Main 2", "End"];

fn scene_in(shot: &str, form: Form, size: (i32, i32), letters: f32) -> Scene {
    let shot = shots_of("duel").into_iter().find(|s| s.name == shot).expect(shot);
    let mut scene = shot.scene();
    neue_pages::places::as_the_studio(false);
    let window = &mut scene.framed;
    (window.size, window.density, window.app.font_scale) = (size, 1.0, letters);
    window.app.builder.form = form;
    window.app.scrolls.clear();
    window.app.update_settings(|s| s.text_scale = Some(1.0));
    settle(window);
    settle(window);
    scene
}

fn over(a: [f32; 4], b: [f32; 4]) -> bool {
    a[1] + 1.0 < b[3] && b[1] + 1.0 < a[3] && a[0] + 1.0 < b[2] && b[0] + 1.0 < a[2]
}

/// The column cannot grow: its words are as large as it has room for, whole, and End turn is a finger's to press on every form.
#[test]
fn the_life_points_the_phases_and_end_turn_are_whole_at_any_letters() {
    let (upright, lying) = (Form::Phone { tall: true }, Form::Phone { tall: false });
    for (form, size) in [
        (upright, (360, 740)),
        (lying, (740, 360)),
        (Form::Tablet, (600, 960)),
        (Form::Tablet, (800, 1280)),
        (Form::Tablet, (960, 600)),
        (Form::Tablet, (1280, 800)),
    ] {
        let mut own = Vec::new();
        for letters in [1.0, 1.3, 1.5, 2.0] {
            let scene = scene_in("field", form, size, letters);
            let page = scene.framed.lay_out();
            let at = format!("{form:?} {size:?} x{letters}");
            let column = page.press_at("duel:score:0").expect("the life points")[0];
            let said: Vec<_> = page
                .readings()
                .into_iter()
                .filter(|r| {
                    r.property == Property::Text && (r.exact[0] - column).abs() < 1.0 && r.exact[3] > r.exact[1]
                })
                .filter(|r| WORDS.contains(&r.value.as_str()))
                .collect();
            let end =
                said.iter().find(|r| r.value == "End turn").unwrap_or_else(|| panic!("{at}: nothing ends the turn"));
            assert!(page.press_at("duel:phase:end").is_some_and(|b| b[2] - b[0] >= 48.0), "{at}: {:?}", end.exact);
            for r in &said {
                let kit = scene.framed.kit();
                let (role, line) = match r.value.as_str() {
                    "8000" | "6500" => (Role::Title, 28.0),
                    "Turn 1" | "Next" => (Role::Label, 16.0),
                    _ => (Role::Text, 20.0),
                };
                let (wide, tall) = (r.exact[2] - r.exact[0], r.exact[3] - r.exact[1]);
                // A pixel's rounding of the line's height is a hundredth of a word's width; no box of a phone lying down holds a line.
                let asks = kit.with_text(tall / line).width_of(&r.value, role) as f32;
                assert!(wide + 1.0 >= asks * 0.97, "{at}: {} is cut, {:?} of {asks}", r.value, r.exact);
                assert!(r.exact[2] <= size.0 as f32, "{at}: {} leaves the window, {:?}", r.value, r.exact);
                let crossed = said.iter().find(|x| x.value != r.value && over(x.exact, r.exact));
                assert!(crossed.is_none(), "{at}: {} lies over {:?}", r.value, crossed.map(|x| &x.value));
            }
            let mut words: Vec<String> = said.into_iter().map(|r| r.value).collect();
            words.sort();
            if letters <= 1.0 {
                own = words;
            } else {
                assert_eq!(words, own, "{at}: what is said at the letters' own size is said");
            }
        }
    }
}
