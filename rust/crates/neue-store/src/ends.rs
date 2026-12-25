//! The first start and the way back, ended at every moment at which something was written, removed or named, and in the middle of
//! every file that is copied; then started again. A child process counts the moments and ends itself at the one it was given, so
//! every one is met on every system, where a kill by the clock (`tests/move_attacks.rs`) meets some.
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use neue_core::model::deck::Deck;
use neue_profile::DataRoot;
use rusqlite::Connection;

use crate::adopt::Stops;
use crate::check::DATABASE;
use crate::start::{self, Began};
use crate::watch::Watch;
use crate::{decks, schema};

/// The child's folder, and the moment it ends at.
const FOLDER: &str = "NEUE_ENDS_FOLDER";
const AT: &str = "NEUE_ENDS_AT";
/// How a child ends at its moment, told from a test that failed.
const ENDED: i32 = 86;

static MOMENTS: AtomicUsize = AtomicUsize::new(0);

/// Whether this moment is the one to end at.
fn now() -> bool {
    let Some(at) = std::env::var(AT).ok().and_then(|at| at.parse::<usize>().ok()) else { return false };
    MOMENTS.fetch_add(1, Ordering::SeqCst) + 1 == at
}

pub(crate) fn moment() {
    if now() {
        std::process::exit(ENDED);
    }
}

/// Ended with half of `from` in `to`.
pub(super) fn cut(from: &Path, to: &Path) {
    if now() {
        let bytes = fs::read(from).expect("what is copied");
        fs::write(to, &bytes[..bytes.len() / 2]).expect("half of it");
        std::process::exit(ENDED);
    }
}

/// What the child does: a start, as the app's.
#[test]
fn a_child_starts() {
    let Ok(folder) = std::env::var(FOLDER) else { return };
    let root = taken(Path::new(&folder));
    let _held = root.hold(Duration::from_secs(5)).expect("a lock").expect("nobody else has it");
    start::begin(&root, "2.0.0").expect("a start");
}

/// A start of `folder` in a process of its own, ended at the moment `at`: whether it came so far.
fn ended(folder: &Path, at: usize) -> bool {
    let status = Command::new(std::env::current_exe().expect("this test"))
        .args(["--exact", "adopt::ends::a_child_starts"])
        .env(FOLDER, folder)
        .env(AT, at.to_string())
        .stdout(Stdio::null())
        .status()
        .expect("a child");
    match status.code() {
        Some(ENDED) => true,
        Some(0) => false,
        other => panic!("moment {at}: the start failed: {other:?}"),
    }
}

/// Where the library of `folder` lies: in it, or as Android has it beside a folder called `files`.
fn library(folder: &Path) -> PathBuf {
    if folder.ends_with("files") { folder.with_file_name("databases").join(DATABASE) } else { folder.join(DATABASE) }
}

fn taken(folder: &Path) -> DataRoot {
    match folder.parent().filter(|_| folder.ends_with("files")) {
        Some(app) => DataRoot::open_taken_apk_at(app).expect("the app's folders"),
        None => DataRoot::open_taken_at(folder).expect("the folder"),
    }
}

fn put(folder: &Path, path: &str, bytes: &[u8]) {
    let to = folder.join(path);
    fs::create_dir_all(to.parent().expect("a folder")).expect("made");
    fs::write(to, bytes).expect("written");
}

fn everything(folder: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let (mut out, mut folders) = (BTreeMap::new(), vec![folder.to_path_buf()]);
    if let Some(databases) = library(folder).parent().filter(|databases| *databases != folder) {
        for entry in fs::read_dir(databases).expect("listed").map(|entry| entry.expect("one")) {
            out.insert(PathBuf::from(entry.file_name()), fs::read(entry.path()).expect("read"));
        }
    }
    while let Some(at) = folders.pop() {
        for entry in fs::read_dir(at).expect("listed").map(|entry| entry.expect("one")) {
            if entry.file_type().expect("its kind").is_dir() {
                folders.push(entry.path());
            } else {
                let name = entry.path().strip_prefix(folder).expect("inside").to_path_buf();
                // The lock is held while Windows is asked to read it.
                if !name.to_string_lossy().ends_with(".lock") {
                    out.insert(name, fs::read(entry.path()).expect("read"));
                }
            }
        }
    }
    out
}

