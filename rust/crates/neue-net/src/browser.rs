//! On the desk the study's browser is the person's own Chrome or Edge (or Chromium, Brave), run by the app in a profile of its own
//! and driven over the Chrome `DevTools` Protocol ([`devtools`](super::devtools)): nothing is bundled, and a real browser plays what
//! a page plays (`WebSurfaces.jvm.kt`). What it may open and press was judged before it is asked here (`BrowseGuard`).

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::sync_channel;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};
use std::{env, thread};

use neue_core::ai::course::browse_guard::PageElement;
use neue_core::ai::course::page_snapshot::PageImage;
use neue_core::ai::course::web_surface::{Fault, Loaded, Received, Video, WebSurface};
use neue_core::kotlin;
use neue_core::kotlinx::{self, Config, Typed};
use serde_json::{Value, json};

use crate::devtools::{DevTools, Stops};
use crate::page_scripts as scripts;
use crate::tunnel::runnable;

const ANSWERS: Duration = Duration::from_secs(30);
const STARTS: Duration = Duration::from_secs(30);
const SETTLES: Duration = Duration::from_secs(20);
const CLOSES: Duration = Duration::from_secs(3);
const LOOK: Duration = Duration::from_millis(50);
/// What the browser writes the port it chose and its socket's path in, once it listens.
const PORT: &str = "DevToolsActivePort";

/// `WebSurfaces.missing(custom)`: why this computer cannot run the study's browser; none when it can. `custom` is the person's own.
#[must_use]
pub fn missing(custom: &str) -> Option<&'static str> {
    find(custom)
        .is_none()
        .then_some("No Chrome, Edge or Chromium was found on this computer. Install one, or name yours in Settings.")
}

/// `ChromeFinder.find(custom)`: where a Chromium browser lives on this desk, the person's own choice first.
#[must_use]
pub fn find(custom: &str) -> Option<PathBuf> {
    if !kotlin::is_blank(custom) {
        return Some(program_of(Path::new(custom))).filter(|file| runnable(file));
    }
    let said = |name: &str| env::var_os(name).map(PathBuf::from);
    candidates(env::consts::OS, &said).into_iter().find(|file| runnable(file))
}

/// A Mac app's folder is named for itself: the program inside it.
fn program_of(custom: &Path) -> PathBuf {
    let app = custom.file_name().and_then(|name| name.to_str()).and_then(|name| name.strip_suffix(".app"));
    match app {
        Some(app) if custom.is_dir() => custom.join("Contents/MacOS").join(app),
        _ => custom.to_path_buf(),
    }
}

/// Every place one may be on `os`, in the order they are tried, by what the environment `said`.
fn candidates(os: &str, said: &dyn Fn(&str) -> Option<PathBuf>) -> Vec<PathBuf> {
    match os {
        "windows" => {
            let roots = ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"].iter().filter_map(|name| said(name));
            let within = [
                ["Google", "Chrome", "Application", "chrome.exe"].as_slice(),
                &["Microsoft", "Edge", "Application", "msedge.exe"],
                &["BraveSoftware", "Brave-Browser", "Application", "brave.exe"],
                &["Chromium", "Application", "chrome.exe"],
            ];
            roots
                .flat_map(|root| within.map(|parts| parts.iter().fold(root.clone(), |at, part| at.join(part))))
                .collect()
        }
        "macos" => {
            let home = said("HOME").unwrap_or_default();
            let apps = ["Google Chrome", "Microsoft Edge", "Chromium", "Brave Browser"];
            let inside = |app: &str| format!("Applications/{app}.app/Contents/MacOS/{app}");
            apps.iter().flat_map(|app| [Path::new("/").join(inside(app)), home.join(inside(app))]).collect()
        }
        _ => {
            let path = said("PATH").unwrap_or_default();
            // A folder that is not named whole would be whichever the app stands in.
            let folders: Vec<PathBuf> = env::split_paths(&path).filter(|folder| folder.is_absolute()).collect();
            let names = [
                "google-chrome",
                "google-chrome-stable",
                "chromium",
                "chromium-browser",
                "microsoft-edge",
                "microsoft-edge-stable",
                "brave-browser",
            ];
            let snap = PathBuf::from("/snap/bin");
            names.iter().flat_map(|name| folders.iter().chain([&snap]).map(move |folder| folder.join(name))).collect()
        }
    }
}

