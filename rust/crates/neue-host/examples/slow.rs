//! What the app costs on a slow computer (`docs/release/SLOW.md`): opened on a full-sized made-up pool in a folder of its own,
//! drawn on the processor as every desk's window is, scrolled, a card carried, the window resized, a duel moved in, the World's
//! desktop turned through, a thumb on a phone, and hands mapped. One line of JSON of what each took, for `tools/rewrite/slow.sh`, which gives it
//! one core and two gigabytes and holds it to `rust/budgets.json`.
//!
//! With the word `kais` it measures kai's own window instead, in a process of its own, so that the memory said is one window's;
//! with `year`, the first opening on a year's library.
//!
//! `cargo run --release -p neue-host --example slow`

use std::cell::RefCell;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;
use std::time::{Duration, Instant};

use neue_core::board::board_card::DuelPhase;
use neue_core::duel::action::{self, DuelAction};
use neue_core::duel::effects::goldfish::deck::GoldfishDeck;
use neue_core::duel::log::{DuelHeader, SeatSetup};
use neue_core::duel::mapper::board_library::BoardLibrary;
use neue_core::duel::mapper::mapper::{self, MapperSetup};
use neue_core::duel::search::ladder::bench;
use neue_core::duel::state::PileKind;
use neue_core::input::desk_touch;
use neue_core::kotlinx::constant;
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use neue_core::stored::generated::NeueTheme;
use neue_core::world::desk::app_ref::BuiltInApp;
use neue_core::world::world::World;
use neue_host::{Host, Pictures, builder};
use neue_kit::fonts::Fonts;
use neue_kit::layout::Placed;
use neue_pages::builder::Form;
use neue_pages::chessy::pictures as chessy;
use neue_pages::desk::{Button, Input, Wheel, WheelSystem};
use neue_pages::faces;
use neue_pages::fingers::{Finger, FingerPhase};
use neue_pages::pages::duel::duels::Duels;
use neue_pages::shell::PageId;
use neue_pages::world::{LineKind, TermLine, Worlds};
use neue_profile::DataRoot;
use skia_safe::{AlphaType, ColorType, ImageInfo, surfaces};

mod common;
use common::{Slow, Waiting, folder, jpeg, peak, picture, spread};

const WINDOW: (i32, i32) = (1920, 1080);

/// The pool's cards on show.
fn cards(host: &mut Host) -> Vec<String> {
    let shown = host.lay_out().expect("the builder").placed.targets("card:pool:");
    shown.into_iter().map(|(name, _)| name).collect()
}

fn header(main: &[i32], extra: &[i32]) -> DuelHeader {
    let seat = |name: &str| SeatSetup {
        name: name.into(),
        main: main.to_vec(),
        extra: extra.to_vec(),
        ..SeatSetup::default()
    };
    let seats = vec![seat("You"), seat("Rival")];
    DuelHeader { id: "slow".into(), seed: 7, seats, opening_roll: false, ..DuelHeader::default() }
}

/// A card carried from one place to another in forty moves and put down where it was, a drawing after each move: how long one
/// takes, as a window has it, which draws nothing that has not changed.
fn carried(slow: &mut Slow, card: &str, to: &str, name: &str) -> (f64, f64) {
    let laid = slow.host.lay_out().expect("a page");
    let place = |name: &str| {
        let found = laid.placed.targets(name).into_iter().find(|(found, _)| found == name);
        found.unwrap_or_else(|| panic!("no {name}")).1
    };
    // Near its left edge, where no other card of a hand lies on it.
    let ([left, top, right, foot], to) = (place(card), place(to));
    let from = (left + (right - left) * 0.2, f32::midpoint(top, foot));
    let to = (f32::midpoint(to[0], to[2]), f32::midpoint(to[1], to[3]));
    slow.host.dispatch(Input::Moved(from.0, from.1));
    slow.host.dispatch(Input::Pressed(from.0, from.1, Button::Primary, false));
    slow.whole();
    let mut before = pixels(slow);
    let mut changed = 0;
    let mut times = Vec::new();
    for i in 1_u8..=40 {
        let part = f32::from(i) / 40.0;
        let began = Instant::now();
        slow.host.dispatch(Input::Moved(from.0 + (to.0 - from.0) * part, from.1 + (to.1 - from.1) * part));
        slow.host.dispatch(Input::Tick);
        slow.whole();
        times.push(began.elapsed());
        let now = pixels(slow);
        changed += usize::from(now != before);
        before = now;
    }
    assert!(changed > 30, "{card} went with the pointer: {changed} of 40 moves changed the picture");
    picture(&mut slow.surface, name);
    slow.host.dispatch(Input::Moved(from.0, from.1));
    slow.host.dispatch(Input::Released(from.0, from.1, Button::Primary));
    slow.whole();
    spread(times)
}

