//! Present in the states the studio shoots (`fixtures/ui/present/shots.json`): the demo talk it makes of the builder's scene
//! (`--present=demo`, `NeueStudio.kt`), and what of the editor and the show is put on it (`PresentStudio.kt`).

use std::sync::Arc;
use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{Duration, Instant};

use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::kotlin::random::Random;
use neue_core::present::edit::present_edits::{self, Beginning};
use neue_core::present::edit::slide_zoom::SlideZoom;
use neue_core::present::edit::snap::Guide;
use neue_core::present::present_model::{Element, Presentation, Slide};
use neue_core::present::record::synthetic_camera::{self, HEIGHT, WIDTH};
use neue_core::present::record::take::{Take, TakeEvent};
use neue_core::present::record::take_paths;
use neue_core::present::stage::slide_camera;
use neue_core::present::stage::webcam_layout::{Box, WebcamZone};
use neue_core::present::themes;
use neue_pages::desk::Input;
use neue_pages::present::holder::{Presentations, Tab};
use neue_pages::present::render::Progress;
use neue_pages::present::service::Source;
use neue_pages::present::takes::{self, Phase, Rendering, Takes};
use neue_takes::camera::{Camera, Next, Woken};
use neue_takes::capture::Capture;
use neue_takes::microphone::{self, Microphone};
use neue_takes::store::Store;
use skia_safe::{AlphaType, ColorType, EncodedImageFormat};

use super::decks::{DAY, Shot, settle};
use super::frame::Framed;

/// A desk with no camera and no microphone, as the studio's machine: a take of the slides alone can be recorded.
pub struct NoDevices;

impl Capture for NoDevices {
    fn cameras(&self, _: &dyn Fn() -> bool) -> Result<Vec<String>, String> {
        Ok(Vec::new())
    }

    fn camera(&self, _: Option<&str>, _: Woken, _: &dyn Fn() -> bool) -> Result<Camera, String> {
        Err("No camera was found".into())
    }

    fn microphones(&self) -> Vec<String> {
        Vec::new()
    }

    fn microphone(&self, _: Option<&str>, _: Woken, _: &dyn Fn() -> bool) -> Result<Microphone, String> {
        Err("No microphone was found".into())
    }
}

/// The studio's talk, as `shot` asks for it.
fn demo(shot: &Shot, framed: &Framed) -> Presentation {
    let style = match shot.arg("present-style") {
        Some("slides") => Presentation::STYLE_SLIDES,
        Some("buildup") => Presentation::STYLE_BUILD_UP,
        _ => Presentation::STYLE_SPOTLIGHT,
    };
    let at = |preset: &str| WebcamZone { enabled: true, preset: preset.into(), ..WebcamZone::new() };
    let webcam =
        if shot.arg("present-webcam") == Some("off") { WebcamZone::new() } else { at(WebcamZone::BOTTOM_RIGHT) };
    let source = Source::builder(&framed.app);
    let theme = shot.arg("present-theme").and_then(themes::named).map_or(themes::MASTER.to_string(), |theme| theme.id);
    let begins = Beginning {
        id: "pstudio".into(),
        name: format!("{} deck profile", source.name),
        deck: Some(source.snapshot(&framed.app)),
        style: style.into(),
        theme,
        webcam,
        creator: "Robin Example".into(),
        now: DAY,
    };
    let mut p = present_edits::new_profile(begins, &mut Random::new(7));
    for focus in p.slides.iter_mut().filter_map(|slide| slide.deck.as_mut()).filter(|focus| !focus.all) {
        focus.note = "Why these: what they open, what they need, and the line they start.".into();
    }
    p
}

fn on(framed: &mut Framed, change: impl FnOnce(&mut Presentations, i64)) {
    framed.app.with(|present: &mut Presentations, app| change(present, app.time));
}

/// The threads heard out, and the window laid out over what they brought.
fn heard(framed: &mut Framed) {
    let until = Instant::now() + Duration::from_mins(1);
    while !framed.app.held::<Presentations>().is_some_and(|present| present.loaded) {
        assert!(Instant::now() < until, "Present never read its folder");
        framed.app.follow_rules();
        std::thread::sleep(Duration::from_millis(2));
    }
    settle(framed);
}

