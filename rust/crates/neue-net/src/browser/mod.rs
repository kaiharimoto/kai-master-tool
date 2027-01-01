//! The browser a course study reads in (`WebSurface`, `ChromeSurface`): the person's own Chrome or Edge, run by the app in a
//! profile of its own, where the person logs in to the course once and the study reads it as they would. It is driven over the
//! `DevTools` Protocol, through a connection to this computer's own address and no other. What it may load and press is
//! `BrowseGuard`'s to decide before it is asked here: this is the hand, and `neue_pages::study` the judgment every study goes
//! through.
//!
//! - **Every wait ends**: with an answer, at its own time, when the browser goes, or as soon as whoever asked is to stop.
//! - **A browser that does not answer is an error in words**, never silence.
//! - **None is left running**: one is closed as it is let go of, and [`close_all`] closes them all as the app quits.

pub mod finder;
pub mod scripts;
mod socket;

use std::collections::HashMap;
use std::ffi::OsString;
use std::fs::{self, File};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use neue_core::ai::course::browse_guard::PageElement;
use neue_core::ai::course::page_snapshot::PageImage;
use neue_core::kotlin;
use neue_core::kotlinx::{self, Config, Typed};
use neue_core::ydk::deck_exports::unbase64;
use serde_json::{Value, json};
use socket::{Hears, Says};

use crate::live::{Also, Stop};

/// How long the browser has to answer one thing asked of it.
const ANSWER: Duration = Duration::from_secs(30);
/// What a press comes to whose page was another as the button went down.
const MOVED: &str = "The page went on to another as it was pressed: read its elements again.";
/// How often a browser told to close is looked at.
const LOOK: Duration = Duration::from_millis(50);
/// How long a page is given to settle.
const SETTLES: Duration = Duration::from_secs(20);
/// How long a page that goes on growing is scrolled.
const SCROLLS: Duration = Duration::from_secs(20);
/// How long something the page is still receiving is waited for, and how often it is asked for.
const ARRIVES: Duration = Duration::from_secs(4);
const COMES: Duration = Duration::from_millis(200);
/// How long the browser has to say where it listens.
const OPENS: Duration = Duration::from_secs(30);
/// How long it has to close by itself.
const CLOSES: Duration = Duration::from_secs(3);

/// What a wait says that was told to stop.
pub const STOPPED: &str = "it was stopped";
const GONE: &str = "The browser closed.";

const JSON: Config = Config { ignore_unknown_keys: true, coerce_input_values: true, ..Config::DEFAULT };

/// What comes of asking the browser: or why not, in words.
pub type Asked<T> = Result<T, String>;

/// `WebSurface.Loaded`: where the page is, and its title.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Loaded {
    /// Its address.
    pub url: String,
    /// Its title.
    pub title: String,
}

/// `WebSurface.Video`: the page's video, or another site's player it embeds.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Video {
    /// The other site's player, by its address; empty when the video is here.
    pub frame: String,
    /// How long it is, in seconds.
    pub duration: f64,
    /// How far it has played.
    pub time: f64,
    /// Whether it is over.
    pub ended: bool,
    /// Whether it stands still.
    pub paused: bool,
    /// Whether it is protected (DRM): it plays, and its sound cannot be recorded.
    pub protected: bool,
    /// Its box: left, top, width, height.
    pub area: [f64; 4],
}

type Answers = HashMap<i64, Sender<Asked<Value>>>;

/// What the thread that hears the browser shares with whoever asks it.
#[derive(Default)]
struct Inbox {
    waiting: Mutex<Answers>,
    /// Who hears the page's events; nobody, most of the time.
    events: Mutex<Option<Sender<(String, Value)>>>,
    closed: AtomicBool,
}

fn held<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Inbox {
    fn hear(&self, text: &str, says: &Mutex<Says>) {
        let Ok(mut said) = serde_json::from_str::<Value>(text) else { return };
        if said["method"] == "Page.javascriptDialogOpening" {
            // A page's question holds the page until somebody answers: always no, but to leaving a page, which is the study's own.
            let leaves = said["params"]["type"] == "beforeunload";
            let answer = json!({
                "id": 0, "method": "Page.handleJavaScriptDialog", "params": { "accept": leaves }, "sessionId": said["sessionId"],
            });
            let _ = held(says).text(&answer.to_string());
        }
        if let Some(id) = said["id"].as_i64() {
            if let Some(waits) = held(&self.waiting).remove(&id) {
                let _ = waits.send(Ok(said));
            }
        } else if let (Some(method), Some(to)) = (said["method"].as_str(), held(&self.events).as_ref()) {
            let method = method.to_string();
            let _ = to.send((method, said["params"].take()));
        }
    }

    fn end(&self, why: &str) {
        self.closed.store(true, Ordering::SeqCst);
        for (_, waits) in held(&self.waiting).drain() {
            let _ = waits.send(Err(why.to_string()));
        }
        *held(&self.events) = None;
    }

    /// Whoever waits is told to stop. The connection stays: the browser is still asked to close by itself, and so writes
    /// down the login the person gave it.
    fn stop(&self) {
        for (_, waits) in held(&self.waiting).drain() {
            let _ = waits.send(Err(STOPPED.into()));
        }
        *held(&self.events) = None;
    }
}

