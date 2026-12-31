//! The study's browser against pages served here (`ChromeSurfaceTest`): a real Chromium with no window, the one
//! `NEUE_TEST_CHROME` names or the one this computer has. Where there is none, each test says so and passes. Linux and the Mac
//! alone: the pages are made up, and nothing off this computer is asked for.
#![cfg(unix)]
#![allow(clippy::disallowed_types)]

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use neue_core::ai::course::browse_guard::{self, PageElement};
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
<button onclick="setTimeout(() => window.open('/guide'), 2500)">A late window</button>
<div style="position:relative;width:200px;height:40px"><button style="width:200px;height:40px">Under</button>
<div style="position:absolute;inset:0;background:#fff">A cover</div></div>
<script>document.body.insertAdjacentHTML('beforeend', '<p>Drawn by a script.</p>')</script></body></html>"#;

/// A page that is another as the button goes down on it.
const MOVES: &str = r#"<html><head><title>One</title></head><body>
<button onmousedown="history.pushState(null, '', '?lesson=2')" onclick="document.body.append('Clicked.')">Next words</button>
<button onclick="document.body.append('Still here.')">These words</button></body></html>"#;

/// Links that are links, and links that are buttons.
const LINKS: &str = r##"<html><head><title>Links</title></head><body>
<p><a href="/guide" title="Buy it">Plain</a></p><p><a href="/guide" onclick="return true">Own script</a></p>
<p><a href="#" aria-label="More" title="of it">Hash</a></p><p><a href="">Empty</a></p><p><a href="/links#part">Itself</a></p>
<p><a href="javascript:void(0)">No address</a></p><p><a href="/links?p=2">Another page</a></p><p><button title="Buy it">Button</button></p>
</body></html>"##;

const WATCH: &str = r#"<html><head><title>Replay</title></head><body><p>Loading the replay.</p><script>setTimeout(function () {
var xhr = new XMLHttpRequest(); xhr.open("POST", "/view-replay?id=1-11", true);
xhr.onreadystatechange = function () { if (xhr.readyState == 4) document.body.insertAdjacentHTML('beforeend', '<p>Loaded.</p>') };
xhr.send(new FormData()); }, 1500)</script></body></html>"#;

/// Logins that no field and no English word of the page itself shows, and pages that only look like one.
const LOGINS: [(&str, &str, bool); 8] = [
    (
        "/in/shadow",
        "<div id=a></div><script>a.attachShadow({mode: 'open'}).innerHTML = '<input type=password>'</script>",
        true,
    ),
    ("/in/frame", "<iframe src=/login width=400 height=300></iframe>", true),
    ("/in/words", "<p>Bienvenido.</p><button> Iniciar sesión </button>", true),
    ("/in/ja", "<a href=/login>ログイン</a>", true),
    ("/in/member", "<a href=/login>ログイン</a><button style='display:none'>ログアウト</button>", false),
    ("/in/hidden", "<iframe src=/login width=400 height=300 style='display:none'></iframe><p>A guide.</p>", false),
    ("/in/told", "<p>Log in</p><a href=/guide>How to log in to the lantern</a>", false),
    ("/in/away", "<iframe src=OTHER/account/sign-in width=400 height=300></iframe>", true),
];

/// A page whose next part comes a moment after its end is reached: five parts, or without an end.
const GROWS: &str = r"<html><head><title>Grows</title></head><body><div id=all></div><script>
let n = 0, busy = false; const last = location.search ? 1e9 : 5;
const more = () => { n++; all.insertAdjacentHTML('beforeend', `<div style='height:1500px'><p>Part ${n}.</p><a href='/part/${n}'>Lesson ${n}</a></div>`); busy = false; };
more();
addEventListener('scroll', () => { if (busy || n >= last || innerHeight + scrollY < document.body.scrollHeight - 50) return; busy = true; setTimeout(more, 400); });
</script></body></html>";