/// The World's desktop with its files, a long script in the Editor and a full terminal behind it, turned through as a wheel
/// turns the script.
fn world(slow: &mut Slow) -> (f64, f64) {
    let text = (0..2_000).map(|i| format!("var line{i} = {i}; // made up")).collect::<Vec<_>>().join("\n");
    slow.host.app.with(|worlds: &mut Worlds, app| {
        let lines = (0..200).map(|i| TermLine::new(LineKind::Out, format!("out {i}"))).collect();
        let files = [("README.md", "# made up\n"), ("long.js", text.as_str())];
        worlds.seed(app, World::new("wslow", "made up"), &files, lines, Vec::new(), Some("long.js"));
        worlds.desk.open(&BuiltInApp::Files.app());
        worlds.desk.open(&BuiltInApp::Terminal.app());
        worlds.desk.open(&BuiltInApp::Editor.app());
    });
    let Host { shell, app, .. } = &mut slow.host;
    shell.go(app, PageId::World, None);
    slow.host.invalidate();
    slow.whole();
    let r = slow.host.lay_out().expect("the World").placed.targets("world:field:code").first().expect("the script").1;
    slow.host.dispatch(Input::Moved(f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3])));
    slow.whole();
    let top = pixels(slow);
    let took = slow.frames(40, |host, _| {
        host.dispatch(Input::Wheel(Wheel { notches: 1.0, shift: false, system: WheelSystem::Windows, lines: 3.0 }));
    });
    assert_ne!(top, pixels(slow), "the wheel turned the script");
    picture(&mut slow.surface, "world.png");
    took
}

/// "lantern" typed in the pool's search as a window hears it, a letter at a time and each until the page lies still again: how long the window's
/// own thread worked for the worst of them, in milliseconds, and the most frames it drew for one. What a letter sets going after the
/// page has answered it, a card that stands up, is in this and not in the time a frame takes.
fn letters(slow: &mut Slow) -> (f64, usize) {
    const STILL: Duration = Duration::from_millis(300);
    slow.host.paces();
    // Ai's face is awake for a minute after every touch, and no page lies still beside it.
    slow.host.app.update_settings(|s| s.ai.enabled = false);
    slow.whole();
    let one = |letter| {
        let typed = Instant::now();
        slow.host.dispatch(Input::Typed(letter));
        let (mut worked, mut frames, mut last) = (Duration::ZERO, 0, Instant::now());
        while last.elapsed() < STILL {
            let began = Instant::now();
            slow.host.tick();
            if slow.host.take_redraw() {
                slow.host.lay_out().expect("a page");
                let boxes = slow.host.changed();
                slow.host.paint_changed(slow.surface.canvas(), boxes.as_deref());
                (frames, last) = (frames + 1, Instant::now());
            }
            worked += began.elapsed();
            // Opened by a thread of the window's, which this is not.
            for card in slow.waiting.take() {
                slow.host.picture(card, Some(faces::decode(card, &slow.jpeg).expect("it opens")));
            }
            assert!(typed.elapsed() < Duration::from_secs(20), "the page never lies still");
            std::thread::sleep(Duration::from_millis(2));
        }
        (worked.as_secs_f64() * 1000.0, frames)
    };
    let each: Vec<(f64, usize)> = ["l", "a", "n", "t", "e", "r", "n"].into_iter().map(one).collect();
    slow.host.app.update_settings(|s| s.ai.enabled = true);
    slow.whole();
    (each.iter().map(|one| one.0).fold(0.0, f64::max), each.iter().map(|one| one.1).max().unwrap_or(0))
}