/// `ChromeSurface.flags`: its own profile, a debugging port only it knows, nothing on first run.
fn flags(profile: &Path, start: &str, visible: bool) -> Vec<std::ffi::OsString> {
    let mut own = std::ffi::OsString::from("--user-data-dir=");
    own.push(profile);
    let mut all = vec![own];
    all.extend(
        [
            "--remote-debugging-port=0",
            "--no-first-run",
            "--no-default-browser-check",
            "--disable-sync",
            "--disable-features=Translate",
        ]
        .map(Into::into),
    );
    all.extend((!visible).then(|| "--headless=new".into()));
    // A course's videos play without a click, and silently: the study records their sound from the page itself.
    let last = ["--window-size=1280,900", "--autoplay-policy=no-user-gesture-required", "--mute-audio", start];
    all.extend(last.map(Into::into));
    all
}

/// The browser's program. Whatever becomes of its surface, it is not left running on the profile, where the next study's would
/// close as it started: let go of, it is ended.
struct Program(Arc<Mutex<Child>>);

/// The browsers the app started and has not closed (`Leftovers`).
static OPEN: Mutex<Vec<Arc<Mutex<Child>>>> = Mutex::new(Vec::new());

fn held<T>(lock: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Program {
    fn keep(child: Child) -> Self {
        let child = Arc::new(Mutex::new(child));
        held(&OPEN).push(Arc::clone(&child));
        Program(child)
    }

    fn runs(&self) -> bool {
        matches!(held(&self.0).try_wait(), Ok(None))
    }

    /// It has a while to end by itself.
    fn waits(&self, within: Duration) {
        let until = Instant::now() + within;
        while self.runs() && Instant::now() < until {
            thread::sleep(LOOK);
        }
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        end(&self.0);
        held(&OPEN).retain(|child| !Arc::ptr_eq(child, &self.0));
    }
}

fn end(child: &Mutex<Child>) {
    let mut child = held(child);
    if matches!(child.try_wait(), Ok(None)) {
        let _ = child.kill();
        let _ = child.wait();
    }
}

/// The app is closing: no study's browser is left open behind it.
pub fn close_all() {
    let all = std::mem::take(&mut *held(&OPEN));
    for child in &all {
        end(child);
    }
}

/// `ChromeSurface`: one browser and its one page.
pub struct Chrome {
    program: Program,
    tools: DevTools,
    session: String,
    ratio: f64,
}

/// A JSON value's own words, as `contentOrNull` has them; none for a null, a list or an object.
fn words(v: Option<&Value>) -> Option<String> {
    match v? {
        Value::String(text) => Some(text.clone()),
        Value::Null | Value::Array(_) | Value::Object(_) => None,
        other => Some(other.to_string()),
    }
}

fn number(v: Option<&Value>) -> Option<f64> {
    kotlin::to_double_or_null(&words(v)?)
}

/// What a script answered, read as JSON.
fn parsed(text: &str) -> Result<Value, Fault> {
    serde_json::from_str(text)
        .map_err(|why| Fault::Said(format!("The page's script answered what cannot be read: {why}")))
}

fn typed<T: Typed>(text: &str) -> Result<T, Fault> {
    let config = Config { ignore_unknown_keys: true, coerce_input_values: true, ..Config::DEFAULT };
    kotlinx::decode(text, &config)
        .map_err(|why| Fault::Said(format!("The page's script answered what cannot be read: {why}")))
}

fn nothing(text: &str) -> bool {
    text == "null" || kotlin::is_blank(text)
}

/// Base64 as the browser writes it.
fn unbase64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let (mut bits, mut held) = (0_u32, 0_u32);
    let mut ended = false;
    for byte in text.bytes() {
        let six = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => {
                ended = true;
                continue;
            }
            _ => return None,
        };
        if ended {
            return None;
        }
        bits = bits << 6 | u32::from(six);
        held += 6;
        if held >= 8 {
            held -= 8;
            out.push((bits >> held & 0xff) as u8);
        }
    }
    (held < 6).then_some(out)
}