/// A page that has loaded, and then shows a picture which takes its time.
const LATE: &str = r"<html><head><title>Late</title></head><body><p>A picture is on its way.</p><script>
addEventListener('load', () => setTimeout(() => { const i = new Image(200, 200); i.src = '/late.svg'; document.body.append(i) }, 100))
</script></body></html>";

const LOGIN: &str = r#"<html><head><title>Members</title></head><body><a href="/x">Log in</a></body></html>"#;
const MEMBER: &str =
    r#"<html><head><title>Yours</title></head><body><a href="/x">Log in</a> <a href="/y">Log out</a></body></html>"#;
const VIDEO: &str = r#"<html><head><title>Video</title></head><body><iframe src="/player/7" width="300" height="200"></iframe></body></html>"#;
/// A page that films itself for seven seconds and plays that: a video whose sound can be recorded, with nothing fetched.
const FILM: &str = r"<html><head><title>Film</title></head><body><script>(async () => {
const c = document.createElement('canvas'); c.width = 320; c.height = 200; const g = c.getContext('2d');
let n = 0; const draws = setInterval(() => { g.fillStyle = (n++ % 2) ? '#fff' : '#000'; g.fillRect(0, 0, 320, 200) }, 40);
const a = new AudioContext(), o = a.createOscillator(), d = a.createMediaStreamDestination(); o.connect(d); o.start();
const s = c.captureStream(25); d.stream.getAudioTracks().forEach(t => s.addTrack(t));
const r = new MediaRecorder(s, {mimeType: 'video/webm'}), all = []; r.ondataavailable = e => all.push(e.data);
r.onstop = () => { clearInterval(draws); const v = document.createElement('video'); v.width = 320; v.height = 200;
v.src = URL.createObjectURL(new Blob(all, {type: 'video/webm'})); document.body.append(v); document.body.append('Ready.') };
r.start(); setTimeout(() => r.stop(), 7000) })()</script></body></html>";
/// Six seconds of a drawn picture and no sound, and pages that show it: as their own, and as another site's.
const SILENT: &[u8] = include_bytes!("silent.webm");
const SHOWN: [(&str, &str); 2] = [
    ("/silent", "<video src=/silent.webm width=320 height=200></video>"),
    ("/apart", "<video src=OTHER/silent.webm width=320 height=200></video>"),
];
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
            ("/moves", ("text/html", MOVES)),
            ("/links", ("text/html", LINKS)),
            ("/replay", ("text/html", WATCH)),
            ("/view-replay", ("text/plain", REPLAY)),
            ("/login", ("text/html", LOGIN)),
            ("/member", ("text/html", MEMBER)),
            ("/video", ("text/html", VIDEO)),
            ("/film", ("text/html", FILM)),
            ("/big.svg", ("image/svg+xml", PICTURE)),
            ("/late", ("text/html", LATE)),
            ("/grows", ("text/html", GROWS)),
            ("/late.svg", ("image/svg+xml", PICTURE)),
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
    if path == "/late.svg" {
        thread::sleep(Duration::from_secs(4));
    }
    // The same place under its other name is another site.
    let port = guest.local_addr().expect("its place").port();
    let shown = LOGINS.map(|(at, page, _)| (at, page)).into_iter().chain(SHOWN).find(|(at, _)| *at == path);
    let shown = shown.map(|(_, page)| page.replace("OTHER", &format!("http://localhost:{port}")));
    let (kind, page) = pages.get(path.as_str()).copied().unwrap_or(("text/html", "<html><body>Nothing</body></html>"));
    let page = shown.as_deref().unwrap_or(page).as_bytes();
    let (kind, page) = if path == "/silent.webm" { ("video/webm", SILENT) } else { (kind, page) };
    let head = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {kind}; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        page.len()
    );
    let _ = guest.write_all(head.as_bytes()).and_then(|()| guest.write_all(page));
}

fn chrome() -> Option<PathBuf> {
    let named = std::env::var("NEUE_TEST_CHROME").ok().and_then(|path| finder::find(&path));
    let found = named.or_else(|| finder::find("/opt/pw-browsers/chromium")).or_else(|| finder::find(""));
    if found.is_none() {
        println!("No Chromium here: skipped.");
    }
    found
}

