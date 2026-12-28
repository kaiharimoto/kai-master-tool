//! A talk open in the editor on a desk whose camera, microphone and clock are made up.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use neue_core::present::present_model::{Element, Para, RunStyle, Slide};
use neue_core::present::record::take::Take;
use neue_pages::builder::Form;
use neue_pages::desk::Button;
use neue_pages::present::holder::Presentations;
use neue_pages::present::takes::{self, Phase, Takes};
use neue_pages::shell::PageId;
use neue_takes::camera::{Camera, Next, Woken};
use neue_takes::capture::Capture;
use neue_takes::microphone::{Ear, Heard, Microphone};
use neue_takes::store::Store;
use neue_takes::video::Studio;

use super::window::Window;

/// Devices that count who holds them.
#[derive(Default)]
pub struct MadeUp {
    /// There is none of either.
    pub none: bool,
    pub cameras: Arc<AtomicUsize>,
    pub microphones: Arc<AtomicUsize>,
    /// How many times a microphone was asked what it hears.
    pub listened: Arc<AtomicUsize>,
    /// Why the camera would not open.
    pub refuses: Mutex<Option<String>>,
    /// The person is still being asked whether the camera may be used.
    pub asks: AtomicBool,
    /// Why the microphone would not open.
    pub deaf: Mutex<Option<String>>,
    /// Another app has the microphone.
    pub taken: Arc<AtomicBool>,
    /// Which was asked for.
    pub asked: Mutex<Vec<Option<String>>>,
    /// The same of the microphones.
    pub heard: Mutex<Vec<Option<String>>>,
    /// What makes its videos.
    pub studio: Mutex<Option<Arc<dyn Studio>>>,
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

impl MadeUp {
    /// The microphone, or why it would not open.
    fn ears(&self, name: Option<&str>) -> Result<Ear, String> {
        self.heard.lock().expect("free").push(name.map(str::to_string));
        if let Some(why) = self.deaf.lock().expect("free").clone() {
            return Err(why);
        }
        let (held, mut open, mut loud) = (Held::new(&self.microphones), false, 0);
        let (listened, taken, mut silenced) = (Arc::clone(&self.listened), Arc::clone(&self.taken), false);
        Ok(Box::new(move || {
            let _ = &held;
            std::thread::sleep(Duration::from_millis(5));
            listened.fetch_add(1, Ordering::SeqCst);
            let now = taken.load(Ordering::SeqCst);
            if open && std::mem::replace(&mut silenced, now) != now {
                return Heard::Silenced(now);
            }
            // Never quite as loud as before, as a voice is.
            loud = 1 - loud;
            if std::mem::replace(&mut open, true) { Heard::Samples(vec![900 - loud; 40]) } else { Heard::Open(8_000) }
        }))
    }
}

impl Capture for MadeUp {
    fn cameras(&self, _: &dyn Fn() -> bool) -> Result<Vec<String>, String> {
        Ok(if self.none { Vec::new() } else { vec!["Made-up eye".into(), "Second eye".into()] })
    }

    fn camera(&self, name: Option<&str>, woken: Woken, wanted: &dyn Fn() -> bool) -> Result<Camera, String> {
        while self.asks.load(Ordering::SeqCst) && wanted() {
            std::thread::sleep(Duration::from_millis(1));
        }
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
        if self.none { Vec::new() } else { vec!["Made-up ear".into(), "Second ear".into()] }
    }

    fn microphone(&self, name: Option<&str>, woken: Woken, _: &dyn Fn() -> bool) -> Result<Microphone, String> {
        let ear = self.ears(name)?;
        Microphone::new(ear, woken).map_err(|why| why.to_string())
    }

    fn ear(&self, name: Option<&str>) -> Option<Ear> {
        Some(self.ears(name).unwrap_or_else(|why| Box::new(move || Heard::Gone(why.clone()))))
    }

