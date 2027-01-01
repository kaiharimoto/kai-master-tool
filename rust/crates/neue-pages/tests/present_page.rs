//! The Present page pressed as a window presses it: the library, a new profile, and the editor.

use neue_pages_common as common;

use std::sync::Arc;
use std::time::{Duration, Instant};

use common::window::{Window, painted};
use neue_core::model::card::CardId;
use neue_core::present::edit::present_edits;
use neue_core::present::present_model::{Element, Para, Presentation, RunStyle, Slide};
use neue_core::search::card_index::CardIndex;
use neue_core::sync::sha256;
use neue_kit::reader::What;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Holding, Input};
use neue_pages::fingers::FingerPhase;
use neue_pages::present::holder::Presentations;
use neue_pages::shell::PageId;

/// Threads heard out: what they are at is done, and the window laid out over it.
fn waited(window: &mut Window) {
    let until = Instant::now() + Duration::from_mins(1);
    loop {
        window.hands.app.follow_rules();
        window.settled();
        let present = window.hands.app.held::<Presentations>().expect("Present");
        if present.loaded && present.job.is_none() && present.made.is_none() {
            break;
        }
        assert!(Instant::now() < until, "Present never ended what it was at");
        std::thread::sleep(Duration::from_millis(5));
    }
    window.settled();
}

fn on(form: Form, size: (i32, i32), density: f32) -> Window {
    let mut window = Window::over(form, size, density, PageId::Present);
    waited(&mut window);
    window
}

fn desk() -> Window {
    on(Form::Desk, (1920, 1080), 1.0)
}

fn present(window: &Window) -> &Presentations {
    window.hands.app.held::<Presentations>().expect("Present")
}

fn opened(window: &Window) -> Arc<Presentation> {
    Arc::clone(present(window).open().expect("one open"))
}

fn says(window: &Window, words: &str) {
    assert!(window.mentions(words), "{words:?} is not in {:#?}", window.said());
}

/// Where `NEUE_SHOTS` names a folder, the window as it stands is written there.
fn seen(window: &mut Window, name: &str) {
    let Ok(dir) = std::env::var("NEUE_SHOTS") else { return };
    let (width, height) = window.hands.size;
    let mut surface = skia_safe::surfaces::raster_n32_premul((width, height)).expect("a surface");
    surface.canvas().clear(window.hands.kit.colors.paper);
    window.hands.page.paint(surface.canvas());
    let image = surface.image_snapshot();
    let png = image.encode(None, skia_safe::EncodedImageFormat::PNG, None).expect("a png");
    std::fs::write(format!("{dir}/{name}.png"), png.as_bytes()).expect("written");
}

#[test]
fn an_empty_library_says_what_to_begin_with() {
    let mut window = desk();
    says(&window, "No presentations yet.");
    seen(&mut window, "empty");
    window.click("present:new");
    says(&window, "The deck stays as saved. Every slide is editable.");
    seen(&mut window, "new");
}

#[test]
fn a_guide_profile_is_made_of_the_deck_and_opened() {
    let mut window = desk();
    window.click("present:new");
    window.click("presentnew:name");
    window.hands.dispatch(Input::Query("Regional talk"));
    window.click("presentnew:make");
    waited(&mut window);
    let made = opened(&window);
    assert_eq!(made.name, "Regional talk");
    assert!(made.profile.is_some() && made.slides.len() > 5, "{} slides", made.slides.len());
    assert!(!window.hands.app.dialog_open(), "both dialogs are gone");
    assert_eq!(window.hands.app.settings().present.open.as_deref(), Some(made.id.as_str()));
}

#[test]
fn an_animated_deck_and_a_blank_one_are_made_at_once_and_the_choices_kept() {
    let mut window = desk();
    window.click("present:new");
    window.click("presentnew:structure");
    window.click("menu:presentnew:structure:false");
    window.click("presentnew:style:BUILD_UP");
    seen(&mut window, "animated");
    window.click("presentnew:make");
    waited(&mut window);
    let made = opened(&window);
    assert_eq!((made.style.as_str(), made.profile.is_some()), ("BUILD_UP", false));
    let kept = &window.hands.app.settings().present;
    assert_eq!((kept.style.as_str(), kept.guide_profile, kept.theme_chosen), ("BUILD_UP", false, false));
}

/// The editor over a guide profile of the builder's deck.
fn edited(form: Form, size: (i32, i32), density: f32) -> Window {
    let mut window = on(form, size, density);
    window.click("present:new");
    window.click("presentnew:make");
    waited(&mut window);
    window
}

#[test]
fn the_editor_opens_over_what_was_made() {
    let mut window = edited(Form::Desk, (1920, 1080), 1.0);
    seen(&mut window, "editor");
    says(&window, "Click to edit or drag to select.");
}

#[test]
fn each_tab_of_the_panel_is_drawn() {
    let mut window = edited(Form::Desk, (1920, 1600), 1.0);
    for (i, tab) in ["slide", "item", "builds", "deck", "theme"].into_iter().enumerate() {
        window.click(&format!("present:tab:{i}"));
        seen(&mut window, &format!("tab-{tab}"));
    }
}

// ---- the slide being made ----------------------------------------------------------------------------------------------

/// A blank presentation with one box of words and one shape on its slide, each where it is known to stand.
fn blank(form: Form, size: (i32, i32), density: f32) -> Window {
    let mut window = on(form, size, density);
    window.click("present:new");
    window.click("presentnew:blank");
    window.hands.app.with(|present: &mut Presentations, _| {
        present.edit("Test", None, |mut p, _| {
            let words = Para::of("One two", RunStyle::new(), Para::ALIGN_LEFT);
            let text =
                Element { paras: vec![words], ..Element::placed("t", Element::TEXT, 200.0, 200.0, 600.0, 160.0) };
            let shape = Element::placed("s", Element::SHAPE, 1_200.0, 600.0, 300.0, 200.0);
            p.slides[0].elements = vec![text, shape];
            p
        });
        present.seal();
    });
    window.settled();
    window
}

fn slide(window: &Window) -> Slide {
    present(window).slide().expect("a slide").clone()
}

fn element(window: &Window, id: &str) -> Element {
    slide(window).element(id).expect("it stands").clone()
}

/// Where a place on the slide is in the window.
fn place(window: &Window, (x, y): (f32, f32)) -> (f32, f32) {
    let on = window.hands.page.whole("present:canvas").expect("the canvas");
    let present = present(window);
    let (wide, high) = present.view;
    let scale = present.zoom.scale(wide, high);
    let corner = (on[0] + present.zoom.origin_x(wide, high), on[1] + present.zoom.origin_y(wide, high));
    (corner.0 + x * scale, corner.1 + y * scale)
}

fn click_on(window: &mut Window, at: (f32, f32)) {
    let at = place(window, at);
    window.click_at(at, Button::Primary);
}

/// A drag from one place on the slide to another, in a few moves.
fn drag(window: &mut Window, from: (f32, f32), to: (f32, f32)) {
    let (from, to) = (place(window, from), place(window, to));
    pull(window, from, to);
}

fn pull(window: &mut Window, from: (f32, f32), to: (f32, f32)) {
    window.point(from);
    window.hands.dispatch(Input::Pressed(from.0, from.1, Button::Primary, false));
    for i in 1..=6_u8 {
        let t = f32::from(i) / 6.0;
        window.point((from.0 + (to.0 - from.0) * t, from.1 + (to.1 - from.1) * t));
    }
    window.hands.dispatch(Input::Released(to.0, to.1, Button::Primary));
    window.hands.clock += 1_000;
    window.settled();
}

fn holding(window: &mut Window, held: Holding) {
    window.hands.dispatch(Input::Holding(held));
}

fn near(a: f32, b: f32) {
    assert!((a - b).abs() < 2.0, "{a} is not near {b}");
}

#[test]
fn a_press_selects_what_is_under_it_and_a_drag_carries_it_in_one_step() {
    let mut window = blank(Form::Desk, (1920, 1080), 1.0);
    click_on(&mut window, (500.0, 280.0));
    assert_eq!(present(&window).selection, ["t"]);
    says(&window, "Drag to move. Right-click for more.");
    // Ctrl held, so that nothing catches it.
    holding(&mut window, Holding { ctrl: true, ..Holding::default() });
    holding(&mut window, Holding::default());
    let before = element(&window, "t");
    drag(&mut window, (500.0, 280.0), (633.0, 391.0));
    let after = element(&window, "t");
    near(after.x - before.x, 133.0);
    near(after.y - before.y, 111.0);
    window.hands.dispatch(Input::Key("z", true, false, false));
    assert_eq!(element(&window, "t"), before, "one step of Undo");
    click_on(&mut window, (30.0, 1_000.0));
    assert!(present(&window).selection.is_empty(), "the slide's own paper lets go");
}