/// Present put in the state `shot` asks for.
pub fn put(shot: &Shot, framed: &mut Framed) {
    if shot.arg("present") != Some("demo") {
        return;
    }
    // The studio's are with Ai off.
    framed.app.update_settings(|s| s.ai.enabled = false);
    let recorded = shot.arg("present-record");
    let devices: Arc<dyn Capture> =
        if recorded.is_some() { Arc::new(Still(moment(shot))) } else { Arc::new(NoDevices) };
    takes::recorded_with(&mut framed.app, devices);
    let p = demo(shot, framed);
    let slides: Vec<String> = p.slides.iter().map(|slide| slide.id.clone()).collect();
    on(framed, |present, _| {
        present.create(p);
        if let Some(n) = shot.arg("present-slide") {
            present.turn_to(slides.get(n.parse::<usize>().expect("a place")).map(String::as_str));
        }
    });
    heard(framed);
    editor(shot, framed, &slides);
    settle(framed);
    if let Some(z) = shot.arg("present-zoom") {
        let zoom: f32 = z.parse().expect("a zoom");
        on(framed, |present, _| {
            let (w, h) = present.view;
            present.zoom = SlideZoom::FIT.zoom_around(zoom, (w / 2.0, h / 2.0), (w, h));
        });
    }
    match shot.arg("present-mode") {
        Some("library") => on(framed, |present, _| present.close()),
        Some("new") => {
            on(framed, |present, _| present.close());
            // The studio's scene brings its deck in as a file, so it is one of the library's.
            neue_pages::library::save_builder(&mut framed.app).expect("the deck is saved");
            framed.app.builder.toast = None;
            settle(framed);
            framed.press("present:new");
            on(framed, |present, _| {
                let open = present.library.first().map(Arc::clone).expect("the demo");
                present.open_it(&open);
            });
        }
        Some("add") => {
            framed.press("present:tool:8");
            framed.press(&format!("menu:modules:{}", shot.arg("present-add").expect("which")));
        }
        Some(mode @ ("play" | "overview" | "notes" | "console")) => show(shot, framed, mode),
        _ => {}
    }
    if let Some(what) = recorded {
        take(shot, framed, what, &slides);
    }
    settle(framed);
}

/// What `studioEditor` puts on the editor.
fn editor(shot: &Shot, framed: &mut Framed, slides: &[String]) {
    on(framed, |present, _| {
        if let Some(picks) = shot.arg("present-picks") {
            let ids: Vec<&String> = picks.split(',').map(|n| &slides[n.parse::<usize>().expect("a place")]).collect();
            present.turn_to(Some(ids[0]));
            present.picked = ids[1..].iter().map(|id| (*id).clone()).collect();
            present.sorter_focused = true;
        }
        if shot.arg("present-insert") == Some("chart") {
            let chart = neue_core::present::placeholders::chart();
            let base =
                Element { chart: Some(chart), ..Element::placed("chart", Element::CHART, 0.0, 0.0, 1200.0, 600.0) };
            let open = present.open().cloned().expect("the demo");
            let stage = present.stands.show(&open).stage(0);
            let at = neue_core::present::edit::editor_edits::place_in(&stage, base.w, base.h, 0.9);
            let e = Element { x: at.x, y: at.y, w: at.w, h: at.h, ..base };
            present.edit("Add", None, |mut p, _| {
                p.slides[0].elements.push(e);
                p
            });
            present.selection = vec!["chart".into()];
            present.tab = Tab::Element;
        }
        if shot.arg("present-camera") == Some("custom") {
            let (open, slide) = (present.open().cloned().expect("one"), present.slide().cloned().expect("a slide"));
            let zone = slide_camera::zone(&open, &slide).expect("the camera");
            let zone = Box { x: 140.0, y: 120.0, ..zone };
            present.edit("Camera", None, |mut p, _| {
                let moved = |s: Slide| if s.id == slide.id { slide_camera::moved(s, &zone) } else { s };
                p.slides = p.slides.into_iter().map(moved).collect();
                p
            });
            present.selection.clear();
            present.camera_picked = true;
            present.tab = Tab::Element;
        }
        if shot.arg("present-guides").is_some() {
            present.guides = vec![
                Guide { vertical: true, at: 960.0, from: 80.0, to: 1000.0 },
                Guide { vertical: false, at: 540.0, from: 120.0, to: 1800.0 },
            ];
        }
        if shot.arg("present-marquee").is_some() {
            present.marquee = Some(Box { x: 360.0, y: 260.0, w: 720.0, h: 420.0 });
        }
        present.tab = match shot.arg("present-tab") {
            Some("ANIMATE") => Tab::Animate,
            Some("DECK") => Tab::Deck,
            Some("THEME") => Tab::Theme,
            _ => present.tab,
        };
    });
}

