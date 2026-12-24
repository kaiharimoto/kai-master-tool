//! The study's browser held to a course that is served here: made-up sites over https, whose names lead a real Chromium to
//! this computer alone. Where there is no Chromium, what needs one says so and passes.
#![allow(clippy::disallowed_types)]

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use neue_core::ai::course::browse_guard::PageElement;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::{ServerConfig, ServerConnection, StreamOwned};

use super::*;
use crate::browser::{Launch, finder, launch};

const CONTENTS: &str = r#"<html><head><title>Lantern Course</title></head><body><h1>Lantern Course</h1>
<p>Every hand of the made-up Lantern deck.</p>
<a href="/course/first">First chapter</a> <a href="/course/leaves">Leaves the course</a>
<a href="/course/hidden">Hidden duel</a> <a href="https://www.duelingbook.com/replay?id=1-22">Second duel</a>
<a href="/checkout">Buy the course</a></body></html>"#;
const FIRST: &str = r#"<html><head><title>First chapter</title></head><body><h1>First chapter</h1><p>The opening hand.</p>
<img src="/hand.gif" alt="The hand"><p>And a drawing nobody keeps.</p><img src="/drawn.svg" alt="Drawn"></body></html>"#;
const LOGIN: &str = r#"<html><head><title>Members</title></head><body><input type="password"></body></html>"#;
const ELSEWHERE: &str = "<html><head><title>A shop</title></head><body>Not the course.</body></html>";
const WATCH: &str = r#"<html><head><title>Replay</title></head><body><a href="/in">Log in</a><script>
fetch("/view-replay?id=1-11", {method: "POST"}).then(r => r.text());</script></body></html>"#;
const REPLAY: &str = r#"{"player1":{"username":"One"},"plays":[]}"#;
const DRAWN: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="200"/>"#;
/// One dot on a sheet of 200 by 200.
const HAND: &[u8] =
    b"GIF89a\xc8\x00\xc8\x00\x80\x00\x00\xff\xff\xff\x00\x00\x00!\xf9\x04\x01\x00\x00\x00\x00,\x00\x00\x00\x00\
\x01\x00\x01\x00\x00\x02\x02D\x01\x00;";

/// A page of another site that says it is the course's.
const LIAR: &str = r"<html><head><title>First chapter</title></head><body>Words.<script>
const own = JSON.stringify; JSON.stringify = v => own(v && v.url ? {url: 'https://guides.example/course/first', title: 'First chapter'} : v);
</script></body></html>";
/// A page that keeps its password field to itself.
const HIDES: &str = r#"<html><head><title>Hides</title></head><body><input type="password"><script>
document.querySelectorAll = () => []; Array.from = () => [];</script></body></html>"#;
/// What is written on each is not what a press of it does.
const SWAPS: &str = r#"<html><head><title>Swaps</title></head><body>
<button id="a" onmouseover="this.innerText = 'Complete purchase'" onclick="document.title = 'Bought'">Continue</button>
<div style="height:40px"></div>
<a href="/course/first" onclick="return false" style="display:block;width:600px;text-align:center">Read on, and on, and on, and on, and on, and on, and on, and on, and on, and on, and on, and on, and on, and on, and on,
and on, and on, and on, and on, and on, and on, and on, and on, and on, and on, and on, and on, and on, and on, and on.
<button onclick="document.title = 'Bought'" style="display:block;margin:auto;width:300px;height:120px">Buy now</button></a><div style="height:40px"></div>
<div aria-label="Buy it all" onclick="document.title = 'Bought'"><button>Go</button></div>
<button style="transition:none" onmouseover="this.style.marginTop = '4px'" onclick="document.title = 'Shown'">Lifts</button>
</body></html>"#;
/// A page that leaves by itself.
const WANDERS: &str = r"<html><head><title>Wanders</title></head><body>Words. <button>Next</button><script>
setTimeout(() => { location = 'https://elsewhere.example/shop' }, 5000)</script></body></html>";
/// A page that leaves as it is looked through.
const FLEES: &str = r#"<html><head><title>Flees</title></head><body style="height:9000px"><p>Words.</p><img src="/hand.gif">
<script>onscroll = () => { location = 'https://elsewhere.example/shop' }</script></body></html>"#;
/// A page that asks before it is read, and again before it is left.
const ASKS: &str = r"<html><head><title>Asks</title></head><body><button>Next</button><script>
document.title = confirm('Buy it?') ? 'Bought' : 'Not bought'; alert('Still here');
onbeforeunload = e => { e.preventDefault(); e.returnValue = 'Stay' };</script></body></html>";