#[test]
fn what_is_locked_stays_where_it_is() {
    let mut window = blank(Form::Desk, (1920, 1080), 1.0);
    window.hands.app.with(|present: &mut Presentations, _| {
        present.edit("Test", None, |mut p, _| {
            p.slides[0].elements[0].locked = true;
            p
        });
    });
    window.settled();
    let before = slide(&window).elements;
    drag(&mut window, (500.0, 280.0), (633.0, 391.0));
    assert_eq!(slide(&window).elements, before);
    // Beside one that is not, that one alone is carried.
    window.hands.app.with(|present: &mut Presentations, _| present.selection = vec!["t".into(), "s".into()]);
    window.settled();
    drag(&mut window, (1_350.0, 700.0), (1_450.0, 760.0));
    assert_eq!(element(&window, "t"), before[0]);
    near(element(&window, "s").x, 1_300.0);
}

#[test]
fn ctrl_held_lets_a_thing_stand_anywhere() {
    for (ctrl, y) in [(false, 200.0), (true, 205.0)] {
        let mut window = blank(Form::Desk, (1920, 1080), 1.0);
        let at = place(&window, (1_350.0, 700.0));
        let to = place(&window, (1_350.0, 305.0));
        window.point(at);
        window.hands.dispatch(Input::Pressed(at.0, at.1, Button::Primary, false));
        holding(&mut window, Holding { ctrl, ..Holding::default() });
        window.point((to.0, to.1 + 40.0));
        window.point(to);
        window.hands.dispatch(Input::Released(to.0, to.1, Button::Primary));
        assert!((element(&window, "s").y - y).abs() < 1.0, "ctrl {ctrl}: {}", element(&window, "s").y);
    }
}

#[test]
fn each_drag_is_a_step_of_its_own() {
    let mut window = blank(Form::Desk, (1920, 1080), 1.0);
    drag(&mut window, (1_350.0, 700.0), (1_450.0, 760.0));
    let between = element(&window, "s");
    drag(&mut window, (1_450.0, 760.0), (1_250.0, 500.0));
    assert_ne!(element(&window, "s"), between);
    window.hands.dispatch(Input::Key("z", true, false, false));
    assert_eq!(element(&window, "s"), between);
}

#[test]
fn a_drag_the_system_took_away_is_a_step_of_its_own_too() {
    let mut window = blank(Form::Tablet, (2560, 1600), 2.0);
    let mut carried = Vec::new();
    for (id, phase) in [(1, FingerPhase::Cancelled), (2, FingerPhase::Up)] {
        let e = element(&window, "s");
        let from = place(&window, (e.x + 150.0, e.y + 100.0));
        let to = (from.0 - 80.0, from.1 - 80.0);
        window.hands.finger(id, FingerPhase::Down, from);
        window.hands.finger(id, FingerPhase::Moved, to);
        window.hands.finger(id, phase, to);
        carried.push(element(&window, "s"));
    }
    assert_ne!(carried[0], carried[1]);
    window.hands.dispatch(Input::Key("z", true, false, false));
    assert_eq!(element(&window, "s"), carried[0]);
}

#[test]
fn a_second_finger_ends_what_the_first_was_dragging() {
    let mut window = blank(Form::Tablet, (2560, 1600), 2.0);
    let from = place(&window, (1_350.0, 700.0));
    window.hands.finger(1, FingerPhase::Down, from);
    window.hands.finger(1, FingerPhase::Moved, (from.0 - 60.0, from.1 - 60.0));
    let carried = element(&window, "s");
    assert!(carried.x < 1_190.0, "it was on its way: {}", carried.x);
    window.hands.finger(2, FingerPhase::Down, (from.0 + 200.0, from.1));
    window.hands.finger(1, FingerPhase::Moved, (from.0 - 200.0, from.1 - 200.0));
    window.hands.finger(2, FingerPhase::Up, (from.0 + 200.0, from.1));
    window.hands.finger(1, FingerPhase::Moved, (from.0 - 300.0, from.1 - 300.0));
    window.hands.finger(1, FingerPhase::Up, (from.0 - 300.0, from.1 - 300.0));
    assert_eq!(element(&window, "s"), carried);
}

#[test]
fn two_clicks_far_apart_in_time_are_two_clicks() {
    let mut window = blank(Form::Desk, (1920, 1080), 1.0);
    // A second between them.
    click_on(&mut window, (500.0, 280.0));
    click_on(&mut window, (500.0, 280.0));
    assert_eq!((present(&window).writing.as_deref(), &present(&window).selection[..]), (None, &["t".to_string()][..]));
}

#[test]
fn a_box_drawn_with_shift_adds_to_what_was_picked() {
    let mut window = blank(Form::Desk, (1920, 1080), 1.0);
    click_on(&mut window, (1_350.0, 700.0));
    holding(&mut window, Holding { shift: true, ..Holding::default() });
    drag(&mut window, (100.0, 100.0), (700.0, 300.0));
    assert_eq!(present(&window).selection, ["s", "t"]);
    holding(&mut window, Holding::default());
    drag(&mut window, (100.0, 100.0), (700.0, 300.0));
    assert_eq!(present(&window).selection, ["t"]);
}

#[test]
fn an_edge_within_eight_points_of_the_window_catches_whatever_the_zoom() {
    let mut window = blank(Form::Desk, (1920, 1080), 1.0);
    for zoom in [None, Some(true), Some(true)] {
        if zoom.is_some() {
            window.hands.app.with(|present: &mut Presentations, _| present.zoom_step(true));
            window.settled();
        }
        let present = present(&window);
        let scale = present.zoom.scale(present.view.0, present.view.1);
        // The shape's top towards the words' own, 200 down the slide: so many points of the window short of it.
        for (short, caught) in [(6.0, true), (11.0, false)] {
            let before = element(&window, "s").y;
            let to = 200.0 + short / scale;
            drag(&mut window, (1_350.0, 700.0), (1_350.0, 700.0 + to - before));
            let y = element(&window, "s").y;
            assert!((y - if caught { 200.0 } else { to }).abs() < 1.0, "{short} short of it at {scale}: {y}");
            window.hands.dispatch(Input::Key("z", true, false, false));
            assert_eq!(element(&window, "s").y.to_bits(), before.to_bits());
        }
    }
}

#[test]
fn alt_leaves_a_copy_and_a_box_picks_what_it_touches() {
    let mut window = blank(Form::Desk, (1920, 1080), 1.0);
    holding(&mut window, Holding { alt: true, ..Holding::default() });
    drag(&mut window, (1_350.0, 700.0), (1_100.0, 400.0));
    holding(&mut window, Holding::default());
    let slide = slide(&window);
    assert_eq!(slide.elements.len(), 3);
    assert_eq!(element(&window, "s").x.to_bits(), 1_200_f32.to_bits(), "the one it was stays");
    assert!(!present(&window).selection.contains(&"s".to_string()), "the copy is what is carried");
    drag(&mut window, (100.0, 100.0), (700.0, 300.0));
    assert_eq!(present(&window).selection, ["t"]);
}

#[test]
fn a_handle_resizes_and_the_round_one_turns() {
    let mut window = blank(Form::Desk, (1920, 1080), 1.0);
    click_on(&mut window, (1_350.0, 700.0));
    drag(&mut window, (1_500.0, 800.0), (1_600.0, 850.0));
    let shape = element(&window, "s");
    near(shape.w, 400.0);
    near(shape.h, 250.0);
    // The knob stands 30 pixels over its top.
    let s = present(&window).zoom.scale(present(&window).view.0, present(&window).view.1);
    let knob = (1_400.0, 600.0 - 30.0 / s);
    drag(&mut window, knob, (2_000.0, 725.0));
    near(element(&window, "s").rotation, 90.0);
}

#[test]
fn the_arrows_nudge_what_is_picked_and_shift_goes_ten_times_as_far() {
    let mut window = blank(Form::Desk, (1920, 1080), 1.0);
    click_on(&mut window, (1_350.0, 700.0));
    let mut at = (1_200.0_f32, 600.0_f32);
    for (far, by) in [(false, 2.0), (true, 20.0)] {
        for (key, x, y) in [("left", -1.0, 0.0), ("up", 0.0, -1.0), ("right", 1.0, 0.0), ("down", 0.0, 1.0)] {
            window.hands.dispatch(Input::Key(key, false, far, false));
            at = (at.0 + x * by, at.1 + y * by);
            let e = element(&window, "s");
            assert_eq!((e.x.to_bits(), e.y.to_bits()), (at.0.to_bits(), at.1.to_bits()), "{key}, far: {far}");
        }
    }
    assert_eq!(element(&window, "t").x.to_bits(), 200_f32.to_bits());
}

