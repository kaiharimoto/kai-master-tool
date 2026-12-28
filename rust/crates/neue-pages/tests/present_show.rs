//! A presentation shown and its hands: the slides over the window, what moves on them and when it rests, and the presenter's view
//! with the slides in a window of their own.

use neue_pages_common as common;

use std::time::{Duration, Instant};

use common::window::Window;
use neue_core::model::card::{BanStatus, Card};
use neue_core::present::present_model::{Anim, Element, Para, RunStyle, Slide, Transition};
use neue_core::search::card_index::CardIndex;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};
use neue_pages::fingers::FingerPhase;
use neue_pages::present::holder::Presentations;
use neue_pages::present::show::{Blank, Playing};
use neue_pages::shell::{Drawn, PageId, Pointer};

/// Where `NEUE_SHOTS` names a folder, the window as it stands is written there, and the slides beside it.
fn seen(window: &Window, name: &str) {
    let Ok(dir) = std::env::var("NEUE_SHOTS") else { return };
    let write = |name: &str, size: (i32, i32), pixels: &[u8]| {
        let info = skia_safe::ImageInfo::new(size, skia_safe::ColorType::RGBA8888, skia_safe::AlphaType::Premul, None);
        let data = skia_safe::Data::new_copy(pixels);
        let image = skia_safe::images::raster_from_data(&info, data, size.0 as usize * 4).expect("a picture");
        let png = image.encode(None, skia_safe::EncodedImageFormat::PNG, None).expect("a png");
        std::fs::write(format!("{dir}/{name}.png"), png.as_bytes()).expect("written");
    };
    write(name, window.hands.size, &window.picture());
    if window.hands.shell.beside(&window.hands.app).is_some() {
        write(&format!("{name}-slides"), BESIDE, &slides(window));
    }
}

fn present(window: &Window) -> &Presentations {
    window.hands.app.held::<Presentations>().expect("Present")
}

fn playing(window: &Window) -> &Playing {
    present(window).playing.as_ref().expect("a show")
}

fn at(window: &Window) -> (i32, i32) {
    let cursor = playing(window).cursor;
    (cursor.slide, cursor.step)
}

fn waited(window: &mut Window) {
    let until = Instant::now() + Duration::from_secs(20);
    loop {
        window.hands.app.follow_rules();
        window.settled();
        let present = present(window);
        if present.loaded && present.job.is_none() && present.made.is_none() {
            break;
        }
        assert!(Instant::now() < until, "Present never ended what it was at");
        std::thread::sleep(Duration::from_millis(5));
    }
    window.settled();
}

fn words(id: &str, said: &str, (x, y): (f32, f32)) -> Element {
    let paras = vec![Para::of(said, RunStyle::new(), Para::ALIGN_LEFT)];
    Element { paras, ..Element::placed(id, Element::TEXT, x, y, 700.0, 160.0) }
}

/// Five slides, the fourth hidden: words with one build of a second, words that push in, a slide the first links to that morphs,
/// and an end.
fn talk() -> Vec<Slide> {
    let by = |kind: &str| Transition { kind: kind.into(), duration_ms: 500, ..Transition::new() };
    let fade = Anim { duration_ms: 1_000, ..Anim::new("a") };
    let built = Element { animations: vec![fade], ..words("b", "Then this", (200.0, 500.0)) };
    let link = Element { link: Some("three".into()), ..words("l", "To three", (1_100.0, 800.0)) };
    let slide = |id: &str, elements: Vec<Element>, kind: &str| Slide {
        title: format!("Slide {id}"),
        elements,
        transition: by(kind),
        ..Slide::new(id)
    };
    vec![
        Slide {
            notes: "Say hello.\n---\nSay it again.".into(),
            section: Some("Opening".into()),
            ..slide("one", vec![words("t", "Hello", (200.0, 200.0)), built, link], Transition::NONE)
        },
        slide("two", vec![words("t", "Hello", (900.0, 600.0))], Transition::PUSH),
        Slide {
            section: Some("Middle".into()),
            ..slide("three", vec![words("t", "Hello", (200.0, 200.0))], Transition::MORPH)
        },
        Slide { hidden: true, ..slide("four", Vec::new(), Transition::FADE) },
        slide("five", vec![words("z", "The end", (200.0, 200.0))], Transition::ZOOM),
    ]
}

