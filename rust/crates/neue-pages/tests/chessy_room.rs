//! Chessy's petting mode in the window: a mouse, a finger, the wheel, Esc and Back on her room, her toys and her gifts; that
//! one press is one thing's and nothing under her hears it; that her clocks ask for what they need and hold still with nobody
//! there; and that nothing of it is left when she has gone back.
#![cfg(target_os = "linux")]

use neue_pages_common as common;

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use common::window::Window;
use neue_core::ai::avatar::expression::Expression;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_pages::ai::face::worn;
use neue_pages::builder::Form;
use neue_pages::chessy::petting::Petting;
use neue_pages::chessy::pictures::Pictures;
use neue_pages::chessy::sounds::{Fill, Speaker, Speakers, Stream};
use neue_pages::chessy::stage;
use neue_pages::desk::{Button, Input, Wheel, WheelSystem};
use neue_pages::fingers::FingerPhase;
use neue_pages::shell::{Drawn, PageId};
use neue_specimen::picture::{Picture, distance};
use skia_safe::{AlphaType, Color, ColorType, ImageInfo, surfaces};

const SOUND: &str = "chessy:sound";
const BYE: &str = "chessy:bye";
const CLOSE: &str = "chessy:drawer:close";
const TAKE: &str = "chessy:drawer:take";

