//! Chessy's copies: drawn as Kotlin's studio draws them (`tools/shoot.sh --chessy=copies`, their faces left out, for a live
//! face is never the same twice), standing beside what Ai's tools work on in the window itself, and asking for no more ticks
//! than their blinks and their faces need.
#![cfg(target_os = "linux")]

use neue_pages_common as common;

use std::path::PathBuf;

use common::window::Window;
use neue_core::ai::chessy::chessy_crew::{BLINK_MS, LINGER_MS};
use neue_kit::fonts::Fonts;
use neue_kit::kit::Kit;
use neue_kit::layout::{Constraints, Modifier, Node, Placed, measure};
use neue_kit::tokens::{Look, tokens};
use neue_pages::chessy::crew::{Crew, spot};
use neue_pages::chessy::pictures::Pictures;
use neue_pages::chessy::stage;
use neue_pages::desk::Input;
use neue_pages::shell::{Ambient, Drawn, PageId};
use neue_specimen::picture::{Picture, distance};
use skia_safe::{AlphaType, Color, ColorType, ImageInfo, surfaces};

const LONG: &str = "Looking through every card there is for one that answers a banisher and is not a hand trap, which is not \
                    a short list at all";

/// Sends the crew one more, and draws the window with her in it.
fn sent(window: &mut Window, tool: &str, line: &str) -> Option<i32> {
    let hands = &mut window.hands;
    hands.app.update_settings(|s| s.ai.persona = "chessy".into());
    let drawn = Drawn { placed: &hands.page, size: hands.size, density: hands.kit.density };
    let id = hands.app.with(|crew: &mut Crew, _| crew.act(&drawn, (tool, None), line, hands.clock));
    hands.lay_out();
    id
}

fn done(window: &mut Window, id: Option<i32>, summary: &str, failed: bool) {
    let clock = window.hands.clock;
    window.hands.app.with(|crew: &mut Crew, _| crew.done(id.expect("sent"), summary, failed, clock));
    window.hands.lay_out();
}