fn listens(mut hears: Hears, says: &Mutex<Says>, inbox: &Inbox) {
    loop {
        match hears.next(says) {
            Ok(Some(text)) => inbox.hear(&text, says),
            Ok(None) => return inbox.end(GONE),
            Err(why) => return inbox.end(&why.to_string()),
        }
    }
}

/// The browsers begun and not closed yet (`Leftovers`): one left running keeps its profile, and the next cannot start on it.
static OPEN: Mutex<Vec<Arc<Mutex<Child>>>> = Mutex::new(Vec::new());

/// Every browser the app began and has not closed, closed: for the app's own end.
pub fn close_all() {
    for child in held(&OPEN).drain(..) {
        ends(&child);
    }
}

fn ends(child: &Mutex<Child>) {
    let mut child = held(child);
    let _ = child.kill();
    let _ = child.wait();
}

/// `flags(profile, start, visible)`: a profile of its own, a port only it knows, nothing on its first run.
pub fn flags(profile: &Path, start: &str, visible: bool) -> Vec<OsString> {
    let mut own = OsString::from("--user-data-dir=");
    own.push(profile);
    let mut out: Vec<OsString> = vec![
        own,
        "--remote-debugging-port=0".into(),
        "--no-first-run".into(),
        "--no-default-browser-check".into(),
        "--disable-sync".into(),
        "--disable-features=Translate".into(),
        // It works behind other windows: a covered one is not slowed, nor what its videos and pages wait for. Kotlin's asks for none of
        // the three (B1583).
        "--disable-background-timer-throttling".into(),
        "--disable-renderer-backgrounding".into(),
        "--disable-backgrounding-occluded-windows".into(),
    ];
    if !visible {
        out.push("--headless=new".into());
    }
    out.extend([
        "--window-size=1280,900".into(),
        // A course's videos play without a click, and silently: the study records their sound from the page itself.
        "--autoplay-policy=no-user-gesture-required".into(),
        "--mute-audio".into(),
        start.into(),
    ]);
    out
}

/// Where a page stands as it is scrolled, in its pixels.
struct Scrolled {
    high: u32,
    whole: u32,
    step: u32,
    /// The pictures still on their way.
    coming: u32,
}

/// One browser and its one page.
pub struct Browser {
    child: Arc<Mutex<Child>>,
    says: Arc<Mutex<Says>>,
    inbox: Arc<Inbox>,
    session: String,
    /// What the browser calls the page it holds.
    target: String,
    ids: AtomicI64,
    /// How many of a screenshot's pixels are one of the page's.
    ratio: Mutex<f64>,
    stop: Stop,
    /// Ends whatever waits as `stop` is stopped.
    _also: Also,
}

impl std::fmt::Debug for Browser {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Browser").field("alive", &self.alive()).finish_non_exhaustive()
    }
}

/// How the study's browser is begun.
#[derive(Debug, Clone, Copy)]
pub struct Launch<'a> {
    /// The browser ([`finder::find`]).
    pub program: &'a Path,
    /// Its profile, a folder of its own.
    pub profile: &'a Path,
    /// The page it opens on.
    pub start: &'a str,
    /// Whether its window shows: the person logs in there, and can watch the study read.
    pub visible: bool,
    /// Flags beside its own.
    pub extra: &'a [&'a str],
}