/// Every card searched, a letter at a time, from a pool that shows `turned`: a frame of it, and a letter until the page lies still ([`letters`]).
fn searched(slow: &mut Slow, turned: &[String]) -> ((f64, f64), (f64, usize)) {
    slow.host.dispatch(Input::Key("slash", false, false, false));
    let typed = ["a", "b", "a", "c", "u", "s"];
    let search = slow.frames(typed.len(), |host, i| {
        host.dispatch(Input::Typed(typed[i]));
    });
    let found = cards(&mut slow.host);
    assert!(!found.is_empty() && found != turned, "the search answered");
    picture(&mut slow.surface, "searched.png");
    for _ in typed {
        slow.host.dispatch(Input::Key("backspace", false, false, false));
    }
    slow.whole();
    let letters = letters(slow);
    slow.host.dispatch(Input::Key("escape", false, false, false));
    (search, letters)
}

/// What is drawn, a number for it.
fn pixels(slow: &mut Slow) -> u64 {
    let mut hash = DefaultHasher::new();
    slow.surface.peek_pixels().expect("its pixels").bytes().expect("its bytes").hash(&mut hash);
    hash.finish()
}

/// The window made smaller and larger again by its edge, forty steps of 24, each with a picture of its own size to draw in.
fn resized(slow: &mut Slow) -> (f64, f64) {
    let times = (1..=40).map(|i: i32| {
        let by = 24 * (20 - (20 - i).abs());
        let size = (WINDOW.0 - by, WINDOW.1 - by / 2);
        let began = Instant::now();
        let info = ImageInfo::new(size, ColorType::BGRA8888, AlphaType::Premul, None);
        slow.surface = surfaces::raster(&info, None, None).expect("a picture to draw in");
        slow.host.set_window(size.0 as u32, size.1 as u32, 1.0);
        slow.whole();
        began.elapsed()
    });
    let times = times.collect();
    assert_eq!(slow.host.window().map(|w| w.width), Some(WINDOW.0 as u32), "as it was");
    spread(times)
}

/// What a phone held upright took.
struct Phone {
    /// Opened, laid out, drawn, and every picture with it.
    first: Duration,
    /// The laying out alone, which is the processor's on a phone too, and the drawing, which there is the graphics chip's.
    laid: (f64, f64),
    drawn: (f64, f64),
    /// What a thumb feels: a move of it over the pool, from the first; a card opened large; the slowest of the tabs' pages;
    /// and a deck opened from Decks.
    scroll: (f64, f64),
    card: Duration,
    page: Duration,
    deck: Duration,
}

/// Decks saved beside the scene's own, each of forty of the pool's cards.
fn decks(root: &DataRoot) {
    let store = neue_store::open(root).expect("the store");
    let main: Vec<CardId> = (0..CARDS_HERE).map(|n| CardId(910_000_100 + n)).collect();
    for n in 0..200_i32 {
        let at = (n as usize * 7) % (main.len() - 40);
        let deck = Deck { main: main[at..at + 40].to_vec(), ..Deck::default() };
        let (id, name) = (format!("made-up-{n}"), format!("Made up {n}"));
        neue_store::decks::save(&store, &id, &name, &deck, None, "", 1_797_000_000_000 - i64::from(n)).expect("a deck");
    }
}

/// How many of the pool's cards the decks are made of.
const CARDS_HERE: i32 = 2_000;

/// The least while after a tap before another is one of its own, with room to spare.
const APART: Duration = Duration::from_millis(400);

