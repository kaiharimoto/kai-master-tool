//! What a frame of the builder costs on large screens, drawn on the processor as every desk's window is (`docs/release/SLOW.md`):
//! at rest, its pool scrolled, the pointer moving over the deck, and deep zen. One line of JSON a screen, the middle frame and
//! the one that nineteen of twenty are under, in milliseconds.
//!
//! `cargo build --release -p neue-host --example large`, then `taskset -c 0-3 target/release/examples/large`

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use neue_host::{Host, Pictures, builder};
use neue_kit::fonts::Fonts;
use neue_pages::desk::{Input, Wheel, WheelSystem};
use neue_profile::DataRoot;
use skia_safe::{AlphaType, ColorType, ImageInfo, surfaces};

#[allow(dead_code)] // What the other example alone uses.
mod common;
use common::{Slow, Waiting, folder, jpeg, picture, spread};

/// `n` frames as a window draws them: the clock told, then the page laid out where it is owed and painted. What a frame waits
/// for is not counted.
fn live(slow: &mut Slow, n: usize, mut change: impl FnMut(&mut Host, usize)) -> (f64, f64) {
    let mut times = Vec::new();
    for i in 0..n {
        let began = Instant::now();
        change(&mut slow.host, i);
        slow.host.tick();
        slow.draw();
        let took = began.elapsed();
        times.push(took);
        std::thread::sleep(Duration::from_millis(16).saturating_sub(took));
    }
    spread(times)
}

fn screen(root: &DataRoot, (width, height): (i32, i32), density: f32) {
    let info = ImageInfo::new((width, height), ColorType::BGRA8888, AlphaType::Premul, None);
    let surface = surfaces::raster(&info, None, None).expect("a picture to draw in");
    let waiting = Rc::new(RefCell::new(Vec::new()));
    let asked: Box<dyn Pictures> = Box::new(Waiting(Rc::clone(&waiting)));
    let host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(root)), Some(asked), Box::new(|_| {}));
    let mut slow = Slow { host, surface, waiting, jpeg: jpeg() };
    slow.host.set_window(width as u32, height as u32, density);
    slow.host.set_focused(true);
    slow.whole();
    let rest = slow.frames(30, |_, _| {});
    picture(&mut slow.surface, &format!("rest-{width}.png"));

    let middle = |r: [f32; 4]| (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]));
    let targets = |host: &mut Host, of: &str| {
        let shown = host.lay_out().expect("the builder").placed.targets(of);
        shown.into_iter().map(|(_, r)| middle(r)).collect::<Vec<_>>()
    };
    let pool = targets(&mut slow.host, "wheel:pool")[0];
    slow.host.dispatch(Input::Moved(pool.0, pool.1));
    let scroll = slow.frames(60, |host, _| {
        host.dispatch(Input::Wheel(Wheel { notches: 1.0, shift: false, system: WheelSystem::Windows, lines: 3.0 }));
    });
    picture(&mut slow.surface, &format!("scrolled-{width}.png"));

    // Across the main deck and back, a card's quarter a frame.
    let deck = targets(&mut slow.host, "card:main:");
    assert!(deck.len() > 20, "the deck is on show");
    let (from, to) = (deck[0], deck[deck.len() / 2]);
    let pointer = live(&mut slow, 120, |host, i| {
        let part = (i % 60) as f32 / 60.0;
        host.dispatch(Input::Moved(from.0 + (to.0 - from.0) * part, from.1 + (to.1 - from.1) * part));
    });
    picture(&mut slow.surface, &format!("pointer-{width}.png"));

    slow.host.dispatch(Input::Left);
    slow.host.dispatch(Input::Key("f11", false, false, false));
    slow.host.dispatch(Input::Key("z", false, false, false));
    // Until the deck has come to the middle and floats.
    live(&mut slow, 240, |_, _| {});
    assert!(slow.host.app.zen.deep(), "in zen");
    let zen = live(&mut slow, 120, |_, _| {});
    picture(&mut slow.surface, &format!("zen-{width}.png"));

    let two = |(half, most): (f64, f64)| format!("[{half:.1},{most:.1}]");
    println!(
        "{{\"width\":{width},\"restMs\":{},\"scrollMs\":{},\"pointerMs\":{},\"zenMs\":{},\"peakMb\":{}}}",
        two(rest),
        two(scroll),
        two(pointer),
        two(zen),
        common::peak()
    );
}

fn main() {
    let (_dir, root) = folder();
    screen(&root, (2560, 1440), 1.0);
    screen(&root, (3840, 2160), 1.5);
}