/// The talk open in the editor.
fn made(form: Form, size: (i32, i32), density: f32) -> Window {
    let mut window = Window::over(form, size, density, PageId::Present);
    waited(&mut window);
    window.click("present:new");
    window.click("presentnew:blank");
    window.hands.app.with(|present: &mut Presentations, _| {
        present.edit("Test", None, |mut p, _| {
            p.slides = talk();
            p
        });
        present.seal();
        present.turn_to(Some("one"));
    });
    window.settled();
    window
}

fn shown() -> Window {
    let mut window = made(Form::Desk, (1920, 1080), 1.0);
    window.key("f5");
    assert_eq!(at(&window), (0, 0));
    window
}

/// When the window next wakes, from now.
fn wakes(window: &Window) -> Option<i64> {
    window.hands.shell.wakes(&window.hands.app, window.hands.clock).map(|at| (at - window.hands.clock).max(0))
}

fn click(window: &mut Window, button: Button) {
    window.click_at((900.0, 100.0), button);
}

#[test]
fn a_show_has_the_whole_window_and_gives_it_back() {
    let mut window = made(Form::Desk, (1920, 1080), 1.0);
    assert!(!window.hands.app.immersive());
    window.key("f5");
    assert!(window.hands.app.immersive() && window.said().is_empty(), "{:?}", window.said());
    window.key("end");
    assert_eq!(at(&window), (4, 0));
    window.key("escape");
    assert!(present(&window).playing.is_none() && !window.hands.app.immersive());
    assert_eq!(present(&window).slide().map(|slide| slide.id.as_str()), Some("five"), "where it ended is in view");
    assert!(present(&window).open().is_some(), "and the editor is still there");
}

#[test]
fn a_window_that_was_full_stays_full() {
    let mut window = made(Form::Desk, (1920, 1080), 1.0);
    window.key("f11");
    assert!(window.hands.app.immersive());
    window.key("f5");
    window.key("escape");
    assert!(window.hands.app.immersive() && present(&window).playing.is_none());
}

#[test]
fn clicks_and_keys_move_it_on_and_back_past_what_is_hidden() {
    let mut window = shown();
    click(&mut window, Button::Primary);
    assert_eq!(at(&window), (0, 1), "its build first");
    click(&mut window, Button::Primary);
    assert_eq!(at(&window), (1, 0));
    click(&mut window, Button::Secondary);
    assert_eq!(at(&window), (0, 1), "back to the slide with its build done");
    for key in ["right", "space", "pagedown", "enter"] {
        window.key(key);
    }
    assert_eq!(at(&window), (4, 0), "the hidden slide is passed by, and the end stays the end");
    window.key("left");
    assert_eq!(at(&window), (2, 0));
    window.key("home");
    assert_eq!(at(&window), (0, 0));
}

#[test]
fn a_link_goes_to_its_slide() {
    let mut window = shown();
    window.click_at((1_200.0, 850.0), Button::Primary);
    assert_eq!(at(&window), (2, 0));
    window.key("home");
    window.click_at((1_200.0, 850.0), Button::Secondary);
    assert_eq!(at(&window), (0, 0), "a right-click only goes back");
}

