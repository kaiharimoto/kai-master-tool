//! What may wake the window or a thread of the app, file by file and with why (`AmbientLoopLawTest`, `FrameLoopExitLawTest`,
//! `docs/PERFORMANCE.md` §1).
//!
//! Kotlin's app drew 33 frames a second all night because any part of it may loop on the frame clock, so its law reads every
//! loop. Here a page has two ways to ask for a tick and no other: `ambient`, which the shell passes on only while somebody is
//! there, and `wakes`, for what the person asked for and which ends by itself. So a new `wakes`, a thread that sleeps and looks
//! again, or an event loop that never waits is refused until it is named here with what ends it. That no page there is asks for
//! anything at rest is `neue-host/tests/rest.rs`'s.

use std::fs;
use std::path::{Path, PathBuf};

/// The files that say when a tick is next wanted, and what ends it.
const WAKES: &[(&str, &str)] = &[
    ("neue-pages/src/desk.rs", "a press until it is a hold"),
    ("neue-pages/src/fingers.rs", "a finger's press until it is a hold, a phone's tap until it opens its card"),
    ("neue-pages/src/pages/builder.rs", "the desk's"),
    ("neue-pages/src/pages/duel/mod.rs", "cards gliding, dice in the air, a moment said, a press until it is a hold"),
    ("neue-pages/src/pages/prep/drills.rs", "the seconds of a drill the person started"),
    ("neue-pages/src/pages/prep/mod.rs", "the drill's"),
    ("neue-pages/src/shell/mod.rs", "the page's and a note's, and what moves by itself only while somebody is there"),
    ("neue-pages/src/shell/page.rs", "none, unless the page says"),
];

/// The files with a thread that waits by the clock, and why it draws nothing and ends.
const SLEEPS: &[(&str, &str)] = &[
    ("neue-android/src/fetch.rs", "between two requests, no faster than the site allows"),
    ("neue-app/src/pictures.rs", "between two requests, no faster than the site allows"),
    ("neue-host/src/awake.rs", "once, for the system to say it holds the request"),
    ("neue-host/src/crash.rs", "once, for what was on show as the app crashed"),
    ("neue-host/src/health.rs", "a line a minute in the log, for as long as the app runs"),
    ("neue-net/src/door.rs", "a moment, only when the system would not let a connection in"),
    ("neue-net/src/live.rs", "before a request is made again, unless it is stopped first"),
    ("neue-net/src/table.rs", "once, for a duel's last words to go out before the socket closes"),
    (
        "neue-operator/src/center.rs",
        "once before a port or the tunnel is tried again, and once an hour for a missed check-in",
    ),
    (
        "neue-operator/src/inbox.rs",
        "for a message, at most as long as whoever reads it said, or until the server stops",
    ),
    ("neue-operator/src/server.rs", "five moments at most, for this app's own last server to let go of the port"),
    ("neue-operator/src/window.rs", "for the window's answer, five seconds at most"),
    ("neue-pages/src/banlists.rs", "between two requests, no faster than the site allows"),
    ("neue-pages/src/field.rs", "between two requests, no faster than the site allows"),
    ("neue-pages/src/pages/duel/net.rs", "once, for a guest to say who it is"),
    ("neue-pages/src/pages/duel/search_seat.rs", "for the app's own player's answer, until it comes or is stopped"),
    ("neue-profile/src/lock.rs", "for another app on the same folder to close, as this one starts"),
];

/// The crates that are the app; a lane, a test and the build's own tools never run with a window open.
const APP: &[&str] = &[
    "neue-android",
    "neue-app",
    "neue-core",
    "neue-host",
    "neue-kit",
    "neue-net",
    "neue-operator",
    "neue-pages",
    "neue-profile",
    "neue-store",
];

fn crates() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("..").canonicalize().expect("the crates")
}

fn sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).expect("a folder of sources") {
        let path = entry.expect("a file").path();
        if path.is_dir() {
            sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

/// The app's own sources by name, without their comments and what is theirs only under test.
fn shipped() -> Vec<(String, String)> {
    let crates = crates();
    let mut files = Vec::new();
    for name in APP {
        sources(&crates.join(name).join("src"), &mut files);
    }
    files
        .into_iter()
        .map(|path| {
            let name = path.strip_prefix(&crates).expect("one of the crates").to_string_lossy().replace('\\', "/");
            let text = fs::read_to_string(&path).expect("a source");
            let text = text.split("\n#[cfg(test)]\nmod tests").next().unwrap_or_default();
            let code = text.lines().filter(|line| !line.trim_start_matches(' ').starts_with("//"));
            (name, code.collect::<Vec<_>>().join("\n"))
        })
        .collect()
}

/// The files that hold one of `words`, against the ones named: a new one, and one named that no longer does.
fn held_to(named: &[(&str, &str)], words: &[&str]) {
    let found: Vec<String> = shipped()
        .into_iter()
        .filter(|(_, code)| words.iter().any(|word| code.contains(word)))
        .map(|(name, _)| name)
        .collect();
    let mut found: Vec<&str> = found.iter().map(String::as_str).collect();
    found.sort_unstable();
    let named: Vec<&str> = named.iter().map(|(name, _)| *name).collect();
    assert_eq!(found, named, "the files with {words:?}, and the ones this law names with what ends them");
}

#[test]
fn only_what_is_named_asks_for_a_tick() {
    held_to(WAKES, &["fn wakes("]);
}

#[test]
fn only_what_is_named_sleeps_and_looks_again() {
    held_to(SLEEPS, &["thread::sleep(", ".recv_timeout(", ".wait_timeout(", "park_timeout("]);
}

#[test]
fn the_window_waits_and_never_spins() {
    let all = shipped();
    assert!(all.len() > 300, "read {} files", all.len());
    for (name, code) in &all {
        // The words of the event loop that never sleeps, and of a frame asked for by the one before it.
        for word in ["ControlFlow::Poll", "thread::yield_now", "spin_loop"] {
            assert!(!code.contains(word), "{name} holds {word}: a window at rest would take a whole processor");
        }
    }
    let waits = all.iter().filter(|(_, code)| code.contains("ControlFlow::Wait")).count();
    assert!(waits > 0, "the desk's loop waits");
}

/// What moves by itself goes through the one place that knows whether somebody is there.
#[test]
fn what_moves_by_itself_is_asked_for_only_while_somebody_is_there() {
    let all = shipped();
    let asks: Vec<&str> =
        all.iter().filter(|(_, code)| code.contains(".ambient(app)")).map(|(name, _)| name.as_str()).collect();
    assert_eq!(asks, ["neue-pages/src/shell/mod.rs"], "only the shell asks a page what moves on it by itself");
    let shell = all.iter().find(|(name, _)| name == asks[0]).expect("the shell");
    assert!(shell.1.contains("page.ambient(app).filter(|at| app.ambient.awake("), "and passes it on only while awake");
}
