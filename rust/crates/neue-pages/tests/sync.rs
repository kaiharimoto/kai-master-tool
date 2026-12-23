//! Sync as the app runs it (`sync/centre.rs`): when it goes, that nothing else waits for it, and what is said of it, over a
//! folder, a made-up `WebDAV` server and a made-up Google Drive that does wrong what it is told to.

mod common;

use std::cell::Cell;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::window::Window;
use neue_core::settings::settings_catalog::SettingsTopic;
use neue_core::sync::http::{Answer, Http, Request, Unreached};
use neue_core::sync::sync::{SyncError, SyncStore};
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::menus::Ask;
use neue_pages::shell::{App, PageId};
use neue_pages::sync::{self, Drive, Ways};
use neue_store::folder_place::FolderPlace;
use neue_store::secrets::Secrets;

const FIRST: i64 = 1_797_893_759_000;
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
struct Kept {
    files: BTreeMap<String, Vec<u8>>,
    asked: Vec<String>,
    down: bool,
    refuses: bool,
    /// Drive's: how often a new token was asked for, and whether the old ones are let go of.
    tokens: u32,
    signed_out: bool,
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
        let say = |status, body: &[u8]| Ok(Answer { status, body: body.to_vec() });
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
                let list = list.concat();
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
        let say = |status, body: String| Ok(Answer { status, body: body.into_bytes() });
        if request.url == "https://oauth2.googleapis.com/token" {
            if kept.signed_out {
                return say(400, r#"{"error":"invalid_grant"}"#.into());
            }
            kept.tokens += 1;
            let n = kept.tokens;
            return say(200, format!(r#"{{"access_token":"access-{n}","refresh_token":"refresh","expires_in":3600}}"#));
        }
        let url = request.url.strip_prefix("https://www.googleapis.com").ok_or(Unreached)?;
        if url.contains("/about?") {
            return say(200, r#"{"user":{"emailAddress":"rowan@example.com"}}"#.into());
        }
        let sum = |bytes: &[u8]| neue_core::sync::sha256::hex(bytes)[..32].to_string();
        match request.method {
            "GET" if url.contains("alt=media") => {
                let id = url.rsplit('/').next().and_then(|rest| rest.split('?').next()).unwrap_or_default();
                let file = kept.files.iter().find(|(name, _)| sum(name.as_bytes()) == id);
                file.map_or_else(
                    || say(404, String::new()),
                    |(_, bytes)| Ok(Answer { status: 200, body: bytes.clone() }),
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
}

struct Slow(FolderPlace, Arc<AtomicBool>);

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
        self.0.write(name, bytes)
    }
    fn delete(&self, name: &str) -> Result<(), SyncError> {
        self.0.delete(name)
    }
}

impl Ways for Test {
    fn folder(&self, folder: &str) -> Result<Box<dyn SyncStore>, SyncError> {
        Ok(Box::new(Slow(FolderPlace::new(Path::new(folder)), Arc::clone(&self.held))))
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
    fn come_back(&self, _page: &str, stopped: &dyn Fn() -> bool) -> Result<String, SyncError> {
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
}

struct Device {
    window: Window,
    made: Made,
    back: Arc<Mutex<Option<String>>>,
    held: Arc<AtomicBool>,
}

impl Device {
    fn new(name: &str, made: &Made) -> Self {
        let mut window = Window::bare(Form::Desk, (1280, 800), 1.0);
        window.hands.app.device = name.into();
        window.hands.app.zone = |_| 0;
        window.hands.app.version = "0.4.0".into();
        let (back, held) = (Arc::default(), Arc::default());
        let mut device = Device { window, made: made.clone(), back, held };
        sync::timed(device.app(), now);
        device.reached(false);
        device
    }

    fn app(&mut self) -> &mut App {
        &mut self.window.hands.app
    }

    fn reached(&mut self, drive: bool) {
        let ways = Test { made: self.made.clone(), drive, back: Arc::clone(&self.back), held: Arc::clone(&self.held) };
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

    fn folder(&mut self, folder: &Path) {
        sync::folder_chosen(self.app(), folder.to_str().expect("its name"));
        self.rest();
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
    assert!(phone.status().contains("1 received") && phone.status().ends_with(" With Desk."), "{}", phone.status());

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
    sync::follow(phone.app());
    assert!(sync::running(phone.app()));
    assert_eq!(phone.status(), "Syncing\u{2026}");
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
        let library = app.library.as_ref().expect("a library");
        neue_store::prefs::save_neue_ui(library, app.settings()).expect("kept");
        sync::follow(app);
        later(2_000);
        sync::follow(app);
        sync::running(app)
    };
    assert!(!keep(desk.app(), |settings| settings.pool_width += 40.0), "a pane made wider is this device's own");
    assert!(keep(desk.app(), |settings| settings.auto_save_on = !settings.auto_save_on), "a setting that travels goes");
    desk.rest();
}

#[test]
fn nothing_the_person_does_waits_for_it() {
    let folder = tempfile::tempdir().expect("a folder");
    let mut desk = Device::new("Desk", &Made::default());
    desk.held.store(true, Ordering::SeqCst);
    sync::folder_chosen(desk.app(), folder.path().to_str().expect("its name"));
    let began = Instant::now();
    for _ in 0..100 {
        sync::follow(desk.app());
    }
    assert!(sync::running(desk.app()) && began.elapsed() < Duration::from_secs(5), "{:?}", began.elapsed());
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

#[test]
fn google_drive_is_signed_in_to_in_the_browser_and_looked_at_cheaply() {
    let made = Made::default();
    let mut desk = Device::new("Desk", &made);
    assert!(!sync::has_drive(desk.app()));
    sync::sign_in(desk.app(), None);
    assert!(!sync::signing_in(desk.app()), "a build with no registration signs in to nothing");
    desk.reached(true);
    let state = "r".repeat(24);
    let begin = |desk: &mut Device| {
        sync::sign_in(desk.app(), None);
        let until = Instant::now() + Duration::from_secs(20);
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
    // A token that ran out is asked for again, once; and a device signed out is told to sign in.
    later(3_600_000);
    sync::sync_now(desk.app());
    desk.rest();
    assert_eq!(made.0.lock().expect("kept").tokens, 2);
    later(3_600_000);
    made.0.lock().expect("kept").signed_out = true;
    sync::sync_now(desk.app());
    desk.rest();
    assert!(desk.status().contains("signed this device out"), "{}", desk.status());
    sync::sign_out(desk.app());
    assert_eq!((desk.status(), &*desk.app().settings().sync.account), ("Off.".into(), ""));
    let root = desk.app().folder.clone().expect("a folder");
    assert_eq!(Secrets::new(root, None).get("sync:gdrive"), None);
}

#[test]
fn what_is_said_of_a_guide_is_what_another_device_has() {
    let folder = tempfile::tempdir().expect("a folder");
    let (mut desk, mut phone) = (Device::new("Desk", &Made::default()), Device::new("Phone", &Made::default()));
    let said = |device: &mut Device| sync::guide_status(device.app(), "d1");
    assert_eq!(said(&mut desk), "On this device. Connect both devices in Settings \u{203a} Sync.");
    let root = desk.app().folder.clone().expect("a folder");
    root.create_dir("ai/guides").expect("made");
    root.write("ai/guides/d1.book.json", br#"{"deckId":"d1","title":"A guide"}"#).expect("written");
    desk.folder(folder.path());
    assert_eq!(said(&mut desk), "Synced at 22:55. Waiting for another device.");
    phone.folder(folder.path());
    assert_eq!(said(&mut phone), "Matched Desk at 22:55.");
    sync::sync_now(desk.app());
    desk.rest();
    assert_eq!(said(&mut desk), "Matched Phone at 22:55.");
    assert_eq!(
        sync::guide_status(desk.app(), "other"),
        "Checked at 22:55. No guide for this deck on the connected devices."
    );
    sync::book_changed(desk.app());
    assert_eq!(said(&mut desk), "Saved here. Waiting to sync\u{2026}");
    assert!(sync::guide_recoveries(desk.app(), "d1").is_empty());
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

#[test]
fn a_folder_is_chosen_from_its_settings_and_let_go_of() {
    let folder = tempfile::tempdir().expect("a folder");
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
    // By itself, off and on.
    desk.window.click("settings:sync:auto:off");
    assert!(!desk.app().settings().sync.auto);
    desk.window.click("settings:sync:auto:on");
    assert!(desk.app().settings().sync.auto);
    desk.window.click("settings:sync:now");
    assert!(sync::running(desk.app()));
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
    for _ in 0..30 {
        desk.window.key("backspace");
    }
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
    assert!(shown(&desk));
    desk.window.hands.dispatch(Input::Key("tab", false, true, false));
    desk.window.typed("an");
    assert!(desk.window.says("rowanan"));
    desk.window.key("backspace");
    desk.window.key("backspace");
    // Refused, it says why, and what was typed stays to be mended.
    made.0.lock().expect("kept").refuses = true;
    desk.window.click(CONNECT);
    assert_eq!(desk.window.why_not(CONNECT).as_deref(), Some("Connecting"));
    desk.seen();
    assert!(desk.window.said().iter().any(|said| said.starts_with("The server refused the sign-in.")));
    assert!(shown(&desk) && desk.app().settings().sync.service == sync::OFF);
    made.0.lock().expect("kept").refuses = false;
    desk.window.click(CONNECT);
    desk.seen();
    assert!(desk.window.says("Connected as rowan.") && desk.window.says("Password kept"), "{:?}", desk.window.said());
    assert!(!shown(&desk), "and is no longer the page's to hold");
    // What was being typed goes with its topic.
    desk.write(PASSWORD, "half of one");
    desk.topic(3, SettingsTopic::Backups);
    desk.topic(3, SettingsTopic::Sync);
    assert!(desk.window.says("Password kept"));
    desk.write(USER, "x");
    desk.place(1);
    desk.place(2);
    assert!(desk.window.says("rowan"), "and with its place");
}

#[test]
fn google_drive_says_that_it_comes_and_is_signed_in_to_where_it_is_here() {
    let made = Made::default();
    let mut desk = Device::new("Desk", &made);
    desk.settings();
    assert_eq!(desk.window.why_not("settings:sync:place:3").as_deref(), Some("Not in this version yet"));
    desk.app().update_settings(|settings| settings.sync.service = "gdrive".into());
    desk.window.settled();
    assert!(desk.window.says("It comes with the finished app. A folder or WebDAV syncs now."));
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
