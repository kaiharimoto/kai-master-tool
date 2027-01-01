//! Zen in a window, pressed as a person presses it: when it comes and what ends it, whose the pointer is once it has, what a
//! hand does to the cards, the corner's words, and that none of it asks for a frame while nothing moves or touches the deck.

use neue_pages_common as common;

use common::hands::Hands;
use neue_core::layout::phone_deck::PhoneCardSize;
use neue_core::layout::pool_dock::PoolStop;
use neue_core::motion::zen::ZenPhase;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input, Wheel, WheelSystem};
use neue_pages::feel::Haptic;
use neue_pages::fingers::FingerPhase;
use neue_pages::shell::{Confirm, PageId};

const SIZE: (i32, i32) = (1920, 1080);

/// The builder filling a desk's screen, its deck looked at, with zen coming by itself.
fn full_screen() -> Hands {
    let mut hands = Hands::on(common::scene(), Form::Desk, SIZE, 1.0);
    hands.app.update_settings(|s| s.auto_zen = true);
    key(&mut hands, "f11");
    painted(&mut hands);
    hands
}

fn key(hands: &mut Hands, name: &str) -> bool {
    let time = hands.clock;
    hands.app.ambient.input(time);
    hands.dispatch(Input::Key(name, false, false, false)).handled
}

/// The page painted once, as a window's is before anybody looks.
fn painted(hands: &mut Hands) {
    let info = skia_safe::ImageInfo::new_n32_premul(hands.size, None);
    let mut surface = skia_safe::surfaces::raster(&info, None, None).expect("a surface");
    hands.page.paint(surface.canvas());
}

/// The same in deep zen, come to rest in the middle.
fn deep() -> Hands {
    let mut hands = full_screen();
    key(&mut hands, "z");
    hands.wait(3_000);
    assert_eq!(hands.app.zen.phase(), ZenPhase::Deep);
    hands
}

fn mouse(hands: &mut Hands, at: (f32, f32)) {
    hands.dispatch(Input::Moved(at.0, at.1));
}

fn press(hands: &mut Hands, at: (f32, f32), shift: bool) {
    mouse(hands, at);
    hands.dispatch(Input::Pressed(at.0, at.1, Button::Primary, shift));
}

fn release(hands: &mut Hands, at: (f32, f32)) {
    hands.dispatch(Input::Released(at.0, at.1, Button::Primary));
}

fn click(hands: &mut Hands, at: (f32, f32), shift: bool) {
    press(hands, at, shift);
    release(hands, at);
    // No two of these are a double-click.
    hands.clock += 1_000;
}

fn drag(hands: &mut Hands, from: (f32, f32), to: (f32, f32)) {
    press(hands, from, false);
    for i in 1..=8 {
        let t = i as f32 / 8.0;
        mouse(hands, (from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t));
    }
    release(hands, to);
    hands.clock += 1_000;
}

/// The middle of the Main Deck's card `n` as it is drawn.
fn card(hands: &Hands, n: usize) -> (f32, f32) {
    hands.middle(&format!("card:main:{n}"))
}

/// One of the corner's words pressed.
fn corner(hands: &mut Hands, name: &str) {
    mouse(hands, (SIZE.0 as f32 - 3.0, SIZE.1 as f32 - 3.0));
    hands.wait(200);
    let at = hands.page.press_at(name).unwrap_or_else(|| panic!("{name} is not in the corner"));
    click(hands, (f32::midpoint(at[0], at[2]), f32::midpoint(at[1], at[3])), false);
}

/// How many ticks are asked for in the next `ms`.
fn ticks(hands: &mut Hands, ms: i64) -> usize {
    let (end, mut count) = (hands.clock + ms, 0);
    while let Some(at) = hands.shell.wakes(&hands.app, hands.clock).filter(|at| *at <= end && hands.clock < end) {
        hands.clock = if at == i64::MIN { hands.clock + 16 } else { hands.clock.max(at) };
        hands.dispatch(Input::Tick);
        count += 1;
    }
    hands.clock = hands.clock.max(end);
    count
}

#[test]
fn it_comes_by_itself_after_three_seconds_and_ten_and_asks_for_nothing_until_then() {
    let mut hands = full_screen();
    hands.wait(20);
    assert!(ticks(&mut hands, 2_900) <= 1, "nothing moves while it waits");
    assert_eq!(hands.app.zen.phase(), ZenPhase::Awake);
    hands.wait(200);
    assert_eq!(hands.app.zen.phase(), ZenPhase::Quiet);
    hands.wait(2_000);
    assert!(ticks(&mut hands, 4_000) <= 1, "faded, and nothing moves");
    hands.wait(1_000);
    assert_eq!(hands.app.zen.phase(), ZenPhase::Deep);
    // The switch off, it never does.
    let mut hands = full_screen();
    hands.app.update_settings(|s| s.auto_zen = false);
    hands.wait(20);
    assert_eq!(ticks(&mut hands, 60_000), 0);
    assert_eq!(hands.app.zen.phase(), ZenPhase::Awake);
}

#[test]
fn it_waits_for_a_screen_a_card_and_somebody_who_is_doing_nothing() {
    // In a window it never comes.
    let mut hands = Hands::on(common::scene(), Form::Desk, SIZE, 1.0);
    hands.app.update_settings(|s| s.auto_zen = true);
    hands.wait(30_000);
    assert_eq!(hands.app.zen.phase(), ZenPhase::Awake);
    // Nor to an empty deck, not even asked for.
    let mut hands = full_screen();
    hands.app.builder.deck = neue_core::model::deck::Deck::default();
    hands.lay_out();
    hands.wait(30_000);
    key(&mut hands, "z");
    hands.wait(1_000);
    assert_eq!(hands.app.zen.phase(), ZenPhase::Awake);
    // Nor over a question that is open; it counts from when that was answered.
    let mut hands = full_screen();
    hands.app.open_dialog(Confirm {
        title: "A question".into(),
        words: String::new(),
        does: "Yes".into(),
        width: 384.0,
        deed: std::rc::Rc::new(|_| {}),
    });
    hands.lay_out();
    hands.wait(30_000);
    assert_eq!(hands.app.zen.phase(), ZenPhase::Awake);
    key(&mut hands, "escape");
    assert!(!hands.app.dialog_open());
    hands.wait(2_900);
    assert_eq!(hands.app.zen.phase(), ZenPhase::Awake);
    hands.wait(300);
    assert_eq!(hands.app.zen.phase(), ZenPhase::Quiet);
}

