//! The soak: frame after frame of every page there is, with nobody there and with everything moving, and the memory held to
//! what it was (`docs/PERFORMANCE.md` §1). What Kotlin's app leaked was a few bytes a frame, and it drew a night of them.
//!
//! As a test it draws [`FRAMES`] of each page in each window. `NEUE_SOAK_FRAMES=100000` draws that many instead, and
//! `NEUE_SOAK_WINDOW=desk` only one window's; run it alone and built as it ships, since the memory read is the whole process's:
//!
//! ```bash
//! NEUE_SOAK_FRAMES=100000 cargo test --release -p neue-app soak -- --nocapture --test-threads=1
//! ```

//! `NEUE_SOAK_WHOLE=1` draws them at the window's own size with a picture for every card, as somebody has them, and says what is
//! held at every tenth of the frames: what the app keeps of its pictures, their foil and its words then fills, and is seen to end.

use std::path::PathBuf;
use std::time::Instant;

use neue_core::duel::log::{DuelHeader, SeatSetup};
use neue_host::{Host, builder, seed};
use neue_kit::fonts::Fonts;
use neue_pages::desk::{Button, Input, Wheel, WheelSystem};
use neue_pages::pages::duel::duels::Duels;
use neue_pages::shell::PageId;
use neue_profile::DataRoot;
use skia_safe::{Color, Surface, surfaces};

use crate::memory;

/// The frames of one page in one window, where nobody says how many.
const FRAMES: u32 = 300;
/// What a page may hold more at the end than after its first frames, in MB. Kotlin's leak at its least, 34 KB a frame, is 10 MB
/// over the fewest frames this draws.
const GROWS: u64 = 8;
/// The frames of one duel. It grows with every move, log and all, as it should: one played for a night would measure that.
const DUEL: u32 = 1_000;
/// How many times over a page has to grow as much to be a leak.
const ROUNDS: usize = 3;
/// The frames before the memory is first read: what a page makes once is made in them.
const WARM: u32 = 100;

/// The windows, by name: their size, their pixels a dp and whether a finger works them.
const WINDOWS: [(&str, u32, u32, f32, bool); 3] =
    [("desk", 1600, 900, 1.0, false), ("tablet", 2560, 1600, 2.0, true), ("phone", 1080, 2400, 2.625, true)];

fn held() -> u64 {
    memory::read().process().expect("this system says what the process holds")
}

/// What somebody at the window does in its `n`th frame: the pointer crosses everything, the wheel turns, the window changes its
/// size and its look, menus and the palette open and close, words are typed, and a card is pressed.
fn moves(host: &mut Host, n: u32, (width, height): (u32, u32)) {
    let at = |step: u32, size: u32| ((n * step) % size.max(1)) as f32;
    let (x, y) = (at(37, width), at(23, height));
    host.dispatch(Input::Moved(x, y));
    match n % 40 {
        3 | 23 => {
            let notches = if n % 80 < 40 { 1.0 } else { -1.0 };
            host.dispatch(Input::Wheel(Wheel {
                notches,
                shift: n.is_multiple_of(3),
                system: WheelSystem::Linux,
                lines: 3.0,
            }));
        }
        7 => _ = host.dispatch(Input::Pressed(x, y, Button::Secondary, false)),
        8 => _ = host.dispatch(Input::Released(x, y, Button::Secondary)),
        11 | 21 | 31 => _ = host.dispatch(Input::Key("escape", false, false, false)),
        15 => _ = host.dispatch(Input::Key("k", true, false, false)),
        17 => _ = host.dispatch(Input::Typed("lantern")),
        27 => host.set_window(width - n % 5, height, host.window().map_or(1.0, |window| window.density)),
        33 => host.app.note(format!("a note {n}")),
        _ => {}
    }
    host.dispatch(Input::Tick);
}

/// A duel in play between two hands of the deck in the builder, so that the table drawn has cards on it.
fn deal(host: &mut Host) {
    let ids = |cards: &[neue_core::model::card::CardId]| cards.iter().map(|card| card.0).collect::<Vec<i32>>();
    let deck = &host.app.builder.deck;
    let seat = |name: &str| SeatSetup {
        name: name.into(),
        main: ids(&deck.main),
        extra: ids(&deck.extra),
        ..SeatSetup::default()
    };
    let header =
        DuelHeader { id: "soak".into(), seed: 41, seats: vec![seat("You"), seat("Rival")], ..DuelHeader::default() };
    host.app.with::<Duels, _>(|duels, app| duels.start(app, &header));
    assert!(host.app.held::<Duels>().is_some_and(|duels| duels.state().is_some()), "a duel is in play");
}