fn pictured(answer: &Value) -> Result<Vec<u8>, Fault> {
    let data = answer.get("data").and_then(Value::as_str).and_then(unbase64);
    data.ok_or_else(|| Fault::Said("No picture.".into()))
}

/// `ChromeSurface.launch`: `program` run on `profile`, its words written beside that folder, and its page taken hold of. `visible`
/// shows its window: the person logs in there, and can watch the study read. `extra` is a test's own. Every wait of it ends at
/// once when `stops` says so.
///
/// # Errors
///
/// Why it did not open, in words.
pub fn launch(
    program: &Path,
    profile: &Path,
    start: &str,
    visible: bool,
    extra: &[&str],
    stops: Stops,
) -> Result<Chrome, Fault> {
    let failed = |why: std::io::Error| Fault::Said(format!("The browser could not be started: {why}"));
    fs::create_dir_all(profile).map_err(failed)?;
    let port = profile.join(PORT);
    let _ = fs::remove_file(&port);
    let log = File::create(profile.parent().unwrap_or(profile).join("browser.log")).map_err(failed)?;
    let mut command = Command::new(program);
    command.args(extra).args(flags(profile, start, visible)).stdin(Stdio::null());
    command.stdout(log.try_clone().map_err(failed)?).stderr(log);
    let program = Program::keep(command.spawn().map_err(failed)?);
    let until = Instant::now() + STARTS;
    let (port, path) = loop {
        // Its two lines are not written at once.
        let said = fs::read_to_string(&port).unwrap_or_default();
        if let Some((number, path)) = said.split_once('\n').filter(|(_, path)| !path.is_empty()) {
            break (kotlin::trim(number).to_string(), kotlin::trim(path).to_string());
        }
        if stops() {
            return Err(Fault::Stopped);
        }
        if !program.runs() {
            let words = "The browser closed as it started (is another window of it using this profile?).";
            return Err(Fault::Said(words.into()));
        }
        if Instant::now() > until {
            return Err(Fault::Said("The browser did not open in time.".into()));
        }
        thread::sleep(LOOK);
    };
    let port = port.parse().map_err(|_| Fault::Said("The browser named no port.".into()))?;
    let tools = DevTools::open(port, &path, stops)?;
    let mut chrome = Chrome { program, tools, session: String::new(), ratio: 1.0 };
    chrome.attach()?;
    Ok(chrome)
}

impl Chrome {
    fn send(&self, method: &str, params: &Value) -> Result<Value, Fault> {
        self.tools.send(method, params, Some(&self.session).filter(|s| !s.is_empty()).map(String::as_str), ANSWERS)
    }

    fn send_browser(&self, method: &str, params: &Value) -> Result<Value, Fault> {
        self.tools.send(method, params, None, ANSWERS)
    }

    /// `expression` run in the page, its value as a string (JSON when the script made it so).
    fn eval(&self, expression: &str) -> Result<String, Fault> {
        let asked = json!({ "expression": expression, "returnByValue": true, "awaitPromise": true });
        let r = self.send("Runtime.evaluate", &asked)?;
        if let Some(why) = r.get("exceptionDetails").filter(|why| !why.is_null()) {
            let why = words(why.get("text")).unwrap_or_default();
            return Err(Fault::Said(format!("The page's script failed: {why}")));
        }
        Ok(match r.get("result").and_then(|result| result.get("value")) {
            None => String::new(),
            value => words(value).unwrap_or_else(|| value.map(Value::to_string).unwrap_or_default()),
        })
    }