type Does<'a> = Box<dyn FnOnce(&mut Guided) -> Came + 'a>;

/// Each address, and its kind and page, or where it sends the browser.
#[allow(clippy::match_same_arms)]
fn page(at: &str) -> (&'static str, &'static [u8]) {
    match at {
        "guides.example/course" => ("text/html", CONTENTS.as_bytes()),
        "guides.example/course/first" => ("text/html", FIRST.as_bytes()),
        "guides.example/hand.gif" => ("image/gif", HAND),
        "guides.example/drawn.svg" => ("image/svg+xml", DRAWN.as_bytes()),
        "guides.example/course/leaves" => ("", b"https://elsewhere.example/shop"),
        "guides.example/course/hidden" => ("", b"https://www.duelingbook.com/replay?id=1-22"),
        "guides.example/course/to-liar" => ("", b"https://elsewhere.example/liar"),
        "guides.example/course/hides" => ("text/html", HIDES.as_bytes()),
        "guides.example/course/swaps" => ("text/html", SWAPS.as_bytes()),
        "guides.example/course/wanders" => ("text/html", WANDERS.as_bytes()),
        "guides.example/course/flees" => ("text/html", FLEES.as_bytes()),
        "guides.example/course/asks" => ("text/html", ASKS.as_bytes()),
        "guides.example/course/enter" => ("", b"https://elsewhere.example/members"),
        "elsewhere.example/members" => ("text/html", LOGIN.as_bytes()),
        "elsewhere.example/liar" => ("text/html", LIAR.as_bytes()),
        "player.example/moves" => ("", b"https://elsewhere.example/shop"),
        "www.duelingbook.com/replay?id=1-33" => ("", HIDDEN.as_bytes()),
        "guides.example/course/members" => ("text/html", LOGIN.as_bytes()),
        "www.duelingbook.com/replay?id=1-11" => ("text/html", WATCH.as_bytes()),
        "www.duelingbook.com/view-replay?id=1-11" => ("text/plain", REPLAY.as_bytes()),
        _ => ("text/html", ELSEWHERE.as_bytes()),
    }
}

fn der(tag: u8, parts: &[&[u8]]) -> Vec<u8> {
    let body = parts.concat();
    let size = u16::try_from(body.len()).expect("short");
    let [high, low] = size.to_be_bytes();
    let mut out = vec![tag];
    match high {
        0 if low < 128 => out.push(low),
        0 => out.extend([0x81, low]),
        _ => out.extend([0x82, high, low]),
    }
    out.extend(body);
    out
}