/// The browser begun, and its page taken hold of.
pub fn launch(how: Launch<'_>, stop: Stop) -> Asked<Browser> {
    let words = |why: std::io::Error| why.to_string();
    if how.start != "about:blank" && !how.start.get(..8).is_some_and(|scheme| scheme.eq_ignore_ascii_case("https://")) {
        // Anything else could be read as one of the browser's own flags.
        return Err(format!("Only https pages are opened: {}", how.start));
    }
    fs::create_dir_all(how.profile).map_err(words)?;
    let port = how.profile.join("DevToolsActivePort");
    // One of a run before would be read as this one's.
    let _ = fs::remove_file(&port);
    let log = how.profile.parent().unwrap_or(how.profile).join("browser.log");
    let log = File::create(log).map_err(words)?;
    let child = Command::new(how.program)
        .args(how.extra)
        .args(flags(how.profile, how.start, how.visible))
        .stdin(Stdio::null())
        .stdout(log.try_clone().map_err(words)?)
        .stderr(log)
        .spawn()
        .map_err(words)?;
    let child = Arc::new(Mutex::new(child));
    held(&OPEN).push(child.clone());
    let begun = listening(&port, &child, &stop).and_then(|(port, path)| take_hold(&child, port, &path, stop));
    if begun.is_err() {
        // One the app could not take hold of is not left running on the profile.
        ends(&child);
        forget(&child);
    }
    begun
}

fn forget(child: &Arc<Mutex<Child>>) {
    held(&OPEN).retain(|open| !Arc::ptr_eq(open, child));
}

/// The port the browser chose and its connection's path, which it writes down once it listens.
fn listening(file: &Path, child: &Mutex<Child>, stop: &Stop) -> Asked<(u16, String)> {
    let began = Instant::now();
    loop {
        let said = fs::read_to_string(file).unwrap_or_default();
        let mut lines = said.lines().map(kotlin::trim);
        if let (Some(port), Some(path)) = (lines.next().and_then(|l| l.parse().ok()), lines.next()) {
            return Ok((port, path.to_string()));
        }
        if !matches!(held(child).try_wait(), Ok(None)) {
            return Err("The browser closed as it started (is another window of it using this profile?).".into());
        }
        if began.elapsed() > OPENS {
            return Err("The browser did not open in time.".into());
        }
        pause(Duration::from_millis(150), stop)?;
    }
}

fn pause(how_long: Duration, stop: &Stop) -> Asked<()> {
    if stop.wait(how_long) { Err(STOPPED.into()) } else { Ok(()) }
}

fn take_hold(child: &Arc<Mutex<Child>>, port: u16, path: &str, stop: Stop) -> Asked<Browser> {
    let (says, hears) = socket::connect(port, path).map_err(|why| why.to_string())?;
    let says = Arc::new(Mutex::new(says));
    let pongs = says.clone();
    let inbox = Arc::new(Inbox::default());
    let (hearing, waits) = (inbox.clone(), inbox.clone());
    let mut browser = Browser {
        child: child.clone(),
        says,
        inbox,
        session: String::new(),
        target: String::new(),
        ids: AtomicI64::new(0),
        ratio: Mutex::new(1.0),
        _also: stop.also(move || waits.stop()),
        stop,
    };
    thread::Builder::new()
        .name("the study's browser".into())
        .spawn(move || listens(hears, &pongs, &hearing))
        .map_err(|why| why.to_string())?;
    browser.attach()?;
    Ok(browser)
}

fn text(of: &Value, key: &str) -> String {
    of[key].as_str().unwrap_or_default().to_string()
}

impl Browser {
    /// Whether the browser is still there: the person may close its window.
    pub fn alive(&self) -> bool {
        !self.inbox.closed.load(Ordering::SeqCst) && matches!(held(&self.child).try_wait(), Ok(None))
    }

    fn send(&self, method: &str, params: &Value) -> Asked<Value> {
        self.ask(method, params, Some(&self.session), ANSWER)
    }

    /// `method` asked of the page called `session`, or of the browser itself.
    fn ask(&self, method: &str, params: &Value, session: Option<&str>, at_most: Duration) -> Asked<Value> {
        if self.stop.stopped() {
            return Err(STOPPED.into());
        }
        if self.inbox.closed.load(Ordering::SeqCst) {
            return Err("The browser was closed.".into());
        }
        let id = self.ids.fetch_add(1, Ordering::SeqCst) + 1;
        let mut said = json!({ "id": id, "method": method, "params": params });
        if let Some(session) = session.filter(|s| !s.is_empty()) {
            said["sessionId"] = session.into();
        }
        let (to, answer) = channel();
        held(&self.inbox.waiting).insert(id, to);
        // It may have gone, or been stopped, between the look above and now: whoever drained the waiting has not seen this one.
        let gone = self.inbox.closed.load(Ordering::SeqCst) || self.stop.stopped();
        let sent = held(&self.says).text(&said.to_string());
        let reply = match sent {
            Ok(()) if !gone => self.wait(&answer, at_most),
            Ok(()) => Err(self.over()),
            Err(why) => Err(why.to_string()),
        };
        held(&self.inbox.waiting).remove(&id);
        let slow = || format!("The browser did not answer ({method}) in {} seconds.", at_most.as_secs());
        let mut reply = reply?.ok_or_else(slow)??;
        if !reply["error"].is_null() {
            let why = reply["error"]["message"].as_str().map_or_else(|| reply["error"].to_string(), String::from);
            return Err(format!("{method}: {why}"));
        }
        Ok(reply["result"].take())
    }

