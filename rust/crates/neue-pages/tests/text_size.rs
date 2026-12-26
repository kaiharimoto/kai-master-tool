//! The builder's words are set at the size chosen for them, and its lines are a finger's where there is one (B315).

use neue_pages_common as common;

use common::window::Window;
use neue_pages::builder::Form;
use neue_pages::shell::PageId;

/// The builder, words set `scale` times their size.
fn builder(form: Form, size: (i32, i32), density: f32, scale: f32) -> Window {
    let mut window = Window::over(form, size, density, PageId::Builder);
    window.hands.app.font_scale = scale;
    window.settled();
    window
}

/// How tall the line that says `words` is drawn.
fn tall(window: &Window, words: &str) -> f32 {
    let said = window.hands.page.readings();
    let line = said.iter().find(|r| r.value == words).unwrap_or_else(|| panic!("no {words:?} on the page"));
    line.exact[3] - line.exact[1]
}

#[test]
fn the_pool_the_deck_s_row_and_the_side_column_grow_with_text_size() {
    let desk = |scale| builder(Form::Desk, (1920, 1080), 1.0, scale);
    let (plain, large) = (desk(1.0), desk(1.3));
    for words in ["All cards", "Groups", "Nothing here."] {
        let (was, now) = (tall(&plain, words), tall(&large, words));
        // Lines are whole steps of a grid, so a line does not grow by exactly the size chosen.
        assert!((1.15..1.45).contains(&(now / was)), "{words}: {was} and {now}");
    }
}

#[test]
fn a_finger_s_lines_are_a_finger_tall_and_nothing_stands_over_the_cards() {
    let forms = [
        (Form::Tablet, (2560, 1600), 2.0),
        (Form::Phone { tall: true }, (1080, 2400), 2.625),
        (Form::Phone { tall: false }, (2400, 1080), 2.625),
    ];
    for (form, size, density) in forms {
        for scale in [1.0, 1.3] {
            let window = builder(form, size, density, scale);
            let cards = window.hands.page.targets("card:");
            let (_, field) = window.hands.page.targets("field:search")[0].clone();
            assert!((field[3] - field[1]) / density >= 48.0, "{form:?} {scale}: the search is {field:?}");
            assert!(cards.iter().any(|(name, r)| name.starts_with("card:pool:") && r[3] > r[1]), "{form:?} {scale}");
            for line in
                window.hands.page.readings().iter().filter(|r| ["All cards", "Groups"].contains(&r.value.as_str()))
            {
                let b = line.exact;
                let over = |r: &[f32; 4]| b[0] < r[2] && b[2] > r[0] && b[1] < r[3] && b[3] > r[1];
                let under: Vec<_> = cards.iter().filter(|(_, r)| over(r)).collect();
                assert!(under.is_empty(), "{form:?} {scale}: {} over {under:?}", line.value);
            }
        }
    }
}
