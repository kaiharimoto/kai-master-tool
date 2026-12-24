//! The study's browser against pages served here (`ChromeSurfaceTest`): a real Chromium with no window, the one
//! `NEUE_TEST_CHROME` names or the one this computer has. Where there is none, each test says so and passes. Linux and the Mac
//! alone: the pages are made up, and nothing off this computer is asked for.
#![cfg(unix)]
#![allow(clippy::disallowed_types)]

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use neue_core::ai::course::browse_guard;
use neue_core::ai::course::chapters;
use neue_core::ai::course::course::Course;
use neue_net::browser::{self, Browser, Launch, finder};
use neue_net::live::Stop;

const REPLAY: &str = r#"{"player1":{"username":"Joe"},"plays":[{"play":"Enter M1","username":"Joe"}]}"#;

const GUIDE: &str = r#"<html><head><title>Lantern Masterclass</title></head><body><h1>Lantern Masterclass</h1><p>By Joe.</p>
<a href="/guide/welcome">Welcome</a> <a href="/guide/going-first">Going first</a> <a href="/checkout">Buy the guide</a>
<img src="/big.svg" alt="The deck" width="200" height="200"></body></html>"#;

const FIRST: &str = r#"<html><head><title>Going first</title></head><body><h1>Going first</h1><p>Open with the Warden.</p>
<div id="more" style="display:none"><p>Then the Keeper.</p></div>
<button onclick="document.getElementById('more').style.display='block'">Show more</button>
<button onclick="window.open('/guide')">Another window</button>
<div style="position:relative;width:200px;height:40px"><button style="width:200px;height:40px">Under</button>
<div style="position:absolute;inset:0;background:#fff">A cover</div></div>
<script>document.body.insertAdjacentHTML('beforeend', '<p>Drawn by a script.</p>')</script></body></html>"#;

const WATCH: &str = r#"<html><head><title>Replay</title></head><body><p>Loading the replay.</p><script>setTimeout(function () {
var xhr = new XMLHttpRequest(); xhr.open("POST", "/view-replay?id=1-11", true);
xhr.onreadystatechange = function () { if (xhr.readyState == 4) document.body.insertAdjacentHTML('beforeend', '<p>Loaded.</p>') };
xhr.send(new FormData()); }, 1500)</script></body></html>"#;

const LOGIN: &str = r#"<html><head><title>Members</title></head><body><a href="/x">Log in</a></body></html>"#;
const MEMBER: &str =
    r#"<html><head><title>Yours</title></head><body><a href="/x">Log in</a> <a href="/y">Log out</a></body></html>"#;
const VIDEO: &str = r#"<html><head><title>Video</title></head><body><iframe src="/player/7" width="300" height="200"></iframe></body></html>"#;
const PICTURE: &str =
    r#"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200"><rect width="200" height="200"/></svg>"#;

/// The pages, served on this computer until it is let go of.
struct Pages {
    base: String,
    shut: Arc<AtomicBool>,
}

impl Pages {
    fn open() -> Self {
        let door = TcpListener::bind(("127.0.0.1", 0)).expect("a door");
        let port = door.local_addr().expect("its place").port();
        let shut = Arc::new(AtomicBool::new(false));
        let ended = shut.clone();
        let pages: HashMap<&str, (&str, &str)> = HashMap::from([
            ("/guide", ("text/html", GUIDE)),
            ("/guide/going-first", ("text/html", FIRST)),
            ("/replay", ("text/html", WATCH)),
            ("/view-replay", ("text/plain", REPLAY)),
            ("/login", ("text/html", LOGIN)),
            ("/member", ("text/html", MEMBER)),
            ("/video", ("text/html", VIDEO)),
            ("/big.svg", ("image/svg+xml", PICTURE)),
        ]);
        thread::spawn(move || {
            for guest in door.incoming() {
                if ended.load(Ordering::SeqCst) {
                    return;
                }
                let (Ok(guest), pages) = (guest, pages.clone()) else { continue };
                thread::spawn(move || serve(guest, &pages));
            }
        });
        Pages { base: format!("http://127.0.0.1:{port}"), shut }
    }
}