/// What a press may reach: anything.
#[allow(clippy::unnecessary_wraps)]
fn yes(_: &[PageElement]) -> Result<Option<String>, String> {
    Ok(None)
}

fn replays(from: &str) -> bool {
    from.contains("view-replay")
}

fn never() -> Stop {
    Stop::new()
}

/// One browser starts at a time: nine at once are more than a small machine has room for, and nothing here is about their start.
static STARTS: Mutex<()> = Mutex::new(());

fn begun(program: &std::path::Path, folder: &std::path::Path, stop: &Stop) -> Browser {
    let _one = STARTS.lock().unwrap_or_else(PoisonError::into_inner);
    let profile = folder.join("profile");
    let launched = || {
        let how = Launch { program, profile: &profile, start: "about:blank", visible: false, extra: &["--no-sandbox"] };
        browser::launch(how, stop.clone())
    };
    // The computer's own browser may stand still as it starts, which says nothing of what is asked here: the app ends it and says
    // so, and it is started again as a person would, three times at most.
    let still = |b: &Result<Browser, String>| b.as_ref().is_err_and(|why| why.contains("did not answer"));
    (0..2).map(|_| launched()).find(|b| !still(b)).unwrap_or_else(launched).expect("the browser")
}

#[test]
fn the_studys_browser_reads_a_guide_and_presses_what_reveals_it() {
    let Some(program) = chrome() else { return };
    let (pages, folder) = (Pages::open(), tempfile::tempdir().expect("a folder"));
    let at = |path: &str| format!("{}{path}", pages.base);
    let b = begun(&program, folder.path(), &never());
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
    assert_eq!(browse_guard::click_refusal(named("Show more"), &course, false), None);
    assert_eq!(
        b.press(named("Show more").handle, &|_| Ok(Some("Not that one.".into()))),
        Ok(Some("Not that one.".into()))
    );
    assert!(!b.html().expect("its page").contains("display: block"), "judged, and not pressed");
    assert_eq!(b.press(named("Show more").handle, &yes), Ok(None));
    assert!(b.html().expect("its page").contains("display: block"));
    let over = b.press(named("Under").handle, &yes).expect_err("covered");
    assert!(over.starts_with("Something else is over that element (div A cover)"), "{over}");
    assert!(b.press(987, &yes).expect_err("not there").starts_with("That element is gone"));
    // A window a press opens is closed, and the study's own page stays as it was.
    assert_eq!(b.press(named("Another window").handle, &yes), Ok(None));
    assert_eq!(b.here().expect("here").title, "Going first");
    // One that comes later is closed before a picture, and every picture after it is of the study's page.
    assert_eq!(b.press(named("A late window").handle, &yes), Ok(None));
    thread::sleep(Duration::from_secs(3));
    assert!(b.screenshot().is_ok_and(|png| png.starts_with(b"\x89PNG")));
    b.scroll(true).expect("scrolled");

    let png = b.screenshot().expect("a picture");
    assert!(png.len() > 1_000 && png.starts_with(b"\x89PNG"));
    assert!(b.element_at(1, 1).expect("asked").is_none(), "nothing to press in the corner");
    assert!(b.alive() && !b.has_video().expect("asked"));
    b.close();
    assert!(!b.alive());
    assert_eq!(b.here().expect_err("closed"), "The browser was closed.");
}

/// On a busy computer the guide's own picture was once being received again as it was asked for, and was lost without a word.
#[test]
fn a_picture_still_on_its_way_is_waited_for() {
    let Some(program) = chrome() else { return };
    let (pages, folder) = (Pages::open(), tempfile::tempdir().expect("a folder"));
    let b = begun(&program, folder.path(), &never());
    b.open(&format!("{}/late", pages.base), None).expect("the page");
    let late = b.resource(&format!("{}/late.svg", pages.base)).expect("asked");
    assert_eq!(late.as_deref(), Some(PICTURE.as_bytes()));
}