#[test]
fn nothing_is_drawn_again_while_nothing_moves() {
    let mut window = shown();
    window.hands.wait(3_000);
    assert_eq!(wakes(&window), None, "at rest");
    assert_eq!(window.hands.shell.wears(&window.hands.app), Pointer::Hidden, "nor is the pointer over it");
    let before = window.picture();
    window.hands.wait(60_000);
    window.key("right");
    let begun = window.picture();
    assert!(before == begun, "a build begins from nothing, however long the slide stood");
    assert!(wakes(&window).is_some_and(|ms| ms < 20));
    window.hands.wait(500);
    let half = window.picture();
    window.hands.wait(3_000);
    let done = window.picture();
    assert!(half != before && half != done && done != before);
    assert_eq!(wakes(&window), None);
    window.point((500.0, 500.0));
    assert_eq!(window.hands.shell.wears(&window.hands.app), Pointer::Triangle, "a move brings the pointer back");
    assert_eq!(wakes(&window), Some(2_001), "until it has rested");
}

/// The window's middle row of pixels where the words of a slide stand, dark ones counted by the half they are in.
#[test]
fn a_slide_pushed_in_is_between_the_two_on_its_way() {
    let mut window = shown();
    window.key("right");
    window.hands.wait(3_000);
    let first = window.picture();
    window.key("right");
    window.hands.wait(210);
    assert!((playing(&window).arrived(window.hands.app.time) - 0.5).abs() < 0.2);
    let way = window.picture();
    window.hands.wait(2_000);
    let second = window.picture();
    assert!(way != first && way != second && first != second);
    // Back again, what arrives has its builds done.
    window.key("left");
    window.hands.wait(2_000);
    let back = window.picture() == first;
    assert!(back, "the slide as it was left");
}

#[test]
fn a_morph_carries_what_both_slides_have() {
    let mut window = shown();
    window.hands.app.with(|present: &mut Presentations, app| {
        let time = app.time;
        present.playing.as_mut().expect("a show").go_to(1, time);
    });
    window.hands.wait(2_000);
    let dark = |window: &Window, area: [i32; 4]| {
        // The slide's ground is as light as any of it; what is darker is the words.
        window.darkest_of(area)
    };
    let (from, to) = ([900, 600, 1_250, 760], [200, 200, 550, 360]);
    let paper = dark(&window, to);
    let ink = dark(&window, from);
    assert_ne!(ink, paper, "the words stand where the second slide has them");
    window.key("right");
    window.hands.wait(210);
    let middle = [560, 410, 900, 560];
    assert_ne!(dark(&window, middle), paper, "half way there");
    window.hands.wait(2_000);
    assert_eq!((dark(&window, middle), dark(&window, from)), (paper, paper));
    assert_eq!(dark(&window, to), ink);
}

#[test]
fn a_blank_screen_and_the_notes_come_and_go() {
    let mut window = shown();
    window.key("b");
    assert_eq!(playing(&window).blank, Some(Blank::Black));
    assert!(window.picture().chunks(4).all(|px| px[..3] == [0, 0, 0]));
    window.key("w");
    assert!(window.picture().chunks(4).all(|px| px[..3] == [255, 255, 255]));
    window.key("right");
    assert_eq!((playing(&window).blank, at(&window)), (None, (0, 0)), "the move is spent on it");
    window.key("s");
    assert!(
        window.says("Slide 1 of 5") && window.says("Say hello.") && window.mentions("a screen recording shows these")
    );
    assert!(window.says("0:00"));
    seen(&window, "notes");
    window.hands.wait(61_500);
    assert!(window.says("1:01"), "{:?}", window.said());
    let panel = window.hands.page.presses().first().map(|(_, r)| *r).expect("the panel is in the way of a press");
    window.click_at((panel[0] + 30.0, panel[1] + 30.0), Button::Primary);
    assert_eq!(at(&window), (0, 0), "a press on the notes is not one on the slide");
    window.key("right");
    assert!(window.says("Say it again."));
    window.key("right");
    assert!(window.says("No notes on this slide.") && window.says("Next: Slide three"), "{:?}", window.said());
}