#[test]
fn shift_puts_a_thing_in_what_is_picked_and_out_of_it() {
    let mut window = blank(Form::Desk, (1920, 1080), 1.0);
    click_on(&mut window, (500.0, 280.0));
    holding(&mut window, Holding { shift: true, ..Holding::default() });
    click_on(&mut window, (1_350.0, 700.0));
    assert_eq!(present(&window).selection, ["t", "s"]);
    click_on(&mut window, (500.0, 280.0));
    assert_eq!(present(&window).selection, ["s"]);
}

#[test]
fn a_right_click_opens_the_menu_of_what_it_is_on() {
    let mut window = blank(Form::Desk, (1920, 1080), 1.0);
    let at = place(&window, (500.0, 280.0));
    window.click_at(at, Button::Secondary);
    assert_eq!(present(&window).selection, ["t"]);
    let menu = window.menu();
    assert_eq!(menu[0], "Edit words");
    assert!(menu.contains(&"[Group]".to_string()) && menu.contains(&"[Ungroup]".to_string()), "{menu:?}");
    window.click("menu:slidething:delete");
    assert!(slide(&window).element("t").is_none());
    let at = place(&window, (30.0, 1_000.0));
    window.click_at(at, Button::Secondary);
    assert!(window.menu().contains(&"[Fit the slide in the window]".to_string()));
}

#[test]
fn words_are_written_where_they_stand() {
    let mut window = blank(Form::Desk, (1920, 1080), 1.0);
    let at = place(&window, (500.0, 280.0));
    window.point(at);
    for _ in 0..2 {
        window.hands.dispatch(Input::Pressed(at.0, at.1, Button::Primary, false));
        window.hands.clock += 40;
        window.hands.dispatch(Input::Released(at.0, at.1, Button::Primary));
        window.hands.clock += 100;
    }
    assert_eq!(present(&window).writing.as_deref(), Some("t"));
    seen(&mut window, "writing");
    // All of them are picked, so that typing takes their place.
    window.typed("New");
    window.key("enter");
    window.typed("words");
    assert_eq!(element(&window, "t").plain_text(), "New\nwords");
    window.hands.dispatch(Input::Key("left", true, true, false));
    window.hands.dispatch(Input::Key("b", true, false, false));
    let text = element(&window, "t");
    assert_eq!(text.paras[1].runs[0].style.weight, Some(700), "Bold is put on what is picked");
    assert_ne!(text.paras[0].runs[0].style.weight, Some(700));
    window.key("up");
    window.key("end");
    window.typed("!");
    assert_eq!(element(&window, "t").plain_text(), "New!\nwords");
    window.key("escape");
    assert_eq!(present(&window).writing, None);
    window.key("escape");
    assert!(present(&window).selection.is_empty());
}

#[test]
fn an_input_methods_words_are_changed_by_whole_characters() {
    let mut window = blank(Form::Desk, (1920, 1080), 1.0);
    let at = place(&window, (500.0, 280.0));
    window.point(at);
    for _ in 0..2 {
        window.hands.dispatch(Input::Pressed(at.0, at.1, Button::Primary, false));
        window.hands.clock += 40;
        window.hands.dispatch(Input::Released(at.0, at.1, Button::Primary));
        window.hands.clock += 100;
    }
    // Some share their first half, some their second: \u{1f600}, \u{1f601}, and \u{1fa00}, whose second half is the first's.
    let all = [
        "\u{1f600}",
        "\u{1f601}\u{1f600}",
        "a \u{1f600}",
        "a \u{1f601}",
        "\u{1fa00}",
        "\u{1f600}",
        "\u{1f600}\u{1f600}",
        "b",
    ];
    for words in all {
        window.hands.dispatch(Input::Query(words));
        assert_eq!(element(&window, "t").plain_text(), words);
    }
}

/// The words "t" being written, all of them picked.
fn writing(window: &mut Window) {
    window.hands.app.with(|present: &mut Presentations, _| {
        present.selection = vec!["t".into()];
        present.writing = Some("t".into());
    });
    window.settled();
}

#[test]
fn a_stretch_of_typing_is_one_step_and_the_caret_stays_in_the_words_when_it_is_undone() {
    let mut window = blank(Form::Desk, (1920, 1080), 1.0);
    writing(&mut window);
    window.key("end");
    for letter in [" ", "a", "n", "d", " ", "m", "o", "r", "e"] {
        window.typed(letter);
    }
    assert_eq!(element(&window, "t").plain_text(), "One two and more");
    window.hands.dispatch(Input::Key("z", true, false, false));
    assert_eq!(element(&window, "t").plain_text(), "One two", "one step of Undo");
    // The caret stood nine further on: it is at their end now, and one to the left of that is before the last.
    window.key("left");
    window.typed("x");
    assert_eq!(element(&window, "t").plain_text(), "One twxo");
    // Undone past the typing, nothing before it goes; and what was undone comes again.
    for _ in 0..3 {
        window.hands.dispatch(Input::Key("z", true, false, false));
    }
    assert_eq!(element(&window, "t").plain_text(), "One two");
    window.hands.dispatch(Input::Key("z", true, true, false));
    assert_eq!(element(&window, "t").plain_text(), "One twxo");
}

#[test]
fn undo_in_words_just_opened_leaves_what_was_typed_in_others() {
    let mut window = blank(Form::Desk, (1920, 1080), 1.0);
    writing(&mut window);
    window.typed("Typed here");
    window.hands.app.with(|present: &mut Presentations, _| {
        present.selection = vec!["s".into()];
        present.writing = Some("s".into());
    });
    window.settled();
    let undo = |window: &mut Window| {
        window.hands.dispatch(Input::Key("z", true, false, false));
    };
    undo(&mut window);
    assert_eq!(element(&window, "t").plain_text(), "Typed here");
    window.typed("And there");
    undo(&mut window);
    undo(&mut window);
    assert_eq!(
        (element(&window, "t").plain_text(), element(&window, "s").plain_text()),
        ("Typed here".into(), String::new())
    );
    window.hands.dispatch(Input::Key("y", true, false, false));
    assert_eq!(element(&window, "s").plain_text(), "And there");
}

#[test]
fn a_press_on_words_that_are_turned_puts_the_caret_where_they_are_seen() {
    let mut window = blank(Form::Desk, (1920, 1080), 1.0);
    window.hands.app.with(|present: &mut Presentations, _| {
        present.edit("Test", None, |mut p, _| {
            let e = &mut p.slides[0].elements[0];
            (e.x, e.y, e.rotation) = (700.0, 460.0, 90.0);
            p
        });
        present.seal();
    });
    writing(&mut window);
    // A quarter round, they read downwards: 600 long, about 1000, 540.
    click_on(&mut window, (1_000.0, 830.0));
    window.typed("!");
    assert_eq!(element(&window, "t").plain_text(), "One two!");
    click_on(&mut window, (1_000.0, 245.0));
    window.typed("?");
    assert_eq!(element(&window, "t").plain_text(), "?One two!");
}

#[test]
fn notes_being_typed_are_kept_when_another_page_is_turned_to() {
    let mut window = blank(Form::Desk, (1920, 1080), 1.0);
    window.click("present:notes");
    window.hands.dispatch(Input::Query("Say it slowly"));
    window.go(PageId::Decks);
    assert_eq!(slide(&window).notes, "Say it slowly");
}

#[test]
fn a_number_being_typed_is_read_when_another_page_is_turned_to() {
    let mut window = blank(Form::Desk, (1920, 1080), 1.0);
    click_on(&mut window, (1_350.0, 700.0));
    window.click(&prop(&window, "300"));
    window.hands.dispatch(Input::Query("500"));
    window.go(PageId::Decks);
    assert_eq!(element(&window, "s").w.to_bits(), 500_f32.to_bits());
}

#[test]
fn a_cut_with_nothing_selected_copies_the_slide_and_takes_nothing() {
    let mut window = edited(Form::Desk, (1920, 1400), 1.0);
    window.hands.app.with(|present: &mut Presentations, _| present.selection.clear());
    window.settled();
    let before = opened(&window).slides.len();
    assert!(before > 1, "the last slide is never taken");
    window.hands.dispatch(Input::Key("x", true, false, false));
    assert_eq!(opened(&window).slides.len(), before);
    window.hands.dispatch(Input::Key("v", true, false, false));
    assert_eq!(opened(&window).slides.len(), before + 1, "it was copied");
}