/// The button comes up where it went down or presses nothing: a page that moved under it is read again, and never clicked.
#[test]
fn a_page_that_moves_as_it_is_pressed_is_not_pressed() {
    let Some(program) = chrome() else { return };
    let (pages, folder) = (Pages::open(), tempfile::tempdir().expect("a folder"));
    let b = begun(&program, folder.path(), &never());
    b.open(&format!("{}/moves", pages.base), None).expect("the page");
    let shown = b.elements().expect("what can be pressed");
    let named = |words: &str| shown.iter().find(|e| e.text == words).expect("the button").handle;
    assert_eq!(b.press(named("These words"), &yes), Ok(None));
    assert!(b.html().expect("its page").contains("Still here."));
    let why = b.press(named("Next words"), &yes).expect_err("it moved");
    assert!(why.starts_with("The page went on to another as it was pressed"), "{why}");
    assert!(b.here().expect("here").url.ends_with("/moves?lesson=2"));
    // On the page it moved to, the same button is that page's own.
    assert!(
        !b.html().expect("its page").contains(">Clicked.")
            && !b.html().expect("its page").contains("Still here.Clicked.")
    );
}

/// A link that is a button is known as one by all three of the scripts that name what can be pressed.
#[test]
fn a_link_that_is_a_button_is_known_as_one() {
    let Some(program) = chrome() else { return };
    let (pages, folder) = (Pages::open(), tempfile::tempdir().expect("a folder"));
    let b = begun(&program, folder.path(), &never());
    b.open(&format!("{}/links", pages.base), None).expect("the page");
    let shown = b.elements().expect("what can be pressed");
    let told: Vec<_> = shown.iter().map(|e| (e.text.as_str(), e.acts, e.label.as_str())).collect();
    let expected = [
        ("Plain", false, "Buy it"),
        ("Own script", true, ""),
        ("Hash", true, "More of it"),
        ("Empty", true, ""),
        ("Itself", true, ""),
        ("No address", true, ""),
        ("Another page", false, ""),
        ("Button", false, "Buy it"),
    ];
    assert_eq!(told, expected);
    for e in &shown {
        let heard = std::cell::RefCell::new(Vec::new());
        let judge = |all: &[PageElement]| {
            heard.borrow_mut().extend(all.first().cloned());
            Ok(Some("Not that one.".to_string()))
        };
        assert_eq!(b.press(e.handle, &judge), Ok(Some("Not that one.".into())));
        let first = heard.into_inner().into_iter().next().expect("judged");
        assert_eq!((first.acts, first.label), (e.acts, e.label.clone()), "{}", e.text);
    }
    let found = (0..40).filter_map(|n| b.element_at(12, 5 + n * 10).expect("asked")).collect::<Vec<_>>();
    let found: Vec<_> = found.into_iter().filter(|e| e.tag == "a").collect();
    assert!(found.iter().any(|e| e.acts) && found.iter().any(|e| !e.acts));
    for e in &found {
        assert!(expected.contains(&(e.text.as_str(), e.acts, e.label.as_str())), "{e:?}");
    }
}

