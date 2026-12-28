//! "What can you do?": a scene plays a step at a time and then sleeps, each scene leads to the next and the last to the box,
//! and nothing of it asks a model anything.

use neue_pages_common as common;

use common::ai::{DESK, Made, open};
use common::window::Window;
use neue_core::ai::ai_demo::SCENES;
use neue_pages::ai::course::Studies;
use neue_pages::ai::{demo, hands};
use neue_pages::builder::Form;
use neue_pages::desk::{Input, Wheel, WheelSystem};

/// The demo opened from an empty conversation.
fn shown() -> (Window, Made) {
    let (mut w, made) = open(DESK);
    // The courses are read on a thread as the panel opens, and drawn as they come: not in the middle of a scene.
    while w.hands.app.held::<Studies>().is_some_and(Studies::being_read) {
        std::thread::sleep(std::time::Duration::from_millis(2));
        w.settled();
    }
    w.click("ai:demo");
    w.hands.lay_out();
    (w, made)
}

/// The window's tick `ms` after the last, and it laid out again. Whether more of the scene shows.
fn after(w: &mut Window, ms: i64) -> bool {
    w.hands.clock += ms;
    let more = w.hands.dispatch(Input::Tick).redraw;
    w.hands.lay_out();
    more
}

#[test]
fn a_scene_is_told_in_the_order_it_would_happen_and_then_it_sleeps() {
    let (mut w, made) = shown();
    let scene = &SCENES[0];
    assert!(w.says("1 of 7") && w.says(scene.title) && w.says(scene.caption) && w.says(scene.person));
    assert!(!w.has("ai:box") && !w.has("ai:send"), "the demo has no box");
    assert_eq!(hands::wakes(&w.hands.app), Some(i64::MIN), "it begins at once");
    let lines = |w: &Window| scene.activity.iter().filter(|line| w.says(line)).count();
    after(&mut w, 0);
    let begun = w.hands.clock;
    assert_eq!((lines(&w), hands::wakes(&w.hands.app)), (0, Some(begun + 920)));
    assert!(!after(&mut w, 919));
    assert_eq!(lines(&w), 0);
    for at in 1..=scene.activity.len() {
        assert!(after(&mut w, if at == 1 { 1 } else { 420 }));
        assert_eq!(lines(&w), at);
    }
    let done = 500 + 420 * i64::try_from(scene.activity.len()).expect("few");
    assert_eq!(w.hands.clock, begun + done);
    assert_eq!(hands::wakes(&w.hands.app), Some(begun + done + 300));
    assert!(!after(&mut w, 300), "it has not begun to write");
    assert_eq!(hands::wakes(&w.hands.app), Some(w.hands.clock + 16));
    assert!(after(&mut w, 100));
    let first: String = scene.reply.chars().take(26).collect();
    assert!(w.says(&first), "26 letters in a tenth of a second: {:?}", w.said());
    assert_eq!(hands::wakes(&w.hands.app), Some(w.hands.clock + 16));
    w.is_set(&[("t", "Next")]);
    assert!(after(&mut w, 60_000));
    assert_eq!(hands::wakes(&w.hands.app), None, "written out, it asks for nothing");
    assert!(!after(&mut w, 60_000));
    w.is_set(&[("tm", "Next")]);
    assert!(made.0.borrow().begun.is_empty(), "no model is asked");
}

#[test]
fn each_scene_leads_to_the_next_and_the_last_to_the_box() {
    let (mut w, _) = shown();
    assert!(!w.has("ai:demo:back"));
    after(&mut w, 0);
    after(&mut w, 60_000);
    for (at, scene) in SCENES.iter().enumerate().skip(1) {
        w.click("ai:demo:next");
        assert!(w.says(&format!("{} of 7", at + 1)) && w.says(scene.title), "{at}: {:?}", w.said());
        assert!(!w.says(scene.activity[0]), "it begins again");
    }
    assert!(!w.has("ai:demo:next"));
    w.click("ai:demo:back");
    assert!(w.says("6 of 7"));
    w.click("ai:demo:next");
    w.click("ai:demo:start");
    assert!(w.has("ai:box") && !w.has("ai:demo:start"));
    w.typed("Hello");
    assert!(w.says("Hello"), "the box has the keys");
}

#[test]
fn it_is_left_for_the_conversation_and_come_back_to_from_its_beginning() {
    let (mut w, _) = shown();
    w.click("ai:demo:next");
    after(&mut w, 0);
    hands::set_open(&mut w.hands.app, false);
    assert_eq!(hands::wakes(&w.hands.app), None, "nothing plays behind a panel put away");
    after(&mut w, 60_000);
    assert!(!after(&mut w, 60_000), "but that its face has fallen asleep");
    hands::set_open(&mut w.hands.app, true);
    w.hands.lay_out();
    assert!(w.says("1 of 7"));
    w.typed("lost");
    assert!(!w.says("lost") && hands::field(&w.hands.app).is_none(), "there is no box for the keys");
    w.click("ai:demo:skip");
    assert!(w.has("ai:box") && w.has("ai:demo"));
}

#[test]
fn a_long_scene_is_followed_down_as_it_is_written() {
    let (mut w, _) = open((Form::Desk, (1280, 720), 1.0));
    demo::show(&mut w.hands.app, None);
    w.hands.lay_out();
    let title = SCENES[0].title;
    after(&mut w, 0);
    for _ in 0..900 {
        after(&mut w, 16);
    }
    let place = |w: &Window| w.hands.page.scroll("scroll:ai:demo").expect("a box that scrolls");
    let (by, most) = place(&w);
    assert!(most > 100 && by > most - 100 && by <= most, "near its end: {by} of {most}");
    assert!(!w.says(title), "the top has gone up");
    let r = w.hands.page.targets("scroll:ai:demo").first().expect("the box").1;
    w.point((f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3])));
    w.hands.dispatch(Input::Wheel(Wheel { notches: -40.0, shift: false, system: WheelSystem::Linux, lines: 3.0 }));
    w.hands.lay_out();
    assert_eq!(place(&w).0, 0, "written out, it is the hand's");
    after(&mut w, 100);
    assert_eq!(place(&w).0, 0);
}

#[test]
fn a_picture_of_a_scene_is_written_out_whole() {
    let (mut w, _) = open((Form::Desk, (1920, 3000), 1.0));
    demo::show(&mut w.hands.app, Some(5));
    w.hands.lay_out();
    assert!(w.says("6 of 7") && w.says(SCENES[5].activity[2]) && w.mentions("Tap one, or say it in your own words."));
    assert_eq!(hands::wakes(&w.hands.app), None);
}

/// "What can you do?" chosen in the palette opens the panel on it, whether the panel stood there or not.
#[test]
fn the_palette_plays_it_too() {
    for stood in [true, false] {
        let (mut w, made) = open(DESK);
        hands::set_open(&mut w.hands.app, stood);
        w.settled();
        assert_eq!(w.has("ai:box"), stood);
        w.hands.dispatch(Input::Key("k", true, false, false));
        w.typed("what can you do");
        w.key("enter");
        w.hands.lay_out();
        assert!(hands::open(&w.hands.app) && w.says(SCENES[0].title) && !w.has("ai:box"), "{:?}", w.said());
        assert!(made.0.borrow().begun.is_empty());
    }
}