fn home(folder: &Path) {
    for place in [folder, library(folder).parent().expect("its folder")] {
        fs::create_dir_all(place).expect("made");
    }
    let mut library = Connection::open(library(folder)).expect("a library");
    schema::bring_up(&mut library).expect("made");
    decks::save(&library, "d1", "First", &Deck::default(), None, "", 1).expect("a deck");
    drop(library);
    put(folder, "ai/decks/d1.md", b"- a made-up note\n");
    put(folder, "present/p1/show.json", b"{\"made\":\"up\"}");
    put(folder, "backups/last-version.txt", b"1.3.3");
}

fn decks_of(library: &Path) -> Vec<String> {
    let library = crate::read_copy(library).expect("a library");
    decks::all(&library).expect("its decks").iter().map(|deck| deck.entry.name.clone()).collect()
}

/// Nothing half made is left once a start has run to its end.
fn tidy(all: &BTreeMap<PathBuf, Vec<u8>>, at: &str) {
    let half = |path: &&PathBuf| [".making", ".putting"].iter().any(|one| path.to_string_lossy().contains(one));
    assert_eq!(all.keys().find(half), None, "{at}");
}

/// What Kotlin agreed with its place before the switch, and what was agreed after it, with a library set aside in between.
const KEPT_AGREED: [(&str, &[u8]); 2] = [("sync/place.txt", b"folder:kept"), ("sync/state.json", b"{\"kept\":1}")];
const SINCE: [(&str, &[u8]); 5] = [
    ("sync/aside.txt", b"made-up"),
    ("sync/library.txt", b"mark"),
    ("sync/place.txt", b"folder:since"),
    ("sync/state.json", b"{\"since\":1}"),
    ("sync/taken.jsonl", b"{\"device\":\"mark\"}\n"),
];

/// What a person has: all but `backups`.
fn data(folder: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    everything(folder).into_iter().filter(|(path, _)| !path.starts_with("backups")).collect()
}

/// The two ways a system lays an app's data out: all in one folder, and Android's, with the library in a folder beside it.
const LAYOUTS: [&str; 2] = ["data", "app/files"];

/// Every moment in turn, on both layouts: `times` starts ended at it one after another, and then one that runs to its end.
fn at_every_moment(times: usize, made: impl Fn(&Path), between: impl Fn(&Path, &str), after: impl Fn(&Path, &str)) {
    for layout in LAYOUTS {
        for at in 1.. {
            let dir = tempfile::tempdir().expect("a folder");
            let folder = dir.path().join(layout);
            made(&folder);
            let mut came = false;
            for time in 1..=times {
                came |= ended(&folder, at);
                between(&folder, &format!("{layout}, moment {at}, start {time}"));
            }
            assert!(!ended(&folder, usize::MAX), "the last start ends by itself");
            after(&folder, &format!("{layout}, moment {at}"));
            if !came {
                assert!(at > 12, "{layout}: only {at} moments were met");
                break;
            }
        }
    }
}

