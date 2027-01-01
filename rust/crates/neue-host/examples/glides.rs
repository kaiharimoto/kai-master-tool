//! What a frame costs while the deck is on its way: a deck of sixty in three groups, a wheel turned over it, the groups taken out and put
//! away in each of their three arrangements, and one card selected after another. Each frame is one of the window's own: what the clock
//! moved, the page laid out again where that asks for it, and what of it changed painted. The middle one, the worst and how many there were, and
//! how many the window still asked for in three seconds once it was at rest.
//!
//! `cargo build --release -p neue-host --example glides`; with the word `kais`, at the size and the scale of kai's own window. On a slow
//! computer as `tools/rewrite/slow.sh` makes one: one core, two gigabytes.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use neue_core::deck::deck_groups::DeckGroup;
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use neue_host::{Host, Pictures, builder};
use neue_kit::fonts::Fonts;
use neue_pages::desk::{Button, Input, Wheel, WheelSystem};
use skia_safe::{AlphaType, ColorType, ImageInfo, surfaces};

// The other examples use the rest of it.
#[allow(dead_code)]
mod common;
use common::{Slow, Waiting, folder, jpeg, picture};

/// A frame of a screen that shows sixty a second.
const FRAME: Duration = Duration::from_millis(16);
/// Longer than the window waits before it draws all of itself once more, after frames drawn in part.
const RESTS: Duration = Duration::from_secs(4);

/// One frame, where the window asks for one: how long it took.
fn frame(slow: &mut Slow) -> Option<Duration> {
    let began = Instant::now();
    slow.host.tick();
    if !slow.host.take_redraw() {
        return None;
    }
    slow.host.lay_out().expect("a page");
    let boxes = slow.host.changed();
    slow.host.paint_changed(slow.surface.canvas(), boxes.as_deref());
    Some(began.elapsed())
}

/// Frames for `long`, sixty a second at most: how long each took that was asked for.
fn frames(slow: &mut Slow, long: Duration) -> Vec<Duration> {
    let (until, mut took) = (Instant::now() + long, Vec::new());
    while Instant::now() < until {
        let began = Instant::now();
        took.extend(frame(slow));
        std::thread::sleep(FRAME.saturating_sub(began.elapsed()));
    }
    took
}

fn middle(slow: &mut Slow, name: &str) -> (f32, f32) {
    let page = &slow.host.lay_out().expect("a page").placed;
    let card = || page.targets(name).into_iter().find(|(own, _)| own == name).map(|(_, r)| r);
    let r = page.press_at(name).or_else(card).unwrap_or_else(|| panic!("no {name}"));
    (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]))
}

fn clicked(slow: &mut Slow, (x, y): (f32, f32)) {
    slow.host.dispatch(Input::Pressed(x, y, Button::Primary, false));
    slow.host.dispatch(Input::Released(x, y, Button::Primary));
}

/// The groups taken out or put away by their button, which stands somewhere else as the deck is wider or narrower.
fn turned(slow: &mut Slow) {
    let (at, was) = (middle(slow, "deck:groups"), slow.host.app.builder.groups_on);
    slow.host.dispatch(Input::Moved(at.0, at.1));
    clicked(slow, at);
    assert_ne!(slow.host.app.builder.groups_on, was, "they turned");
}

/// `does` ten times, each followed by a while of frames and a rest that is not counted. A line of what the frames took.
fn measured(slow: &mut Slow, name: &str, mut does: impl FnMut(&mut Slow, usize)) {
    let mut took = Vec::new();
    for i in 0..10 {
        does(slow, i);
        took.extend(frames(slow, Duration::from_millis(700)));
        frames(slow, Duration::from_millis(1_600));
    }
    frames(slow, RESTS);
    let after = frames(slow, Duration::from_secs(3)).len();
    took.sort();
    let at = |part: usize| took[(took.len() * part / 100).min(took.len() - 1)].as_secs_f64() * 1000.0;
    println!(
        "{name:34} middle {:6.1}  p95 {:6.1}  worst {:6.1}  of {:4}  at rest {after}",
        at(50),
        at(95),
        at(100),
        took.len()
    );
}

fn main() {
    let kais = std::env::args().nth(1).as_deref() == Some("kais");
    let (size, scale) = if kais { ((2560, 1380), 1.25) } else { ((1920, 1080), 1.0) };
    let (_dir, root) = folder();
    let info = ImageInfo::new(size, ColorType::BGRA8888, AlphaType::Premul, None);
    let surface = surfaces::raster(&info, None, None).expect("a picture to draw in");
    let waiting = Rc::new(RefCell::new(Vec::new()));
    let asked: Box<dyn Pictures> = Box::new(Waiting(Rc::clone(&waiting)));
    let mut host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(&root)), Some(asked), Box::new(|_| {}));
    host.app.update_settings(|s| {
        s.ai.enabled = false;
        s.scale = scale;
    });
    let ids: Vec<CardId> = (0..90).map(|n| CardId(910_000_100 + n)).collect();
    let state = &mut host.app.builder;
    state.deck = Deck { main: ids[..60].to_vec(), extra: ids[60..75].to_vec(), side: ids[75..].to_vec() };
    let groups = &mut state.groups.groups;
    for (i, name) in ["Openers", "Answers", "Payoffs"].into_iter().enumerate() {
        let order = i32::try_from(i).expect("few");
        *groups = groups.upsert(DeckGroup { id: name.into(), name: name.into(), color: order, order });
        for id in ids[..60].iter().skip(i * 18).take(18) {
            *groups = groups.assign_card(*id, Some(name), &ids[..60], |id| id);
        }
    }
    host.set_window(size.0 as u32, size.1 as u32, scale);
    let mut slow = Slow { host, surface, waiting, jpeg: jpeg() };
    slow.whole();
    let deck = middle(&mut slow, "card:main:25");
    let away = |slow: &mut Slow| {
        let button = middle(slow, "deck:groups");
        slow.host.dispatch(Input::Moved(button.0, button.1));
        slow.whole();
        frames(slow, RESTS);
    };
    for how in ["AS_IS", "FITTED", "SEPARATE"] {
        slow.host.app.update_settings(|s| s.group_arrangement = how.into());
        slow.host.invalidate();
        away(&mut slow);
        for out in [false, true] {
            assert_eq!(slow.host.app.builder.groups_on, out);
            slow.host.dispatch(Input::Moved(deck.0, deck.1));
            frames(&mut slow, RESTS);
            measured(&mut slow, &format!("{how}, {}: the wheel", if out { "out" } else { "in" }), |slow, i| {
                let notches = if i % 2 == 0 { 1.0 } else { -1.0 };
                slow.host.dispatch(Input::Wheel(Wheel {
                    notches,
                    shift: false,
                    system: WheelSystem::Windows,
                    lines: 3.0,
                }));
            });
            measured(&mut slow, &format!("{how}, {}: a card selected", if out { "out" } else { "in" }), |slow, i| {
                let at = middle(slow, if i % 2 == 0 { "card:main:12" } else { "card:main:40" });
                slow.host.dispatch(Input::Moved(at.0, at.1));
                frames(slow, Duration::from_secs(1));
                clicked(slow, at);
            });
            away(&mut slow);
            if !out {
                measured(&mut slow, &format!("{how}: the groups out and in"), |slow, _| turned(slow));
                picture(&mut slow.surface, &format!("{how}-in.png"));
            }
            turned(&mut slow);
            frames(&mut slow, RESTS);
            picture(&mut slow.surface, &format!("{how}-{}.png", if out { "in" } else { "out" }));
        }
    }
}
