//! A take's video: what is drawn for it is what the presenter showed, and what is not whole is never left looking so.
#![cfg(unix)]

use neue_pages_common as common;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::takes::{Table, brought, fixture, table};
use neue_core::kotlin::random::Random;
use neue_core::model::card::{BanStatus, Card};
use neue_core::model::deck::Deck;
use neue_core::present::edit::present_edits::{self, Beginning};
use neue_core::present::present_model::{Presentation, Transition};
use neue_core::present::record::encoder_pick;
use neue_core::present::record::take::{Take, TakeEvent};
use neue_core::present::stage::webcam_layout::WebcamZone;
use neue_core::present::themes;
use neue_core::search::card_index::CardIndex;
use neue_pages::art_library::{self, Manners, Ways};
use neue_pages::desk::{Button, Input};
use neue_pages::menus::Ask;
use neue_pages::present::holder::Presentations;
use neue_pages::present::service::Source;
use neue_pages::present::takes::{self, Takes};
use neue_takes::frames::{Reader, Track};
use neue_takes::store::{HALF, Store};
use neue_takes::video::{Film, Shape, Studio, Video};
use skia_safe::{AlphaType, ColorType, ImageInfo};

/// A studio that keeps what it is handed, and goes wrong as it is told to.
#[derive(Default)]
struct Bench {
    frames: Mutex<Vec<Arc<Vec<u8>>>>,
    shape: Mutex<Option<(Shape, bool)>>,
    /// It takes its pictures only while this is not set, and as long as it is wanted.
    stalls: AtomicBool,
    /// It goes on stalling when it is not wanted any more.
    lingers: AtomicBool,
    /// It has a picture in hand that it does not take: the film is under way, and no stop is seen before it.
    holds: AtomicBool,
    /// It refuses the picture of this number, counted from one.
    refuses: AtomicUsize,
    /// It cannot finish.
    unfinished: AtomicBool,
}

struct Reel(Arc<Bench>, PathBuf);

struct Hired(Arc<Bench>);

impl Studio for Hired {
    fn film(&self, store: &Store, take: &Take, _: &dyn Fn() -> bool) -> Result<Option<Film>, String> {
        let Some(file) = take.camera.as_deref().filter(|file| store.size_of(take, file).is_some()) else {
            return Ok(None);
        };
        let path = store.place(&take.presentation_id, &take.id, file)?;
        Ok(Some(Film::Frames(Track::new(Reader::open(&path).map_err(|why| why.to_string())?))))
    }

    fn video(
        &self,
        to: &Path,
        shape: &Shape,
        sound: Option<&Path>,
        _: &dyn Fn() -> bool,
    ) -> Result<(Box<dyn Video>, &'static str), String> {
        *self.0.shape.lock().expect("free") = Some((*shape, sound.is_some_and(Path::is_file)));
        self.0.frames.lock().expect("free").clear();
        std::fs::write(to, "half").map_err(|why| why.to_string())?;
        Ok((Box::new(Reel(Arc::clone(&self.0), to.to_path_buf())), encoder_pick::VP9))
    }
}