    /// Why nothing more comes.
    fn over(&self) -> String {
        if self.stop.stopped() { STOPPED.into() } else { GONE.into() }
    }

    /// The next thing that comes, or none when nothing does in time.
    fn wait<T>(&self, from: &Receiver<T>, at_most: Duration) -> Asked<Option<T>> {
        match from.recv_timeout(at_most) {
            Ok(come) => Ok(Some(come)),
            Err(RecvTimeoutError::Disconnected) => Err(self.over()),
            Err(RecvTimeoutError::Timeout) => Ok(None),
        }
    }

    /// Where the app's scripts run: beside the page's own, reading the same page and sharing nothing with what the page made
    /// of its functions. It is one for as long as the page stays, and asked for each time, for a page leaves by itself.
    fn world(&self) -> Asked<Value> {
        let tree = self.send("Page.getFrameTree", &json!({}))?;
        let asked = json!({ "frameId": tree["frameTree"]["frame"]["id"], "worldName": "neue" });
        let world = self.send("Page.createIsolatedWorld", &asked)?["executionContextId"].take();
        if world.is_null() { Err("The browser gave no place to read its page from.".into()) } else { Ok(world) }
    }

    /// A script run beside the page's own; what it gives back as words.
    fn eval(&self, script: &str) -> Asked<String> {
        let world = self.world()?;
        let asked = json!({ "expression": script, "returnByValue": true, "awaitPromise": true, "contextId": world });
        let r = self.send("Runtime.evaluate", &asked)?;
        if !r["exceptionDetails"].is_null() {
            return Err(format!("The page's script failed: {}", text(&r["exceptionDetails"], "text")));
        }
        Ok(match &r["result"]["value"] {
            Value::Null => String::new(),
            Value::String(words) => words.clone(),
            other => other.to_string(),
        })
    }

    fn eval_json(&self, script: &str) -> Asked<Value> {
        serde_json::from_str(&self.eval(script)?).map_err(|why| why.to_string())
    }

    fn eval_as<T: Typed>(&self, script: &str) -> Asked<T> {
        kotlinx::decode(&self.eval(script)?, &JSON).map_err(|why| why.what)
    }

    fn attach(&mut self) -> Asked<()> {
        let page = match self.pages()?.into_iter().next() {
            Some(page) => page,
            None => text(&self.ask("Target.createTarget", &json!({ "url": "about:blank" }), None, ANSWER)?, "targetId"),
        };
        let hold = json!({ "targetId": page, "flatten": true });
        self.session = text(&self.ask("Target.attachToTarget", &hold, None, ANSWER)?, "sessionId");
        if self.session.is_empty() {
            return Err("The browser gave no hold of its page.".into());
        }
        self.target = page;
        self.send("Page.enable", &json!({}))?;
        self.send("Runtime.enable", &json!({}))?;
        // In view to itself behind a tab the person opened too: a hidden page hears of no scrolling, and its players may stop. No window is
        // brought to the front for it. A browser that has not got it reads as it did.
        let _ = self.send("Emulation.setFocusEmulationEnabled", &json!({ "enabled": true }));
        // Nothing is ever downloaded, whatever a link or a page asks.
        self.ask("Browser.setDownloadBehavior", &json!({ "behavior": "deny" }), None, ANSWER)?;
        self.measure();
        Ok(())
    }

    fn measure(&self) {
        if let Some(ratio) = self.eval(scripts::RATIO).ok().and_then(|r| r.parse().ok()).filter(|r: &f64| *r > 0.0) {
            *held(&self.ratio) = ratio;
        }
    }

    /// The browser's open pages, by what it calls them.
    fn pages(&self) -> Asked<Vec<String>> {
        let all = self.ask("Target.getTargets", &json!({}), None, ANSWER)?;
        let pages = all["targetInfos"].as_array().into_iter().flatten().filter(|t| t["type"] == "page");
        Ok(pages.map(|t| text(t, "targetId")).filter(|id| !id.is_empty()).collect())
    }

