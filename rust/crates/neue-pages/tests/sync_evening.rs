//! An evening of three devices that sync over a bad line, by both wires: a server of one's own (`WebDAV`) and Google Drive. Decks, webs, events,
//! games and Ai's memory are made on each at random while one answer in five is lost before or after what it asked for was done, comes twice, late,
//! cut in its middle on the way up or down, or is somebody else's page, and a device is put down and ended in the middle of a sync. Once the line is good again every device has all of it, once, and the same.
//!
//! A longer one: `NEUE_EVENINGS=100 cargo test -p neue-pages --test sync_evening`.

use neue_pages_common as common;

use std::cell::Cell;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use common::window::Window;
use neue_core::stored::generated::{PrepEvent, TestGame};
use neue_core::sync::http::{Answer, Http, Request, Unreached};
use neue_core::sync::sha256;
use neue_core::sync::sync::{SyncError, SyncStore};
use neue_pages::builder::Form;
use neue_pages::prep::Prep;
use neue_pages::reader::shelf;
use neue_pages::shell::App;
use neue_pages::sync::{self, Drive};
use neue_pages::webs::Webs;
use neue_store::secrets::Secrets;
use neue_store::{decks, prefs};

const MEMORY: &str = "MEMORY.md";
/// How many of a hundred answers go wrong while the line is bad.
const BAD: usize = 20;

thread_local! {
    static NOW: Cell<i64> = const { Cell::new(0) };
}

/// The evening's own clock: a wait of some minutes takes no time here.
fn now() -> i64 {
    NOW.get()
}

/// Numbers that are the same for the same seed.
struct Dice(u64);

impl Dice {
    fn of(seed: u64) -> Self {
        Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    fn up_to(&mut self, most: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 >> 20).expect("a number") % most.max(1)
    }
}

// ---- the two services, and the line to them ------------------------------------------------------------------------------------------

/// A file of Drive's, which lets two have one name.
struct Held {
    id: String,
    name: String,
    bytes: Vec<u8>,
    changed: u64,
}

struct Service {
    /// The server's, by their paths.
    files: BTreeMap<String, Vec<u8>>,
    /// Drive's.
    held: Vec<Held>,
    asked: u64,
    dice: Dice,
    bad: usize,
    went_wrong: usize,
}

#[derive(Clone)]
struct Line(Arc<Mutex<Service>>);

fn say(status: i32, body: impl Into<Vec<u8>>) -> Answer {
    Answer { status, body: body.into(), retry_after: None, on: None }
}

impl Service {
    fn does(&mut self, request: &Request) -> Answer {
        self.asked += 1;
        match request.url.strip_prefix("https://dav.example") {
            Some(path) => self.a_server(request, path.to_string()),
            None => self.drive(request),
        }
    }

    fn a_server(&mut self, request: &Request, path: String) -> Answer {
        match request.method {
            "MKCOL" => say(201, ""),
            "PUT" => say(if self.files.insert(path, request.body.clone()).is_some() { 204 } else { 201 }, ""),
            "DELETE" => say(if self.files.remove(&path).is_some() { 204 } else { 404 }, ""),
            "PROPFIND" => {
                let inside = self.files.iter().filter(|(name, _)| name.starts_with(&path));
                let of = |(name, file): (&String, &Vec<u8>)| {
                    format!("<d:href>{name}</d:href><d:getcontentlength>{}</d:getcontentlength>", file.len())
                };
                let list: Vec<String> = inside.map(of).collect();
                say(207, format!("<d:multistatus>{}</d:multistatus>", list.concat()))
            }
            _ => self.files.get(&path).map_or_else(|| say(404, ""), |file| say(200, file.clone())),
        }
    }