fn finger(slow: &mut Slow, phase: FingerPhase, (x, y): (f32, f32), time: i64) {
    slow.host.dispatch(Input::Finger(Finger { id: 0, phase, x, y, time }));
}

/// A tap on what `named` finds, and how long until what it brought stands with every picture; `wait` is how long it is held
/// back on purpose, which is not counted.
fn tapped(slow: &mut Slow, wait: Duration, named: impl Fn(&Placed) -> Option<[f32; 4]>) -> Duration {
    std::thread::sleep(APART);
    let r = named(&slow.host.lay_out().expect("a page").placed).expect("it stands on the page");
    let at = (f32::midpoint(r[0], r[2]), (r[1] + 30.0).min(f32::midpoint(r[1], r[3])));
    let time = slow.host.now();
    finger(slow, FingerPhase::Down, at, time);
    slow.whole();
    let began = Instant::now();
    finger(slow, FingerPhase::Up, at, time + 30);
    let pressed = began.elapsed();
    std::thread::sleep(wait);
    let began = Instant::now();
    slow.host.tick();
    slow.whole();
    pressed + began.elapsed()
}

/// The builder on a phone held upright, laid out and drawn as many times as it is touched; then what a thumb does there.
fn phone(root: &DataRoot, was: Slow) -> Phone {
    // The desk's window goes first: a phone has one.
    let Slow { host, surface, waiting, jpeg } = was;
    drop((host, surface));
    decks(root);
    let info = ImageInfo::new((1080, 1920), ColorType::BGRA8888, AlphaType::Premul, None);
    let surface = surfaces::raster(&info, None, None).expect("a picture to draw in");
    let began = Instant::now();
    let asked: Box<dyn Pictures> = Box::new(Waiting(Rc::clone(&waiting)));
    let mut host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(root)), Some(asked), Box::new(|_| {}));
    host.app.builder.form = Form::Phone { tall: true };
    host.set_window(1080, 1920, 2.625);
    let mut slow = Slow { host, surface, waiting, jpeg };
    slow.whole();
    let first = began.elapsed();

    // The pool under a finger from the first touch of it, thirty moves of 40 pixels, before anything here is warm.
    let top = cards(&mut slow.host);
    let r = slow.host.lay_out().expect("the builder").placed.targets("wheel:pool").first().expect("the pool").1;
    let (across, foot, time) = (f32::midpoint(r[0], r[2]), r[3] - 20.0, slow.host.now());
    finger(&mut slow, FingerPhase::Down, (across, foot), time);
    slow.whole();
    let scroll = slow.frames(30, |host, i| {
        let (y, time) = (foot - 40.0 * (i + 1) as f32, time + 16 * (i as i64 + 1));
        host.dispatch(Input::Finger(Finger { id: 0, phase: FingerPhase::Moved, x: across, y, time }));
    });
    finger(&mut slow, FingerPhase::Cancelled, (across, foot), time + 500);
    slow.whole();
    assert_ne!(top, cards(&mut slow.host), "the finger drew the pool");

    let (mut laid, mut drawn) = (Vec::new(), Vec::new());
    for _ in 0..40 {
        slow.host.invalidate();
        let began = Instant::now();
        slow.host.lay_out().expect("a page");
        laid.push(began.elapsed());
        let began = Instant::now();
        slow.host.paint(slow.surface.canvas());
        drawn.push(began.elapsed());
    }
    picture(&mut slow.surface, "phone.png");

    let large = Duration::from_millis(desk_touch::PHONE_VIEW_MS as u64 + 10);
    let card = tapped(&mut slow, large, |placed| placed.targets("card:main:0").first().map(|card| card.1));
    assert!(slow.host.app.desk.viewing.is_some(), "the card is large");
    picture(&mut slow.surface, "phone-card.png");
    slow.host.back();
    slow.whole();
    let mut page = Duration::ZERO;
    for (to, name) in [
        (PageId::Decks, "decks"),
        (PageId::Siding, "siding"),
        (PageId::Format, "format"),
        (PageId::Prep, "prep"),
        (PageId::Duel, "duel"),
        (PageId::Settings, "settings"),
        (PageId::Builder, "builder"),
        (PageId::Decks, "decks"),
    ] {
        assert!(
            slow.host.lay_out().expect("a page").placed.press_at(&format!("shell:go:{name}")).is_some(),
            "no {name}"
        );
        page = page.max(tapped(&mut slow, Duration::ZERO, |placed| placed.press_at(&format!("shell:go:{name}"))));
        assert_eq!(slow.host.shell.on(), to);
    }
    picture(&mut slow.surface, "phone-decks.png");
    assert!(slow.host.lay_out().expect("a page").placed.press_at("decks:row:made-up-0").is_some(), "no deck");
    let deck = tapped(&mut slow, Duration::ZERO, |placed| placed.press_at("decks:row:made-up-0"));
    assert_eq!(slow.host.app.builder.deck_id.as_deref(), Some("made-up-0"), "the deck is open");
    picture(&mut slow.surface, "phone-deck.png");
    Phone { first, laid: spread(laid), drawn: spread(drawn), scroll, card, page, deck }
}