#[test]
fn the_pen_draws_on_its_slide_and_the_laser_points() {
    let mut window = shown();
    window.key("e");
    window.hands.dispatch(Input::Pressed(300.0, 300.0, Button::Primary, false));
    window.point((400.0, 320.0));
    window.point((500.0, 300.0));
    window.hands.dispatch(Input::Released(500.0, 300.0, Button::Primary));
    window.point((700.0, 700.0));
    assert_eq!(playing(&window).ink, [[(300.0, 300.0), (400.0, 320.0), (500.0, 300.0)]]);
    assert_eq!(at(&window), (0, 0), "a stroke is not a click");
    window.hands.dispatch(Input::Key("e", false, true, false));
    assert!(playing(&window).ink.is_empty());
    window.key("l");
    assert!(playing(&window).laser && !playing(&window).pen);
    window.point((960.0, 540.0));
    assert_eq!(playing(&window).laser_at, Some((960.0, 540.0)));
    assert_eq!(window.hands.shell.wears(&window.hands.app), Pointer::System);
    window.hands.wait(10_000);
    assert_eq!(wakes(&window), None, "a laser held still asks for nothing");
    window.hands.dispatch(Input::Left);
    assert_eq!(playing(&window).laser_at, None);
    window.key("e");
    window.hands.dispatch(Input::Pressed(300.0, 300.0, Button::Primary, false));
    window.hands.dispatch(Input::Released(300.0, 300.0, Button::Primary));
    window.key("right");
    assert_eq!(playing(&window).ink.len(), 1, "a build keeps the drawing");
    window.key("right");
    assert!(playing(&window).ink.is_empty(), "and another slide begins without one");
}

#[test]
fn a_finger_goes_on_from_the_right_half_back_from_the_left_and_points_while_held() {
    let mut window = made(Form::Tablet, (2560, 1600), 2.0);
    window.key("f5");
    let tap = |window: &mut Window, at: (f32, f32)| {
        window.hands.finger(1, FingerPhase::Down, at);
        window.hands.clock += 60;
        window.hands.finger(1, FingerPhase::Up, at);
        window.hands.clock += 500;
    };
    tap(&mut window, (2_000.0, 500.0));
    tap(&mut window, (2_000.0, 500.0));
    assert_eq!(at(&window), (1, 0));
    tap(&mut window, (300.0, 500.0));
    assert_eq!(at(&window), (0, 1));
    window.hands.finger(1, FingerPhase::Down, (1_280.0, 800.0));
    window.hands.clock += 500;
    window.hands.finger(1, FingerPhase::Moved, (1_282.0, 800.0));
    assert!(playing(&window).laser && playing(&window).laser_at.is_some());
    window.hands.finger(1, FingerPhase::Up, (1_282.0, 800.0));
    assert!(!playing(&window).laser);
    assert_eq!(at(&window), (0, 1), "a hold is not a tap");
    // The halves meet in the middle.
    tap(&mut window, (1_300.0, 500.0));
    assert_eq!(at(&window), (1, 0));
    tap(&mut window, (1_260.0, 500.0));
    assert_eq!(at(&window), (0, 1));
}

#[test]
fn another_page_turned_to_ends_the_show() {
    let mut window = shown();
    window.go(PageId::Decks);
    window.go(PageId::Present);
    assert!(present(&window).playing.is_none());
}

#[test]
fn a_rehearsal_writes_each_slides_time_and_a_show_does_not() {
    let mut window = made(Form::Desk, (1920, 1080), 1.0);
    window.click("present:bar:ways");
    window.click("menu:ways:rehearse");
    window.hands.wait(4_000);
    window.key("end");
    window.hands.wait(2_000);
    window.key("escape");
    let times = |window: &Window| {
        present(window).open().expect("one").slides.iter().map(|slide| slide.duration_ms).collect::<Vec<_>>()
    };
    let kept = times(&window);
    assert!(kept[0].is_some_and(|ms| (4_000..5_200).contains(&ms)), "{kept:?}");
    assert!(kept[4].is_some_and(|ms| (2_000..2_200).contains(&ms)), "{kept:?}");
    assert_eq!(kept[1..4], [None; 3]);
    window.key("f5");
    window.hands.wait(9_000);
    window.key("escape");
    assert_eq!(times(&window), kept);
    window.hands.dispatch(Input::Key("z", true, false, false));
    window.settled();
    assert_eq!(times(&window), [None; 5], "one step to undo");
}