#[test]
fn a_field_pressed_while_words_are_written_takes_the_keys() {
    let mut window = blank(Form::Desk, (1920, 1080), 1.0);
    window.hands.app.with(|present: &mut Presentations, _| {
        present.selection = vec!["t".into()];
        present.writing = Some("t".into());
    });
    window.settled();
    window.click("present:name");
    assert_eq!(present(&window).writing, None);
    window.typed("Mine");
    assert_eq!(element(&window, "t").plain_text(), "One two", "the words on the slide are left alone");
}

#[test]
fn two_fingers_zoom_the_slide_and_one_held_opens_the_menu() {
    let mut window = blank(Form::Tablet, (1920, 1200), 1.0);
    let (a, b) = (place(&window, (800.0, 500.0)), place(&window, (1_000.0, 500.0)));
    window.hands.finger(0, FingerPhase::Down, a);
    window.hands.finger(1, FingerPhase::Down, b);
    window.hands.finger(1, FingerPhase::Moved, (b.0 + 200.0, b.1));
    assert!(present(&window).zoom.zoom > 1.5);
    window.hands.finger(1, FingerPhase::Up, (b.0 + 200.0, b.1));
    window.hands.finger(0, FingerPhase::Up, a);
    assert!(present(&window).selection.is_empty() && present(&window).marquee.is_none());
    window.click("present:zoom:fit");
    let at = place(&window, (500.0, 280.0));
    window.hands.finger(0, FingerPhase::Down, at);
    window.hands.wait(700);
    assert_eq!(window.menu()[0], "Edit words");
    window.hands.finger(0, FingerPhase::Up, at);
}

// ---- the slides down the left --------------------------------------------------------------------------------------------

fn order(window: &Window) -> Vec<String> {
    opened(window).slides.iter().map(|slide| slide.id.clone()).collect()
}

fn row(id: &str) -> String {
    format!("present:row:{id}")
}

#[test]
fn a_slide_is_opened_picked_with_others_and_carried_to_another_place() {
    let mut window = edited(Form::Desk, (1920, 1080), 1.0);
    let ids = order(&window);
    window.click(&row(&ids[2]));
    assert_eq!(slide(&window).id, ids[2]);
    holding(&mut window, Holding { shift: true, ..Holding::default() });
    window.click(&row(&ids[4]));
    holding(&mut window, Holding::default());
    assert_eq!(present(&window).picked_slides(), ids[2..=4]);
    says(&window, "2 of 3");
    window.key("escape");
    window.click(&row(&ids[0]));
    // Two rows down, as Kotlin counts them: by a row and the room after it, whatever headings stand between.
    let (from, r) = (window.at(&row(&ids[0])), window.hands.rect("present:canvas"));
    assert!(r[0] > from.0, "the list stands to the left of the slide");
    pull(&mut window, from, (from.0, from.1 + 2.0 * 94.0));
    let moved = order(&window);
    assert_eq!((&moved[0], &moved[1], &moved[2]), (&ids[1], &ids[2], &ids[0]));
    window.right_click(&row(&ids[0]));
    assert_eq!(window.menu()[0], "New slide after");
    window.click("menu:listed:delete");
    assert!(!order(&window).contains(&ids[0]));
}

#[test]
fn a_slide_is_copied_from_the_list_whichever_is_in_view() {
    let mut window = edited(Form::Desk, (1920, 1080), 1.0);
    let ids = order(&window);
    let named = opened(&window).slides[2].title.clone();
    window.click(&row(&ids[0]));
    window.right_click(&row(&ids[2]));
    window.click("menu:listed:copy");
    assert_eq!(slide(&window).id, ids[2]);
    window.hands.dispatch(Input::Key("v", true, false, false));
    let after = opened(&window);
    assert_eq!((after.slides.len(), &after.slides[3].title), (ids.len() + 1, &named));
}

#[test]
fn a_long_library_is_searched() {
    let mut window = blank(Form::Desk, (1920, 1080), 1.0);
    let p = opened(&window);
    window.hands.app.with(|present: &mut Presentations, _| {
        for _ in 0..3 {
            present.duplicate(&p);
        }
        present.edit("Test", None, |p, _| Presentation { name: "Made-up lighthouse".into(), ..p });
    });
    window.click("present:bar:back");
    let tiles = |window: &Window| window.said().iter().filter(|words| *words == "OBS").count();
    assert_eq!(tiles(&window), 4);
    window.click("present:find");
    window.hands.dispatch(Input::Query("lighthouse"));
    assert!(tiles(&window) == 1 && window.says("Made-up lighthouse"), "{:?}", window.said());
    window.hands.dispatch(Input::Query("nothing like it"));
    assert!(tiles(&window) == 0 && window.says("No matching presentations."));
}

#[test]
fn a_presentation_is_copied_and_deleted_from_the_library_and_kept_when_it_is_to_be() {
    let mut window = blank(Form::Desk, (1920, 1080), 1.0);
    let own = opened(&window).id.clone();
    window.click("present:bar:back");
    let ids = |window: &Window| present(window).library.iter().map(|p| p.id.clone()).collect::<Vec<_>>();
    assert_eq!(ids(&window), std::slice::from_ref(&own));
    let chooses = |window: &mut Window, row: &str| {
        window.click(&format!("present:more:{own}"));
        window.click(&format!("menu:presentation:{row}"));
    };
    chooses(&mut window, "copy");
    window.settled();
    let both = ids(&window);
    assert!(both.len() == 2 && both.contains(&own));
    chooses(&mut window, "delete");
    says(&window, "Its slides, notes and takes go. Its pictures stay until no presentation uses them.");
    window.click("present:ask:keep");
    window.settled();
    assert!(!window.hands.app.dialog_open());
    assert_eq!(ids(&window), both, "it was to be kept");
    chooses(&mut window, "delete");
    window.click("present:ask:does");
    window.settled();
    let left = ids(&window);
    assert!(left.len() == 1 && left[0] != own, "the copy stays: {left:?}");
}

#[test]
fn several_slides_picked_in_the_list_are_carried_together() {
    let mut window = edited(Form::Desk, (1920, 1400), 1.0);
    let ids = order(&window);
    assert!(ids.len() > 3, "{ids:?}");
    window.click(&row(&ids[0]));
    holding(&mut window, Holding { ctrl: true, ..Holding::default() });
    window.click(&row(&ids[1]));
    holding(&mut window, Holding::default());
    let (from, to) = (window.at(&row(&ids[0])), window.at(&row(&ids[2])));
    pull(&mut window, from, (from.0, to.1 + 4.0));
    let after = order(&window);
    let at = |id: &String| after.iter().position(|it| it == id).expect("it is there");
    assert!(at(&ids[0]) > 1 && at(&ids[1]) == at(&ids[0]) + 1, "{ids:?} became {after:?}");
    assert_eq!(after.len(), ids.len());
}

#[test]
fn the_slide_turned_to_is_brought_into_the_list() {
    let mut window = edited(Form::Desk, (1920, 1080), 1.0);
    let ids = order(&window);
    let last = ids.last().expect("slides").clone();
    window.hands.app.with(|present: &mut Presentations, _| present.turn_to(Some(&last)));
    window.settled();
    window.settled();
    let r = window.hands.page.whole(&row(&last)).expect("its row");
    assert!(r[1] > 0.0 && r[3] <= 1080.0, "{r:?}");
}

// ---- the panel ---------------------------------------------------------------------------------------------------------

/// The name of the thing in the panel that reads `label`, the first so read.
fn prop(window: &Window, label: &str) -> String {
    reads(window, "present:prop:", label)
}

/// The same in a dialog written as a form, or at its foot.
fn asked(window: &Window, label: &str) -> String {
    reads(window, "present:asked:", label)
}

fn foot(window: &Window, label: &str) -> String {
    reads(window, "present:foot:", label)
}

fn reads(window: &Window, prefix: &str, label: &str) -> String {
    let page = &window.hands.page;
    let read = page.readings().into_iter().filter(|r| r.value == label).map(|r| r.exact);
    let mut on = read.flat_map(|r| {
        page.presses()
            .into_iter()
            .filter(move |(_, b)| b[0] <= r[0] + 1.0 && b[1] <= r[1] + 1.0 && b[2] >= r[2] - 1.0 && b[3] >= r[3] - 1.0)
    });
    let found = on.find(|(press, _)| press.name.starts_with(prefix));
    found.unwrap_or_else(|| panic!("nothing called {prefix} reads {label:?}: {:#?}", window.said())).0.name.clone()
}

