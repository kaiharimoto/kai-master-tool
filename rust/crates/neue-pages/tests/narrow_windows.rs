//! Every control of a bar or a row that has many is whole in a small window, at the letters' own size and a third larger: as
//! wide as it is in a large one. What a fixed width decided did not know how large the letters are (B951 to B955).
#![cfg(target_os = "linux")]

use neue_pages_common as common;

use common::decks::{Scene, settle, shots_of};
use neue_kit::layout::Placed;
use neue_pages::builder::Form;

/// A studio's scene in a window `wide` dp wide.
fn sized(scene: &mut Scene, wide: i32, letters: f32) -> Placed {
    let window = &mut scene.framed;
    (window.size, window.density, window.app.font_scale) = ((wide, 720), 1.0, letters);
    window.app.builder.form = Form::Desk;
    drop(window.lay_out());
    settle(window);
    settle(window);
    window.lay_out()
}

/// What of `names` is narrower in some window than in a large one.
fn cut(page: &str, shot: &str, names: &[&str]) -> Vec<String> {
    let shot = shots_of(page).into_iter().find(|s| s.name == shot).expect("a shot");
    let mut scene = shot.scene();
    let across = |placed: &Placed, name: &str| placed.press_at(name).map_or(-1.0, |r| r[2] - r[0]);
    let mut out = Vec::new();
    // At the letters' own size: with larger ones a large window may cut them too.
    let large = sized(&mut scene, 1_920, 1.0);
    for letters in [1.0, 1.3] {
        // What stands about the words is not all as large as the letters, and a glyph is the size it is.
        let grown = |name: &str| if name == "shell:full" { 1.0 } else { 1.0 + (letters - 1.0) * 0.6 };
        let whole: Vec<f32> = names.iter().map(|name| across(&large, name) * grown(name)).collect();
        for wide in (1_000..=1_920).step_by(60) {
            let placed = sized(&mut scene, wide, letters);
            for (name, whole) in names.iter().zip(&whole) {
                let now = across(&placed, name);
                if *whole <= 0.0 || now + 1.0 < *whole {
                    out.push(format!("{wide} dp, letters {letters}: {name} is {now} of {whole}"));
                }
            }
        }
    }
    out
}

fn whole(page: &str, shot: &str, names: &[&str]) {
    let cut = cut(page, shot, names);
    assert!(cut.is_empty(), "{} cut:\n{}", cut.len(), cut.join("\n"));
}

#[test]
fn the_side_column_can_be_brought_back_from_the_deck_s_row() {
    whole("building", "panes-away", &["deck:show-cards", "deck:show-column"]);
}

#[test]
fn shootout_s_results_and_trust_and_full_screen_are_in_reach() {
    whole("shootout", "ai-steps", &["shootout:results", "shootout:trust", "shell:full"]);
}

#[test]
fn the_mapper_s_turns_and_its_ways_to_show_the_boards_are_in_reach() {
    let ways = ["mapper:show:0", "mapper:show:1", "mapper:show:2", "mapper:show:3"];
    whole("mapper", "library", &[ways.as_slice(), &["mapper:side:0", "mapper:side:1", "shell:full"]].concat());
}

#[test]
fn a_token_can_be_made_from_your_site_s_settings() {
    whole("settings", "site", &["settings:site:save", "settings:site:make"]);
}

#[test]
fn ai_can_be_stopped_with_something_written_to_it() {
    whole("ai", "queue", &["ai:queue", "ai:stop"]);
}