#[test]
fn a_slide_visited_twice_in_a_rehearsal_has_both_its_times() {
    let mut window = made(Form::Desk, (1920, 1080), 1.0);
    window.click("present:bar:ways");
    window.click("menu:ways:rehearse");
    window.hands.wait(4_000);
    window.key("end");
    window.hands.wait(1_000);
    window.key("home");
    window.hands.wait(3_000);
    window.key("escape");
    let first = present(&window).open().expect("one").slides[0].duration_ms;
    assert!(first.is_some_and(|ms| (7_000..8_300).contains(&ms)), "{first:?}");
}

fn from_here(window: &mut Window) {
    window.click("present:bar:ways");
    window.click("menu:ways:here");
}

#[test]
fn a_show_begun_on_a_slide_that_is_skipped_begins_at_the_first() {
    let mut window = made(Form::Desk, (1920, 1080), 1.0);
    window.hands.app.with(|present: &mut Presentations, _| present.turn_to(Some("three")));
    window.settled();
    from_here(&mut window);
    assert_eq!(at(&window), (2, 0), "where it was asked to");
    window.key("escape");
    window.hands.app.with(|present: &mut Presentations, _| present.turn_to(Some("four")));
    window.settled();
    from_here(&mut window);
    assert_eq!(at(&window), (0, 0));
}

// ---- the presenter's view ----------------------------------------------------------------------------------------------

#[test]
fn a_tap_of_the_pen_leaves_a_dot() {
    let mut window = shown();
    window.key("e");
    let (at, before) = ((1_400.0, 300.0), window.picture());
    window.point(at);
    window.hands.dispatch(Input::Pressed(at.0, at.1, Button::Primary, false));
    let dotted = window.picture();
    let of = |pixels: &[u8], (x, y): (usize, usize)| pixels[(y * 1_920 + x) * 4..][..3].to_vec();
    assert_ne!(of(&dotted, (1_400, 300)), of(&before, (1_400, 300)));
    assert_eq!(of(&dotted, (1_400, 312)), of(&before, (1_400, 312)), "twelve across, and no more");
}

#[test]
fn each_cues_notes_begin_at_their_top() {
    let mut window = presented();
    window.hands.app.with(|present: &mut Presentations, _| present.notes_size = 48.0);
    let (first, second) = (note_list(&window), {
        window.key("right");
        note_list(&window)
    });
    assert_ne!(first, second, "a cue is scrolled by itself");
    window.key("right");
    let whole = note_list(&window);
    assert!(whole != second && whole != first);
}

/// What the presenter's notes are scrolled by.
fn note_list(window: &Window) -> String {
    let mut names = Vec::new();
    window.hands.page.named(&mut names);
    let own = names.into_iter().map(|(name, _)| name).find(|name| name.starts_with("scroll:present:show:cues"));
    own.expect("the notes")
}

/// The talk with its slides in a window of their own.
fn presented() -> Window {
    let mut window = made(Form::Desk, (1600, 1000), 1.0);
    window.click("present:bar:ways");
    window.click("menu:ways:recorder");
    window
}

const BESIDE: (i32, i32) = (1280, 720);

fn beside(window: &mut Window, input: Option<Input<'_>>) {
    let hands = &mut window.hands;
    let drawn = Drawn { placed: &hands.page, size: hands.size, density: hands.kit.density };
    let outcome = hands.shell.beside_input(&mut hands.app, &drawn, (input, BESIDE), hands.clock);
    hands.clock += 40;
    if outcome.redraw {
        window.hands.lay_out();
    }
}

fn slides(window: &Window) -> Vec<u8> {
    let mut page = window.hands.shell.lay_out_beside(&window.hands.kit, &window.hands.app, BESIDE);
    let mut surface = skia_safe::surfaces::raster_n32_premul(BESIDE).expect("a surface");
    page.paint(surface.canvas());
    surface.peek_pixels().expect("its pixels").bytes().expect("bytes").to_vec()
}