impl Video for Reel {
    fn picture(&mut self, pixels: &Arc<Vec<u8>>, wanted: &dyn Fn() -> bool) -> Result<(), String> {
        while self.0.stalls.load(Ordering::SeqCst) {
            self.0.holds.store(true, Ordering::SeqCst);
            if !wanted() && !self.0.lingers.load(Ordering::SeqCst) {
                return Err("It is no longer wanted.".into());
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let mut frames = self.0.frames.lock().expect("free");
        frames.push(Arc::clone(pixels));
        if frames.len() == self.0.refuses.load(Ordering::SeqCst) {
            Err("No space left on device".into())
        } else {
            Ok(())
        }
    }

    fn finish(self: Box<Self>, _: &dyn Fn() -> bool) -> Result<(), String> {
        if self.0.unfinished.load(Ordering::SeqCst) {
            return Err("No space left on device".into());
        }
        std::fs::write(&self.1, "whole").map_err(|why| why.to_string())
    }
}

fn bench(t: &Table) -> Arc<Bench> {
    let bench = Arc::new(Bench::default());
    *t.devices.studio.lock().expect("free") = Some(Arc::new(Hired(Arc::clone(&bench))));
    bench
}

/// What is in the take's folder but what was recorded.
fn videos(t: &Table, take: &Take) -> Vec<String> {
    let folder = t.place(take, Take::FILE).parent().expect("a folder").to_path_buf();
    let all = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let mut names: Vec<String> = all.filter_map(|entry| entry.file_name().into_string().ok()).collect();
    names.retain(|name| name.split_once('.').is_some_and(|(_, kind)| kind == "mp4"));
    names.sort();
    names
}

/// The window as it is drawn, in the pixels a video is made of.
fn picture(t: &Table) -> Vec<u8> {
    let (width, height) = t.window.hands.size;
    let mut page = t.window.hands.shell.lay_out(&t.window.hands.kit, &t.window.hands.app, width, height);
    let info = ImageInfo::new((width, height), ColorType::BGRA8888, AlphaType::Premul, None);
    let mut surface = skia_safe::surfaces::raster(&info, None, None).expect("a surface");
    page.paint(surface.canvas());
    let mut pixels = vec![0; info.min_row_bytes() * height as usize];
    assert!(surface.read_pixels(&info, &mut pixels, info.min_row_bytes(), (0, 0)));
    pixels
}

#[test]
fn the_video_is_what_the_presenter_showed_to_the_pixel() {
    const WIDE: usize = 1_920 * 4;
    let mut t = table(true);
    let own = bench(&t);
    t.window.key("f5");
    t.record();
    // At rest, in the middle of a slide's coming in, once it is in, under the laser, under the pen, and on a blank screen: each
    // looked at between two moves, `n` tenths of a second into the take.
    let (mut shown, mut tenths) = (Vec::new(), 0);
    let mut look = |t: &mut Table, n: i64| {
        t.pass((n - tenths) * 100);
        shown.push((n as usize * 3, picture(t)));
        t.pass(100);
        tenths = n + 1;
    };
    // A key takes the made-up window a moment, which the take has not got.
    let press = |t: &mut Table, key: &str| {
        t.window.key(key);
        t.window.hands.clock -= 40;
    };
    look(&mut t, 5);
    press(&mut t, "right");
    look(&mut t, 8);
    look(&mut t, 18);
    press(&mut t, "l");
    t.window.point((900.0, 500.0));
    look(&mut t, 20);
    press(&mut t, "p");
    t.window.point((300.0, 700.0));
    t.window.hands.dispatch(Input::Pressed(300.0, 700.0, Button::Primary, false));
    t.window.point((800.0, 740.0));
    t.window.hands.dispatch(Input::Released(800.0, 740.0, Button::Primary));
    look(&mut t, 23);
    press(&mut t, "b");
    look(&mut t, 25);
    t.window.key("escape");
    let take = t.kept().remove(0);
    t.until("shown", |t| t.says("Takes of "));
    t.press("Render");
    t.rendered();
    let frames = own.frames.lock().expect("free").clone();
    let (shape, sound) = own.shape.lock().expect("free").expect("a video");
    assert_eq!(shape, Shape { size: (1_920, 1_080), fps: 30, frames: frames.len() as i32 });
    assert!(sound && frames.len() == 78, "{}", frames.len());
    for (n, window) in shown {
        // The window's bar and its notes are the presenter's alone.
        let theirs = window.chunks_exact(4).map(|p| [p[0], p[1], p[2]]);
        let ours = frames[n].chunks_exact(4).map(|p| [p[0], p[1], p[2]]);
        let bar = |at: usize| at / (WIDE / 4) < 60 && at % (WIDE / 4) < 700;
        let off = theirs.zip(ours).enumerate().filter(|(at, (a, b))| !bar(*at) && a != b).count();
        assert_eq!(off, 0, "frame {n}");
    }
    assert_eq!(videos(&t, &take), ["Take 1.mp4"]);
    assert_eq!(std::fs::read(t.place(&take, "Take 1.mp4")).expect("there"), b"whole");
    let kept = t.store().of(&take.presentation_id).remove(0);
    assert_eq!(
        (kept.rendered.as_deref(), kept.rendered_codec.as_deref()),
        (Some("Take 1.mp4"), Some(encoder_pick::VP9))
    );
    assert!(kept.rendered_at > 0 && t.says("video: VP9 MP4"), "{:?}", t.window.said());
    assert!(t.says("Take 1 is a video: 0:02, VP9 MP4"));
}

/// The builder's deck told as a talk: its cards' faces come from the window, and glide from slide to slide.
/// A talk on the open deck, card by card.
fn of_a_deck(t: &Table) -> Presentation {
    let app = &t.window.hands.app;
    let source = Source::builder(app);
    let begins = Beginning {
        id: "pdeck".into(),
        name: "A made-up deck".into(),
        deck: Some(source.snapshot(app)),
        style: Presentation::STYLE_SPOTLIGHT.into(),
        theme: themes::MASTER.to_string(),
        webcam: WebcamZone::new(),
        creator: "Robin Example".into(),
        now: 0,
    };
    present_edits::new_profile(begins, &mut Random::new(7))
}

#[test]
fn a_decks_cards_are_in_the_video_as_the_presenter_had_them() {
    let mut t = table(false);
    // Each of them forbidden, so that its mark is in the video as well (B773).
    let state = &mut t.window.hands.app.builder;
    let forbidden = |card: &Card| Card { tcg_ban_status: BanStatus::Forbidden, ..card.clone() };
    let cards = state.cards.cards().iter().map(forbidden).collect();
    state.renew_pool(CardIndex::build(cards));
    let own = bench(&t);
    let p = of_a_deck(&t);
    let two = p.slides[2].id.clone();
    t.window.hands.app.with(|present: &mut Presentations, _| {
        present.create(p);
        present.turn_to(Some(&two));
    });
    t.window.settled();
    t.window.hands.dispatch(Input::Key("f5", false, true, false));
    t.record();
    t.pass(500);
    let rests = picture(&t);
    t.pass(100);
    t.window.key("right");
    t.window.hands.clock -= 40;
    t.pass(300);
    let glides = picture(&t);
    t.pass(700);
    t.window.key("escape");
    t.kept();
    t.until("shown", |t| t.says("Takes of "));
    t.press("Render");
    t.rendered();
    let frames = own.frames.lock().expect("free").clone();
    for (n, window) in [(15, rests), (27, glides)] {
        let bar = |at: usize| at / 1_920 < 60 && at % 1_920 < 700;
        let pairs = window.chunks_exact(4).zip(frames[n].chunks_exact(4)).enumerate().filter(|(at, _)| !bar(*at));
        let off = pairs.map(|(_, (a, b))| (0..3).map(|i| a[i].abs_diff(b[i])).max().unwrap_or(0));
        let off: Vec<u8> = off.filter(|off| *off > 0).collect();
        let colours = frames[n].chunks_exact(4).filter(|p| p[0].abs_diff(p[1]) > 60).count();
        assert!(off.is_empty() && colours > 20_000, "{colours}");
    }
}

#[test]
fn a_video_waits_for_its_cards_pictures_until_the_last_is_here() {
    let mut t = table(false);
    let own = bench(&t);
    let p = of_a_deck(&t);
    let two = p.slides[2].id.clone();
    t.window.hands.app.with(|present: &mut Presentations, _| {
        present.create(p);
        present.turn_to(Some(&two));
    });
    t.window.settled();
    t.window.hands.dispatch(Input::Key("f5", false, true, false));
    t.record();
    t.pass(1_500);
    t.window.key("escape");
    t.kept();
    t.until("shown", |t| t.says("Takes of "));
    // A device whose pictures are all still to be fetched.
    let faces = std::mem::take(&mut t.window.hands.app.faces);
    t.window.hands.app.faces.fetch(true);
    t.press("Render");
    let owed = |t: &mut Table| {
        t.window.settled();
        t.window.hands.app.faces.settle()
    };
    let mut wanted = Vec::new();
    for _ in 0..12_000 {
        wanted = owed(&mut t);
        if !wanted.is_empty() {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(wanted.len() > 1, "{wanted:?}");
    let last = wanted.pop().expect("a card");
    for card in &wanted {
        t.window.hands.app.faces.put(*card, faces.original(*card).expect("its picture"));
    }
    for _ in 0..40 {
        assert!(owed(&mut t).contains(&last), "it is asked for until it comes");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(own.shape.lock().expect("free").is_none(), "not a frame before");
    // One that is nowhere is not waited for.
    t.window.hands.app.faces.fail(last);
    t.rendered();
    let frames = own.frames.lock().expect("free").clone();
    let colours = frames.last().expect("a frame").chunks_exact(4).filter(|p| p[0].abs_diff(p[1]) > 60).count();
    assert!(colours > 5_000, "{colours}");
    // The slide beside the dialog shows the card too: what is asked for with nothing drawn since is the video's alone.
    t.window.hands.app.faces.settle();
    assert!(!t.window.hands.app.faces.settle().contains(&last), "nothing is asked for once it is made");
}

/// A made-up server of the cards' originals, each of one pink, which answers nothing while it is shut but so many.
#[derive(Default)]
struct Originals {
    asked: Mutex<Vec<String>>,
    lets: AtomicUsize,
}

impl Ways for Originals {
    fn may_ask(&self, _: &str) -> bool {
        true
    }

    fn picture(&self, url: &str) -> Result<Option<Vec<u8>>, String> {
        self.asked.lock().expect("free").push(url.to_string());
        while self.lets.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |more| more.checked_sub(1)).is_err() {
            std::thread::sleep(Duration::from_millis(2));
        }
        let mut surface = skia_safe::surfaces::raster_n32_premul((813, 1_185)).expect("a surface");
        surface.canvas().clear(skia_safe::Color::from_rgb(255, 0, 255));
        let data = surface.image_snapshot().encode(None, skia_safe::EncodedImageFormat::JPEG, 95).expect("a picture");
        Ok(Some(data.as_bytes().to_vec()))
    }
}

/// A window shows a card large from its original, and a video showed the small picture of it, soft, though the original was here. Those not
/// here yet are asked for before the rest of the library, and waited for.
#[test]
fn a_card_shown_large_is_in_the_video_from_its_original() {
    let mut t = table(false);
    let own = bench(&t);
    let app = &mut t.window.hands.app;
    let url = |card: &Card| Card { image_url: Some(format!("https://made.example/{}.jpg", card.id.0)), ..card.clone() };
    // The card shown, the deck's first, stands last in the pool.
    let cards: Vec<Card> = app.builder.cards.cards().iter().rev().map(url).collect();
    let next = cards[4].image_url.clone().expect("its address");
    app.builder.renew_pool(CardIndex::build(cards));
    // The card stands there from the first frame, with nothing that fades.
    let mut p = of_a_deck(&t);
    for slide in &mut p.slides {
        slide.transition = Transition { kind: Transition::NONE.into(), ..Transition::new() };
    }
    let two = p.slides[2].id.clone();
    t.window.hands.app.with(|present: &mut Presentations, _| {
        present.create(p);
        present.turn_to(Some(&two));
    });
    t.window.settled();
    t.window.hands.dispatch(Input::Key("f5", false, true, false));
    t.record();
    t.pass(1_500);
    t.window.key("escape");
    t.kept();
    t.until("shown", |t| t.says("Takes of "));
    // Nothing before the person is of the take: what comes first is what the video asks for.
    let app = &mut t.window.hands.app;
    app.builder.deck = Deck::default();
    app.builder.selection = None;
    app.builder.query = "no card is called this".into();
    app.update_settings(|s| s.start.seen = "1.0.0".into());
    let server = Arc::new(Originals::default());
    let quick = Manners { pace: Duration::ZERO, again: Duration::from_millis(150) };
    assert!(art_library::opened_by(app, Arc::clone(&server) as Arc<dyn Ways>, quick).is_some());
    t.until("four are out", |_| server.asked.lock().expect("free").len() == 4);
    t.press("Render");
    t.until("waited for", |t| t.says("Getting the art ready"));
    for _ in 0..60 {
        t.window.settled();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(own.shape.lock().expect("free").is_none(), "not a frame before they are here");
    // The next the library takes is one of the video's, and not the next of the pool.
    server.lets.store(1, Ordering::SeqCst);
    t.until("a fifth", |_| server.asked.lock().expect("free").len() == 5);
    let asked = server.asked.lock().expect("free").clone();
    assert_ne!(asked[4], next, "{asked:?}");
    server.lets.store(10_000, Ordering::SeqCst);
    t.rendered();
    let frames = own.frames.lock().expect("free").clone();
    let pink = |p: &[u8]| p[0] > 200 && p[1] < 60 && p[2] > 200;
    for at in [0, 15] {
        let from_it = frames[at].chunks_exact(4).filter(|p| pink(p)).count();
        assert!(from_it > 100_000, "{from_it} pixels of frame {at} are the original's");
    }
}

#[test]
fn a_video_stopped_leaves_nothing_and_the_window_goes_on_meanwhile() {
    let mut t = table(true);
    let own = bench(&t);
    let take = t.taken(2_000, &[]);
    own.stalls.store(true, Ordering::SeqCst);
    t.press("Render");
    t.until("begun", |t| own.shape.lock().expect("free").is_some() && t.says("Drawing") | t.says("Getting the camera"));
    assert!(t.says("Rendering Take 1") && t.says(" \u{b7} rendering") && t.says("The first frame\u{2026}"));
    assert!(videos(&t, &take).is_empty() && t.place(&take, HALF).exists(), "it has no name of a video yet");
    // Another is not begun, and the page is worked meanwhile.
    t.window.hands.app.with(|takes: &mut Takes, app| takes.render(app, &take.id, (320, 180)));
    t.window.settled();
    assert!(t.says("One take renders at a time: Take 1 is rendering"));
    t.window.key("escape");
    t.window.click("present:bar:ways");
    t.window.key("escape");
    t.window.hands.dispatch(Input::Key("r", true, false, true));
    t.until("shown", |t| t.says("Stop rendering"));
    t.press("Stop rendering");
    assert!(t.says("Rendering Take 1 stopped") && !t.says("Stop rendering"));
    t.rendered();
    assert!(videos(&t, &take).is_empty() && t.says("not rendered yet"));
    // And it may be made after all.
    own.stalls.store(false, Ordering::SeqCst);
    t.press("Render");
    t.rendered();
    assert_eq!(videos(&t, &take), ["Take 1.mp4"]);
}

#[test]
fn a_full_disk_is_said_and_the_video_before_stays() {
    let mut t = table(false);
    let own = bench(&t);
    let take = t.taken(2_000, &[]);
    t.press("Render");
    t.rendered();
    t.window.hands.app.with(|takes: &mut Takes, app| takes.rename(app, &take.id, "Another"));
    for unfinished in [false, true] {
        own.unfinished.store(unfinished, Ordering::SeqCst);
        own.refuses.store(if unfinished { 0 } else { 20 }, Ordering::SeqCst);
        t.press("Render again");
        t.until("said", |t| t.says("Another could not be rendered: No space left on device"));
        t.rendered();
        assert_eq!(videos(&t, &take), ["Take 1.mp4"]);
        assert!(t.window.says("Play"));
        t.pass(13_000);
    }
    // Made at last, it takes the first one's place, whatever the take is called by then.
    own.unfinished.store(false, Ordering::SeqCst);
    own.refuses.store(0, Ordering::SeqCst);
    own.stalls.store(true, Ordering::SeqCst);
    t.press("Render again");
    t.window.hands.app.with(|takes: &mut Takes, app| takes.rename(app, &take.id, "A third"));
    own.stalls.store(false, Ordering::SeqCst);
    t.rendered();
    assert_eq!(videos(&t, &take), ["Another.mp4"]);
    let kept = t.store().of(&take.presentation_id).remove(0);
    assert_eq!((kept.name.as_str(), kept.rendered.as_deref()), ("A third", Some("Another.mp4")));
    t.window.asked();
    t.press("Play");
    assert_eq!(t.window.asked(), [Ask::Show(t.place(&take, "Another.mp4"))]);
}

#[test]
fn a_take_deleted_or_an_app_closed_ends_its_video() {
    let mut t = table(false);
    let own = bench(&t);
    let take = t.taken(2_000, &[]);
    own.stalls.store(true, Ordering::SeqCst);
    t.press("Render");
    t.until("begun", |_| own.shape.lock().expect("free").is_some());
    let folder = t.place(&take, Take::FILE).parent().expect("a folder").to_path_buf();
    t.press("Delete");
    t.press("Delete the take");
    assert!(t.takes().rendering.is_none());
    t.rendered();
    assert!(!folder.exists());
    let mut t = table(false);
    let own = bench(&t);
    let take = t.taken(2_000, &[]);
    own.stalls.store(true, Ordering::SeqCst);
    t.press("Render");
    t.until("begun", |_| own.shape.lock().expect("free").is_some());
    neue_pages::present::holder::closing(&mut t.window.hands.app);
    assert!(videos(&t, &take).is_empty(), "whole or gone before the app is");
}

#[test]
fn a_video_that_does_not_fit_is_not_begun_and_a_full_disk_is_said() {
    let mut t = table(false);
    let own = bench(&t);
    let take = t.taken(2_000, &[]);
    let room = Arc::new(AtomicU64::new(1_000_000));
    let left = Arc::clone(&room);
    takes::roomed_by(&mut t.window.hands.app, Arc::new(move || Some(left.load(Ordering::SeqCst))));
    t.press("Render");
    t.rendered();
    assert!(t.says("only 1 MB are free on this disk, and the video may take"), "{:?}", t.window.said());
    assert!(own.shape.lock().expect("free").is_none() && videos(&t, &take).is_empty());
    // It fills as the video is written, and the encoder says something else.
    room.store(1_000_000_000, Ordering::SeqCst);
    own.stalls.store(true, Ordering::SeqCst);
    own.refuses.store(1, Ordering::SeqCst);
    t.press("Render");
    t.until("begun", |_| own.shape.lock().expect("free").is_some());
    room.store(0, Ordering::SeqCst);
    own.stalls.store(false, Ordering::SeqCst);
    t.rendered();
    assert!(t.says("could not be rendered: the disk is full ("), "{:?}", t.window.said());
}

/// An encoder may take its time to let go, and the system does not wait for an app that is left.
#[test]
fn leaving_the_app_does_not_wait_for_a_render_that_was_stopped() {
    let mut t = table(false);
    let own = bench(&t);
    t.taken(2_000, &[]);
    own.stalls.store(true, Ordering::SeqCst);
    own.lingers.store(true, Ordering::SeqCst);
    t.press("Render");
    t.until("begun", |_| own.shape.lock().expect("free").is_some());
    assert!(takes::renders(&t.window.hands.app));
    t.window.hands.app.with(|takes: &mut Takes, app| takes.cancel_render(app));
    // This would never return: nothing lets it go before it does.
    neue_pages::present::holder::out_of_sight(&mut t.window.hands.app);
    assert!(t.takes().busy() && !takes::renders(&t.window.hands.app));
    own.lingers.store(false, Ordering::SeqCst);
    neue_pages::present::holder::closing(&mut t.window.hands.app);
    assert!(!t.takes().busy(), "and an app that ends does");
}

#[test]
fn a_video_goes_on_while_a_phone_is_put_away() {
    let mut t = table(false);
    let own = bench(&t);
    let take = t.taken(2_000, &[]);
    own.stalls.store(true, Ordering::SeqCst);
    t.press("Render");
    t.until("begun", |_| own.shape.lock().expect("free").is_some());
    neue_pages::present::holder::out_of_sight(&mut t.window.hands.app);
    assert!(t.takes().rendering.is_some());
    neue_pages::present::takes::in_sight(&mut t.window.hands.app);
    own.stalls.store(false, Ordering::SeqCst);
    t.rendered();
    assert_eq!(videos(&t, &take), ["Take 1.mp4"]);
}

#[test]
fn a_half_made_video_is_swept_away_at_the_next_start() {
    let mut t = table(false);
    let take = t.taken(2_000, &[]);
    for name in [HALF, "Take 1.mp4"] {
        std::fs::write(t.place(&take, name), "x").expect("written");
    }
    let devices = Arc::clone(&t.devices);
    takes::recorded_with(&mut t.window.hands.app, devices);
    t.until("looked", |t| !t.takes().busy());
    assert!(videos(&t, &take) == ["Take 1.mp4"] && !t.place(&take, HALF).exists());
}

/// Whatever a take is called, its video has never the name of one half made.
#[test]
fn a_take_called_rendering_keeps_its_video() {
    let mut t = table(false);
    bench(&t);
    let take = t.taken(2_000, &[]);
    t.window.hands.app.with(|takes: &mut Takes, app| takes.rename(app, &take.id, "rendering"));
    t.press("Render");
    t.rendered();
    assert_eq!(videos(&t, &take), ["rendering.mp4"]);
    let devices = Arc::clone(&t.devices);
    takes::recorded_with(&mut t.window.hands.app, devices);
    t.until("looked", |t| !t.takes().busy());
    assert_eq!(videos(&t, &take), ["rendering.mp4"], "nor at the next start");
}

/// A video a player has open cannot be written over on Windows. A folder in its place stands for it here.
#[test]
fn a_video_that_cannot_take_its_name_is_kept_by_another() {
    let mut t = table(false);
    bench(&t);
    let take = t.taken(2_000, &[]);
    std::fs::create_dir_all(t.place(&take, "Take 1.mp4").join("held")).expect("made");
    t.press("Render");
    t.rendered();
    assert_eq!(videos(&t, &take), ["Take 1 (2).mp4", "Take 1.mp4"]);
    assert_eq!(t.store().of(&take.presentation_id)[0].rendered.as_deref(), Some("Take 1 (2).mp4"));
}

/// One stopped may take a moment to end: the next waits for it, or its half would be swept away as the first one's.
#[test]
fn a_render_begun_as_another_stops_waits_for_it() {
    let mut t = table(false);
    let own = bench(&t);
    let take = t.taken(2_000, &[]);
    own.stalls.store(true, Ordering::SeqCst);
    own.lingers.store(true, Ordering::SeqCst);
    t.press("Render");
    // Not as soon as its file is begun: stopped before its first picture it is over at once, and the second is right to begin.
    t.until("at its first picture", |_| own.holds.load(Ordering::SeqCst));
    *own.shape.lock().expect("free") = None;
    let id = take.id.clone();
    t.window.hands.app.with(|takes: &mut Takes, app| {
        takes.cancel_render(app);
        takes.render(app, &id, (1_920, 1_080));
    });
    for _ in 0..40 {
        t.window.settled();
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(own.shape.lock().expect("free").is_none(), "the second has not begun its file");
    own.stalls.store(false, Ordering::SeqCst);
    own.lingers.store(false, Ordering::SeqCst);
    t.rendered();
    assert_eq!(videos(&t, &take), ["Take 1.mp4"]);
}

#[test]
fn a_take_that_says_what_no_build_of_ours_does_is_drawn_all_the_same() {
    let mut t = table(false);
    let own = bench(&t);
    let take = t.taken(2_000, &[]);
    // Slides that are not there, a kind of event of a later build, and events out of order.
    let event = |at: i64, kind: &str, slide: i32| TakeEvent { slide, step: slide, ..TakeEvent::new(at, kind) };
    let events = vec![
        event(1_500, TakeEvent::GO, 1),
        event(300, TakeEvent::GO, 77),
        event(400, "LATER", 0),
        event(600, TakeEvent::GO, -3),
        event(700, TakeEvent::OVERVIEW, 0),
        event(900, TakeEvent::BLANK, 0),
    ];
    let odd = Take { events, camera: Some("gone.frames".into()), audio: Some("gone.wav".into()), ..take.clone() };
    t.store().write(&odd).expect("written");
    t.window.hands.app.with(|takes: &mut Takes, app| takes.load(app, &take.presentation_id));
    t.until("read", |t| !t.takes().busy());
    t.press("Render");
    t.rendered();
    let frames = own.frames.lock().expect("free").len();
    assert_eq!(frames, 60, "{:?}", t.window.said());
}

#[test]
fn a_take_kotlin_recorded_is_listed_here() {
    let mut t = table(true);
    let take = brought(&mut t);
    assert!(t.says("0:01") && t.says("camera \u{b7} sound \u{b7} 2 clicks"), "{:?}", t.window.said());
    assert_eq!((take.camera.as_deref(), take.duration_ms, take.events.len()), (Some(Take::CAMERA), 1_000, 2));
    assert_eq!(t.store().frozen(&take).expect("reads").slides.len(), 2);
    let sound = neue_takes::sound::Reader::open(&t.place(&take, Take::AUDIO)).expect("reads").expect("a WAV");
    assert_eq!((sound.rate(), sound.channels(), sound.samples().1), (8_000, 1, 8_000));
}

/// The take of ours that Kotlin's test renders, recorded again with `NEUE_TAKES_WRITE=1`, and held to read as it did.
#[test]
fn a_take_of_ours_is_kept_for_kotlin() {
    if std::env::var_os("NEUE_TAKES_WRITE").is_some() {
        let mut t = table(true);
        let take = t.taken(1_000, &[500]);
        let (from, to) = (t.store().folder_of(&take).expect("a place"), fixture("rust"));
        std::fs::create_dir_all(&to).expect("made");
        for file in std::fs::read_dir(from).expect("recorded").flatten() {
            std::fs::copy(file.path(), to.join(file.file_name())).expect("copied");
        }
    }
    let read = |file: &str| std::fs::read_to_string(fixture("rust").join(file)).expect("there");
    let take = neue_core::present::record::take::decode(Some(&read(Take::FILE))).expect("a take");
    assert_eq!(
        (take.name.as_str(), take.duration_ms, take.camera.as_deref()),
        ("Take 1", 1_000, Some(Take::CAMERA_FRAMES))
    );
    let p = neue_core::present::present_codec::decode(Some(&read(Take::PRESENTATION))).expect("a talk");
    assert_eq!((p.id.as_str(), p.slides.len()), (take.presentation_id.as_str(), 3));
    let frames = Reader::open(&fixture("rust").join(Take::CAMERA_FRAMES)).expect("whole");
    assert!(frames.entries().len() > 3 && frames.entries().iter().all(|entry| (0..=1_000).contains(&entry.at)));
}