fn course() -> Course {
    neue_core::kotlinx::constant(r#"{"id":"c","start":"https://guides.example/x"}"#)
}

/// A login in a part of the page that is its own, in a frame, and in another language; and what is none.
#[test]
fn a_login_is_seen_wherever_it_stands() {
    let Some(program) = chrome() else { return };
    let (pages, folder) = (Pages::open(), tempfile::tempdir().expect("a folder"));
    let b = begun(&program, folder.path(), &never());
    for (path, _, asks) in LOGINS {
        b.open(&format!("{}{path}", pages.base), None).expect("a page");
        assert_eq!(b.asks_login(), Ok(asks), "{path}");
    }
}

/// A page that brings its next part as its end is reached is read whole, its links and its words; one without an end is left.
#[test]
fn a_page_that_grows_as_it_is_scrolled_is_read_to_its_end() {
    let Some(program) = chrome() else { return };
    let (pages, folder) = (Pages::open(), tempfile::tempdir().expect("a folder"));
    let b = begun(&program, folder.path(), &never());
    b.open(&format!("{}/grows", pages.base), None).expect("a page");
    let links = b.links().expect("asked");
    assert_eq!(
        links.iter().map(|(words, _)| words.as_str()).collect::<Vec<_>>(),
        ["Lesson 1", "Lesson 2", "Lesson 3", "Lesson 4", "Lesson 5"]
    );
    let began = Instant::now();
    assert_eq!(b.links().expect("asked").len(), 5);
    assert!(began.elapsed() < Duration::from_secs(1), "scrolled once");
    b.open(&format!("{}/grows", pages.base), None).expect("a page");
    b.pictures();
    assert!(b.marked_html().expect("asked").contains("Part 5."));
    b.open(&format!("{}/grows?ever", pages.base), None).expect("a page");
    let began = Instant::now();
    assert!(b.links().expect("asked").len() > 5);
    assert!(began.elapsed() < Duration::from_secs(28), "{:?}", began.elapsed());
}

/// A person may open a tab of their own over the study's page: it is in view to itself all the same, or it would not grow as it is scrolled.
#[test]
fn a_page_behind_another_tab_is_read_whole_too() {
    let Some(program) = chrome() else { return };
    let (pages, folder) = (Pages::open(), tempfile::tempdir().expect("a folder"));
    let b = begun(&program, folder.path(), &never());
    b.open(&format!("{}/grows", pages.base), None).expect("a page");
    let mut said = [0; 15];
    let port = std::fs::read_to_string(folder.path().join("profile/DevToolsActivePort")).expect("the port");
    let mut asks = TcpStream::connect(("127.0.0.1", port.lines().next().expect("a port").parse().expect("a number")))
        .expect("the browser");
    asks.write_all(b"PUT /json/new?about:blank HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n\r\n")
        .expect("asked");
    asks.read_exact(&mut said).expect("answered");
    assert_eq!(&said, b"HTTP/1.1 200 OK", "a tab over it");
    assert_eq!(b.links().expect("asked").len(), 5);
}

#[test]
fn what_a_page_itself_receives_is_kept_and_a_login_and_a_player_are_seen() {
    let Some(program) = chrome() else { return };
    let (pages, folder) = (Pages::open(), tempfile::tempdir().expect("a folder"));
    let at = |path: &str| format!("{}{path}", pages.base);
    let b = begun(&program, folder.path(), &never());
    let (loaded, body) = b.open_receiving(&at("/replay"), &replays, Duration::from_secs(20)).expect("the replay");
    assert_eq!((loaded.url, body.as_deref()), (at("/replay"), Some(REPLAY)));
    let (_, none) = b.open_receiving(&at("/guide"), &replays, Duration::from_millis(1_500)).expect("the guide");
    assert_eq!(none, None, "nothing asked for, nothing kept, and the wait ends");
    b.open(&at("/login"), None).expect("a page");
    assert_eq!(b.asks_login(), Ok(true));
    b.open(&at("/member"), None).expect("a page");
    assert_eq!(b.asks_login(), Ok(false), "a way to log out is somebody logged in");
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
fn a_videos_sound_is_recorded_as_it_plays() {
    let Some(program) = chrome() else { return };
    let (pages, folder) = (Pages::open(), tempfile::tempdir().expect("a folder"));
    let b = begun(&program, folder.path(), &never());
    b.open(&format!("{}/film", pages.base), None).expect("a page");
    let until = Instant::now() + Duration::from_secs(40);
    while !b.has_video().expect("asked") && Instant::now() < until {
        thread::sleep(Duration::from_millis(200));
    }
    assert_eq!(b.listen(1.0).expect("asked"), "ok");
    // Given up on where the film stands still, and not where a slow machine is long about it.
    let (mut sound, mut at, mut moved) = (Vec::new(), 0.0, Instant::now());
    while sound.is_empty() && moved.elapsed() < Duration::from_secs(40) {
        thread::sleep(Duration::from_millis(500));
        sound = b.take_sound().expect("asked");
        let time = b.video().expect("asked").map_or(0.0, |film| film.time);
        if time > at {
            (at, moved) = (time, Instant::now());
        }
    }
    assert!(
        sound.first().is_some_and(|piece| piece.starts_with(b"\x1aE\xdf\xa3")),
        "a webm's beginning, the film at {at} s: {:?}",
        sound.iter().map(|p| (p.len(), p.iter().take(8).copied().collect::<Vec<_>>())).collect::<Vec<_>>()
    );
    b.stop_listening().expect("stopped");
    let frame = b.video_frame(1.0).expect("asked").expect("a picture of it");
    assert!(frame.starts_with(b"\xff\xd8\xff"));
}

/// A film with no sound is played for its pictures, and so is one whose sound the browser may not have.
#[test]
fn a_film_whose_sound_cannot_be_had_is_played_all_the_same() {
    let Some(program) = chrome() else { return };
    let (pages, folder) = (Pages::open(), tempfile::tempdir().expect("a folder"));
    let b = begun(&program, folder.path(), &never());
    for (path, says) in [("/silent", "silent"), ("/apart", "unheard: SecurityError")] {
        b.open(&format!("{}{path}", pages.base), None).expect("a page");
        let said = b.listen(1.5).expect("asked");
        assert!(said.starts_with(says), "{path}: {said}");
        let until = Instant::now() + Duration::from_secs(30);
        while b.video().expect("asked").expect("a film").time < 1.0 {
            assert!(Instant::now() < until, "{path} does not play");
            thread::sleep(Duration::from_millis(200));
        }
        assert!(b.video_frame(1.0).expect("asked").is_some(), "{path}");
        b.stop_listening().expect("stopped");
        assert_eq!(b.take_sound(), Ok(Vec::new()));
    }
}

#[test]
fn a_stop_ends_a_wait_at_once_and_none_is_left_running() {
    let Some(program) = chrome() else { return };
    let (pages, folder) = (Pages::open(), tempfile::tempdir().expect("a folder"));
    let stop = Stop::new();
    let b = begun(&program, folder.path(), &stop);
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(5));
        stop.stop();
    });
    let began = Instant::now();
    let why =
        b.open_receiving(&format!("{}/guide", pages.base), &|_| false, Duration::from_mins(1)).expect_err("stopped");
    assert_eq!(why, browser::STOPPED);
    assert!(began.elapsed() < Duration::from_secs(8), "{:?}", began.elapsed());
    // Once stopped, whatever is asked says so at once, and so does a browser begun after.
    assert_eq!(b.here().expect_err("stopped"), browser::STOPPED);
    // Its profile is free again as soon as it is let go of.
    drop(b);
    let again = begun(&program, folder.path(), &never());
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
    // A program that ends at once, where Linux has it or where a Mac does.
    let nothing = if std::path::Path::new("/bin/true").exists() { "/bin/true" } else { "/usr/bin/true" };
    let why = browser::launch(how(nothing), never()).expect_err("no browser");
    assert!(why.starts_with("The browser closed as it started"), "{why}");
    assert!(browser::launch(how("/never/there"), never()).is_err());
    for start in ["--load-extension=/tmp/x", "http://guides.example/", "file:///etc/passwd", ""] {
        let why = browser::launch(Launch { start, ..how(nothing) }, never()).expect_err("no page of a course's");
        assert!(why.starts_with("Only https pages are opened: "), "{why}");
    }
    assert_eq!(finder::find("/never/there"), None, "the person's own choice alone");
    assert_eq!(finder::find("/tmp"), None, "a folder is no program");
}

/// The study's own thread holds it, wherever it was begun.
#[test]
fn it_may_be_held_by_another_thread() {
    fn goes<T: Send>() {}
    goes::<Browser>();
}
