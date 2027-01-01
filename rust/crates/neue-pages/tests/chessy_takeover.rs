//! Chessy's takeover in the window: its moments held to Kotlin's own (`TakeoverSheetsTest`) over a made-up app of plain boxes;
//! that Skip, Esc and Back work at any moment by mouse, by finger and by key, and nothing beneath hears any of them; that what
//! a person was typing is theirs again after it; that its light is safe on the frames that are drawn; and that nothing of it is
//! left when it ends.
#![cfg(target_os = "linux")]

use neue_pages_common as common;

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use common::answers;
use common::window::Window;
use neue_core::ai::chessy::takeover as film;
use neue_core::audio::takeover_sound;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_kit::fonts::Fonts;
use neue_kit::kit::Kit;
use neue_kit::layout::{Constraints, Modifier, Node, Painter, Rect, measure};
use neue_kit::tokens::{Look, tokens};
use neue_pages::builder::Form;
use neue_pages::chessy::pictures::Pictures;
use neue_pages::chessy::sounds::{Fill, Speaker, Speakers, Stream};
use neue_pages::chessy::stage;
use neue_pages::chessy::takeover::Takeovers;
use neue_pages::desk::{Button, Input, Wheel, WheelSystem};
use neue_pages::fingers::FingerPhase;
use neue_pages::shell::{Ambient, App, Drawn, PageId};
use neue_specimen::picture::{Picture, distance};
use skia_safe::{AlphaType, Canvas, Color, ColorType, ImageInfo, Paint, surfaces};

const SKIP: &str = "chessy:takeover:skip";
const SOUND: &str = "chessy:takeover:sound";
const KEEP: &str = "chessy:takeover:keep";
const BACK: &str = "chessy:takeover:back";

/// Her pictures read, however long that takes.
fn dressed(app: &mut App) {
    app.with(|pictures: &mut Pictures, _| {
        while pictures.here().is_none() {
            pictures.follow();
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    });
}

/// Forty plain boxes, as `TakeoverSheetsTest` draws them.
fn boxes() -> Node {
    let draws = |canvas: &Canvas, r: Rect| {
        for i in 0..40i32 {
            let grey = |by: i32| ((i * by) % 256) as u8;
            let mut paint = Paint::default();
            paint.set_anti_alias(true).set_color(Color::from_rgb(grey(53), grey(97), grey(151)));
            let at = |by: i32, long: i32| ((i * by % 100) as f32 / 100.0 * long as f32).floor();
            let size = (40.0 + (i % 7) as f32 * 12.0, 30.0 + (i % 5) as f32 * 14.0);
            canvas.draw_rect(skia_safe::Rect::from_xywh(at(137, r.width), at(61, r.height), size.0, size.1), &paint);
        }
    };
    Node::space().outside(vec![Modifier::Draw(Painter::unknown(Rc::new(draws))), Modifier::FillMaxSize])
}

/// The takeover at `t` over them, her moods come and gone.
fn moment(app: &mut App, kit: &Kit, size: (i32, i32), t: f32) -> Picture {
    still(app, kit, size, t, 60)
}

/// The same, she and Ai's face `steps` on from where they were.
fn still(app: &mut App, kit: &Kit, size: (i32, i32), t: f32, steps: i64) -> Picture {
    dressed(app);
    app.held::<Pictures>().and_then(Pictures::here).expect("her pictures").as_kotlin_asks();
    painted(app, kit, size, t, steps)
}

/// The same from her pictures as a window draws them, or as they were asked for before.
fn painted(app: &mut App, kit: &Kit, size: (i32, i32), t: f32, steps: i64) -> Picture {
    stage::hold_at(app, t);
    dressed(app);
    let placed = measure(&boxes(), Constraints::fixed(size.0, size.1));
    let drawn = Drawn { placed: &placed, size, density: kit.density };
    for step in 0..steps {
        stage::tick(app, &drawn, 1_000 + step * 17);
    }
    let mut whole = measure(&stage::over(kit, app, boxes(), size), Constraints::fixed(size.0, size.1));
    // As Kotlin's scene has it: Skia rounds a blend otherwise on one of the other order.
    let mut surface = surfaces::raster_n32_premul(size).expect("a surface");
    surface.canvas().clear(kit.colors.paper);
    whole.paint(surface.canvas());
    let info = ImageInfo::new(size, ColorType::RGBA8888, AlphaType::Premul, None);
    let row = size.0 as usize * 4;
    let mut bytes = vec![0; row * size.1 as usize];
    assert!(surface.read_pixels(&info, &mut bytes, row, (0, 0)), "its pixels");
    Picture::new(size.0 as u32, size.1 as u32, bytes).expect("a picture")
}

/// How long until her whole pictures are let go of: one tick is asked for it, and nothing is drawn.
const WHOLE_MS: i64 = 61_000;

/// `NEUE_TAKEOVER=<folder>`: every one of Kotlin's moments in it beside ours, and how far apart they are.
#[test]
fn every_moment_of_kotlins_for_whoever_asks() {
    let Ok(folder) = std::env::var("NEUE_TAKEOVER") else { return };
    let mut window = Window::desk(PageId::Builder);
    for entry in std::fs::read_dir(&folder).expect("the folder").flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let Some(rest) = name.strip_prefix("takeover-").and_then(|n| n.strip_suffix(".png")) else { continue };
        let ours = named(&mut window.hands.app, rest);
        let theirs = Picture::decode(&std::fs::read(entry.path()).expect("a file")).expect("a PNG");
        let (mean, share) = apart(&ours, &theirs, [0, 0, 2_000, 2_000], &[]);
        println!("{rest}: {mean:.3} on average, {:.3} % seen", share * 100.0);
        std::fs::write(format!("{folder}/ours-{rest}.png"), ours.encode().expect("a PNG")).expect("written");
    }
}

