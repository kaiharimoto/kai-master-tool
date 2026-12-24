//! The study's browser driven for real (`ChromeSurfaceTest`, `VideoWatchTest`): a Chromium found on this machine (`NEUE_TEST_CHROME`,
//! Playwright's, or one installed), headless, over pages served here on 127.0.0.1 and nowhere else. Skipped, and said, where there
//! is none. Nothing here opens a real course or a real replay.
#![cfg(unix)]
#![allow(clippy::unwrap_used, clippy::disallowed_types)]

use std::collections::HashMap;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Ipv4Addr, TcpListener, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, RwLock};
use std::thread;
use std::time::{Duration, Instant};

use neue_core::ai::course::browse_guard;
use neue_core::ai::course::chapters;
use neue_core::ai::course::course::Course;
use neue_core::ai::course::web_surface::{Fault, WebSurface};
use neue_core::kotlinx;
use neue_net::browser::{self, Chrome};
use tempfile::TempDir;

/// One test closes every browser there is, so it runs alone.
static ALONE: RwLock<()> = RwLock::new(());

/// A made-up site of this machine's own, and every address asked of it.
struct Site {
    port: u16,
    asked: Arc<Mutex<Vec<String>>>,
}

type Pages = HashMap<&'static str, (&'static str, Vec<u8>)>;

fn answers(mut stream: TcpStream, pages: &Pages, asked: &Mutex<Vec<String>>) -> Option<()> {
    let mut from = BufReader::new(stream.try_clone().ok()?);
    let mut line = String::new();
    from.read_line(&mut line).ok()?;
    let path = line.split(' ').nth(1)?.to_string();
    let mut long = 0;
    loop {
        let mut head = String::new();
        from.read_line(&mut head).ok()?;
        if head.trim_ascii().is_empty() {
            break;
        }
        if let Some(n) = head.to_ascii_lowercase().strip_prefix("content-length:") {
            long = n.trim_ascii().parse().ok()?;
        }
    }
    from.take(long).read_to_end(&mut Vec::new()).ok()?;
    asked.lock().unwrap().push(path.clone());
    let none = ("text/html", b"<html><body>Nothing</body></html>".to_vec());
    let (kind, body) = pages.get(path.split('?').next()?).unwrap_or(&none);
    let more = if *kind == "application/zip" { "Content-Disposition: attachment; filename=\"it.zip\"\r\n" } else { "" };
    let head = format!(
        "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nContent-Length: {}\r\n{more}Connection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes()).ok()?;
    stream.write_all(body).ok()
}

impl Site {
    fn of(pages: Vec<(&'static str, &'static str, Vec<u8>)>) -> Self {
        let pages: Pages = pages.into_iter().map(|(path, kind, body)| (path, (kind, body))).collect();
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = listener.local_addr().unwrap().port();
        let asked = Arc::new(Mutex::new(Vec::new()));
        let (pages, told) = (Arc::new(pages), Arc::clone(&asked));
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (pages, told) = (Arc::clone(&pages), Arc::clone(&told));
                thread::spawn(move || answers(stream, &pages, &told));
            }
        });
        Site { port, asked }
    }

    fn html(pages: &[(&'static str, &str)]) -> Self {
        Self::of(
            pages.iter().map(|(path, body)| (*path, "text/html; charset=utf-8", body.as_bytes().to_vec())).collect(),
        )
    }

    fn at(&self, path: &str) -> String {
        format!("http://127.0.0.1:{}{path}", self.port)
    }

    fn was_asked(&self, path: &str) -> bool {
        self.asked.lock().unwrap().iter().any(|asked| asked.starts_with(path))
    }
}

fn chromium() -> Option<PathBuf> {
    let runs = |file: &PathBuf| file.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0);
    let named = std::env::var_os("NEUE_TEST_CHROME").map(PathBuf::from).filter(runs);
    let playwrights = || {
        let folders = fs::read_dir("/opt/pw-browsers").ok()?.flatten().map(|entry| entry.path());
        let mut folders =
            folders.filter(|f| f.file_name().is_some_and(|n| n.to_string_lossy().starts_with("chromium-")));
        folders
            .find_map(|f| ["chrome-linux/chrome", "chrome-linux64/chrome"].map(|at| f.join(at)).into_iter().find(runs))
    };
    let found = named.or_else(playwrights).or_else(|| browser::find(""));
    if found.is_none() {
        println!("No Chromium here: skipped.");
    }
    found
}

