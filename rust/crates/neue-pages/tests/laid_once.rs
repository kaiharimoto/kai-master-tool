//! One press, one notch of the wheel and one letter lay a page out once each, and what is drawn is the page laid out afresh,
//! pixel for pixel. Laid out a second time, as each was that needed something of what the first brought, it costs as much again.
//!
//! What each takes, by instructions, which another program at work does not move:
//! `NEUE_LAID="World wheel" valgrind --tool=callgrind --collect-atstart=no --toggle-collect='*laid_once::counted*'
//! <the test's program> --ignored --exact what_each_takes`

mod common;

use common::demo;
use common::hands::Hands;
use common::shootout::{self as made_up, Ask};
use common::window::{Window, painted};
use common::worlds;
use neue_core::ai::report::book::guide_book;
use neue_core::world::desk::app_ref::BuiltInApp;
use neue_core::world::world::YOU;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input, Wheel, WheelSystem};
use neue_pages::library;
use neue_pages::prep::{Prep, Tab};
use neue_pages::reader::{page as reader, shelf};
use neue_pages::shell::{App, Drawn, PageId};
use neue_pages::shootout::View;
use neue_pages::world::{LineKind, Worlds};

const SIZE: (i32, i32) = (1366, 768);
const PAGES: [&str; 5] = ["Prep", "Shootout", "World", "Reader", "Settings"];

fn bare(page: PageId, seeds: impl FnOnce(&mut Window)) -> Window {
    // The settings of a topic are few: they are scrolled in a window less tall.
    let size = if page == PageId::Settings { (SIZE.0, 420) } else { SIZE };
    let mut w = Window::over(Form::Desk, size, 1.0, PageId::Builder);
    seeds(&mut w);
    w.go(page);
    w.settled();
    w
}

/// A page as it is worked in, and what is pressed, where the wheel is turned and what is written in.
fn opened(page: &str, what: &str) -> (Window, [&'static str; 3]) {
    match page {
        "Prep" => {
            let w = bare(PageId::Prep, |w| {
                demo::prep(&mut w.hands.app);
                w.hands.app.with(|prep: &mut Prep, _| prep.tab = Tab::Plan);
            });
            (w, ["prep:tab:1", "prep:in:name", "prep:in:name"])
        }
        "Shootout" => {
            let view = if what == "letter" { View::Trial } else { View::Results };
            let w = bare(PageId::Shootout, |w| {
                let ids = w.ids();
                made_up::demo(&mut w.hands.app, &ids[0], Some(ids[1].as_str()), &Ask::of(20, view));
            });
            (w, ["shootout:results", "", ""])
        }
        "World" => {
            let mut w = bare(PageId::World, |w| worlds::seed(&mut w.hands.app, false));
            let text = (0..200).map(|i| format!("line {i}")).collect::<Vec<_>>().join("\n");
            w.hands.app.with(|x: &mut Worlds, app: &mut App| {
                x.write(app, "long.js", &text, YOU).expect("written");
                x.open_in_editor(app, "long.js");
                (0..200).for_each(|i| x.line(LineKind::Out, format!("out {i}")));
                x.desk.open(&BuiltInApp::Editor.app());
            });
            w.settled();
            (w, ["world:apps", "world:field:code", "world:field:code"])
        }
        "Reader" => {
            let mut w = Window::over(Form::Desk, SIZE, 1.0, PageId::Builder);
            let app = &mut w.hands.app;
            library::save_builder(app).expect("the deck is saved");
            let deck = app.builder.deck_id.clone().expect("a kept deck");
            let guide = include_str!("../../../../fixtures/ui/reader/guide.json");
            shelf::write(app, &guide_book::path(&deck), guide).expect("the guide is written");
            reader::open(app, None);
            (0..3).for_each(|_| w.settled());
            w.click("reader:contents");
            w.settled();
            (w, ["reader:edit", "", "reader:find"])
        }
        _ => {
            let mut w = bare(PageId::Settings, |_| {});
            // A family whose settings are more than are seen at once.
            let long = |w: &Window| w.hands.page.scroll("scroll:settings:detail").is_some_and(|(_, most)| most > 20);
            for family in 0..6 {
                if !long(&w) {
                    w.click(&format!("settings:family:{family}"));
                }
            }
            assert!(long(&w), "one of them is");
            (w, ["settings:family:5", "", "settings:find"])
        }
    }
}

/// `input` as a window takes it, and how many times it laid the page out. What it left drawn is what is drawn afresh.
fn laid(hands: &mut Hands, input: Input<'_>) -> usize {
    let drawn = Drawn { placed: &hands.page, size: hands.size, density: hands.kit.density };
    let outcome = hands.shell.input(&mut hands.app, &drawn, input, hands.clock);
    hands.clock += 40;
    if !outcome.redraw {
        return 0;
    }
    let (width, height) = hands.size;
    let mut times = 0;
    let mut page = loop {
        hands.shell.prepare(&mut hands.app);
        let page = hands.shell.lay_out(&hands.kit, &hands.app, width, height);
        times += 1;
        let drawn = Drawn { placed: &page, size: hands.size, density: hands.kit.density };
        if !hands.shell.settle(&mut hands.app, &drawn) {
            break page;
        }
    };
    let once = painted(hands.size, |canvas| page.paint(canvas));
    hands.lay_out();
    let afresh = painted(hands.size, |canvas| hands.page.paint(canvas));
    assert!(once == afresh, "{input:?}: drawn as it is afresh");
    times
}

fn wheel(notches: f32) -> Input<'static> {
    Input::Wheel(Wheel { notches, shift: false, system: WheelSystem::Windows, lines: 3.0 })
}