    /// `open(url, referrer)`: the page loaded and settled. One that could not load at all is an error, in the browser's own
    /// words. `referrer` is the page it was embedded in.
    pub fn open(&self, url: &str, referrer: Option<&str>) -> Asked<Loaded> {
        let mut to = json!({ "url": url });
        if let Some(from) = referrer {
            to["referrer"] = from.into();
        }
        let why = text(&self.send("Page.navigate", &to)?, "errorText");
        if !kotlin::is_blank(&why) {
            return Err(format!("The page did not load ({why}): {url}"));
        }
        self.settle()?;
        self.here()
    }

    /// `openReceiving(url, part, timeout)`: the page opened, and the body of the first answer the page itself receives whose
    /// address is `wanted`. The site is asked for nothing: this reads what the browser was sent. None when none came in time.
    pub fn open_receiving(
        &self,
        url: &str,
        wanted: &dyn Fn(&str) -> bool,
        at_most: Duration,
    ) -> Asked<(Loaded, Option<String>)> {
        let (to, events) = channel();
        *held(&self.inbox.events) = Some(to);
        let received = self.receiving(url, wanted, at_most, &events);
        *held(&self.inbox.events) = None;
        let _ = self.send("Network.disable", &json!({}));
        received
    }

    fn receiving(
        &self,
        url: &str,
        takes: &dyn Fn(&str) -> bool,
        at_most: Duration,
        events: &Receiver<(String, Value)>,
    ) -> Asked<(Loaded, Option<String>)> {
        // The bodies the page receives stay readable while it lives: up to 64 MB of them.
        let room = json!({ "maxTotalBufferSize": 64 * 1024 * 1024, "maxResourceBufferSize": 32 * 1024 * 1024 });
        self.send("Network.enable", &room)?;
        self.open(url, None)?;
        let until = Instant::now() + at_most;
        let mut wanted: Option<Value> = None;
        let come = loop {
            let Some((method, params)) = self.wait(events, until.saturating_duration_since(Instant::now()))? else {
                break false;
            };
            let response = &params["response"];
            let good = response["status"].as_f64().is_some_and(|s| (200.0..=299.0).contains(&s));
            if method == "Network.responseReceived" && good && takes(&text(response, "url")) {
                wanted.get_or_insert_with(|| params["requestId"].clone());
            } else if method == "Network.loadingFinished" && wanted.as_ref() == Some(&params["requestId"]) {
                break true;
            }
        };
        let body = match wanted.filter(|_| come) {
            None => None,
            Some(id) => {
                let asked = json!({ "requestId": id });
                let at_most = Duration::from_mins(1);
                let r = self.ask("Network.getResponseBody", &asked, Some(&self.session), at_most)?;
                let bytes = bytes_of(&r, "body").ok_or("The browser's copy of it does not read.")?;
                Some(String::from_utf8_lossy(&bytes).into_owned())
            }
        };
        Ok((self.here()?, body))
    }

    /// Waits until the page has loaded and its words have stopped growing: some pages draw themselves with scripts.
    fn settle(&self) -> Asked<()> {
        pause(Duration::from_millis(400), &self.stop)?;
        let until = Instant::now() + SETTLES;
        let (mut last, mut steady) = (-1, 0);
        while Instant::now() < until && self.alive() {
            let now = self.eval_json(scripts::SETTLED).unwrap_or(Value::Null);
            let size = now["size"].as_i64().unwrap_or(-1);
            steady = if now["ready"] == "complete" && size == last { steady + 1 } else { 0 };
            if steady >= 3 {
                break;
            }
            last = size;
            pause(Duration::from_millis(500), &self.stop)?;
        }
        self.measure();
        Ok(())
    }

    /// `here()`: where the page is now, as the browser has it and not as the page says. What stands in place of a page that
    /// could not be loaded is the browser's own, and no page of that address.
    pub fn here(&self) -> Asked<Loaded> {
        let said = self.eval_json(scripts::HERE)?;
        let mut all = self.send("Page.getNavigationHistory", &json!({}))?;
        let at = all["currentIndex"].as_u64().and_then(|at| usize::try_from(at).ok());
        let entry = at.and_then(|at| all["entries"].get_mut(at)).map(Value::take).unwrap_or_default();
        let (drawn, url) = (text(&said, "url"), text(&entry, "url"));
        if url.is_empty() {
            return Err("The browser does not say where its page is.".into());
        }
        let own = drawn.starts_with("chrome-error:") || drawn.starts_with("edge-error:");
        Ok(Loaded { url: if own { drawn } else { url }, title: text(&said, "title") })
    }

    /// `asksLogin()`: a password field, or a way to log in and none to log out. One that cannot be asked is an
    /// error.
    pub fn asks_login(&self) -> Asked<bool> {
        Ok(self.eval(scripts::ASKS_LOGIN)? == "true")
    }