#[test]
fn a_first_start_ended_at_any_moment_leaves_the_data_and_the_next_keeps_it_whole() {
    let was = std::cell::RefCell::new(BTreeMap::new());
    let made = |folder: &Path| {
        home(folder);
        *was.borrow_mut() = data(folder);
    };
    let untouched = |folder: &Path, at: &str| assert!(data(folder) == *was.borrow(), "{at}: the data changed");
    for times in [1, 2] {
        at_every_moment(times, made, untouched, |folder, at| {
            untouched(folder, at);
            let root = taken(folder);
            assert_eq!(start::kept(&root), ["backups/before-1.3.3"], "{at}");
            tidy(&everything(folder), at);
            // Whole: it goes back over a library and a file that were spoilt since.
            root.write("backups/last-version.txt", b"2.0.0").expect("used here");
            fs::remove_file(library(folder)).expect("gone");
            fs::remove_file(folder.join("ai/decks/d1.md")).expect("gone");
            start::ask_back(&root, "backups/before-1.3.3").expect("asked");
            assert!(matches!(start::begin(&root, "2.0.0"), Ok(Began::PutBack(back)) if back.put == 2), "{at}");
            assert_eq!(decks_of(&library(folder)), ["First"], "{at}");
            let now = data(folder);
            assert!(
                was.borrow().iter().all(|(path, bytes)| path == Path::new(DATABASE) || now[path] == *bytes),
                "{at}"
            );
        });
    }
}

/// The window over a copy closed at every file in turn: the folder is as it was to the last byte, with nothing half made in it, and
/// the next start begins again and does it whole. The same of a way back, which is still asked for.
#[test]
fn a_window_closed_over_the_copy_leaves_the_folder_as_it_was() {
    let closed_everywhere = |folder: &Path, at: &str| {
        let was = everything(folder);
        let root = taken(folder);
        let mut asks = 0;
        loop {
            let watch = Watch::closed_after(asks);
            match start::begin_watched(&root, "2.0.0", &watch) {
                Err(Stops::Asked) => assert!(everything(folder) == was, "{at}, closed after {asks}: something changed"),
                Ok(began) => return (asks, began, watch.far()),
                other => panic!("{at}, closed after {asks}: {other:?}"),
            }
            asks += 1;
        }
    };
    for layout in LAYOUTS {
        let dir = tempfile::tempdir().expect("a folder");
        let folder = &dir.path().join(layout);
        home(folder);
        let (asks, began, far) = closed_everywhere(folder, layout);
        assert!(matches!(began, Began::Kept(_)) && asks > 6, "{layout}: {asks} times asked");
        assert_eq!((far.done, far.of, far.back), (3, 3, false), "the library and two files");
        let root = taken(folder);
        assert_eq!(start::kept(&root), ["backups/before-1.3.3"]);
        tidy(&everything(folder), layout);

        root.write("backups/last-version.txt", b"2.0.0").expect("used here");
        put(folder, "ai/decks/d1.md", b"- written since\n");
        start::ask_back(&root, "backups/before-1.3.3").expect("asked");
        let (asks, began, far) = closed_everywhere(folder, layout);
        assert!(matches!(began, Began::PutBack(_)) && asks > 4 && far.back, "{layout}: {asks} times asked, {began:?}");
        assert_eq!(data(folder)[Path::new("ai/decks/d1.md")], b"- a made-up note\n");
        tidy(&everything(folder), layout);
    }
}

/// The library away at one start and back at the next, each ended at every moment: kept whole, under the version that made it.
#[test]
fn a_library_that_was_away_is_kept_when_it_is_back_wherever_a_start_ended() {
    let (db, away) = (|folder: &Path| library(folder), |folder: &Path| folder.join("logs/away"));
    for (layout, at) in LAYOUTS.into_iter().flat_map(|layout| (1..30).map(move |at| (layout, at))) {
        let dir = tempfile::tempdir().expect("a folder");
        let folder = &dir.path().join(layout);
        home(folder);
        fs::create_dir_all(folder.join("logs")).expect("made");
        fs::rename(db(folder), away(folder)).expect("away");
        ended(folder, at);
        assert!(!ended(folder, usize::MAX), "moment {at}");
        let root = taken(folder);
        drop(crate::open(&root).expect("an empty library"));
        root.write("backups/last-version.txt", b"2.0.0").expect("used here");
        fs::rename(away(folder), db(folder)).expect("back");
        ended(folder, at);
        ended(folder, usize::MAX);
        assert_eq!(start::kept(&root), ["backups/before-1.3.3"], "moment {at}");
        assert!(root.read("backups/gone.txt").is_err(), "moment {at}");
    }
}