/// The inputs of one of the three, in order.
fn inputs(w: &Window, what: &str, [pressed, over, written]: [&str; 3]) -> Vec<Input<'static>> {
    let press = |name: &str| {
        let (x, y) = w.at(name);
        vec![Input::Moved(x, y), Input::Pressed(x, y, Button::Primary, false), Input::Released(x, y, Button::Primary)]
    };
    match what {
        "press" => press(pressed),
        "wheel" => {
            let (width, height) = (w.hands.size.0 as f32, w.hands.size.1 as f32);
            let (x, y) = if over.is_empty() { (width * 0.7, height * 0.6) } else { w.at(over) };
            vec![Input::Moved(x, y), wheel(1.0), wheel(1.0), wheel(-1.0)]
        }
        // Shootout is answered by its keys.
        _ if written.is_empty() => ["1", "2"].map(|key| Input::Key(key, false, false, false)).to_vec(),
        _ => press(written).into_iter().chain([Input::Typed("a"), Input::Typed("b")]).collect(),
    }
}

#[test]
fn a_press_a_notch_and_a_letter_lay_a_page_out_once() {
    let mut wrong = Vec::new();
    for page in PAGES {
        for what in ["press", "wheel", "letter"] {
            let (mut w, names) = opened(page, what);
            let mut most = 0;
            for input in inputs(&w, what, names) {
                let times = laid(&mut w.hands, input);
                most = most.max(times);
                if times > 1 {
                    wrong.push(format!("{page}, a {what}: {input:?} laid it out {times} times"));
                }
            }
            if most == 0 {
                wrong.push(format!("{page}, a {what}: nothing came of it"));
            }
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[inline(never)]
fn counted(hands: &mut Hands, inputs: &[Input<'_>]) {
    for input in inputs {
        hands.dispatch(*input);
        hands.clock += 40;
    }
}

#[test]
#[ignore = "a measure, for a program that counts"]
fn what_each_takes() {
    let asked = std::env::var("NEUE_LAID").unwrap_or_else(|_| "Prep press".into());
    let (page, what) = asked.split_once(' ').expect("a page and what is done");
    let (mut w, names) = opened(page, what);
    let inputs = inputs(&w, what, names);
    let last = inputs.len() - 1;
    // What leads to it is not counted: the pointer brought there, and the field given the keys.
    for input in &inputs[..last] {
        w.hands.dispatch(*input);
        w.hands.clock += 40;
    }
    counted(&mut w.hands, &inputs[last..]);
}
