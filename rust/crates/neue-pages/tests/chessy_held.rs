//! That Chessy's room and her takeover, drawn for long, leave nothing behind. A file of its own with one test in it: what is
//! measured is the whole process, and tests of one file run beside one another in it.
#![cfg(target_os = "linux")]

use neue_pages_common as common;

use common::window::Window;
use neue_pages::builder::Form;
use neue_pages::chessy::petting::Petting;
use neue_pages::chessy::pictures::Pictures;
use neue_pages::chessy::stage;
use neue_pages::desk::{Button, Input};
use neue_pages::shell::{Drawn, PageId};
use skia_safe::{Surface, surfaces};

const SIZE: (i32, i32) = (800, 520);

/// What this process holds of the machine's memory, in kilobytes.
fn held() -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").expect("this process");
    let line = status.lines().find(|l| l.starts_with("VmRSS:")).expect("what it holds");
    line.split_whitespace().nth(1).and_then(|n| n.parse().ok()).expect("a number")
}

/// A frame of the window as it is `ms` on, with somebody there.
fn frame(window: &mut Window, surface: &mut Surface, ms: i64) {
    window.hands.clock += ms;
    window.hands.app.ambient.input(window.hands.clock);
    window.hands.dispatch(Input::Tick);
    window.hands.page.paint(surface.canvas());
}

/// Frames of her room: the mouse wound now and then for her to go after, and a hand passing over her.
fn room(window: &mut Window, surface: &mut Surface, n: i32) {
    for i in 0..n {
        let petting = window.hands.app.held::<Petting>().expect("her room");
        let [x, y, side] = petting.her().expect("she is out");
        let [left, top, wide, high] = petting.slot(2).expect("the mouse");
        if i % 120 == 0 {
            window.click_at((left + wide / 2.0, top + high / 2.0), Button::Primary);
        }
        window.point((x + side * (0.3 + (i % 50) as f32 / 125.0), y + side * 0.33));
        frame(window, surface, 17);
    }
}

/// The takeover from its start to its end, five frames a second.
fn film(window: &mut Window, surface: &mut Surface) {
    let clock = window.hands.clock;
    stage::take_over(&mut window.hands.app, clock);
    for _ in 0..225 {
        frame(window, surface, 200);
    }
    window.key("escape");
}

#[test]
fn her_room_and_her_takeover_drawn_for_long_leave_nothing_behind() {
    let mut window = Window::over(Form::Desk, SIZE, 1.0, PageId::Builder);
    let mut surface = surfaces::raster_n32_premul(SIZE).expect("a surface");
    window.hands.app.with(|pictures: &mut Pictures, _| {
        while pictures.here().is_none() {
            pictures.follow();
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    });
    film(&mut window, &mut surface);
    let before = held();
    film(&mut window, &mut surface);
    let after = held();
    println!("the takeover again: {before} KB, then {after} KB");
    assert!(after < before + 16_384, "the takeover: {before} KB, then {after} KB");

    let hands = &mut window.hands;
    let drawn = Drawn { placed: &hands.page, size: hands.size, density: hands.kit.density };
    hands.app.update_settings(|s| s.ai.persona = "chessy".into());
    stage::open_petting(&mut hands.app, &drawn, hands.clock);
    window.settled();
    // Three thousand frames were drawn once by hand and held to this too.
    room(&mut window, &mut surface, 200);
    let before = held();
    room(&mut window, &mut surface, 500);
    let after = held();
    println!("her room: {before} KB, then {after} KB");
    assert!(after < before + 16_384, "her room: {before} KB, then {after} KB");
}