/// The window as kai has it (`tools/configs/kai.json`): 2,560 by 1,380 at 1.25 and the app's own size 1.25, Dark, no foil, groups
/// Fitted, a card chosen and Chessy docked over an empty chat. The whole of it laid out and drawn again, thirty times.
fn kais(root: &DataRoot) {
    const SIZE: (i32, i32) = (2560, 1380);
    let info = ImageInfo::new(SIZE, ColorType::BGRA8888, AlphaType::Premul, None);
    let surface = surfaces::raster(&info, None, None).expect("a picture to draw in");
    let waiting = Rc::new(RefCell::new(Vec::new()));
    let asked: Box<dyn Pictures> = Box::new(Waiting(Rc::clone(&waiting)));
    let mut host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(root)), Some(asked), Box::new(|_| {}));
    host.app.update_settings(|s| {
        (s.theme, s.scale, s.foil) = (NeueTheme::Ink, 1.25, "off".into());
        s.group_arrangement = "FITTED".into();
        s.ai.connections = vec![constant(r#"{"id":"desk","provider":"compatible","label":"Paper Lamp"}"#)];
        s.ai.active = Some("desk".into());
        (s.ai.persona, s.ai.panel_open, s.ai.intro_seen) = ("chessy".into(), true, true);
    });
    host.app.builder.groups_on = true;
    host.set_window(SIZE.0 as u32, SIZE.1 as u32, 1.25);
    let mut slow = Slow { host, surface, waiting, jpeg: jpeg() };
    slow.whole();
    let card = slow.host.lay_out().expect("the builder").placed.targets("card:main:3").first().expect("a card").1;
    let at = (f32::midpoint(card[0], card[2]), f32::midpoint(card[1], card[3]));
    slow.host.dispatch(Input::Moved(at.0, at.1));
    slow.host.dispatch(Input::Pressed(at.0, at.1, Button::Primary, false));
    slow.host.dispatch(Input::Released(at.0, at.1, Button::Primary));
    slow.host.dispatch(Input::Left);
    slow.whole();
    // Her pictures are read on a thread of their own.
    let asked = Instant::now();
    while slow.host.app.held::<chessy::Pictures>().is_none_or(|all| all.here().is_none()) {
        assert!(asked.elapsed() < Duration::from_mins(1), "Chessy never came");
        std::thread::sleep(Duration::from_millis(5));
        slow.host.tick();
        slow.whole();
    }
    let took = slow.frames(30, |_, _| {});
    picture(&mut slow.surface, "kais.png");
    println!("{{\"kaisMs\":{:.1},\"kaisP95Ms\":{:.1},\"kaisPeakMb\":{}}}", took.0, took.1, peak());
}

/// The first opening on a year's library: two hundred decks, none with a version yet, each of which is given one as the window is
/// used (`library::sweep_versions`). How long the first frame took, and each of sixty turns of the pool's wheel meanwhile.
fn year(root: &DataRoot) {
    const DECKS: i32 = 200;
    let mut store = neue_store::open(root).expect("the store");
    let all = store.transaction().expect("begun");
    for i in 0..DECKS {
        let card = |at: i32| CardId(910_000_000 + 1_000 + (i * 40 + at) % 12_000);
        let deck = Deck { main: (0..40).map(card).collect(), ..Deck::default() };
        neue_store::decks::save(&all, &format!("year-{i}"), &format!("Lantern {i}"), &deck, None, "", 1 + i64::from(i))
            .expect("kept");
    }
    all.commit().expect("kept");
    drop(store);
    let info = ImageInfo::new(WINDOW, ColorType::BGRA8888, AlphaType::Premul, None);
    let surface = surfaces::raster(&info, None, None).expect("a picture to draw in");
    let (waiting, jpeg) = (Rc::new(RefCell::new(Vec::new())), jpeg());
    let began = Instant::now();
    let asked: Box<dyn Pictures> = Box::new(Waiting(Rc::clone(&waiting)));
    let host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(root)), Some(asked), Box::new(|_| {}));
    let mut slow = Slow { host, surface, waiting, jpeg };
    slow.host.set_window(WINDOW.0 as u32, WINDOW.1 as u32, 1.0);
    slow.draw();
    let first = began.elapsed();
    let kept = || root.files("deckversions").unwrap_or_default().len();
    let before = kept();
    slow.whole();
    let r = slow.host.lay_out().expect("the builder").placed.targets("wheel:pool").first().expect("the pool").1;
    slow.host.dispatch(Input::Moved(f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3])));
    let took = slow.frames(60, |host, _| {
        host.tick();
        host.dispatch(Input::Wheel(Wheel { notches: 1.0, shift: false, system: WheelSystem::Windows, lines: 3.0 }));
    });
    let meanwhile = kept();
    assert!(before < 5 && meanwhile > before, "it was under way: {before}, then {meanwhile}");
    while kept() <= DECKS as usize {
        assert!(began.elapsed() < Duration::from_mins(1), "{} have a version", kept());
        slow.host.tick();
    }
    println!(
        "{{\"yearFirstFrameMs\":{:.0},\"yearScrollP95Ms\":{:.1},\"yearPeakMb\":{}}}",
        first.as_secs_f64() * 1000.0,
        took.1,
        peak()
    );
}