fn opened(program: &Path, dir: &TempDir, stops: &Arc<AtomicBool>) -> Chrome {
    let stops = Arc::clone(stops);
    let asks = Arc::new(move || stops.load(Ordering::SeqCst));
    // A machine whose person is root, as CI's containers' are, has no sandbox to give it.
    browser::launch(program, &dir.path().join("browser"), "about:blank", false, &["--no-sandbox"], asks).unwrap()
}

fn chrome(dir: &TempDir) -> Option<Chrome> {
    Some(opened(&chromium()?, dir, &Arc::default()))
}

const GUIDE: &str = r#"<html><head><title>Made-up Masterclass</title></head><body>
    <h1>Made-up Masterclass</h1><p>By Robin.</p>
    <a href="/guide/welcome">Welcome</a> <a href="/guide/going-first">Going first</a>
    <a href="/checkout">Buy the guide</a></body></html>"#;
const FIRST: &str = r#"<html><head><title>Going first</title></head><body>
    <h1>Going first</h1><p>Open with the lantern.</p>
    <div id="more" style="display:none"><p>Then the kettle.</p></div>
    <button onclick="document.getElementById('more').style.display='block'">Show more</button>
    <script>document.body.insertAdjacentHTML('beforeend', '<p>Drawn by a script: the anchor.</p>')</script>
    </body></html>"#;
const REPLAY: &str = r#"<html><head><title>Replay</title></head><body><p>Loading the replay.</p>
    <script>setTimeout(function () {
      var xhr = new XMLHttpRequest(); xhr.open("POST", "/view-replay?id=1-11", true);
      xhr.onreadystatechange = function () { if (xhr.readyState == 4) document.body.insertAdjacentHTML('beforeend', '<p>Loaded.</p>') };
      xhr.send(new FormData());
    }, 1500)</script></body></html>"#;
const RECORD: &str = r#"{"player1":{"username":"Robin"},"plays":[{"play":"Enter M1","username":"Robin"}]}"#;

fn said(fault: Fault) -> String {
    match fault {
        Fault::Said(why) => why,
        Fault::Stopped => "stopped".into(),
    }
}

