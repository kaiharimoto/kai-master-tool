//! Sync as the app runs it (`sync/centre.rs`): when it goes, that nothing else waits for it, and what is said of it, over a
//! folder, a made-up `WebDAV` server and a made-up Google Drive that does wrong what it is told to.

use neue_pages_common as common;

use std::cell::Cell;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::quick::quick;
use common::window::Window;
use neue_core::ai::brain::brain_checks;
use neue_core::ai::playbook::playbook;
use neue_core::duel::mapper::board_query::BoardPreset;
use neue_core::duel::mapper::mapper_files::MapperPresets;
use neue_core::model::card::CardId;
use neue_core::present::present_model::Presentation;
use neue_core::settings::settings_catalog::SettingsTopic;
use neue_core::siding::deck_siding;
use neue_core::sync::http::{Answer, Http, Request, Unreached};
use neue_core::sync::sync::{SyncError, SyncStore};
use neue_core::sync::web_dav_store::ROOT;
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::effects::Effects;
use neue_pages::library;
use neue_pages::mapper::Mappers;
use neue_pages::mapper::puzzles::Puzzles;
use neue_pages::menus::Ask;
use neue_pages::pages::duel::duels::Duels;
use neue_pages::prep::Prep;
use neue_pages::present::holder::Presentations;
use neue_pages::remote;
use neue_pages::shell::{App, PageId};
use neue_pages::shootout::Shootouts;
use neue_pages::sync::{self, Drive, Ways};
use neue_pages::world::Worlds;
use neue_parity::hurt::{self, Dice};
use neue_profile::DataRoot;
use neue_store::decks::StoredDeck;
use neue_store::folder_place::FolderPlace;
use neue_store::guide_art;
use neue_store::secrets::Secrets;

/// 22:55 and a second: a sync's own clock goes on as it runs, and the minute it says is a slow computer's too.
const FIRST: i64 = 1_797_893_701_000;
const WORD: &str = "a made-up password";

thread_local! {
    static NOW: Cell<i64> = const { Cell::new(FIRST) };
}

/// This test's clock; a thread of the app's reads the time it began at.
fn now() -> i64 {
    NOW.get()
}

fn later(by: i64) {
    NOW.set(NOW.get() + by);
}

/// What the made-up services hold, and what they do wrong.
#[derive(Default)]
#[expect(clippy::struct_excessive_bools, reason = "each is a fault of its own that a test turns on")]
struct Kept {
    files: BTreeMap<String, Vec<u8>>,
    asked: Vec<String>,
    down: bool,
    refuses: bool,
    /// What it says to everything asked of it: a page of the network's, or that it is busy.
    says: Option<Answer>,
    /// Drive's: how often a new token was asked for, and whether the old ones are let go of.
    tokens: u32,
    signed_out: bool,
    /// Drive's: a token it takes no more, whatever the hour.
    taken: Option<String>,
    /// It does not say whose account it is.
    nameless: bool,
    /// What happens while a token is asked for.
    meanwhile: Option<Box<dyn FnOnce() + Send>>,
}

#[derive(Clone, Default)]
struct Made(Arc<Mutex<Kept>>);

/// A `WebDAV` server's answers.
struct Dav(Made);

impl Http for Dav {
    fn send(&self, request: &Request) -> Result<Answer, Unreached> {
        let mut kept = self.0.0.lock().expect("kept");
        let path = request.url.strip_prefix("https://dav.example").ok_or(Unreached)?.to_string();
        kept.asked.push(format!("{} {path}", request.method));
        if kept.down {
            return Err(Unreached);
        }
        let say = |status, body: &[u8]| Ok(Answer { status, body: body.to_vec(), retry_after: None, on: None });
        if let Some(says) = &kept.says {
            return Ok(says.clone());
        }
        if kept.refuses || !request.headers.iter().any(|(name, _)| *name == "Authorization") {
            return say(401, b"");
        }
        match request.method {
            "MKCOL" => say(201, b""),
            "PUT" => {
                kept.files.insert(path, request.body.clone());
                say(201, b"")
            }
            "PROPFIND" => {
                let inside = kept.files.keys().filter(|name| name.starts_with(&path));
                let list: Vec<String> = inside.map(|name| format!("<d:href>{name}</d:href>")).collect();
                let list = format!("<d:multistatus>{}</d:multistatus>", list.concat());
                say(207, list.as_bytes())
            }
            _ => kept.files.get(&path).map_or_else(|| say(404, b""), |file| say(200, file)),
        }
    }
}

/// Google's, tokens and files.
struct Google(Made);