    fn drive(&mut self, request: &Request) -> Answer {
        let (url, now) = (request.url.as_str(), self.asked);
        if url.contains("oauth2.googleapis.com") {
            return say(
                200,
                format!(r#"{{"access_token":"access-{now}","refresh_token":"refresh","expires_in":3600}}"#),
            );
        }
        if url.contains("/about?") {
            return say(200, r#"{"user":{"emailAddress":"rowan@example.com"}}"#);
        }
        let id = url.rsplit('/').next().and_then(|rest| rest.split('?').next()).unwrap_or_default();
        let at = self.held.iter().position(|file| file.id == id);
        match (request.method, at) {
            ("GET", _) if !url.contains("alt=media") => {
                let devices = url.contains("devices");
                let of = |file: &Held| {
                    let sum = &sha256::hex(&file.bytes)[..32];
                    let (id, name, changed) = (&file.id, &file.name, file.changed);
                    format!(r#"{{"id":"{id}","name":"{name}","md5Checksum":"{sum}","modifiedTime":"{changed:012}"}}"#)
                };
                let files = self.held.iter().filter(|file| !devices || file.name.starts_with("devices/"));
                say(200, format!(r#"{{"files":[{}]}}"#, files.map(of).collect::<Vec<_>>().join(",")))
            }
            ("GET", Some(at)) => say(200, self.held[at].bytes.clone()),
            ("PATCH", Some(at)) => {
                (self.held[at].bytes, self.held[at].changed) = (request.body.clone(), now);
                say(200, "{}")
            }
            ("DELETE", Some(at)) => {
                self.held.remove(at);
                say(204, "")
            }
            ("POST", _) => {
                let (name, bytes) = parts(&request.body);
                self.held.push(Held { id: format!("file{now}"), name, bytes, changed: now });
                say(200, format!(r#"{{"id":"file{now}"}}"#))
            }
            _ => say(404, ""),
        }
    }
}

/// The name and the bytes in a file's upload.
fn parts(body: &[u8]) -> (String, Vec<u8>) {
    let after =
        |bytes: &[u8], mark: &[u8]| bytes.windows(mark.len()).position(|w| w == mark).expect("a part") + mark.len();
    let rest = &body[after(body, b"\r\n\r\n")..];
    let meta: serde_json::Value = serde_json::from_slice(&rest[..after(rest, b"\r\n") - 2]).expect("its name");
    let file = &rest[after(rest, b"\r\n\r\n")..];
    let end = file.windows(6).rposition(|w| w == b"\r\n--ne").expect("its end");
    (meta["name"].as_str().expect("a name").to_string(), file[..end].to_vec())
}

impl Line {
    fn held(&self) -> MutexGuard<'_, Service> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn is_bad(&self, bad: usize) {
        self.held().bad = bad;
    }
}

impl Http for Line {
    fn send(&self, request: &Request) -> Result<Answer, Unreached> {
        let mut service = self.held();
        let bad = service.bad;
        let wrong = service.dice.up_to(100) < bad;
        let (kind, cut) = (service.dice.up_to(10), service.dice.up_to(1 << 20));
        if !wrong {
            return Ok(service.does(request));
        }
        service.went_wrong += 1;
        let reads = request.method == "GET";
        match kind {
            0 => Err(Unreached),
            1 | 2 => {
                service.does(request);
                Err(Unreached)
            }
            3 => {
                service.does(request);
                Ok(service.does(request))
            }
            4 => Ok(say(503, "busy")),
            5 => {
                service.does(request);
                Ok(say(502, "<html>Bad gateway</html>"))
            }
            6 if reads || request.method == "PROPFIND" => {
                Ok(say(200, "<!DOCTYPE html><html>Sign in to this network</html>"))
            }
            7 if reads => {
                let mut answer = service.does(request);
                answer.body.truncate(cut % answer.body.len().max(1));
                Ok(answer)
            }
            8 if request.method == "PUT" => {
                // The line goes in the middle of a file on its way up, and some servers keep the half they have. Drive does not.
                let mut half = request.clone();
                half.body.truncate(cut % half.body.len().max(1));
                service.does(&half);
                Err(Unreached)
            }
            _ => Ok(say(429, "")),
        }
    }
}

struct Ways(Line);

impl sync::Ways for Ways {
    fn folder(&self, _: &str, _: &str) -> Result<Box<dyn SyncStore>, SyncError> {
        Err(SyncError::said("Not here."))
    }
    fn folder_label(&self, folder: &str) -> String {
        folder.to_string()
    }
    fn web_dav(&self, _: &str) -> Result<Box<dyn Http>, String> {
        Ok(Box::new(self.0.clone()))
    }
    fn drive(&self) -> Option<Drive> {
        Some(Drive { http: Box::new(self.0.clone()), id: "an id".into(), secret: String::new() })
    }
    fn come_back(&self, _: &str, _: &str, _: &dyn Fn() -> bool) -> Result<String, SyncError> {
        Err(SyncError::said("Nobody came back."))
    }
    fn random(&self, length: usize) -> Result<String, SyncError> {
        Ok("r".repeat(length))
    }
}

// ---- a device ------------------------------------------------------------------------------------------------------------------------

struct Device(Window);

/// What a device holds, each thing a line of its own.
type Holds = Vec<String>;

impl Device {
    fn of(name: &str, line: &Line, drive: bool) -> Self {
        let mut device = Device(Window::bare(Form::Desk, (1280, 800), 1.0));
        let root = device.app().folder.clone().expect("a folder");
        let (key, words) = if drive {
            let tokens =
                r#"{"refresh":"refresh","access":"access-1","expiresAt":9000000000000,"account":"rowan@example.com"}"#;
            ("sync:gdrive", tokens)
        } else {
            ("sync:webdav", "a made-up password")
        };
        Secrets::new(root, None).put(key, words).expect("kept");
        device.opens(name, line, drive);
        device.asks();
        assert!(sync::status(device.app()).starts_with("Synced at"), "{}", sync::status(device.app()));
        device
    }

    /// As the app opens: its settings, and the way to its place.
    fn opens(&mut self, name: &str, line: &Line, drive: bool) {
        let app = self.app();
        (app.device, app.zone, app.version) = (name.into(), |_| 0, "0.4.0".into());
        sync::timed(app, now);
        app.update_settings(|settings| {
            let sync = &mut settings.sync;
            if drive {
                (sync.service, sync.account) = ("gdrive".into(), "rowan@example.com".into());
            } else {
                (sync.service, sync.webdav_url) = ("webdav".into(), "https://dav.example/files/".into());
                sync.webdav_user = "rowan".into();
            }
        });
        let secrets = Secrets::new(app.folder.clone().expect("a folder"), None);
        sync::reached_by(app, Arc::new(Ways(line.clone())), secrets);
        self.rest();
    }

    /// Put down `after` so many milliseconds of a sync, as a phone is, and ended there; and opened again on what was kept.
    fn ended(self, after: usize, name: &str, line: &Line, drive: bool) -> Self {
        let mut device = self;
        NOW.set(now() + 400_000);
        sync::follow(device.app());
        std::thread::sleep(Duration::from_millis(u64::try_from(after).expect("few")));
        sync::looked_at(device.app(), false);
        let mut device = Device(device.0.ended());
        device.opens(name, line, drive);
        device
    }

    fn app(&mut self) -> &mut App {
        &mut self.0.hands.app
    }

    /// The window looks until nothing is under way.
    fn rest(&mut self) {
        let until = Instant::now() + Duration::from_mins(1);
        loop {
            sync::follow(self.app());
            if !sync::running(self.app()) && !sync::connecting(self.app()).0 {
                return;
            }
            assert!(Instant::now() < until, "it never ends");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    fn asks(&mut self) {
        sync::sync_now(self.app());
        self.rest();
    }

    fn holds(&mut self) -> Holds {
        let root = self.app().folder.clone().expect("a folder");
        let library = self.app().library.as_deref().expect("a library");
        let of = |deck: decks::StoredDeck| format!("deck {} {:?}", deck.entry.name, deck.entry.deck.main);
        let mut all: Holds = decks::all(library).expect("read").into_iter().map(of).collect();
        all.extend(prefs::webs(library).expect("read").value.webs.into_iter().map(|web| format!("web {} ", web.name)));
        let prep = prefs::prep(library).expect("read").value;
        all.extend(prep.events.into_iter().map(|event| format!("event {} ", event.name)));
        all.extend(prep.games.into_iter().map(|game| format!("game {} ", game.opponent_name)));
        let memory = root.read(&format!("ai/{MEMORY}")).unwrap_or_default();
        all.extend(String::from_utf8(memory).expect("words").lines().map(|line| format!("memory {line} ")));
        all.sort();
        all
    }

    /// Something called `name` made here, by what the dice say: what it is, and nothing where it was no new thing.
    fn makes(&mut self, dice: &mut Dice, name: &str) -> Option<&'static str> {
        let cards = [dice.up_to(20), dice.up_to(20), dice.up_to(20)];
        match dice.up_to(7) {
            0 | 1 => {
                self.0.keep(&format!("deck-{name}"), name, &cards, None);
                return Some("deck");
            }
            2 => {
                // Another's deck or one's own changed: two that were changed at once both stay.
                let all = decks::all(self.app().library.as_deref().expect("a library")).expect("read");
                if let Some(deck) = all.get(dice.up_to(all.len())) {
                    self.0.keep(&deck.entry.id, &deck.entry.name, &cards, None);
                }
                return None;
            }
            3 => self.app().with(|webs: &mut Webs, app| webs.create(app, name)),
            4 => {
                self.app().with(|prep: &mut Prep, app| {
                    prep.new_event(app);
                    let event = prep.active().expect("the event").clone();
                    prep.put_event(app, PrepEvent { name: name.into(), ..event }, true, false);
                });
                return Some("event");
            }
            5 => {
                let game = r#"{"id":"","at":1,"deckId":null,"opponent":"","opponentName":"","turn":"","result":"W"}"#;
                let game: TestGame = neue_core::kotlinx::constant(game);
                let game = TestGame { id: format!("game-{name}"), at: now(), opponent_name: name.into(), ..game };
                self.app().with(|prep: &mut Prep, app| prep.log(app, game));
                return Some("game");
            }
            _ => {
                let was = shelf::read(self.app(), MEMORY).unwrap_or_default();
                shelf::write(self.app(), MEMORY, &format!("{was}- {name}\n")).expect("written");
                return Some("memory -");
            }
        };
        Some("web")
    }
}

/// What went wrong in the evening `seed`.
fn evening(seed: u64, drive: bool) -> Vec<String> {
    NOW.set(1_797_893_701_000);
    let service =
        Service { files: BTreeMap::new(), held: Vec::new(), asked: 0, dice: Dice::of(seed), bad: 0, went_wrong: 0 };
    let line = Line(Arc::new(Mutex::new(service)));
    let names = ["Desk", "Phone", "Laptop"];
    let mut devices: Vec<Device> = names.map(|name| Device::of(name, &line, drive)).into();
    let (mut dice, mut made) = (Dice::of(seed.wrapping_add(7_777)), Vec::new());
    line.is_bad(BAD);
    for step in 0..160 {
        let at = dice.up_to(devices.len());
        if dice.up_to(12) == 0 {
            let after = dice.up_to(12);
            let device = devices.remove(at).ended(after, names[at], &line, drive);
            devices.insert(at, device);
        }
        let device = &mut devices[at];
        if dice.up_to(5) < 2 {
            let name = format!("Made-{at}-{step:03}");
            made.extend(device.makes(&mut dice, &name).map(|kind| format!("{kind} {name} ")));
        } else {
            NOW.set(now() + [2_000, 20_000, 200_000, 400_000][dice.up_to(4)]);
            sync::follow(device.app());
            device.rest();
        }
    }
    line.is_bad(0);
    for _ in 0..6 {
        for device in &mut devices {
            NOW.set(now() + 1_000_000);
            device.asks();
        }
    }
    assert!(line.held().went_wrong > 20, "a line that is bad");
    let all: Vec<Holds> = devices.iter_mut().map(Device::holds).collect();
    // One that is stuck may hold all the others do, and would have nothing new from that evening on.
    let stuck =
        devices.iter_mut().map(|device| sync::status(device.app())).filter(|said| !said.starts_with("Synced at"));
    let mut wrong: Vec<String> = stuck.map(|said| format!("a device says: {said}")).collect();
    for thing in &made {
        let count = all[0].iter().filter(|held| held.starts_with(thing.as_str())).count();
        // A deck changed on two devices at once is there beside its copy, which has a word more in its name.
        let copied = thing.starts_with("deck") && count > 1;
        if count != 1 && !copied {
            wrong.push(format!("{thing}is there {count} times"));
        }
    }
    for (device, holds) in devices.iter_mut().zip(&all).skip(1) {
        if *holds != all[0] {
            let apart = holds.iter().filter(|thing| !all[0].contains(thing)).take(3);
            wrong.push(format!("{} holds something else: {:?}", device.app().device, apart.collect::<Vec<_>>()));
        }
    }
    wrong.into_iter().map(|why| format!("evening {seed}, Drive {drive}: {why}")).collect()
}

#[test]
fn nothing_is_lost_or_doubled_by_an_evening_over_a_bad_line() {
    let many = std::env::var("NEUE_EVENINGS").ok().and_then(|many| many.parse().ok()).unwrap_or(3);
    let wrong: Vec<String> =
        (1..=many).flat_map(|seed| [false, true].map(|drive| evening(seed, drive))).flatten().collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}
