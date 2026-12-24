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
use neue_pages::menus::Ask;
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
    /// The same of the microphones.
    heard: Mutex<Vec<Option<String>>>,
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
        Ok(vec!["Made-up eye".into(), "Second eye".into()])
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
        vec!["Made-up ear".into(), "Second ear".into()]
    }

    fn microphone(&self, name: Option<&str>, woken: Woken) -> Result<Microphone, String> {
        self.heard.lock().expect("free").push(name.map(str::to_string));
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

    /// A press on what says `words`, the newest of them.
    fn press(&mut self, words: &str) {
        let found =
            self.window.hands.page.readings().into_iter().rfind(|r| r.value == words && r.exact[0] < r.exact[2]);
        let [left, top, right, bottom] =
            found.unwrap_or_else(|| panic!("nothing says {words}: {:?}", self.window.said())).exact;
        self.window.click_at((f32::midpoint(left, right), f32::midpoint(top, bottom)), Button::Primary);
        self.window.settled();
    }

    /// A take of `ms` recorded and shown, its slides turned to at the moments of `clicks`.
    fn taken(&mut self, ms: i64, clicks: &[i64]) -> Take {
        self.window.key("f5");
        self.record();
        let mut now = 0;
        for at in clicks {
            self.pass(at - now);
            self.window.key("right");
            now = *at;
        }
        self.pass(ms - now);
        self.window.key("escape");
        let take = self.kept().remove(0);
        self.until("shown", |t| t.says("Takes of "));
        take
    }

    fn held(&self) -> (usize, usize) {
        (self.devices.cameras.load(Ordering::SeqCst), self.devices.microphones.load(Ordering::SeqCst))
    }

    fn store(&self) -> Store {
        Store::new(self.window.hands.app.folder.clone().expect("a folder"))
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
    t.until("the takes made are shown", |t| t.says("Takes of ") && t.says("Take 1"));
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
    t.until("shown", |t| t.says("Takes of ") && t.says("Take 1"));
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
    t.until("shown", |t| t.says("Takes of "));
    t.window.key("escape");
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

#[test]
fn a_take_is_named_copied_from_shown_in_its_folder_and_deleted_from_its_dialog() {
    let mut t = table(true);
    let take = t.taken(35_000, &[12_000, 23_000]);
    assert!(t.says("0:35") && t.says("camera \u{b7} sound \u{b7} 3 clicks \u{b7} "), "{:?}", t.window.said());
    assert!(t.says("not rendered yet") && !t.says("The app closed while") && !t.window.says("Play"));
    // Its name: Enter and Done both take it, and one of spaces changes nothing.
    for (keys, name) in [(true, "The opening"), (false, "The opening, again")] {
        t.press("Rename");
        t.press("Take 1");
        t.window.hands.dispatch(Input::Query(name));
        if keys {
            t.window.key("enter");
        } else {
            t.press("Done");
        }
        t.until("written", |t| !t.takes().busy());
        assert_eq!(t.store().of(&take.presentation_id)[0].name, name);
        assert!(t.window.says(name) && !t.window.says("Done"));
        t.window.hands.app.with(|takes: &mut Takes, app| takes.rename(app, &take.id, "Take 1"));
        t.until("as it was", |t| !t.takes().busy() && t.window.says("Take 1"));
    }
    t.press("Rename");
    t.press("Take 1");
    t.window.hands.dispatch(Input::Query("  "));
    t.window.key("enter");
    t.until("written", |t| !t.takes().busy());
    assert_eq!(t.store().of(&take.presentation_id)[0].name, "Take 1");
    t.window.asked();
    t.press("Copy chapters");
    t.until("copied", |t| !t.window.hands.app.asked.is_empty());
    let [Ask::Copy { text, said }] = &t.window.asked()[..] else { panic!("no words") };
    assert_eq!(text, "0:00 Opening\n0:12 Slide two\n0:23 Slide three");
    assert_eq!(said, "Chapters copied: paste them into the video's description");
    t.press("Show in folder");
    let folder = t.place(&take, Take::FILE).parent().expect("a folder").to_path_buf();
    assert_eq!(t.window.asked(), [Ask::Show(folder.clone())]);
    // Its delete asks first, over the takes, which stay.
    t.press("Delete");
    assert!(t.says("Delete Take 1?") && t.says("go from this computer. The presentation stays."));
    t.press("Keep it");
    assert!(folder.exists() && t.window.says("Take 1"));
    t.press("Delete");
    t.press("Delete the take");
    t.until("gone", |_| !folder.exists());
    assert!(t.says("No takes yet.") && t.says("Takes of "));
}

#[test]
fn a_take_with_few_chapters_says_why_there_are_none() {
    let mut t = table(false);
    t.taken(3_000, &[]);
    t.press("Copy chapters");
    t.until("said", |t| t.says("No chapters: YouTube needs at least three"));
    assert!(t.window.asked().is_empty());
}

#[test]
fn a_video_is_played_and_kept_by_its_takes_name_and_no_other_file_is() {
    let mut t = table(false);
    let take = t.taken(2_000, &[]);
    let of = take.presentation_id.clone();
    let with = |t: &mut Table, file: &str| {
        let path = t.place(&take, "video.mp4").with_file_name(file);
        std::fs::write(&path, vec![0; 2_000_000]).expect("written");
        let codec = Some("h264_mf".to_string());
        let next = Take { name: "A/B".into(), rendered: Some(file.into()), rendered_codec: codec, ..take.clone() };
        t.store().write(&next).expect("written");
        t.window.hands.app.with(|takes: &mut Takes, app| takes.load(app, &of));
        t.until("read", |t| !t.takes().busy());
        path
    };
    let path = with(&mut t, "A B.mp4");
    assert!(t.says("2 MB \u{b7} video: H.264 MP4") && t.window.says("Render again"), "{:?}", t.window.said());
    t.press("Play");
    t.press("Save a copy\u{2026}");
    assert_eq!(t.window.asked(), [Ask::Show(path.clone()), Ask::KeepFile { name: "A B.mp4".into(), from: path }]);
    with(&mut t, "A B.exe");
    assert!(t.says("not rendered yet") && !t.window.says("Play") && t.window.says("Render"));
}

#[test]
fn a_take_the_app_ended_on_is_offered_once() {
    let mut t = table(false);
    let take = t.taken(8_000, &[4_000]);
    t.window.key("escape");
    let cut = Take { finished: false, ..take.clone() };
    // The store that wrote it finished passes an earlier word over: this is another start of the app.
    t.store().write(&cut).expect("written");
    t.window.click("present:bar:back");
    t.window.go(PageId::Decks);
    let capture = || Arc::new(MadeUp::default()) as Arc<dyn Capture>;
    takes::recorded_with(&mut t.window.hands.app, capture());
    let words = "The app closed while Take 1 of ";
    t.until("offered", |t| t.says(words) && t.says("What it wrote down is kept"));
    t.press("Takes");
    t.until("shown", |t| t.says("Takes of ") && t.says("The app closed while this take was recording"));
    assert_eq!(t.window.hands.shell.page(), PageId::Present);
    assert_eq!(present(&t.window).open().expect("open").id, take.presentation_id);
    t.window.key("escape");
    t.pass(20_000);
    takes::recorded_with(&mut t.window.hands.app, capture());
    t.until("looked", |t| !t.takes().busy());
    assert!(!t.says(words));
}

#[test]
fn the_camera_and_the_microphone_are_seen_heard_and_let_go_of() {
    let mut t = table(true);
    assert_eq!(t.held(), (0, 0));
    t.window.click("present:bar:ways");
    t.window.click("menu:ways:devices");
    t.until("both open", |t| t.held() == (1, 1) && t.takes().newest().is_some() && t.says("Speak: the figure follows"));
    let devices = Arc::clone(&t.devices);
    let asked = move || (devices.asked.lock().expect("free").clone(), devices.heard.lock().expect("free").clone());
    assert_eq!(asked(), (vec![None], vec![None]), "the system's own, asked for once");
    // The picture, mirrored or not, in its room, and a level that is one.
    assert!(t.window.says("Made-up eye\u{2026}") && t.window.says("Made-up ear\u{2026}"), "{:?}", t.window.said());
    assert!(t.window.said().iter().any(|said| said.ends_with(" %") && said != "0 %"), "{:?}", t.window.said());
    let red = t.window.picture().as_chunks::<4>().0.iter().filter(|p| p[0].abs_diff(200) < 12 && p[1] < 60).count();
    assert!(red.abs_diff(560 * 315) < 3_000, "{red}");
    // Another of each: the last is let go of first.
    t.press("Made-up eye\u{2026}");
    t.window.click("menu:prop:1");
    t.press("Made-up ear\u{2026}");
    t.window.click("menu:prop:1");
    t.until("the others", |t| t.held() == (1, 1) && asked().0.len() == 2 && t.says("Speak:") && !t.takes().opens());
    assert_eq!(asked(), (vec![None, Some("Second eye".into())], vec![None, Some("Second ear".into())]));
    // The figures below, and what is kept of all of it.
    for words in ["5 seconds", "60"] {
        t.press(words);
    }
    let toggles: Vec<String> = t
        .window
        .hands
        .page
        .presses()
        .iter()
        .map(|(press, _)| press.name.clone())
        .filter(|n| n.starts_with("present:asked:1:"))
        .collect();
    t.window.click(toggles.last().expect("the last one"));
    t.window.click("present:foot:1:0");
    let record = t.window.hands.app.settings().record.clone();
    assert_eq!((record.camera.as_deref(), record.microphone.as_deref()), (Some("Second eye"), Some("Second ear")));
    assert_eq!((record.countdown, record.fps, record.live_camera, record.chosen), (5, 60, false, true));
    t.until("let go of", |t| t.held() == (0, 0));
}

#[test]
fn the_devices_are_let_go_of_however_their_dialog_goes() {
    let mut t = table(true);
    let opened = |t: &mut Table| {
        t.window.click("present:bar:ways");
        t.window.click("menu:ways:devices");
        t.until("both open", |t| t.held() == (1, 1) && t.says("Speak:"));
    };
    opened(&mut t);
    t.window.key("escape");
    t.until("closed", |t| t.held() == (0, 0));
    opened(&mut t);
    t.window.go(PageId::Decks);
    t.until("closed", |t| t.held() == (0, 0));
    t.window.go(PageId::Present);
    opened(&mut t);
    // Muted, the microphone is let go of while the camera stays.
    t.window.hands.app.update_settings(|settings| settings.record.muted = true);
    t.until("muted", |t| t.held() == (1, 0) && t.says("No sound: a take records the slides and your camera."));
    neue_pages::present::holder::closing(&mut t.window.hands.app);
    t.until("the app ends", |t| t.held() == (0, 0));
}

#[test]
fn a_camera_that_is_refused_is_said_and_not_asked_for_again_and_again() {
    let mut t = table(true);
    *t.devices.refuses.lock().expect("free") = Some("Made-up eye would not open: busy".into());
    t.window.click("present:bar:ways");
    t.window.click("menu:ways:devices");
    t.until("said", |t| t.says("Made-up eye would not open: busy") && t.says("Speak:"));
    t.pass(1_000);
    assert_eq!(t.devices.asked.lock().expect("free").len(), 1);
}