/// Kotlin's moments kept as pictures: whose window, in which look, when, and what of them is alive or hers and so is not
/// compared, left, top, right and bottom. Each is grey there in the picture. At 6.6 seconds one of them is a warning's words:
/// they want a tenth of a pixel more than they have, which Compose's own build of Skia lets by and this one does not, so the
/// line breaks a word sooner.
type Kept = (&'static str, &'static [[u32; 4]]);
const KEPT: [Kept; 10] = [
    ("wide-light-6.6", &[[50, 125, 175, 275], [560, 135, 700, 295], [720, 210, 855, 365], [515, 472, 640, 506]]),
    ("wide-light-5.5", &[]),
    ("wide-light-8.7", &[]),
    ("wide-dark-3.4", &[]),
    ("tall-light-3.4", &[]),
    ("wide-light-31.9", &[[20, 125, 310, 280], [310, 80, 640, 450]]),
    ("wide-light-34.5", &[[490, 190, 960, 470]]),
    ("wide-dark-43.8", &[[200, 225, 300, 330], [775, 350, 915, 512]]),
    ("tall-light-34.5", &[[90, 560, 530, 860]]),
    ("tall-light-43.8", &[[30, 430, 120, 540], [330, 930, 520, 1140]]),
];

/// The same moment as `name` says it: `<shape>-<look>-<seconds>`.
fn named(app: &mut App, name: &str) -> Picture {
    let mut parts = name.split('-');
    let (shape, look, t) = (parts.next().expect("a shape"), parts.next().expect("a look"), parts.next());
    let look = if look == "dark" { Look::Dark } else { Look::Light };
    let (size, density) = if shape == "tall" { ((540, 1200), 1.3125) } else { ((960, 600), 1.0) };
    let kit = Kit::new(Fonts::new().expect("the fonts"), *tokens().colors(look, false), density);
    moment(app, &kit, size, t.expect("a moment").parse().expect("seconds"))
}

/// How far apart two pictures are in `part` and out of `blind`: on average, and the share more than 32 levels off.
fn apart(ours: &Picture, theirs: &Picture, [left, top, right, bottom]: [u32; 4], blind: &[[u32; 4]]) -> (f64, f64) {
    let (mut sum, mut seen, mut all) = (0.0, 0.0, 0.0);
    for y in top..bottom.min(ours.height()) {
        for x in left..right.min(ours.width()) {
            if blind.iter().any(|[l, t, r, b]| (*l..*r).contains(&x) && (*t..*b).contains(&y)) {
                continue;
            }
            let most = distance(theirs.rgb(x, y), ours.rgb(x, y));
            sum += f64::from(most);
            seen += f64::from(u8::from(most > 32));
            all += 1.0;
        }
    }
    (sum / f64::max(all, 1.0), seen / f64::max(all, 1.0))
}