    /// Asleep for `ms`, or until nobody wants what comes after.
    fn rests(&self, ms: u64) -> Result<(), Fault> {
        let until = Instant::now() + Duration::from_millis(ms);
        loop {
            if self.tools.stopped() {
                return Err(Fault::Stopped);
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return Ok(());
            }
            thread::sleep(left.min(LOOK));
        }
    }

    /// The browser's open pages, by target id.
    fn pages(&self) -> Result<Vec<String>, Fault> {
        let all = self.send_browser("Target.getTargets", &json!({}))?;
        let all = all.get("targetInfos").and_then(Value::as_array).cloned().unwrap_or_default();
        let pages = all.iter().filter(|target| target.get("type").and_then(Value::as_str) == Some("page"));
        Ok(pages.filter_map(|page| words(page.get("targetId"))).collect())
    }

    fn attach(&mut self) -> Result<(), Fault> {
        let named = |answer: &Value, what: &str| {
            words(answer.get(what)).ok_or_else(|| Fault::Said("The browser has no page to read in.".into()))
        };
        let page = match self.pages()?.into_iter().next() {
            Some(page) => page,
            None => named(&self.send_browser("Target.createTarget", &json!({ "url": "about:blank" }))?, "targetId")?,
        };
        let asked = json!({ "targetId": page, "flatten": true });
        self.session = named(&self.send_browser("Target.attachToTarget", &asked)?, "sessionId")?;
        self.send("Page.enable", &json!({}))?;
        self.send("Runtime.enable", &json!({}))?;
        // Nothing is ever downloaded, whatever a link or a page asks. Kotlin goes on where the browser will not promise it.
        self.send_browser("Browser.setDownloadBehavior", &json!({ "behavior": "deny" }))?;
        self.ratio = kotlin::to_double_or_null(&self.eval(scripts::RATIO)?).unwrap_or(1.0);
        Ok(())
    }

    /// Waits until the page has loaded and its text has stopped growing: a page may draw itself with scripts.
    fn settle(&mut self) -> Result<(), Fault> {
        self.rests(400)?;
        let (mut last, mut steady) = (-1.0, 0);
        let until = Instant::now() + SETTLES;
        while Instant::now() < until {
            let said = match self.eval(scripts::SETTLED) {
                Err(Fault::Stopped) => return Err(Fault::Stopped),
                said => said.ok().and_then(|text| parsed(&text).ok()),
            };
            let ready = said.as_ref().and_then(|s| words(s.get("ready"))).as_deref() == Some("complete");
            let size = said.as_ref().and_then(|s| number(s.get("size"))).unwrap_or(-1.0);
            steady = if ready && size.total_cmp(&last).is_eq() { steady + 1 } else { 0 };
            if steady >= 3 {
                break;
            }
            last = size;
            self.rests(500)?;
        }
        let ratio = self.eval(scripts::RATIO).ok().and_then(|text| kotlin::to_double_or_null(&text));
        self.ratio = ratio.unwrap_or(self.ratio);
        Ok(())
    }

    fn received(&mut self, url: &str, part: &str, within: Duration) -> Result<Received, Fault> {
        let (tells, finished) = sync_channel(1);
        let part = part.to_string();
        let mut wanted: Option<String> = None;
        self.tools.listen(Some(Box::new(move |method, params| match method {
            "Network.responseReceived" => {
                let response = params.get("response");
                let address = words(response.and_then(|r| r.get("url"))).unwrap_or_default();
                let status = number(response.and_then(|r| r.get("status"))).unwrap_or(0.0);
                if wanted.is_none() && address.contains(&part) && (200.0..=299.0).contains(&status) {
                    wanted = words(params.get("requestId"));
                }
            }
            "Network.loadingFinished" => {
                let id = words(params.get("requestId"));
                if let Some(id) = id.filter(|id| wanted.as_ref() == Some(id)) {
                    let _ = tells.try_send(id);
                }
            }
            _ => {}
        })));
        // The bodies the page receives stay readable while the page lives: up to 64 MB of them, a replay a few.
        let kept = json!({ "maxTotalBufferSize": 64 * 1024 * 1024, "maxResourceBufferSize": 32 * 1024 * 1024 });
        self.send("Network.enable", &kept)?;
        self.open(url, None)?;
        let id = match self.tools.wait(&finished, within, String::new) {
            Ok(id) => Some(id),
            Err(Fault::Stopped) => return Err(Fault::Stopped),
            Err(Fault::Said(_)) => None,
        };
        let mut body = None;
        if let Some(id) = id {
            let session = Some(self.session.as_str());
            let asked = json!({ "requestId": id });
            let r = self.tools.send("Network.getResponseBody", &asked, session, Duration::from_mins(1))?;
            body = Some(in_words(&r, "body").ok_or_else(|| Fault::Said("The replay's data cannot be read.".into()))?);
        }
        Ok(Received { loaded: self.here()?, body })
    }
}

