//! The scripts the study's browser runs in a page, held to Kotlin's to the letter (R6.7e): each of `PageScripts.kt`'s is read off
//! its source as Kotlin's compiler reads it, its names put in and its indent taken off, and is the port's. When one changes this
//! fails, and the port, its tests in a real browser and it change together. The surface's own lines are pinned below it.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use neue_net::page_scripts as scripts;

const FOLDER: &str = "app/neue/src";
const SCRIPTS: &str = "sharedMain/kotlin/com/kaiharimoto/neue/browser/PageScripts.kt";
const SURFACE: &str = "jvmMain/kotlin/com/kaiharimoto/neue/browser/WebSurfaces.jvm.kt";

/// The surface's lines the port answers for (`neue_net::{browser, devtools}`): what it asks, how long it waits, what it says.
const PINS: &[&str] = &[
    "\"No Chrome, Edge or Chromium was found on this computer. Install one, or name yours in Settings.\"",
    "if (f.isDirectory && f.name.endsWith(\".app\")) File(f, \"Contents/MacOS/\" + f.name.removeSuffix(\".app\")) else f",
    "listOfNotNull(System.getenv(\"ProgramFiles\"), System.getenv(\"ProgramFiles(x86)\"), System.getenv(\"LOCALAPPDATA\"))",
    "\"$root\\\\BraveSoftware\\\\Brave-Browser\\\\Application\\\\brave.exe\",",
    "listOf(\"Google Chrome\", \"Microsoft Edge\", \"Chromium\", \"Brave Browser\")",
    "listOf(\"google-chrome\", \"google-chrome-stable\", \"chromium\", \"chromium-browser\", \"microsoft-edge\", \"microsoft-edge-stable\", \"brave-browser\")",
    "+ \"/snap/bin\").map { \"$it/$name\" }",
    "browser: Boolean = false, timeoutMs: Long = 30_000): JsonObject {",
    "error(\"The browser was closed.\")",
    "error(\"The browser did not answer ($method) in ${timeoutMs / 1000} seconds.\")",
    "error(\"$method: \" +",
    "put(\"returnByValue\", true)",
    "put(\"awaitPromise\", true)",
    "error(\"The page's script failed: \" +",
    "send(\"Browser.setDownloadBehavior\", buildJsonObject { put(\"behavior\", \"deny\") }, browser = true)",
    "error(\"The page did not load ($it): $url\")",
    "if (part in address && status in 200.0..299.0) wanted.compareAndSet(null,",
    "put(\"maxTotalBufferSize\", 64 * 1024 * 1024); put(\"maxResourceBufferSize\", 32 * 1024 * 1024)",
    "send(\"Network.getResponseBody\", buildJsonObject { put(\"requestId\", requestId) }, timeoutMs = 60_000)",
    "delay(400)",
    "val until = System.currentTimeMillis() + 20_000",
    "steady = if (ready && size == last) steady + 1 else 0",
    "if (steady >= 3) break",
    "PageScripts.at(x / ratio, y / ratio)",
    "error(\"That element is gone: read the page's elements again.\")",
    "error(\"Something else is over that element ($it): it was not pressed.\")",
    "listOf(\"mouseMoved\", \"mousePressed\", \"mouseReleased\")",
    "(pages() - before).forEach",
    "delay(700)",
    "it.frame.isEmpty() && it.w >= 8 && it.h >= 8",
    "put(\"quality\", 75)",
    "\"--user-data-dir=${profile.absolutePath}\",",
    "\"--remote-debugging-port=0\",",
    "\"--no-first-run\",",
    "\"--no-default-browser-check\",",
    "\"--disable-sync\",",
    "\"--disable-features=Translate\",",
    "if (visible) null else \"--headless=new\",",
    "\"--window-size=1280,900\",",
    "\"--autoplay-policy=no-user-gesture-required\",",
    "\"--mute-audio\",",
    ".redirectOutput(File(profile.parentFile ?: profile, \"browser.log\"))",
    "val until = System.currentTimeMillis() + 30_000",
    "error(\"The browser closed as it started (is another window of it using this profile?).\")",
    "error(\"The browser did not open in time.\")",
];

fn source(file: &str) -> String {
    let at = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..").join(FOLDER).join(file);
    fs::read_to_string(&at).unwrap_or_else(|why| panic!("{}: {why}", at.display()))
}

/// `trimIndent()`: the least indent of a line that says anything taken off each, and a first and a last line that say nothing.
fn trim_indent(text: &str) -> String {
    let lines: Vec<&str> = text.split('\n').collect();
    let blank = |line: &&str| line.bytes().all(|b| b == b' ');
    let deep = |line: &&str| line.len() - line.trim_ascii_start().len();
    let least = lines.iter().filter(|line| !blank(line)).map(deep).min().unwrap_or(0);
    let end = lines.len() - 1;
    let kept = lines.iter().enumerate().filter(|(i, line)| !((*i == 0 || *i == end) && blank(line)));
    kept.map(|(_, line)| line.get(least..).unwrap_or_default()).collect::<Vec<_>>().join("\n")
}