impl Drop for Pages {
    fn drop(&mut self) {
        self.shut.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect(self.base.trim_start_matches("http://"));
    }
}

fn serve(mut guest: TcpStream, pages: &HashMap<&str, (&str, &str)>) {
    let mut lines = BufReader::new(guest.try_clone().expect("the guest"));
    let (mut path, mut size) = (String::new(), 0);
    loop {
        let mut line = String::new();
        if lines.read_line(&mut line).unwrap_or(0) == 0 {
            return;
        }
        if path.is_empty() {
            path = line.split(' ').nth(1).unwrap_or_default().split('?').next().unwrap_or_default().to_string();
        }
        if let Some(n) = line.to_ascii_lowercase().strip_prefix("content-length:") {
            size = n.trim_ascii().parse().unwrap_or(0);
        }
        if line == "\r\n" {
            break;
        }
    }
    let mut body = vec![0; size];
    let _ = lines.read_exact(&mut body);
    let (kind, page) = pages.get(path.as_str()).copied().unwrap_or(("text/html", "<html><body>Nothing</body></html>"));
    let head = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {kind}; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        page.len()
    );
    let _ = guest.write_all(head.as_bytes()).and_then(|()| guest.write_all(page.as_bytes()));
}

fn chrome() -> Option<PathBuf> {
    let named = std::env::var("NEUE_TEST_CHROME").ok().and_then(|path| finder::find(&path));
    let found = named.or_else(|| finder::find("/opt/pw-browsers/chromium")).or_else(|| finder::find(""));
    if found.is_none() {
        println!("No Chromium here: skipped.");
    }
    found
}

fn never() -> Stop {
    Stop::new()
}

fn begun(program: &std::path::Path, folder: &std::path::Path, stop: Stop) -> Browser {
    let profile = folder.join("profile");
    let how = Launch { program, profile: &profile, start: "about:blank", visible: false, extra: &["--no-sandbox"] };
    browser::launch(how, stop).expect("the browser")
}

#[test]
fn the_studys_browser_reads_a_guide_and_presses_what_reveals_it() {
    let Some(program) = chrome() else { return };
    let (pages, folder) = (Pages::open(), tempfile::tempdir().expect("a folder"));
    let at = |path: &str| format!("{}{path}", pages.base);
    let b = begun(&program, folder.path(), never());
    let loaded = b.open(&at("/guide"), None).expect("the guide");
    assert_eq!((loaded.title.as_str(), loaded.url), ("Lantern Masterclass", at("/guide")));
    let list = chapters::from_links(&b.links().expect("links"), &at("/guide"));
    assert_eq!(list.iter().map(|c| c.title.as_str()).collect::<Vec<_>>(), ["Welcome", "Going first"]);

    // A page kept whole: its picture numbered, put in words where it stands, and its bytes the browser's own copy.
    let pictures = b.pictures();
    assert_eq!(pictures.len(), 1);
    assert_eq!((pictures[0].n, pictures[0].alt.as_str(), pictures[0].w), (1, "The deck", 200));
    assert!(b.marked_html().expect("marked").contains("[Picture 1: The deck]"));
    assert_eq!(b.resource(&pictures[0].src).expect("asked").as_deref(), Some(PICTURE.as_bytes()));
    assert_eq!(b.resource(&at("/never")).expect("asked"), None);

    // What a script drew is read; what is hidden is not, until it is pressed.
    b.open(&list[1].url, Some(&at("/guide"))).expect("the chapter");
    assert!(b.html().expect("its page").contains("Drawn by a script."));
    let shown = b.elements().expect("what can be pressed");
    let named = |words: &str| shown.iter().find(|e| e.text == words).expect("the button");
    let course = Course { start: at("/guide"), ..course() };
    assert_eq!(browse_guard::click_refusal(named("Show more"), &course), None);
    b.click(named("Show more").handle).expect("pressed");
    assert!(b.html().expect("its page").contains("display: block"));
    let over = b.click(named("Under").handle).expect_err("covered");
    assert!(over.starts_with("Something else is over that element (div A cover)"), "{over}");
    assert!(b.click(987).expect_err("not there").starts_with("That element is gone"));
    // A window a press opens is closed, and the study's own page stays as it was.
    b.click(named("Another window").handle).expect("pressed");
    assert_eq!(b.here().expect("here").title, "Going first");
    b.scroll(true).expect("scrolled");

    let png = b.screenshot().expect("a picture");
    assert!(png.len() > 1_000 && png.starts_with(b"\x89PNG"));
    assert!(b.element_at(1, 1).expect("asked").is_none(), "nothing to press in the corner");
    assert!(b.alive() && !b.has_video().expect("asked"));
    b.close();
    assert!(!b.alive());
    assert_eq!(b.here().expect_err("closed"), "The browser was closed.");
}