/// Shown from the slide in view, long enough for everything to have come to rest.
fn show(shot: &Shot, framed: &mut Framed, mode: &str) {
    if mode == "console" {
        on(framed, |present, _| present.slides_window = true);
    }
    framed.run(DeskAction::PresentFromHere);
    match mode {
        "overview" => framed.run(DeskAction::PresentDeck),
        "notes" => framed.run(DeskAction::PresentNotes),
        _ => {}
    }
    if shot.arg("present-console-pen").is_some() {
        framed.run(DeskAction::PresentPen);
        on(framed, |present, _| {
            let playing = present.playing.as_mut().expect("a show");
            playing.ink = vec![vec![(300.0, 300.0), (600.0, 420.0), (900.0, 330.0)]];
        });
    }
    // As long as the studio's own clock has run by its picture: a second and a half.
    framed.dispatch_at(Input::Tick, 2_500);
}

/// The studio's camera, stopped at the picture its shot has, and its silent microphone.
struct Still(i32);

impl Capture for Still {
    fn cameras(&self, _: &dyn Fn() -> bool) -> Result<Vec<String>, String> {
        Ok(vec!["Synthetic camera".into()])
    }

    fn camera(&self, _: Option<&str>, woken: Woken, _: &dyn Fn() -> bool) -> Result<Camera, String> {
        let argb = synthetic_camera::frame(self.0, 30, WIDTH, HEIGHT).expect("a picture");
        let info = skia_safe::ImageInfo::new((WIDTH, HEIGHT), ColorType::BGRA8888, AlphaType::Opaque, None);
        let pixels = skia_safe::Data::new_copy(&synthetic_camera::bgra(&argb));
        let picture = skia_safe::images::raster_from_data(&info, pixels, WIDTH as usize * 4).expect("a picture");
        // The studio's comes as it is made, so nothing of it is lost here either.
        let whole = picture.encode(None, EncodedImageFormat::PNG, None).expect("a png").as_bytes().to_vec();
        let mut given = Some(whole);
        let source = move || {
            std::thread::sleep(Duration::from_millis(5));
            given.take().map_or(Next::Waiting, Next::Picture)
        };
        Camera::new("Synthetic camera", std::boxed::Box::new(source), woken).map_err(|why| why.to_string())
    }

    fn microphones(&self) -> Vec<String> {
        vec!["Silence".into()]
    }

    fn microphone(&self, _: Option<&str>, woken: Woken, _: &dyn Fn() -> bool) -> Result<Microphone, String> {
        Microphone::new(microphone::silent(), woken).map_err(|why| why.to_string())
    }
}

/// Which of the camera's pictures the studio's shot has: its number is in the cells across its top.
fn moment(shot: &Shot) -> i32 {
    match shot.name.as_str() {
        "countdown" => 279,
        "bar" => 375,
        "paused" => 422,
        "setup-lying" => 188,
        _ => 187,
    }
}

/// What the threads bring taken in until `done`.
fn until(framed: &mut Framed, what: &str, done: impl Fn(&Takes) -> bool) {
    let end = Instant::now() + Duration::from_mins(1);
    while !framed.app.held::<Takes>().is_some_and(&done) {
        assert!(Instant::now() < end, "never {what}");
        framed.app.follow_rules();
        std::thread::sleep(Duration::from_millis(2));
    }
    settle(framed);
}