/// One frame, laid out anew and painted whole.
fn draw(host: &mut Host, surface: &mut Surface) {
    host.invalidate();
    host.take_redraw();
    host.lay_out().expect("a page");
    host.paint(surface.canvas());
}

/// A picture for every card there is, none like another.
fn pictures(host: &mut Host) {
    let cards: Vec<i32> = host.app.builder.cards.cards().iter().map(|card| card.id.0).collect();
    for id in cards {
        let mut surface = surfaces::raster_n32_premul((421, 614)).expect("a picture");
        let shade = |by: i32| (id.wrapping_mul(by) >> 4 & 0xFF) as u8;
        surface.canvas().clear(Color::from_rgb(shade(7), shade(31), shade(101)));
        host.picture(id, Some(surface.image_snapshot()));
    }
    host.app.update_settings(|s| s.foil = "holo".into());
}

/// The night of frames, in a process of its own: what is measured is the whole process's memory, and the tests beside it take
/// theirs while it is measured.
#[test]
fn a_night_of_frames_of_every_page_holds_no_more_memory_than_its_first() {
    let itself = std::env::current_exe().expect("this program");
    let alone = std::process::Command::new(itself)
        .args(["--exact", "soak::the_night_alone", "--ignored", "--nocapture"])
        .status();
    assert!(alone.expect("it starts").success(), "a page holds more memory the longer it is drawn: it is named above");
}

#[test]
#[ignore = "run by a_night_of_frames_of_every_page_holds_no_more_memory_than_its_first, in a process of its own"]
fn the_night_alone() {
    let said = |name: &str| std::env::var(name).ok();
    let frames = said("NEUE_SOAK_FRAMES").and_then(|n| n.parse().ok()).unwrap_or(FRAMES).max(1);
    let only = said("NEUE_SOAK_WINDOW");
    let dir = tempfile::tempdir().expect("a folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    let scene = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder");
    seed::seed(&root, &scene, 1_797_893_759_000).expect("the made-up scene");
    let mut grew = Vec::new();
    for (name, width, height, density, android) in WINDOWS {
        if only.as_ref().is_some_and(|only| only != name) {
            continue;
        }
        for page in PageId::ALL {
            let mut host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(&root)), None, Box::new(|_| {}));
            host.app.android = android;
            host.set_window(width, height, density);
            // The page is laid out and drawn whole, on a picture made small, or a night of it would take a week.
            let whole = said("NEUE_SOAK_WHOLE").is_some();
            let size = if whole { (width as i32, height as i32) } else { (256, 256) };
            let mut surface = surfaces::raster_n32_premul(size).expect("a canvas");
            surface.canvas().scale((size.0 as f32 / width as f32, size.1 as f32 / height as f32));
            if whole {
                pictures(&mut host);
            }
            host.app.go(page, None);
            host.dispatch(Input::Tick);
            draw(&mut host, &mut surface);
            for moving in [false, true] {
                host.app.go(page, None);
                host.dispatch(Input::Tick);
                let way = if moving { "moving" } else { "at rest" };
                let mut n = 0;
                let mut run = |frames: u32| {
                    for _ in 0..frames {
                        if page == PageId::Duel && n % DUEL == 0 {
                            deal(&mut host);
                        }
                        if moving {
                            moves(&mut host, n, (width, height));
                        }
                        draw(&mut host, &mut surface);
                        n += 1;
                    }
                };
                run(WARM);
                if whole {
                    let mut held_at = vec![held()];
                    for _ in 0..10 {
                        run((frames / 10).max(1));
                        held_at.push(held());
                    }
                    eprintln!("{name:<7} {:<9} {way:<8} {frames} frames, MB: {held_at:?}", page.title());
                    // What is kept fills in the first half, and in the second nothing more is.
                    if held_at[10] > held_at[5] + GROWS {
                        grew.push(format!("{} {way} on a {name}", page.title()));
                    }
                    continue;
                }
                // What grows is drawn as many times again: a leak grows each time, and what is kept once does not.
                let leaks = (0..ROUNDS).all(|_| {
                    let (from, began) = (held(), Instant::now());
                    run(frames);
                    let (to, took) = (held(), began.elapsed());
                    let page = page.title();
                    eprintln!("{name:<7} {page:<9} {way:<8} {frames} frames, {from} -> {to} MB, {took:.1?}");
                    to > from + GROWS
                });
                if leaks {
                    grew.push(format!("{} {way} on a {name}", page.title()));
                }
            }
        }
    }
    assert!(
        grew.is_empty(),
        "these grew more than {GROWS} MB, {ROUNDS} times over or in their second half:\n{}",
        grew.join("\n")
    );
}