/// What an answer holds under `key`, as bytes, whichever way the browser wrote it.
fn in_bytes(answer: &Value, key: &str) -> Option<Vec<u8>> {
    let text = words(answer.get(key)).unwrap_or_default();
    let packed = words(answer.get("base64Encoded")).as_deref() == Some("true");
    if packed { unbase64(&text) } else { Some(text.into_bytes()) }
}

fn in_words(answer: &Value, key: &str) -> Option<String> {
    in_bytes(answer, key).map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
}

/// The frame of a page's tree that holds `url`.
fn frame_of(node: &Value, url: &str) -> Option<String> {
    let frame = words(node.get("frame")?.get("id"))?;
    let all = |key: &str| node.get(key).and_then(Value::as_array).into_iter().flatten();
    if all("resources").any(|r| words(r.get("url")).as_deref() == Some(url)) {
        return Some(frame);
    }
    all("childFrames").find_map(|child| frame_of(child, url))
}

impl WebSurface for Chrome {
    fn open(&mut self, url: &str, referrer: Option<&str>) -> Result<Loaded, Fault> {
        let mut asked = json!({ "url": url });
        if let (Some(referrer), Some(asked)) = (referrer, asked.as_object_mut()) {
            asked.insert("referrer".into(), referrer.into());
        }
        let r = self.send("Page.navigate", &asked)?;
        // The browser's own reason a page did not load.
        if let Some(why) = words(r.get("errorText")).filter(|why| !kotlin::is_blank(why)) {
            return Err(Fault::Said(format!("The page did not load ({why}): {url}")));
        }
        self.settle()?;
        self.here()
    }

    fn here(&mut self) -> Result<Loaded, Fault> {
        let at = parsed(&self.eval(scripts::HERE)?)?;
        let said = |key: &str| words(at.get(key)).unwrap_or_default();
        Ok(Loaded { url: said("url"), title: said("title") })
    }

    fn asks_login(&mut self) -> bool {
        self.eval(scripts::ASKS_LOGIN).is_ok_and(|said| said == "true")
    }

    fn open_receiving(&mut self, url: &str, part: &str, within: Duration) -> Result<Received, Fault> {
        let received = self.received(url, part, within);
        self.tools.listen(None);
        let _ = self.send("Network.disable", &json!({}));
        received
    }

    fn html(&mut self) -> Result<String, Fault> {
        self.eval(scripts::HTML)
    }

    fn links(&mut self) -> Result<Vec<(String, String)>, Fault> {
        let all = parsed(&self.eval(scripts::LINKS)?)?;
        let pair = |pair: &Value| Some((words(pair.get(0))?, words(pair.get(1))?));
        Ok(all.as_array().into_iter().flatten().filter_map(pair).collect())
    }

    fn elements(&mut self) -> Result<Vec<PageElement>, Fault> {
        typed(&self.eval(scripts::ELEMENTS)?)
    }

    fn element_at(&mut self, x: i32, y: i32) -> Result<Option<PageElement>, Fault> {
        let raw = self.eval(&scripts::at(f64::from(x) / self.ratio, f64::from(y) / self.ratio))?;
        if nothing(&raw) { Ok(None) } else { typed(&raw).map(Some) }
    }