/// Where `ours` is not Kotlin's moment `name`, by squares of a hundred pixels, so that blank paper hides nothing; the chaos whole, for
/// the light on her heads moves with Kotlin's own clock there.
fn unlike(name: &str, blind: &[[u32; 4]], ours: &Picture, theirs: &Picture) -> Vec<String> {
    let side = if name == "wide-light-8.7" { 1_200 } else { 100 };
    let squares = (0..10).flat_map(|i| (0..12).map(move |j| (i * side, j * side)));
    squares
        .filter_map(|(left, top)| {
            let (mean, share) = apart(ours, theirs, [left, top, left + side, top + side], blind);
            // The slice's own bounds, stated before its first comparison.
            let past = mean > 1.0 || share > 0.005;
            past.then(|| format!("{name} at {left}, {top}: {mean:.3} on average, {:.3} %", share * 100.0))
        })
        .collect()
}

#[test]
fn its_moments_are_kotlins() {
    // Places in Settings as Kotlin says them (B950).
    neue_pages::places::as_the_studio(true);
    let mut window = Window::desk(PageId::Builder);
    let mut wrong = Vec::new();
    for (name, blind) in KEPT {
        let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/ai");
        let (stem, before) = (folder.join(format!("takeover-{name}")), wrong.len());
        let file = folder.join(format!("takeover-{name}.png"));
        let theirs = std::fs::read(answers::kept(&file)).expect("Kotlin's picture");
        let theirs = Picture::decode(&theirs).expect("a PNG");
        let ours = named(&mut window.hands.app, name);
        if answers::own(&stem) {
            wrong.extend(answers::redrawn_whole(&theirs, &ours).map(|why| format!("{name}: {why}")));
        } else {
            wrong.extend(unlike(name, blind, &ours, &theirs));
        }
        if answers::alone(&file, wrong.len() > before, &ours) {
            wrong.truncate(before);
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Held in the corner she is drawn under half the size, and from pictures made for that: from those for the middle of the window
/// her lines break up.
#[test]
fn in_her_corner_she_is_drawn_from_pictures_of_that_size() {
    // Alone in the middle, and held.
    let bytes = [30.0, 43.8].map(|t| {
        let mut window = Window::desk(PageId::Builder);
        let kit = Kit::new(Fonts::new().expect("the fonts"), *tokens().colors(Look::Light, false), 1.0);
        painted(&mut window.hands.app, &kit, (960, 600), t, 60);
        window.hands.app.held::<Pictures>().and_then(Pictures::here).expect("her pictures").copies().1
    });
    assert!(bytes[1] > 0 && bytes[1] * 3 < bytes[0], "{bytes:?}");
}

/// The takeover begun over `window`, `ms` into it.
fn playing(mut window: Window, ms: i64) -> Window {
    let clock = window.hands.clock;
    stage::take_over(&mut window.hands.app, clock);
    dressed(&mut window.hands.app);
    after(&mut window, ms);
    window
}

/// `ms` gone by with somebody there, and no frame of it drawn but the last.
fn after(window: &mut Window, ms: i64) {
    window.hands.clock += ms;
    window.hands.app.ambient.input(window.hands.clock);
    window.settled();
}

fn on(window: &Window) -> bool {
    window.hands.app.held::<Takeovers>().is_some_and(Takeovers::is_on)
}

fn clock(window: &Window) -> f32 {
    window.hands.app.held::<Takeovers>().map(Takeovers::at).expect("a clock")
}

fn ai(window: &Window) -> (String, String) {
    let ai = &window.hands.app.settings().ai;
    (ai.persona.clone(), ai.takeover.clone())
}

type Way = (&'static str, fn(&mut Window));

#[test]
fn skip_esc_and_back_go_to_the_question_at_any_moment() {
    let ways: [Way; 5] = [
        ("Skip", |window| window.click(SKIP)),
        ("a finger on Skip", |window| window.tap(SKIP)),
        ("Esc", |window| window.key("escape")),
        ("the menu bar's", |window| assert!(window.hands.dispatch(Input::Chosen(DeskAction::Dismiss)).handled)),
        ("Back", |window| {
            assert!(window.hands.shell.may_go_back(&window.hands.app));
            assert!(window.hands.shell.back(&mut window.hands.app));
        }),
    ];
    let mut window = Window::desk(PageId::Builder);
    for ms in [0, 3_000, 8_800, 9_100, 20_000, 31_900, 35_900] {
        for (name, way) in ways {
            window = playing(window, ms);
            assert!(window.has(SKIP));
            way(&mut window);
            window.settled();
            assert!(on(&window) && clock(&window) >= film::AI_ON && !window.has(SKIP), "{name} at {ms}");
            assert!(clock(&window) < film::AI_ON + 2.0, "{name} at {ms}: {}", clock(&window));
        }
    }
}

#[test]
fn the_question_is_answered_by_its_words_or_as_it_was_and_nothing_is_left() {
    let as_it_was: [Way; 2] = [
        ("Esc", |window| window.key("escape")),
        ("Back", |window| assert!(window.hands.shell.back(&mut window.hands.app))),
    ];
    let mut answers: Vec<(&str, &str, Way)> = vec![
        ("ai", "chessy", ("Keep", |window| window.click(KEEP))),
        ("chessy", "ai", ("Switch back", |window| window.tap(BACK))),
    ];
    answers.extend(as_it_was.iter().flat_map(|way| [("ai", "ai", *way), ("chessy", "chessy", *way)]));
    for (before, then, (name, way)) in answers {
        let mut window = Window::desk(PageId::Builder);
        window.hands.app.update_settings(|s| s.ai.persona = before.to_string());
        let deck = window.hands.app.builder.deck.clone();
        let mut window = playing(window, 43_900);
        way(&mut window);
        window.settled();
        assert!(!on(&window) && !window.has(KEEP) && !window.has(SOUND), "{name}");
        assert_eq!(ai(&window), (then.to_string(), "seen".to_string()), "{name}");
        assert_eq!(window.hands.app.builder.deck, deck);
        window.hands.wait(WHOLE_MS);
        assert_eq!(window.hands.shell.wakes(&window.hands.app, window.hands.clock), None, "{name}");
    }
}

#[test]
fn an_answer_waits_until_it_is_shown() {
    let mut window = playing(Window::desk(PageId::Builder), 40_000);
    window.click(KEEP);
    assert!(on(&window), "it is not to be pressed before it is there to read");
    assert_eq!(ai(&window), ("ai".to_string(), "none".to_string()));
}

#[test]
fn nothing_beneath_hears_a_hand_or_a_key() {
    let window = Window::desk(PageId::Builder);
    let before = (window.hands.app.builder.deck.clone(), window.hands.app.settings().clone());
    let mut window = playing(window, 7_000);
    let scrolled = window.hands.app.scrolls.clone();
    for at in [(300.0, 400.0), (960.0, 500.0), (1_700.0, 600.0)] {
        for button in [Button::Primary, Button::Secondary] {
            window.click_at(at, button);
        }
        window.hands.dispatch(Input::Wheel(Wheel {
            notches: 3.0,
            shift: false,
            system: WheelSystem::Windows,
            lines: 3.0,
        }));
        window.hands.tap(at);
        window.hands.drag(at, (at.0 + 300.0, at.1 + 40.0), 8);
        // Two fingers tapped together undo, and three redo.
        window.hands.finger(0, FingerPhase::Down, at);
        window.hands.finger(1, FingerPhase::Down, (at.0 + 60.0, at.1));
        window.hands.finger(1, FingerPhase::Up, (at.0 + 60.0, at.1));
        window.hands.finger(0, FingerPhase::Up, at);
    }
    for key in ["slash", "delete", "backspace", "f11", "s", "g", "left", "enter", "z"] {
        window.key(key);
        window.alt(key);
        window.hands.dispatch(Input::Key(key, true, false, false));
        window.hands.dispatch(Input::Key(key, true, true, false));
    }
    window.typed("never");
    window.hands.dispatch(Input::Query("never"));
    window.hands.dispatch(Input::Chosen(DeskAction::Palette));
    let app = &window.hands.app;
    assert!(on(&window) && app.menu.is_none() && app.palette.is_none() && !app.dialog_open());
    assert!(app.builder.carry.is_none() && app.desk.viewing.is_none() && !app.immersive());
    assert_eq!((app.builder.deck.clone(), app.settings().clone()), before);
    assert_eq!(app.scrolls, scrolled);
    assert_eq!((window.hands.shell.page(), app.builder.query.as_str()), (PageId::Builder, ""));
}

#[test]
fn what_a_hand_held_as_she_broke_in_is_let_go_of_and_not_kept() {
    let mut window = Window::desk(PageId::Builder);
    let from = window.hands.middle("card:main:0");
    window.point(from);
    window.hands.dispatch(Input::Pressed(from.0, from.1, Button::Primary, false));
    for i in 1..=8 {
        window.hands.clock += 16;
        window.point((from.0 + i as f32 * 12.0, from.1));
    }
    assert!(window.hands.app.builder.carry.is_some(), "a card is carried");
    let mut window = playing(window, 5_000);
    window.hands.dispatch(Input::Released(from.0, from.1, Button::Primary));
    assert!(window.hands.app.builder.carry.is_none(), "it is put down");
    window.key("escape");
    after(&mut window, 7_000);
    window.key("escape");
    window.settled();
    assert!(!on(&window));
    window.point((from.0 + 200.0, from.1));
    assert!(window.hands.app.builder.carry.is_none());
}

/// Five answers of Ai's, the last at the window's clock.
fn answers(window: &mut Window, n: i32) {
    for _ in 0..n {
        let clock = window.hands.clock;
        stage::answered(&mut window.hands.app, clock);
    }
}

#[test]
fn what_was_being_typed_as_she_broke_in_is_there_with_its_caret_when_she_is_done() {
    // B164: by itself, after the fifth answer, with the caret inside the words.
    let mut window = Window::desk(PageId::Format);
    window.click("format:name");
    window.key("end");
    window.typed("ab");
    window.key("left");
    let typed = window.hands.shell.field(&window.hands.app).expect("a field").to_string();
    answers(&mut window, 5);
    window.hands.wait(1_600);
    assert!(on(&window), "with no question first");
    assert_eq!(window.hands.shell.field(&window.hands.app), None, "no field has the keys meanwhile");
    for key in ["z", "backspace", "left", "home"] {
        window.key(key);
    }
    window.typed("lost");
    window.key("escape");
    after(&mut window, 7_000);
    window.click(KEEP);
    window.settled();
    assert_eq!(window.hands.shell.field(&window.hands.app), Some(typed.as_str()));
    window.typed("x");
    let now = window.hands.shell.field(&window.hands.app).expect("a field").to_string();
    assert_eq!(now, format!("{}axb", typed.strip_suffix("ab").expect("its end")), "at its caret");
}

#[test]
fn a_finger_s_keyboard_goes_down_and_stays_down_and_the_words_are_kept() {
    let mut window = Window::phone(PageId::Builder);
    window.hands.app.builder.search_focused = true;
    window.hands.lay_out();
    window.hands.dispatch(Input::Query("a word"));
    assert_eq!(window.hands.shell.field(&window.hands.app), Some("a word"));
    let mut window = playing(window, 100);
    assert_eq!(window.hands.shell.field(&window.hands.app), None);
    window.tap(SKIP);
    after(&mut window, 7_000);
    window.tap(KEEP);
    window.settled();
    assert!(!on(&window));
    assert_eq!(window.hands.shell.field(&window.hands.app), None, "it does not come up again");
    assert_eq!(window.hands.app.builder.query, "a word");
}

#[test]
fn she_breaks_in_a_moment_after_the_fifth_answer_once_and_never_on_one_being_given() {
    let mut window = Window::desk(PageId::Builder);
    answers(&mut window, 4);
    window.hands.wait(5_000);
    assert!(!on(&window));
    answers(&mut window, 1);
    assert_eq!(window.hands.app.settings().ai.uses, 5);
    window.hands.wait(1_499);
    assert!(!on(&window), "the answer is there to be read first");
    // Something more is asked before she comes: she waits for the end of it.
    stage::asked(&mut window.hands.app);
    window.hands.wait(5_000);
    assert!(!on(&window));
    answers(&mut window, 1);
    window.hands.wait(1_501);
    assert!(on(&window));
    window.key("escape");
    after(&mut window, 7_000);
    window.key("escape");
    answers(&mut window, 9);
    window.hands.wait(5_000);
    assert!(!on(&window), "once is enough");

    let mut without = Window::desk(PageId::Builder);
    without.hands.app.update_settings(|s| s.ai.enabled = false);
    answers(&mut without, 9);
    without.hands.wait(5_000);
    assert!(!on(&without));
}

/// Nothing of the window's is due, and an hour changes nothing.
fn sleeps(window: &mut Window) {
    assert_eq!(window.hands.shell.wakes(&window.hands.app, window.hands.clock), None);
    window.hands.wait(3_600_000);
    assert!(!on(window), "nobody would have seen her");
    assert_eq!(window.hands.shell.wakes(&window.hands.app, window.hands.clock), None);
}

/// Somebody touches the window, and she comes once they have had a moment, not at the touch.
fn back_to_her(window: &mut Window) {
    window.hands.app.ambient.input(window.hands.clock);
    assert!(!window.hands.dispatch(Input::Tick).redraw && !on(window), "their press is their own");
    window.hands.wait(1_000);
    window.hands.app.ambient.input(window.hands.clock);
    window.hands.wait(499);
    assert!(!on(window));
    window.hands.wait(2);
    assert!(on(window), "counted from the first touch, whatever they do after it");
}

#[test]
fn she_waits_until_somebody_is_there_to_see_her() {
    // IMPROVEMENTS 56. The window left alone, minimised, and another window looked at, before the answer and after it.
    for leaves in [Ambient::rest, Ambient::gone] {
        for late in [false, true] {
            let mut window = Window::desk(PageId::Builder);
            if late {
                answers(&mut window, 5);
                window.hands.wait(1_000);
            }
            leaves(&mut window.hands.app.ambient);
            if !late {
                answers(&mut window, 5);
            }
            sleeps(&mut window);
            back_to_her(&mut window);
        }
    }
    let mut window = Window::desk(PageId::Builder);
    window.hands.app.ambient.input(window.hands.clock);
    window.hands.clock += 59_000;
    answers(&mut window, 5);
    sleeps(&mut window);
    back_to_her(&mut window);
}

#[test]
fn who_asked_and_went_away_misses_nothing_and_who_comes_back_to_ask_is_not_interrupted() {
    // An answer of four minutes, its question the last that was touched.
    let mut window = Window::desk(PageId::Builder);
    window.hands.app.ambient.input(window.hands.clock);
    window.hands.wait(240_000);
    answers(&mut window, 5);
    sleeps(&mut window);
    back_to_her(&mut window);

    let mut window = Window::desk(PageId::Builder);
    window.hands.app.ambient.gone();
    answers(&mut window, 5);
    sleeps(&mut window);
    window.hands.app.ambient.input(window.hands.clock);
    stage::asked(&mut window.hands.app);
    window.hands.wait(5_000);
    assert!(!on(&window), "what they ask comes first");
    answers(&mut window, 1);
    window.hands.wait(1_501);
    assert!(on(&window), "and its answer brings her");
}

#[test]
fn on_a_phone_the_chat_makes_way_and_is_back_with_ai() {
    let opened = |mut window: Window| {
        window.hands.app.update_settings(|s| s.ai.panel_open = true);
        window
    };
    let open = |window: &Window| window.hands.app.settings().ai.panel_open;
    // Seen through to Ai's own return, and skipped to it.
    for skips in [false, true] {
        let mut window = playing(opened(Window::phone(PageId::Decks)), 100);
        assert_eq!(window.hands.shell.page(), PageId::Builder);
        assert!(!open(&window), "put away, and kept so as Kotlin keeps it");
        assert_eq!(ai(&window).1, "none", "closed here, it has not been seen");
        if skips {
            window.tap(SKIP);
            window.settled();
        } else {
            after(&mut window, 35_900);
            assert!(!open(&window), "not before Ai is");
            after(&mut window, 200);
        }
        assert!(open(&window), "skipped: {skips}");
        after(&mut window, 9_000);
        window.tap(KEEP);
        window.settled();
        assert!(open(&window) && !on(&window));
    }
    // A chat that was shut stays shut, and a desk's never moves.
    let mut shut = playing(Window::phone(PageId::Decks), 100);
    assert_eq!(shut.hands.shell.page(), PageId::Decks);
    after(&mut shut, 36_500);
    assert!(!open(&shut));
    let desk = playing(opened(Window::desk(PageId::Decks)), 100);
    assert!(open(&desk) && desk.hands.shell.page() == PageId::Decks);
}

/// `TakeoverRestTest`: up to its end it draws every frame, and from there the question waits with nothing asked for.
#[test]
fn the_question_waits_without_asking_for_frames() {
    let mut window = playing(Window::desk(PageId::Builder), 43_000);
    let mut frames = 0;
    let until = window.hands.clock + 500;
    while window.hands.clock < until {
        let at = window.hands.shell.wakes(&window.hands.app, window.hands.clock).expect("it plays");
        assert!(at > window.hands.clock, "never the same moment twice");
        window.hands.clock = at;
        assert!(window.hands.dispatch(Input::Tick).redraw);
        frames += 1;
    }
    assert!((28..=31).contains(&frames), "sixty a second and no more: {frames} in half of one");
    window.hands.wait(1_000);
    assert_eq!(clock(&window).to_bits(), film::END.to_bits());
    // Nobody there: the faces settle, and then nothing at all is asked for.
    window.hands.app.ambient.rest();
    window.hands.wait(WHOLE_MS);
    assert_eq!(window.hands.shell.wakes(&window.hands.app, window.hands.clock), None);
    assert!(on(&window), "the question still waits");
    window.hands.clock += 8 * 3_600_000;
    window.click(KEEP);
    window.settled();
    assert!(!on(&window), "and is answered in the morning");
}

/// A speaker that keeps what it was asked for: each stream's first sounds, and how many were stopped.
#[derive(Default)]
struct Heard {
    begun: Vec<Vec<i16>>,
    stopped: usize,
}

struct Tape(Rc<RefCell<Heard>>);

impl Speaker for Tape {
    fn stream(&self, rate: u32, mut fill: Fill) -> Box<dyn Stream> {
        assert_eq!(rate, 32_000);
        let mut first = vec![0; 512];
        fill(&mut first);
        self.0.borrow_mut().begun.push(first);
        Box::new(Tape(self.0.clone()))
    }
}

impl Stream for Tape {
    fn stop(&self) {
        self.0.borrow_mut().stopped += 1;
    }

    fn heard(&self) -> Option<i64> {
        None
    }
}

#[test]
fn it_is_heard_from_where_its_clock_is_and_only_in_the_window_in_front() {
    let tape = Rc::new(RefCell::new(Heard::default()));
    let mut window = Window::desk(PageId::Builder);
    let speaker = Tape(tape.clone());
    window.hands.app.with(|speakers: &mut Speakers, _| speakers.0 = Some(Rc::new(speaker)));
    let counts = || (tape.borrow().begun.len(), tape.borrow().stopped);
    let mut window = playing(window, 0);
    // It is made on its own thread, and the picture does not wait for it.
    for _ in 0..3_000 {
        window.hands.dispatch(Input::Tick);
        if counts().0 > 0 {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    assert_eq!(counts(), (1, 0));
    window.click(SOUND);
    window.settled();
    assert_eq!(counts(), (1, 1), "off");
    assert!(!window.hands.app.settings().ai.takeover_sound);
    window.click(SOUND);
    window.settled();
    assert_eq!(counts(), (2, 1));
    window.hands.app.ambient.rest();
    window.hands.clock += 17;
    window.hands.dispatch(Input::Tick);
    assert_eq!(counts(), (2, 2), "another window is in front");
    after(&mut window, 17);
    assert_eq!(counts(), (3, 2));
    let at = clock(&window);
    let whole = takeover_sound::render(takeover_sound::RATE, 7, &[]);
    let from = takeover_sound::sample_at(at, takeover_sound::RATE);
    assert_eq!(tape.borrow().begun[2], whole[from..from + 512], "from where the clock is");
    window.key("escape");
    after(&mut window, 17);
    assert_eq!(counts(), (4, 3), "a skip goes on from Ai's question");
    after(&mut window, 9_000);
    assert_eq!(counts(), (4, 4), "over");

    // Closed in the middle, it is stopped with the window.
    let clock = window.hands.clock;
    stage::take_over(&mut window.hands.app, clock);
    drop(window);
    assert_eq!(counts().0, counts().1);
}

/// The parts of the window its light is watched in, across and down.
const PARTS: (usize, usize) = (16, 10);

/// The relative luminance of each part of a picture, as the web's accessibility guideline has it.
fn light(picture: &Picture) -> Vec<f32> {
    let (across, down) = PARTS;
    let (wide, high) = (picture.width() / across as u32, picture.height() / down as u32);
    let line = |v: u8| {
        let v = f32::from(v) / 255.0;
        if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
    };
    let of = |part: usize| {
        let (left, top) = ((part % across) as u32 * wide, (part / across) as u32 * high);
        let points = (0..high).step_by(2).flat_map(|y| (0..wide).step_by(2).map(move |x| (left + x, top + y)));
        let lit = points.clone().map(|(x, y)| {
            let [r, g, b] = picture.rgb(x, y);
            0.2126 * line(r) + 0.7152 * line(g) + 0.0722 * line(b)
        });
        lit.sum::<f32>() / points.count() as f32
    };
    (0..across * down).map(of).collect()
}

/// When a part of the window turned from lighter to darker or back by a tenth, the darker of the two under eight tenths: half
/// a flash each.
#[derive(Default)]
struct Turns {
    from: Option<f32>,
    rising: Option<bool>,
    at: Vec<f32>,
}

impl Turns {
    fn see(&mut self, t: f32, now: f32) {
        let from = *self.from.get_or_insert(now);
        let rises = now > from;
        if self.rising == Some(rises) {
            // Further the same way: the turn is from here.
            self.from = Some(now);
        } else if (now - from).abs() >= 0.1 && now.min(from) < 0.8 {
            self.at.push(t);
            (self.from, self.rising) = (Some(now), Some(rises));
        }
    }

    /// The most whole flashes in any second.
    fn most(&self) -> usize {
        self.at.iter().map(|from| self.within(*from)).max().unwrap_or_default()
    }

    /// Those in the second from `from`.
    fn within(&self, from: f32) -> usize {
        self.at.iter().filter(|t| (from..from + 1.0).contains(*t)).count() / 2
    }
}

#[test]
fn no_quarter_of_the_window_flashes_more_than_three_times_in_a_second() {
    // Over a white app and a black one, thirty frames a second, as they are drawn.
    for look in [Look::Light, Look::Dark] {
        let mut window = Window::desk(PageId::Builder);
        let app = &mut window.hands.app;
        let kit = Kit::new(Fonts::new().expect("the fonts"), *tokens().colors(look, false), 0.4);
        let size = (384, 240);
        stage::hold_at(app, 0.0);
        dressed(app);
        let mut turns: Vec<Turns> = (0..PARTS.0 * PARTS.1).map(|_| Turns::default()).collect();
        let mut frame = 0i16;
        while f32::from(frame) / 30.0 <= film::END {
            let t = f32::from(frame) / 30.0;
            for (part, now) in turns.iter_mut().zip(light(&still(app, &kit, size, t, 1))) {
                part.see(t, now);
            }
            frame += 1;
        }
        let worst = turns.iter().map(Turns::most).max().unwrap_or_default();
        let over = turns.iter().filter(|part| part.most() > 3).count();
        println!("{look:?}: at worst {worst} flashes in a second, {over} of {} parts over three", turns.len());
        for (i, part) in turns.iter().enumerate().filter(|(_, part)| part.most() > 3) {
            let from = part.at.iter().find(|from| part.within(**from) > 3);
            println!("  {}, {} from {from:?}", i % PARTS.0, i / PARTS.0);
        }
        assert!(over * 4 < turns.len(), "{look:?}: {over} of {} parts of the window", turns.len());
    }
}

/// `NEUE_SHOTS_OUT=<folder>`: the takeover over the builder on every window, for somebody to look at.
#[test]
fn it_is_drawn_over_the_builder_for_whoever_asks() {
    let Ok(folder) = std::env::var("NEUE_SHOTS_OUT") else { return };
    let windows = [
        ("desk", Form::Desk, (1920, 1080), 1.0, Look::Light),
        ("material", Form::Desk, (1920, 1080), 1.0, Look::Material),
        ("tablet", Form::Tablet, (2560, 1600), 2.0, Look::Dark),
        ("phone", Form::Phone { tall: true }, (1080, 2400), 2.625, Look::Light),
        ("lying", Form::Phone { tall: false }, (2400, 1080), 2.625, Look::Light),
    ];
    for (name, form, size, density, look) in windows {
        let mut window = Window::over(form, size, density, PageId::Builder);
        window.hands.kit.colors = *tokens().colors(look, false);
        for ms in [7_400, 20_000, 33_000, 43_700] {
            window = playing(window, ms);
            window.hands.wait(300);
            let began = std::time::Instant::now();
            window.hands.lay_out();
            let laid = began.elapsed();
            let mut surface = surfaces::raster_n32_premul(size).expect("a surface");
            surface.canvas().clear(window.hands.kit.colors.paper);
            window.hands.page.paint(surface.canvas());
            println!("{name} at {ms}: {laid:?} to lay out, {:?} in all", began.elapsed());
            let png = surface.image_snapshot().encode(None, skia_safe::EncodedImageFormat::PNG, 100).expect("a PNG");
            std::fs::write(format!("{folder}/takeover-{name}-{ms}.png"), png.as_bytes()).expect("written");
        }
    }
}
