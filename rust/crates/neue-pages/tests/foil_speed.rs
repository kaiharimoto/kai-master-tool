//! What the foil costs a frame, measured and never held to a number a machine might miss:
//! `cargo test --release -p neue-pages --test foil_speed -- --ignored --nocapture`.

mod common;

use std::time::Instant;

use common::hands::Hands;
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use skia_safe::{AlphaType, ColorType, ImageInfo, surfaces};

const FRAMES: u32 = 60;

/// Milliseconds a frame of `hands` takes, `each` done before it.
fn frame(hands: &mut Hands, mut each: impl FnMut(&mut Hands, u32)) -> f64 {
    let info = ImageInfo::new(hands.size, ColorType::N32, AlphaType::Premul, None);
    let mut surface = surfaces::raster(&info, None, None).expect("a surface");
    hands.page.paint(surface.canvas());
    hands.app.faces.lights().settle();
    let begun = Instant::now();
    for n in 0..FRAMES {
        each(hands, n);
        hands.page.paint(surface.canvas());
        hands.app.faces.lights().settle();
    }
    begun.elapsed().as_secs_f64() * 1_000.0 / f64::from(FRAMES)
}

#[test]
#[ignore = "a measurement"]
fn a_full_deck_under_a_moving_pointer() {
    for (size, density) in [((1920, 1080), 1.0), ((2560, 1440), 1.5), ((3840, 2160), 2.0)] {
        let scene = common::folder().join("../foil/scene");
        let mut hands = Hands::on(common::scene_in(&scene), Form::Desk, size, density);
        hands.app.update_settings(|s| s.foil = "off".to_string());
        hands.lay_out();
        let bare = frame(&mut hands, |_, _| {});
        hands.app.update_settings(|s| s.foil = "holo".to_string());
        hands.lay_out();
        let still = frame(&mut hands, |_, _| {});
        let card = hands.rect("card:main:14");
        let across = |n: u32| card[0] + 6.0 + (card[2] - card[0] - 12.0) * n as f32 / FRAMES as f32;
        let mut laid = 0;
        let moving = frame(&mut hands, |hands, n| {
            hands.clock += 16;
            let at = (across(n), card[1] + 30.0);
            let outcome = hands.dispatch(Input::Moved(at.0, at.1));
            hands.dispatch(Input::Tick);
            laid += u32::from(outcome.redraw);
        });
        assert!(laid < 6, "laid out {laid} times: as the card is read beside the deck, and no more");
        let all = frame(&mut hands, |hands, n| hands.app.faces.lights().tip(Some((n as f32 / 60.0, 0.0))));
        println!(
            "{size:?}: no foil {bare:.1} ms, at rest {still:.1}, under a moving pointer {moving:.1} ({:.0} a second, laid out {laid} times), \
             every card tilting {all:.1}",
            1_000.0 / moving
        );
    }
}
