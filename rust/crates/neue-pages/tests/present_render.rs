//! A take's video: what is drawn for it is what the presenter showed, and what is not whole is never left looking so.
#![cfg(unix)]

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::takes::{Table, table};
use neue_core::kotlin::random::Random;
use neue_core::present::edit::present_edits::{self, Beginning};
use neue_core::present::present_model::Presentation;
use neue_core::present::record::encoder_pick;
use neue_core::present::record::take::{Take, TakeEvent};
use neue_core::present::stage::webcam_layout::WebcamZone;
use neue_core::present::themes;
use neue_pages::desk::{Button, Input};
use neue_pages::menus::Ask;
use neue_pages::present::holder::Presentations;
use neue_pages::present::service::Source;
use neue_pages::present::takes::{self, Takes};
use neue_takes::frames::{Reader, Track};
use neue_takes::program::Program;
use neue_takes::store::{HALF, Store};
use neue_takes::video::{Cutting, Film, Shape, Studio, Video};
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

fn rendered(t: &mut Table) {
    t.until("whole", |t| t.takes().rendering.is_none() && !t.takes().busy());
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
    rendered(&mut t);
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
    rendered(&mut t);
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
    for _ in 0..500 {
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
    rendered(&mut t);
    let frames = own.frames.lock().expect("free").clone();
    let colours = frames.last().expect("a frame").chunks_exact(4).filter(|p| p[0].abs_diff(p[1]) > 60).count();
    assert!(colours > 5_000, "{colours}");
    assert!(!t.window.hands.app.faces.settle().contains(&last), "nothing is asked for once it is made");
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
    rendered(&mut t);
    assert!(videos(&t, &take).is_empty() && t.says("not rendered yet"));
    // And it may be made after all.
    own.stalls.store(false, Ordering::SeqCst);
    t.press("Render");
    rendered(&mut t);
    assert_eq!(videos(&t, &take), ["Take 1.mp4"]);
}

#[test]
fn a_full_disk_is_said_and_the_video_before_stays() {
    let mut t = table(false);
    let own = bench(&t);
    let take = t.taken(2_000, &[]);
    t.press("Render");
    rendered(&mut t);
    t.window.hands.app.with(|takes: &mut Takes, app| takes.rename(app, &take.id, "Another"));
    for unfinished in [false, true] {
        own.unfinished.store(unfinished, Ordering::SeqCst);
        own.refuses.store(if unfinished { 0 } else { 20 }, Ordering::SeqCst);
        t.press("Render again");
        t.until("said", |t| t.says("Another could not be rendered: No space left on device"));
        rendered(&mut t);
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
    rendered(&mut t);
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
    rendered(&mut t);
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
    rendered(&mut t);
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
    rendered(&mut t);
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
    rendered(&mut t);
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
    rendered(&mut t);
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
    rendered(&mut t);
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
    t.until("begun", |_| own.shape.lock().expect("free").is_some());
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
    rendered(&mut t);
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
    rendered(&mut t);
    let frames = own.frames.lock().expect("free").len();
    assert_eq!(frames, 60, "{:?}", t.window.said());
}

/// `TakeRenderTest`, whole: a real MP4 out of a take just recorded, read back.
/// `NEUE_FFMPEG=<its folder> cargo test -p neue-pages --test present_render -- --ignored`.
#[test]
#[ignore = "it needs FFmpeg beside it"]
fn a_take_renders_into_a_real_video() {
    let folder = PathBuf::from(std::env::var_os("NEUE_FFMPEG").expect("NEUE_FFMPEG names its folder"));
    let mut t = table(true);
    let program = Program::at(&folder).expect("there");
    *t.devices.studio.lock().expect("free") = Some(Arc::new(Cutting { os: encoder_pick::LINUX, program }));
    let take = t.taken(3_000, &[1_200]);
    let began = std::time::Instant::now();
    t.press("Render");
    t.until("begun", |t| t.says("Rendering Take 1"));
    t.until("whole", |t| t.takes().rendering.is_none() && !t.takes().busy());
    println!("{:?} {:?}", began.elapsed(), t.window.said());
    let video = t.place(&take, "Take 1.mp4");
    let read = Command::new(folder.join("ffprobe"))
        .args(["-v", "error", "-count_frames", "-show_entries"])
        .args([
            "stream=codec_name,codec_type,width,height,nb_read_frames,sample_rate,duration:format=duration,format_name",
        ])
        .args(["-of", "default=nw=1"])
        .arg(&video)
        .output()
        .expect("read");
    println!("{} {}", String::from_utf8_lossy(&read.stdout), String::from_utf8_lossy(&read.stderr));
    if let Some(out) = std::env::var_os("NEUE_RECORD_OUT") {
        std::fs::copy(video, PathBuf::from(out).join("ours.mp4")).expect("kept");
    }
}

/// `fixtures/takes/`: `kotlin/`, which Kotlin's app recorded, and `rust/`, which `TakeFixtureTest` renders there.
fn fixture(whose: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/takes").join(whose)
}

/// Kotlin's take put beside those of the presentation open, and the dialog on them.
fn brought(t: &mut Table) -> Take {
    let of = common::takes::present(&t.window).open().expect("open").id.clone();
    let take = Take::new("t-kotlin", &of);
    let store = t.store();
    let folder = store.folder_of(&take).expect("a place");
    std::fs::create_dir_all(&folder).expect("made");
    for file in std::fs::read_dir(fixture("kotlin")).expect("Kotlin's take").flatten() {
        std::fs::copy(file.path(), folder.join(file.file_name())).expect("copied");
    }
    t.window.click("present:bar:ways");
    t.window.click("menu:ways:takes");
    t.until("read", |t| t.says("Take 1"));
    store.of(&of).remove(0)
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

/// The same with `FFmpeg`: its camera, a Matroska file, stands in the video from the moment it began.
#[test]
#[ignore = "it needs FFmpeg beside it"]
fn a_take_kotlin_recorded_renders_here() {
    let folder = PathBuf::from(std::env::var_os("NEUE_FFMPEG").expect("NEUE_FFMPEG names its folder"));
    let mut t = table(true);
    let program = Program::at(&folder).expect("there");
    let take = brought(&mut t);
    let mut film = program.film(&t.store(), &take, &|| true).expect("read").expect("a camera");
    let begins: Vec<i64> =
        (0..30).map(|n| n * 1_000 / 30).filter(|at| film.advance_to(*at, &|| true).expect("read").is_some()).collect();
    // A Matroska file's moments are whole milliseconds, rounded, and a frame's are cut: one picture in three stands a frame late, and
    // the next takes its place there. Kotlin's own render has them so.
    assert_eq!((begins.len(), begins[0]), (16, 200), "{begins:?}");
    *t.devices.studio.lock().expect("free") = Some(Arc::new(Cutting { os: encoder_pick::LINUX, program }));
    t.press("Render");
    rendered(&mut t);
    assert!(t.says("Take 1 is a video: 0:01, VP9 MP4"), "{:?}", t.window.said());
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