/// Her pictures asked for and here.
fn dressed(window: &mut Window) {
    window.hands.app.with(|pictures: &mut Pictures, _| {
        // Decoded on a thread of their own, which a busy machine keeps waiting.
        for _ in 0..24_000 {
            pictures.follow();
            if pictures.here().is_some() {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("her pictures never came");
    });
}

/// A window 900 by 640 with three places on it and nothing else.
fn blank(density: f32) -> Placed {
    let px = |dp: i32| (dp as f32 * density) as i32;
    let places = [("deck", [300, 300, 160, 90]), ("pool", [40, 20, 120, 60]), ("undo", [760, 600, 60, 24])];
    let boxes = places.map(|(name, [_, _, w, h])| {
        Node::space().outside(vec![Modifier::Named(spot(name)), Modifier::Width(px(w)), Modifier::Height(px(h))])
    });
    let at = places.map(|(_, [x, y, ..])| (px(x), px(y)));
    measure(&Node::place(at.to_vec(), Vec::from(boxes)), Constraints::fixed(px(900), px(640)))
}

/// How long until her whole pictures are let go of: one tick is asked for it, and nothing is drawn.
const WHOLE_MS: i64 = 61_000;

#[test]
fn what_they_say_stands_on_paper_whatever_is_under_it() {
    let placed = blank(1.0);
    let kit = Kit::new(Fonts::new().expect("the fonts"), *tokens().colors(Look::Light, false), 1.0);
    let mut crew = Crew::default();
    let drawn = Drawn { placed: &placed, size: (900, 640), density: 1.0 };
    crew.act(&drawn, ("edit_deck", None), "Editing the deck", 0);
    crew.tick(1_000, &Ambient::default());
    let mut surface = surfaces::raster_n32_premul((900, 640)).expect("a surface");
    surface.canvas().clear(Color::RED);
    measure(&crew.draw(&kit, None, 900).expect("one of her"), Constraints::fixed(900, 640)).paint(surface.canvas());
    let pixels = surface.peek_pixels().expect("its pixels");
    let paper = (0..640).flat_map(|y| (0..900).map(move |x| (x, y))).filter(|at| pixels.get_color(*at) == Color::WHITE);
    let paper = paper.count();
    assert!((1_500..8_000).contains(&paper), "a line's box, and no more: {paper}");
}

#[test]
fn they_are_drawn_as_kotlins() {
    for density in [1.0, 2.0] {
        let placed = blank(density);
        let size = (placed.bounds.width, placed.bounds.height);
        let kit = Kit::new(Fonts::new().expect("the fonts"), *tokens().colors(Look::Light, false), density);
        let drawn = Drawn { placed: &placed, size, density };
        let mut crew = Crew::default();
        for (tool, line) in [("edit_deck", "Editing the deck"), ("search_cards", LONG), ("undo", "Taking that back")] {
            assert!(crew.act(&drawn, (tool, None), line, 0).is_some());
        }
        crew.tick(1_000, &Ambient::default());
        let info = ImageInfo::new(size, ColorType::RGBA8888, AlphaType::Premul, None);
        let mut surface = surfaces::raster(&info, None, None).expect("a surface");
        surface.canvas().clear(Color::WHITE);
        let layer = crew.draw(&kit, None, size.0).expect("three of her");
        measure(&layer, Constraints::fixed(size.0, size.1)).paint(surface.canvas());
        let pixels = surface.peek_pixels().expect("its pixels");
        let ours = Picture::new(size.0 as u32, size.1 as u32, pixels.bytes().expect("bytes").to_vec()).expect("one");
        let name = format!("chessy-copies-{density}.png");
        if let Ok(out) = std::env::var("NEUE_SHOTS_OUT") {
            std::fs::write(format!("{out}/{name}"), ours.encode().expect("a PNG")).expect("written");
        }
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/ai").join(&name);
        let theirs = Picture::decode(&std::fs::read(&path).expect("the studio's picture")).expect("a PNG");
        assert_eq!((theirs.width(), theirs.height()), (ours.width(), ours.height()));
        let faces = crew.stands();
        assert_eq!(faces.len(), 3);
        // By squares of 100 dp, so that blank paper hides nothing; the slice's own bounds, stated before its first
        // comparison.
        let square = (100.0 * density) as u32;
        for (left, top) in (0..9).flat_map(|i| (0..7).map(move |j| (i * square, j * square))) {
            let (mut sum, mut seen, mut all) = (0.0, 0.0, 0.0);
            for y in top..(top + square).min(ours.height()) {
                for x in left..left + square {
                    if faces.iter().any(|at| at.contains(x as f32, y as f32)) {
                        continue;
                    }
                    let most = distance(theirs.rgb(x, y), ours.rgb(x, y));
                    sum += f64::from(most);
                    seen += f64::from(u8::from(most > 32));
                    all += 1.0;
                }
            }
            let (mean, share) = (sum / f64::max(all, 1.0), seen / f64::max(all, 1.0));
            assert!(
                mean <= 1.0 && share <= 0.005,
                "{density}, the square at {left}, {top}: {mean:.4} on average, {:.4} % seen",
                share * 100.0
            );
        }
    }
}

#[test]
fn a_copy_stands_beside_what_a_tool_works_on_and_says_it() {
    let mut window = Window::desk(PageId::Builder);
    assert_eq!(sent(&mut window, "list_webs", "Reading"), None, "the index is folded away: no place to point");
    window.hands.app.update_settings(|settings| settings.rail_pinned = true);
    window.settled();
    let presses = window.hands.page.presses().len();
    for (tool, line) in [("edit_deck", "Editing"), ("undo", "Taking back"), ("list_webs", "Reading the field")] {
        let id = sent(&mut window, tool, line);
        assert!(id.is_some(), "{tool} has a place here");
        assert!(window.mentions(line), "{tool}");
        done(&mut window, id, "", false);
        window.hands.wait(LINGER_MS + 100);
        assert!(!window.mentions(line), "she is gone and her words with her");
    }
    let mine = window.hands.app.held::<Crew>().expect("made");
    assert!(mine.is_empty());
    sent(&mut window, "edit_deck", "Editing");
    assert_eq!(window.hands.page.presses().len(), presses, "nothing of her takes a press");
    assert_eq!(sent(&mut window, "calculate", "Counting"), None, "that has no place, and nobody comes");
}

#[test]
fn what_came_of_it_is_said_and_a_fourth_sends_the_oldest_away() {
    let mut window = Window::desk(PageId::Builder);
    let first = sent(&mut window, "edit_deck", "First");
    done(&mut window, first, "Added one", false);
    assert!(window.mentions("Added one") && !window.mentions("First"));
    window.hands.clock += 10;
    sent(&mut window, "search_cards", "Second");
    sent(&mut window, "undo", "Third");
    assert!(window.mentions("Added one"));
    sent(&mut window, "export_deck", "Fourth");
    window.hands.wait(BLINK_MS + 40);
    assert!(!window.mentions("Added one"), "the oldest made room");
    for words in ["Second", "Third", "Fourth"] {
        assert!(window.mentions(words), "{words}");
    }
    // Ai turned off, or the assistant again: none of them is over the window, nor asks for a frame.
    let sets: [fn(&mut Window, bool); 2] = [
        |window, on| window.hands.app.update_settings(|s| s.ai.enabled = on),
        |window, on| window.hands.app.update_settings(|s| s.ai.persona = if on { "chessy" } else { "ai" }.into()),
    ];
    // Her whole pictures, where they came already, ask to be let go of a minute on: that is no frame of anybody's.
    let soon = |window: &Window| {
        let now = window.hands.clock;
        stage::wakes(&window.hands.app, now).filter(|at| *at < now + 10_000)
    };
    for set in sets {
        set(&mut window, false);
        window.hands.lay_out();
        assert!(!window.mentions("Fourth"));
        assert_eq!(soon(&window), None);
        set(&mut window, true);
        window.hands.lay_out();
        assert!(window.mentions("Fourth"));
        assert!(soon(&window).is_some());
    }
}

#[test]
fn standing_they_ask_for_their_faces_alone_and_at_rest_only_to_be_let_go() {
    let mut window = Window::desk(PageId::Builder);
    dressed(&mut window);
    window.hands.app.ambient.input(window.hands.clock);
    let id = sent(&mut window, "edit_deck", "Editing");
    window.hands.wait(3_000);
    // Three seconds of a face: a calm step is every 67 ms, and a lively one every 17.
    let mut ticks = 0;
    let until = window.hands.clock + 2_000;
    while let Some(at) = window.hands.shell.wakes(&window.hands.app, window.hands.clock).filter(|at| *at < until) {
        assert!(at >= window.hands.clock, "never a time gone by");
        window.hands.clock = at.max(window.hands.clock + 1);
        window.hands.dispatch(Input::Tick);
        ticks += 1;
    }
    assert!((10..=120).contains(&ticks), "{ticks} in two seconds");
    window.hands.app.ambient.rest();
    window.hands.wait(WHOLE_MS);
    let asks = window.hands.shell.wakes(&window.hands.app, window.hands.clock);
    assert_eq!(asks, None, "nobody there: she holds still");
    done(&mut window, id, "Done", false);
    let asks = window.hands.shell.wakes(&window.hands.app, window.hands.clock);
    assert_eq!(asks, Some(window.hands.clock + LINGER_MS), "only when she is to go");
    window.hands.wait(LINGER_MS);
    assert!(window.hands.app.held::<Crew>().expect("made").is_empty(), "and none pile up through a night");
    assert_eq!(window.hands.shell.wakes(&window.hands.app, window.hands.clock), None);
}