/// Her room out over `window`, her pictures here and somebody at the desk.
fn out(mut window: Window) -> Window {
    let hands = &mut window.hands;
    hands.app.update_settings(|s| s.ai.persona = "chessy".into());
    let drawn = Drawn { placed: &hands.page, size: hands.size, density: hands.kit.density };
    stage::open_petting(&mut hands.app, &drawn, hands.clock);
    hands.app.with(|pictures: &mut Pictures, _| {
        while pictures.here().is_none() {
            pictures.follow();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    });
    here(&mut window);
    window.settled();
    window
}

fn here(window: &mut Window) {
    window.hands.app.ambient.input(window.hands.clock);
}

fn desk() -> Window {
    out(Window::desk(PageId::Builder))
}

fn is_open(window: &Window) -> bool {
    window.hands.app.held::<Petting>().is_some_and(Petting::is_open)
}

fn her(window: &Window) -> [f32; 3] {
    window.hands.app.held::<Petting>().and_then(Petting::her).expect("she is out")
}

/// The top of her head, on the window.
fn head(window: &Window) -> (f32, f32) {
    let [x, y, side] = her(window);
    (x + side * 0.5, y + side * 0.33)
}

/// What she says now.
fn line(window: &Window) -> String {
    window.hands.app.held::<Petting>().and_then(|p| p.line().map(ToString::to_string)).expect("she is out")
}

fn fond(window: &Window) -> f32 {
    window.hands.app.held::<Petting>().and_then(Petting::fondness).expect("she is out")
}

/// The middle of what a word of the toy box stands in.
fn slot(window: &Window, at: usize) -> (f32, f32) {
    let [x, y, w, h] = window.hands.app.held::<Petting>().and_then(|p| p.slot(at)).expect("a slot");
    (x + w / 2.0, y + h / 2.0)
}

fn drag(window: &mut Window, from: (f32, f32), to: (f32, f32), steps: i32) {
    window.point(from);
    window.hands.dispatch(Input::Pressed(from.0, from.1, Button::Primary, false));
    for i in 1..=steps {
        window.hands.clock += 16;
        let t = i as f32 / steps as f32;
        window.point((from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t));
    }
    window.hands.clock += 16;
    window.hands.dispatch(Input::Released(to.0, to.1, Button::Primary));
}

/// How long until her whole pictures are let go of: one tick is asked for it, and nothing is drawn.
const WHOLE_MS: i64 = 61_000;

#[test]
fn she_comes_out_over_everything_and_nothing_under_her_hears_a_hand() {
    let mut window = Window::desk(PageId::Builder);
    let deck = window.hands.app.builder.deck.clone();
    window = out(window);
    assert!(is_open(&window) && !line(&window).is_empty());
    let at = (300.0, 400.0);
    for button in [Button::Primary, Button::Secondary] {
        window.click_at(at, button);
    }
    let wheel = Wheel { notches: 3.0, shift: false, system: WheelSystem::Windows, lines: 3.0 };
    let scrolled = window.hands.app.scrolls.clone();
    window.hands.dispatch(Input::Wheel(wheel));
    drag(&mut window, at, (900.0, 420.0), 12);
    assert_eq!(window.hands.app.builder.deck, deck);
    assert_eq!(window.hands.app.scrolls, scrolled);
    assert!(window.hands.app.menu.is_none() && window.hands.app.builder.carry.is_none());
    assert_eq!(window.hands.shell.page(), PageId::Builder);
}

#[test]
fn esc_back_and_bye_each_let_her_go_and_leave_nothing() {
    type Way = fn(&mut Window);
    let ways: [(&str, Way); 4] = [
        ("Esc", |window| window.key("escape")),
        ("asked for", |window| window.hands.app.run(DeskAction::Dismiss)),
        ("Back", |window| assert!(window.hands.shell.back(&mut window.hands.app))),
        ("Bye-bye", |window| window.click(BYE)),
    ];
    for (name, way) in ways {
        let mut window = desk();
        way(&mut window);
        window.settled();
        assert!(!is_open(&window), "{name}");
        assert!(!window.has(BYE), "{name}: nothing of her room is drawn");
        assert_ne!(worn(&window.hands.app), Expression::Idle, "{name}: she waves from where she lives");
        window.hands.wait(WHOLE_MS);
        assert_eq!(window.hands.shell.wakes(&window.hands.app, window.hands.clock), None, "{name}");
    }
}

#[test]
fn a_hand_on_her_is_answered_by_mouse_and_by_finger() {
    // A mouse passing over her head pets her, with no button down.
    let mut window = desk();
    let (x, y) = head(&window);
    let before = fond(&window);
    for i in 0..160 {
        window.hands.clock += 16;
        here(&mut window);
        let sway = if i / 8 % 2 == 0 { i % 8 } else { 8 - i % 8 };
        window.point((x - 80.0 + sway as f32 * 20.0, y));
        window.hands.dispatch(Input::Tick);
    }
    assert!(fond(&window) > before, "she warms to it");

    // A finger's stroke does the same, and a second finger is nobody's.
    let mut window = out(Window::phone(PageId::Builder));
    let (x, y) = head(&window);
    let before = fond(&window);
    window.hands.finger(0, FingerPhase::Down, (x, y));
    window.hands.finger(1, FingerPhase::Down, (x, y + 400.0));
    for i in 0..160 {
        window.hands.clock += 16;
        here(&mut window);
        let sway = if i / 8 % 2 == 0 { i % 8 } else { 8 - i % 8 };
        window.hands.finger(0, FingerPhase::Moved, (x - 160.0 + sway as f32 * 40.0, y));
        window.hands.dispatch(Input::Tick);
    }
    window.hands.finger(1, FingerPhase::Up, (x, y + 400.0));
    window.hands.finger(0, FingerPhase::Up, (x, y));
    assert!(fond(&window) > before, "she warms to it");
}

#[test]
fn a_tap_and_a_hold_are_two_things() {
    let mut window = desk();
    let at = head(&window);
    let hello = line(&window);
    window.click_at(at, Button::Primary);
    let tapped = line(&window);
    assert_ne!(tapped, hello, "a tap is answered as it comes up");
    window.hands.wait(3_000);
    let at = head(&window);
    window.hands.dispatch(Input::Pressed(at.0, at.1, Button::Primary, false));
    let before = line(&window);
    window.hands.wait(720);
    let hugged = line(&window);
    assert_ne!(hugged, before, "a press held still is a hug");
    window.hands.dispatch(Input::Released(at.0, at.1, Button::Primary));
    assert_eq!(line(&window), hugged, "and no tap when it comes up");
}

#[test]
fn a_toy_is_taken_from_its_slot_thrown_and_put_back_with_a_tap() {
    let mut window = desk();
    let yarn = slot(&window, 0);
    assert_eq!(window.hands.app.held::<Petting>().map(Petting::toys_out), Some([false; 4]));
    drag(&mut window, yarn, (500.0, 300.0), 10);
    assert_eq!(window.hands.app.held::<Petting>().map(Petting::toys_out), Some([true, false, false, false]));
    window.hands.wait(3_000);
    window.click_at(slot(&window, 0), Button::Primary);
    assert_eq!(window.hands.app.held::<Petting>().map(Petting::toys_out), Some([false; 4]), "a tap puts it back");
    window.click_at(slot(&window, 2), Button::Primary);
    assert_eq!(window.hands.app.held::<Petting>().map(Petting::toys_out), Some([false, false, true, false]));
    // The wand and the bag are out only while they are in the hand.
    for (at, out) in [(1, [false, true, true, false]), (3, [false, false, true, true])] {
        let from = slot(&window, at);
        window.point(from);
        window.hands.dispatch(Input::Pressed(from.0, from.1, Button::Primary, false));
        window.point((from.0 + 60.0, from.1 - 300.0));
        assert_eq!(window.hands.app.held::<Petting>().map(Petting::toys_out), Some(out));
        window.hands.dispatch(Input::Released(from.0 + 60.0, from.1 - 300.0, Button::Primary));
        assert_eq!(window.hands.app.held::<Petting>().map(Petting::toys_out), Some([false, false, true, false]));
    }
}

#[test]
fn every_press_is_one_thing_s_and_none_is_left_held() {
    // Wherever it lands and however it goes, a press that came up leaves nothing in the hand, and a press on a word is not
    // also one on the room.
    let mut window = desk();
    let (w, h) = (1920.0, 1080.0);
    let mut n = 0u32;
    for i in 0..24 {
        for j in 0..12 {
            let from = (w * (i as f32 + 0.5) / 24.0, h * (j as f32 + 0.5) / 12.0);
            n = n.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            let to = (f32::from((n >> 8) as u16) % w, f32::from((n >> 4) as u16) % h);
            here(&mut window);
            drag(&mut window, from, if (i + j) % 3 == 0 { from } else { to }, 4);
            window.hands.wait(50);
            if !is_open(&window) {
                window = desk();
            } else if window.has(CLOSE) {
                window.click(CLOSE);
            }
            let petting = window.hands.app.held::<Petting>().expect("made");
            assert!(!petting.in_hand(), "from {from:?} to {to:?}");
        }
    }
}

#[test]
fn with_nobody_there_her_room_holds_still_and_goes_on_from_where_it_was() {
    let mut window = desk();
    window.click_at(slot(&window, 0), Button::Primary);
    window.hands.wait(1_000);
    let ticks = |window: &mut Window, ms: i64| {
        let until = window.hands.clock + ms;
        let mut n = 0;
        while let Some(at) = window.hands.shell.wakes(&window.hands.app, window.hands.clock).filter(|at| *at < until) {
            window.hands.clock = at.max(window.hands.clock + 1);
            window.hands.dispatch(Input::Tick);
            n += 1;
        }
        window.hands.clock = until;
        n
    };
    window.hands.app.ambient.rest();
    let settles = ticks(&mut window, 6_000);
    assert!(ticks(&mut window, WHOLE_MS) <= 1, "after {settles}, one to let her whole pictures go");
    let (still, said) = (her(&window), line(&window));
    assert_eq!(ticks(&mut window, 600_000), 0, "ten minutes with nobody there");
    assert_eq!((her(&window), line(&window)), (still, said.clone()));
    here(&mut window);
    window.settled();
    assert_eq!(line(&window), said, "the time held is none she was left alone");
    let now = her(&window);
    assert!((now[0] - still[0]).abs() < 60.0, "and no jump: {still:?} to {now:?}");
    // Awake, never more than a screen shows, however many clocks of hers run: her aura's thirty, the room's ten, her own.
    let mut window = desk();
    window.hands.wait(2_600);
    here(&mut window);
    let n = ticks(&mut window, 1_000);
    assert!((25..=59).contains(&n), "{n} in a second");
}

#[test]
fn a_minute_with_no_hand_and_nothing_is_asked_for() {
    let mut window = desk();
    // The last hand was near a minute ago.
    window.hands.app.ambient.input(window.hands.clock - 57_000);
    window.hands.wait(2_900);
    assert!(window.hands.shell.wakes(&window.hands.app, window.hands.clock).is_some(), "she moves until then");
    window.hands.wait(WHOLE_MS);
    assert_eq!(window.hands.shell.wakes(&window.hands.app, window.hands.clock), None);
}

/// A speaker that keeps what it was asked for.
#[derive(Default)]
struct Heard(Rc<RefCell<(usize, usize)>>);

struct Playing(Rc<RefCell<(usize, usize)>>);

impl Speaker for Heard {
    fn stream(&self, rate: u32, mut fill: Fill) -> Box<dyn Stream> {
        assert_eq!(rate, 32_000);
        fill(&mut [0; 64]);
        self.0.borrow_mut().0 += 1;
        Box::new(Playing(self.0.clone()))
    }
}

impl Stream for Playing {
    fn stop(&self) {
        self.0.borrow_mut().1 += 1;
    }

    fn heard(&self) -> Option<i64> {
        None
    }
}

#[test]
fn she_is_silent_while_the_window_is_not_in_front_or_sound_is_off() {
    let asked = Rc::new(RefCell::new((0, 0)));
    let mut window = Window::desk(PageId::Builder);
    let speaker = Heard(asked.clone());
    window.hands.app.with(|speakers: &mut Speakers, _| speakers.0 = Some(Rc::new(speaker)));
    let mut window = out(window);
    assert_eq!(*asked.borrow(), (1, 0), "one stream");
    window.hands.app.ambient.rest();
    window.hands.wait(20);
    assert_eq!(*asked.borrow(), (1, 1), "the window is left");
    here(&mut window);
    window.settled();
    assert_eq!(*asked.borrow(), (2, 1), "and come back to");
    window.click(SOUND);
    assert_eq!(*asked.borrow(), (2, 2));
    assert!(!window.hands.app.settings().ai.pet_sound);
    window.click(SOUND);
    window.click(BYE);
    assert_eq!(*asked.borrow(), (3, 3), "and nothing plays when she has gone");
    // Closed while she is out, the window takes her voice with it.
    let window = out(window);
    assert_eq!(*asked.borrow(), (4, 3));
    drop(window);
    assert_eq!(*asked.borrow(), (4, 4));
}

#[test]
fn turned_off_or_another_the_assistant_her_room_gives_the_window_back_and_waits() {
    type Set = fn(&mut Window, bool);
    let on: Set = |window, on| window.hands.app.update_settings(|s| s.ai.enabled = on);
    let hers: Set =
        |window, on| window.hands.app.update_settings(|s| s.ai.persona = if on { "chessy" } else { "ai" }.into());
    for set in [on, hers] {
        let asked = Rc::new(RefCell::new((0, 0)));
        let mut window = Window::desk(PageId::Builder);
        let speaker = Heard(asked.clone());
        window.hands.app.with(|speakers: &mut Speakers, _| speakers.0 = Some(Rc::new(speaker)));
        let mut window = out(window);
        // A hand is on her as it happens.
        let head = head(&window);
        window.point(head);
        window.hands.dispatch(Input::Pressed(head.0, head.1, Button::Primary, false));
        assert!(stage::covers(&window.hands.app));
        set(&mut window, false);
        window.settled();
        assert!(!stage::covers(&window.hands.app) && is_open(&window), "out of sight, and still open");
        assert_eq!(*asked.borrow(), (1, 1), "and silent");
        assert!(window.hands.page.pressed(head.0, head.1).is_none_or(|(p, _)| !p.name.starts_with("chessy:")));
        assert_eq!(stage::paw(&window.hands.app, head), None);
        assert!(!stage::back(&mut window.hands.app), "Esc is the page's");
        let asks = stage::wakes(&window.hands.app, window.hands.clock);
        let lets_go = asks.is_none_or(|at| at > window.hands.clock + 5_000);
        assert!(lets_go, "nothing of hers is asked for but to let her pictures go: {asks:?}");
        window.hands.app.run(DeskAction::Dismiss);
        window.settled();
        assert!(is_open(&window));
        set(&mut window, true);
        here(&mut window);
        window.settled();
        assert!(stage::covers(&window.hands.app), "back with the setting");
        assert_eq!(stage::paw(&window.hands.app, head), Some(false), "and the hand that was on her is not");
        assert_eq!(*asked.borrow(), (2, 1));
    }
}

#[test]
fn her_chest_opens_and_its_drawer_closes_before_she_goes() {
    let mut window = desk();
    let chest = window.hands.app.held::<Petting>().and_then(Petting::chest).expect("a chest");
    window.click_at(chest, Button::Primary);
    assert!(window.has(CLOSE), "the drawer is open");
    assert!(window.mentions("Not yet received"), "nothing is yours yet");
    assert!(!window.has(TAKE));
    window.key("escape");
    assert!(is_open(&window) && !window.has(CLOSE), "the drawer first");
    window.key("escape");
    assert!(!is_open(&window), "then her");
}

#[test]
fn a_gift_of_yours_is_looked_at_and_taken_out() {
    let mut window = Window::desk(PageId::Builder);
    let given = [("heart".to_string(), 2), ("photo".to_string(), 1)];
    window.hands.app.update_settings(|s| s.ai.chessy_gifts.0 = given.to_vec());
    let mut window = out(window);
    let chest = window.hands.app.held::<Petting>().and_then(Petting::chest).expect("a chest");
    window.click_at(chest, Button::Primary);
    window.click("chessy:gift:photo");
    assert!(window.mentions("Received once"));
    window.point(window.at("chessy:gift:heart"));
    window.hands.lay_out();
    assert!(window.mentions("Received \u{d7}2"), "what the pointer passes over is looked at");
    let gifts = |window: &Window| window.hands.app.held::<Petting>().map_or(0, Petting::gifts_out);
    assert_eq!(gifts(&window), 0);
    window.click(TAKE);
    assert!(!window.has(CLOSE), "the drawer shuts");
    assert_eq!(gifts(&window), 1);
}

#[test]
fn the_drawer_scrolls_under_the_wheel_and_a_finger() {
    let scrolled = |window: &Window| window.hands.app.scrolls.get("scroll:chessy:gifts").copied().unwrap_or(0.0);
    let mut window = out(Window::over(Form::Desk, (1100, 620), 1.0, PageId::Builder));
    let chest = window.hands.app.held::<Petting>().and_then(Petting::chest).expect("a chest");
    window.click_at(chest, Button::Primary);
    window.point(window.at("chessy:gift:heart"));
    let wheel = Wheel { notches: 3.0, shift: false, system: WheelSystem::Windows, lines: 3.0 };
    window.hands.dispatch(Input::Wheel(wheel));
    assert!(scrolled(&window) > 0.0);

    let mut window = out(Window::phone(PageId::Builder));
    let chest = window.hands.app.held::<Petting>().and_then(Petting::chest).expect("a chest");
    window.hands.tap(chest);
    assert!(window.has(CLOSE), "a tap opens it");
    let from = window.at("chessy:gift:heart");
    window.hands.drag((from.0, from.1 + 600.0), from, 12);
    assert!(scrolled(&window) > 0.0);
    window.tap(CLOSE);
    assert!(is_open(&window) && !window.has(CLOSE));
}

#[test]
fn it_stands_on_every_window_without_a_word_cut_off() {
    let sizes = [
        (Form::Desk, (1920, 1080), 1.0),
        (Form::Desk, (1100, 700), 1.0),
        (Form::Tablet, (2560, 1600), 2.0),
        (Form::Phone { tall: true }, (1080, 2400), 2.625),
        (Form::Phone { tall: false }, (2400, 1080), 2.625),
    ];
    for (form, size, density) in sizes {
        let window = out(Window::over(form, size, density, PageId::Builder));
        for name in [SOUND, BYE] {
            let [l, t, r, b] = window.hands.page.press_at(name).expect("a word");
            assert!(l >= 0.0 && t >= 0.0 && r <= size.0 as f32 && b <= size.1 as f32, "{name} on {size:?}");
        }
        for at in 0..4 {
            let (x, y) = slot(&window, at);
            assert!((0.0..size.0 as f32).contains(&x) && (0.0..size.1 as f32).contains(&y), "a slot on {size:?}");
        }
    }
}

#[test]
fn a_gift_is_read_beside_the_others_where_there_is_room_and_under_them_where_there_is_not() {
    for (wide, beside) in [(639, false), (640, true), (700, true)] {
        let mut window = Window::over(Form::Desk, (wide, 900), 1.0, PageId::Builder);
        window.hands.app.update_settings(|s| s.ai.chessy_gifts.0 = vec![("heart".to_string(), 1)]);
        let mut window = out(window);
        let chest = window.hands.app.held::<Petting>().and_then(Petting::chest).expect("a chest");
        window.click_at(chest, Button::Primary);
        window.click("chessy:gift:heart");
        let (tile, take) = (window.at("chessy:gift:heart"), window.at(TAKE));
        assert_eq!(take.0 > tile.0 + 150.0, beside, "{wide}: {tile:?} and {take:?}");
    }
}

/// The parts of a window that hold still while she plays, one under another in the fixture as Kotlin's studio drew them
/// (`--chessy-amie=toys` and `=drawer`), each left, top, width and height: her head row, the toy box's words clear of
/// the toys themselves, the chest and the floor; and in the drawer the photograph, the cupcake, what a gift is, its button, and the title.
const ROOM: [[i32; 4]; 6] = [
    [0, 0, 240, 60],
    [1700, 0, 220, 60],
    [800, 1018, 490, 52],
    [630, 1027, 170, 43],
    [1690, 720, 210, 165],
    [0, 875, 400, 45],
];
const DRAWER: [[i32; 4]; 5] =
    [[574, 219, 104, 104], [686, 219, 104, 104], [1130, 190, 348, 148], [1130, 470, 348, 30], [440, 80, 700, 80]];

fn holds(window: &mut Window, name: &str, parts: &[[i32; 4]]) {
    window.hands.lay_out();
    let (w, h) = window.hands.size;
    let info = ImageInfo::new((w, h), ColorType::RGBA8888, AlphaType::Premul, None);
    let mut surface = surfaces::raster(&info, None, None).expect("a surface");
    surface.canvas().clear(Color::WHITE);
    window.hands.page.paint(surface.canvas());
    let pixels = surface.peek_pixels().expect("its pixels");
    let ours = Picture::new(w as u32, h as u32, pixels.bytes().expect("bytes").to_vec()).expect("a picture");
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/ai").join(name);
    let theirs = Picture::decode(&std::fs::read(&path).expect("the studio's picture")).expect("a PNG");
    let mut down = 0;
    for [left, top, wide, high] in parts.iter().map(|part| part.map(|v| v as u32)) {
        let (mut sum, mut seen) = (0.0, 0.0);
        for y in 0..high {
            for x in 0..wide {
                let most = distance(theirs.rgb(x, down + y), ours.rgb(left + x, top + y));
                sum += f64::from(most);
                seen += f64::from(u8::from(most > 32));
            }
        }
        down += high;
        let all = f64::from(wide * high);
        // The slice's own bounds, stated before its first comparison.
        let (mean, share) = (sum / all, seen / all);
        assert!(mean <= 1.0 && share <= 0.005, "{name} at {left}, {top}: {mean:.3} on average, {:.3} %", share * 100.0);
    }
}

#[test]
fn what_holds_still_of_her_room_and_its_drawer_is_kotlins() {
    let mut window = Window::desk(PageId::Builder);
    let given = ["heart", "photo", "cupcake"].map(|id| (id.to_string(), 1));
    window.hands.app.update_settings(|s| s.ai.chessy_gifts.0 = given.to_vec());
    let mut window = out(window);
    window.hands.app.held::<Pictures>().and_then(Pictures::here).expect("her pictures").as_kotlin_asks();
    holds(&mut window, "chessy-room-parts.png", &ROOM);
    // The rug under her is shaded, all the way to its end.
    let mut surface = surfaces::raster_n32_premul(window.hands.size).expect("a surface");
    surface.canvas().clear(Color::WHITE);
    window.hands.page.paint(surface.canvas());
    let rug = surface.peek_pixels().expect("its pixels").get_color((1_268, 889));
    assert!(rug.r() < 246 && rug.g() < 246, "{rug:?}");
    let count =
        window.hands.page.readings().into_iter().find(|r| r.value.starts_with("3/")).expect("how many are given");
    assert!(count.bounds.y > 880, "under the chest, on the floor: {:?}", count.bounds);
    let chest = window.hands.app.held::<Petting>().and_then(Petting::chest).expect("a chest");
    window.click_at(chest, Button::Primary);
    holds(&mut window, "chessy-drawer-parts.png", &DRAWER);
}

#[test]
fn while_all_is_still_her_aura_moves_about_thirty_times_a_second() {
    let mut window = desk();
    window.hands.wait(3_000);
    here(&mut window);
    let aura = |window: &Window| window.hands.app.held::<Petting>().and_then(Petting::aura).expect("she is out");
    let (from, mut was, mut steps) = (window.hands.clock, aura(&window), 0);
    while let Some(at) = window.hands.shell.wakes(&window.hands.app, window.hands.clock).filter(|at| *at < from + 2_000)
    {
        window.hands.clock = at;
        window.hands.dispatch(Input::Tick);
        let now = aura(&window);
        steps += i32::from(now.to_bits() != was.to_bits());
        was = now;
    }
    assert!((45..=75).contains(&steps), "{steps} in two seconds");
}

#[test]
fn what_she_was_drawn_from_goes_a_while_after_she_has_left_and_nothing_is_painted_for_it() {
    let mut window = desk();
    let copies =
        |window: &Window| window.hands.app.held::<Pictures>().and_then(Pictures::here).expect("hers").copies().0;
    let paint = |window: &mut Window| {
        let mut surface = surfaces::raster_n32_premul(window.hands.size).expect("a surface");
        window.hands.page.paint(surface.canvas());
        stage::painted(&window.hands.app, window.hands.clock);
    };
    paint(&mut window);
    let last = window.hands.clock;
    assert!(copies(&window) > 10);
    window.click(BYE);
    window.settled();
    assert!(!is_open(&window));
    // She is Ai's stand-in no longer either, and the window is painted once without her.
    window.hands.app.update_settings(|s| s.ai.persona = "ai".into());
    window.hands.lay_out();
    paint(&mut window);
    assert!(copies(&window) > 10, "she may be back in a moment");
    while let Some(at) = window.hands.shell.wakes(&window.hands.app, window.hands.clock).filter(|_| copies(&window) > 0)
    {
        assert!(at <= last + 5_000, "a wake at {at} from {last}");
        assert!(window.hands.clock < last + 5_000, "it is time, and they are here still");
        window.hands.clock = at.max(window.hands.clock + 1);
        window.hands.dispatch(Input::Tick);
    }
    assert_eq!(copies(&window), 0);
    assert!(window.hands.clock >= last + 5_000, "not before a while: {} from {last}", window.hands.clock);
}

/// Sampled as Kotlin asks, she is rough without a graphics card: that is for holding her to Kotlin's pictures, and no window's.
#[test]
fn nothing_that_ships_samples_her_as_kotlin_asks() {
    fn sources(folder: &std::path::Path, out: &mut Vec<PathBuf>) {
        for entry in std::fs::read_dir(folder).expect("a folder").flatten() {
            let path = entry.path();
            if path.is_dir() {
                sources(&path, out);
            } else if path.extension().is_some_and(|e| e == "rs") {
                out.push(path);
            }
        }
    }
    let mut files = Vec::new();
    for one in std::fs::read_dir(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")).expect("the crates").flatten() {
        if one.path().join("src").is_dir() {
            sources(&one.path().join("src"), &mut files);
        }
    }
    let named = |file: &PathBuf| std::fs::read_to_string(file).expect("a source").contains("as_kotlin_asks");
    let named: Vec<_> = files.iter().filter(|file| named(file)).collect();
    assert!(
        named.len() == 1 && named[0].ends_with("chessy/pictures.rs"),
        "where it is made, and nowhere else: {named:?}"
    );
    let made = std::fs::read_to_string(named[0]).expect("a source");
    assert_eq!(made.matches("as_kotlin_asks").count(), 1, "nor there");
}

/// `NEUE_SHOTS_OUT=<folder>`: her room as it is drawn, for somebody to look at beside Kotlin's studio's.
#[test]
fn her_room_is_drawn_for_whoever_asks() {
    let Ok(folder) = std::env::var("NEUE_SHOTS_OUT") else { return };
    let save = |window: &mut Window, name: &str| {
        window.hands.lay_out();
        let (w, h) = window.hands.size;
        let mut surface = skia_safe::surfaces::raster_n32_premul((w, h)).expect("a surface");
        surface.canvas().clear(skia_safe::Color::WHITE);
        window.hands.page.paint(surface.canvas());
        let png = surface.image_snapshot().encode(None, skia_safe::EncodedImageFormat::PNG, 100).expect("a PNG");
        std::fs::write(format!("{folder}/{name}.png"), png.as_bytes()).expect("written");
    };
    let mut window = Window::desk(PageId::Builder);
    let given = ["heart", "photo", "cupcake", "note:visits"].map(|id| (id.to_string(), 1));
    window.hands.app.update_settings(|s| s.ai.chessy_gifts.0 = given.to_vec());
    let mut window = out(window);
    window.hands.wait(1_500);
    save(&mut window, "room");
    let (yarn, mouse) = (slot(&window, 0), slot(&window, 2));
    window.click_at(mouse, Button::Primary);
    drag(&mut window, yarn, (400.0, 300.0), 10);
    window.hands.wait(300);
    save(&mut window, "room-toys");
    let chest = window.hands.app.held::<Petting>().and_then(Petting::chest).expect("a chest");
    window.click_at(chest, Button::Primary);
    save(&mut window, "room-drawer");
    for gift in ["photo", "heart", "cupcake"] {
        window.click(&format!("chessy:gift:{gift}"));
        window.click(TAKE);
        window.hands.wait(2_500);
        save(&mut window, &format!("room-{gift}"));
        window.click_at(chest, Button::Primary);
    }
    let mut window = out(Window::phone(PageId::Builder));
    window.hands.wait(1_500);
    let at = head(&window);
    window.hands.finger(0, FingerPhase::Down, at);
    window.hands.clock += 100;
    window.hands.finger(0, FingerPhase::Moved, (at.0 + 100.0, at.1));
    save(&mut window, "room-phone");
}

/// The pointer says what a hand on her does, over the pages with words of their own by the pointer too, which wrote theirs over it as
/// they came to rest under her (B1641), and still as the clock goes on.
#[test]
fn a_hand_on_her_is_told_what_it_does() {
    for page in [PageId::Decks, PageId::Prep, PageId::Builder, PageId::Duel] {
        let mut window = out(Window::desk(page));
        let places = [(head(&window), "Pet"), (slot(&window, 0), "Throw"), (slot(&window, 2), "Wind up")];
        for (at, words) in places {
            window.point(at);
            for _ in 0..2 {
                let hands = &window.hands;
                assert_eq!(hands.shell.caption(&hands.app).map(|c| c.words.as_str()), Some(words), "{page:?}");
                window.hands.wait(300);
                window.settled();
            }
        }
    }
}

/// Her room closed, the page says what the pointer is over now, and not the card it was over before she came.
#[test]
fn the_page_under_her_is_told_where_the_pointer_went() {
    fn said(window: &Window) -> Option<&str> {
        window.hands.shell.caption(&window.hands.app).map(|caption| caption.words.as_str())
    }
    let mut window = Window::desk(PageId::Builder);
    let card = window.hands.middle("card:main:0");
    window.point(card);
    window.settled();
    assert_eq!(said(&window), Some("Select"));
    let mut window = out(window);
    let [x, _, w, _] = window.hands.page.whole("card:main:0").expect("the card");
    let (edge, _) = window.hands.size;
    let clear = ((edge - 3) as f32, card.1);
    assert!(clear.0 > x.max(w));
    window.point(clear);
    window.key("escape");
    window.settled();
    assert!(window.hands.app.held::<Petting>().is_some_and(|petting| !petting.is_open()), "she went");
    assert_ne!(said(&window), Some("Select"), "the pointer is on no card");
    // And where it is on one, that one is said at once.
    let mut window = out(window);
    window.point(card);
    window.key("escape");
    window.settled();
    assert_eq!(said(&window), Some("Select"));
}