#[test]
fn before_it_is_deep_any_movement_ends_it_and_a_desk_that_shook_does_not() {
    let mut hands = full_screen();
    mouse(&mut hands, (900.0, 600.0));
    hands.wait(5_000);
    assert_eq!(hands.app.zen.phase(), ZenPhase::Quiet);
    mouse(&mut hands, (902.0, 602.0));
    assert_eq!(hands.app.zen.phase(), ZenPhase::Quiet, "less than three pixels");
    mouse(&mut hands, (903.0, 603.0));
    assert_eq!(hands.app.zen.phase(), ZenPhase::Awake, "more, from where it stood still");
    hands.wait(5_000);
    let wheel = Wheel { notches: 1.0, shift: false, system: WheelSystem::Linux, lines: 1.0 };
    assert_eq!(hands.app.zen.phase(), ZenPhase::Quiet);
    hands.dispatch(Input::Wheel(wheel));
    assert_eq!(hands.app.zen.phase(), ZenPhase::Awake);
}

#[test]
fn only_a_key_ends_deep_zen_and_the_first_does_nothing_else() {
    let mut hands = deep();
    let before = (hands.app.builder.deck.clone(), hands.app.settings().theme);
    let left = hands.page.presses().len();
    // Every edge and corner of the window, a press of each button in the pool and on the side column, and the wheel.
    for at in [(0.0, 0.0), (1919.0, 0.0), (0.0, 1079.0), (0.0, 540.0), (960.0, 0.0), (200.0, 400.0), (1700.0, 300.0)] {
        mouse(&mut hands, at);
        assert!(hands.page.press_at("shell:palette").is_none(), "no bar comes out at {at:?}");
        for button in [Button::Primary, Button::Secondary] {
            hands.dispatch(Input::Pressed(at.0, at.1, button, false));
            hands.dispatch(Input::Released(at.0, at.1, button));
        }
        let wheel = Wheel { notches: 1.0, shift: false, system: WheelSystem::Linux, lines: 1.0 };
        hands.dispatch(Input::Wheel(wheel));
        assert_eq!(hands.app.zen.phase(), ZenPhase::Deep, "{at:?}");
    }
    assert_eq!((hands.app.builder.deck.clone(), hands.app.settings().theme), before);
    assert_eq!(hands.app.builder.pool_scroll, neue_pages::builder::PoolScroll::default());
    assert!(hands.app.builder.selection.is_none() && hands.app.menu.is_none());
    // Delete would take a card, and D turn the theme; the first press of either only wakes.
    assert!(key(&mut hands, "delete"));
    assert_eq!(hands.app.zen.phase(), ZenPhase::Awake);
    assert_eq!(hands.app.builder.deck, before.0);
    assert!(hands.app.immersive(), "and leaves the screen filled");
    hands.wait(2_400);
    assert_eq!(ticks(&mut hands, 400), 0, "the deck is home");
    assert!(hands.page.presses().len() > left + 10, "and the chrome is back");
}

#[test]
fn a_letter_typed_into_deep_zen_is_nobodys() {
    let mut hands = deep();
    hands.app.builder.search_focused = true;
    hands.dispatch(Input::Typed("a"));
    assert_eq!((hands.app.zen.phase(), hands.app.builder.query.as_str()), (ZenPhase::Awake, ""));
}

#[test]
fn a_card_is_carried_and_put_down_and_the_deck_keeps_its_order() {
    let mut hands = deep();
    let deck = hands.app.builder.deck.clone();
    let from = card(&hands, 0);
    // Within the slop it is a click, which picks it out, and out again.
    press(&mut hands, from, false);
    mouse(&mut hands, (from.0 + 10.0, from.1 + 10.0));
    release(&mut hands, (from.0 + 10.0, from.1 + 10.0));
    assert_eq!(hands.app.zen.layer.selection(), [0]);
    hands.clock += 1_000;
    // Past it, it goes with the pointer, and lies where it was let go.
    let to = (120.0, 1000.0);
    press(&mut hands, from, false);
    mouse(&mut hands, to);
    assert_eq!(hands.app.zen.layer.carrying(), [0]);
    assert!(hands.app.zen.held());
    let under = card(&hands, 0);
    assert!((under.0 - to.0).hypot(under.1 - to.1) < 12.0, "under the pointer: {under:?}");
    release(&mut hands, to);
    assert!(hands.app.zen.layer.carrying().is_empty() && !hands.app.zen.held());
    assert!(hands.app.zen.layer.is_moved(0));
    // What is told over it is what a press does.
    mouse(&mut hands, to);
    assert_eq!(hands.shell.caption(&hands.app).map(|c| c.words.clone()), Some("Move".to_string()));
    // It is over whatever it lies on, wherever that is.
    let over = card(&hands, 5);
    drag(&mut hands, to, over);
    assert_eq!(hands.page.hit("card:", over.0, over.1).as_deref(), Some("card:main:0"));
    assert_eq!(hands.app.builder.deck, deck);
    // The next zen begins with every card in its slot.
    key(&mut hands, "escape");
    hands.wait(3_000);
    key(&mut hands, "z");
    hands.wait(3_000);
    assert!(!hands.app.zen.layer.is_moved(0) && hands.app.zen.layer.selection().is_empty());
}

#[test]
fn a_box_picks_cards_out_and_they_move_as_one() {
    let mut hands = deep();
    let (a, b) = (card(&hands, 0), card(&hands, 11));
    drag(&mut hands, (20.0, 20.0), b);
    let mut picked = hands.app.zen.layer.selection();
    picked.sort_unstable();
    assert_eq!(picked, [0, 1, 10, 11]);
    mouse(&mut hands, a);
    assert_eq!(hands.shell.caption(&hands.app).map(|c| c.words.clone()), Some("Move 4".to_string()));
    drag(&mut hands, a, (a.0 + 60.0, a.1 - 90.0));
    let put: Vec<_> = [0, 1, 10, 11].map(|key| hands.app.zen.layer.put(key)).into();
    assert!(put.iter().all(|at| *at == put[0]) && put[0] != (0.0, 0.0), "{put:?}");
    // Shift adds one and takes it off; a click on the table lets all of them go.
    let far = card(&hands, 39);
    click(&mut hands, far, true);
    assert_eq!(hands.app.zen.layer.selection().len(), 5);
    click(&mut hands, far, true);
    assert_eq!(hands.app.zen.layer.selection().len(), 4);
    click(&mut hands, (30.0, 1050.0), false);
    assert!(hands.app.zen.layer.selection().is_empty());
}