    fn click(&mut self, handle: i32) -> Result<(), Fault> {
        let raw = self.eval(&scripts::centre(handle))?;
        if nothing(&raw) {
            return Err(Fault::Said("That element is gone: read the page's elements again.".into()));
        }
        let at = parsed(&raw)?;
        // The press lands on whatever is on top at that point: only ever on the element the guard looked at.
        if let Some(what) = words(at.get("covered")) {
            return Err(Fault::Said(format!("Something else is over that element ({what}): it was not pressed.")));
        }
        let place = number(at.get("x")).zip(number(at.get("y")));
        let (x, y) = place.ok_or_else(|| Fault::Said("That element has no place on the page.".into()))?;
        let before = self.pages();
        self.rests(150)?;
        for kind in ["mouseMoved", "mousePressed", "mouseReleased"] {
            let mut press = json!({ "type": kind, "x": x, "y": y });
            if let Some(press) = press.as_object_mut().filter(|_| kind != "mouseMoved") {
                press.insert("button".into(), "left".into());
                press.insert("clickCount".into(), 1.into());
            }
            self.send("Input.dispatchMouseEvent", &press)?;
        }
        self.settle()?;
        // A press that opened a tab or a window of its own: closed, for the study reads the one page it was given. Where the
        // pages before are not known none is, or it would be that one.
        if let (Ok(before), Ok(after)) = (before, self.pages()) {
            for page in after.iter().filter(|page| !before.contains(page)) {
                let _ = self.send_browser("Target.closeTarget", &json!({ "targetId": page }));
            }
        }
        Ok(())
    }

    fn scroll(&mut self, down: bool) -> Result<(), Fault> {
        self.eval(&scripts::scroll(down))?;
        self.rests(700)
    }

    fn screenshot(&mut self) -> Result<Vec<u8>, Fault> {
        pictured(&self.send("Page.captureScreenshot", &json!({ "format": "png" }))?)
    }

    fn has_video(&mut self) -> Result<bool, Fault> {
        Ok(self.eval(scripts::VIDEO)? == "true")
    }

    fn pictures(&mut self) -> Vec<PageImage> {
        self.eval(scripts::PICTURES).and_then(|text| typed(&text)).unwrap_or_default()
    }

    fn marked_html(&mut self) -> Result<String, Fault> {
        let marked = self.eval(scripts::MARKED_HTML)?;
        if kotlin::is_blank(&marked) { self.html() } else { Ok(marked) }
    }

    fn resource(&mut self, url: &str) -> Result<Option<Vec<u8>>, Fault> {
        let tree = self.send("Page.getResourceTree", &json!({}))?;
        let Some(frame) = tree.get("frameTree").and_then(|tree| frame_of(tree, url)) else { return Ok(None) };
        match self.send("Page.getResourceContent", &json!({ "frameId": frame, "url": url })) {
            Err(Fault::Stopped) => Err(Fault::Stopped),
            Err(Fault::Said(_)) => Ok(None),
            Ok(r) => Ok(r.get("content").and_then(|_| in_bytes(&r, "content"))),
        }
    }

    fn video(&mut self) -> Result<Option<Video>, Fault> {
        let raw = self.eval(scripts::VIDEO_INFO)?;
        if nothing(&raw) {
            return Ok(None);
        }
        let v = parsed(&raw)?;
        let far = |key: &str| number(v.get(key)).unwrap_or(0.0);
        let is = |key: &str| words(v.get(key)).as_deref() == Some("true");
        Ok(Some(Video {
            frame: words(v.get("frame")).unwrap_or_default(),
            duration: far("duration"),
            time: far("time"),
            ended: is("ended"),
            paused: is("paused"),
            protected: is("drm"),
            x: far("x"),
            y: far("y"),
            w: far("w"),
            h: far("h"),
        }))
    }