#[test]
fn the_presenter_reads_the_notes_while_the_slides_have_a_window_of_their_own() {
    let mut window = presented();
    let asked = window.hands.shell.beside(&window.hands.app).expect("a window for the slides");
    assert_eq!((asked.title, asked.covers, asked.pointer), ("Slides", false, Pointer::System));
    assert!(!window.hands.app.immersive(), "this one stays as it is");
    for words in ["Presenter view · slides in a window", "Slide 1 of 5 · click 1 of 2", "Say hello.", "Cue 1 / 2"] {
        assert!(window.says(words), "{words}: {:?}", window.said());
    }
    assert!(window.says("Next click: this slide's next build") && window.says("Then   Say it again."));
    seen(&window, "console");
    window.click("present:show:next");
    window.click("present:show:next");
    assert_eq!(at(&window), (1, 0));
    assert!(window.says("Next: slide 3") && window.says("Notes") && window.says("No notes on this slide."));
    window.click("present:show:back");
    assert_eq!(at(&window), (0, 1));
    window.key("end");
    assert!(window.says("The end."));
    window.click("present:show:end");
    assert!(present(&window).playing.is_none() && window.hands.shell.beside(&window.hands.app).is_none());
    // The next is as it always is.
    window.key("f5");
    assert!(window.hands.shell.beside(&window.hands.app).is_none() && window.hands.app.immersive());
}

#[test]
fn only_the_slides_window_is_drawn_while_a_slide_arrives() {
    let mut window = presented();
    window.hands.wait(2_500);
    let before = slides(&window);
    window.key("right");
    window.key("right");
    window.hands.app.beside_changed = false;
    window.hands.clock += 200;
    let outcome = window.hands.dispatch(Input::Tick);
    assert!(!outcome.redraw && window.hands.app.beside_changed);
    let way = slides(&window);
    window.hands.wait(3_000);
    assert!(way != before && way != slides(&window));
    window.hands.app.beside_changed = false;
    window.hands.wait(5_000);
    assert!(!window.hands.app.beside_changed, "only the clocks go on");
    assert!(window.says("this slide 0:08"), "{:?}", window.said());
}

#[test]
fn a_click_on_the_slides_moves_them_on_and_closing_them_ends_the_show() {
    let mut window = presented();
    let input = |window: &mut Window, input: Input<'_>| beside(window, Some(input));
    input(&mut window, Input::Pressed(100.0, 100.0, Button::Primary, false));
    input(&mut window, Input::Released(100.0, 100.0, Button::Primary));
    assert_eq!(at(&window), (0, 1));
    assert!(window.says("Say it again."), "the presenter's view follows");
    input(&mut window, Input::Pressed(800.0, 560.0, Button::Primary, false));
    input(&mut window, Input::Released(800.0, 560.0, Button::Primary));
    assert_eq!(at(&window), (2, 0), "the link, where this window has it");
    beside(&mut window, None);
    assert!(present(&window).playing.is_none());
}

#[test]
fn a_second_screen_shows_the_slides_until_it_is_given_up() {
    let mut window = made(Form::Desk, (1600, 1000), 1.0);
    window.click("present:bar:ways");
    assert_eq!(window.why_not("menu:ways:presenter").as_deref(), Some("Connect a second screen"));
    window.key("escape");
    window.hands.app.screens = 2;
    window.click("present:bar:ways");
    window.click("menu:ways:presenter");
    window.key("f5");
    let asked = window.hands.shell.beside(&window.hands.app).expect("the other screen");
    assert!(asked.covers && asked.title == "Presentation" && window.says("Presenter view"));
    beside(&mut window, None);
    assert!(window.hands.shell.beside(&window.hands.app).is_none(), "the slides are here again");
    assert!(present(&window).playing.is_some() && window.said().is_empty(), "{:?}", window.said());
}