#[test]
fn a_button_held_as_zen_goes_deep_is_let_go_of_with_the_rest() {
    let mut hands = full_screen();
    // On no card, which a hold would open.
    let from = (30.0, 1_050.0);
    press(&mut hands, from, false);
    key(&mut hands, "z");
    hands.wait(3_000);
    assert_eq!(hands.app.zen.phase(), ZenPhase::Deep);
    release(&mut hands, from);
    key(&mut hands, "escape");
    hands.wait(3_000);
    // The other button is heard again: it takes a card out of the deck.
    let count = hands.app.builder.deck.main.len();
    let at = card(&hands, 0);
    mouse(&mut hands, at);
    hands.dispatch(Input::Pressed(at.0, at.1, Button::Secondary, false));
    hands.dispatch(Input::Released(at.0, at.1, Button::Secondary));
    assert_eq!(hands.app.builder.deck.main.len(), count - 1, "{:?}", hands.app.desk.viewing);
}

#[test]
fn a_window_that_is_left_holds_nothing() {
    let mut hands = deep();
    let from = card(&hands, 0);
    press(&mut hands, from, false);
    mouse(&mut hands, (100.0, 900.0));
    hands.app.zen.let_go();
    hands.lay_out();
    assert!(!hands.app.zen.held() && hands.app.zen.layer.carrying().is_empty());
    let put = hands.app.zen.layer.put(0);
    assert!(put.0 < -100.0, "it lies where it was: {put:?}");
    mouse(&mut hands, (500.0, 500.0));
    assert_eq!(hands.app.zen.layer.put(0), put, "and follows nothing");
}

#[test]
fn the_corner_opens_the_groups_names_them_and_puts_the_cards_back() {
    let mut hands = deep();
    assert!(hands.page.press_at("zen:leave").is_none(), "it comes out for a pointer that reaches");
    mouse(&mut hands, (SIZE.0 as f32 - 3.0, SIZE.1 as f32 - 3.0));
    hands.wait(200);
    let said = |hands: &Hands| hands.page.readings().into_iter().map(|r| r.value).collect::<Vec<_>>();
    assert!(said(&hands).iter().any(|w| w == "Leave zen") && !said(&hands).iter().any(|w| w == "Put the cards back"));
    assert!(!said(&hands).iter().any(|w| w == "Leave full screen"), "a key does that at a desk");
    // The names wait for the groups.
    let labels = hands.app.settings().zen_labels;
    corner(&mut hands, "zen:labels");
    assert_eq!(hands.app.settings().zen_labels, labels);
    let wide = |hands: &Hands| hands.app.zen.layer.stage().1.scale;
    let (before, was) = (card(&hands, 9), wide(&hands));
    corner(&mut hands, "zen:groups");
    hands.wait(1_000);
    assert!(wide(&hands) < was, "the cards make room for the gaps");
    assert_ne!(card(&hands, 9), before);
    corner(&mut hands, "zen:labels");
    assert_ne!(hands.app.settings().zen_labels, labels);
    // The wheel opens the gaps and closes them, between its ends.
    let turn = |hands: &mut Hands, notches: f32| {
        hands.dispatch(Input::Wheel(Wheel { notches, shift: false, system: WheelSystem::Linux, lines: 1.0 }));
        wide(hands)
    };
    let apart = wide(&hands);
    assert!(turn(&mut hands, -4.0) < apart);
    assert!(turn(&mut hands, 100.0) > apart, "nearly closed");
    // Carried out of its slot a card may be sent home, and glides there.
    let from = card(&hands, 0);
    drag(&mut hands, from, (150.0, 950.0));
    assert!(hands.app.zen.layer.is_moved(0));
    corner(&mut hands, "zen:home");
    assert!(ticks(&mut hands, 320) > 15);
    assert!(hands.app.zen.layer.is_moved(0), "on its way");
    hands.wait(400);
    assert!(!hands.app.zen.layer.is_moved(0));
    corner(&mut hands, "zen:leave");
    assert_eq!(hands.app.zen.phase(), ZenPhase::Awake);
    assert!(hands.app.immersive());
}

#[test]
fn it_stops_for_a_window_nobody_looks_at_and_goes_on_from_there() {
    let mut hands = deep();
    assert!(ticks(&mut hands, 1_000) > 50, "it floats");
    let time = hands.clock;
    hands.app.ambient.rest();
    assert!(ticks(&mut hands, 60_000) <= 1, "not a frame while the window is another's, but for the note that goes");
    let stood = card(&hands, 0);
    hands.clock = hands.clock.max(time);
    let now = hands.clock;
    hands.app.ambient.input(now);
    ticks(&mut hands, 40);
    hands.lay_out();
    let goes = card(&hands, 0);
    assert!((goes.0 - stood.0).hypot(goes.1 - stood.1) < 1.5, "from where it stood");
    // Nor ten minutes after anybody was there.
    hands.clock += 600_001;
    assert_eq!(ticks(&mut hands, 5_000), 0);
}

#[test]
fn z_brings_the_builder_from_any_page_and_leaving_full_screen_ends_it() {
    let mut hands = Hands::on(common::scene(), Form::Desk, SIZE, 1.0);
    hands.app.go(PageId::Settings, None);
    hands.dispatch(Input::Tick);
    assert_eq!(hands.shell.page(), PageId::Settings);
    hands.app.run(neue_core::input::desk_shortcuts::DeskAction::Zen);
    hands.dispatch(Input::Tick);
    assert!(hands.app.immersive() && hands.shell.page() == PageId::Builder);
    hands.wait(400);
    assert_eq!(hands.app.zen.phase(), ZenPhase::Awake, "the deck is laid out for the screen first");
    hands.wait(100);
    assert_eq!(hands.app.zen.phase(), ZenPhase::Deep);
    hands.shell.leave_immersive(&mut hands.app);
    hands.lay_out();
    hands.wait(100);
    assert_eq!(hands.app.zen.phase(), ZenPhase::Awake);
    hands.wait(3_000);
    assert_eq!(ticks(&mut hands, 1_000), 0);
}