impl Http for Google {
    fn send(&self, request: &Request) -> Result<Answer, Unreached> {
        let mut kept = self.0.0.lock().expect("kept");
        kept.asked.push(format!("{} {}", request.method, request.url));
        if kept.down {
            return Err(Unreached);
        }
        let say = |status, body: String| Ok(Answer { status, body: body.into_bytes(), retry_after: None, on: None });
        if request.url == "https://oauth2.googleapis.com/token" {
            if kept.signed_out {
                return say(400, r#"{"error":"invalid_grant"}"#.into());
            }
            if let Some(meanwhile) = kept.meanwhile.take() {
                meanwhile();
            }
            kept.tokens += 1;
            let n = kept.tokens;
            return say(200, format!(r#"{{"access_token":"access-{n}","refresh_token":"refresh","expires_in":3600}}"#));
        }
        let url = request.url.strip_prefix("https://www.googleapis.com").ok_or(Unreached)?;
        let bearer = request.headers.iter().find(|(name, _)| *name == "Authorization").map(|(_, value)| value.as_str());
        if kept.taken.as_ref().is_some_and(|taken| bearer == Some(&*format!("Bearer {taken}"))) {
            return say(401, "{}".into());
        }
        if let Some(says) = &kept.says {
            return Ok(says.clone());
        }
        if url.contains("/about?") {
            let whose = if kept.nameless { "{}" } else { r#"{"user":{"emailAddress":"rowan@example.com"}}"# };
            return say(200, whose.into());
        }
        let sum = |bytes: &[u8]| neue_core::sync::sha256::hex(bytes)[..32].to_string();
        match request.method {
            "GET" if url.contains("alt=media") => {
                let id = url.rsplit('/').next().and_then(|rest| rest.split('?').next()).unwrap_or_default();
                let file = kept.files.iter().find(|(name, _)| sum(name.as_bytes()) == id);
                file.map_or_else(
                    || say(404, String::new()),
                    |(_, bytes)| Ok(Answer { status: 200, body: bytes.clone(), retry_after: None, on: None }),
                )
            }
            "GET" => {
                let devices = url.contains("devices");
                let of = |(name, bytes): (&String, &Vec<u8>)| {
                    let (id, sum) = (sum(name.as_bytes()), sum(bytes));
                    format!(r#"{{"id":"{id}","name":"{name}","md5Checksum":"{sum}","modifiedTime":"1"}}"#)
                };
                let files = kept.files.iter().filter(|(name, _)| !devices || name.starts_with("devices/"));
                say(200, format!(r#"{{"files":[{}]}}"#, files.map(of).collect::<Vec<_>>().join(",")))
            }
            "PATCH" => {
                let id = url.rsplit('/').next().and_then(|rest| rest.split('?').next()).unwrap_or_default().to_string();
                let name = kept.files.keys().find(|name| sum(name.as_bytes()) == id).cloned().expect("there");
                kept.files.insert(name, request.body.clone());
                say(200, "{}".into())
            }
            _ => {
                let text = request.body.windows(4).position(|w| w == b"\r\n\r\n").expect("a part") + 4;
                let rest = &request.body[text..];
                let meta_end = rest.windows(2).position(|w| w == b"\r\n").expect("its end");
                let meta: serde_json::Value = serde_json::from_slice(&rest[..meta_end]).expect("its name");
                let body = rest.windows(4).position(|w| w == b"\r\n\r\n").expect("a part") + 4;
                let end = rest.windows(6).rposition(|w| w == b"\r\n--ne").expect("its end");
                let name = meta["name"].as_str().expect("a name").to_string();
                let id = sum(name.as_bytes());
                kept.files.insert(name, rest[body..end].to_vec());
                say(200, format!(r#"{{"id":"{id}"}}"#))
            }
        }
    }
}

/// A test's ways: a folder, the two made-up services, and a browser that comes back with what it is told.
struct Test {
    made: Made,
    drive: bool,
    back: Arc<Mutex<Option<String>>>,
    /// A folder's place says nothing until this is let go of.
    held: Arc<AtomicBool>,
    /// It takes nothing until this is let go of: a sync that has taken in what came, and not ended.
    ending: Arc<AtomicBool>,
    /// A phone's: what it was kept awake with, and the page its browser was shown.
    said: Arc<Mutex<Vec<String>>>,
}

struct Slow(FolderPlace, Arc<AtomicBool>, Arc<AtomicBool>);

impl SyncStore for Slow {
    fn label(&self) -> String {
        self.0.label()
    }
    fn list(&self, folder: &str) -> Result<Vec<String>, SyncError> {
        while self.1.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(2));
        }
        self.0.list(folder)
    }
    fn read(&self, name: &str) -> Result<Option<Vec<u8>>, SyncError> {
        self.0.read(name)
    }
    fn write(&self, name: &str, bytes: &[u8]) -> Result<(), SyncError> {
        while self.2.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(2));
        }
        self.0.write(name, bytes)
    }
    fn delete(&self, name: &str) -> Result<(), SyncError> {
        self.0.delete(name)
    }
    fn beside(&self) -> Option<&'static str> {
        self.0.beside()
    }
}

impl Ways for Test {
    fn folder(&self, folder: &str, device: &str) -> Result<Box<dyn SyncStore>, SyncError> {
        if folder == "falls" {
            return Ok(Box::new(Falls));
        }
        Ok(Box::new(Slow(
            FolderPlace::new(Path::new(folder)).of(device),
            Arc::clone(&self.held),
            Arc::clone(&self.ending),
        )))
    }
    fn folder_label(&self, folder: &str) -> String {
        format!("~{folder}")
    }
    fn web_dav(&self, address: &str) -> Result<Box<dyn Http>, String> {
        if address.starts_with("https://") { Ok(Box::new(Dav(self.made.clone()))) } else { Err("Not one.".into()) }
    }
    fn drive(&self) -> Option<Drive> {
        let http = || Box::new(Google(self.made.clone()));
        self.drive.then(|| Drive { http: http(), id: "an id".into(), secret: String::new() })
    }
    fn way_back(&self) -> Option<&'static str> {
        Some("made-up://back")
    }
    fn wait_awake(&self, waiting: Option<(&str, &str)>) {
        self.said
            .lock()
            .expect("a list")
            .push(waiting.map_or("let go".into(), |(title, line)| format!("{title}. {line}")));
    }
    fn come_back(&self, page: &str, _state: &str, stopped: &dyn Fn() -> bool) -> Result<String, SyncError> {
        self.said.lock().expect("a list").push(page.to_string());
        let until = Instant::now() + Duration::from_secs(20);
        while Instant::now() < until && !stopped() {
            if let Some(query) = self.back.lock().expect("its answer").take() {
                return Ok(query);
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        Err(SyncError::said("Nobody came back."))
    }
    fn random(&self, length: usize) -> Result<String, SyncError> {
        Ok("r".repeat(length))
    }
    fn log(&self, line: &str) {
        self.said.lock().expect("a list").push(format!("log: {line}"));
    }
}

struct Device {
    window: Window,
    made: Made,
    back: Arc<Mutex<Option<String>>>,
    held: Arc<AtomicBool>,
    ending: Arc<AtomicBool>,
    said: Arc<Mutex<Vec<String>>>,
}

impl Device {
    fn new(name: &str, made: &Made) -> Self {
        Device::over(Window::bare(Form::Desk, (1280, 800), 1.0), name, made)
    }

    fn over(mut window: Window, name: &str, made: &Made) -> Self {
        window.hands.app.device = name.into();
        window.hands.app.zone = |_| 0;
        window.hands.app.version = "0.4.0".into();
        let (back, held, ending, said) = (Arc::default(), Arc::default(), Arc::default(), Arc::default());
        let mut device = Device { window, made: made.clone(), back, held, ending, said };
        sync::timed(device.app(), now);
        device.reached(false);
        device
    }

    fn app(&mut self) -> &mut App {
        &mut self.window.hands.app
    }

    fn reached(&mut self, drive: bool) {
        let (back, held, ending, said) =
            (Arc::clone(&self.back), Arc::clone(&self.held), Arc::clone(&self.ending), Arc::clone(&self.said));
        let ways = Test { made: self.made.clone(), drive, back, held, ending, said };
        let secrets = Secrets::new(self.app().folder.clone().expect("a folder"), None);
        sync::reached_by(self.app(), Arc::new(ways), secrets);
    }

    /// The window looks until nothing is under way.
    fn rest(&mut self) {
        let until = Instant::now() + Duration::from_mins(1);
        while Instant::now() < until {
            sync::follow(self.app());
            if !sync::running(self.app()) && !sync::connecting(self.app()).0 && !sync::signing_in(self.app()) {
                return;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        panic!("it never ends");
    }

    /// Whether the window's look begins a sync, held where it opens its place so that it is seen under way.
    fn begins(&mut self) -> bool {
        self.held.store(true, Ordering::SeqCst);
        sync::follow(self.app());
        let begun = sync::running(self.app());
        self.held.store(false, Ordering::SeqCst);
        begun
    }

    fn folder(&mut self, folder: &Path) {
        self.app().waker.take();
        sync::folder_chosen(self.app(), folder.to_str().expect("its name"));
        self.rest();
        // It is woken just after it is told, which a window that looks all the time may hear first.
        let until = Instant::now() + Duration::from_mins(1);
        while !self.app().waker.take() {
            assert!(Instant::now() < until, "what a thread says wakes the window");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn status(&mut self) -> String {
        sync::status(self.app())
    }

    fn names(&mut self) -> Vec<String> {
        let all = neue_store::decks::all(self.app().library.as_ref().expect("a library")).expect("read");
        let mut names: Vec<String> = all.into_iter().map(|d| d.entry.name).collect();
        names.sort();
        names
    }

    fn asked(&self) -> usize {
        self.made.0.lock().expect("kept").asked.len()
    }
}

/// A file a sync goes by that never reads again stops it for good, so the log names it, once and not at every look (B1417).
#[test]
fn what_stops_a_sync_is_named_in_the_log_once() {
    let folder = tempfile::tempdir().expect("a folder");
    let mut desk = Device::new("Desk", &Made::default());
    desk.folder(folder.path());
    let root = desk.app().folder.clone().expect("a folder");
    let said = |desk: &Device| std::mem::take(&mut *desk.said.lock().expect("a list"));
    said(&desk);
    let again = |desk: &mut Device| {
        sync::sync_now(desk.app());
        desk.rest();
    };
    for round in 0..2 {
        root.refuse("sync/state.json", u32::MAX);
        for _ in 0..3 {
            again(&mut desk);
            assert!(desk.status().contains("could not be read on this device"), "{}", desk.status());
        }
        assert_eq!(said(&desk), ["log: sync waits: sync/state.json is there and cannot be read"], "round {round}");
        root.refuse("sync/state.json", 0);
        again(&mut desk);
        assert!(!desk.status().contains("could not be read"), "{}", desk.status());
    }
}

/// `NeueEffects`' `active`: a phone nobody looks at asks nothing of the place, and asks at once when somebody is back; what was
/// saved a moment before it was put away still goes. A desk hears of the phone whatever window is before it.
#[test]
fn a_phone_nobody_looks_at_asks_nothing_and_a_desk_goes_on() {
    let folder = tempfile::tempdir().expect("a folder");
    let (mut desk, mut phone) = (Device::new("Desk", &Made::default()), Device::new("Phone", &Made::default()));
    phone.app().android = true;
    for device in [&mut desk, &mut phone] {
        device.folder(folder.path());
        later(2_000);
        sync::follow(device.app());
        device.rest();
        sync::looked_at(device.app(), false);
    }
    assert!(sync::wait(phone.app()).is_none(), "nothing to wake for");
    assert!(sync::wait(desk.app()).is_some());
    phone.window.keep("d1", "Lantern Parade", &[1], None);
    sync::follow(phone.app());
    later(2_000);
    sync::follow(phone.app());
    phone.rest();
    later(200_000);
    sync::follow(desk.app());
    desk.rest();
    assert_eq!(desk.names(), ["Lantern Parade"], "saved, sent, and heard of");
    desk.window.keep("d2", "Second", &[2], None);
    sync::follow(desk.app());
    later(2_000);
    sync::follow(desk.app());
    desk.rest();
    later(900_000);
    sync::follow(phone.app());
    assert!(!sync::running(phone.app()), "a quarter of an hour in a pocket");
    sync::looked_at(phone.app(), true);
    phone.rest();
    assert_eq!(phone.names(), ["Lantern Parade", "Second"], "looked at again");
    // What came in owes a send of its own. That gone, only the next look is left to wake for.
    later(2_000);
    sync::follow(phone.app());
    phone.rest();
    let next = sync::wait(phone.app()).expect("it looks again by itself");
    assert!(next > Duration::from_secs(100) && next <= Duration::from_mins(3), "{next:?}");
    desk.window.keep("d3", "Third", &[2], None);
    sync::follow(desk.app());
    later(2_000);
    sync::follow(desk.app());
    desk.rest();
    later(180_000);
    sync::follow(phone.app());
    phone.rest();
    assert_eq!(phone.names(), ["Lantern Parade", "Second", "Third"], "with nobody asking");
}

#[test]
fn it_goes_when_a_place_is_chosen_a_little_after_a_save_and_every_few_minutes() {
    let folder = tempfile::tempdir().expect("a folder");
    let (mut desk, mut phone) = (Device::new("Desk", &Made::default()), Device::new("Phone", &Made::default()));
    assert_eq!((desk.status(), sync::on(desk.app()), sync::wait(desk.app())), ("Off.".into(), false, None));
    desk.window.keep("d1", "Lantern Parade", &[0, 0, 1], None);
    desk.folder(folder.path());
    assert!(desk.status().starts_with("Synced at 22:55: "), "{}", desk.status());
    assert!(desk.status().ends_with(" sent. No other device has synced here yet."), "{}", desk.status());
    // The deck kept before the place was chosen is a save as well, and has its own turn.
    later(2_000);
    sync::follow(desk.app());
    desk.rest();
    phone.folder(folder.path());
    assert_eq!(phone.names(), ["Lantern Parade"]);
    assert!(
        phone.status().contains("1 received") && phone.status().ends_with(" With Desk (0.4.0)."),
        "{}",
        phone.status()
    );

    assert!(!sync::follow(desk.app()) && !sync::follow(phone.app()), "at rest nothing is drawn again");
    // A save goes a second and a half after the last.
    phone.window.keep("d2", "Second", &[2], None);
    sync::follow(phone.app());
    later(1_000);
    phone.window.keep("d3", "Third", &[2], None);
    sync::follow(phone.app());
    later(1_000);
    sync::follow(phone.app());
    assert!(!sync::running(phone.app()), "it settles first");
    assert!(sync::wait(phone.app()).expect("due") <= Duration::from_millis(500));
    later(600);
    phone.held.store(true, Ordering::SeqCst);
    sync::follow(phone.app());
    assert!(sync::running(phone.app()));
    assert_eq!(phone.status(), "Syncing\u{2026}");
    phone.held.store(false, Ordering::SeqCst);
    phone.rest();
    // The desk hears of it when it next looks, and not before.
    later(100_000);
    sync::follow(desk.app());
    assert!(!sync::running(desk.app()));
    later(100_000);
    sync::follow(desk.app());
    desk.rest();
    assert_eq!(desk.names(), ["Lantern Parade", "Second", "Third"]);
}

/// A save goes a moment after it, though the clock is set back in that moment.
#[test]
fn a_save_does_not_wait_for_a_clock_set_back() {
    let folder = tempfile::tempdir().expect("a folder");
    let mut desk = Device::new("Desk", &Made::default());
    desk.folder(folder.path());
    later(5_000);
    sync::follow(desk.app());
    desk.rest();
    desk.window.keep("d1", "Lantern Parade", &[0], None);
    sync::follow(desk.app());
    // Less than what makes a look at the place due by itself.
    later(-4_000);
    assert!(desk.begins());
    desk.rest();
}

/// "Sync that device again": asked by the person, it finds what the place lost, though it looked a moment ago.
#[test]
fn a_sync_the_person_asks_for_sends_again_what_the_place_lost() {
    let folder = tempfile::tempdir().expect("a folder");
    let mut desk = Device::new("Desk", &Made::default());
    desk.window.keep("d1", "Lantern Parade", &[0], None);
    desk.folder(folder.path());
    later(5_000);
    sync::follow(desk.app());
    desk.rest();
    let blobs = folder.path().join("NeueMasterTool/blobs");
    let all = || {
        let mut names: Vec<_> = std::fs::read_dir(&blobs).expect("there").flatten().map(|f| f.file_name()).collect();
        names.sort();
        names
    };
    let was = all();
    assert!(!was.is_empty());
    for name in &was {
        std::fs::remove_file(blobs.join(name)).expect("lost");
    }
    sync::sync_now(desk.app());
    desk.rest();
    assert_eq!(all(), was);
}

/// A deck deleted on another device ends the lesson that goes on about it here, as the person's own deletion does (B1303): it would
/// be paid for to its end.
#[test]
fn a_lesson_ends_as_its_deck_is_deleted_on_another_device() {
    let folder = tempfile::tempdir().expect("a folder");
    let mut phone = Device::new("Phone", &Made::default());
    for (id, name) in [("d", "Lamps"), ("e", "Boats")] {
        phone.window.keep(id, name, &[1, 2], None);
    }
    phone.folder(folder.path());
    let (window, _asked) = common::ai::open((Form::Desk, (1920, 2000), 1.0));
    let mut desk = Device::over(window, "Desk", &Made::default());
    desk.folder(folder.path());
    assert!(library::load(desk.app(), "d"));
    desk.window.settled();
    desk.window.click("ai:teach");
    desk.window.settled();
    desk.window.click("ai:tune:way:study");
    desk.window.click("ai:tune:start");
    for (gone, goes_on) in [("e", true), ("d", false)] {
        library::delete(phone.app(), gone).expect("deleted");
        sync::sync_now(phone.app());
        phone.rest();
        assert!(common::ai::ai(&desk.window).running(), "before {gone} goes");
        sync::sync_now(desk.app());
        desk.rest();
        assert!(!desk.names().contains(&if gone == "e" { "Boats".to_string() } else { "Lamps".to_string() }));
        assert_eq!(common::ai::ai(&desk.window).running(), goes_on, "{gone} is gone");
    }
}

#[test]
fn what_is_saved_as_the_app_opens_goes_too() {
    let folder = tempfile::tempdir().expect("a folder");
    let mut desk = Device::new("Desk", &Made::default());
    desk.folder(folder.path());
    later(5_000);
    sync::follow(desk.app());
    desk.rest();
    // Opened again, and a deck saved before the window first looks.
    desk.reached(false);
    desk.window.keep("d1", "Lantern Parade", &[0], None);
    desk.rest();
    later(1_600);
    assert!(desk.begins());
    desk.rest();
}

#[test]
fn a_setting_that_does_not_travel_sends_nothing() {
    let folder = tempfile::tempdir().expect("a folder");
    let mut desk = Device::new("Desk", &Made::default());
    desk.folder(folder.path());
    later(5_000);
    sync::follow(desk.app());
    desk.rest();
    let keep = |app: &mut App, change: fn(&mut neue_core::stored::generated::NeuePreferences)| {
        app.update_settings(change);
        let library = app.library.as_deref().expect("a library");
        neue_store::prefs::save_neue_ui(library, app.settings()).expect("kept");
        sync::follow(app);
        later(2_000);
        sync::follow(app);
        sync::running(app)
    };
    desk.held.store(true, Ordering::SeqCst);
    assert!(!keep(desk.app(), |settings| settings.pool_width += 40.0), "a pane made wider is this device's own");
    assert!(keep(desk.app(), |settings| settings.auto_save_on = !settings.auto_save_on), "a setting that travels goes");
    desk.held.store(false, Ordering::SeqCst);
    desk.rest();
}

#[test]
fn nothing_the_person_does_waits_for_it() {
    quick(Duration::from_secs(5), || {
        let folder = tempfile::tempdir().expect("a folder");
        let mut desk = Device::new("Desk", &Made::default());
        desk.held.store(true, Ordering::SeqCst);
        sync::folder_chosen(desk.app(), folder.path().to_str().expect("its name"));
        let began = Instant::now();
        for _ in 0..100 {
            sync::follow(desk.app());
        }
        let took = began.elapsed();
        assert!(sync::running(desk.app()));
        // Asked for again and again meanwhile, it goes once more.
        for _ in 0..5 {
            sync::sync_now(desk.app());
        }
        desk.window.keep("d1", "Lantern Parade", &[0], None);
        desk.held.store(false, Ordering::SeqCst);
        desk.rest();
        let mut phone = Device::new("Phone", &Made::default());
        phone.folder(folder.path());
        assert_eq!(phone.names(), ["Lantern Parade"]);
        took
    });
}

#[test]
fn closing_the_app_in_the_middle_leaves_the_place_to_the_other_device() {
    let folder = tempfile::tempdir().expect("a folder");
    let mut phone = Device::new("Phone", &Made::default());
    phone.window.keep("d2", "Second", &[2], None);
    phone.folder(folder.path());
    let mut desk = Device::new("Desk", &Made::default());
    desk.window.keep("d1", "Lantern Parade", &[0], None);
    sync::folder_chosen(desk.app(), folder.path().to_str().expect("its name"));
    drop(desk);
    later(200_000);
    sync::sync_now(phone.app());
    phone.rest();
    assert!(phone.status().starts_with("Synced at"), "{}", phone.status());
}

/// The app itself, on the data it took over, joins a server where the person's other devices sync: the wall is the preview's alone.
#[test]
fn the_app_itself_joins_a_server_that_other_devices_sync_with() {
    let made = Made::default();
    let device = |name: &str| {
        let mut device = Device::new(name, &made);
        let place = device.app().folder.as_ref().expect("a folder").file_path("x").expect("its place");
        let taken = DataRoot::open_taken_at(place.parent().expect("a folder")).expect("a made-up one");
        device.app().folder = Some(taken);
        device.reached(false);
        device
    };
    let connect = |device: &mut Device| {
        sync::connect(device.app(), "https://dav.example/files/", "rowan", WORD);
        device.rest();
        assert_eq!(sync::connecting(device.app()), (false, None));
        assert!(device.status().starts_with("Synced at"), "{}", device.status());
    };
    // One the Kotlin app has used, whose list says that it has nothing.
    let theirs = r#"{"device":"d12345678","name":"Tablet","at":5,"items":{}}"#;
    let list = "/files/NeueMasterTool/devices/d12345678.json".to_string();
    made.0.lock().expect("kept").files.insert(list, theirs.as_bytes().to_vec());
    let (mut desk, mut phone) = (device("Desk"), device("Phone"));
    desk.window.keep("d1", "Lantern Parade", &[0], None);
    connect(&mut desk);
    connect(&mut phone);
    assert_eq!(phone.names(), ["Lantern Parade"]);
    let files: Vec<String> = made.0.lock().expect("kept").files.keys().cloned().collect();
    assert!(!files.iter().any(|name| name.contains("preview")), "{files:?}");
}

#[test]
fn a_server_is_tried_before_it_is_kept_and_its_password_is_the_secret_stores() {
    let made = Made::default();
    let mut desk = Device::new("Desk", &made);
    let connect = |desk: &mut Device, url: &str| {
        sync::connect(desk.app(), url, " rowan ", WORD);
        assert!(sync::connecting(desk.app()).0);
        desk.rest();
        sync::connecting(desk.app()).1.map(str::to_string)
    };
    assert_eq!(connect(&mut desk, "nowhere").as_deref(), Some("Not one."));
    made.0.lock().expect("kept").refuses = true;
    let why = connect(&mut desk, "https://dav.example/files/").expect("refused");
    assert!(why.starts_with("The server refused the sign-in.") && !why.contains(WORD), "{why}");
    assert_eq!(desk.app().settings().sync.service, sync::OFF, "nothing is kept of it");
    made.0.lock().expect("kept").refuses = false;
    // A place the Kotlin app has used: looked at, and nothing made there.
    let theirs = "/files/NeueMasterTool/devices/d12345678.json".to_string();
    made.0.lock().expect("kept").files.insert(theirs.clone(), b"{}".to_vec());
    let before = desk.asked();
    assert!(connect(&mut desk, "https://dav.example/files/").expect("refused").starts_with("Neue already syncs here"));
    assert_eq!(made.0.lock().expect("kept").asked[before..], ["PROPFIND /files/NeueMasterTool/devices/"]);
    made.0.lock().expect("kept").files.remove(&theirs);

    desk.window.keep("d1", "Lantern Parade", &[0], None);
    assert_eq!(connect(&mut desk, " https://dav.example/files/ "), None);
    let prefs = desk.app().settings().sync.clone();
    assert_eq!(
        (&*prefs.service, &*prefs.webdav_url, &*prefs.webdav_user),
        ("webdav", "https://dav.example/files/", "rowan")
    );
    assert!(desk.status().starts_with("Synced at"), "{}", desk.status());
    // The password is in the secret store alone: not in the settings, nor in anything sent as a file.
    let root = desk.app().folder.clone().expect("a folder");
    assert_eq!(Secrets::new(root, None).get("sync:webdav").as_deref(), Some(WORD));
    let settings = neue_core::stored::documents::neue_ui_text(desk.app().settings()).expect("words");
    assert!(!settings.contains(WORD));
    let sent = made.0.lock().expect("kept").files.values().any(|file| String::from_utf8_lossy(file).contains(WORD));
    assert!(!sent);

    // An address an older app saved, which a password no longer goes to: a sync by itself stops, and says so once.
    desk.app().update_settings(|settings| settings.sync.webdav_url = "http://dav.example/files/".into());
    let asked = desk.asked();
    for told in [Some("Not one."), None] {
        let _ = std::mem::take(&mut desk.app().notes);
        later(400_000);
        sync::follow(desk.app());
        desk.rest();
        let said = desk.app().notes.said().map(|note| (note.words().to_string(), note.lasts()));
        assert_eq!(
            said,
            told.map(|words| (words.to_string(), 30_000)),
            "it stands as long as it takes to read (B1525)"
        );
        assert_eq!((desk.status().as_str(), desk.asked()), ("Not one.", asked));
    }
    let root = desk.app().folder.clone().expect("a folder");
    assert_eq!(Secrets::new(root, None).get("sync:webdav").as_deref(), Some(WORD), "its password stays");
    desk.app().update_settings(|settings| settings.sync.webdav_url = "https://dav.example/files/".into());
    sync::sync_now(desk.app());
    desk.rest();

    // The server goes: said, left alone for a while, and good again when the person asks.
    made.0.lock().expect("kept").down = true;
    later(200_000);
    sync::follow(desk.app());
    desk.rest();
    assert!(desk.status().starts_with("The server could not be reached."), "{}", desk.status());
    let asked = desk.asked();
    sync::follow(desk.app());
    desk.rest();
    assert_eq!(desk.asked(), asked, "it is left alone");
    made.0.lock().expect("kept").down = false;
    sync::sync_now(desk.app());
    desk.rest();
    assert!(desk.status().starts_with("Synced at"), "{}", desk.status());
}

/// Drive's own words for a sign-in it takes no more, once it was refused twice (B1872).
fn a_second_refusal_is_said(desk: &mut Device) {
    assert!(desk.status().contains("signed this device out"), "{}", desk.status());
    assert!(!noted(desk).is_some_and(|said| said.contains("Sync has stopped")), "once is not for certain");
    later(200_000);
    sync::follow(desk.app());
    desk.rest();
    let gone = "Sync has stopped: Google Drive does not let this device in any more. Your decks here are safe.";
    assert_eq!(noted(desk).as_deref(), Some(gone));
}

#[test]
fn google_drive_is_signed_in_to_in_the_browser_and_looked_at_cheaply() {
    let made = Made::default();
    let mut desk = Device::new("Desk", &made);
    assert!(!sync::has_drive(desk.app()));
    sync::sign_in(desk.app());
    assert!(!sync::signing_in(desk.app()), "a build with no registration signs in to nothing");
    desk.reached(true);
    let state = "r".repeat(24);
    let begin = |desk: &mut Device| {
        sync::sign_in(desk.app());
        let until = Instant::now() + Duration::from_mins(1);
        loop {
            sync::follow(desk.app());
            let asked = std::mem::take(&mut desk.app().asked);
            if let Some(Ask::Browse(url)) = asked.into_iter().find(|ask| matches!(ask, Ask::Browse(_))) {
                assert!(url.starts_with("https://accounts.google.com/") && url.contains(&format!("state={state}")));
                return;
            }
            assert!(Instant::now() < until, "no page");
        }
    };
    // Another app's answer is no answer; and saying no is said.
    begin(&mut desk);
    *desk.back.lock().expect("its answer") = Some("state=other&code=c".into());
    desk.rest();
    assert_eq!(desk.status(), "The sign-in did not come from this app. Try again.");
    // Nothing of Google's to be reached, and nothing kept of it.
    made.0.lock().expect("kept").down = true;
    begin(&mut desk);
    *desk.back.lock().expect("its answer") = Some(format!("state={state}&code=c"));
    desk.rest();
    assert!(desk.status().starts_with("Google Drive could not be reached"), "{}", desk.status());
    assert_eq!(desk.app().settings().sync.service, sync::OFF);
    made.0.lock().expect("kept").down = false;
    // Pasted, where the browser cannot reach the app.
    assert!(!sync::paste(desk.app(), "http://localhost:53682/?state=x&code=c"), "nothing waits for it");
    begin(&mut desk);
    assert!(!sync::paste(desk.app(), "http://localhost:53682/"));
    desk.window.keep("d1", "Lantern Parade", &[0], None);
    assert!(sync::paste(desk.app(), &format!(" http://localhost:53682/?state={state}&code=c ")));
    desk.rest();
    let prefs = desk.app().settings().sync.clone();
    assert_eq!((&*prefs.service, &*prefs.account), ("gdrive", "rowan@example.com"));
    assert!(desk.status().starts_with("Synced at"), "{}", desk.status());
    // Twenty seconds on it asks once whether any other device changed, and no more.
    later(1_600);
    sync::follow(desk.app());
    desk.rest();
    let asked = desk.asked();
    later(20_000);
    sync::follow(desk.app());
    desk.rest();
    assert_eq!(desk.asked(), asked + 1, "{:?}", made.0.lock().expect("kept").asked.split_off(asked));
    // What its phones are shown is another than it left there: that is sent at the next look, and it is at rest again (B1190).
    let root = desk.app().folder.clone().expect("a folder");
    root.create_dir("ai/mail/desk").and_then(|()| root.write("ai/mail/desk/feed.json", b"{}")).expect("written");
    let looks = |desk: &mut Device| {
        let before = desk.asked();
        later(20_000);
        sync::follow(desk.app());
        desk.rest();
        desk.asked() - before
    };
    assert!(looks(&mut desk) > 1);
    let sent = neue_core::sync::sha256::hex(b"{}");
    assert!(made.0.lock().expect("kept").files.contains_key(&format!("blobs/{sent}")));
    assert_eq!(looks(&mut desk), 1);
    // Another device's list is new, and all of it is looked at; what this one wrote itself is no news.
    let mut phone = Device::new("Phone", &made);
    phone.reached(true);
    let kept = desk.app().folder.clone().expect("a folder").read("secrets/credentials.json").expect("kept");
    let theirs = phone.app().folder.clone().expect("a folder");
    theirs.create_dir("secrets").and_then(|()| theirs.write("secrets/credentials.json", &kept)).expect("kept");
    phone.app().update_settings(|settings| settings.sync.service = "gdrive".into());
    // One account's token opens no other's place.
    phone.reached(true);
    sync::sync_now(phone.app());
    phone.rest();
    assert_eq!(phone.status(), "Sign in to Google Drive in Settings \u{203a} Data & offline \u{203a} Device sync.");
    phone.app().update_settings(|settings| settings.sync.account = "rowan@example.com".into());
    phone.reached(true);
    phone.window.keep("d2", "From the phone", &[1], None);
    sync::sync_now(phone.app());
    phone.rest();
    assert!(phone.names().len() == 2, "{:?} {}", phone.names(), phone.status());
    later(20_000);
    sync::follow(desk.app());
    desk.rest();
    assert_eq!(desk.names(), ["From the phone", "Lantern Parade"]);
    // A token that ran out is asked for again, once, and kept; and a device signed out is told to sign in.
    later(3_600_000);
    sync::sync_now(desk.app());
    desk.rest();
    assert_eq!(made.0.lock().expect("kept").tokens, 2);
    let secrets = Secrets::new(desk.app().folder.clone().expect("a folder"), None);
    let token = secrets.get("sync:gdrive").expect("kept");
    assert!(token.contains("access-2") && token.contains("refresh"));
    // One that Drive takes no more before its hour is up is asked for again too, once (B1166).
    made.0.lock().expect("kept").taken = Some("access-2".into());
    sync::sync_now(desk.app());
    desk.rest();
    assert!(made.0.lock().expect("kept").tokens == 3 && desk.status().starts_with("Synced at"), "{}", desk.status());
    later(3_600_000);
    made.0.lock().expect("kept").signed_out = true;
    sync::sync_now(desk.app());
    desk.rest();
    a_second_refusal_is_said(&mut desk);
    sync::sign_out(desk.app());
    assert_eq!((desk.status(), &*desk.app().settings().sync.account), ("Off.".into(), ""));
    assert_eq!(secrets.get("sync:gdrive"), None);
}

/// A sign-in the server takes no more is said once where one looks (B1872), and only that: not a server in trouble, a page in the way, or a folder
/// it does not open. It stands until it is put away, and is said again only after a sync that ended well.
#[test]
fn a_sign_in_that_is_refused_is_said_once_where_one_looks() {
    const STOPPED: &str =
        "Sync has stopped: the server does not take your password any more. Your decks here are safe.";
    let made = Made::default();
    let mut desk = Device::new("Desk", &made);
    sync::connect(desk.app(), "https://dav.example/files/", "rowan", WORD);
    desk.rest();
    assert!(sync::on(desk.app()), "{}", desk.status());
    let tries = |desk: &mut Device, times: usize| {
        for _ in 0..times {
            later(200_000);
            sync::follow(desk.app());
            desk.rest();
        }
        desk.window.settled();
    };
    let stands = |desk: &Device| desk.window.says(STOPPED);
    let is = |change: fn(&mut Kept)| change(&mut made.0.lock().expect("kept"));
    let page = Answer { status: 403, body: b"<html>sign in".to_vec(), retry_after: None, on: None };
    for trouble in [page.clone(), Answer { status: 503, ..page.clone() }, Answer { status: 200, ..page }] {
        made.0.lock().expect("kept").says = Some(trouble);
        tries(&mut desk, 4);
        assert!(!stands(&desk) && !sync::refuses(desk.app()), "{}", desk.status());
    }
    is(|kept| (kept.says, kept.down) = (None, true));
    tries(&mut desk, 4);
    assert!(!stands(&desk));
    is(|kept| (kept.down, kept.refuses) = (false, true));
    tries(&mut desk, 1);
    assert!(!stands(&desk) && sync::refuses(desk.app()), "the first may be a server that is being put up");
    tries(&mut desk, 2);
    assert!(stands(&desk));
    desk.settings();
    assert!(!desk.window.says("Connected as rowan.") && desk.window.says("App password"), "{:?}", desk.window.said());
    later(20 * 3_600_000);
    tries(&mut desk, 2);
    assert!(stands(&desk), "until it is put away");
    desk.window.click("shell:note-away");
    tries(&mut desk, 4);
    assert!(!stands(&desk));
    // Nor by an app that is opened again.
    let root = desk.app().folder.clone().expect("a folder");
    assert_eq!(root.read("sync/refused.txt").ok().as_deref(), Some(&b"webdav:https://dav.example/files/|rowan"[..]));
    is(|kept| kept.refuses = false);
    tries(&mut desk, 1);
    assert!(desk.status().starts_with("Synced at") && desk.window.says("Connected as rowan."), "{}", desk.status());
    assert!(root.is_none("sync/refused.txt"));
    is(|kept| kept.refuses = true);
    tries(&mut desk, 3);
    assert!(stands(&desk), "it went well in between");
    desk.window.go(PageId::Builder);
    desk.window.click("shell:note");
    desk.window.settled();
    assert!(desk.window.hands.shell.page() == PageId::Settings && desk.window.says("WebDAV") && !stands(&desk));
    tries(&mut desk, 3);
    assert!(!stands(&desk));
    // Taken again while it still stands, it goes by itself.
    is(|kept| kept.refuses = false);
    tries(&mut desk, 1);
    is(|kept| kept.refuses = true);
    tries(&mut desk, 3);
    assert!(stands(&desk));
    is(|kept| kept.refuses = false);
    tries(&mut desk, 1);
    assert!(!stands(&desk));
}

/// A door that does nothing, and writes down each time it was asked to tell its phones what is new: whether of all there is.
#[derive(Default)]
struct Door(Mutex<Vec<bool>>);

impl remote::Desk for Door {
    fn told(&self, _: &remote::Now) {}
    fn addresses(&self) -> Vec<(String, String)> {
        Vec::new()
    }
    fn chosen(&self) -> Option<String> {
        None
    }
    fn choose(&self, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn is_open(&self) -> bool {
        false
    }
    fn open(&self) -> Result<(), String> {
        Ok(())
    }
    fn close(&self) {}
    fn pairing_code(&self) -> Result<String, String> {
        Err("None.".into())
    }
    fn window_left(&self) -> i64 {
        0
    }
    fn devices(&self) -> Vec<remote::Paired> {
        Vec::new()
    }
    fn revoke(&self, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn take_letters(&self) -> Result<bool, String> {
        Ok(false)
    }
    fn tells(&self, whole: bool) -> Result<(), String> {
        self.0.lock().expect("mine").push(whole);
        Ok(())
    }
    fn through_door(&self) -> bool {
        false
    }
    fn set_through_door(&self, _: bool) -> Result<(), String> {
        Ok(())
    }
}

/// How far a crew has come is told before a sync that goes whole anyway, and before a look only where another device took what was told
/// last (`tellPhones`, `phoneTook`).
#[test]
fn all_there_is_to_tell_is_told_before_a_whole_sync_and_where_a_phone_looks() {
    let made = Made::default();
    let mut desk = Device::new("Desk", &made);
    let mut phone = Device::new("Phone", &made);
    let door = Arc::new(Door::default());
    remote::desk_by(desk.app(), door.clone());
    for device in [&mut desk, &mut phone] {
        let tokens =
            r#"{"refresh":"refresh","access":"access-1","expiresAt":9000000000000,"account":"rowan@example.com"}"#;
        let secrets = Secrets::new(device.app().folder.clone().expect("a folder"), None);
        secrets.put("sync:gdrive", tokens).expect("kept");
        device.app().update_settings(|settings| {
            (settings.sync.service, settings.sync.account) = ("gdrive".into(), "rowan@example.com".into());
        });
        device.reached(true);
        device.rest();
    }
    let feed = |desk: &mut Device, words: &[u8]| {
        let root = desk.app().folder.clone().expect("a folder");
        root.create_dir("ai/mail/desk").and_then(|()| root.write("ai/mail/desk/feed.json", words)).expect("written");
    };
    let looks = |device: &mut Device| {
        later(20_000);
        sync::follow(device.app());
        device.rest();
        std::mem::take(&mut *door.0.lock().expect("mine"))
    };
    let all = |device: &mut Device| {
        sync::sync_now(device.app());
        device.rest();
        assert!(device.status().starts_with("Synced at"), "{}", device.status());
        std::mem::take(&mut *door.0.lock().expect("mine"))
    };
    let _ = (all(&mut phone), all(&mut desk), looks(&mut desk));
    feed(&mut desk, b"{}");
    assert_eq!(all(&mut desk), [true], "the person asked");
    assert_eq!(looks(&mut desk), [false], "nobody has it yet");
    all(&mut phone);
    assert_eq!(looks(&mut desk), [false, true], "the phone's list is another: it goes whole after all");
    assert_eq!(looks(&mut desk), [true], "the phone took it");
    feed(&mut desk, b"[]");
    assert_eq!(looks(&mut desk), [true, true], "what waits calls a sync");
    assert_eq!(looks(&mut desk), [false], "and the phone has not that one");
}

fn answer(status: i32, body: &str, retry_after: Option<&str>) -> Answer {
    Answer { status, body: body.into(), retry_after: retry_after.map(str::to_string), on: None }
}

/// B1165: a network's page to sign in on is no empty folder, that a sync would end well with. B1167: a busy server is said to be tried
/// again, and is left alone for as long as it asks.
#[test]
fn a_page_and_a_busy_server_in_a_web_dav_folders_place_are_said_for_what_they_are() {
    let made = Made::default();
    let mut desk = Device::new("Desk", &made);
    let page = Some(answer(200, "<html><a href=\"/in\">Sign in to our network</a></html>", None));
    let connect = |desk: &mut Device| {
        sync::connect(desk.app(), "https://dav.example/files/", "rowan", WORD);
        desk.rest();
        sync::connecting(desk.app()).1.map(str::to_string)
    };
    made.0.lock().expect("kept").says.clone_from(&page);
    let why = connect(&mut desk).expect("no server to keep");
    assert!(why.contains("sign-in page"), "{why}");
    made.0.lock().expect("kept").says = Some(answer(503, "", None));
    let why = connect(&mut desk).expect("not now");
    assert!(why.ends_with(" Try again in a few minutes.") && !why.contains("Sync will"), "{why}");
    made.0.lock().expect("kept").says = None;
    assert_eq!(connect(&mut desk), None);
    assert!(desk.status().starts_with("Synced at"), "{}", desk.status());

    made.0.lock().expect("kept").says = page;
    sync::sync_now(desk.app());
    desk.rest();
    assert!(desk.status().contains("sign-in page"), "{}", desk.status());
    made.0.lock().expect("kept").says = None;
    sync::sync_now(desk.app());
    desk.rest();
    assert!(desk.status().starts_with("Synced at"), "{}", desk.status());

    // With a guide open in the reader it is looked at every ten seconds.
    sync::open_guide(desk.app(), "d1");
    desk.rest();
    made.0.lock().expect("kept").says = Some(answer(429, "", Some("60")));
    sync::sync_now(desk.app());
    desk.rest();
    assert!(desk.status().ends_with("Sync will try again in a few minutes."), "{}", desk.status());
    made.0.lock().expect("kept").says = None;
    let asked = desk.asked();
    for _ in 0..5 {
        later(11_000);
        sync::follow(desk.app());
        desk.rest();
        assert_eq!(desk.asked(), asked, "it asked for a minute");
    }
    later(11_000);
    sync::follow(desk.app());
    desk.rest();
    assert!(desk.asked() > asked && desk.status().starts_with("Synced at"), "{}", desk.status());
}

#[test]
fn a_phone_is_kept_awake_while_its_browser_is_out_and_led_back() {
    let made = Made::default();
    let mut phone = Device::new("Phone", &made);
    sync::sign_in(phone.app());
    assert!(phone.said.lock().expect("a list").is_empty(), "nothing waits in a build with no registration");
    phone.reached(true);
    sync::sign_in(phone.app());
    assert_eq!(phone.said.lock().expect("a list")[0], "Signing in to Google Drive. Waiting for the browser");
    // However it ends: here with another app's answer.
    *phone.back.lock().expect("its answer") = Some("state=other&code=c".into());
    phone.rest();
    let said = phone.said.lock().expect("a list").clone();
    assert!(said[1].contains("<a href=\"made-up://back\">Back to Neue Master Tool</a>"), "{}", said[1]);
    assert_eq!((said.len(), &*said[2]), (3, "let go"));
}

#[test]
fn what_is_set_while_the_browser_is_out_stays_set_and_an_account_with_no_name_is_none() {
    let made = Made::default();
    let mut desk = Device::new("Desk", &made);
    desk.reached(true);
    let answered = |desk: &mut Device| {
        sync::sign_in(desk.app());
        desk.app().update_settings(|s| (s.sync.device_name, s.sync.auto) = ("Upstairs".into(), false));
        *desk.back.lock().expect("its answer") = Some(format!("state={}&code=c", "r".repeat(24)));
        desk.rest();
        let sync = desk.app().settings().sync.clone();
        (sync.service, sync.account, sync.device_name, sync.auto)
    };
    made.0.lock().expect("kept").nameless = true;
    assert_eq!(answered(&mut desk), (sync::OFF.into(), String::new(), "Upstairs".into(), false));
    assert_eq!(desk.status(), "Google did not say whose account this is. Sign in again.");
    made.0.lock().expect("kept").nameless = false;
    assert_eq!(answered(&mut desk), ("gdrive".into(), "rowan@example.com".into(), "Upstairs".into(), false));
}

#[test]
fn another_account_signed_in_to_during_a_sync_is_the_one_kept() {
    let made = Made::default();
    let mut desk = Device::new("Desk", &made);
    desk.reached(true);
    let secrets = Secrets::new(desk.app().folder.clone().expect("a folder"), None);
    let ran_out = r#"{"refresh":"first","access":"","expiresAt":0}"#;
    for other in [Some(r#"{"refresh":"second","access":"new","expiresAt":9000000000000000}"#), None] {
        secrets.put("sync:gdrive", ran_out).expect("kept");
        // One sync alone, the person's own.
        desk.app().update_settings(|settings| (settings.sync.service, settings.sync.auto) = ("gdrive".into(), false));
        desk.reached(true);
        let theirs = secrets.clone();
        made.0.lock().expect("kept").meanwhile = Some(Box::new(move || match other {
            Some(tokens) => theirs.put("sync:gdrive", tokens).expect("kept"),
            None => theirs.remove("sync:gdrive").expect("gone"),
        }));
        sync::sync_now(desk.app());
        desk.rest();
        assert_eq!(secrets.get("sync:gdrive").as_deref(), other, "the first account's is never put over it");
        assert_eq!(desk.status(), "The sync account changed. Sync again.");
    }
}

#[test]
fn what_is_said_of_a_guide_is_what_another_device_has() {
    let folder = tempfile::tempdir().expect("a folder");
    let (mut desk, mut phone) = (Device::new("Desk", &Made::default()), Device::new("Phone", &Made::default()));
    let said = |device: &mut Device| sync::guide_status(device.app(), "d1");
    assert_eq!(
        said(&mut desk),
        "Kept on this device. To read it on another one too, connect both in Settings \u{203a} Data & offline \u{203a} Device sync."
    );
    let root = desk.app().folder.clone().expect("a folder");
    root.create_dir("ai/guides").expect("made");
    root.write("ai/guides/d1.book.json", br#"{"deckId":"d1","title":"A guide"}"#).expect("written");
    desk.folder(folder.path());
    assert_eq!(said(&mut desk), "Synced at 22:55. Waiting for another device.");
    phone.folder(folder.path());
    assert_eq!(said(&mut phone), "The same as on Desk, checked at 22:55.");
    sync::sync_now(desk.app());
    desk.rest();
    assert_eq!(said(&mut desk), "The same as on Phone, checked at 22:55.");
    assert_eq!(
        sync::guide_status(desk.app(), "other"),
        "Checked at 22:55. No guide for this deck on the connected devices."
    );
    // Open in the reader it is looked at at once and every ten seconds, and what is written in it goes as it closes.
    let runs = |device: &mut Device| {
        let runs = device.begins();
        device.rest();
        runs
    };
    later(5_000);
    assert!(!runs(&mut desk));
    sync::open_guide(desk.app(), "d1");
    assert!(runs(&mut desk));
    sync::open_guide(desk.app(), "d1");
    assert!(!runs(&mut desk), "the same guide is not opened twice");
    later(10_000);
    assert!(runs(&mut desk));
    sync::close_guide(desk.app());
    assert!(!runs(&mut desk), "nothing was written in it");
    sync::open_guide(desk.app(), "d1");
    desk.rest();
    sync::book_changed(desk.app());
    sync::close_guide(desk.app());
    assert!(runs(&mut desk));
    desk.app().update_settings(|settings| settings.sync.auto = false);
    sync::open_guide(desk.app(), "d1");
    sync::book_changed(desk.app());
    sync::close_guide(desk.app());
    assert!(!runs(&mut desk));
    desk.app().update_settings(|settings| settings.sync.auto = true);
    sync::book_changed(desk.app());
    assert_eq!(said(&mut desk), "Saved here. Waiting to sync\u{2026}");
    assert!(sync::guide_recoveries(desk.app(), "d1").is_empty());
}

#[test]
fn a_guide_written_on_both_is_one_and_its_originals_are_kept() {
    let folder = tempfile::tempdir().expect("a folder");
    let (mut desk, mut phone) = (Device::new("Desk", &Made::default()), Device::new("Phone", &Made::default()));
    let write = |device: &mut Device, title: &str| {
        let root = device.app().folder.clone().expect("a folder");
        root.create_dir("ai/guides").expect("made");
        let text = format!(r#"{{"deckId":"d1","title":"{title}","chapters":[{{"id":"c","title":"{title}"}}]}}"#);
        root.write("ai/guides/d1.book.json", text.as_bytes()).expect("written");
        sync::book_changed(device.app());
    };
    write(&mut desk, "One");
    desk.window.keep("d1", "Lantern Parade", &[0], None);
    desk.folder(folder.path());
    phone.folder(folder.path());
    write(&mut desk, "From the desk");
    write(&mut phone, "From the phone");
    for _ in 0..2 {
        for device in [&mut desk, &mut phone] {
            sync::sync_now(device.app());
            device.rest();
        }
    }
    for device in [&mut desk, &mut phone] {
        let kept = sync::guide_recoveries(device.app(), "d1");
        assert_eq!(kept.len(), 2, "{kept:?}");
        assert!(kept.iter().all(|path| path.starts_with("ai/guide-recovery/d1.book.json/")), "{kept:?}");
        assert!(sync::guide_recoveries(device.app(), "d2").is_empty());
        let root = device.app().folder.clone().expect("a folder");
        assert!(kept.iter().all(|path| root.read(path).is_ok()));
        // Read, copied from and kept as they were from the reader, where nothing can change them.
        desk_reads(device, &kept);
    }
}

#[test]
fn a_guides_own_artwork_goes_beside_it_by_its_hash_alone() {
    let folder = tempfile::tempdir().expect("a folder");
    let (mut desk, mut phone) = (Device::new("Desk", &Made::default()), Device::new("Phone", &Made::default()));
    let root = |device: &mut Device| device.app().folder.clone().expect("a folder");
    let (here, there) = (root(&mut desk), root(&mut phone));
    let id = guide_art::install(&here, b"<p>A made-up cover</p>", "cover.html").expect("taken");
    let write = |of: &str, id: &str| {
        here.create_dir("ai/guides").expect("made");
        let home = format!(r#"{{"enabled":true,"artwork":"custom","assetId":"{id}"}}"#);
        let text = format!(r#"{{"deckId":"{of}","title":"A guide","home":{home}}}"#);
        here.write(&format!("ai/guides/{of}.book.json"), text.as_bytes()).expect("written");
    };
    write("d1", &id);
    desk.folder(folder.path());
    let blob = folder.path().join("NeueMasterTool/blobs").join(&id);
    let blob = if blob.exists() { blob } else { folder.path().join("blobs").join(&id) };
    assert_eq!(std::fs::read(&blob).expect("sent"), guide_art::export(&here, &id).expect("here"));
    let says = |device: &mut Device, words: &str| assert!(device.status().ends_with(words), "{}", device.status());
    says(&mut desk, " Guide artwork this session \u{b7} 1 sent \u{b7} 0 received.");
    // Another file under its name is not taken for it, and the words come all the same.
    let good = std::fs::read(&blob).expect("read");
    let other = guide_art::install(&here, b"<p>Another cover</p>", "cover.html").expect("taken");
    std::fs::write(&blob, guide_art::export(&here, &other).expect("a whole pack")).expect("changed");
    phone.folder(folder.path());
    assert!(there.read("ai/guides/d1.book.json").is_ok() && !guide_art::installed(&there, &id));
    says(&mut phone, " Guide artwork pending. Sync the device with the original, then try again.");
    assert_eq!(sync::guide_status(phone.app(), "d1"), "The same as on Desk, checked at 22:55. Artwork pending.");
    std::fs::write(&blob, good).expect("mended");
    let books = |device: &mut Device| {
        sync::sync_now(device.app());
        device.rest();
        device.status()
    };
    books(&mut phone);
    assert!(guide_art::installed(&there, &id));
    says(&mut phone, " \u{b7} 0 sent \u{b7} 1 received.");
    assert_eq!(sync::guide_status(phone.app(), "d1"), "The same as on Desk, checked at 22:55.");
    // What is on both sides is carried no more; and a book that names a pack nobody has waits, whatever its name.
    books(&mut desk);
    says(&mut desk, " \u{b7} 1 sent \u{b7} 0 received.");
    write("d2", &"a".repeat(64));
    write("d3", "../../elsewhere");
    books(&mut desk);
    says(&mut desk, " Guide artwork pending. Sync the device with the original, then try again.");
    let mut packs = [format!("{id}.zip"), format!("{other}.zip")];
    packs.sort();
    let mut kept = here.list(guide_art::DIR).expect("the folder");
    kept.sort();
    assert_eq!(kept, packs);
    assert_eq!(there.list(guide_art::DIR).expect("the folder"), [format!("{id}.zip")], "never the other");
}

#[test]
fn a_presentation_is_said_to_be_elsewhere_once_all_its_files_are() {
    let folder = tempfile::tempdir().expect("a folder");
    let (mut desk, mut phone) = (Device::new("Desk", &Made::default()), Device::new("Phone", &Made::default()));
    let text = r#"{"id":"p1","name":"A made-up show","cardMedia":{"900000001":"one.png"}}"#;
    let show = neue_core::present::present_codec::decode(Some(text)).expect("one");
    let said = |device: &mut Device| sync::presentation_status(device.app(), &show);
    assert_eq!(
        said(&mut desk),
        "Kept on this device. To show it from another one, export a travel copy, or connect both in Settings \u{203a} Data & offline \u{203a} Device sync."
    );
    let root = desk.app().folder.clone().expect("a folder");
    root.create_dir("present/media").expect("made");
    root.write("present/p1.json", text.as_bytes()).expect("written");
    desk.folder(folder.path());
    assert_eq!(said(&mut desk), "Some files have not synced. Check pictures and sync again.");
    root.write("present/media/one.png", b"a picture").expect("written");
    sync::present_changed(desk.app());
    assert_eq!(said(&mut desk), "Waiting for sync.");
    let sync_now = |device: &mut Device| {
        sync::sync_now(device.app());
        device.rest();
    };
    sync_now(&mut desk);
    assert_eq!(said(&mut desk), "Synced at 22:55. No other device has said that it has it.");
    phone.folder(folder.path());
    sync_now(&mut desk);
    assert_eq!(said(&mut desk), "The same as on Phone, checked at 22:55.");
    desk.app().update_settings(|settings| settings.sync.auto = false);
    sync::present_changed(desk.app());
    assert_eq!(said(&mut desk), "Saved here. Tap Sync now.");
    // The folder gone, what is wrong is said, and nothing of what was.
    drop(folder);
    sync_now(&mut desk);
    assert!(said(&mut desk).starts_with("The sync folder is not there any more."), "{}", said(&mut desk));
}

/// What Present's threads are at is done, and the window laid out over it.
fn presented(device: &mut Device, until: impl Fn(&Presentations) -> bool) {
    let end = Instant::now() + Duration::from_mins(1);
    while !device.app().held::<Presentations>().is_some_and(&until) {
        assert!(Instant::now() < end, "Present never ended what it was at");
        device.app().follow_rules();
        std::thread::sleep(Duration::from_millis(1));
    }
    device.window.settled();
}

/// The press whose words are `label`.
fn pressed(window: &Window, label: &str) -> String {
    let page = &window.hands.page;
    let said = page.readings().into_iter().find(|r| r.value == label).expect("its words").exact;
    let over =
        |b: &[f32; 4]| b[0] <= said[0] + 1.0 && b[1] <= said[1] + 1.0 && b[2] >= said[2] - 1.0 && b[3] >= said[3] - 1.0;
    let found = page.presses().into_iter().rfind(|(press, b)| over(b) && press.name.starts_with("present:asked:"));
    found.expect("a press").0.name.clone()
}

fn made_up_show(name: &str, at: i64) -> Presentation {
    let text = format!(r#"{{"id":"p1","name":"{name}","updatedAt":{at},"cardMedia":{{"900000001":"one.png"}}}}"#);
    neue_core::present::present_codec::decode(Some(&text)).expect("one")
}

/// Games played on another device move what the open deck's playbook says of a matchup, so it is measured again as they come
/// (`recheckMatchups`, B351), while Ai is on. Checks that say nothing this version knows are left as they are (B416).
#[test]
fn a_matchup_is_measured_again_once_games_come_from_another_device() {
    let torn = r#"[{"item":"older"#;
    for (on, had) in [(true, None), (false, None), (true, Some(torn)), (true, Some(r#"{"version":9}"#))] {
        let made = Made::default();
        let place = tempfile::tempdir().expect("a folder");
        let (mut here, mut phone) = (Device::new("Desk", &made), Device::new("Phone", &made));
        let app = here.app();
        app.update_settings(|s| s.ai.enabled = on);
        library::save_builder(app).expect("kept");
        let deck = app.builder.deck_id.clone().expect("a deck");
        let entry = r#"{"id":"m1","kind":"MATCHUP","title":"Against Kite Ladder: 90 %","against":"Kite Ladder"}"#;
        let book = format!(r#"{{"deckId":"{deck}","entries":[{entry}]}}"#);
        let root = app.folder.clone().expect("a folder");
        root.create_dir("ai/playbooks").expect("made");
        root.write(&format!("ai/{}", playbook::path(&deck)), book.as_bytes()).expect("written");
        let checks = format!("ai/{}", brain_checks::path(&deck));
        if let Some(had) = had {
            root.create_dir(checks.rsplit_once('/').expect("a folder").0).expect("made");
            root.write(&checks, had.as_bytes()).expect("written");
        }
        here.folder(place.path());
        phone.folder(place.path());
        phone.app().with(|prep: &mut Prep, app| {
            for i in 0..10 {
                let result = if i < 2 { "win" } else { "loss" };
                let game = format!(
                    r#"{{"id":"g{i}","at":{i},"deckId":"{deck}","opponent":"Kite Ladder","opponentName":"Kite Ladder","turn":"first","result":"{result}"}}"#
                );
                prep.log(app, neue_core::kotlinx::constant(&game));
            }
        });
        for device in [&mut phone, &mut here] {
            sync::sync_now(device.app());
            device.rest();
        }
        let checks = root.read(&checks).ok();
        if let Some(had) = had {
            assert_eq!(checks.as_deref(), Some(had.as_bytes()));
            continue;
        }
        let checks = brain_checks::read(checks.map(|c| String::from_utf8(c).expect("text")).as_deref());
        let said: Vec<(&str, &str)> = checks.iter().map(|c| (c.item.as_str(), c.state.as_str())).collect();
        assert_eq!(said, if on { vec![("p:m1", "contradicted")] } else { Vec::new() });
    }
}

#[test]
fn a_presentation_goes_out_as_it_stands_when_a_sync_begins_and_one_not_saved_stops_it() {
    let folder = tempfile::tempdir().expect("a folder");
    let (mut desk, mut phone) = (Device::new("Desk", &Made::default()), Device::new("Phone", &Made::default()));
    let there = folder.path().to_path_buf();
    desk.folder(&there);
    phone.folder(&there);
    phone.app().with(|present: &mut Presentations, _| present.load());
    presented(&mut phone, |present| present.loaded);
    let root = desk.app().folder.clone().expect("a folder");
    let sync_now = |device: &mut Device| {
        sync::sync_now(device.app());
        device.rest();
    };
    let said = |device: &mut Device| {
        let show = made_up_show("", 0);
        sync::presentation_status(device.app(), &show)
    };
    // Its file cannot be written: nothing goes, and it is said why.
    root.create_dir("present/p1.json").expect("in its way");
    desk.app().with(|present: &mut Presentations, _| present.create(made_up_show("One", 1)));
    assert_eq!(said(&mut desk), "Saving here\u{2026}");
    let before = desk.app().held::<Presentations>().map(Presentations::saving);
    sync_now(&mut desk);
    assert!(before == Some(true) && said(&mut desk).starts_with("Presentation could not be saved."));
    assert!(desk.status().contains("Presentation could not be saved."), "{}", desk.status());
    // Out of its way, the last edit goes with the very sync that is asked for, and is on the other's page.
    std::fs::remove_dir(root.file_path("present/p1.json").expect("a path")).expect("gone");
    root.create_dir("present/media").expect("made");
    root.write("present/media/one.png", b"a picture").expect("written");
    sync_now(&mut desk);
    assert_eq!(said(&mut desk), "Synced at 22:55. No other device has said that it has it.");
    sync_now(&mut phone);
    presented(&mut phone, |present| present.library.iter().any(|p| p.name == "One"));
    sync_now(&mut desk);
    assert_eq!(said(&mut desk), "The same as on Phone, checked at 22:55.");
    // One edited, and saved by itself, waits for the next; and so does one that is deleted.
    desk.app().with(|present: &mut Presentations, _| {
        present.create(made_up_show("Two", 2));
        present.flush();
    });
    presented(&mut desk, |present| !present.saving());
    assert_eq!(said(&mut desk), "Waiting for sync.");
    let wait = |device: &mut Device| {
        sync::follow(device.app());
        later(5_000);
        device.rest();
    };
    wait(&mut desk);
    assert_eq!(said(&mut desk), "Synced at 22:55. No other device has said that it has it.");
    desk.app().with(|present: &mut Presentations, _| present.delete("p1"));
    let end = Instant::now() + Duration::from_mins(1);
    while said(&mut desk) != "Waiting for sync." {
        assert!(Instant::now() < end, "never told");
        desk.app().follow_rules();
    }
    wait(&mut desk);
    sync_now(&mut phone);
    presented(&mut phone, |present| present.library.is_empty());
}

#[test]
fn the_check_of_a_presentation_syncs_and_says_where_it_is() {
    let folder = tempfile::tempdir().expect("a folder");
    let mut desk = Device::new("Desk", &Made::default());
    let root = desk.app().folder.clone().expect("a folder");
    root.create_dir("present/media").expect("made");
    root.write("present/media/one.png", b"a picture").expect("written");
    desk.app().with(|present: &mut Presentations, _| {
        present.create(made_up_show("One", 1));
        present.flush();
    });
    desk.app().go(PageId::Present, None);
    desk.window.settled();
    desk.window.click("present:tool:9");
    presented(&mut desk, |present| !present.saving());
    let alone = "Kept on this device. To show it from another one, export a travel copy, or connect both in Settings \u{203a} Data & offline \u{203a} Device sync.";
    assert!(desk.window.mentions(alone) && !desk.window.says("Sync now"), "{:?}", desk.window.said());
    desk.folder(folder.path());
    desk.window.settled();
    assert!(desk.window.mentions("No other device has said that it has it."), "{:?}", desk.window.said());
    desk.held.store(true, Ordering::SeqCst);
    let pressed = pressed(&desk.window, "Sync now");
    desk.window.click(&pressed);
    assert!(desk.window.mentions("Checking presentations") && desk.window.why_not(&pressed).is_some());
    desk.held.store(false, Ordering::SeqCst);
    desk.rest();
    desk.window.settled();
    assert!(desk.window.why_not(&pressed).is_none());
}

fn desk_reads(device: &mut Device, kept: &[String]) {
    neue_pages::reader::page::open(device.app(), Some("d1"));
    device.window.settled();
    device.window.click("reader:tools");
    device.window.click("reader:copies");
    device.window.settled();
    assert!(!device.window.says("Guide tools") && device.window.says("Recovered copies"));
    let root = device.app().folder.clone().expect("a folder");
    let source = |path: &str| String::from_utf8(root.read(path).expect("read")).expect("words");
    device.app().asked.clear();
    device.window.click("recovered:copy");
    device.window.click(&format!("recovered:file:{}", kept[1]));
    assert!(!device.window.says("Source copied."), "said of the other");
    device.window.click("recovered:copy");
    device.window.click("recovered:save");
    device.window.settled();
    assert!(device.window.says("Source copied."));
    let asked = std::mem::take(&mut device.app().asked);
    let copied =
        |ask: &Ask| matches!(ask, Ask::Copy { text, .. } if [source(&kept[0]), source(&kept[1])].contains(text));
    assert!(asked.len() == 3 && asked[..2].iter().all(copied), "{}", asked.len());
    let name = format!("recovered-{}", kept[1].rsplit('/').next().expect("its name"));
    let same = |ask: &Ask| matches!(ask, Ask::KeepDocument { name: n, bytes, .. } if *n == name && *bytes == source(&kept[1]).into_bytes());
    assert!(same(&asked[2]));
    // A long one a page at a time.
    let long = "ab\u{1F0A1}".repeat(1_600);
    root.write(&kept[0], long.as_bytes()).expect("written");
    device.window.click(&format!("recovered:file:{}", kept[0]));
    device.window.settled();
    assert!(device.window.says("1 / 3") && !device.window.says("Source copied."));
    assert!(device.window.why_not("recovered:back").is_some() && device.window.why_not("recovered:next").is_none());
    let first = "ab\u{1F0A1}".repeat(750);
    let picked = device.window.drags(&first).expect("or picked out by dragging");
    assert!(first.starts_with(&picked) && picked.len() > 200, "as much as was in reach: {}", picked.len());
    device.window.click("recovered:next");
    assert_eq!(device.window.copies(), None, "another page's words were never picked out");
    device.window.click("recovered:copy-page");
    device.window.settled();
    assert!(device.window.says("2 / 3") && device.window.says("Page copied."));
    let asked = std::mem::take(&mut device.app().asked);
    assert!(matches!(&asked[..], [Ask::Copy { text, .. }] if *text == "ab\u{1F0A1}".repeat(750)));
    device.window.click("recovered:close");
    device.window.settled();
    assert!(!device.window.says("Recovered copies"));
}

#[test]
fn another_place_is_met_with_nothing_taken_for_there() {
    let (first, second) = (tempfile::tempdir().expect("a folder"), tempfile::tempdir().expect("a folder"));
    let (mut desk, mut phone) = (Device::new("Desk", &Made::default()), Device::new("Phone", &Made::default()));
    desk.window.keep("d1", "Lantern Parade", &[0, 1], None);
    desk.folder(first.path());
    desk.folder(second.path());
    assert!(desk.status().ends_with("No other device has synced here yet."), "{}", desk.status());
    phone.folder(second.path());
    assert_eq!(phone.names(), ["Lantern Parade"]);
    // One that went wrong is forgotten with its place, and the next is looked at at once.
    desk.folder(&first.path().join("gone"));
    assert!(desk.status().starts_with("The sync folder is not there any more."), "{}", desk.status());
    desk.folder(second.path());
    assert!(desk.status().contains("With Phone (0.4.0)."), "{}", desk.status());
}

#[test]
fn what_came_is_on_the_page_and_in_the_builder_unless_it_was_being_edited() {
    let folder = tempfile::tempdir().expect("a folder");
    let (mut desk, mut phone) = (Device::new("Desk", &Made::default()), Device::new("Phone", &Made::default()));
    desk.window.keep("d1", "Lantern Parade", &[0], None);
    desk.folder(folder.path());
    phone.window.go(PageId::Decks);
    phone.folder(folder.path());
    phone.window.settled();
    assert!(phone.window.says("Lantern Parade"), "{:?}", phone.window.said());
    assert!(library::load(phone.app(), "d1"));
    let count = |device: &mut Device| device.app().builder.deck.main.len();
    let send = |desk: &mut Device, phone: &mut Device, cards: &[usize]| {
        later(1_000);
        let entry = neue_store::decks::by_id(desk.app().library.as_ref().expect("a library"), "d1");
        let mut stored = entry.expect("read").expect("there");
        stored.entry.deck.main = cards.iter().map(|at| desk.app().builder.cards.cards()[*at].id).collect();
        stored.entry.updated_at += 1;
        neue_store::decks::put(desk.app().library.as_ref().expect("a library"), &stored).expect("kept");
        for device in [desk, phone] {
            sync::sync_now(device.app());
            device.rest();
        }
    };
    send(&mut desk, &mut phone, &[0, 1, 2]);
    assert_eq!(count(&mut phone), 3, "{}", phone.status());
    // Edits the app saves by itself are saved first, and go with the rest.
    phone.app().builder.prefs.auto_save = true;
    phone.app().builder.deck.main.pop();
    phone.app().builder.dirty = true;
    sync::sync_now(phone.app());
    phone.rest();
    assert!(!phone.app().builder.dirty);
    sync::sync_now(desk.app());
    desk.rest();
    let entry = neue_store::decks::by_id(desk.app().library.as_ref().expect("a library"), "d1");
    assert_eq!(entry.expect("read").expect("there").entry.deck.main.len(), 2, "{}", desk.status());
    // With edits not saved, and not to be, it stays as the person has it.
    phone.app().builder.prefs.auto_save = false;
    phone.app().builder.deck.main.pop();
    phone.app().builder.dirty = true;
    send(&mut desk, &mut phone, &[0, 1, 2, 1]);
    assert_eq!((count(&mut phone), phone.app().builder.dirty), (1, true));
}

/// The Mapper's files, the goldfish's, the puzzles and the written effects are read again too.
#[test]
fn the_mapper_and_the_goldfish_go_on_from_what_came() {
    let folder = tempfile::tempdir().expect("a folder");
    let (mut desk, mut phone) = (Device::new("Desk", &Made::default()), Device::new("Phone", &Made::default()));
    desk.window.keep("d1", "Lantern Parade", &[0, 1, 2], None);
    desk.folder(folder.path());
    phone.folder(folder.path());
    phone.app().builder.deck_id = Some("d1".into());
    phone.app().with(|m: &mut Mappers, app| m.open(app, Some("d1")));
    phone.app().with(|p: &mut Puzzles, _| p.load());
    phone.app().with(|_: &mut Effects, _| ());
    let waits = |phone: &mut Device, what: &str, done: &dyn Fn(&App) -> bool| {
        let until = Instant::now() + Duration::from_mins(1);
        while !done(phone.app()) {
            assert!(Instant::now() < until, "{what} never came");
            phone.window.hands.dispatch(Input::Tick);
            std::thread::sleep(Duration::from_millis(5));
        }
    };
    waits(&mut phone, "the deck's boards", &|app| app.held::<Mappers>().is_some_and(Mappers::loaded));
    let theirs = BoardPreset { id: "p1".into(), name: "The desk's".into(), ..BoardPreset::default_preset() };
    let presets = MapperPresets::default().put(theirs).encode().expect("writes");
    for (file, text) in [
        ("effects/mapper/d1/presets.json", presets.as_str()),
        ("duel/puzzles/p1.json", r#"["not a puzzle"]"#),
        ("effects/goldfish/d1.json", r#"{"version":1,"deck":"d1"}"#),
        ("effects/asked.json", r#""not what was asked""#),
    ] {
        let at = desk.window.dir.path().join("data").join(file);
        std::fs::create_dir_all(at.parent().expect("its folder")).expect("made");
        std::fs::write(at, text).expect("written");
    }
    for device in [&mut desk, &mut phone] {
        sync::sync_now(device.app());
        device.rest();
    }
    waits(&mut phone, "the presets", &|app| app.held::<Mappers>().is_some_and(|m| m.presets().by_id("p1").is_some()));
    assert_eq!(phone.app().held::<Puzzles>().map(|p| p.unreadable), Some(1));
    waits(&mut phone, "the effects", &|app| app.held::<Effects>().is_some_and(|e| !e.shelf().unread.is_empty()));
}

/// `d1` open on the phone, a newer one sent from the desk, and the phone's sync held once that has come and before it ends.
fn held_as_it_came(folder: &Path, edited: bool) -> Device {
    let (mut desk, mut phone) = (Device::new("Desk", &Made::default()), Device::new("Phone", &Made::default()));
    desk.window.keep("d1", "Lantern Parade", &[0], None);
    desk.folder(folder);
    phone.folder(folder);
    assert!(library::load(phone.app(), "d1"));
    if edited {
        phone.app().builder.prefs.auto_save = false;
        phone.app().builder.deck.main.push(CardId(900_000_002));
        phone.app().builder.dirty = true;
    }
    later(1_000);
    let theirs = r#"{"siding":{"matchups":[{"name":"Theirs"}]}}"#;
    desk.window.keep("d1", "Lantern Parade", &[0, 1, 2], Some(theirs));
    sync::sync_now(desk.app());
    desk.rest();
    phone.ending.store(true, Ordering::SeqCst);
    sync::sync_now(phone.app());
    let until = Instant::now() + Duration::from_mins(1);
    while kept(&mut phone).iter().all(|(_, cards, _)| *cards != 3) {
        assert!(Instant::now() < until && sync::running(phone.app()), "it never came");
        std::thread::sleep(Duration::from_millis(2));
        sync::follow(phone.app());
    }
    assert!(sync::running(phone.app()));
    phone
}

/// Every deck kept, by its name: how many cards its Main Deck has, and whether it is the desk's plan it carries.
fn kept(device: &mut Device) -> Vec<(String, usize, bool)> {
    let all = neue_store::decks::all(device.app().library.as_ref().expect("a library")).expect("read");
    let planned = |deck: &StoredDeck| {
        let siding = deck_siding::read(deck.extended.as_ref());
        siding.matchups.iter().any(|m| m.name == "Theirs")
    };
    let mut all: Vec<_> = all.iter().map(|d| (d.entry.name.clone(), d.entry.deck.main.len(), planned(d))).collect();
    all.sort();
    all
}

/// `B330`: a deck that came while it is open is on the builder at once, before the sync it came with has ended, so an edit made
/// meanwhile is of the deck that came, its plans with it, and is never saved over it.
#[test]
fn an_edit_made_before_the_sync_has_ended_is_of_the_deck_that_came() {
    let folder = tempfile::tempdir().expect("a folder");
    let mut phone = held_as_it_came(folder.path(), false);
    let builder = &mut phone.app().builder;
    builder.deck.main.push(builder.deck.main[0]);
    builder.dirty = true;
    library::save_builder(phone.app()).expect("saved");
    assert_eq!(kept(&mut phone), [("Lantern Parade".to_string(), 4, true)]);
    phone.ending.store(false, Ordering::SeqCst);
    phone.rest();
    assert_eq!(
        kept(&mut phone),
        [("Lantern Parade".to_string(), 4, true)],
        "what the other device did is under the edit"
    );
}

/// `B330`: one that came under edits not saved yet is kept beside them, the person is told, and saving writes over neither.
#[test]
fn a_deck_that_came_under_edits_not_saved_is_kept_beside_them() {
    let folder = tempfile::tempdir().expect("a folder");
    let mut phone = held_as_it_came(folder.path(), true);
    library::save_builder(phone.app()).expect("saved");
    let both =
        [("Lantern Parade".to_string(), 2, false), ("Lantern Parade (from another device)".to_string(), 3, true)];
    assert_eq!(kept(&mut phone), both);
    phone.ending.store(false, Ordering::SeqCst);
    phone.rest();
    phone.window.settled();
    assert!(phone.window.mentions("Both are kept"), "{:?}", phone.window.said());
    for _ in 0..3 {
        later(1_000);
        sync::sync_now(phone.app());
        phone.rest();
    }
    assert_eq!(kept(&mut phone), both, "and no sync after makes another");
}

/// Decks each of `devices` has changed since they last agreed, one second after another in that order.
fn each_changes(devices: [&mut Device; 2], decks: &[&str]) {
    for (n, device) in devices.into_iter().enumerate() {
        later(1_000);
        for id in decks {
            device.window.keep(id, &format!("Lantern {id}"), &vec![n; n + 2], None);
            let library = device.app().library.as_ref().expect("a library");
            let mut stored = neue_store::decks::by_id(library, id).expect("read").expect("there");
            stored.entry.updated_at = now();
            neue_store::decks::put(library, &stored).expect("kept");
        }
    }
}

fn noted(device: &mut Device) -> Option<String> {
    let said = device.app().notes.said().map(|note| note.words().to_string());
    device.app().notes = neue_pages::shell::Notes::default();
    said
}

fn syncs(device: &mut Device) -> Option<String> {
    later(1_000);
    sync::sync_now(device.app());
    device.rest();
    noted(device)
}

/// B1724: one deck changed on two devices is there twice, and nobody was told. Each of the two says it once, whichever of them settled it, and
/// its press opens the one beside the deck; one's own version is a step of Undo where the deck is open. A third that has the deck says nothing.
#[test]
fn a_deck_changed_on_two_devices_is_said_once_on_each_and_its_press_opens_the_other() {
    let (yours, the_other) = ("yours", "the other");
    let says = |whose: &str, of: &str| {
        let deck = "Lantern d1";
        Some(format!(
            "\u{201c}{deck}\u{201d} was changed on two devices. Both are kept: {whose} is \u{201c}{deck} (from {of})\u{201d}.{}",
            if whose == yours { " Undo puts yours back here; the other is then under History." } else { "" }
        ))
    };
    for desk_is_later in [false, true] {
        let folder = tempfile::tempdir().expect("a folder");
        let [mut desk, mut phone, mut third] =
            ["Desk", "Phone", "Tablet"].map(|name| Device::new(name, &Made::default()));
        desk.window.keep("d1", "Lantern d1", &[0], None);
        for device in [&mut desk, &mut phone, &mut third] {
            device.folder(folder.path());
            assert!(library::load(device.app(), "d1"));
            assert_eq!(noted(device), None);
        }
        let both = if desk_is_later { [&mut phone, &mut desk] } else { [&mut desk, &mut phone] };
        each_changes(both, &["d1"]);
        for device in [&mut desk, &mut phone] {
            assert!(library::load(device.app(), "d1"));
        }
        // The desk is the first to sync, and so the phone settles it.
        assert_eq!(syncs(&mut desk), None);
        let lost = if desk_is_later { "Phone" } else { "Desk" };
        let (on_phone, on_desk) = if desk_is_later { (yours, the_other) } else { (the_other, yours) };
        assert_eq!(syncs(&mut phone), says(on_phone, lost));
        later(1_000);
        sync::sync_now(desk.app());
        desk.rest();
        let note = desk.app().notes.said().map(|note| note.words().to_string());
        assert_eq!(note, says(on_desk, lost));
        assert_eq!(syncs(&mut third), None);
        let (name, copy) = ("Lantern d1".to_string(), format!("Lantern d1 (from {lost})"));
        for device in [&mut desk, &mut phone, &mut third] {
            assert_eq!(device.names(), [name.clone(), copy.clone()]);
        }
        // On the one whose own was put beside, the newer stands on the builder, and Undo brings its own back into the same deck.
        let loser = if desk_is_later { &mut phone } else { &mut desk };
        // What came is among the deck's versions before Undo can take it away.
        let root = loser.app().folder.clone().expect("a folder");
        let held = library::versions(&root, "d1");
        assert!(held.iter().any(|version| version.main.len() == 3), "{held:?}");
        let builder = &mut loser.app().builder;
        assert_eq!((builder.deck.main.len(), builder.dirty, builder.history.can_undo()), (3, false, true));
        builder.undo();
        assert_eq!(
            (builder.deck.main.len(), builder.deck_id.as_deref(), builder.name.as_str()),
            (2, Some("d1"), &*name)
        );
        builder.redo();
        assert_eq!((builder.deck.main.len(), builder.deck_id.as_deref()), (3, Some("d1")));
        // The press.
        desk.window.settled();
        desk.window.click("shell:note");
        let builder = &desk.app().builder;
        assert_eq!((builder.name.as_str(), builder.deck.main.len()), (copy.as_str(), 2));
        // Said once: nothing more comes of it on any of them.
        let _ = noted(&mut desk);
        for _ in 0..2 {
            for device in [&mut desk, &mut phone, &mut third] {
                assert_eq!(syncs(device), None);
            }
        }
        // And a device that is new here meets both as they are.
        let mut new = Device::new("Laptop", &Made::default());
        new.folder(folder.path());
        assert_eq!((new.names().len(), noted(&mut new)), (2, None));
    }
}

/// Renamed on either device as well as changed, a deck is still known for the one it is, by its cards, and both names are said (critic A).
#[test]
fn a_deck_renamed_on_one_of_the_two_devices_is_known_on_both() {
    for (renames, desk_is_later) in [("Desk", false), ("Desk", true), ("Phone", false), ("Phone", true)] {
        let folder = tempfile::tempdir().expect("a folder");
        let [mut desk, mut phone, mut third] =
            ["Desk", "Phone", "Tablet"].map(|name| Device::new(name, &Made::default()));
        for id in ["d1", "d2"] {
            desk.window.keep(id, &format!("Lantern {id}"), &[0], None);
        }
        for device in [&mut desk, &mut phone, &mut third] {
            device.folder(folder.path());
        }
        let called = |device: &str| if device == renames { "River" } else { "Lantern d1" };
        let order = if desk_is_later { [("Phone", 2), ("Desk", 3)] } else { [("Desk", 3), ("Phone", 2)] };
        for (name, cards) in order {
            later(1_000);
            let device = if name == "Desk" { &mut desk } else { &mut phone };
            assert!(library::load(device.app(), "d1"));
            let builder = &mut device.app().builder;
            builder.deck.main = vec![builder.cards.cards()[cards].id; cards];
            (builder.name, builder.dirty) = (called(name).into(), true);
            library::save_builder(device.app()).expect("saved");
        }
        let [(lost, _), (won, _)] = order;
        let says = |whose: &str| {
            let (here, other) = (called(won), called(lost));
            format!(
                "\u{201c}{here}\u{201d} was changed on two devices. Both are kept: {whose} is \u{201c}{other} (from {lost})\u{201d}."
            )
        };
        let mut said = [Vec::new(), Vec::new(), Vec::new()];
        for _ in 0..3 {
            for (notes, device) in said.iter_mut().zip([&mut desk, &mut phone, &mut third]) {
                notes.extend(syncs(device));
            }
        }
        for (name, notes) in ["Desk", "Phone"].into_iter().zip(&said) {
            let [note] = &notes[..] else { panic!("{name}, {renames} renames, {lost} lost: {notes:?}") };
            assert!(note.starts_with(&says(if name == lost { "yours" } else { "the other" })), "{note}");
        }
        assert_eq!(said[2], Vec::<String>::new(), "{renames} renames, {lost} lost");
    }
}

/// Undo puts one's own version back on every device, and then the copy is one's own too: the other device's list is among the deck's versions on
/// each, and nothing more is said (B1724).
#[test]
fn undo_after_another_devices_version_came_loses_that_version_nowhere() {
    let folder = tempfile::tempdir().expect("a folder");
    let [mut desk, mut phone, mut third] = ["Desk", "Phone", "Tablet"].map(|name| Device::new(name, &Made::default()));
    desk.window.keep("d1", "Lantern d1", &[0], None);
    for device in [&mut desk, &mut phone, &mut third] {
        device.folder(folder.path());
    }
    each_changes([&mut desk, &mut phone], &["d1"]);
    assert!(library::load(desk.app(), "d1"));
    let _ = (syncs(&mut desk), syncs(&mut phone), syncs(&mut desk));
    assert_eq!(desk.app().builder.deck.main.len(), 3, "the phone's");
    desk.app().builder.undo();
    library::save_builder(desk.app()).expect("saved");
    for _ in 0..2 {
        for device in [&mut desk, &mut phone, &mut third] {
            assert_eq!(syncs(device), None);
        }
    }
    for device in [&mut desk, &mut phone, &mut third] {
        let all = neue_store::decks::all(device.app().library.as_ref().expect("a library")).expect("read");
        let mut all: Vec<_> = all.iter().map(|deck| (deck.entry.name.as_str(), deck.entry.deck.main.len())).collect();
        all.sort_unstable();
        assert_eq!(all, [("Lantern d1", 2), ("Lantern d1 (from Desk)", 2)]);
        let root = device.app().folder.clone().expect("a folder");
        assert!(library::versions(&root, "d1").iter().any(|version| version.main.len() == 3));
    }
}

/// The note stands for a while, and what it speaks of may change under it: after Undo its press opens the copy still, with what Undo brought back
/// saved as any edit is; and where the copy was deleted, it says so and leaves the builder as it is.
#[test]
fn the_press_of_that_note_says_what_is_so_when_it_is_pressed() {
    for deleted in [false, true] {
        let folder = tempfile::tempdir().expect("a folder");
        let (mut desk, mut phone) = (Device::new("Desk", &Made::default()), Device::new("Phone", &Made::default()));
        desk.window.keep("d1", "Lantern d1", &[0], None);
        desk.folder(folder.path());
        phone.folder(folder.path());
        each_changes([&mut desk, &mut phone], &["d1"]);
        assert!(library::load(desk.app(), "d1"));
        let _ = (syncs(&mut desk), syncs(&mut phone));
        sync::sync_now(desk.app());
        desk.rest();
        desk.app().builder.prefs.auto_save = true;
        desk.app().builder.undo();
        let all = neue_store::decks::all(desk.app().library.as_ref().expect("a library")).expect("read");
        let copy = all.iter().find(|deck| deck.entry.id != "d1").expect("a copy").entry.id.clone();
        if deleted {
            library::delete(desk.app(), &copy).expect("deleted");
        }
        desk.window.settled();
        desk.window.click("shell:note");
        let builder = &desk.app().builder;
        let stands = (builder.deck_id.as_deref(), builder.deck.main.len());
        assert_eq!(stands, if deleted { (Some("d1"), 2) } else { (Some(&*copy), 2) });
        if deleted {
            assert_eq!(noted(&mut desk).as_deref(), Some("That deck was deleted since. Decks shows those there are."));
        } else {
            let kept = neue_store::decks::by_id(desk.app().library.as_ref().expect("a library"), "d1").expect("read");
            assert_eq!(kept.map(|deck| deck.entry.deck.main.len()), Some(2), "one's own again");
        }
    }
}

/// Several at once are one note, which opens the decks.
#[test]
fn several_decks_changed_on_two_devices_are_one_note() {
    let folder = tempfile::tempdir().expect("a folder");
    let (mut desk, mut phone) = (Device::new("Desk", &Made::default()), Device::new("Phone", &Made::default()));
    for id in ["d1", "d2", "d3"] {
        desk.window.keep(id, &format!("Lantern {id}"), &[0], None);
    }
    desk.folder(folder.path());
    phone.folder(folder.path());
    each_changes([&mut desk, &mut phone], &["d1", "d3"]);
    assert_eq!(syncs(&mut desk), None);
    let said = "2 decks were changed on two devices. Both versions of each are kept, and one of the two is named for its device.";
    assert_eq!(syncs(&mut phone).as_deref(), Some(said));
    sync::sync_now(desk.app());
    desk.rest();
    assert_eq!(desk.app().notes.said().map(|note| note.words().to_string()).as_deref(), Some(said));
    desk.window.settled();
    desk.window.click("shell:note");
    desk.window.settled();
    assert!(desk.window.says("Lantern d3 (from Desk)"), "{:?}", desk.window.said());
}

/// What the last sync that did something did stays in Settings beside one that looked again and found nothing (B1724).
#[test]
fn what_a_sync_did_is_not_put_away_by_the_next_that_does_nothing() {
    let folder = tempfile::tempdir().expect("a folder");
    let mut desk = Device::new("Desk", &Made::default());
    desk.window.keep("d1", "Lantern Parade", &[0], None);
    desk.folder(folder.path());
    let status = desk.status();
    let sent = status
        .strip_prefix("Synced at 22:55: ")
        .and_then(|rest| rest.split_once(" sent."))
        .expect(&status)
        .0
        .to_string();
    later(60_000);
    let _ = syncs(&mut desk);
    let now = "Synced at 22:56, nothing changed.";
    assert_eq!(desk.status(), format!("{now} At 22:55: {sent} sent. No other device has synced here yet."));
}

/// The table's rulings, a world's file in the editor and the hands judged for a deck are read again when a sync puts others in
/// their place, so what is done here next is not written over them.
#[test]
fn a_page_that_is_open_goes_on_from_what_came() {
    let folder = tempfile::tempdir().expect("a folder");
    let (mut desk, mut phone) = (Device::new("Desk", &Made::default()), Device::new("Phone", &Made::default()));
    desk.window.keep("d1", "Lantern Parade", &[0, 1, 2], None);
    desk.app().with(|w: &mut Worlds, app| w.create(app, "Lanterns", None, "you"));
    let world = desk.app().held::<Worlds>().and_then(|w| w.open.clone()).expect("a world").id;
    desk.folder(folder.path());
    phone.folder(folder.path());
    let ruled = |device: &mut Device, text: &str| {
        later(1_000);
        device.app().with(|duels: &mut Duels, _| {
            duels.clock = now;
            duels.keep_ruling(None, None, text).expect("kept");
        });
    };
    let at = |device: &Device, file: &str| device.window.dir.path().join("data").join(file);
    phone.app().with(|_: &mut Duels, _| ());
    let readme = format!("world/{world}/files/README.md");
    phone.app().with(|w: &mut Worlds, app| {
        w.open_world(app, &world);
        w.show_file(Some("README.md".into()));
    });
    assert!(phone.app().held::<Worlds>().is_some_and(|w| w.editor_text.contains("Lanterns")));
    phone.app().with(|s: &mut Shootouts, app| s.prepare(app, Some("d1".into()), None));

    ruled(&mut desk, "The desk's");
    std::fs::write(at(&desk, &readme), "The desk's words").expect("written");
    let hands = neue_core::shootout::store::shootout_paths::file("d1", None);
    std::fs::create_dir_all(at(&desk, &hands).parent().expect("its folder")).expect("made");
    std::fs::write(at(&desk, &hands), r#"{"deck":"d1","trials":[{"id":"desk-1","stratum":"GAME1_FIRST"}]}"#)
        .expect("written");
    for device in [&mut desk, &mut phone] {
        sync::sync_now(device.app());
        device.rest();
    }
    let kept = |file: &str| std::fs::read_to_string(at(&phone, file)).expect("there");
    assert_eq!((kept(&readme).as_str(), kept(&hands).contains("desk-1")), ("The desk's words", true));
    assert_eq!(phone.app().held::<Worlds>().expect("open").editor_text, "The desk's words");
    let log = phone.app().held::<Shootouts>().and_then(|s| s.log.clone()).expect("a log");
    assert_eq!(log.trials.iter().map(|t| t.id.as_str()).collect::<Vec<_>>(), ["desk-1"]);
    ruled(&mut phone, "The phone's");
    let rulings = std::fs::read_to_string(at(&phone, "duel/rulings.json")).expect("there");
    assert!(rulings.contains("The desk's") && rulings.contains("The phone's"), "{rulings}");
    // Words being typed are the person's, and stay.
    phone.app().with(|w: &mut Worlds, _| w.person_edited("Half a line".into()));
    std::fs::write(at(&desk, &readme), "Later words").expect("written");
    for device in [&mut desk, &mut phone] {
        sync::sync_now(device.app());
        device.rest();
    }
    assert_eq!(phone.app().held::<Worlds>().expect("open").editor_text, "Half a line");
}

/// A place that ends the thread that looks at it.
struct Falls;

impl SyncStore for Falls {
    fn label(&self) -> String {
        "it falls".into()
    }
    fn list(&self, _: &str) -> Result<Vec<String>, SyncError> {
        panic!("a made-up fault");
    }
    fn read(&self, _: &str) -> Result<Option<Vec<u8>>, SyncError> {
        Ok(None)
    }
    fn write(&self, _: &str, _: &[u8]) -> Result<(), SyncError> {
        Ok(())
    }
    fn delete(&self, _: &str) -> Result<(), SyncError> {
        Ok(())
    }
}

/// The set that lies in the shared folder, chosen itself: this device stays in it where an older app makes a second one inside (LATER 66).
#[test]
fn another_devices_second_set_takes_nobody_out_of_the_first() {
    let folder = tempfile::tempdir().expect("a folder");
    let mut desk = Device::new("Desk", &Made::default());
    desk.folder(folder.path());
    let set = folder.path().join("NeueMasterTool");
    desk.folder(&set);
    assert!(!desk.status().contains("two"), "{}", desk.status());
    let inner = set.join("NeueMasterTool/devices");
    // An older app's, made in a folder of its own and put there.
    let elsewhere = tempfile::tempdir_in(folder.path()).expect("a folder");
    Device::new("Old", &Made::default()).folder(elsewhere.path());
    std::fs::rename(elsewhere.path().join("NeueMasterTool"), set.join("NeueMasterTool")).expect("put there");
    let blobs = || std::fs::read_dir(set.join("blobs")).expect("there").count();
    let was = blobs();
    desk.window.keep("d1", "Lantern Parade", &[0], None);
    sync::sync_now(desk.app());
    desk.rest();
    assert!(desk.status().starts_with("Synced at"), "{}", desk.status());
    assert!(blobs() > was, "what is saved goes where it went");
    assert_eq!(std::fs::read_dir(&inner).expect("there").count(), 1);
    // And it is said, whichever of the two a device is in, until there is one.
    let told = |this: &str, other: &str| {
        format!(
            "There are two NeueMasterTool folders there, one inside the other. This device uses the {this} one and doesn't meet devices \
             that use the {other} one. To bring them together, choose the folder around both on every device."
        )
    };
    assert!(desk.status().contains(&told("outer", "inner")), "{}", desk.status());
    let mut new = Device::new("New", &Made::default());
    new.folder(&set);
    assert!(new.status().contains(&told("inner", "outer")), "{}", new.status());
    std::fs::remove_dir_all(set.join("NeueMasterTool")).expect("gone");
    sync::sync_now(desk.app());
    desk.rest();
    assert!(!desk.status().contains("two"), "{}", desk.status());
}

#[test]
fn a_sync_that_falls_over_is_said_and_the_next_goes() {
    let folder = tempfile::tempdir().expect("a folder");
    let mut desk = Device::new("Desk", &Made::default());
    desk.folder(Path::new("falls"));
    assert_eq!(desk.status(), "Sync could not finish. Try again.");
    desk.folder(folder.path());
    assert!(desk.status().starts_with("Synced at"), "{}", desk.status());
    // One the person asked for says what went wrong wherever they are.
    let gone = folder.path().join("gone");
    desk.folder(&gone);
    desk.window.settled();
    assert!(desk.window.said().iter().any(|said| said.starts_with("The sync folder is not there any more.")));
}

#[test]
fn a_server_with_no_password_here_is_not_set_up() {
    let made = Made::default();
    let mut desk = Device::new("Desk", &made);
    desk.app().update_settings(|settings| {
        (settings.sync.service, settings.sync.webdav_url) = ("webdav".into(), "https://dav.example/".into());
    });
    desk.reached(false);
    sync::sync_now(desk.app());
    desk.rest();
    assert_eq!((desk.status().as_str(), desk.asked()), ("Not set up yet.", 0));
    assert!(!sync::on(desk.app()) && sync::wait(desk.app()).is_none());
    let root = desk.app().folder.clone().expect("a folder");
    Secrets::new(root, None).put("sync:webdav", WORD).expect("kept");
    desk.reached(false);
    desk.rest();
    assert!(sync::on(desk.app()) && desk.asked() > 0);
    desk.app().update_settings(|settings| settings.sync.webdav_url = String::new());
    assert!(!sync::on(desk.app()), "nor with no address");
    desk.app().update_settings(|settings| settings.sync.service = "folder".into());
    assert!(!sync::on(desk.app()) && desk.status() == "Not set up yet.", "nor with no folder");
}

#[test]
fn by_itself_turned_off_it_goes_only_when_asked() {
    let folder = tempfile::tempdir().expect("a folder");
    let mut desk = Device::new("Desk", &Made::default());
    desk.app().update_settings(|settings| settings.sync.auto = false);
    desk.folder(folder.path());
    desk.window.keep("d1", "Lantern Parade", &[0], None);
    for _ in 0..4 {
        later(200_000);
        sync::follow(desk.app());
        assert!(!sync::running(desk.app()));
    }
    let mut phone = Device::new("Phone", &Made::default());
    phone.folder(folder.path());
    assert!(phone.names().is_empty());
    sync::sync_now(desk.app());
    desk.rest();
    sync::sync_now(phone.app());
    phone.rest();
    assert_eq!(phone.names(), ["Lantern Parade"]);
    // Turned on again it goes at once, as it does as the app opens (B360).
    desk.window.keep("d2", "Lantern Choir", &[0], None);
    later(10_000);
    sync::follow(desk.app());
    assert!(!sync::running(desk.app()));
    desk.app().update_settings(|settings| settings.sync.auto = true);
    sync::follow(desk.app());
    assert!(sync::running(desk.app()), "at once");
    desk.rest();
    sync::sync_now(phone.app());
    phone.rest();
    assert_eq!(phone.names().len(), 2);
    sync::turn_off(desk.app());
    assert_eq!((desk.status(), sync::wait(desk.app())), ("Off.".into(), None));
}

// ---- its settings ----------------------------------------------------------------------------------------------------

const URL: &str = "settings:sync:url";
const USER: &str = "settings:sync:user";
const PASSWORD: &str = "settings:sync:word";
const CONNECT: &str = "settings:sync:connect";

impl Device {
    /// Settings turned to Device sync.
    fn settings(&mut self) {
        self.window.go(PageId::Settings);
        self.topic(3, SettingsTopic::Sync);
    }

    fn topic(&mut self, family: usize, topic: SettingsTopic) {
        self.window.click(&format!("settings:family:{family}"));
        let place = SettingsTopic::ENTRIES.iter().position(|t| *t == topic).expect("a topic");
        self.window.click(&format!("settings:topic:{place}"));
    }

    /// The place `at` among the choices pressed.
    fn place(&mut self, at: usize) {
        self.window.click(&format!("settings:sync:place:{at}"));
    }

    fn write(&mut self, field: &str, words: &str) {
        self.window.click(field);
        self.window.typed(words);
    }

    /// What the threads end with, seen.
    fn seen(&mut self) {
        self.rest();
        self.window.settled();
    }
}

/// `B329`: a stroke typed in an address is a stroke, and a field let go of has no keys.
#[test]
fn an_address_is_typed_with_its_strokes() {
    let mut desk = Device::new("Desk", &Made::default());
    desk.settings();
    desk.place(2);
    desk.write(URL, "https://cloud.example.com/dav");
    let field = |d: &Device| d.window.hands.shell.field(&d.window.hands.app).map(str::to_string);
    assert_eq!(field(&desk).as_deref(), Some("https://cloud.example.com/dav"));
    let hands = &mut desk.window.hands;
    assert!(hands.shell.let_go_of_field(&mut hands.app));
    assert_eq!(field(&desk), None, "as the soft keyboard is put away");
}

#[test]
fn a_folder_is_chosen_from_its_settings_and_let_go_of() {
    // As long as a person's own may be, and as a Mac's scratch folders are: Change stands beside it all the same.
    let long = format!("{}-", "a synced folder ".repeat(6));
    let folder = tempfile::Builder::new().prefix(&long).tempdir().expect("a folder");
    let mut desk = Device::new("Desk", &Made::default());
    desk.settings();
    assert!(!desk.window.has("settings:sync:now"), "nothing more is asked while it is off");
    desk.place(1);
    assert_eq!(desk.app().settings().sync.service, sync::OFF, "looking at a place is not choosing it");
    assert_eq!(desk.window.why_not("settings:sync:now").as_deref(), Some("Choose where to sync first"));
    assert!(desk.window.says("Off."));
    desk.window.click("settings:sync:folder");
    assert_eq!(std::mem::take(&mut desk.app().asked), [Ask::ChooseFolder]);
    let path = folder.path().to_str().expect("its name").to_string();
    sync::folder_chosen(desk.app(), &path);
    desk.seen();
    assert!(desk.window.says(&format!("~{path}")) && desk.window.says("Change"), "{:?}", desk.window.said());
    assert!(desk.window.said().iter().any(|said| said.starts_with("Synced at 22:55")));
    // Its name, which the others are told at the next sync.
    desk.write("settings:sync:name", &format!(" Reed {}", "x".repeat(60)));
    assert!(desk.window.has("settings:sync:rename"));
    desk.window.key("enter");
    let name = desk.app().settings().sync.device_name.clone();
    assert_eq!(name, format!("Reed {}", "x".repeat(34)), "forty letters, and no spaces round them");
    assert!(!desk.window.has("settings:sync:rename"));
    desk.place(2);
    assert!(desk.window.says("Connect") && !desk.window.says("Connect again"), "a folder is no server");
    desk.place(1);
    // By itself, off and on.
    desk.window.click("settings:sync:auto:off");
    assert!(!desk.app().settings().sync.auto);
    desk.window.click("settings:sync:auto:on");
    assert!(desk.app().settings().sync.auto);
    desk.held.store(true, Ordering::SeqCst);
    desk.window.click("settings:sync:now");
    assert!(sync::running(desk.app()));
    desk.held.store(false, Ordering::SeqCst);
    desk.seen();
    desk.place(0);
    assert!(desk.app().settings().sync.service == sync::OFF && !desk.window.has("settings:sync:now"));
}

#[test]
fn a_server_is_signed_in_to_from_its_settings_and_its_password_is_never_shown() {
    let made = Made::default();
    let mut desk = Device::new("Desk", &made);
    desk.settings();
    desk.place(2);
    assert_eq!(desk.window.why_not(CONNECT).as_deref(), Some("Fill in the address, user name and password"));
    // A preset fills the address in, and Tab goes on from field to field and back.
    desk.window.click("settings:sync:preset:3");
    assert!(desk.window.says("https://webdav.pcloud.com/"));
    desk.window.click(URL);
    desk.window.hands.dispatch(Input::Key("a", true, false, false));
    desk.window.key("backspace");
    desk.window.typed("https://dav.example/files/");
    desk.window.key("tab");
    desk.window.typed("rowan");
    desk.window.key("tab");
    desk.window.typed(WORD);
    let dots = "\u{2022}".repeat(WORD.len());
    let shown = |desk: &Device| {
        let all = desk.window.hands.page.readings();
        assert!(all.iter().all(|r| !r.value.contains(WORD)), "the password is read out");
        all.iter().any(|r| r.value == dots)
    };
    assert!(shown(&desk) && desk.window.hides(), "nothing learns or logs what is typed");
    desk.window.hands.dispatch(Input::Key("tab", false, true, false));
    assert!(!desk.window.hides());
    desk.window.typed("an");
    assert!(desk.window.says("rowanan"));
    desk.window.key("backspace");
    desk.window.key("backspace");
    desk.window.click(URL);
    desk.window.hands.dispatch(Input::Key("a", true, false, false));
    desk.window.key("backspace");
    assert_eq!(desk.window.why_not(CONNECT).as_deref(), Some("Fill in the address, user name and password"));
    desk.window.typed("https://dav.example/files/");
    assert_eq!(desk.window.why_not(CONNECT), None);
    // Refused, it says why, and what was typed stays to be mended.
    made.0.lock().expect("kept").refuses = true;
    desk.window.click(CONNECT);
    assert_eq!(desk.window.why_not(CONNECT).as_deref(), Some("Connecting"));
    desk.seen();
    assert!(desk.window.said().iter().any(|said| said.starts_with("The server refused the sign-in.")));
    assert!(shown(&desk) && desk.app().settings().sync.service == sync::OFF);
    made.0.lock().expect("kept").refuses = false;
    desk.window.click(CONNECT);
    assert!(!desk.window.said().iter().any(|said| said.starts_with("The server refused")), "it is being tried again");
    desk.seen();
    assert!(desk.window.says("Connected as rowan.") && desk.window.says("Password kept"), "{:?}", desk.window.said());
    assert!(!shown(&desk), "and is no longer the page's to hold");
    // What was being typed goes with its topic.
    desk.write(PASSWORD, "half of one");
    desk.window.holds_a_key(PASSWORD, "half of one");
    desk.topic(3, SettingsTopic::Backups);
    desk.topic(3, SettingsTopic::Sync);
    assert!(desk.window.says("Password kept"));
    desk.write(USER, "x");
    desk.place(1);
    desk.place(2);
    assert!(desk.window.says("rowan"), "and with its place");
}

#[test]
fn google_drive_says_that_this_build_has_none_and_is_signed_in_to_where_it_is_here() {
    let made = Made::default();
    let mut desk = Device::new("Desk", &made);
    desk.settings();
    assert_eq!(
        desk.window.why_not("settings:sync:place:3").as_deref(),
        Some("This build cannot sign in to Google Drive. A folder or WebDAV syncs.")
    );
    desk.app().update_settings(|settings| settings.sync.service = "gdrive".into());
    desk.window.settled();
    assert!(desk.window.says("This build cannot sign in to Google Drive. A folder or WebDAV syncs."));
    assert!(!desk.window.has("settings:sync:in"));
    desk.app().update_settings(|settings| settings.sync.service = "off".into());

    desk.reached(true);
    desk.window.settled();
    desk.place(3);
    desk.window.click("settings:sync:in");
    assert_eq!(desk.window.why_not("settings:sync:in").as_deref(), Some("Signing in"));
    assert_eq!(desk.window.why_not("settings:sync:finish").as_deref(), Some("Paste the address first"));
    let said = "That address has no sign-in in it. It starts with http://localhost:53682/?state=";
    desk.write("settings:sync:address", "http://localhost:53682/");
    desk.window.click("settings:sync:finish");
    assert!(desk.window.says(said));
    desk.write("settings:sync:address", &format!("?state={}&code=c", "r".repeat(24)));
    assert!(!desk.window.says(said));
    // The browser's page is asked for by the thread, which may still be on its way there.
    let until = Instant::now() + Duration::from_secs(20);
    while sync::signing_in(desk.app()) && Instant::now() < until {
        desk.window.key("enter");
        sync::follow(desk.app());
    }
    desk.seen();
    assert!(desk.window.says("Signed in as rowan@example.com"), "{:?}", desk.window.said());
    desk.window.click("settings:sync:out");
    assert!(desk.window.says("Off."));
}

#[test]
fn a_finger_turns_it_on_and_off_by_its_whole_row() {
    let mut phone = Device::new("Phone", &Made::default());
    phone.window = {
        let mut window = Window::bare(Form::Phone { tall: true }, (1080, 2400), 2.625);
        window.hands.app.device = "Phone".into();
        window
    };
    phone.reached(false);
    phone.window.go(PageId::Settings);
    phone.window.click("settings:topics");
    phone.topic(3, SettingsTopic::Sync);
    phone.place(1);
    phone.window.tap("settings:sync:auto:");
    assert!(!phone.app().settings().sync.auto);
    phone.window.tap("settings:sync:auto:");
    assert!(phone.app().settings().sync.auto);
}

/// A synced folder may hold anything: another device's list made bad, and thousands of files that are nobody's. The sync ends
/// and says how it went, the decks here are here, and nothing is written outside the folder.
#[test]
fn a_folder_of_broken_and_strange_files_ends_no_sync_badly() {
    let around = tempfile::tempdir().expect("a folder");
    let folder = around.path().join("synced");
    std::fs::create_dir(&folder).expect("the folder");
    let mut desk = Device::new("Desk", &Made::default());
    desk.window.keep("d1", "Lantern Parade", &[0, 0, 1], None);
    desk.folder(&folder);
    let place = folder.join(ROOT);
    let devices = place.join("devices");
    let written = std::fs::read_dir(&devices).expect("the devices").next().expect("one").expect("its file").path();
    let good = std::fs::read_to_string(&written).expect("its words");
    for n in 0..3_000 {
        std::fs::write(place.join("blobs").join(format!("{n:064x}")), b"nobody's").expect("a strange one");
    }
    let mut dice = Dice(hurt::seed());
    for n in 0..hurt::cases(40) {
        let bad = hurt::spoilt(&mut dice, std::slice::from_ref(&good));
        // As it was when it is read again: one that was bad stops nothing after it.
        std::fs::write(&written, if n % 8 == 0 { &good } else { &bad }).expect("another device's list");
        let mut phone = Device::new("Phone", &Made::default());
        phone.window.keep("d2", "Second", &[2], None);
        let begun = Instant::now();
        phone.folder(&folder);
        let status = phone.status();
        assert!(begun.elapsed() < Duration::from_secs(10), "{n} took {:?}: {status}", begun.elapsed());
        assert!(!status.is_empty() && status.len() < 500, "{n}: {status}");
        assert!(phone.names().contains(&"Second".to_string()), "{n}: {status} {:?}", phone.names());
        let read = phone.names().contains(&"Lantern Parade".to_string());
        assert!(read || n % 8 != 0, "{n}: {status}: a good one is read whole after a bad one");
    }
    let beside: Vec<_> = std::fs::read_dir(around.path()).expect("beside").flatten().map(|e| e.file_name()).collect();
    assert_eq!(beside, ["synced"]);
}

/// What stops a sync is said in a system's plain words, never as the program writes an error down (B1010).
#[test]
fn a_full_disk_is_said_in_words() {
    let folder = tempfile::tempdir().expect("a folder");
    let made = Made::default();
    let mut phone = Device::new("Phone", &made);
    phone.window.keep("d1", "Lantern Parade", &vec![0; 5_000], None);
    phone.folder(folder.path());
    let mut desk = Device::new("Desk", &made);
    let library = desk.app().library.as_ref().expect("a library");
    // The library may grow no more, as on a disk with no room.
    let pages: i64 = library.query_row("PRAGMA page_count", [], |row| row.get(0)).expect("counted");
    library.query_row(&format!("PRAGMA max_page_count = {pages}"), [], |_| Ok(())).expect("held");
    desk.folder(folder.path());
    assert_eq!(desk.status(), "What came could not be saved on this device: database or disk is full");
}