#[test]
fn a_number_is_read_once_it_is_let_go_of() {
    let mut window = blank(Form::Desk, (1920, 1080), 1.0);
    click_on(&mut window, (1_350.0, 700.0));
    seen(&mut window, "shape");
    let width = prop(&window, "300");
    window.click(&width);
    window.hands.dispatch(Input::Query("5"));
    assert_eq!(element(&window, "s").w.to_bits(), 300_f32.to_bits(), "not while it is typed");
    window.hands.dispatch(Input::Query("500"));
    window.key("enter");
    assert_eq!(element(&window, "s").w.to_bits(), 500_f32.to_bits());
}

#[test]
fn a_colour_is_chosen_and_seen_as_it_is() {
    let mut window = blank(Form::Desk, (1920, 1080), 1.0);
    click_on(&mut window, (500.0, 280.0));
    seen(&mut window, "words");
    let text = prop(&window, "Text");
    window.click(&text);
    seen(&mut window, "colours");
    window.click("colour:ready:#E5383B");
    let colour = |window: &Window| element(window, "t").paras[0].runs[0].style.color.clone();
    assert_eq!(colour(&window).as_deref(), Some("#E5383B"));
    let r = window.hands.page.press_at("grip:colour").expect("the shades");
    // Its bottom left is black, and its line of hues is under it.
    pull(&mut window, (r[2] - 1.0, r[1] + 1.0), (r[0] + 1.0, r[1] + 118.0));
    let black = colour(&window).expect("a colour");
    assert!(black.starts_with("#0"), "{black}");
    window.click("colour:done");
    assert!(!window.hands.app.dialog_open());
}

#[test]
fn the_line_of_hues_turns_the_hue_alone_and_is_held_wherever_the_hand_goes() {
    let mut window = blank(Form::Desk, (1920, 1080), 1.0);
    click_on(&mut window, (500.0, 280.0));
    let ink = prop(&window, "Text");
    window.click(&ink);
    window.click("colour:ready:#E5383B");
    // Its shades stand at the colour just chosen, not at the one it was opened on (B651).
    let colour = |window: &Window| {
        let hex = element(window, "t").paras[0].runs[0].style.color.clone().expect("a colour");
        let level = |at: usize| i32::from_str_radix(&hex[at..at + 2], 16).expect("a level");
        neue_core::model::hsb::from_rgb(level(1), level(3), level(5))
    };
    let r = window.hands.page.press_at("grip:colour").expect("the shades");
    let before = colour(&window);
    // From the line's own left up into the shades, a third of the way across: only the hue follows.
    let third = r[0] + (r[2] - r[0]) / 3.0;
    pull(&mut window, (r[0] + 2.0, r[3] - 3.0), (third, r[1] + 5.0));
    let after = colour(&window);
    assert!((after[0] - 1.0 / 3.0).abs() < 0.02, "{after:?}");
    assert!((after[1] - before[1]).abs() < 0.02 && (after[2] - before[2]).abs() < 0.02, "{before:?} {after:?}");
    // And from the shades down on to the line, no hue.
    pull(&mut window, (third, r[1] + 5.0), (r[2] - 2.0, r[3] - 3.0));
    let last = colour(&window);
    assert!(last[2] < 0.02, "the foot of the shades is black: {last:?}");
}

#[test]
fn builds_are_added_moved_and_taken_away() {
    let mut window = blank(Form::Desk, (1920, 1080), 1.0);
    window.click("present:tab:2");
    click_on(&mut window, (500.0, 280.0));
    window.click(&prop(&window, "Come in"));
    click_on(&mut window, (1_350.0, 700.0));
    window.click(&prop(&window, "Go"));
    seen(&mut window, "builds");
    let kinds = |window: &Window| {
        let of = |id: &str| element(window, id).animations.first().map(|a| (a.kind.clone(), a.order));
        (of("t"), of("s"))
    };
    assert_eq!(kinds(&window), (Some(("ENTRANCE".into(), 0)), Some(("EXIT".into(), 1))));
    window.click(&prop(&window, "\u{2193}"));
    assert_eq!(kinds(&window), (Some(("ENTRANCE".into(), 1)), Some(("EXIT".into(), 0))));
    window.click(&prop(&window, "\u{d7}"));
    assert_eq!(kinds(&window), (Some(("ENTRANCE".into(), 1)), None));
}

// ---- what the editor asks in a dialog ----------------------------------------------------------------------------------

/// Whatever is asked for from the bar or a menu of it, by the menu's row.
fn insert(window: &mut Window, tool: u8, row: Option<&str>) {
    window.click(&format!("present:tool:{tool}"));
    if let Some(row) = row {
        window.click(&format!("menu:{row}"));
    }
}

#[test]
fn cards_are_picked_in_their_order_for_a_row() {
    let mut window = edited(Form::Desk, (1920, 1080), 1.0);
    insert(&mut window, 7, Some("insert:row"));
    let ids = opened(&window).deck.as_ref().expect("a deck").distinct();
    window.click(&format!("present:cards:pick:{}", ids[3]));
    window.click(&format!("present:cards:pick:{}", ids[0]));
    seen(&mut window, "cards");
    window.click("present:cards:find");
    window.hands.dispatch(Input::Query("lantern"));
    assert!(!window.has(&format!("present:cards:pick:{}", ids[3])), "the search shows what it found");
    window.click("present:cards:done");
    let made = present(&window).selection.clone();
    let everything = opened(&window);
    let named = everything.slides.iter().flat_map(|slide| &slide.elements).filter(|e| e.id == made[0]).count();
    assert_eq!(named, 1, "a thing put on a slide of a profile is called what nothing in it was");
    let row = element(&window, &made[0]);
    assert_eq!((row.kind.as_str(), row.cards), (Element::CARDS, vec![ids[3], ids[0]]));
}

/// B843: a dialog that scrolls its own list keeps its field and its actions within reach over a phone's keyboard.
#[test]
fn cards_are_searched_for_over_the_keyboard_of_a_phone_lying_down() {
    let mut window = edited(Form::Desk, (1920, 1080), 1.0);
    insert(&mut window, 7, Some("insert:row"));
    window.hands.low("present:cards:find", Some("present:cards:done"));
}

#[test]
fn a_module_says_what_it_lacks_and_makes_its_slides_after_this_one() {
    let mut window = edited(Form::Desk, (1920, 1400), 1.0);
    let before = opened(&window).slides.len();
    insert(&mut window, 8, Some("modules:SIDING"));
    let adds = foot(&window, "Add to the presentation");
    assert_eq!(window.why_not(&adds).as_deref(), Some("Choose a matchup"));
    window.key("escape");
    insert(&mut window, 8, Some("modules:TECH"));
    let gallery = opened(&window).deck.as_ref().expect("a deck").distinct()[0];
    let name = window.hands.app.builder.cards.by_id(neue_core::model::card::CardId(gallery)).expect("it").name.clone();
    window.click(&asked(&window, &name));
    let why = asked(&window, "Why");
    window.click(&why);
    window.hands.dispatch(Input::Query("Because it is made up"));
    seen(&mut window, "module");
    window.click(&foot(&window, "Add to the presentation"));
    let after = opened(&window);
    assert_eq!(after.slides.len(), before + 1);
    let made = slide(&window);
    assert_eq!(after.index_of(&made.id), Some(1));
    let said: String = made.elements.iter().map(Element::plain_text).collect();
    assert!(said.contains("Because it is made up"), "{said}");
}

