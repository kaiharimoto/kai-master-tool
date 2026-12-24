//! A take recorded over a show, by a made-up camera and a made-up microphone on a clock of the test's: what is written down, what
//! is kept, and that nothing is held a moment longer than it is wanted.
#![cfg(unix)]

mod common;

use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::window::Window;
use neue_core::present::present_model::{Element, Para, RunStyle, Slide};
use neue_core::present::record::take::{Take, TakeEvent};
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input};
use neue_pages::present::holder::Presentations;
use neue_pages::present::takes::{self, Phase, Takes};
use neue_pages::shell::PageId;
use neue_takes::camera::{Camera, Next, Woken};
use neue_takes::capture::Capture;
use neue_takes::frames::Reader;
use neue_takes::microphone::{Heard, Microphone};
use neue_takes::{sound, store::Store};

/// Devices that count who holds them.
#[derive(Default)]
struct MadeUp {
    cameras: Arc<AtomicUsize>,
    microphones: Arc<AtomicUsize>,
    /// Why the camera would not open.
    refuses: Mutex<Option<String>>,
    /// Which was asked for.
    asked: Mutex<Vec<Option<String>>>,
}

struct Held(Arc<AtomicUsize>);

impl Held {
    fn new(of: &Arc<AtomicUsize>) -> Self {
        of.fetch_add(1, Ordering::SeqCst);
        Held(Arc::clone(of))
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// A picture of one colour, a JPEG.
fn picture() -> Vec<u8> {
    let mut surface = skia_safe::surfaces::raster_n32_premul((64, 36)).expect("a surface");
    surface.canvas().clear(skia_safe::Color::from_rgb(200, 40, 40));
    let jpeg = surface.image_snapshot().encode(None, skia_safe::EncodedImageFormat::JPEG, 95).expect("a jpeg");
    jpeg.as_bytes().to_vec()
}

impl Capture for MadeUp {
    fn cameras(&self, _: &dyn Fn() -> bool) -> Result<Vec<String>, String> {
        Ok(vec!["Made-up eye".into()])
    }

    fn camera(&self, name: Option<&str>, woken: Woken, _: &dyn Fn() -> bool) -> Result<Camera, String> {
        self.asked.lock().expect("free").push(name.map(str::to_string));
        if let Some(why) = self.refuses.lock().expect("free").clone() {
            return Err(why);
        }
        let (held, jpeg) = (Held::new(&self.cameras), picture());
        let source = move || {
            let _ = &held;
            std::thread::sleep(Duration::from_millis(5));
            Next::Picture(jpeg.clone())
        };
        Camera::new("Made-up eye", Box::new(source), woken).map_err(|why| why.to_string())
    }

    fn microphones(&self) -> Vec<String> {
        vec!["Made-up ear".into()]
    }

    fn microphone(&self, _: Option<&str>, woken: Woken) -> Result<Microphone, String> {
        let (held, mut open) = (Held::new(&self.microphones), false);
        let ear = move || {
            let _ = &held;
            std::thread::sleep(Duration::from_millis(5));
            if std::mem::replace(&mut open, true) { Heard::Samples(vec![900; 40]) } else { Heard::Open(8_000) }
        };
        Microphone::new(Box::new(ear), woken).map_err(|why| why.to_string())
    }
}

struct Table {
    window: Window,
    devices: Arc<MadeUp>,
    now: Arc<AtomicI64>,
}

fn present(window: &Window) -> &Presentations {
    window.hands.app.held::<Presentations>().expect("Present")
}

/// A talk of three slides open in the editor, its camera on or off.
fn table(webcam: bool) -> Table {
    let mut window = Window::over(Form::Desk, (1920, 1080), 1.0, PageId::Present);
    let devices = Arc::new(MadeUp::default());
    takes::recorded_with(&mut window.hands.app, Arc::clone(&devices) as Arc<dyn Capture>);
    let now = Arc::new(AtomicI64::new(1_000));
    let clock = Arc::clone(&now);
    takes::timed_by(&mut window.hands.app, Arc::new(move || clock.load(Ordering::SeqCst)));
    let mut table = Table { window, devices, now };
    table.until("read", |t| present(&t.window).loaded);
    table.window.click("present:new");
    table.window.click("presentnew:blank");
    table.window.hands.app.with(|present: &mut Presentations, _| {
        present.edit("Test", None, |mut p, _| {
            let words = |said: &str| Element {
                paras: vec![Para::of(said, RunStyle::new(), Para::ALIGN_LEFT)],
                ..Element::placed("t", Element::TEXT, 200.0, 400.0, 700.0, 160.0)
            };
            let slide = |id: &str| Slide { title: format!("Slide {id}"), elements: vec![words(id)], ..Slide::new(id) };
            p.slides = vec![Slide { section: Some("Opening".into()), ..slide("one") }, slide("two"), slide("three")];
            p.webcam.enabled = webcam;
            p
        });
        present.seal();
        present.turn_to(Some("one"));
    });
    table.window.settled();
    table
}

impl Table {
    fn takes(&self) -> &Takes {
        self.window.hands.app.held::<Takes>().expect("takes")
    }

    fn until(&mut self, what: &str, done: impl Fn(&Table) -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        while !done(self) {
            assert!(Instant::now() < end, "never {what}: {:?}", self.window.said());
            self.window.settled();
            std::thread::sleep(Duration::from_millis(3));
        }
        self.window.settled();
    }

    /// Time goes by, for the window and for the take alike, a tenth of a second at a time.
    fn pass(&mut self, ms: i64) {
        for _ in 0..ms / 100 {
            self.now.fetch_add(100, Ordering::SeqCst);
            self.window.hands.clock += 100;
            // The devices' own threads have a moment as well.
            std::thread::sleep(Duration::from_millis(7));
            self.window.settled();
        }
    }

    /// A take begun by R and counted in, its devices open.
    fn record(&mut self) {
        self.window.key("r");
        self.until("ready", |t| {
            let own = t.takes().recording.as_ref().expect("a take");
            matches!(own.phase, Phase::Counting(Some(_))) && !t.takes().opens()
        });
        self.pass(3_000);
        assert_eq!(self.takes().recording.as_ref().expect("a take").phase, Phase::Recording);
    }

    fn kept(&mut self) -> Vec<Take> {
        self.until("kept", |t| t.takes().recording.is_none() && !t.takes().busy());
        assert_eq!(self.devices.microphones.load(Ordering::SeqCst), 0, "the microphone is let go of");
        let of = present(&self.window).open().expect("open").id.clone();
        let store = Store::new(self.window.hands.app.folder.clone().expect("a folder"));
        store.of(&of)
    }

    fn says(&self, words: &str) -> bool {
        self.window.mentions(words)
    }

    fn place(&self, take: &Take, file: &str) -> std::path::PathBuf {
        let store = Store::new(self.window.hands.app.folder.clone().expect("a folder"));
        store.place(&take.presentation_id, &take.id, file).expect("a place")
    }
}

fn kinds(take: &Take) -> Vec<(&str, i64)> {
    take.events.iter().map(|event| (event.kind.as_str(), event.at)).collect()
}

#[test]
fn a_take_is_the_show_as_it_was_given() {
    let mut t = table(true);
    t.window.key("f5");
    t.until("the camera in its zone", |t| t.takes().newest().is_some());
    t.record();
    assert!(t.says("Recording") && t.says("Pause") && t.says("Mark"), "{:?}", t.window.said());
    t.pass(2_000);
    t.window.key("right");
    t.pass(1_000);
    t.window.key("m");
    assert!(t.says("Chapter marked at 0:03"), "{:?}", t.window.said());
    // Paused, its clock stands still, though the presenter goes on.
    t.window.key("r");
    assert!(t.says("Paused") && t.says("Carry on") && t.says("0:03"));
    t.pass(5_000);
    t.window.key("right");
    t.pass(5_000);
    assert!(t.says("0:03"));
    t.window.key("r");
    t.pass(1_500);
    t.window.hands.dispatch(Input::Key("r", false, true, false));
    let takes = t.kept();
    assert_eq!(takes.len(), 1);
    let take = &takes[0];
    assert_eq!((take.name.as_str(), take.duration_ms, take.finished), ("Take 1", 4_500, true));
    let (go, mark) = (TakeEvent::GO, TakeEvent::MARK);
    assert_eq!(kinds(take), [(go, 0), (go, 2_000), (mark, 3_000), (go, 3_000)]);
    assert_eq!(take.events.iter().map(|event| event.slide).collect::<Vec<_>>(), [0, 1, 0, 2]);
    assert_eq!(take.events[2].text, "Slide two (0:03)");
    assert!(t.says("Take 1 kept: 0:04. Render it from Takes"), "{:?}", t.window.said());
    // Its camera has pictures at the take's own moments and none past its end, and its sound is a WAV.
    let mut frames = Reader::open(&t.place(take, take.camera.as_deref().expect("a camera"))).expect("whole");
    let moments: Vec<i64> = frames.entries().iter().map(|entry| entry.at).collect();
    assert!(
        moments.len() > 10 && moments.is_sorted() && moments.iter().all(|at| (0..=4_500).contains(at)),
        "{moments:?}"
    );
    assert!(frames.read(0).expect("one").starts_with(&[0xFF, 0xD8]));
    let sound = sound::Reader::open(&t.place(take, take.audio.as_deref().expect("sound"))).expect("read");
    assert_eq!(sound.expect("a WAV").rate(), 8_000);
    // The show goes on, with the camera in it; and when it ends, the camera is let go of.
    assert!(present(&t.window).playing.is_some());
    assert_eq!(t.devices.cameras.load(Ordering::SeqCst), 1);
    t.window.key("escape");
    t.until("the camera let go of", |t| t.devices.cameras.load(Ordering::SeqCst) == 0);
    assert!(t.takes().asked_for.is_some(), "the takes made are shown");
}

#[test]
fn a_take_put_off_leaves_nothing() {
    let mut t = table(true);
    t.window.key("f5");
    t.window.key("r");
    t.until("counting in", |t| t.says("Recording in 3") && t.says("Recording Take 1 begins"));
    t.pass(1_000);
    assert!(t.says("Recording in 2"), "{:?}", t.window.said());
    let not_now = t.window.at("present:take:off");
    t.window.click_at(not_now, Button::Primary);
    assert!(t.kept().is_empty() && !t.says("Too short"));
    let of = present(&t.window).open().expect("open").id.clone();
    let folder = t.window.hands.app.folder.clone().expect("a folder");
    t.until("its folder gone", |_| folder.list(&format!("present/{of}/takes")).unwrap_or_default().is_empty());
    assert_eq!(present(&t.window).playing.as_ref().expect("the show").cursor.slide, 0, "no click on the slide");
}

#[test]
fn one_of_less_than_a_second_is_a_slip() {
    let mut t = table(false);
    t.window.key("f5");
    t.record();
    t.pass(900);
    t.window.hands.dispatch(Input::Key("r", false, true, false));
    assert!(t.kept().is_empty());
    t.until("said", |t| t.says("Too short to keep: a take is at least a second"));
    // No camera was asked for by a talk that has none on.
    assert!(t.devices.asked.lock().expect("free").is_empty());
}

#[test]
fn the_shows_end_keeps_the_take_and_shows_it() {
    let mut t = table(false);
    t.window.key("f5");
    t.record();
    t.pass(2_500);
    t.window.key("escape");
    let takes = t.kept();
    assert_eq!((takes.len(), takes[0].duration_ms, takes[0].camera.as_deref()), (1, 2_500, None));
    assert_eq!(t.takes().asked_for.as_ref(), Some(&takes[0].presentation_id));
}

#[test]
fn a_camera_that_does_not_open_is_said_and_the_take_goes_on() {
    let mut t = table(true);
    *t.devices.refuses.lock().expect("free") = Some("Made-up eye would not open: busy".into());
    t.window.key("f5");
    t.record();
    assert!(t.says("Recording without the camera: Made-up eye would not open: busy"), "{:?}", t.window.said());
    t.pass(1_500);
    t.window.key("escape");
    let takes = t.kept();
    assert_eq!((takes[0].camera.as_deref(), takes[0].audio.as_deref()), (None, Some(Take::AUDIO)));
}

#[test]
fn what_is_recorded_is_written_down_every_five_seconds_and_kept_when_the_app_ends() {
    let mut t = table(false);
    t.window.key("f5");
    t.record();
    t.pass(5_600);
    let of = present(&t.window).open().expect("open").id.clone();
    let store = Store::new(t.window.hands.app.folder.clone().expect("a folder"));
    t.until("written down", |_| store.of(&of).first().is_some_and(|take| take.duration_ms >= 5_000));
    assert!(!store.of(&of)[0].finished);
    t.pass(1_000);
    neue_pages::present::holder::closing(&mut t.window.hands.app);
    let take = &store.of(&of)[0];
    assert_eq!((take.finished, take.duration_ms), (true, 6_600));
    assert_eq!(t.devices.microphones.load(Ordering::SeqCst), 0);
}

#[test]
fn a_right_click_on_the_light_marks_a_chapter_and_a_click_pauses() {
    let mut t = table(false);
    t.window.key("f5");
    t.record();
    t.pass(1_000);
    t.window.right_click("present:take:light");
    assert!(t.says("Chapter marked at 0:01"), "{:?}", t.window.said());
    t.window.click("present:take:light");
    assert!(t.says("Paused"));
    assert_eq!(present(&t.window).playing.as_ref().expect("the show").cursor.slide, 0, "no click on the slide");
}

#[test]
fn record_in_the_editor_presents_from_this_slide() {
    let mut t = table(false);
    t.window.hands.app.with(|present: &mut Presentations, _| present.turn_to(Some("two")));
    t.window.settled();
    t.window.click("present:bar:ways");
    t.window.click("menu:ways:record");
    assert_eq!(present(&t.window).playing.as_ref().expect("a show").cursor.slide, 1);
    assert!(t.takes().recording.is_some());
}

#[test]
fn a_presentation_deleted_takes_its_takes_with_it() {
    let mut t = table(false);
    t.window.key("f5");
    t.record();
    t.pass(1_500);
    t.window.key("escape");
    let of = t.kept()[0].presentation_id.clone();
    t.window.click("present:bar:back");
    t.window.click(&format!("present:more:{of}"));
    t.window.click("menu:presentation:delete");
    t.window.click("present:ask:does");
    let folder = t.window.hands.app.folder.clone().expect("a folder");
    t.until("gone", |_| folder.list(&format!("present/{of}/takes")).is_err());
}

#[test]
fn the_live_camera_stands_in_its_zone_and_not_when_it_is_not_wanted() {
    let red = |t: &Table| {
        let of = present(&t.window).open().expect("open").clone();
        let zone = neue_core::present::stage::slide_camera::zone(&of, &of.slides[0]).expect("a zone");
        let (x, y) = ((zone.x + zone.w / 2.0) as usize, (zone.y + zone.h / 2.0) as usize);
        let i = (y * 1_920 + x) * 4;
        let pixels = t.window.picture();
        pixels[i].abs_diff(200) < 12 && pixels[i + 1].abs_diff(40) < 12
    };
    let mut t = table(true);
    t.window.key("f5");
    t.until("a picture", |t| t.takes().newest().is_some());
    t.window.settled();
    assert!(red(&t));
    let mut t = table(true);
    t.window.hands.app.update_settings(|settings| settings.record.live_camera = false);
    t.window.key("f5");
    t.pass(300);
    assert!(!red(&t) && t.devices.asked.lock().expect("free").is_empty());
}