#[test]
fn a_way_back_ended_at_any_moment_goes_on_and_loses_nothing() {
    let made = |folder: &Path| {
        home(folder);
        let root = taken(folder);
        assert!(matches!(start::begin(&root, "2.0.0"), Ok(Began::Kept(_))));
        root.write("backups/last-version.txt", b"2.0.0").expect("used here");
        let library = Connection::open(library(folder)).expect("the library");
        decks::save(&library, "d2", "Since", &Deck::default(), None, "", 9).expect("a deck");
        drop(library);
        put(folder, "ai/decks/d1.md", b"- written since\n");
        put(folder, "ai/decks/d2.md", b"- made since\n");
        for (name, bytes) in SINCE {
            put(folder, name, bytes);
        }
        start::ask_back(&root, "backups/before-1.3.3").expect("asked");
    };
    // What stood here is in its place or set aside, at every moment.
    let somewhere = |folder: &Path, at: &str| {
        let all = everything(folder);
        assert!(all.values().any(|bytes| bytes == b"- written since\n"), "{at}: what stood here is lost");
        assert_eq!(all[Path::new("ai/decks/d2.md")], b"- made since\n", "{at}");
        assert!(library(folder).exists(), "{at}: no library");
        // What was agreed since never lies beside the older library: its decks would be deleted everywhere.
        let place = all.get(Path::new("sync/place.txt")).map(Vec::as_slice);
        let older = decks_of(&library(folder)) == ["First"];
        assert!(place != Some(b"folder:since") || !older, "{at}: the older library has the newer agreement");
        let whole = |of: &[(&str, &[u8])]| {
            of.iter().all(|(name, bytes)| all.get(Path::new(name)).is_some_and(|is| is == bytes))
        };
        assert!(place.is_none() || whole(if older { &KEPT_AGREED } else { &SINCE }), "{at}: half an agreement");
    };
    // Somebody who synced before the switch, and somebody who first did after it.
    for (times, synced) in [(1, true), (2, true), (1, false), (2, false)] {
        let made = |folder: &Path| {
            if synced {
                for (name, bytes) in KEPT_AGREED {
                    put(folder, name, bytes);
                }
            }
            made(folder);
        };
        at_every_moment(times, made, somewhere, |folder, at| {
            somewhere(folder, at);
            let all = everything(folder);
            tidy(&all, at);
            let agreed = all.keys().filter(|path| path.starts_with("sync")).count();
            assert_eq!(agreed, if synced { KEPT_AGREED.len() } else { 0 }, "{at}: what was agreed");
            assert_eq!(decks_of(&library(folder)), ["First"], "{at}");
            assert_eq!(all[Path::new("ai/decks/d1.md")], b"- a made-up note\n", "{at}");
            let replaced = |path: &&PathBuf| path.to_string_lossy().contains("replaced") && path.ends_with(DATABASE);
            let aside: Vec<_> = all.keys().filter(replaced).map(|path| decks_of(&folder.join(path))).collect();
            assert!(aside.iter().any(|names| names.contains(&"Since".to_string())), "{at}: {aside:?}");
            let root = taken(folder);
            assert!(!start::is_asked(&root), "{at}: asked for still");
        });
    }
}