fn course() -> Course {
    neue_core::kotlinx::constant(r#"{"id":"c","start":"https://guides.example/x"}"#)
}

#[test]
fn what_a_page_itself_receives_is_kept_and_a_login_and_a_player_are_seen() {
    let Some(program) = chrome() else { return };
    let (pages, folder) = (Pages::open(), tempfile::tempdir().expect("a folder"));
    let at = |path: &str| format!("{}{path}", pages.base);
    let b = begun(&program, folder.path(), never());
    let (loaded, body) = b.open_receiving(&at("/replay"), "view-replay", Duration::from_secs(20)).expect("the replay");
    assert_eq!((loaded.url, body.as_deref()), (at("/replay"), Some(REPLAY)));
    let (_, none) = b.open_receiving(&at("/guide"), "view-replay", Duration::from_millis(1_500)).expect("the guide");
    assert_eq!(none, None, "nothing asked for, nothing kept, and the wait ends");
    b.open(&at("/login"), None).expect("a page");
    assert!(b.asks_login());
    b.open(&at("/member"), None).expect("a page");
    assert!(!b.asks_login(), "a way to log out is somebody logged in");
    b.open(&at("/video"), None).expect("a page");
    assert!(b.has_video().expect("asked"));
    let video = b.video().expect("asked").expect("a player");
    assert_eq!(video.frame, at("/player/7"));
    assert_eq!(b.captions().expect("asked"), []);
    assert_eq!(b.video_frame(1.0).expect("asked"), None, "another site's, which has no picture here");
    let why = b.open("http://127.0.0.1:1/none", None).expect_err("no such page");
    assert!(why.starts_with("The page did not load (net::ERR_"), "{why}");
}

#[test]
fn a_stop_ends_a_wait_at_once_and_none_is_left_running() {
    let Some(program) = chrome() else { return };
    let (pages, folder) = (Pages::open(), tempfile::tempdir().expect("a folder"));
    let stop = Stop::new();
    let b = begun(&program, folder.path(), stop.clone());
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(5));
        stop.stop();
    });
    let began = Instant::now();
    let why = b.open_receiving(&format!("{}/guide", pages.base), "never", Duration::from_mins(1)).expect_err("stopped");
    assert_eq!(why, browser::STOPPED);
    assert!(began.elapsed() < Duration::from_secs(8), "{:?}", began.elapsed());
    // Once stopped, whatever is asked says so at once, and so does a browser begun after.
    assert_eq!(b.here().expect_err("stopped"), browser::STOPPED);
    // Its profile is free again as soon as it is let go of.
    drop(b);
    let again = begun(&program, folder.path(), never());
    assert!(again.alive());
}

#[test]
fn one_that_is_not_a_browser_is_said() {
    let folder = tempfile::tempdir().expect("a folder");
    let how = |program: &'static str| Launch {
        program: std::path::Path::new(program),
        profile: folder.path(),
        start: "about:blank",
        visible: false,
        extra: &[],
    };
    let why = browser::launch(how("/bin/true"), never()).expect_err("no browser");
    assert!(why.starts_with("The browser closed as it started"), "{why}");
    assert!(browser::launch(how("/never/there"), never()).is_err());
    assert_eq!(finder::find("/never/there"), None, "the person's own choice alone");
    assert_eq!(finder::find("/tmp"), None, "a folder is no program");
}
