//! The parts a study stands on: its browser, which is one and the newest, its course as it is kept, and what the window is told.

use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use neue_core::ai::course::browse_guard::PageElement;
use neue_core::ai::course::course::{Course, CourseState};
use neue_core::ai::course::page_snapshot::PageImage;
use neue_core::ai::course::transcript::Line;
use neue_core::ai::course::web_surface::{Fault, Judge, Loaded, Received, Video, WebSurface};
use neue_core::kotlinx;
use neue_profile::{DataRoot, Scratch};

use super::{Engine, Trouble, sites};
use crate::study::halt::{Halt, held};
use crate::study::ways::{Model, Phone, Wanted, Ways};

/// What was done with the browsers, and how it stands with them.
#[derive(Default)]
struct Desk {
    did: Mutex<Vec<String>>,
    /// The halt each was opened under.
    halts: Mutex<Vec<Halt>>,
    /// Whether the newest was closed by its person.
    gone: AtomicBool,
    /// Where the page is, each time it is asked, and then where it stays.
    stands: Mutex<Vec<&'static str>>,
    now: AtomicI64,
}

impl Desk {
    fn did(&self, what: impl Into<String>) {
        held(&self.did).push(what.into());
    }

    /// What was done since this was last asked.
    fn done(&self) -> Vec<String> {
        std::mem::take(&mut held(&self.did))
    }
}

/// The desk with `opens` called as a browser opens.
struct Here(Arc<Desk>, Mutex<Option<Box<dyn FnOnce() + Send>>>);

impl Ways for Here {
    fn missing(&self, _: &str) -> Option<String> {
        None
    }
    fn launch(&self, _: &DataRoot, start: &str, _: &str, halt: &Halt) -> Result<Box<dyn WebSurface>, Fault> {
        held(&self.0.halts).push(halt.clone());
        self.0.gone.store(false, Ordering::SeqCst);
        let number = held(&self.0.halts).len();
        self.0.did(format!("{number} opened on {start}"));
        if let Some(meanwhile) = held(&self.1).take() {
            meanwhile();
        }
        Ok(Box::new(Tab(Arc::clone(&self.0), number)))
    }
    fn model(&self, _: Wanted) -> Result<Model, String> {
        Err("no model here".into())
    }
    fn deaf(&self, _: &str) -> Option<String> {
        None
    }
    fn transcribe(&self, _: &[u8], _: &str, _: f64, _: &Halt) -> (Vec<Line>, Option<String>) {
        (Vec::new(), None)
    }
    fn event(&self, words: &str) {
        self.0.did(format!("log: {words}"));
    }
    fn now(&self) -> i64 {
        self.0.now.load(Ordering::SeqCst)
    }
    fn chance(&self) -> f64 {
        0.5
    }
    fn rest(&self, ms: i64, halt: &Halt) -> bool {
        self.0.did(format!("waits {ms}"));
        !halt.stopped()
    }
}

/// One browser, by its number.
struct Tab(Arc<Desk>, usize);

impl WebSurface for Tab {
    fn open(&mut self, _: &str, _: Option<&str>) -> Result<Loaded, Fault> {
        Ok(Loaded::default())
    }
    fn here(&mut self) -> Result<Loaded, Fault> {
        self.0.did(format!("{} asked", self.1));
        let mut stands = held(&self.0.stands);
        let url = if stands.len() > 1 { stands.remove(0) } else { stands.first().copied().unwrap_or_default() };
        Ok(Loaded { url: url.into(), title: String::new() })
    }
    fn asks_login(&mut self) -> Result<bool, Fault> {
        Ok(false)
    }
    fn open_receiving(&mut self, _: &str, _: &dyn Fn(&str) -> bool, _: Duration) -> Result<Received, Fault> {
        Ok(Received::default())
    }
    fn html(&mut self) -> Result<String, Fault> {
        Ok(String::new())
    }
    fn links(&mut self) -> Result<Vec<(String, String)>, Fault> {
        Ok(Vec::new())
    }
    fn elements(&mut self) -> Result<Vec<PageElement>, Fault> {
        Ok(Vec::new())
    }
    fn element_at(&mut self, _: i32, _: i32) -> Result<Option<PageElement>, Fault> {
        Ok(None)
    }
    fn press(&mut self, _: i32, _: Judge<'_>) -> Result<Option<String>, Fault> {
        Ok(None)
    }
    fn scroll(&mut self, _: bool) -> Result<(), Fault> {
        Ok(())
    }
    fn screenshot(&mut self) -> Result<Vec<u8>, Fault> {
        Ok(Vec::new())
    }
    fn has_video(&mut self) -> Result<bool, Fault> {
        Ok(false)
    }
    fn pictures(&mut self) -> Vec<PageImage> {
        Vec::new()
    }
    fn marked_html(&mut self) -> Result<String, Fault> {
        Ok(String::new())
    }
    fn resource(&mut self, _: &str) -> Result<Option<Vec<u8>>, Fault> {
        Ok(None)
    }
    fn video(&mut self) -> Result<Option<Video>, Fault> {
        Ok(None)
    }
    fn captions(&mut self) -> Result<Vec<(f64, String)>, Fault> {
        Ok(Vec::new())
    }
    fn listen(&mut self, _: f64) -> Result<String, Fault> {
        Ok("ok".into())
    }
    fn take_sound(&mut self) -> Result<Vec<Vec<u8>>, Fault> {
        Ok(Vec::new())
    }
    fn stop_listening(&mut self) -> Result<(), Fault> {
        Ok(())
    }
    fn video_frame(&mut self, _: f64) -> Result<Option<Vec<u8>>, Fault> {
        Ok(None)
    }
    fn alive(&mut self) -> bool {
        !self.0.gone.load(Ordering::SeqCst)
    }
    fn close(&mut self) {
        self.0.did(format!("{} closed", self.1));
    }
}

