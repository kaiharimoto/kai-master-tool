//! What the app costs on a slow computer (`docs/release/SLOW.md`): opened on a full-sized made-up pool in a folder of its own,
//! drawn on the processor as every desk's window is, scrolled, a duel moved in, and hands mapped. One line of JSON of what each
//! took, for `tools/rewrite/slow.sh`, which gives it one core and two gigabytes and holds it to `rust/budgets.json`.
//!
//! `cargo run --release -p neue-host --example slow`

use std::cell::RefCell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use neue_core::board::board_card::DuelPhase;
use neue_core::duel::action::{self, DuelAction};
use neue_core::duel::effects::goldfish::deck::GoldfishDeck;
use neue_core::duel::log::{DuelHeader, SeatSetup};
use neue_core::duel::mapper::board_library::BoardLibrary;
use neue_core::duel::mapper::mapper::{self, MapperSetup};
use neue_core::duel::search::ladder::bench;
use neue_core::model::card::CardId;
use neue_host::{Host, Pictures, builder};
use neue_kit::fonts::Fonts;
use neue_pages::builder::Form;
use neue_pages::desk::{Input, Wheel, WheelSystem};
use neue_pages::pages::duel::duels::Duels;
use neue_pages::shell::PageId;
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

/// The builder on a phone held upright, laid out and drawn as many times as it is touched: how long the first took, and then
/// the laying out alone, which is the processor's on a phone too, and the drawing, which there is the graphics chip's.
fn phone(root: &DataRoot, was: Slow) -> (Duration, (f64, f64), (f64, f64)) {
    let info = ImageInfo::new((1080, 1920), ColorType::BGRA8888, AlphaType::Premul, None);
    let surface = surfaces::raster(&info, None, None).expect("a picture to draw in");
    let began = Instant::now();
    let asked: Box<dyn Pictures> = Box::new(Waiting(Rc::clone(&was.waiting)));
    let mut host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(root)), Some(asked), Box::new(|_| {}));
    host.app.builder.form = Form::Phone { tall: true };
    host.set_window(1080, 1920, 2.625);
    let mut slow = Slow { host, surface, waiting: was.waiting, jpeg: was.jpeg };
    slow.whole();
    let first = began.elapsed();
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
    (first, spread(laid), spread(drawn))
}

fn main() {
    let (_dir, root) = folder();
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
    // Every card searched, a letter at a time.
    slow.host.dispatch(Input::Key("slash", false, false, false));
    let typed = ["a", "b", "a", "c", "u", "s"];
    let search = slow.frames(typed.len(), |host, i| {
        host.dispatch(Input::Typed(typed[i]));
    });
    let found = cards(&mut slow.host);
    assert!(!found.is_empty() && found != turned, "the search answered");
    picture(&mut slow.surface, "searched.png");
    slow.host.dispatch(Input::Key("escape", false, false, false));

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
         \"searchP95Ms\":{:.1},\"duelMs\":{:.1},\"duelP95Ms\":{:.1},\"phoneFirstMs\":{},\"phoneLayP95Ms\":{:.1},\"phoneDrawP95Ms\":{:.1},\"mapHandMs\":{mapped:.0},\"peakMb\":{}}}",
        ms(opened),
        ms(first),
        ms(whole),
        scroll.0,
        scroll.1,
        search.1,
        duel.0,
        duel.1,
        ms(phone.0),
        phone.1.1,
        phone.2.1,
        peak()
    );
}