/// A take as `studioRecord` leaves it: its devices chosen, five seconds of it recorded, or kept and shown.
fn take(shot: &Shot, framed: &mut Framed, what: &str, slides: &[String]) {
    if what == "setup" {
        if shot.name == "setup-lying" {
            // The menu is taller than a phone lying down, and its last row a scroll away: by the takes' own way there.
            framed.run(DeskAction::PresentTakes);
            framed.press("present:foot:0:0");
        } else {
            framed.press("present:bar:ways");
            framed.press("menu:ways:devices");
        }
        until(framed, "open", |takes| {
            takes.newest().is_some() && takes.devices.as_ref().is_some_and(|own| own.level().is_some())
        });
        return;
    }
    // Two clicks on from where the show began.
    if matches!(what, "takes" | "rendering") {
        on(framed, |present, _| present.turn_to(Some(&slides[4])));
        kept(shot, framed);
        settle(framed);
        framed.run(DeskAction::PresentTakes);
        until(framed, "read", |takes| !takes.busy() && !takes.takes.is_empty());
        if what == "rendering" {
            // As far as the studio's had come by its picture.
            let stage = "Drawing and encoding \u{b7} VP9 MP4".to_string();
            let progress = Progress { done: 106, total: 176, stage, left: Some(4_000), preview: None };
            framed.app.with(|takes: &mut Takes, app| {
                let own = Rendering::standing(app, takes.takes[0].clone(), progress);
                takes.rendering = Some(own.expect("begun"));
            });
            settle(framed);
        }
        return;
    }
    let now = Arc::new(AtomicI64::new(0));
    let clock = Arc::clone(&now);
    takes::timed_by(&mut framed.app, Arc::new(move || clock.load(Ordering::SeqCst)));
    framed.run(DeskAction::PresentRecord);
    until(framed, "ready", |takes| {
        takes.newest().is_some() && takes.recording.as_ref().is_some_and(|own| own.phase != Phase::Counting(None))
    });
    framed.dispatch_at(Input::Tick, 5_000);
    let clicks = if what == "countdown" { 0 } else { 2 };
    for click in 1..=clicks {
        framed.run(DeskAction::PresentNext);
        framed.dispatch_at(Input::Tick, 5_000 + click * 1_500);
    }
    // As long as the studio's had run by its picture.
    let long = match shot.name.as_str() {
        "countdown" => 6_300,
        "bar" => 11_300,
        _ => 5_300,
    };
    now.store(long, Ordering::SeqCst);
    if what == "paused" {
        framed.run(DeskAction::PresentRecord);
    }
    if what == "muted" {
        framed.run(DeskAction::PresentMute);
    }
    framed.dispatch_at(Input::Tick, 10_000);
}

/// 24 December 2026.
const DAWN: i64 = 1_798_070_400_000;

/// A take of five seconds with a camera, a sound and three moves, on this machine's disk.
fn kept(shot: &Shot, framed: &mut Framed) {
    // When the studio recorded its own: at so many minutes past two, the day they were shot.
    let minutes = match shot.name.as_str() {
        "takes" => 34,
        "takes-lying" => 65,
        _ => 35,
    };
    let began = DAWN + (2 * 60 + minutes) * 60_000;
    let of = framed.app.held::<Presentations>().and_then(|present| present.open()).cloned().expect("the talk");
    let store = Store::new(framed.app.folder.clone().expect("a folder"));
    let id = take_paths::id(began, 0);
    store.begin(&of, &id).expect("begun");
    let go = |at: i64, slide: i32| TakeEvent { slide, ..TakeEvent::new(at, TakeEvent::GO) };
    let take = Take {
        name: "Take 1".into(),
        started_at: began,
        duration_ms: 5_300,
        events: vec![go(0, 2), go(1_500, 3), go(3_000, 4)],
        camera: Some(Take::CAMERA_FRAMES.into()),
        audio: Some(Take::AUDIO.into()),
        ..Take::new(&id, &of.id)
    };
    store.write(&take).expect("written");
    std::fs::write(store.place(&of.id, &id, Take::AUDIO).expect("a place"), vec![0; 1_200_000]).expect("written");
}