#[test]
fn the_pen_on_the_presenters_copy_draws_the_audiences_strokes() {
    let mut window = presented();
    window.hands.wait(3_000);
    let bare = slides(&window);
    let room = window.hands.page.whole("present:show:slide").expect("the slide");
    let on = |x: f32, y: f32| (room[0] + x * (room[2] - room[0]), room[1] + y * (room[3] - room[1]));
    let drag = |window: &mut Window| {
        let (from, to) = (on(0.25, 0.5), on(0.75, 0.5));
        window.hands.dispatch(Input::Pressed(from.0, from.1, Button::Primary, false));
        window.point(to);
        window.hands.dispatch(Input::Released(to.0, to.1, Button::Primary));
    };
    drag(&mut window);
    assert!(playing(&window).ink.is_empty(), "without the pen nothing is drawn");
    window.click("present:show:pen");
    assert!(window.says("Draw on the slide here: the audience sees the same strokes."));
    let room = window.hands.page.whole("present:show:slide").expect("the slide");
    let (from, to) = (
        (room[0], f32::midpoint(room[1], room[3])),
        (f32::midpoint(room[0], room[2]), f32::midpoint(room[1], room[3])),
    );
    window.hands.dispatch(Input::Pressed(from.0, from.1, Button::Primary, false));
    window.point(to);
    window.hands.dispatch(Input::Released(to.0, to.1, Button::Primary));
    let ink = &playing(&window).ink;
    assert_eq!(ink.len(), 1);
    let ends = [ink[0][0], ink[0][1]];
    assert!(ends[0].0.abs() < 2.0 && (ends[1].0 - 960.0).abs() < 2.0 && (ends[1].1 - 540.0).abs() < 2.0, "{ends:?}");
    let drawn = slides(&window) != bare;
    assert!(drawn, "the audience sees the stroke");
    window.click("present:show:clear");
    assert!(playing(&window).ink.is_empty() && !window.has("present:show:clear"));
}

#[test]
fn a_chapter_or_a_slide_is_gone_to_and_the_notes_grow() {
    let mut window = presented();
    window.click("present:show:chapter");
    assert_eq!(window.menu(), ["Opening", "Middle"]);
    window.click("menu:chapters:2");
    assert_eq!(at(&window), (2, 0));
    window.click("present:show:jump");
    assert_eq!(window.menu(), ["1. Slide one", "2. Slide two", "3. Slide three", "5. Slide five"]);
    window.key("escape");
    assert!(present(&window).playing.is_some(), "Esc puts the menu away first");
    let size = |window: &Window| present(window).notes_size as i32;
    window.click("present:show:more");
    assert!(size(&window) == 28 && window.says("28"));
    for _ in 0..12 {
        if window.why_not("present:show:less").is_none() {
            window.click("present:show:less");
        }
    }
    assert_eq!(size(&window), 16);
    // The number is dragged too: its width is all of it, sixteen to forty-eight by twos.
    let r = window.hands.page.press_at("present:show:size").expect("the figure");
    let (x, y) = (r[0] + 1.0, f32::midpoint(r[1], r[3]));
    window.hands.dispatch(Input::Pressed(x, y, Button::Primary, false));
    window.hands.dispatch(Input::Moved(x + 0.125 + (r[2] - r[0]) * 0.51, y));
    assert_eq!(size(&window), 32);
    window.hands.dispatch(Input::Released(x, y, Button::Primary));
    window.settled();
    assert!(window.says("32"));
}

// ---- the deck ------------------------------------------------------------------------------------------------------------

/// A slide show of the builder's deck.
fn decked() -> Window {
    let mut window = Window::over(Form::Desk, (1920, 1080), 1.0, PageId::Present);
    waited(&mut window);
    window.click("present:new");
    window.click("presentnew:structure");
    window.click("menu:presentnew:structure:false");
    window.click("presentnew:make");
    waited(&mut window);
    window.key("f5");
    window
}