/// Each constant and each function of one text, by its name, as Kotlin's compiler leaves it.
fn kotlins(source: &str) -> BTreeMap<String, String> {
    let mut all: BTreeMap<String, String> = BTreeMap::new();
    let mut rest = source;
    while let Some(at) = rest.find(" = \"") {
        let line = rest[..at].rsplit('\n').next().unwrap_or_default();
        let name = line.split(['(', ':']).next().unwrap_or_default().rsplit(' ').next().unwrap_or_default();
        let from = &rest[at + 3..];
        let (text, after) = if let Some(raw) = from.strip_prefix("\"\"\"") {
            let end = raw.find("\"\"\"").expect("its end");
            let mut text = raw[..end].to_string();
            // Longest first: a name that begins another's would be put in its place.
            for (name, value) in all.iter().filter(|(name, _)| name.chars().all(|c| c.is_ascii_uppercase() || c == '_'))
            {
                text = text.replace(&format!("${name}"), value);
            }
            let after = &raw[end + 3..];
            (if after.starts_with(".trimIndent()") { trim_indent(&text) } else { text }, after)
        } else {
            let mut end = 1;
            while from.as_bytes()[end] != b'"' {
                end += if from.as_bytes()[end] == b'\\' { 2 } else { 1 };
            }
            (from[1..end].replace("\\\"", "\""), &from[end + 1..])
        };
        all.insert(name.to_string(), text);
        rest = after;
    }
    all
}

#[test]
fn every_script_is_kotlins_to_the_letter() {
    let kotlin = kotlins(&source(SCRIPTS));
    let (x, y) = (12.0, 3.5);
    let ours: Vec<(&str, String)> = vec![
        ("ELEMENTS", scripts::ELEMENTS.into()),
        ("LINKS", scripts::LINKS.into()),
        ("HTML", scripts::HTML.into()),
        ("PICTURES", scripts::PICTURES.into()),
        ("MARKED_HTML", scripts::MARKED_HTML.into()),
        ("SETTLED", scripts::SETTLED.into()),
        ("HERE", scripts::HERE.into()),
        ("ASKS_LOGIN", scripts::ASKS_LOGIN.into()),
        ("RATIO", scripts::RATIO.into()),
        ("VIDEO", scripts::VIDEO.into()),
        ("VIDEO_INFO", scripts::VIDEO_INFO.into()),
        ("CAPTIONS", scripts::CAPTIONS.into()),
        ("TAKE_SOUND", scripts::TAKE_SOUND.into()),
        ("STOP_LISTENING", scripts::STOP_LISTENING.into()),
        ("at", scripts::at(x, y)),
        ("centre", scripts::centre(7)),
        ("startListening", scripts::start_listening(2.0)),
    ];
    for (name, ours) in &ours {
        let theirs = kotlin.get(*name).unwrap_or_else(|| panic!("PageScripts has no {name}: {:?}", kotlin.keys()));
        let theirs = theirs.replace("$x", "12.0").replace("$y", "3.5").replace("$ref", "7").replace("$rate", "2.0");
        assert_eq!(&theirs, ours, "{name}");
        let named = |at: usize| ours[at + 1..].starts_with(|c: char| c.is_ascii_alphabetic() || c == '{');
        assert!(!ours.match_indices('$').any(|(at, _)| named(at)), "{name} was put together whole");
    }
    assert!(
        source(SCRIPTS).contains(
            "\"window.scrollBy(0, ${if (down) \"\" else \"-\"}Math.round(window.innerHeight * 0.85)); true\""
        )
    );
    assert_eq!(scripts::scroll(true), "window.scrollBy(0, Math.round(window.innerHeight * 0.85)); true");
    assert_eq!(scripts::scroll(false), "window.scrollBy(0, -Math.round(window.innerHeight * 0.85)); true");
    // Nothing of Kotlin's is without its port.
    let named: Vec<&str> = ours.iter().map(|(name, _)| *name).chain(["REF", "PIC", "FIND_VIDEO", "scroll"]).collect();
    let missed: Vec<&String> = kotlin.keys().filter(|name| !named.contains(&name.as_str())).collect();
    assert!(missed.is_empty(), "{missed:?}");
}

#[test]
fn the_lines_the_surface_is_read_from_are_still_there() {
    let source = source(SURFACE);
    for line in PINS {
        assert!(source.contains(line), "{SURFACE} no longer holds\n    {line}");
    }
}