    /// `html()`: the page as it is drawn now, its scripts run.
    pub fn html(&self) -> Asked<String> {
        self.eval(scripts::HTML)
    }

    /// `links()`: every link, its words and its whole address, in the page's order.
    /// Those too that come only as the page is scrolled.
    pub fn links(&self) -> Asked<Vec<(String, String)>> {
        // Where it cannot be scrolled, the links that are there are given.
        let _ = self.whole();
        let all = self.eval_json(scripts::LINKS)?;
        let pair = |link: &Value| Some((link.get(0)?.as_str()?.to_string(), link.get(1)?.as_str()?.to_string()));
        Ok(all.as_array().into_iter().flatten().filter_map(pair).collect())
    }

    /// `elements()`: what can be pressed on the page, each with a number good until the page changes.
    pub fn elements(&self) -> Asked<Vec<PageElement>> {
        self.eval_as(scripts::ELEMENTS)
    }

    /// `elementAt(x, y)`: what can be pressed at a point of the last screenshot, in its pixels; none when nothing can.
    pub fn element_at(&self, x: i32, y: i32) -> Asked<Option<PageElement>> {
        let ratio = *held(&self.ratio);
        let raw = self.eval(&scripts::at(f64::from(x) / ratio, f64::from(y) / ratio))?;
        if raw == "null" || kotlin::is_blank(&raw) {
            return Ok(None);
        }
        kotlinx::decode(&raw, &JSON).map(Some).map_err(|why| why.what)
    }

    /// What a press of what is numbered so would reach now: where it is, and all that would hear it.
    fn reaches(&self, number: i32) -> Asked<(Value, Vec<PageElement>)> {
        let raw = self.eval(&scripts::press(number))?;
        if raw == "null" || kotlin::is_blank(&raw) {
            return Err("That element is gone: read the page's elements again.".into());
        }
        let mut at: Value = serde_json::from_str(&raw).map_err(|why| why.to_string())?;
        if let Some(over) = at["covered"].as_str() {
            return Err(format!("Something else is over that element ({over}): it was not pressed."));
        }
        let all = kotlinx::decode(&at["all"].take().to_string(), &JSON).map_err(|why| why.what)?;
        Ok((at, all))
    }

    /// Which page the browser shows now, by its own word: its loading and its address.
    fn page(&self) -> Asked<(String, String)> {
        let tree = self.send("Page.getFrameTree", &json!({}))?;
        let frame = &tree["frameTree"]["frame"];
        Ok((text(frame, "loaderId"), format!("{}{}", text(frame, "url"), text(frame, "urlFragment"))))
    }

    /// `click(ref)`: the element pressed as a person presses it, and never what lies over it. `judge` says why it may not be,
    /// or nothing: it is asked of everything the press would reach, with the pointer over it and the button next, for what the
    /// page showed when it was listed may be something else by now. What it said is given back, and nothing was pressed.
    ///
    /// The button goes down and comes up on the page that was listed: where another came meanwhile it is let go of off the page's
    /// edge, which presses nothing.
    pub fn press(&self, number: i32, judge: &dyn Fn(&[PageElement]) -> Asked<Option<String>>) -> Asked<Option<String>> {
        let page = self.page()?;
        let (at, all) = self.reaches(number)?;
        if let Some(why) = judge(&all)? {
            return Ok(Some(why));
        }
        let before = self.pages();
        let mouse = |kind: &str, at: &Value| {
            let mut does = json!({ "type": kind, "x": at["x"], "y": at["y"] });
            if kind != "mouseMoved" {
                (does["button"], does["clickCount"]) = ("left".into(), 1.into());
            }
            self.send("Input.dispatchMouseEvent", &does)
        };
        mouse("mouseMoved", &at)?;
        pause(Duration::from_millis(150), &self.stop)?;
        let (now, all) = self.reaches(number)?;
        if let Some(why) = judge(&all)? {
            return Ok(Some(why));
        }
        if self.page()? != page {
            return Err(MOVED.into());
        }
        mouse("mousePressed", &now)?;
        if !self.page().is_ok_and(|still| still == page) {
            mouse("mouseReleased", &json!({ "x": -1, "y": -1 }))?;
            return Err(MOVED.into());
        }
        mouse("mouseReleased", &now)?;
        self.settle()?;
        // A tab or a window the press opened is closed: the study reads the one page it was given.
        if let (Ok(before), Ok(after)) = (before, self.pages()) {
            for opened in after.into_iter().filter(|page| !before.contains(page)) {
                let _ = self.ask("Target.closeTarget", &json!({ "targetId": opened }), None, ANSWER);
            }
        }
        Ok(None)
    }