thread_local! {
    static FELT: std::cell::RefCell<Vec<Haptic>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[test]
fn a_finger_carries_a_card_picks_one_out_and_opens_the_groups_with_two() {
    neue_pages::feel::played_by(|tap| FELT.with_borrow_mut(|felt| felt.push(tap)));
    let mut hands = Hands::on(common::scene(), Form::Tablet, (2560, 1600), 2.0);
    key(&mut hands, "f11");
    painted(&mut hands);
    key(&mut hands, "z");
    hands.wait(3_000);
    assert!(hands.app.zen.deep());
    assert!(hands.page.press_at("zen:full-screen").is_some(), "the corner is out, and has the way out of the screen");
    let deck = hands.app.builder.deck.clone();
    let at = card(&hands, 0);
    hands.tap(at);
    assert_eq!(hands.app.zen.layer.selection(), [0]);
    hands.clock += 1_000;
    hands.drag(at, (300.0, 1_400.0), 6);
    assert!(hands.app.zen.layer.is_moved(0));
    assert_eq!(FELT.take(), [Haptic::Stack], "out on the table: it is of its block still, and is felt as Kotlin's is");
    // Two fingers going apart open the groups and widen the gaps.
    let scale = hands.app.zen.layer.stage().1.scale;
    hands.finger(0, FingerPhase::Down, (1_200.0, 800.0));
    hands.finger(1, FingerPhase::Down, (1_300.0, 800.0));
    hands.finger(1, FingerPhase::Moved, (1_500.0, 800.0));
    hands.finger(1, FingerPhase::Up, (1_500.0, 800.0));
    hands.finger(0, FingerPhase::Up, (1_200.0, 800.0));
    hands.wait(1_000);
    assert!(hands.app.zen.layer.stage().1.scale < scale);
    assert!(hands.app.zen.deep() && hands.app.builder.deck == deck);
    // Both lifted, the next is one finger's again.
    let at = card(&hands, 9);
    hands.drag(at, (at.0, 1_500.0), 6);
    assert!(hands.app.zen.layer.is_moved(9));
    let out = hands.page.press_at("zen:full-screen").expect("the way out");
    hands.tap((f32::midpoint(out[0], out[2]), f32::midpoint(out[1], out[3])));
    assert!(!hands.app.immersive() && !hands.app.zen.deep());
}

#[test]
fn a_foiled_deck_afloat_is_shaded_a_few_cards_a_frame_and_looks_the_same() {
    let scene = common::folder().join("../foil/scene");
    let mut hands = Hands::on(common::scene_in(&scene), Form::Desk, SIZE, 1.0);
    hands.app.update_settings(|s| s.foil = "holo".to_string());
    key(&mut hands, "f11");
    painted(&mut hands);
    key(&mut hands, "z");
    hands.wait(3_000);
    let info = skia_safe::ImageInfo::new(SIZE, skia_safe::ColorType::RGBA8888, skia_safe::AlphaType::Premul, None);
    let mut surface = skia_safe::surfaces::raster(&info, None, None).expect("a surface");
    let mut drawn = |hands: &mut Hands| {
        surface.canvas().draw_color(hands.kit.colors.paper, None);
        hands.page.paint(surface.canvas());
        let mut pixels = vec![0u8; info.compute_min_byte_size()];
        assert!(surface.read_pixels(&info, &mut pixels, info.min_row_bytes(), (0, 0)));
        pixels
    };
    // Every card where it stands, and then, with the float held, each from its sheet.
    let first = drawn(&mut hands);
    let mut last = Vec::new();
    for _ in 0..12 {
        last = drawn(&mut hands);
    }
    assert!(first != last, "from the sheets");
    // A sheet is laid down through the lean, so the grating's hairlines are a little softer; the colours are where they were.
    let within = |pixels: &[u8], x: usize, y: usize| -> [i64; 3] {
        let at = |x: usize, y: usize, c: usize| i64::from(pixels[(y * SIZE.0 as usize + x) * 4 + c]);
        [0, 1, 2].map(|c| (0..36).map(|i| at(x + i % 6, y + i / 6, c)).sum::<i64>() / 36)
    };
    let mut far = 0;
    for y in (0..1_074).step_by(6) {
        for x in (0..1_914).step_by(6) {
            let (a, b) = (within(&first, x, y), within(&last, x, y));
            far += usize::from((0..3).any(|c| (a[c] - b[c]).abs() > 24));
        }
    }
    assert!(far < 300, "{far} of 57,000 squares of six pixels are another colour");
}

#[test]
fn where_nothing_is_to_move_zen_is_there_at_once_and_holds_still() {
    let mut hands = full_screen();
    neue_pages::motion::stand_still(true);
    key(&mut hands, "z");
    assert!(ticks(&mut hands, 2_000) < 4, "it comes in one step, and nothing after");
    assert!(hands.app.zen.deep() && hands.app.zen.layer.stage().1.scale > 0.0);
    let middle = card(&hands, 0);
    hands.wait(2_000);
    assert_eq!(card(&hands, 0), middle);
    // What a hand does is still done.
    drag(&mut hands, middle, (150.0, 950.0));
    assert!(hands.app.zen.layer.is_moved(0));
    key(&mut hands, "escape");
    ticks(&mut hands, 1_000);
    assert_eq!(ticks(&mut hands, 1_000), 0);
    neue_pages::motion::stand_still(false);
}

#[test]
fn every_zen_begins_with_the_cards_in_their_slots_and_none_picked_out() {
    let mut hands = deep();
    let (two, one) = (card(&hands, 12), card(&hands, 0));
    drag(&mut hands, one, (150.0, 950.0));
    click(&mut hands, two, true);
    assert!(hands.app.zen.layer.is_moved(0) && hands.app.zen.layer.is_selected(12));
    key(&mut hands, "escape");
    assert!(hands.app.zen.layer.selection().is_empty(), "nothing is picked out of a deck that is being built");
    assert!(hands.app.zen.layer.is_moved(0), "it goes back with the deck, not at once");
    hands.wait(3_000);
    key(&mut hands, "z");
    hands.wait(100);
    assert!(!hands.app.zen.layer.is_moved(0) && hands.app.zen.layer.put(0) == (0.0, 0.0));
    // A pointer that stood on a card as it came is on none of the page's any more.
    let mut hands = full_screen();
    let at = card(&hands, 3);
    mouse(&mut hands, at);
    assert!(hands.app.builder.hovered.is_some());
    key(&mut hands, "z");
    hands.wait(100);
    assert!(hands.app.builder.hovered.is_none());
}

#[test]
fn the_groups_that_were_open_stay_open_and_the_wheel_opens_shut_ones_by_a_turn_up_alone() {
    let mut hands = full_screen();
    hands.app.builder.groups_on = true;
    hands.lay_out();
    painted(&mut hands);
    key(&mut hands, "z");
    hands.wait(3_000);
    // In hundredths: how far the groups are open, and their names seen.
    let glow = |hands: &Hands| {
        let (groups, names) = hands.app.zen.layer.glow();
        ((groups * 100.0).round() as i32, (names * 100.0).round() as i32)
    };
    assert_eq!(glow(&hands).0, 100);
    let names = if hands.app.settings().zen_labels { 100 } else { 0 };
    assert_eq!(glow(&hands).1, names);
    corner(&mut hands, "zen:labels");
    hands.wait(1_000);
    assert_eq!(glow(&hands).1, 100 - names, "they come, or go, where the switch says");
    corner(&mut hands, "zen:groups");
    hands.wait(1_500);
    assert_eq!(glow(&hands).0, 0);
    let turn = |hands: &mut Hands, notches: f32| {
        hands.dispatch(Input::Wheel(Wheel { notches, shift: false, system: WheelSystem::Linux, lines: 1.0 }));
        hands.wait(1_500);
        glow(hands).0
    };
    assert_eq!((turn(&mut hands, 1.0), turn(&mut hands, -1.0)), (0, 100));
}

#[test]
fn the_deck_floats_by_the_clock_and_a_carried_card_is_over_every_other() {
    let mut hands = deep();
    let from = hands.app.zen.layer.time();
    hands.wait(2_000);
    let floated = hands.app.zen.layer.time() - from;
    assert!((1.9..2.1).contains(&floated), "{floated}");
    let (put, held) = (card(&hands, 11), card(&hands, 0));
    let there = (200.0, 900.0);
    drag(&mut hands, put, there);
    assert!(hands.app.zen.layer.is_moved(11));
    press(&mut hands, held, false);
    for part in [0.2, 0.5, 1.0] {
        mouse(&mut hands, (held.0 + (there.0 - held.0) * part, held.1 + (there.1 - held.1) * part));
    }
    hands.lay_out();
    painted(&mut hands);
    assert_eq!(hands.app.zen.layer.carrying(), [0]);
    assert_eq!(hands.page.hit("card:main:", there.0, there.1).as_deref(), Some("card:main:0"));
}

#[test]
fn another_button_takes_nothing_out_of_the_hand() {
    let mut hands = deep();
    let (from, to) = (card(&hands, 3), (150.0, 900.0));
    press(&mut hands, from, false);
    mouse(&mut hands, (from.0 - 80.0, from.1 + 80.0));
    mouse(&mut hands, to);
    assert_eq!(hands.app.zen.layer.carrying(), [3]);
    hands.dispatch(Input::Pressed(to.0, to.1, Button::Secondary, false));
    hands.dispatch(Input::Released(to.0, to.1, Button::Secondary));
    assert_eq!(hands.app.zen.layer.carrying(), [3], "it is still in the hand");
    let on = (to.0 + 60.0, to.1 - 40.0);
    mouse(&mut hands, on);
    release(&mut hands, on);
    assert!(hands.app.zen.layer.carrying().is_empty() && !hands.app.zen.held());
    let put = hands.app.zen.layer.put(3);
    mouse(&mut hands, (900.0, 500.0));
    assert_eq!(hands.app.zen.layer.put(3), put, "and lies where it was let go");
    // A button that is not the first picks up nothing by itself.
    hands.clock += 1_000;
    let at = card(&hands, 9);
    mouse(&mut hands, at);
    hands.dispatch(Input::Pressed(at.0, at.1, Button::Secondary, false));
    mouse(&mut hands, (at.0 + 200.0, at.1));
    hands.dispatch(Input::Released(at.0 + 200.0, at.1, Button::Secondary));
    assert!(!hands.app.zen.layer.is_moved(9) && !hands.app.zen.held());
}

#[test]
fn a_box_ends_with_any_button_and_asks_for_the_page_only_when_it_picks_others() {
    let mut hands = deep();
    press(&mut hands, (5.0, 5.0), false);
    let first = hands.dispatch(Input::Moved(700.0, 700.0));
    let picked = hands.app.zen.layer.selection();
    assert!(first.redraw && !picked.is_empty());
    let same = hands.dispatch(Input::Moved(701.0, 700.0));
    assert!(!same.redraw && hands.app.zen.layer.selection() == picked);
    hands.dispatch(Input::Pressed(701.0, 700.0, Button::Secondary, false));
    hands.dispatch(Input::Released(701.0, 700.0, Button::Secondary));
    assert!(!hands.app.zen.held(), "Kotlin's ends with any button");
    mouse(&mut hands, (1_900.0, 1_000.0));
    assert_eq!(hands.app.zen.layer.selection(), picked, "and grows no more");
}

#[test]
fn the_pieces_close_as_the_deck_comes_back() {
    let mut hands = deep();
    corner(&mut hands, "zen:groups");
    hands.wait(1_500);
    let glow = |hands: &Hands| hands.app.zen.layer.glow().0;
    assert!((glow(&hands) - 1.0).abs() < 1e-3);
    key(&mut hands, "escape");
    // Half way back they are closing too, and not only fading with the deck.
    hands.wait(500);
    let deep = |hands: &Hands| {
        let (drawn, rest) = (hands.app.zen.layer.stage().1.scale, 1.0f32);
        (drawn, rest)
    };
    let open = deep(&hands).0;
    hands.wait(300);
    assert!(deep(&hands).0 > open, "the gaps close, so the cards have more room: {open}");
    hands.wait(2_000);
    assert!(glow(&hands) <= 0.0);
}

#[test]
fn the_cards_leave_their_places_and_do_not_jump() {
    let mut hands = Hands::on(common::scene(), Form::Desk, SIZE, 1.0);
    hands.app.builder.prefs.arrangement = neue_pages::builder::Arrangement::AsIs;
    hands.app.builder.set_groups(true);
    key(&mut hands, "f11");
    painted(&mut hands);
    let every = |hands: &Hands| -> Vec<(f32, f32)> { (0..40).map(|n| card(hands, n)).collect() };
    // The groups' gaps have opened first, on their own time.
    hands.wait(1_000);
    painted(&mut hands);
    let rest = every(&hands);
    key(&mut hands, "z");
    // Until it has begun, and one frame on.
    while hands.app.zen.layer.time() <= 0.0 {
        hands.wait(16);
    }
    hands.lay_out();
    let (scale, went) = (hands.app.zen.layer.stage().1.scale, every(&hands));
    let far = rest.iter().zip(&went).map(|(a, b)| (a.0 - b.0).hypot(a.1 - b.1)).fold(0.0f32, f32::max);
    assert!(far < 6.0, "{far} pixels in a frame ({scale})");
    hands.wait(3_000);
    let far = rest.iter().zip(every(&hands)).map(|(a, b)| (a.0 - b.0).hypot(a.1 - b.1)).fold(0.0f32, f32::max);
    assert!(far > 20.0, "and are elsewhere once it is deep: {far}");
}

#[test]
fn a_card_in_the_hand_and_a_finger_that_moves_are_somebody_there() {
    let mut hands = full_screen();
    let at = hands.middle("card:main:4");
    press(&mut hands, at, false);
    mouse(&mut hands, (at.0 + 60.0, at.1));
    mouse(&mut hands, (at.0 + 120.0, at.1));
    assert!(hands.app.builder.carry.is_some());
    hands.wait(12_000);
    assert_eq!(hands.app.zen.phase(), ZenPhase::Awake, "it is held still, and held");
    release(&mut hands, (at.0 + 120.0, at.1));
    // The builder turned to by nobody's hand is looked at from then on.
    hands.app.go(PageId::Decks, None);
    hands.wait(20_000);
    hands.app.go(PageId::Builder, None);
    hands.wait(500);
    assert_eq!(hands.app.zen.phase(), ZenPhase::Awake);
    // A finger already down that goes on across the paper.
    let mut hands = Hands::on(common::scene(), Form::Tablet, (2560, 1600), 2.0);
    hands.app.update_settings(|s| s.auto_zen = true);
    key(&mut hands, "f11");
    painted(&mut hands);
    let paper = (1_300.0, 1_590.0);
    hands.finger(0, FingerPhase::Down, paper);
    hands.wait(4_000);
    assert_eq!(hands.app.zen.phase(), ZenPhase::Quiet);
    hands.finger(0, FingerPhase::Moved, (paper.0 + 30.0, paper.1));
    assert_eq!(hands.app.zen.phase(), ZenPhase::Awake);
}

#[test]
fn a_bar_that_was_out_folds_as_it_goes_deep() {
    let mut hands = full_screen();
    mouse(&mut hands, (0.0, 540.0));
    hands.lay_out();
    let index = |hands: &Hands| hands.page.press_at("shell:go:decks").is_some();
    assert!(index(&hands), "the index comes out for a pointer at the edge");
    hands.wait(13_000);
    assert_eq!(hands.app.zen.phase(), ZenPhase::Deep);
    assert!(!index(&hands));
}

#[test]
fn two_clicks_soon_after_each_other_pick_the_whole_block_and_later_ones_do_not() {
    let mut hands = deep();
    let at = card(&hands, 9);
    let block = |hands: &Hands| -> Vec<i32> {
        let homes = hands.app.zen.layer.homes();
        let own = homes.get(9).expect("its home").membership.group;
        let mut all: Vec<i32> = homes.iter().filter(|(_, h)| h.membership.group == own).map(|(k, _)| k).collect();
        all.sort_unstable();
        all
    };
    let picked = |hands: &Hands| {
        let mut all = hands.app.zen.layer.selection();
        all.sort_unstable();
        all
    };
    let twice = |hands: &mut Hands, apart: i64| {
        click(hands, (30.0, 1_050.0), false);
        for wait in [0, apart] {
            hands.clock += wait;
            press(hands, at, false);
            release(hands, at);
        }
        hands.clock += 1_000;
    };
    twice(&mut hands, 200);
    assert!(block(&hands).len() > 1);
    assert_eq!(picked(&hands), block(&hands));
    twice(&mut hands, 900);
    assert!(picked(&hands).len() < 2, "two clicks: {:?}", picked(&hands));
    // Another card between them is no second click either.
    click(&mut hands, (30.0, 1_050.0), false);
    press(&mut hands, at, false);
    release(&mut hands, at);
    let other = card(&hands, 0);
    press(&mut hands, other, false);
    release(&mut hands, other);
    assert_eq!(picked(&hands), [0]);
    // Nor is one that went off with the card: the next is a click, which takes the card out again.
    hands.clock += 1_000;
    drag(&mut hands, other, (150.0, 950.0));
    hands.clock -= 1_000;
    press(&mut hands, (150.0, 950.0), false);
    release(&mut hands, (150.0, 950.0));
    assert!(picked(&hands).is_empty(), "{:?}", picked(&hands));
}

#[test]
fn a_card_not_picked_out_is_carried_alone_and_lets_the_others_go() {
    let mut hands = deep();
    for n in [5, 6] {
        let at = card(&hands, n);
        click(&mut hands, at, true);
    }
    let from = card(&hands, 0);
    press(&mut hands, from, false);
    mouse(&mut hands, (from.0 - 90.0, from.1 + 90.0));
    assert_eq!(hands.app.zen.layer.carrying(), [0]);
    assert!(hands.app.zen.layer.selection().is_empty());
    release(&mut hands, (from.0 - 90.0, from.1 + 90.0));
    assert!(!hands.app.zen.layer.is_moved(5));
    // With Shift it joins them, and all three go.
    hands.clock += 1_000;
    for n in [5, 6] {
        let at = card(&hands, n);
        click(&mut hands, at, true);
    }
    let from = card(&hands, 12);
    press(&mut hands, from, true);
    mouse(&mut hands, (from.0 - 90.0, from.1 + 90.0));
    let mut carried = hands.app.zen.layer.carrying();
    carried.sort_unstable();
    assert_eq!(carried, [5, 6, 12]);
}

#[test]
fn a_window_left_in_the_middle_of_a_box_leaves_no_box() {
    let mut hands = deep();
    press(&mut hands, (5.0, 5.0), false);
    let over = card(&hands, 11);
    mouse(&mut hands, over);
    assert!(hands.app.zen.held());
    assert!(hands.shell.caption(&hands.app).is_none(), "nothing under a box is offered to the hand");
    let picked = hands.app.zen.layer.selection();
    assert!(!picked.is_empty());
    hands.app.zen.let_go();
    hands.lay_out();
    mouse(&mut hands, (1_900.0, 1_000.0));
    assert_eq!(hands.app.zen.layer.selection(), picked, "it grows no more");
    mouse(&mut hands, over);
    assert!(hands.shell.caption(&hands.app).is_some());
}

#[test]
fn two_fingers_set_the_gaps_by_how_far_apart_they_go_between_the_ends() {
    let mut hands = Hands::on(common::scene(), Form::Tablet, (2560, 1600), 2.0);
    key(&mut hands, "f11");
    painted(&mut hands);
    key(&mut hands, "z");
    hands.wait(3_000);
    // How large the cards are once two fingers a hundred pixels apart have gone to each of `to`, one after another.
    let pinch = |hands: &mut Hands, to: &[f32]| {
        hands.finger(0, FingerPhase::Down, (600.0, 800.0));
        hands.finger(1, FingerPhase::Down, (700.0, 800.0));
        for apart in to {
            hands.finger(1, FingerPhase::Moved, (600.0 + apart, 800.0));
        }
        // One lifted, the other sets nothing and carries nothing.
        hands.finger(1, FingerPhase::Up, (600.0, 800.0));
        hands.finger(0, FingerPhase::Moved, (900.0, 900.0));
        hands.finger(0, FingerPhase::Up, (900.0, 900.0));
        hands.wait(1_500);
        assert!(!hands.app.zen.held() && hands.app.zen.layer.selection().is_empty());
        hands.app.zen.layer.stage().1.scale
    };
    let one = pinch(&mut hands, &[100.0]);
    let wide = pinch(&mut hands, &[150.0]);
    assert!(wide < one, "{wide} {one}");
    let back = pinch(&mut hands, &[1_000.0, 100.0 / 1.5]);
    assert!((back - one).abs() < 0.001, "by where they end, and not by the way there: {back} {one}");
    let most = pinch(&mut hands, &[1_800.0]);
    let again = pinch(&mut hands, &[1_800.0]);
    assert!((most - again).abs() < 0.001 && most < wide, "no wider than the most: {most} {again}");
    let least = pinch(&mut hands, &[1.0]);
    assert!((least - pinch(&mut hands, &[1.0])).abs() < 0.001 && least > one, "nor closer than the least");
}

#[test]
fn z_puts_away_what_is_open_over_the_builder_and_an_empty_deck_has_none() {
    let mut hands = full_screen();
    hands.app.menu = Some(neue_pages::shell::Menu::new("made-up", (10.0, 10.0), Vec::new()));
    hands.app.run(neue_core::input::desk_shortcuts::DeskAction::Zen);
    hands.dispatch(Input::Tick);
    hands.wait(3_000);
    assert!(hands.app.menu.is_none() && hands.app.zen.deep());
    let mut hands = Hands::on(common::scene(), Form::Desk, SIZE, 1.0);
    hands.app.builder.deck = neue_core::model::deck::Deck::default();
    hands.lay_out();
    hands.app.run(neue_core::input::desk_shortcuts::DeskAction::Zen);
    hands.dispatch(Input::Tick);
    hands.wait(1_000);
    assert!(!hands.app.immersive() && hands.app.zen.phase() == ZenPhase::Awake);
}

#[test]
fn fingers_tapped_together_undo_and_redo_in_deep_zen_and_wake_nothing() {
    let mut hands = Hands::on(common::scene(), Form::Tablet, (2560, 1600), 2.0);
    let before = hands.main();
    let at = hands.middle("card:main:7");
    hands.double_tap(at, at);
    assert_eq!(hands.main(), before - 1);
    key(&mut hands, "f11");
    painted(&mut hands);
    key(&mut hands, "z");
    hands.wait(3_000);
    assert!(hands.app.zen.deep());
    let tapped = |hands: &mut Hands, fingers: i32, held: i64, gone: f32| {
        let at = |id: i32| (900.0 + 150.0 * id as f32, 800.0);
        (0..fingers).for_each(|id| _ = hands.finger(id, FingerPhase::Down, at(id)));
        hands.clock += held;
        if gone > 0.0 {
            hands.finger(0, FingerPhase::Moved, (at(0).0 - gone, at(0).1));
        }
        (0..fingers).for_each(|id| _ = hands.finger(id, FingerPhase::Up, at(id)));
        hands.wait(1_000);
        (hands.main(), hands.app.zen.phase())
    };
    let deep = |main: usize| (main, ZenPhase::Deep);
    assert_eq!(tapped(&mut hands, 1, 60, 0.0), deep(before - 1), "one finger is the garden's");
    assert_eq!(tapped(&mut hands, 2, 600, 0.0), deep(before - 1), "two resting on it");
    assert_eq!(tapped(&mut hands, 2, 60, 90.0), deep(before - 1), "two going apart");
    assert_eq!(tapped(&mut hands, 2, 60, 0.0), deep(before), "two tapped undo");
    assert!(hands.app.zen.layer.rect_of(0).is_some());
    assert_eq!(tapped(&mut hands, 3, 60, 0.0), deep(before - 1), "three redo");
}

/// Woken by a key, and faded: its corner is there no more, to be read out or pressed unseen. It was for as long as a screen reader
/// listened, over the page that had come back.
#[test]
fn once_it_has_faded_its_corner_is_neither_read_nor_pressed() {
    let mut hands = deep();
    mouse(&mut hands, (SIZE.0 as f32 - 3.0, SIZE.1 as f32 - 3.0));
    hands.wait(200);
    assert!(hands.page.press_at("zen:leave").is_some());
    hands.app.listened = true;
    hands.dispatch(Input::Key("escape", false, false, false));
    hands.wait(3_000);
    assert!(hands.page.press_at("zen:leave").is_none(), "nor pressed");
    assert!(!hands.page.readings().iter().any(|r| r.value == "Leave zen"));
    assert_eq!(ticks(&mut hands, 1_000), 0, "and nothing asks for a frame");
}

/// B966: on a phone the corner cut *Labels* to a letter or two, and with larger letters it and *Groups* were not there.
#[test]
fn the_corner_s_words_are_whole_on_a_phone() {
    let corner = |size: (i32, i32), letters: f32| {
        let mut hands = Hands::on(common::scene(), Form::Phone { tall: size.0 < size.1 }, size, 1.0);
        hands.app.font_scale = letters;
        hands.lay_out();
        key(&mut hands, "f11");
        painted(&mut hands);
        key(&mut hands, "z");
        hands.wait(3_000);
        assert_eq!(hands.app.zen.phase(), ZenPhase::Deep);
        ["leave", "full-screen", "groups", "labels"]
            .map(|of| hands.page.press_at(&format!("zen:{of}")).expect("a word"))
    };
    for letters in [1.0, 1.3] {
        let large = corner((1_600, 900), letters);
        for size in [(360, 640), (411, 914), (800, 360)] {
            let here = corner(size, letters);
            for (at, whole) in here.iter().zip(&large) {
                assert!((at[2] - at[0] - whole[2] + whole[0]).abs() < 1.0, "{size:?}, {letters}: {at:?} of {whole:?}");
                assert!(at[0] >= 0.0 && at[1] >= 0.0 && at[2] <= size.0 as f32 && at[3] <= size.1 as f32, "{at:?}");
            }
        }
    }
}

/// B1187: deep zen on a phone kept the pool's dock on show, whose paper lay over the Extra and the Side Deck. The dock's words go
/// as the rest of the chrome does, and the whole deck floats, whichever stop the dock is at and however large the cards are.
#[test]
fn the_whole_deck_floats_over_a_phone_s_dock() {
    let upright = [PoolStop::Peek, PoolStop::Half, PoolStop::Full]
        .map(|stop| ((411, 914), stop, PhoneCardSize::Overview))
        .into_iter()
        .chain([PoolStop::Half, PoolStop::Full].map(|stop| ((411, 914), stop, PhoneCardSize::Large)))
        .chain([((360, 640), PoolStop::Half, PhoneCardSize::Compact)]);
    let lying = [PhoneCardSize::Overview, PhoneCardSize::Standard].map(|cards| ((800, 360), PoolStop::Half, cards));
    for (size, stop, cards) in upright.chain(lying) {
        let of = format!("{size:?}, {stop:?}, {cards:?}");
        let tall = size.0 < size.1;
        let mut hands = Hands::on(common::scene(), Form::Phone { tall }, size, 1.0);
        hands.app.builder.prefs.dock = stop;
        hands.app.builder.prefs.cards = cards;
        hands.lay_out();
        key(&mut hands, "f11");
        painted(&mut hands);
        hands.wait(1_000);
        // At Deck the dock is its stops alone.
        let mut words = if stop == PoolStop::Peek { Vec::new() } else { vec!["Cards", "Details"] };
        if tall {
            words.extend(["Deck", "Split", "Pool"]);
        }
        let says = |hands: &Hands, word: &str| hands.page.readings().iter().any(|r| r.value == word);
        assert!(words.iter().all(|word| says(&hands, word)), "{of}: before");
        key(&mut hands, "z");
        hands.wait(3_000);
        assert_eq!(hands.app.zen.phase(), ZenPhase::Deep);
        assert_eq!(
            words.iter().filter(|word| says(&hands, word)).collect::<Vec<_>>(),
            Vec::<&&str>::new(),
            "{of}: in zen"
        );

        // Every card is in the window, and there: ink where the paper was.
        let zen = hands.app.zen.layer.clone();
        let homes = zen.homes().iter().map(|(key, _)| key).collect::<Vec<_>>();
        assert_eq!(homes.len(), hands.app.builder.deck.total_cards(), "{of}");
        let info = skia_safe::ImageInfo::new_n32_premul(size, None);
        let mut surface = skia_safe::surfaces::raster(&info, None, None).expect("a surface");
        hands.page.paint(surface.canvas());
        let image = surface.image_snapshot();
        let pixels = image.peek_pixels().expect("pixels");
        let paper = pixels.get_color((2, 2));
        for key in homes {
            let [left, top, right, bottom] = zen.rect_of(key).expect("a card");
            assert!(
                left >= 0.0 && top >= 0.0 && right <= size.0 as f32 && bottom <= size.1 as f32,
                "{of}: {key} at {top}"
            );
            let inked = (1..10).flat_map(|i| (1..10).map(move |j| (i, j))).filter(|(i, j)| {
                let along = |from: f32, to: f32, n: i32| (from + (to - from) * n as f32 / 10.0) as i32;
                pixels.get_color((along(left, right, *i), along(top, bottom, *j))) != paper
            });
            assert!(inked.count() > 40, "{of}: {key} is not to be seen at {left}, {top}");
        }
        // And back, as it was.
        hands.dispatch(Input::Key("escape", false, false, false));
        hands.wait(2_500);
        let gone: Vec<_> = words.iter().filter(|word| !says(&hands, word)).collect();
        assert!(gone.is_empty(), "{of}: {gone:?} are not back");
    }
}

/// B1058: as a phone left deep zen its deck went under the dock's paper at once, in the middle of the window, and under a dock at
/// Pool it was there and gone from one frame to the next. It stands over the dock until it is back at its place, and with no place to
/// come back to it goes as the pool comes.
#[test]
fn a_phone_s_deck_comes_back_from_zen_over_the_dock() {
    let size = (411, 914);
    let seen = |hands: &mut Hands| {
        let info = skia_safe::ImageInfo::new_n32_premul(size, None);
        let mut surface = skia_safe::surfaces::raster(&info, None, None).expect("a surface");
        hands.page.paint(surface.canvas());
        let image = surface.image_snapshot();
        let pixels = image.peek_pixels().expect("pixels");
        // One pixel of every three, each way.
        let all = (0..size.1 / 3).flat_map(|y| (0..size.0 / 3).map(move |x| (x * 3, y * 3)));
        all.map(|at| pixels.get_color(at)).collect::<Vec<_>>()
    };
    let far = |a: &skia_safe::Color, b: &skia_safe::Color| {
        [(a.r(), b.r()), (a.g(), b.g()), (a.b(), b.b())].iter().any(|(a, b)| a.abs_diff(*b) > 40)
    };
    for stop in [PoolStop::Peek, PoolStop::Half, PoolStop::Full] {
        let mut hands = Hands::on(common::scene(), Form::Phone { tall: true }, size, 1.0);
        hands.app.builder.prefs.dock = stop;
        hands.lay_out();
        key(&mut hands, "f11");
        painted(&mut hands);
        hands.wait(1_000);
        let rest = seen(&mut hands);
        let moved = |now: &[skia_safe::Color]| now.iter().zip(&rest).filter(|(a, b)| far(a, b)).count();
        let press = |hands: &mut Hands, key: &str, ms: i64| {
            hands.dispatch(Input::Key(key, false, false, false));
            hands.wait(ms);
            hands.lay_out();
        };
        press(&mut hands, "z", 32);
        let begun = moved(&seen(&mut hands));
        assert!(begun < rest.len() / 50, "{stop:?}: {begun} pixels at once, of {}", rest.len());
        hands.wait(3_000);
        // On its way back, its foot as much as its head.
        press(&mut hands, "escape", 200);
        let zen = hands.app.zen.layer.clone();
        let deep = zen.deep();
        assert!((0.5..0.98).contains(&deep), "{deep}");
        let now = seen(&mut hands);
        // The Side Deck's row stands past the top of the dock at Split and at Pool; the pool's own cards are faint yet.
        let row = &now[525 / 3 * (size.0 / 3) as usize..550 / 3 * (size.0 / 3) as usize];
        let dark = row.iter().filter(|c| c.a() > 0 && c.r().min(c.g()).min(c.b()) < 100).count();
        assert!(dark > row.len() / 4, "{stop:?}: {dark} of {} of its last row are to be seen", row.len());
        if stop != PoolStop::Full {
            continue;
        }
        // And where it has no place to come back to, nothing of it goes at once as it ends.
        while zen.deep() > 0.03 {
            hands.wait(16);
        }
        hands.lay_out();
        let left = moved(&seen(&mut hands));
        assert!(zen.deep() > 0.0 && left < rest.len() / 50, "{stop:?}: {left} pixels at the end, of {}", rest.len());
    }
}