    fn studio(&self) -> Option<Arc<dyn Studio>> {
        self.studio.lock().expect("free").clone()
    }
}

pub struct Table {
    pub window: Window,
    pub devices: Arc<MadeUp>,
    pub now: Arc<AtomicI64>,
}

pub fn present(window: &Window) -> &Presentations {
    window.hands.app.held::<Presentations>().expect("Present")
}

/// A talk of three slides open in the editor, its camera on or off.
pub fn table(webcam: bool) -> Table {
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
    pub fn takes(&self) -> &Takes {
        self.window.hands.app.held::<Takes>().expect("takes")
    }

    pub fn until(&mut self, what: &str, done: impl Fn(&Table) -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        while !done(self) {
            assert!(Instant::now() < end, "never {what}: {:?}", self.window.said());
            self.window.settled();
            std::thread::sleep(Duration::from_millis(3));
        }
        self.window.settled();
    }

    /// Until the video under way is whole. A slow machine draws it slowly: it is given up on where it stands still, not where it
    /// goes on.
    pub fn rendered(&mut self) {
        let far = |t: &Self| t.takes().rendering.as_ref().map(|own| (own.progress.stage.clone(), own.progress.done));
        let (mut was, mut since) = (far(self), Instant::now());
        while self.takes().rendering.is_some() || self.takes().busy() {
            let now = far(self);
            if now != was {
                (was, since) = (now, Instant::now());
            }
            assert!(since.elapsed() < Duration::from_secs(20), "it stands still at {was:?}: {:?}", self.window.said());
            self.window.settled();
            std::thread::sleep(Duration::from_millis(3));
        }
        self.window.settled();
    }

    /// Time goes by, for the window and for the take alike, a tenth of a second at a time.
    pub fn pass(&mut self, ms: i64) {
        for _ in 0..ms / 100 {
            self.now.fetch_add(100, Ordering::SeqCst);
            self.window.hands.clock += 100;
            // The devices' own threads have a moment as well.
            std::thread::sleep(Duration::from_millis(7));
            self.window.settled();
        }
    }

    /// A take begun by R and counted in, its devices open.
    pub fn record(&mut self) {
        self.window.key("r");
        self.until("ready", |t| {
            let own = t.takes().recording.as_ref().expect("a take");
            matches!(own.phase, Phase::Counting(Some(_))) && !t.takes().opens()
        });
        self.pass(3_000);
        assert_eq!(self.takes().recording.as_ref().expect("a take").phase, Phase::Recording);
    }

    pub fn kept(&mut self) -> Vec<Take> {
        self.until("kept", |t| t.takes().recording.is_none() && !t.takes().busy());
        assert_eq!(self.devices.microphones.load(Ordering::SeqCst), 0, "the microphone is let go of");
        let of = present(&self.window).open().expect("open").id.clone();
        let store = Store::new(self.window.hands.app.folder.clone().expect("a folder"));
        store.of(&of)
    }

    pub fn says(&self, words: &str) -> bool {
        self.window.mentions(words)
    }

    /// A press on what says `words`, the newest of them.
    pub fn press(&mut self, words: &str) {
        let found =
            self.window.hands.page.readings().into_iter().rfind(|r| r.value == words && r.exact[0] < r.exact[2]);
        let [left, top, right, bottom] =
            found.unwrap_or_else(|| panic!("nothing says {words}: {:?}", self.window.said())).exact;
        self.window.click_at((f32::midpoint(left, right), f32::midpoint(top, bottom)), Button::Primary);
        self.window.settled();
    }

    /// A take of `ms` recorded and shown, its slides turned to at the moments of `clicks`.
    pub fn taken(&mut self, ms: i64, clicks: &[i64]) -> Take {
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

    pub fn held(&self) -> (usize, usize) {
        (self.devices.cameras.load(Ordering::SeqCst), self.devices.microphones.load(Ordering::SeqCst))
    }

    pub fn store(&self) -> Store {
        Store::new(self.window.hands.app.folder.clone().expect("a folder"))
    }

    pub fn place(&self, take: &Take, file: &str) -> std::path::PathBuf {
        let store = Store::new(self.window.hands.app.folder.clone().expect("a folder"));
        store.place(&take.presentation_id, &take.id, file).expect("a place")
    }
}

/// `fixtures/takes/`: `kotlin/`, which Kotlin's app recorded, and `rust/`, which `TakeFixtureTest` renders there.
pub fn fixture(whose: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/takes").join(whose)
}

/// Kotlin's take put beside those of the presentation open, and the dialog on them.
pub fn brought(t: &mut Table) -> Take {
    let of = present(&t.window).open().expect("open").id.clone();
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