    /// `scroll(down)`: a screen down, or up.
    pub fn scroll(&self, down: bool) -> Asked<()> {
        self.eval(&scripts::scroll(down))?;
        pause(Duration::from_millis(700), &self.stop)
    }

    /// What the study's own page opened late is closed, as what a press opens is: a page behind another is drawn once and
    /// then no more. The page is never brought to the front, for whoever sits at the computer may be typing elsewhere.
    fn uncovered(&self) -> Asked<()> {
        let all = self.ask("Target.getTargets", &json!({}), None, ANSWER)?;
        let pages = all["targetInfos"].as_array().into_iter().flatten().filter(|t| t["type"] == "page");
        for late in pages.filter(|t| !self.target.is_empty() && text(t, "openerId") == self.target) {
            let _ = self.ask("Target.closeTarget", &json!({ "targetId": text(late, "targetId") }), None, ANSWER);
        }
        Ok(())
    }

    /// `screenshot()`: the page as the browser shows it, a PNG.
    pub fn screenshot(&self) -> Asked<Vec<u8>> {
        self.uncovered()?;
        let shot = self.send("Page.captureScreenshot", &json!({ "format": "png" }))?;
        shot["data"].as_str().and_then(unbase64).ok_or_else(|| "No picture.".into())
    }

    // ---- keeping a page

    fn scrolled(&self, y: Option<u32>, done: bool) -> Asked<Scrolled> {
        let said = self.eval(&scripts::scroll_to(y, done))?;
        let [high, whole, step, coming] = serde_json::from_str(&said).map_err(|why| why.to_string())?;
        Ok(Scrolled { high, whole, step, coming })
    }

    /// The page scrolled to its end, and on for as long as it grows as it is: one that loads its next part when a person comes near the end
    /// is read whole. One without an end is left at 60,000 pixels, or after [`SCROLLS`]. The time between is taken here and not in the page,
    /// whose own clock a browser slows as its window is covered, to one look a minute.
    fn whole(&self) -> Asked<()> {
        let until = Instant::now() + SCROLLS;
        let mut page = self.scrolled(None, false)?;
        if page.whole == page.high {
            return Ok(());
        }
        let mut y = 0;
        while y < 60_000 && Instant::now() < until {
            if y < page.high {
                self.scrolled(Some(y), false)?;
                pause(Duration::from_millis(120), &self.stop)?;
                y += page.step;
                page = self.scrolled(Some(y.min(page.high)), false)?;
                continue;
            }
            let was = page.high;
            for _ in 0..10 {
                pause(Duration::from_millis(100), &self.stop)?;
                page = self.scrolled(Some(was), false)?;
                if page.high != was {
                    break;
                }
            }
            if page.high == was {
                break;
            }
        }
        self.scrolled(Some(0), true).map(|_| ())
    }

    /// `pictures()`: the page's pictures in order, each loaded first and marked with its number; none when it cannot be asked.
    pub fn pictures(&self) -> Vec<PageImage> {
        let _ = self.whole().and_then(|()| {
            let until = Instant::now() + ARRIVES;
            while self.scrolled(Some(0), false)?.coming > 0 && Instant::now() < until {
                pause(LOOK, &self.stop)?;
            }
            Ok(())
        });
        self.eval_as(scripts::PICTURES).unwrap_or_default()
    }

    /// `markedHtml()`: the page's HTML with each picture [`Self::pictures`] numbered put in words where it stands.
    pub fn marked_html(&self) -> Asked<String> {
        let marked = self.eval(scripts::MARKED_HTML)?;
        if kotlin::is_blank(&marked) { self.html() } else { Ok(marked) }
    }