/// An engine over a folder of its own, its desk, and the folder.
fn engine() -> (Arc<Engine>, Arc<Desk>, Scratch) {
    let folder = DataRoot::scratch().expect("a folder");
    let desk = Arc::new(Desk::default());
    let ways = Arc::new(Here(Arc::clone(&desk), Mutex::default()));
    let engine = Engine::new(ways, folder.root().clone(), crate::shell::Waker::default(), Arc::default());
    (Arc::new(engine), desk, folder)
}

fn course(id: &str) -> Course {
    kotlinx::constant(&format!(r#"{{"id":"{id}","start":"https://course.example/{id}"}}"#))
}

const PAGE: &str = "https://course.example/a";

#[test]
fn one_browser_serves_until_its_person_closes_it_or_its_job_stops() {
    let (engine, desk, _folder) = engine();
    engine.open_browser(PAGE).expect("open");
    engine.open_browser("https://course.example/b").expect("open still");
    engine.on(WebSurface::here).expect("asked");
    assert_eq!(engine.with_open(WebSurface::alive), Some(true));
    assert_eq!(desk.done(), [format!("1 opened on {PAGE}"), "1 asked".into()], "one is opened, and used again");

    // Closed by the person: nothing is asked of it, and whoever needs one opens another on no page.
    desk.gone.store(true, Ordering::SeqCst);
    assert_eq!(engine.with_open(|_| ()), None);
    engine.on(WebSurface::here).expect("asked");
    assert_eq!(desk.done(), ["1 closed", "2 opened on about:blank", "2 asked"]);

    // Its job stopped: that one answers nothing more, though its window stands.
    let job = Halt::default();
    engine.runs_under(job.clone());
    assert!(!held(&desk.halts)[1].stopped());
    job.stop();
    assert!(held(&desk.halts)[1].stopped(), "its waits end with the job");
    engine.runs_under(Halt::default());
    engine.open_browser(PAGE).expect("open");
    assert_eq!(desk.done(), ["2 closed".to_string(), format!("3 opened on {PAGE}")]);
    assert!(!held(&desk.halts)[2].stopped());

    engine.close_browser();
    assert_eq!(desk.done(), ["3 closed"]);
    engine.close_browser();
    assert!(desk.done().is_empty(), "there is none to close");
    assert_eq!(engine.with_open(|_| ()), None);
}

#[test]
fn one_opened_for_a_job_that_is_stopped_already_waits_for_nothing() {
    let (engine, desk, _folder) = engine();
    let job = Halt::default();
    job.stop();
    engine.runs_under(job);
    engine.open_browser(PAGE).expect("open");
    assert!(held(&desk.halts)[0].stopped());
}

/// Closed while it was opening: the one that came is closed too, and nobody is given it.
#[test]
fn a_close_while_it_was_opening_wins() {
    let folder = DataRoot::scratch().expect("a folder");
    let desk = Arc::new(Desk::default());
    let ways = Arc::new(Here(Arc::clone(&desk), Mutex::default()));
    let root = folder.root().clone();
    let given: Arc<dyn Ways> = Arc::clone(&ways) as _;
    let engine = Arc::new(Engine::new(given, root, crate::shell::Waker::default(), Arc::default()));
    let closes = Arc::downgrade(&engine);
    *held(&ways.1) = Some(Box::new(move || closes.upgrade().expect("it").to_be_closed()));
    let said = format!("{:?}", engine.open_browser(PAGE));
    assert!(said.contains("closed as it opened"), "{said}");
    assert_eq!(desk.done(), [format!("1 opened on {PAGE}"), "1 closed".into()]);
    assert_eq!(engine.with_open(|_| ()), None);
}

#[test]
fn no_wait_at_all_still_hears_that_it_is_to_stop() {
    let (engine, ..) = engine();
    assert!(engine.rest(0).is_ok() && engine.rest(-1).is_ok() && engine.rest(1).is_ok());
    engine.halt().stop();
    for ms in [0, -1, 60_000] {
        assert!(matches!(engine.rest(ms), Err(Trouble::Halted)), "{ms}");
    }
}

#[test]
fn a_course_is_kept_with_its_moment_and_shown_where_it_is_the_one_on_show() {
    let (engine, desk, folder) = engine();
    engine.show(|s| s.current = Some(course("a")));
    for (id, at) in [("a", 10), ("b", 30), ("c", 20)] {
        desk.now.store(at, Ordering::SeqCst);
        engine.save(&course(id)).expect("kept");
    }
    let on = engine.shown().current.expect("one on show");
    assert_eq!((on.id.as_str(), on.updated_at), ("a", 10), "another's save is not put on show");
    let order: Vec<_> = engine.courses().into_iter().map(|c| (c.id, c.updated_at)).collect();
    assert_eq!(order, [("b".into(), 30), ("c".into(), 20), ("a".into(), 10)], "the newest first");

    // A folder with no course is none that cannot be read, and a course there that does not read is said and never written over.
    assert_eq!(engine.unread(), 0);
    folder.root().create_dir("ai/courses/none").expect("a folder");
    assert_eq!(engine.unread(), 0);
    folder.root().create_dir("ai/courses/d/course.json").expect("what does not read as a file");
    assert_eq!((engine.unread(), engine.courses().len()), (1, 3));
    let said = format!("{:?}", engine.save(&course("d")));
    assert!(said.contains("could not be read"), "{said}");
}

#[test]
fn one_that_waits_for_its_person_says_why_and_lets_its_browser_go() {
    let (engine, desk, _folder) = engine();
    engine.open_browser(PAGE).expect("open");
    desk.done();
    let told = engine.told();
    let why = format!("Log in at https://course.example/a/secret first. {}", "x".repeat(400));
    engine.block(&course("a"), &why);
    let log = format!(
        "log: study waits for the person: Log in at https://course.example/\u{2026} first. {}",
        "x".repeat(400)
    );
    assert_eq!(desk.done(), [log, "1 closed".into()]);
    let kept = engine.load("a").expect("kept");
    assert_eq!((kept.state, kept.note), (CourseState::Blocked, why.chars().take(300).collect()));
    let shown = engine.shown();
    assert_eq!((shown.line.as_str(), shown.problem.as_deref()), (why.as_str(), Some(why.as_str())));
    assert!(engine.told() > told);
}

/// B1306, B1329: a page no sooner than a person would, the account's pages counted whichever course reads them, and no more today
/// once the day's are spent.
#[test]
fn a_page_is_loaded_at_a_persons_pace_and_counted_for_the_day() {
    const DAY: i64 = 86_400_000;
    let (engine, desk, folder) = engine();
    let counts =
        || String::from_utf8(folder.root().read("ai/courses/pace.txt").expect("the day's count")).expect("words");
    let loads = |engine: &Engine| engine.load("a").map(|c| (c.loads_day, c.loads));
    desk.now.store(20_000 * DAY + 500, Ordering::SeqCst);
    engine.save(&course("a")).expect("kept");
    engine.show(|s| s.current = Some(course("a")));

    engine.paced(|| Ok(())).expect("loaded");
    assert!(desk.done().is_empty(), "the first waits for nothing");
    assert_eq!((counts().as_str(), loads(&engine)), ("20000 1", Some((20_000, 1))));
    desk.now.fetch_add(1_000, Ordering::SeqCst);
    engine.paced(|| Ok(())).expect("loaded");
    assert_eq!(desk.done(), ["waits 20000"], "twelve seconds and half of eighteen, less the one gone by");
    assert_eq!((counts().as_str(), loads(&engine)), ("20000 2", Some((20_000, 2))));
    // One that did not load is not counted.
    desk.now.fetch_add(DAY / 2, Ordering::SeqCst);
    assert!(engine.paced(|| Err::<(), _>("no".into())).is_err());
    assert_eq!((counts().as_str(), loads(&engine)), ("20000 2", Some((20_000, 2))));

    // Another course spent the day: this one waits until the next, and so it does where its own count says so.
    let mut own = engine.load("a").expect("kept");
    for (pace, its) in [(" 20000 150\n", 2), ("20000 2", 150)] {
        folder.root().write("ai/courses/pace.txt", pace.as_bytes()).expect("written");
        own.loads = its;
        engine.save(&own).expect("kept");
        desk.done();
        engine.paced(|| Ok(())).expect("loaded");
        assert_eq!(desk.done()[0], format!("waits {}", DAY / 2 - 1_500), "{pace}");
        assert!(engine.shown().line.starts_with("Resting: it has read as many pages today"));
    }
    desk.now.fetch_add(DAY, Ordering::SeqCst);
    desk.done();
    engine.paced(|| Ok(())).expect("loaded");
    assert!(desk.done().is_empty());
    assert_eq!((counts().as_str(), loads(&engine)), ("20001 1", Some((20_001, 1))));

    // Stopped as it waits, it loads nothing.
    desk.now.fetch_add(1_000, Ordering::SeqCst);
    engine.halt().stop();
    let loaded = AtomicBool::new(false);
    let went = engine.paced(|| {
        loaded.store(true, Ordering::SeqCst);
        Ok(())
    });
    assert!(matches!(went, Err(Trouble::Halted)) && !loaded.load(Ordering::SeqCst));
}

#[test]
fn what_was_read_of_a_page_that_left_meanwhile_is_let_go_of() {
    let (engine, desk, _folder) = engine();
    let of = course("a");
    let reads = |stands: &[&'static str]| {
        *held(&desk.stands) = stands.to_vec();
        engine.reading(&of, |_, here| Ok(here.url.clone()))
    };
    let (here, read) = reads(&[PAGE]).expect("read");
    assert_eq!((here.url.as_str(), read.as_str()), (PAGE, PAGE));
    let moved = format!("{:?}", reads(&[PAGE, "https://course.example/b"]));
    assert!(moved.contains("The page changed while it was read"), "{moved}");
    let away = format!("{:?}", reads(&[PAGE, "https://elsewhere.example/a"]));
    assert!(away.starts_with("Err") && !away.contains("changed while"), "{away}");
}

/// The window is woken for what it shows: the line, and what is read beside it.
#[test]
fn whatever_it_shows_wakes_the_window_once_for_each_change() {
    let (engine, ..) = engine();
    let before = engine.told();
    engine.line("Reading.");
    assert!(engine.waker.take() && engine.told() == before + 1);
    assert!(!engine.waker.take());
    engine.reads("Ponds", "Herons stand still.", "a/3");
    assert!(engine.waker.take() && engine.told() == before + 2);
    let shown = format!("{:?}", engine.monitor());
    assert!(["Ponds", "Herons stand still.", "a/3"].iter().all(|words| shown.contains(words)), "{shown}");
}

/// Asked to open, then closed before it began: nothing is launched. Asked after, it is tried.
#[test]
fn a_close_before_it_began_to_open_wins() {
    let folder = DataRoot::scratch().expect("a folder");
    let ways = Arc::new(Phone { says: |_| {}, models: Box::new(|_| Err("no model here".into())) });
    let engine = Engine::new(ways, folder.root().clone(), crate::shell::Waker::default(), Arc::default());
    let asked = engine.closes();
    engine.close_browser();
    let said = |tried| format!("{:?}", engine.open_asked("https://guides.example/a", tried));
    assert!(said(asked).contains("closed as it opened"), "{}", said(asked));
    assert!(said(engine.closes()).contains("needs the desktop app"), "it came as far as its launch");
}

#[test]
fn an_address_is_said_by_its_site_alone() {
    for (text, says) in [
        ("https://course.example/@ash/pond did not open", "https://course.example/\u{2026} did not open"),
        ("(http://a.example/b) https://c.example/", "(http://a.example/\u{2026}) https://c.example/"),
        ("https://a.example is the site alone", "https://a.example is the site alone"),
        ("no http here, https:// nor http:///x", "no http here, https:// nor http:///x"),
    ] {
        assert_eq!(sites(text), says);
    }
}