    fn captions(&mut self) -> Result<Vec<(f64, String)>, Fault> {
        let all = parsed(&self.eval(scripts::CAPTIONS)?)?;
        let cue = |cue: &Value| Some((number(cue.get(0))?, words(cue.get(1))?));
        Ok(all.as_array().into_iter().flatten().filter_map(cue).collect())
    }

    fn listen(&mut self, rate: f64) -> Result<String, Fault> {
        self.eval(&scripts::start_listening(rate))
    }

    fn take_sound(&mut self) -> Result<Vec<Vec<u8>>, Fault> {
        let all = parsed(&self.eval(scripts::TAKE_SOUND)?)?;
        let piece = |piece: &Value| piece.as_str().and_then(unbase64);
        let all: Option<Vec<Vec<u8>>> = all.as_array().into_iter().flatten().map(piece).collect();
        all.ok_or_else(|| Fault::Said("The recorded sound cannot be read.".into()))
    }

    fn stop_listening(&mut self) -> Result<(), Fault> {
        self.eval(scripts::STOP_LISTENING).map(drop)
    }

    fn video_frame(&mut self, scale: f64) -> Result<Option<Vec<u8>>, Fault> {
        let Some(v) = self.video()?.filter(|v| v.frame.is_empty() && v.w >= 8.0 && v.h >= 8.0) else {
            return Ok(None);
        };
        let clip = json!({ "x": v.x.max(0.0), "y": v.y.max(0.0), "width": v.w, "height": v.h, "scale": scale });
        let asked = json!({ "format": "jpeg", "quality": 75, "clip": clip });
        pictured(&self.send("Page.captureScreenshot", &asked)?).map(Some)
    }

    fn alive(&mut self) -> bool {
        self.program.runs() && !self.tools.closed()
    }

    fn close(&mut self) {
        self.tools.bid_close();
        self.program.waits(CLOSES);
        self.tools.shut();
        end(&self.program.0);
    }
}

impl Drop for Chrome {
    fn drop(&mut self) {
        // Closed as a person closes it where it can be: an ended browser's profile is mended when it next starts.
        if self.alive() {
            self.close();
        }
        self.tools.shut();
    }
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::{candidates, unbase64};

    #[test]
    fn every_system_is_looked_through_in_kotlins_order() {
        let said = |name: &str| match name {
            "PATH" => Some(PathBuf::from("/usr/bin:made/up:/opt/bin")),
            "HOME" => Some("/home/robin".into()),
            "ProgramFiles" => Some("P".into()),
            "LOCALAPPDATA" => Some("L".into()),
            _ => None,
        };
        let linux = candidates("linux", &said);
        assert_eq!(linux.len(), 7 * 3, "a folder not named whole is passed over");
        assert_eq!(
            &linux[..3],
            ["/usr/bin/google-chrome", "/opt/bin/google-chrome", "/snap/bin/google-chrome"].map(Path::new)
        );
        assert_eq!(linux[20], Path::new("/snap/bin/brave-browser"));
        let mac = candidates("macos", &said);
        assert_eq!(mac[1], Path::new("/home/robin/Applications/Google Chrome.app/Contents/MacOS/Google Chrome"));
        assert_eq!((mac.len(), mac[4].as_path()), (8, Path::new("/Applications/Chromium.app/Contents/MacOS/Chromium")));
        let windows = candidates("windows", &said);
        assert_eq!(windows.len(), 8, "what the system does not name is passed over");
        assert!(windows[1].ends_with("Microsoft/Edge/Application/msedge.exe") && windows[4].starts_with("L"));
    }

    #[test]
    fn base64_is_read_whole_or_not_at_all() {
        for (text, bytes) in
            [("", &b""[..]), ("bQ==", b"m"), ("bWE=", b"ma"), ("bWFk", b"mad"), ("+/8A", &[251, 255, 0])]
        {
            assert_eq!(unbase64(text).as_deref(), Some(bytes), "{text}");
        }
        for text in ["b", "bWFkb", "bQ==bQ==", "b W=", "b-_A"] {
            assert_eq!(unbase64(text), None, "{text}");
        }
    }
}