    /// `resource(url)`: the bytes the page itself received for `url`, the browser's own copy: nothing is asked for again. A page
    /// that shows a picture may be receiving it once more, and the browser has no copy to give until it is here: that is
    /// waited for.
    pub fn resource(&self, url: &str) -> Asked<Option<Vec<u8>>> {
        fn holds<'a>(node: &'a Value, url: &str) -> Option<(&'a str, &'a Value)> {
            let frame = node["frame"]["id"].as_str()?;
            if let Some(it) = node["resources"].as_array().into_iter().flatten().find(|r| r["url"] == url) {
                return Some((frame, it));
            }
            node["childFrames"].as_array().into_iter().flatten().find_map(|child| holds(child, url))
        }
        let until = Instant::now() + ARRIVES;
        loop {
            let tree = self.send("Page.getResourceTree", &json!({}))?;
            let Some((frame, it)) = holds(&tree["frameTree"], url) else { return Ok(None) };
            let content = self.send("Page.getResourceContent", &json!({ "frameId": frame, "url": url }));
            if let Some(bytes) = content.ok().and_then(|r| bytes_of(&r, "content")) {
                return Ok(Some(bytes));
            }
            let over = it["failed"] == true || it["canceled"] == true;
            let coming = !over && text(it, "mimeType").is_empty() && it["contentSize"].as_f64() == Some(0.0);
            if !coming || Instant::now() >= until {
                return Ok(None);
            }
            pause(COMES, &self.stop)?;
        }
    }

    // ---- a video chapter

    /// `hasVideo()`.
    pub fn has_video(&self) -> Asked<bool> {
        Ok(self.eval(scripts::VIDEO)? == "true")
    }

    /// `video()`: the page's video, or another site's player it embeds; none when it has neither.
    pub fn video(&self) -> Asked<Option<Video>> {
        let raw = self.eval(scripts::VIDEO_INFO)?;
        if raw == "null" || kotlin::is_blank(&raw) {
            return Ok(None);
        }
        let o: Value = serde_json::from_str(&raw).map_err(|why| why.to_string())?;
        let number = |key: &str| o[key].as_f64().unwrap_or(0.0);
        let is = |key: &str| o[key] == true;
        Ok(Some(Video {
            frame: text(&o, "frame"),
            duration: number("duration"),
            time: number("time"),
            ended: is("ended"),
            paused: is("paused"),
            protected: is("drm"),
            area: ["x", "y", "w", "h"].map(number),
        }))
    }

    /// `captions()`: every caption of the page's video, its second and its words; one at -1 is a whole caption file.
    pub fn captions(&self) -> Asked<Vec<(f64, String)>> {
        let all = self.eval_json(scripts::CAPTIONS)?;
        let cue = |cue: &Value| Some((cue.get(0)?.as_f64()?, cue.get(1)?.as_str()?.to_string()));
        Ok(all.as_array().into_iter().flatten().filter_map(cue).collect())
    }

    /// `listen(rate)`: the video played from its start, its sound recorded as it goes: `ok`, or why it cannot be.
    pub fn listen(&self, rate: f64) -> Asked<String> {
        self.eval(&scripts::start_listening(rate))
    }

    /// `takeSound()`: the sound recorded since it was last asked for, pieces of one webm file in order.
    pub fn take_sound(&self) -> Asked<Vec<Vec<u8>>> {
        let all = self.eval_json(scripts::TAKE_SOUND)?;
        let all: Option<Vec<_>> = all.as_array().into_iter().flatten().map(|piece| unbase64(piece.as_str()?)).collect();
        all.ok_or_else(|| "The recorded sound cannot be read.".into())
    }

    /// `stopListening()`.
    pub fn stop_listening(&self) -> Asked<()> {
        self.eval(scripts::STOP_LISTENING).map(|_| ())
    }

    /// `videoFrame(scale)`: the video's box as it shows now, a JPEG at `scale` of its size; none when there is none.
    pub fn video_frame(&self, scale: f64) -> Asked<Option<Vec<u8>>> {
        let Some(video) = self.video()?.filter(|v| v.frame.is_empty()) else { return Ok(None) };
        let [x, y, wide, tall] = video.area;
        if wide < 8.0 || tall < 8.0 {
            return Ok(None);
        }
        let clip = json!({ "x": x.max(0.0), "y": y.max(0.0), "width": wide, "height": tall, "scale": scale });
        let asked = json!({ "format": "jpeg", "quality": 75, "clip": clip });
        self.uncovered()?;
        let shot = self.send("Page.captureScreenshot", &asked)?;
        Ok(shot["data"].as_str().and_then(unbase64))
    }

    /// `close()`: asked to close, and ended when it does not.
    pub fn close(&self) {
        let id = self.ids.fetch_add(1, Ordering::SeqCst) + 1;
        let _ = held(&self.says).text(&json!({ "id": id, "method": "Browser.close" }).to_string());
        let until = Instant::now() + CLOSES;
        while Instant::now() < until && matches!(held(&self.child).try_wait(), Ok(None)) {
            thread::sleep(LOOK);
        }
        held(&self.says).end();
        ends(&self.child);
        forget(&self.child);
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        if held(&OPEN).iter().any(|open| Arc::ptr_eq(open, &self.child)) {
            self.close();
        }
    }
}

/// What the browser gives as text or, saying so, in base64.
fn bytes_of(r: &Value, key: &str) -> Option<Vec<u8>> {
    let said = r[key].as_str()?;
    if r["base64Encoded"] == true { unbase64(said) } else { Some(said.as_bytes().to_vec()) }
}