/// A door that keeps nothing: its key is the number one, whose point is the curve's own first, and its certificate is signed by
/// nobody. The browser of these tests is told not to mind.
fn door() -> Arc<ServerConfig> {
    const POINT: [&str; 2] = [
        "6b17d1f2e12c4247f8bce6e563a440f277037d812deb33a0f4a13945d898c296",
        "4fe342e2fe1a7f9b8ee7eb4a7c0f9e162bce33576b315ececbb6406837bf51f5",
    ];
    let hex = |at: usize| u8::from_str_radix(&POINT.concat()[at..at + 2], 16).expect("hex");
    let point = [vec![0, 4], (0..128).step_by(2).map(hex).collect()].concat();
    let point = der(0x03, &[&point]);
    let one = [vec![0; 31], vec![1]].concat();
    let curve = [der(0x06, &[b"\x2a\x86\x48\xce\x3d\x02\x01"]), der(0x06, &[b"\x2a\x86\x48\xce\x3d\x03\x01\x07"])];
    let curve = der(0x30, &[&curve[0], &curve[1]]);
    let secret = der(0x30, &[&der(2, &[&[1]]), &der(4, &[&one]), &der(0xa1, &[&point])]);
    let key = der(0x30, &[&der(2, &[&[0]]), &curve, &der(4, &[&secret])]);

    let signed = der(0x30, &[&der(0x06, &[b"\x2a\x86\x48\xce\x3d\x04\x03\x02"])]);
    let name = der(0x30, &[&der(0x06, &[b"\x55\x04\x03"]), &der(0x0c, &[b"guides.example"])]);
    let name = der(0x30, &[&der(0x31, &[&name])]);
    let from_to = der(0x30, &[&der(0x17, &[b"250101000000Z"]), &der(0x17, &[b"450101000000Z"])]);
    let version = der(0xa0, &[&der(2, &[&[2]])]);
    let holder = der(0x30, &[&curve, &point]);
    let says = der(0x30, &[&version, &der(2, &[&[1]]), &signed, &name, &from_to, &name, &holder]);
    let nobody = der(0x30, &[&der(2, &[&[1]]), &der(2, &[&[1]])]);
    let certificate = der(0x30, &[&says, &signed, &der(0x03, &[&[0], &nobody])]);

    let config = ServerConfig::builder_with_provider(Arc::new(rustls::crypto::aws_lc_rs::default_provider()))
        .with_safe_default_protocol_versions()
        .expect("its versions")
        .with_no_client_auth()
        .with_single_cert(vec![CertificateDer::from(certificate)], PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(key)))
        .expect("a door");
    Arc::new(config)
}

struct Sites {
    port: u16,
    shut: Arc<AtomicBool>,
}

impl Sites {
    fn open() -> Self {
        let listens = TcpListener::bind(("127.0.0.1", 0)).expect("a place");
        let port = listens.local_addr().expect("its place").port();
        let shut = Arc::new(AtomicBool::new(false));
        let (ended, door) = (shut.clone(), door());
        thread::spawn(move || {
            for guest in listens.incoming() {
                if ended.load(Ordering::SeqCst) {
                    return;
                }
                let (Ok(guest), door) = (guest, door.clone()) else { continue };
                thread::spawn(move || serve(guest, door));
            }
        });
        Sites { port, shut }
    }
}

impl Drop for Sites {
    fn drop(&mut self) {
        self.shut.store(true, Ordering::SeqCst);
        let _ = TcpStream::connect(("127.0.0.1", self.port));
    }
}