#[test]
fn a_tournaments_report_begins_with_the_newest_event() {
    let mut window = edited(Form::Desk, (1920, 1400), 1.0);
    let days = [("a", "2026-03-01"), ("b", "2026-05-09"), ("c", "2026-05-09"), ("d", "2025-12-31")];
    let events = days.map(|(id, date)| {
        let text = format!(r#"{{"id":"{id}","name":"Made-up {id}","date":"{date}"}}"#);
        neue_core::kotlinx::constant::<neue_core::stored::generated::PrepEvent>(&text)
    });
    let doc: neue_core::stored::generated::PrepDoc = neue_core::kotlinx::constant("{}");
    window.prepare(neue_core::stored::generated::PrepDoc { events: events.to_vec(), ..doc });
    insert(&mut window, 8, Some("modules:TOURNAMENT"));
    window.click(&asked(&window, "Made-up b \u{b7} 2026-05-09\u{2026}"));
    // Two of one day stand as they were made.
    let of = |(id, date)| format!("Made-up {id} \u{b7} {date}");
    assert_eq!(window.menu(), [days[1], days[2], days[0], days[3]].map(of));
    assert_eq!(window.chosen(), [of(days[1])]);
}

#[test]
fn a_profile_slide_is_seen_before_it_is_added() {
    let mut window = edited(Form::Desk, (1920, 1400), 1.0);
    insert(&mut window, 2, Some("layouts:profile"));
    seen(&mut window, "profile");
    window.click(&asked(&window, "Card choice\u{2026}"));
    let pair = window.menu().iter().position(|row| row == "Opening pair").expect("a pair");
    window.click(&format!("menu:prop:{pair}"));
    says(&window, "With any of");
    window.click(&asked(&window, "Title"));
    seen(&mut window, "pair");
    window.click(&foot(&window, "Add slide"));
    let made = slide(&window);
    assert_eq!(opened(&window).index_of(&made.id), Some(1));
    assert!(made.elements.iter().any(|e| e.plain_text().contains('%')), "the chance is on it");
}

#[test]
fn an_opening_pair_asks_for_five_cards_and_two_of_them_unlike() {
    for (main, offered) in [(vec![0; 5], false), (vec![0, 0, 0, 1], false), (vec![0, 0, 0, 0, 1], true)] {
        let mut window = edited(Form::Desk, (1920, 1400), 1.0);
        window.hands.app.with(|present: &mut Presentations, _| {
            present.edit("Test", None, |mut p, _| {
                let deck = p.deck.as_mut().expect("its list");
                let own = [deck.main[0], *deck.main.iter().find(|id| **id != deck.main[0]).expect("another")];
                deck.main = main.iter().map(|i: &usize| own[*i]).collect();
                p
            });
        });
        window.settled();
        insert(&mut window, 2, Some("layouts:profile"));
        window.click(&asked(&window, "Card choice\u{2026}"));
        assert_eq!(window.menu().iter().any(|row| row == "Opening pair"), offered, "{main:?}: {:?}", window.menu());
    }
}

/// A made-up picture, a PNG.
fn picture(wide: i32, high: i32) -> Vec<u8> {
    let mut surface = skia_safe::surfaces::raster_n32_premul((wide, high)).expect("a surface");
    surface.canvas().clear(skia_safe::Color::from_rgb(40, 90, 160));
    let png = surface.image_snapshot().encode(None, skia_safe::EncodedImageFormat::PNG, None).expect("a png");
    png.as_bytes().to_vec()
}

#[test]
fn a_picture_dropped_is_added_and_a_detail_of_it_framed() {
    let mut window = blank(Form::Desk, (1920, 1080), 1.0);
    window.hands.app.given("made-up.png", &picture(800, 400));
    window.settled();
    let id = present(&window).selection[0].clone();
    let e = element(&window, &id);
    assert_eq!((e.kind.as_str(), e.w.to_bits(), e.h.to_bits()), (Element::IMAGE, 900_f32.to_bits(), 450_f32.to_bits()));
    // Decoded beside the window, it is waited for before it is framed.
    let name = e.media.clone().expect("its picture");
    let end = Instant::now() + Duration::from_mins(1);
    while !present(&window).settled([name.as_str()]) {
        assert!(Instant::now() < end, "it never came");
        window.settled();
    }
    window.settled();
    window.click(&prop(&window, "Frame picture"));
    let r = window.hands.page.press_at("grip:frame").expect("the picture");
    let at = |x: f32, y: f32| (r[0] + (r[2] - r[0]) * x, r[1] + (r[3] - r[1]) * y);
    pull(&mut window, at(0.25, 0.25), at(0.75, 0.5));
    window.click("present:frame:reveal");
    seen(&mut window, "frame");
    // What is outside the crop is veiled; what is in it, and the ring round each corner, is not.
    let pixels = window.picture();
    let level = |(x, y): (f32, f32)| {
        let at = (y.round() as usize * 1_920 + x.round() as usize) * 4;
        [pixels[at], pixels[at + 1], pixels[at + 2]]
    };
    let (own, veiled) = ([40, 90, 160], level(at(0.1, 0.1)));
    assert_eq!(level(at(0.5, 0.4)), own);
    assert_ne!(veiled, own);
    for outside in [(0.9, 0.4), (0.5, 0.1), (0.5, 0.9), (0.1, 0.9)] {
        assert_eq!(level(at(outside.0, outside.1)), veiled, "{outside:?}");
    }
    for (x, y) in [(0.25, 0.25), (0.75, 0.25), (0.25, 0.5), (0.75, 0.5)] {
        let corner = at(x, y);
        for (dx, dy) in [(-2.0, -2.0), (2.0, 2.0), (2.0, -2.0), (-2.0, 2.0)] {
            assert_eq!(level((corner.0 + dx, corner.1 + dy)), [255; 3], "a corner to take hold of at {x}, {y}");
        }
    }
    window.click("present:frame:apply");
    let slide = slide(&window);
    let pair =
        neue_core::present::picture_detail::pair(&slide, slide.element(&present(&window).selection[0]).expect("it"));
    let crop = pair.expect("the whole and then the detail").last.crop;
    for (a, b) in crop.iter().zip([0.25, 0.25, 0.75, 0.5]) {
        assert!((a - b).abs() < 0.01, "{crop:?}");
    }
}

/// B1315: a picture framed while Ai wrote on another slide was left as it was, with nothing said.
#[test]
fn a_picture_is_framed_though_the_presentation_changed_meanwhile() {
    let framed = |here: bool| {
        let mut window = blank(Form::Desk, (1920, 1080), 1.0);
        window.hands.app.given("made-up.png", &picture(800, 400));
        window.settled();
        let id = present(&window).selection[0].clone();
        let name = element(&window, &id).media.clone().expect("its picture");
        let end = Instant::now() + Duration::from_mins(1);
        while !present(&window).settled([name.as_str()]) {
            assert!(Instant::now() < end, "it never came");
            window.settled();
        }
        window.settled();
        window.click(&prop(&window, "Frame picture"));
        let r = window.hands.page.press_at("grip:frame").expect("the picture");
        let at = |x: f32, y: f32| (r[0] + (r[2] - r[0]) * x, r[1] + (r[3] - r[1]) * y);
        pull(&mut window, at(0.25, 0.25), at(0.75, 0.5));
        let of = slide(&window).id.clone();
        window.hands.app.with(|present: &mut Presentations, _| {
            present.edit("Ai's", None, |p, _| {
                let p = Presentation { creator: "Ai's".into(), ..p };
                if here { present_edits::update_slide(p, &of, |s| Slide { notes: "Ai's".into(), ..s }) } else { p }
            });
        });
        window.settled();
        window.click("present:frame:apply");
        window.settled();
        let cropped = !element(&window, &id).crop.is_empty();
        (cropped, window.mentions("The slide changed meanwhile"))
    };
    assert_eq!(framed(false), (true, false), "a change elsewhere is no matter");
    assert_eq!(framed(true), (false, true), "one of the slide itself is, and it is said");
}

/// The slide is raised until it stands over a soft keyboard (B1298).
#[test]
fn a_slide_written_on_stands_over_a_soft_keyboard() {
    for (form, size, keyboard) in [(Form::Phone { tall: false }, (2100, 945), 525), (Form::Tablet, (3360, 2100), 920)] {
        let mut window = blank(form, size, 2.625);
        window.hands.app.with(|present: &mut Presentations, _| {
            present.selection = vec!["t".into()];
            present.writing = Some("t".into());
        });
        window.settled();
        let ends = |w: &Window| (place(w, (0.0, 0.0)).1, place(w, (1920.0, 1080.0)).1);
        let stood = ends(&window);
        assert!(stood.1 > (size.1 - keyboard) as f32, "{form:?}: it would be under it");
        window.hands.app.ime = keyboard;
        (0..3).for_each(|_| window.settled());
        let (top, foot) = ends(&window);
        assert!(top >= 0.0 && foot <= (size.1 - keyboard) as f32 + 1.0, "{form:?}: {top} to {foot}");
        window.hands.app.ime = 0;
        (0..3).for_each(|_| window.settled());
        assert_eq!(ends(&window), stood, "{form:?}");
    }
}

/// B1459: a slide in the list is painted again as a picture of one of its cards becomes another, and that slide alone; while no
/// picture does, none is, however often the page is laid out.
#[test]
fn a_slide_shows_the_picture_its_cards_have_now() {
    let mut window = desk();
    window.click("present:new");
    window.click("presentnew:structure");
    window.click("menu:presentnew:structure:false");
    window.click("presentnew:make");
    waited(&mut window);
    let paints = |window: &Window| present(window).stands.paints();
    let seen = |window: &mut Window| {
        (0..3).for_each(|_| window.settled());
        sha256::hex(&painted(window.hands.size, |canvas| window.hands.page.paint(canvas)))
    };
    let was = seen(&mut window);
    let before = paints(&window);
    assert_eq!(seen(&mut window), was);
    window.hands.app.faces.put(1, red());
    assert_eq!(seen(&mut window), was, "no card of the deck's is the first of all");
    assert_eq!(paints(&window), before, "nothing on a slide is another");

    let deck = opened(&window).deck.clone().expect("the deck it is of");
    window.hands.app.faces.put(deck.main[0], red());
    assert_ne!(seen(&mut window), was, "the slides show it");
    let once = paints(&window) - before;
    assert!((1..=opened(&window).slides.len() as u64).contains(&once), "{once} painted");
    seen(&mut window);
    assert_eq!(paints(&window) - before, once, "and are kept as they are now");

    // Another artwork is another picture, though both were here already.
    let (card, art) = (deck.main[0], 900_000_999);
    let mut cards = window.hands.app.builder.cards.cards().to_vec();
    cards.iter_mut().filter(|c| c.id.0 == card).for_each(|c| c.alternate_ids = vec![c.id, CardId(art)]);
    window.hands.app.builder.cards = CardIndex::build(cards).into();
    let mut green = skia_safe::surfaces::raster_n32_premul((421, 614)).expect("a surface");
    green.canvas().clear(skia_safe::Color::GREEN);
    window.hands.app.faces.put(art, green.image_snapshot());
    let was = seen(&mut window);
    window.hands.app.update_settings(|s| s.arts.0.push((card, art)));
    assert_ne!(seen(&mut window), was);

    // One that is nowhere is a name, painted once while the slide is on screen; off it that is forgotten, and it is asked
    // for again.
    window.hands.app.faces = neue_pages::faces::Faces::default();
    deck.main.iter().chain(&deck.extra).chain(&deck.side).for_each(|id| {
        window.hands.app.faces.fail(*id);
    });
    seen(&mut window);
    let before = paints(&window);
    for _ in 0..3 {
        seen(&mut window);
        assert!(window.hands.app.faces.settle().contains(&card), "it stands on the slide");
    }
    assert!(window.hands.app.faces.failed(card));
    assert_eq!(paints(&window), before);
    window.hands.app.faces.settle();
    window.hands.app.faces.settle();
    assert!(!window.hands.app.faces.failed(card));
    seen(&mut window);
    assert!(paints(&window) > before, "back on it, it is asked for again");
}

fn red() -> skia_safe::Image {
    let mut surface = skia_safe::surfaces::raster_n32_premul((421, 614)).expect("a surface");
    surface.canvas().clear(skia_safe::Color::RED);
    surface.image_snapshot()
}

/// Whoever hears the page is told which slide is in view, in the list, as one is turned to and while the show plays.
#[test]
fn a_slide_is_known_by_ear() {
    let mut window = desk();
    window.click("present:new");
    window.click("presentnew:make");
    waited(&mut window);
    window.hands.app.listened = true;
    window.settled();
    let heard = |w: &mut Window, name: &str| {
        let was: Vec<u64> = w.hands.app.aloud.said().iter().map(|said| said.id).collect();
        w.key(name);
        w.settled();
        let now = w.hands.app.aloud.said().into_iter().filter(|said| !was.contains(&said.id));
        now.map(|said| said.name).collect::<Vec<_>>().join(" ")
    };
    let p = opened(&window);
    let named = |at: usize| format!("Slide {} of {}, {}", at + 1, p.slides.len(), p.slides[at].title);
    let in_view = |w: &Window| -> Vec<String> {
        let page = w.hands.page.said();
        page.all().iter().filter(|said| said.more.as_deref() == Some("In view")).map(|said| said.name.clone()).collect()
    };
    assert_eq!(in_view(&window), [named(0)]);
    assert_eq!(heard(&mut window, "down"), format!("{}.", named(1)));
    assert_eq!(in_view(&window), [named(1)]);
    assert_eq!(heard(&mut window, "f5"), format!("{}.", named(0)));
    assert_eq!(heard(&mut window, "b"), "The screen is black.");
    assert_eq!(heard(&mut window, "b"), "The slide is shown again.");
    let on = heard(&mut window, "right");
    assert!(on == format!("{}.", named(1)) || on.starts_with("Click 2 of "), "{on}");
}

/// What stands on a slide is worked by the keys alone (B1614): the brackets select one thing after another, Enter writes in its words,
/// Escape lets go, and each is said, with where an arrow has moved it and what Delete took.
#[test]
fn what_stands_on_a_slide_is_worked_by_the_keys() {
    let mut w = desk();
    w.click("present:new");
    w.click("presentnew:make");
    waited(&mut w);
    w.key("down");
    w.hands.app.listened = true;
    w.settled();
    let heard = |w: &mut Window, name: &str| {
        let was: Vec<u64> = w.hands.app.aloud.said().iter().map(|said| said.id).collect();
        w.key(name);
        w.settled();
        let now = w.hands.app.aloud.said().into_iter().filter(|said| !was.contains(&said.id));
        now.map(|said| said.name).collect::<Vec<_>>().join(" ")
    };
    let slide = |w: &Window| present(w).slide().expect("a slide").clone();
    let was = slide(&w);
    let all = was.elements.len();
    assert!(all > 1, "{all} things");
    // Round, each once, and back to the first.
    let mut met = Vec::new();
    for _ in 0..all {
        assert_eq!(heard(&mut w, "bracketright"), "", "the keys are on it, and a reader says it for that, once");
        assert_eq!(present(&w).selection.len(), 1);
        met.push(present(&w).selection[0].clone());
        let on = w.hands.shell.reads_on(&w.hands.app, &w.hands.page).expect("the keys on it");
        assert_eq!(on, format!("present:item:{}", met[met.len() - 1]));
        let page = w.hands.page.said();
        let picked: Vec<String> = page.all().iter().filter(|s| s.on == Some(true)).map(|s| s.name.clone()).collect();
        assert!(picked.iter().any(|name| name.contains(&format!(", {} of {all}", met.len()))), "{picked:?}");
    }
    assert_eq!(met, was.elements.iter().map(|e| e.id.clone()).collect::<Vec<_>>());
    heard(&mut w, "bracketright");
    assert_eq!(present(&w).selection, [met[0].clone()]);
    heard(&mut w, "bracketleft");
    assert_eq!(present(&w).selection, [met[all - 1].clone()]);
    // Words are written in by Enter, and Escape gives the brackets back.
    let worded = was.elements.iter().position(|e| e.kind == Element::TEXT).expect("words");
    while present(&w).selection != [met[worded].clone()] {
        w.key("bracketright");
    }
    w.key("enter");
    assert_eq!(present(&w).writing.as_ref(), Some(&met[worded]));
    w.settled();
    // A reader has come to a field, another thing than the one that was picked, with its words and the caret in them.
    let on = |w: &Window| {
        let on = w.hands.shell.reads_on(&w.hands.app, &w.hands.page).expect("the keys on it");
        assert_eq!(on, format!("present:item:{}", met[worded]));
        let page = w.hands.page.said();
        page.find(page.focused(Some(&on)).expect("told")).expect("it").clone()
    };
    let field = on(&w);
    let words = was.elements[worded].paras.iter().flat_map(|p| &p.runs).map(|r| r.text.as_str()).collect::<String>();
    assert_eq!((field.what, field.value.as_deref()), (What::Field, Some(words.as_str())));
    assert_eq!(field.name, format!("Text, {} of {all}", worded + 1));
    w.hands.dispatch(Input::Typed("Zoë 🂡 b"));
    w.settled();
    w.key("left");
    let (says, caret) = w.hands.shell.written(&mut w.hands.app).expect("its words");
    assert_eq!((says.as_str(), &says[caret.at..], caret.from), ("Zoë 🂡 b", "b", caret.at));
    assert_eq!(on(&w).value.as_deref(), Some("Zoë 🂡 b"));
    w.key("bracketright");
    assert_eq!(present(&w).selection, [met[worded].clone()], "a bracket is a letter there");
    w.key("escape");
    w.settled();
    assert!(present(&w).writing.is_none());
    let item = on(&w);
    assert!(item.what == What::Item && item.id != field.id, "{item:?}");
    let moved = heard(&mut w, "right");
    assert!(moved.contains(" from the left, ") && moved.ends_with(" from the top."), "{moved}");
    assert_eq!(heard(&mut w, "delete"), "Deleted.");
    assert_eq!(slide(&w).elements.len(), all - 1);
    w.key("bracketright");
    assert_eq!(heard(&mut w, "escape"), "Nothing selected.");
    w.hands.dispatch(Input::Key("a", true, false, false));
    w.settled();
    let last = w.hands.app.aloud.said().last().expect("said").name.clone();
    assert_eq!(last, format!("{} things selected.", all - 1));
}

/// None of the keys Kotlin's app has not is a chord its table has where they are live, and the help says each.
#[test]
fn the_app_s_own_keys_take_nobody_s() {
    use neue_core::input::desk_shortcuts::{ALL, OURS};
    for own in OURS {
        assert!(!ALL.iter().any(|row| row.scope == own.scope && row.chord == own.chord), "{own:?}");
    }
    let mut w = desk();
    w.key("f1");
    // Only what is in view is told of it, so it is gone through.
    let mut left: Vec<&str> = OURS.iter().map(|own| own.description).collect();
    for _ in 0..40 {
        left.retain(|words| !w.mentions(words));
        w.key("pagedown");
        w.settled();
    }
    assert!(left.is_empty(), "the help never says {left:?}");
}

/// Enter after a bracket is the slide's and not the button's that Tab was at, which has it again once the thing is let go of.
#[test]
fn enter_after_a_bracket_is_not_the_buttons() {
    let mut w = desk();
    w.click("present:new");
    w.click("presentnew:make");
    waited(&mut w);
    w.key("down");
    w.key("tab");
    let on = |w: &Window| w.hands.shell.reads_on(&w.hands.app, &w.hands.page).expect("the keys on something");
    let (button, page) = (on(&w), w.hands.shell.on());
    let words =
        present(&w).slide().expect("a slide").elements.iter().position(|e| e.kind == Element::TEXT).expect("words");
    for _ in 0..=words {
        w.key("bracketright");
    }
    w.key("enter");
    assert!(present(&w).writing.is_some() && w.hands.shell.on() == page && !w.hands.app.dialog_open());
    w.key("escape");
    w.key("escape");
    assert!(present(&w).selection.is_empty());
    assert_eq!(on(&w), button);
}

/// Every key of the app's own does what its line of the help says, pressed where that line is headed; one added here with nothing done by
/// it falls.
#[test]
fn every_key_of_our_own_does_what_the_help_says() {
    use neue_core::input::desk_shortcuts::{DeskScope, OURS};
    for own in OURS {
        let chord = own.chord;
        let press = |w: &mut Window| {
            w.hands.dispatch(Input::Key(chord.key, chord.ctrl, chord.shift, chord.alt));
            w.settled();
        };
        match own.scope {
            DeskScope::Builder => {
                let mut w = Window::over(Form::Desk, (1920, 1080), 1.0, PageId::Builder);
                w.key("n");
                let held = |w: &Window| w.hands.app.builder.draft.as_ref().expect("a group drawn up").selection.len();
                if chord.key == "down" {
                    press(&mut w);
                    assert!(
                        w.hands.app.builder.selection.is_some() && w.hands.shell.field(&w.hands.app).is_none(),
                        "{own:?}"
                    );
                } else {
                    w.key("down");
                    press(&mut w);
                    assert_eq!(held(&w), 1, "put in: {own:?}");
                    press(&mut w);
                    assert_eq!(held(&w), 0, "taken out: {own:?}");
                }
            }
            DeskScope::PresentEdit => {
                let mut w = desk();
                w.click("present:new");
                w.click("presentnew:make");
                waited(&mut w);
                w.key("down");
                let all: Vec<String> =
                    present(&w).slide().expect("a slide").elements.iter().map(|e| e.id.clone()).collect();
                w.hands.app.with(|p: &mut Presentations, _| p.selection = vec![all[1].clone()]);
                press(&mut w);
                let p = present(&w);
                match chord.key {
                    "bracketright" => assert_eq!(p.selection, [all[2 % all.len()].clone()], "{own:?}"),
                    "bracketleft" => assert_eq!(p.selection, [all[0].clone()], "{own:?}"),
                    "enter" => assert_eq!(p.writing.as_ref(), Some(&all[1]), "{own:?}"),
                    _ => panic!("nothing here presses {own:?}"),
                }
            }
            _ => panic!("nothing here presses {own:?}"),
        }
    }
}

/// In a field of the page the keys that step from thing to thing are letters, on a German keyboard an \u{fc} and a plus: nobody takes them, so
/// the window types them, and nothing on the slide is selected.
#[test]
fn the_brackets_are_letters_in_a_field() {
    let mut w = desk();
    w.click("present:new");
    w.click("presentnew:make");
    waited(&mut w);
    w.settled();
    let presses = w.hands.page.presses();
    let fields: Vec<String> = presses.iter().filter(|(p, _)| p.text).map(|(p, _)| p.name.clone()).collect();
    assert!(fields.len() > 2, "{fields:?}");
    for name in fields {
        w.click(&name);
        w.settled();
        let was = w.hands.shell.field(&w.hands.app).expect("it has the keys").to_string();
        for (key, letter) in [("bracketleft", "\u{fc}"), ("bracketright", "+")] {
            assert!(!w.hands.dispatch(Input::Key(key, false, false, false)).handled, "{name}: {key}");
            w.typed(letter);
        }
        assert_eq!(w.hands.shell.field(&w.hands.app), Some(&*format!("{was}\u{fc}+")), "{name}");
        assert!(present(&w).selection.is_empty(), "{name}");
        w.key("escape");
        w.settled();
    }
}

/// Enter writes in the words a bracket came to though Tab had been on a button, once more after they are let go of too; Tab goes on from
/// the button, and there Enter is its press.
#[test]
fn enter_is_the_words_after_a_bracket_and_the_buttons_after_tab() {
    let mut w = desk();
    w.click("present:new");
    w.click("presentnew:make");
    waited(&mut w);
    w.settled();
    w.key("tab");
    w.key("tab");
    let elements = present(&w).slide().expect("a slide").elements.clone();
    let words = elements.iter().find(|e| e.kind == Element::TEXT).expect("words").id.clone();
    while present(&w).selection != [words.clone()] {
        w.key("bracketright");
        w.settled();
    }
    for _ in 0..2 {
        w.key("enter");
        w.settled();
        assert_eq!(present(&w).writing.as_ref(), Some(&words));
        w.key("escape");
        w.settled();
        assert!(present(&w).writing.is_none());
    }
    w.key("tab");
    w.key("enter");
    w.settled();
    assert!(present(&w).writing.is_none());
}

/// A slide turned to while words are written on another: they are let go of, and no reader is told of a field that is not there.
#[test]
fn words_are_let_go_of_with_their_slide() {
    let mut w = desk();
    w.click("present:new");
    w.click("presentnew:make");
    waited(&mut w);
    w.key("down");
    w.hands.app.listened = true;
    w.settled();
    let words = present(&w).slide().expect("a slide").elements.iter().find(|e| e.kind == Element::TEXT).cloned();
    while present(&w).selection != [words.as_ref().expect("words").id.clone()] {
        w.key("bracketright");
    }
    w.key("enter");
    w.hands.dispatch(Input::Typed("Written"));
    w.settled();
    assert!(w.hands.shell.written(&mut w.hands.app).is_some());
    let was = present(&w).slide_index();
    w.hands.dispatch(Input::Key("m", true, false, false));
    w.settled();
    assert_eq!(present(&w).slide_index(), was + 1, "a new slide");
    assert_eq!(present(&w).writing, None);
    assert_eq!(w.hands.shell.written(&mut w.hands.app), None);
    assert_eq!(w.hands.shell.reads_on(&w.hands.app, &w.hands.page), None);
}

/// A press beside the slide ends the words written on it, as one on the slide does; one on the panel where they are styled does not.
#[test]
fn a_press_beside_the_slide_ends_its_words() {
    for (touch, size, density) in [(false, (1920, 1080), 1.0), (true, (1600, 1000), 1.25)] {
        let form = if touch { Form::Tablet } else { Form::Desk };
        let mut window = blank(form, size, density);
        for at in [(-20.0, 280.0), (-20.0, -20.0), (980.0, 280.0), (500.0, 560.0)] {
            writing(&mut window);
            let at = place(&window, at);
            if touch {
                window.hands.finger(1, FingerPhase::Down, at);
                window.hands.finger(1, FingerPhase::Up, at);
            } else {
                window.click_at(at, Button::Primary);
            }
            assert_eq!(present(&window).writing, None, "{at:?}");
        }
        writing(&mut window);
        let on = window.hands.page.whole("present:canvas").expect("the canvas");
        let at = (on[2] + 3.0, f32::midpoint(on[1], on[3]));
        window.click_at(at, Button::Primary);
        assert_eq!(present(&window).writing.as_deref(), Some("t"), "beside the words' own controls");
    }
}
