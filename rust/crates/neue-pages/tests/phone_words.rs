//! What is told or pressed on a phone is said whole and stands inside the page, with letters of their own size and twice it: figures
//! beside one another, a table's columns and the rows of a dialog go on to another line where they have no room (LATER 48, 52).
#![cfg(target_os = "linux")]

use neue_pages_common as common;

use common::decks::{Scene, settle, shots_of};
use neue_pages::builder::Form;

fn upright(page: &str, name: &str, wide: i32, letters: f32) -> Scene {
    let shots = shots_of(page);
    let mut scene = shots.iter().find(|shot| shot.name == name).expect("the shot").scene();
    let w = &mut scene.framed;
    (w.size, w.density, w.app.font_scale) = ((wide, 740), 1.0, letters);
    w.app.builder.form = Form::Phone { tall: true };
    settle(w);
    settle(w);
    scene
}

/// The presses of `names` stand between the page's sides, wide enough for a finger.
fn stand_inside(page: &str, name: &str, names: &[&str]) {
    for wide in [320, 360, 412] {
        for letters in [1.0, 2.0] {
            let scene = upright(page, name, wide, letters);
            let placed = scene.framed.lay_out();
            for one in names {
                let r = placed.whole(one).unwrap_or_else(|| panic!("no {one}"));
                let inside = r[0] >= 0.0 && r[2] <= wide as f32 + 0.5 && r[2] - r[0] >= 20.0;
                assert!(inside, "{name}, {wide} dp, letters x{letters}: {one} is at {r:?}");
            }
        }
    }
}

/// B1541: a connection's *Only* and *Up* had no width at the end of its row.
#[test]
fn a_campaign_s_order_is_a_finger_s_on_a_phone() {
    let names = ["ai:campaign:only:0:0", "ai:campaign:only:0:1", "ai:campaign:up:0:1", "ai:campaign:up:1:1"];
    stand_inside("ai", "campaign-two-phone", &names);
}