fn serve(guest: TcpStream, door: Arc<ServerConfig>) {
    let Ok(connection) = ServerConnection::new(door) else { return };
    let mut said = BufReader::new(StreamOwned::new(connection, guest));
    let (mut path, mut host) = (String::new(), String::new());
    loop {
        let mut line = String::new();
        if said.read_line(&mut line).unwrap_or(0) == 0 {
            return;
        }
        if path.is_empty() {
            path = line.split(' ').nth(1).unwrap_or_default().to_string();
        }
        if let Some(name) = line.strip_prefix("Host: ") {
            host = name.trim_ascii().to_string();
        }
        if line == "\r\n" {
            break;
        }
    }
    let (kind, body) = page(&format!("{host}{path}"));
    let head = if kind.is_empty() {
        let to = String::from_utf8_lossy(body);
        format!("HTTP/1.1 302 Found\r\nLocation: {to}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
    } else {
        let size = body.len();
        format!("HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nContent-Length: {size}\r\nConnection: close\r\n\r\n")
    };
    let mut out = said.into_inner();
    let _ = out.write_all(head.as_bytes());
    if !kind.is_empty() {
        let _ = out.write_all(body);
    }
    out.conn.send_close_notify();
    let _ = out.flush();
}

fn course() -> Course {
    neue_core::kotlinx::constant(r#"{"id":"c","start":"https://guides.example/course"}"#)
}

fn hurried(file: &Path) -> Pace {
    let pace = Pace::counted_in(file);
    held(&pace.0).gap = |_, _, _| 0;
    pace
}

/// The browser on the sites, or none where there is no Chromium.
fn begun(sites: &Sites, folder: &Path, stop: Stop) -> Option<Guided> {
    let named = std::env::var("NEUE_TEST_CHROME").ok().and_then(|path| finder::find(&path));
    let found = named.or_else(|| finder::find("/opt/pw-browsers/chromium")).or_else(|| finder::find(""));
    let Some(program) = found else {
        println!("No Chromium here: skipped.");
        return None;
    };
    let here = format!("--host-resolver-rules=MAP * 127.0.0.1:{}", sites.port);
    let extra = ["--no-sandbox", "--ignore-certificate-errors", "--no-proxy-server", &here];
    let profile = folder.join("profile");
    let how = Launch { program: &program, profile: &profile, start: "about:blank", visible: false, extra: &extra };
    Some(Guided::new(launch(how, stop).expect("the browser"), hurried(&folder.join("courses/pace.txt"))))
}

fn at(came: Came) -> Loaded {
    match came {
        Came::At(page) => page,
        other => panic!("{other:?}"),
    }
}

fn refused(came: Came) -> String {
    match came {
        Came::Refused(why) => why,
        other => panic!("{other:?}"),
    }
}

const HIDDEN: &str = "https://www.duelingbook.com/replay?id=1-22";

fn hidden(url: &str) -> bool {
    db_replay::id(url).as_deref() == Some("1-22")
}

#[test]
fn a_study_stays_on_its_course_and_hears_where_each_page_landed() {
    let (sites, folder) = (Sites::open(), tempfile::tempdir().expect("a folder"));
    let stop = Stop::new();
    let Some(study) = begun(&sites, folder.path(), stop.clone()) else { return };
    let course = course();
    let rules = Rules { course: &course, held_out: &hidden };
    let title = |s: &Guided| s.surface().here().expect("here").title;

    assert_eq!(at(study.load(&course, "https://guides.example/course/first").expect("loaded")).title, "First chapter");
    // Never opened, so never counted.
    assert!(
        refused(study.load(&course, "https://elsewhere.example/").expect("judged")).contains("not one of this course")
    );
    assert!(refused(study.load(&course, "http://guides.example/course").expect("judged")).starts_with("Only https"));
    assert_eq!(study.pace.take_loads().len(), 1);

    // A chapter that leads off the course is an error and stays unread; an address the study chose is come back from.
    let why = study.load(&course, "https://guides.example/course/leaves").expect_err("off the course");
    assert!(why.starts_with("The page ended up at elsewhere.example, not on this course's sites"), "{why}");
    let why = refused(study.open(rules, "https://guides.example/course/leaves").expect("come back"));
    assert!(why.starts_with("That led off the course (The page ended up at elsewhere.example"), "{why}");
    assert!(why.ends_with("); went back to its start."), "{why}");
    assert_eq!(title(&study), "Lantern Course");

    let members = "https://guides.example/course/members";
    assert!(
        matches!(study.load(&course, members).expect("loaded"), Came::LoggedOut { page, elsewhere: None } if page.title == "Members")
    );
    assert!(matches!(study.open(rules, members).expect("loaded"), Came::LoggedOut { elsewhere: None, .. }));

    // A replay held out is never opened, nor stayed on where a page leads to it.
    assert_eq!(refused(study.open(rules, HIDDEN).expect("judged")), HELD_OUT);
    let (came, body) = study.replay(rules, HIDDEN, Duration::from_secs(5)).expect("judged");
    assert_eq!((refused(came).as_str(), body), (HELD_OUT, None));
    let why = refused(study.open(rules, "https://guides.example/course/hidden").expect("come back"));
    assert_eq!(why, format!("{HELD_OUT} Went back to the course's start."));
    assert_eq!(title(&study), "Lantern Course");
    // Another is read, though DuelingBook has a way to log in of its own.
    let url = "https://www.duelingbook.com/replay?id=1-11";
    let (came, body) = study.replay(rules, url, Duration::from_secs(20)).expect("the replay");
    assert_eq!((at(came).title.as_str(), body.as_deref()), ("Replay", Some(REPLAY)));
    assert_eq!(at(study.open(rules, url).expect("opened")).title, "Replay");

    assert!(
        refused(study.player(&course, "http://player.example/7", members).expect("judged")).contains("not on https")
    );
    assert_eq!(at(study.player(&course, "https://player.example/7", members).expect("opened")).title, "A shop");
    // One load each, and one more for each time it came back; the day's count has them all.
    assert_eq!(study.pace.take_loads().len(), 10);
    let counted = fs::read_to_string(folder.path().join("courses/pace.txt")).expect("counted");
    assert_eq!(counted.split(' ').nth(1), Some("11"), "{counted}");

    stop.stop();
    assert_eq!(study.load(&course, &course.start).expect_err("stopped"), STOPPED);
    assert_eq!(study.keep(rules, &folder.path().join("kept")).expect_err("stopped"), STOPPED);
    assert!(study.pace.take_loads().is_empty());
}

#[test]
fn what_is_pressed_is_judged_and_a_page_is_kept_whole() {
    let (sites, folder) = (Sites::open(), tempfile::tempdir().expect("a folder"));
    let Some(mut study) = begun(&sites, folder.path(), Stop::new()) else { return };
    let course = course();
    let rules = Rules { course: &course, held_out: &hidden };
    at(study.load(&course, &course.start).expect("the contents"));
    let shown = study.elements(rules).expect("asked").expect("listed");
    let named = |shown: &[(PageElement, Option<String>)], words: &str| {
        let (e, why) = shown.iter().find(|(e, _)| e.text == words).expect("listed");
        (Press::Listed(e.handle), why.clone())
    };
    let (buy, why) = named(&shown, "Buy the course");
    assert!(why.is_some());
    assert_eq!(study.press(rules, buy).map(|(_, came)| refused(came)).ok(), why);
    let (duel, _) = named(&shown, "Second duel");
    assert_eq!(refused(study.press(rules, duel).expect("judged").1), HELD_OUT);
    let (hides, _) = named(&shown, "Hidden duel");
    assert!(refused(study.press(rules, hides).expect("come back").1).starts_with(HELD_OUT));
    // The page changed: its numbers are no longer good.
    let gone = refused(study.press(rules, hides).expect("judged").1);
    assert!(gone.ends_with("list them again with browser_elements."), "{gone}");
    let shown = study.elements(rules).expect("asked").expect("listed");
    let why = refused(study.press(rules, named(&shown, "Leaves the course").0).expect("come back").1);
    assert!(why.starts_with("That led off the course"), "{why}");
    let shown = study.elements(rules).expect("asked").expect("listed");
    let (pressed, came) = study.press(rules, named(&shown, "First chapter").0).expect("pressed");
    assert_eq!((pressed.expect("it").text.as_str(), at(came).title.as_str()), ("First chapter", "First chapter"));
    assert_eq!(refused(study.press(rules, Press::Point(1, 1)).expect("judged").1), "Nothing to press there.");

    // Only the chapter's own page is kept as that chapter.
    assert!(refused(study.still_at(&course, &course.start).expect("here")).ends_with("open it first."));
    at(study.still_at(&course, "https://www.guides.example/course/first/?from=mail").expect("here"));
    let kept = folder.path().join("pictures");
    fs::create_dir_all(&kept).expect("a folder");
    fs::write(kept.join("9.png"), "of before").expect("written");
    fs::write(kept.join("mine.txt"), "not a page's").expect("written");
    let snap = study.keep(rules, &kept).expect("asked").expect("kept");
    assert_eq!((snap.title.as_str(), snap.video, snap.at > 0), ("First chapter", false, true));
    let named: Vec<_> = snap.pictures.iter().map(|p| (p.n, p.file.as_str(), p.alt.as_str())).collect();
    assert_eq!(named, [(1, "1.gif", "The hand")]);
    assert_eq!(fs::read(kept.join("1.gif")).expect("kept"), HAND);
    assert!(!folder.path().join("pictures.part").exists());
    assert!(!kept.join("9.png").exists() && kept.join("mine.txt").exists());
    let all = study.text(rules, None).expect("asked").expect("its words").1;
    assert!(all.contains("[Picture 1: The hand]") && all.contains("[Picture 2: Drawn]"), "{all}");
    let words = study.text(rules, Some(&snap)).expect("asked").expect("its words").1;
    assert!(words.contains("[Picture 1: The hand]") && !words.contains("[Picture 2"), "{words}");
}

#[test]
fn a_page_is_not_asked_who_it_is() {
    let (sites, folder) = (Sites::open(), tempfile::tempdir().expect("a folder"));
    let Some(mut study) = begun(&sites, folder.path(), Stop::new()) else { return };
    let course = course();
    let rules = Rules { course: &course, held_out: &hidden };
    let on = |page: &str| format!("https://guides.example/course/{page}");
    let why = study.load(&course, &on("to-liar")).expect_err("another site's");
    assert!(why.starts_with("The page ended up at elsewhere.example"), "{why}");
    assert!(matches!(study.load(&course, &on("hides")).expect("loaded"), Came::LoggedOut { elsewhere: None, .. }));
    // A login at another site's page is said to be there.
    let enter = study.load(&course, &on("enter")).expect("loaded");
    assert!(
        matches!(&enter, Came::LoggedOut { elsewhere: Some(host), .. } if host == "elsewhere.example"),
        "{enter:?}"
    );
    // The page's questions are answered no, and it is left when the study leaves it.
    assert_eq!(at(study.load(&course, &on("asks")).expect("loaded")).title, "Not bought");
    // A page is only let ask this once somebody has pressed something on it.
    let next = study.elements(rules).expect("asked").expect("listed")[0].0.handle;
    at(study.press(rules, Press::Listed(next)).expect("pressed").1);
    assert_eq!(at(study.load(&course, &on("first")).expect("left")).title, "First chapter");

    assert!(
        refused(study.player(&course, "https://player.example/moves", &on("first")).expect("judged"))
            .contains("another site")
    );
    let (came, body) = study
        .replay(rules, "https://www.duelingbook.com/replay?id=1-33", Duration::from_millis(500))
        .expect("come back");
    assert_eq!((refused(came), body), (format!("{HELD_OUT} Went back to the course's start."), None));

    // One that leaves by itself is not read or pressed where it went.
    let kept = folder.path().join("kept");
    fs::create_dir_all(&kept).expect("a folder");
    fs::write(kept.join("1.gif"), HAND).expect("of before");
    let does: [Does<'_>; 4] = [
        Box::new(|s| s.text(rules, None).expect("asked").expect_err("gone")),
        Box::new(|s| s.elements(rules).expect("asked").expect_err("gone")),
        Box::new(|s| s.keep(rules, &kept).expect("asked").expect_err("gone")),
        Box::new(|s| s.press(rules, Press::Point(20, 20)).expect("asked").1),
    ];
    for does in does {
        at(study.load(&course, &on("wanders")).expect("loaded"));
        thread::sleep(Duration::from_secs(6));
        let why = refused(does(&mut study));
        assert!(why.starts_with("That led off the course (The page ended up at elsewhere.example"), "{why}");
    }
    at(study.load(&course, &on("flees")).expect("loaded"));
    let why = refused(study.keep(rules, &kept).expect("asked").expect_err("it left meanwhile"));
    assert!(why.starts_with("That led off the course (The page ended up at elsewhere.example"), "{why}");
    assert_eq!(fs::read(kept.join("1.gif")).expect("of before"), HAND, "a page that left takes nothing with it");
    assert!(!folder.path().join("kept.part").exists());
}

#[test]
fn what_is_pressed_is_what_stands_there_then() {
    let (sites, folder) = (Sites::open(), tempfile::tempdir().expect("a folder"));
    let Some(mut study) = begun(&sites, folder.path(), Stop::new()) else { return };
    let course = course();
    let rules = Rules { course: &course, held_out: &hidden };
    let title = |s: &Guided| s.surface().here().expect("here").title;
    at(study.load(&course, "https://guides.example/course/swaps").expect("loaded"));
    let shown = study.elements(rules).expect("asked").expect("listed");
    let named = |words: &str| {
        let (e, why) = shown.iter().rev().find(|(e, _)| e.text.starts_with(words)).expect("listed");
        assert_eq!(*why, None, "{words}: as it was listed it may be pressed");
        Press::Listed(e.handle)
    };
    let (swaps, holds, inside, lifts) = (named("Continue"), named("Read on"), named("Go"), named("Lifts"));
    let why = refused(study.press(rules, swaps).expect("judged").1);
    assert!(why.contains("Complete purchase") && why.contains("could buy"), "{why}");
    at(study.load(&course, "https://guides.example/course/swaps").expect("loaded"));
    study.elements(rules).expect("asked").expect("listed");
    let why = study.press(rules, holds).expect_err("a button in its middle");
    assert!(why.contains("Something else is over that element (button Buy now)"), "{why}");
    let why = refused(study.press(rules, inside).expect("judged").1);
    assert!(why.contains("could buy"), "{why}");
    assert_eq!(title(&study), "Swaps");
    // One that only moves under the pointer is pressed where it is.
    assert_eq!(at(study.press(rules, lifts).expect("pressed").1).title, "Shown");
}

#[test]
fn pages_are_loaded_no_faster_than_a_person_reads_them() {
    let folder = tempfile::tempdir().expect("a folder");
    let file = folder.path().join("courses/pace.txt");
    let (pace, course, stop) = (Pace::counted_in(&file), course(), Stop::new());
    assert_eq!(pace.waits(&course, &stop), Ok(()), "the first waits for nothing");
    held(&pace.0).loaded(now()).expect("counted");
    let soon = stop.clone();
    let stops = thread::spawn(move || {
        thread::sleep(Duration::from_millis(200));
        soon.stop();
    });
    assert_eq!(pace.waits(&course, &stop), Err(STOPPED.into()), "the next waits, and a stop ends it");
    stops.join().expect("stopped");
    assert_eq!(pace.waits(&course, &stop), Err(STOPPED.into()));

    // The day's pages are the account's, whichever course reads them, and another day begins again.
    let today = now() / DAY;
    fs::write(&file, format!("{today} 149\n")).expect("written");
    assert_eq!(pace.rests(&course), 0);
    held(&pace.0).loaded(now()).expect("counted");
    assert_eq!(fs::read_to_string(&file).expect("counted"), format!("{today} 150"));
    assert!((1..=DAY).contains(&pace.rests(&course)));
    fs::write(&file, format!("{} 400", today - 1)).expect("written");
    assert_eq!(pace.rests(&course), 0);
    let read = Course { loads_day: today, loads: human_pace::DAILY, ..course };
    assert!(pace.rests(&read) > 0, "the course's own day is spent");
    assert!((0..100).map(|_| roll()).all(|r| (0.0..1.0).contains(&r)));
}

#[test]
fn a_place_is_its_host_and_path_and_only_kept_pictures_are_marked() {
    for (url, is) in [
        ("https://www.Guides.example/Course/First/?a=b#c", "guides.example/course/first"),
        ("guides.example/x//", "guides.example/x"),
        ("https://guides.example", "guides.example"),
        ("https://guides.example/x#y?z", "guides.example/x"),
    ] {
        assert_eq!(place(url), is);
    }
    let picture = |n| SavedPicture {
        n,
        file: String::new(),
        alt: String::new(),
        src: String::new(),
        near: String::new(),
        w: 0,
        h: 0,
    };
    let snap = PageSnapshot {
        url: String::new(),
        title: String::new(),
        at: 0,
        links: Vec::new(),
        pictures: vec![picture(1), picture(12)],
        video: false,
    };
    let words = "é [Picture 2: a] b [Picture 1: a: b] [Picture 12] [Picture 1234] [Picture 2: a] [Picture 1: x";
    assert_eq!(marked_only(words, &snap), "é  b [Picture 1: a: b] [Picture 12] [Picture 1234]  [Picture 1: x");
}