#[test]
fn it_reads_a_guide_and_presses_what_reveals_it() {
    let dir = tempfile::tempdir().unwrap();
    let _shared = ALONE.read().unwrap_or_else(PoisonError::into_inner);
    let Some(mut chrome) = chrome(&dir) else { return };
    let html = "text/html; charset=utf-8";
    let site = Site::of(vec![
        ("/guide", html, GUIDE.into()),
        ("/guide/going-first", html, FIRST.into()),
        ("/replay", html, REPLAY.into()),
        ("/view-replay", "text/plain; charset=utf-8", RECORD.into()),
    ]);
    let loaded = chrome.open(&site.at("/guide"), None).unwrap();
    assert_eq!(loaded.title, "Made-up Masterclass");
    let found = chapters::from_links(&chrome.links().unwrap(), &site.at("/guide"));
    assert_eq!(found.iter().map(|c| c.title.as_str()).collect::<Vec<_>>(), ["Welcome", "Going first"]);
    chrome.open(&found[1].url, Some(&site.at("/guide"))).unwrap();
    // What a script drew is read; what is hidden is pressed for, and what the guard looked at is what is pressed.
    assert!(chrome.html().unwrap().contains("Drawn by a script: the anchor."));
    let more = chrome.elements().unwrap().into_iter().find(|e| e.text == "Show more").unwrap();
    let course = format!(r#"{{"id":"c","start":"{}"}}"#, site.at("/guide"));
    let course: Course = kotlinx::decode(&course, &kotlinx::Config::DEFAULT).unwrap();
    assert_eq!(browse_guard::click_refusal(&more, &course), None);
    chrome.click(more.handle).unwrap();
    assert!(chrome.html().unwrap().contains(r#"id="more" style="display: block"#));
    assert!(said(chrome.click(4_000).unwrap_err()).contains("gone"));
    // A replay's page asks for its record itself, after a moment: what it is sent is kept, and asked for once.
    let received = chrome.open_receiving(&site.at("/replay"), "view-replay", Duration::from_secs(20)).unwrap();
    assert_eq!(received.body.as_deref(), Some(RECORD));
    assert!(received.loaded.url.ends_with("/replay"));
    assert_eq!(site.asked.lock().unwrap().iter().filter(|a| a.starts_with("/view-replay")).count(), 1);
    let none = chrome.open_receiving(&site.at("/guide"), "view-replay", Duration::from_millis(1_500)).unwrap();
    assert_eq!(none.body, None, "nothing asked for, nothing kept, and the wait ends");
    let png = chrome.screenshot().unwrap();
    assert!(png.len() > 1_000 && png.starts_with(b"\x89PNG"));
    assert!(chrome.alive() && !chrome.has_video().unwrap() && !chrome.asks_login());
    assert!(said(chrome.open("http://127.0.0.1:9/", None).unwrap_err()).contains("The page did not load (net::ERR_"));
    chrome.close();
    assert!(!chrome.alive());
    assert_eq!(said(chrome.here().unwrap_err()), "The browser was closed.");
}

#[test]
fn a_press_lands_on_what_was_looked_at_and_opens_and_downloads_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let _shared = ALONE.read().unwrap_or_else(PoisonError::into_inner);
    let Some(mut chrome) = chrome(&dir) else { return };
    let page = r#"<html><head><title>One page</title></head><body>
        <div style="position:relative;height:60px"><button id="under">Read on</button>
          <div style="position:absolute;inset:0;background:white">An offer lies here</div></div>
        <a href="/other" target="_blank">Another tab</a> <button onclick="window.open('/window')">A window</button>
        <a href="/it.zip">The file</a><p style="height:3000px">Long.</p><p id="end">The end</p></body></html>"#;
    let zip = "application/zip";
    let html = "text/html; charset=utf-8";
    let site = Site::of(vec![("/page", html, page.into()), ("/it.zip", zip, vec![80; 4_000])]);
    chrome.open(&site.at("/page"), None).unwrap();
    let all = chrome.elements().unwrap();
    let named = |words: &str| all.iter().find(|e| e.text == words).unwrap().handle;
    let covered = said(chrome.click(named("Read on")).unwrap_err());
    assert_eq!(covered, "Something else is over that element (div An offer lies here): it was not pressed.");
    for words in ["Another tab", "A window", "The file"] {
        chrome.click(named(words)).unwrap();
        assert_eq!(chrome.here().unwrap().title, "One page", "{words}");
    }
    assert!(site.was_asked("/it.zip"), "it was pressed");
    let kept: Vec<_> = walk(dir.path()).into_iter().filter(|file| file.to_string_lossy().contains("it.zip")).collect();
    assert!(kept.is_empty() && !Path::new("it.zip").exists(), "{kept:?}");
    // What stands at a point of the picture is what is there; the page itself is nothing to press.
    let at = |chrome: &mut Chrome, x, y| chrome.element_at(x, y).unwrap().map(|e| e.text);
    assert_eq!(at(&mut chrome, 20, 20).as_deref(), Some("An offer lies here"));
    assert_eq!(at(&mut chrome, 1_200, 700), None);
    chrome.scroll(true).unwrap();
    assert!(chrome.element_at(40, 20).unwrap().is_none(), "a screen down");
}

fn walk(folder: &Path) -> Vec<PathBuf> {
    let mut all = Vec::new();
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() { all.extend(walk(&path)) } else { all.push(path) }
    }
    all
}

#[test]
fn a_page_that_asks_to_log_in_is_known_and_its_pictures_are_its_own_copies() {
    let dir = tempfile::tempdir().unwrap();
    let _shared = ALONE.read().unwrap_or_else(PoisonError::into_inner);
    let Some(mut chrome) = chrome(&dir) else { return };
    let svg =
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="150"><rect width="200" height="150"/></svg>"#;
    let html = "text/html; charset=utf-8";
    let site = Site::of(vec![
        ("/in", html, r"<body><form><input type=password></form></body>".into()),
        ("/word", html, r"<body><a href='/x'>Sign in</a></body>".into()),
        ("/out", html, r"<body><a href='/x'>Log in</a><button hidden>Log out</button></body>".into()),
        ("/hidden", html, r"<body><input type=password style='display:none'>Read.</body>".into()),
        (
            "/art",
            html,
            r"<body><p>The board it makes.</p><img src='/board.svg' alt='A board'><p style='height:2500px'>
                </p><img loading=lazy src='/late.svg'></body>"
                .into(),
        ),
        ("/board.svg", "image/svg+xml", svg.into()),
        ("/late.svg", "image/svg+xml", svg.into()),
    ]);
    for (path, asks) in [("/in", true), ("/word", true), ("/out", false), ("/hidden", false)] {
        chrome.open(&site.at(path), None).unwrap();
        assert_eq!(chrome.asks_login(), asks, "{path}");
    }
    chrome.open(&site.at("/art"), None).unwrap();
    let pictures = chrome.pictures();
    assert_eq!(pictures.len(), 2, "the one that loads late too: {pictures:?}");
    assert_eq!((pictures[0].alt.as_str(), pictures[0].near.as_str()), ("A board", "The board it makes."));
    let marked = chrome.marked_html().unwrap();
    assert!(marked.contains("[Picture 1: A board]") && marked.contains("[Picture 2]"), "{marked}");
    let before = site.asked.lock().unwrap().len();
    assert_eq!(chrome.resource(&site.at("/board.svg")).unwrap().as_deref(), Some(svg.as_bytes()));
    assert_eq!(chrome.resource(&site.at("/never.svg")).unwrap(), None);
    assert_eq!(site.asked.lock().unwrap().len(), before, "the browser's own copy, never asked for again");
}

#[test]
fn a_stop_ends_whatever_is_waited_for() {
    let dir = tempfile::tempdir().unwrap();
    let _alone = ALONE.write().unwrap_or_else(PoisonError::into_inner);
    let Some(program) = chromium() else { return };
    let site = Site::html(&[("/guide", GUIDE)]);
    let stops = Arc::new(AtomicBool::new(false));
    let mut chrome = opened(&program, &dir, &stops);
    let (tells, after) = (Arc::clone(&stops), Duration::from_millis(1_500));
    let stopping = thread::spawn(move || {
        thread::sleep(after);
        tells.store(true, Ordering::SeqCst);
    });
    let begun = Instant::now();
    let waited = chrome.open_receiving(&site.at("/guide"), "never", Duration::from_mins(1));
    assert_eq!(waited, Err(Fault::Stopped));
    assert!(begun.elapsed() < Duration::from_secs(5));
    stopping.join().unwrap();
    // Its browser is closed all the same, and the profile is free for the next.
    drop(chrome);
    stops.store(false, Ordering::SeqCst);
    let mut again = opened(&program, &dir, &stops);
    assert_eq!(again.open(&site.at("/guide"), None).unwrap().title, "Made-up Masterclass");
    browser::close_all();
    assert!(!again.alive(), "the app closing leaves none behind");
}

#[test]
fn a_videos_captions_are_read_and_its_sound_recorded_from_the_page() {
    let dir = tempfile::tempdir().unwrap();
    let clip = dir.path().join("clip.webm");
    let made = Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-f", "lavfi", "-i", "testsrc=size=320x240:rate=10:duration=6"])
        .args(["-f", "lavfi", "-i", "sine=frequency=440:duration=6", "-c:v", "libvpx", "-b:v", "200k"])
        .args(["-c:a", "libopus", "-shortest"])
        .arg(&clip)
        .status();
    if !made.is_ok_and(|made| made.success()) {
        return println!("ffmpeg could not make the clip: skipped.");
    }
    let _shared = ALONE.read().unwrap_or_else(PoisonError::into_inner);
    let Some(mut chrome) = chrome(&dir) else { return };
    let vtt = "WEBVTT\n\n00:00:00.500 --> 00:00:02.000\nGoing second, keep the anchor.\n\n\
               00:00:03.000 --> 00:00:05.000\nThen the kettle.\n";
    let page = r#"<html><body><h1>Chapter 4: Going second</h1><video width="320" height="240" src="/clip.webm" playsinline>
        <track kind="captions" srclang="en" src="/c.vtt"></video></body></html>"#;
    let framed = r#"<html><body><iframe src="/player?v=1"></iframe></body></html>"#;
    let html = "text/html; charset=utf-8";
    let site = Site::of(vec![
        ("/chapter", html, page.into()),
        ("/framed", html, framed.into()),
        ("/clip.webm", "video/webm", fs::read(&clip).unwrap()),
        ("/c.vtt", "text/vtt", vtt.into()),
    ]);
    chrome.open(&site.at("/framed"), None).unwrap();
    assert_eq!(chrome.video().unwrap().unwrap().frame, site.at("/player?v=1"));
    assert_eq!(chrome.video_frame(1.0).unwrap(), None);
    chrome.open(&site.at("/chapter"), None).unwrap();
    let video = chrome.video().unwrap().unwrap();
    assert!(
        video.frame.is_empty() && !video.protected && video.paused && (video.duration - 6.0).abs() < 0.2,
        "{video:?}"
    );
    let cues = chrome.captions().unwrap();
    assert_eq!(
        cues.iter().map(|(_, words)| words.as_str()).collect::<Vec<_>>(),
        ["Going second, keep the anchor.", "Then the kettle."]
    );
    assert!((cues[0].0 - 0.5).abs() < 0.01);
    assert_eq!(chrome.listen(2.0).unwrap(), "ok");
    let (mut sound, mut frame) = (Vec::new(), None);
    let until = Instant::now() + Duration::from_secs(20);
    while Instant::now() < until && !chrome.video().unwrap().unwrap().ended {
        frame = frame.or(chrome.video_frame(0.5).unwrap());
        sound.extend(chrome.take_sound().unwrap().concat());
        thread::sleep(Duration::from_millis(500));
    }
    chrome.stop_listening().unwrap();
    sound.extend(chrome.take_sound().unwrap().concat());
    assert!(sound.len() > 1_000 && sound.starts_with(&[0x1a, 0x45, 0xdf, 0xa3]), "a webm file: {}", sound.len());
    assert!(frame.unwrap().starts_with(&[0xff, 0xd8]), "a JPEG");
    // The tone is in it.
    let kept = dir.path().join("sound.webm");
    fs::write(&kept, &sound).unwrap();
    let mut heard = Command::new("ffmpeg");
    heard.args(["-loglevel", "error", "-i"]).arg(&kept).args(["-f", "s16le", "-ac", "1", "-ar", "16000", "-"]);
    let samples = heard.output().unwrap().stdout;
    let of: Vec<f64> = samples.chunks_exact(2).map(|b| f64::from(i16::from_le_bytes([b[0], b[1]])) / 32768.0).collect();
    let level = (of.iter().map(|s| s * s).sum::<f64>() / of.len() as f64).sqrt();
    assert!(of.len() > 16_000 && level > 0.05, "{} samples at {level}", of.len());
}