fn main() {
    let (_dir, root) = folder();
    if std::env::args().nth(1).as_deref() == Some("year") {
        return year(&root);
    }
    if std::env::args().nth(1).as_deref() == Some("kais") {
        return kais(&root);
    }
    let info = ImageInfo::new(WINDOW, ColorType::BGRA8888, AlphaType::Premul, None);
    let surface = surfaces::raster(&info, None, None).expect("a picture to draw in");
    let (waiting, jpeg) = (Rc::new(RefCell::new(Vec::new())), jpeg());

    let began = Instant::now();
    let asked: Box<dyn Pictures> = Box::new(Waiting(Rc::clone(&waiting)));
    let host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(&root)), Some(asked), Box::new(|_| {}));
    let opened = began.elapsed();
    let mut slow = Slow { host, surface, waiting, jpeg };
    slow.host.set_window(WINDOW.0 as u32, WINDOW.1 as u32, 1.0);
    slow.draw();
    let first = began.elapsed();
    slow.whole();
    let whole = began.elapsed();
    picture(&mut slow.surface, "opened.png");

    let drag = carried(&mut slow, "card:main:0", "card:main:13", "carried.png");
    let resize = resized(&mut slow);

    // The pool, turned through as a wheel turns it.
    let r = slow.host.lay_out().expect("the builder").placed.targets("wheel:pool").first().expect("the pool").1;
    slow.host.dispatch(Input::Moved(f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3])));
    let top = cards(&mut slow.host);
    let scroll = slow.frames(60, |host, _| {
        host.dispatch(Input::Wheel(Wheel { notches: 1.0, shift: false, system: WheelSystem::Windows, lines: 3.0 }));
    });
    let turned = cards(&mut slow.host);
    assert_ne!(top, turned, "the wheel turned the pool");
    picture(&mut slow.surface, "scrolled.png");
    let (search, letters) = searched(&mut slow, &turned);

    // A duel, its table changed forty times.
    let ids = |cards: &[CardId]| cards.iter().map(|card| card.0).collect::<Vec<i32>>();
    let deck = &slow.host.app.builder.deck;
    let header = header(&ids(&deck.main), &ids(&deck.extra));
    slow.host.app.with(|duels: &mut Duels, app| duels.start(app, &header));
    let Host { shell, app, .. } = &mut slow.host;
    shell.go(app, PageId::Duel, None);
    slow.host.invalidate();
    slow.whole();
    let phases = [DuelPhase::Main1, DuelPhase::Battle, DuelPhase::Main2, DuelPhase::End];
    let duel = slow.frames(40, |host, i| {
        let phase = DuelAction::Phase(action::Phase { phase: phases[i % phases.len()] });
        host.app.with(|duels: &mut Duels, app| duels.act(app, &[phase], Some(0)));
    });
    picture(&mut slow.surface, "duel.png");

    let hand = slow.host.app.with(|duels: &mut Duels, _| {
        let table = duels.state().expect("a duel");
        table.seat(duels.bottom).expect("a seat").pile(PileKind::Hand).to_vec()
    });
    let card = format!("duel:card:{}", hand[0]);
    let duel_drag = carried(&mut slow, &card, "duel:table", "duel-carried.png");
    let duel_resize = resized(&mut slow);

    let world = world(&mut slow);

    let phone = phone(&root, slow);

    // The Mapper at the budget the page gives it, on the bench's first deck.
    let deck = &bench::decks()[0];
    let hands = 5;
    let setup = MapperSetup { hands, ..MapperSetup::new(GoldfishDeck::new(deck.main.clone(), deck.extra.clone())) };
    let began = Instant::now();
    let (run, _) = mapper::run_here(&setup, &bench::kit(), &BoardLibrary::default(), 0).expect("mapped");
    let mapped = began.elapsed().as_secs_f64() * 1000.0 / f64::from(hands);
    assert_eq!(run.hands, hands);

    let ms = |time: Duration| (time.as_secs_f64() * 1000.0).round();
    println!(
        "{{\"openMs\":{},\"firstFrameMs\":{},\"firstPicturesMs\":{},\"scrollMs\":{:.1},\"scrollP95Ms\":{:.1},\
         \"searchP95Ms\":{:.1},\"letterMs\":{:.1},\"letterFrames\":{},\"duelMs\":{:.1},\"duelP95Ms\":{:.1},\"dragP95Ms\":{:.1},\"duelDragP95Ms\":{:.1},\"resizeP95Ms\":{:.1},\"duelResizeP95Ms\":{:.1},\"worldScrollP95Ms\":{:.1},\
         \"phoneFirstMs\":{},\"phoneLayP95Ms\":{:.1},\"phoneDrawP95Ms\":{:.1},\"phoneScrollP95Ms\":{:.1},\
         \"phoneCardMs\":{},\"phonePageMs\":{},\"phoneDeckMs\":{},\"mapHandMs\":{mapped:.0},\"peakMb\":{}}}",
        ms(opened),
        ms(first),
        ms(whole),
        scroll.0,
        scroll.1,
        search.1,
        letters.0,
        letters.1,
        duel.0,
        duel.1,
        drag.1,
        duel_drag.1,
        resize.1,
        duel_resize.1,
        world.1,
        ms(phone.first),
        phone.laid.1,
        phone.drawn.1,
        phone.scroll.1,
        ms(phone.card),
        ms(phone.page),
        ms(phone.deck),
        peak()
    );
}