#[test]
fn the_whole_deck_comes_out_over_the_slide_and_a_card_of_it_goes_to_its_slide() {
    let mut window = decked();
    window.hands.wait(3_000);
    let slide = window.picture();
    seen(&window, "deck-slide");
    window.key("d");
    assert!(playing(&window).overview);
    window.hands.wait(300);
    let way = window.picture();
    seen(&window, "coming-out");
    window.hands.wait(2_000);
    let whole = window.picture();
    seen(&window, "whole-deck");
    assert!(way != slide && way != whole && whole != slide);
    assert_eq!(wakes(&window), None);
    // A card a slide talks about, where the whole deck has it.
    let show = &playing(&window).show;
    let frame = show.deck_frame(at(&window).0, true).expect("the whole deck");
    let talked = frame.cards.iter().find_map(|card| Some((card.place.clone(), show.slide_for(&card.key)?)));
    let (place, to) = talked.expect("a card that is talked about");
    window.click_at((place.cx(), place.cy()), Button::Primary);
    assert!(!playing(&window).overview);
    assert_eq!(at(&window).0, to);
    window.key("d");
    window.key("right");
    assert_eq!((playing(&window).overview, at(&window).0), (false, to), "a move only puts it back");
}

#[test]
fn a_forbidden_card_of_a_slide_says_so_in_its_corner() {
    let drawn = |status: BanStatus| {
        let mut window = decked();
        let state = &mut window.hands.app.builder;
        let cards = state.cards.cards().iter().map(|card| Card { tcg_ban_status: status, ..card.clone() });
        state.renew_pool(CardIndex::build(cards.collect()));
        window.key("d");
        window.hands.wait(2_000);
        window.settled();
        window.picture()
    };
    let free = drawn(BanStatus::Unlimited);
    assert_eq!(free, drawn(BanStatus::Unlimited), "the same twice");
    assert_ne!(free, drawn(BanStatus::Forbidden));
}

#[test]
fn going_back_a_slide_is_as_it_was_left_with_its_builds_done() {
    let mut window = shown();
    window.key("right");
    window.key("right");
    assert_eq!(at(&window).0, 1);
    window.hands.wait(3_000);
    window.key("left");
    let playing = playing(&window);
    let built = playing.slide().expect("a slide").elements.iter().find(|e| e.id == "b").expect("the built one").clone();
    let now = window.hands.app.time;
    assert_eq!((at(&window).0, playing.backward), (0, true));
    assert_eq!(playing.state(&built, now), playing.state(&built, now + 60_000), "it does not come in again");
}

/// `takeOpenedDeck`: the deck another app opened stands on the builder with the show over, and the question of the one nobody
/// saved is asked over the slides.
#[test]
fn a_deck_another_app_opened_ends_the_show() {
    let opens = |window: &mut Window, name: &str, text: &str| {
        window.hands.app.uncover();
        neue_pages::imports::document(&mut window.hands.app, name, text);
        window.settled();
        window.settled();
    };
    let mut window = made(Form::Phone { tall: false }, (2400, 1080), 2.625);
    window.hands.app.update_settings(|s| s.auto_save_on = false);
    opens(&mut window, "Marsh.ydk", "#main\n900000001\n");
    assert!(window.hands.shell.page() == PageId::Builder && window.says("Marsh"));
    window.hands.app.builder.dirty = true;
    window.go(PageId::Present);
    window.key("f5");
    assert_eq!(at(&window), (0, 0));

    opens(&mut window, "Empty.ydk", "nothing");
    assert!(window.mentions("Empty.ydk"), "why not, over the slides: {:?}", window.said());

    opens(&mut window, "Fen.ydk", "#main\n900000002\n");
    assert!(window.says("Keep the unsaved deck?"), "{:?}", window.said());
    window.tap("unsaved:save");
    window.settled();
    assert!(present(&window).playing.is_none() && !window.hands.app.covered());
    assert!(window.hands.shell.page() == PageId::Builder && window.says("Fen"), "{:?}", window.said());
}
