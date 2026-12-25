//! What Chessy's room costs a frame with no graphics card, measured and never held to a number a machine might miss:
//! `cargo test --release -p neue-pages --test chessy_speed -- --ignored --nocapture`.

use neue_pages_common as common;

use std::time::{Duration, Instant};

use common::window::Window;
use neue_pages::builder::Form;
use neue_pages::chessy::petting::Petting;
use neue_pages::chessy::pictures::Pictures;
use neue_pages::chessy::stage;
use neue_pages::desk::{Button, Input};
use neue_pages::shell::{Drawn, PageId};
use skia_safe::surfaces;

const FRAMES: usize = 90;

/// Her room out over a window, her pictures here and somebody at the desk.
fn room(size: (i32, i32), density: f32) -> Window {
    let mut window = Window::over(Form::Desk, size, density, PageId::Builder);
    let hands = &mut window.hands;
    hands.app.update_settings(|s| {
        s.ai.persona = "chessy".into();
        s.ai.chessy_gifts.0 = ["photo", "heart"].map(|id| (id.to_string(), 1)).to_vec();
    });
    let drawn = Drawn { placed: &hands.page, size: hands.size, density: hands.kit.density };
    stage::open_petting(&mut hands.app, &drawn, hands.clock);
    hands.app.with(|pictures: &mut Pictures, _| {
        while pictures.here().is_none() {
            pictures.follow();
            std::thread::sleep(Duration::from_millis(2));
        }
    });
    hands.app.ambient.input(hands.clock);
    window.settled();
    window.hands.wait(1_500);
    window
}

/// The frames of it, a sixtieth of a second apart: the middle one and the one a tenth from the slowest, in milliseconds.
fn frames(window: &mut Window) -> (f64, f64) {
    let hands = &mut window.hands;
    let mut surface = surfaces::raster_n32_premul(hands.size).expect("a surface");
    let mut took = Vec::with_capacity(FRAMES);
    for _ in 0..FRAMES {
        hands.clock += 17;
        hands.app.ambient.input(hands.clock);
        hands.dispatch(Input::Tick);
        let begun = Instant::now();
        hands.app.faces.lights().paints(surface.canvas());
        hands.page.paint(surface.canvas());
        stage::painted(&hands.app, hands.clock);
        took.push(begun.elapsed().as_secs_f64() * 1_000.0);
    }
    took.sort_by(f64::total_cmp);
    (took[FRAMES / 2], took[FRAMES * 9 / 10])
}

#[test]
#[ignore = "a measurement"]
fn her_room_and_her_drawer() {
    for (size, density) in [((1920, 1080), 1.0), ((3840, 2160), 2.0)] {
        let mut window = room(size, density);
        let bare = frames(&mut window);
        let chest = |window: &Window| window.hands.app.held::<Petting>().and_then(Petting::chest).expect("a chest");
        let at = chest(&window);
        window.click_at(at, Button::Primary);
        window.click("chessy:gift:photo");
        let drawer = frames(&mut window);
        window.click("chessy:drawer:take");
        let given = frames(&mut window);
        println!("{size:?}: bare {bare:.1?} ms, the drawer over it {drawer:.1?}, a gift out {given:.1?}");
    }
}