/// A Heavy Swarm campaign that ran when the copy was kept and has ended since: put back, it waits for the person's Go on.
#[test]
fn a_campaign_that_ended_since_is_put_back_paused() {
    use neue_core::ai::swarm::campaign_log::{self, kinds};
    let dir = tempfile::tempdir().expect("a folder");
    let (folder, log) = (dir.path(), "ai/swarm/c1/log.jsonl");
    let line = |n: i32, kind: &str| format!("{{\"n\":{n},\"at\":{n},\"kind\":\"{kind}\"}}\n");
    home(folder);
    // The last line cut off, as a crash leaves it.
    put(
        folder,
        log,
        format!("{}{}", line(1, kinds::MADE), neue_core::kotlin::trim_end(&line(2, kinds::CYCLE_BEGAN))).as_bytes(),
    );
    let root = taken(folder);
    assert!(matches!(start::begin(&root, "2.0.0"), Ok(Began::Kept(_))));
    root.write("backups/last-version.txt", b"2.0.0").expect("used here");
    put(folder, log, format!("{}{}{}", line(1, kinds::MADE), line(2, kinds::CYCLE_BEGAN), line(3, "over")).as_bytes());
    start::ask_back(&root, "backups/before-1.3.3").expect("asked");
    assert!(matches!(start::begin(&root, "2.0.0"), Ok(Began::PutBack(_))));
    let text = fs::read_to_string(folder.join(log)).expect("the log");
    let said: Vec<_> = campaign_log::read(Some(&text)).into_iter().map(|entry| (entry.n, entry.kind)).collect();
    let expected = [(1, kinds::MADE), (2, kinds::CYCLE_BEGAN), (3, kinds::PAUSED)];
    assert_eq!(said, expected.map(|(n, kind)| (n, kind.to_string())), "{text}");
}

/// Two hundred files, eight of them at once, and one that is not there in the middle: it is the one named, and
/// those begun before it are done with.
#[test]
fn a_file_that_cannot_be_copied_stops_the_others_and_is_named() {
    let dir = tempfile::tempdir().expect("a folder");
    let (from, to) = (dir.path().join("data"), dir.path().join("copy"));
    for n in 0..200_u32 {
        put(&from, &format!("ai/{}/{n:03}.md", n % 7), &n.to_le_bytes().repeat(30_000));
    }
    let named = |n: u32| format!("ai/{}/{n:03}.md", n % 7);
    let sources: Vec<_> = (0..200).map(|n| (from.join(named(n)), to.join(named(n)))).collect();
    let watch = Watch::default();
    super::all(&from, &sources, &watch).expect("every one copied");
    assert_eq!((watch.far().done, watch.far().of), (200, 200));
    assert_eq!(everything(&to), everything(&from));

    fs::remove_dir_all(&to).expect("again");
    fs::remove_file(from.join(named(60))).expect("gone");
    let watch = Watch::default();
    let why = super::all(&from, &sources, &watch).expect_err("one is gone");
    let place = Path::new("ai/4/060.md").display().to_string();
    assert!(matches!(&why, Stops::Io(said) if said.starts_with(&place)), "{why:?}");
    assert!(watch.far().done >= 60, "what was begun before it is done with: {}", watch.far().done);
}

#[test]
fn two_files_are_the_same_to_their_last_byte_or_not_at_all() {
    let dir = tempfile::tempdir().expect("a folder");
    let (one, other) = (dir.path().join("one"), dir.path().join("other"));
    for long in [0, 1, 65_535, 65_536, 65_537, 200_000] {
        let bytes = vec![7; long];
        fs::write(&one, &bytes).expect("written");
        fs::write(&other, &bytes).expect("written");
        assert!(super::same(&one, &other).expect("read"), "{long} bytes");
        for at in [0, long / 2, long.saturating_sub(1)] {
            let mut off = bytes.clone();
            let Some(byte) = off.get_mut(at) else { continue };
            *byte = 8;
            fs::write(&other, &off).expect("written");
            assert!(!super::same(&one, &other).expect("read"), "{long} bytes, another at {at}");
        }
        fs::write(&other, [&bytes[..], &[7]].concat()).expect("written");
        assert!(!super::same(&one, &other).expect("read"), "{long} bytes and one more");
    }
    fs::remove_file(&other).expect("gone");
    assert!(super::same(&one, &other).is_err(), "one that is not there");
}
