//! The first start and the way back, ended at every moment at which something was written, removed or named, and in the middle of
//! every file that is copied; then started again. A child process counts the moments and ends itself at the one it was given, so
//! every one is met on every system, where a kill by the clock (`tests/move_attacks.rs`) meets some.
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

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

/// Each long file as its copying began, and how many short ones lay whole two folders above it then.
static LONG_ONES: Mutex<Vec<(PathBuf, usize)>> = Mutex::new(Vec::new());

/// Ended with half of `from` in `to`.
pub(super) fn cut(from: &Path, to: &Path) {
    let long = |path: &Path| fs::metadata(path).map_or(0, |meta| meta.len());
    if long(from) >= super::LONG
        && let Some(root) = to.ancestors().nth(2)
    {
        let whole =
            super::files_in(root).expect("the copies").iter().filter(|name| long(&root.join(name)) == SHORT).count();
        LONG_ONES.lock().unwrap_or_else(PoisonError::into_inner).push((to.to_path_buf(), whole));
    }
    if now() {
        let bytes = fs::read(from).expect("what is copied");
        fs::write(to, &bytes[..bytes.len() / 2]).expect("half of it");
        std::process::exit(ENDED);
    }
}

thread_local! {
    /// How many more files the disk gives their names, before it refuses every one: none where it refuses none.
    static NAMED: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
}

pub(super) fn may_be_named() -> std::io::Result<()> {
    match NAMED.get() {
        Some(0) => Err(std::io::Error::other("the disk said no")),
        left => {
            NAMED.set(left.map(|left| left - 1));
            Ok(())
        }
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
const SINCE: [(&str, &[u8]); 6] = [
    ("sync/aside.txt", b"made-up"),
    ("sync/library.txt", b"mark"),
    ("sync/lists.txt", b"5\n"),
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
        // One the Kotlin app was cut off in the saving of (B1082).
        put(folder, "ai/decks/.d2.md.tmp", b"- cut off\n");
        *was.borrow_mut() = data(folder);
    };
    let recovered = Path::new("recovered/cut-off");
    let untouched = |folder: &Path, at: &str| {
        let mut now = data(folder);
        now.retain(|path, _| !path.starts_with(recovered));
        assert!(now == *was.borrow(), "{at}: the data changed");
    };
    for times in [1, 2] {
        at_every_moment(times, made, untouched, |folder, at| {
            untouched(folder, at);
            let root = taken(folder);
            assert_eq!(start::kept(&root), ["backups/before-1.3.3"], "{at}");
            let mut there = everything(folder);
            tidy(&there, at);
            there.retain(|path, _| path.starts_with("recovered"));
            assert_eq!(there, BTreeMap::from([(recovered.join("ai/decks/d2.md"), b"- cut off\n".to_vec())]), "{at}");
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

/// What a power cut leaves of a file nobody waited for: its name, and nothing in it. Or not even that.
fn cut_off(folder: &Path, files: &[&str]) {
    for (n, file) in files.iter().enumerate() {
        let path = folder.join("backups/before-1.3.3/files").join(file);
        if n % 2 == 0 { fs::write(&path, b"").expect("emptied") } else { fs::remove_file(&path).expect("gone") }
    }
}

/// A copy named before its files were waited for, three of them lost with the power, and the app used meanwhile.
fn unsettled(folder: &Path) {
    home(folder);
    put(folder, "guide-art/g1/1.png", b"a made-up picture");
    let root = taken(folder);
    let slow = Watch::on_a_slow_disk();
    assert!(matches!(start::begin_watched(&root, "2.0.0", &slow), Ok(Began::Kept(_))));
    assert_eq!(root.read(super::UNSETTLED).expect("named"), b"backups/before-1.3.3\t0");
    root.write("backups/last-version.txt", b"2.0.0").expect("used here");
    put(folder, "ai/decks/d2.md", b"- made since\n");
    cut_off(folder, &["ai/decks/d1.md", "present/p1/show.json", "guide-art/g1/1.png"]);
}

/// Who was here last cannot be read for a moment: it is asked again, and where it is held still the start says so. It is never taken for the
/// Kotlin app, over whose work the way back that was asked for would not go (B1423).
#[test]
fn who_was_here_last_held_is_asked_again_and_never_taken_for_another() {
    let dir = tempfile::tempdir().expect("a folder");
    let folder = &dir.path().join("data");
    home(folder);
    let root = taken(folder);
    assert!(matches!(start::begin(&root, "2.0.0"), Ok(Began::Kept(_))));
    root.write("backups/last-version.txt", b"2.0.0").expect("used here");
    let kept = start::kept(&root);
    start::ask_back(&root, &kept[0]).expect("asked");
    root.refuse("backups/last-version.txt", u32::MAX);
    assert!(matches!(start::begin(&root, "2.0.0"), Err(Stops::Io(_))));
    root.refuse("backups/last-version.txt", 0);
    assert_eq!((start::kept(&root), start::asked(&root).as_ref()), (kept.clone(), kept.first()));
    assert!(matches!(start::begin(&root, "2.0.0"), Ok(Began::PutBack(_))));
    root.write("backups/last-version.txt", b"2.0.0").expect("used here");
    root.refuse("backups/last-version.txt", 2);
    assert!(matches!(start::begin(&root, "2.0.0"), Ok(Began::AsEver)));
    assert_eq!(start::kept(&root), kept);
}

/// A disk that refuses a way back in its middle, and the undoing of it: it is asked for still at the next start and at the one after that,
/// and only then left, said, so that the app opens again some time. What stood there is kept either way.
#[test]
fn a_way_back_stopped_in_the_middle_is_gone_on_with_twice_and_then_left() {
    for mended in [1, 2, 3] {
        let dir = tempfile::tempdir().expect("a folder");
        let folder = &dir.path().join("data");
        home(folder);
        let files: Vec<String> = (0..5).map(|n| format!("ai/decks/f{n}.md")).collect();
        for file in &files {
            put(folder, file, b"kept");
        }
        let root = taken(folder);
        assert!(matches!(start::begin(&root, "2.0.0"), Ok(Began::Kept(_))));
        root.write("backups/last-version.txt", b"2.0.0").expect("used here");
        for file in &files {
            put(folder, file, format!("since, {file}").as_bytes());
        }
        start::ask_back(&root, "backups/before-1.3.3").expect("asked");
        for start in 1..=3 {
            // One file has its name, and then none: neither the next nor the one before it, given back.
            NAMED.set((start < mended || mended == 3).then_some(1));
            let began = start::begin(&root, "2.0.0");
            NAMED.set(None);
            if start == mended && mended < 3 {
                assert!(matches!(&began, Ok(Began::PutBack(_))), "start {start} of {mended}: {began:?}");
                assert!(files.iter().all(|file| data(folder)[Path::new(file)] == b"kept"));
                break;
            }
            if start < 3 {
                assert!(matches!(&began, Err(Stops::Midway(_))), "start {start}: {began:?}");
                assert_eq!(start::asked(&root).as_deref(), Some("backups/before-1.3.3"), "start {start}");
            } else {
                assert!(matches!(&began, Ok(Began::NotPutBack(Stops::Midway(_)))), "{began:?}");
            }
        }
        assert!(!start::is_asked(&root) && matches!(start::begin(&root, "2.0.0"), Ok(Began::AsEver)));
        let kept = everything(folder);
        for file in &files {
            let since = format!("since, {file}").into_bytes();
            assert!(
                kept.iter().any(|(path, bytes)| path.starts_with("backups") && *bytes == since),
                "{mended}: {file}"
            );
        }
        tidy(&kept, "after");
    }
}

/// B1476: a way back cut off in the middle, by the app's end or by the disk, and then met by one more thing before it could go on. Nothing
/// was changed by the second start, but not everything is as it was: it is asked for still, and said to be partly done.
#[test]
fn a_way_back_refused_after_it_was_cut_off_is_not_said_to_have_changed_nothing() {
    for by_the_disk in [false, true] {
        let dir = tempfile::tempdir().expect("a folder");
        let folder = &dir.path().join("data");
        home(folder);
        let root = taken(folder);
        assert!(matches!(start::begin(&root, "2.0.0"), Ok(Began::Kept(_))));
        root.write("backups/last-version.txt", b"2.0.0").expect("used here");
        for file in ["ai/decks/d1.md", "present/p1/show.json"] {
            put(folder, file, b"since");
        }
        start::ask_back(&root, "backups/before-1.3.3").expect("asked");
        let since = || ["ai/decks/d1.md", "present/p1/show.json"].map(|file| data(folder)[Path::new(file)] == b"since");
        let half = || since() == [false, true];
        if by_the_disk {
            NAMED.set(Some(1));
            assert!(matches!(start::begin(&root, "2.0.0"), Err(Stops::Midway(_))));
            NAMED.set(None);
        } else {
            let mut at = 1;
            while !half() {
                // From the beginning, for the next moment.
                for file in ["ai/decks/d1.md", "present/p1/show.json"] {
                    put(folder, file, b"since");
                }
                start::ask_back(&root, "backups/before-1.3.3").expect("asked again");
                assert!(ended(folder, at), "never half done");
                at += 1;
            }
        }
        assert!(half(), "{by_the_disk}");
        // What the person made since is gone from its place, and the copy cannot be read this once.
        let sums = folder.join("backups/before-1.3.3/sums.txt");
        let was = fs::read(&sums).expect("its sums");
        fs::write(&sums, b"spoilt").expect("spoilt");
        let began = start::begin(&root, "2.0.0");
        assert!(matches!(&began, Err(Stops::Midway(why)) if why.contains("does not read")), "{began:?}");
        assert!(start::is_asked(&root) && half());
        fs::write(&sums, was).expect("whole again");
        assert!(matches!(start::begin(&root, "2.0.0"), Ok(Began::PutBack(_))));
        assert!(since() == [false; 2] && !start::is_asked(&root));
    }
}

/// A way back stopped before the first thing was changed says so, and is let go of: everything is as it was.
#[test]
fn a_way_back_refused_before_it_began_changed_nothing() {
    let dir = tempfile::tempdir().expect("a folder");
    let folder = &dir.path().join("data");
    home(folder);
    let root = taken(folder);
    assert!(matches!(start::begin(&root, "2.0.0"), Ok(Began::Kept(_))));
    root.write("backups/last-version.txt", b"2.0.0").expect("used here");
    put(folder, "ai/decks/d1.md", b"since");
    start::ask_back(&root, "backups/before-1.3.3").expect("asked");
    fs::write(folder.join("backups/before-1.3.3/sums.txt"), b"spoilt").expect("spoilt");
    let was = data(folder);
    assert!(matches!(start::begin(&root, "2.0.0"), Ok(Began::NotPutBack(Stops::Damaged(_)))));
    assert!(data(folder) == was && !start::is_asked(&root));
}

/// The kept copy of `folder` is what its sums say, and goes back over a library and a file that were spoilt since.
fn goes_back(folder: &Path, at: &str) {
    let root = taken(folder);
    put(folder, "ai/decks/d1.md", b"- spoilt\n");
    start::ask_back(&root, "backups/before-1.3.3").expect("asked");
    let began = start::begin(&root, "2.0.0");
    assert!(matches!(began, Ok(Began::PutBack(_))), "{at}: {began:?}");
    let now = data(folder);
    assert_eq!(now[Path::new("ai/decks/d1.md")], b"- a made-up note\n", "{at}");
    assert_eq!(now[Path::new("present/p1/show.json")], b"{\"made\":\"up\"}", "{at}");
}

/// B1062. Ended at every moment of the mending too, and started again.
#[test]
fn a_copy_not_waited_for_is_made_whole_by_the_next_start_wherever_it_ends() {
    let was = std::cell::RefCell::new(BTreeMap::new());
    let made = |folder: &Path| {
        unsettled(folder);
        *was.borrow_mut() = data(folder);
    };
    let untouched = |folder: &Path, at: &str| assert!(data(folder) == *was.borrow(), "{at}: the data changed");
    at_every_moment(1, made, untouched, |folder, at| {
        untouched(folder, at);
        assert!(!folder.join(super::UNSETTLED).exists() && !folder.join(super::MENDING).exists(), "{at}");
        goes_back(folder, at);
    });
}

/// Files changed since the copy cannot be made again: the rest is, and the way back says no, as it must.
#[test]
fn what_was_changed_since_is_not_put_into_the_copy() {
    let dir = tempfile::tempdir().expect("a folder");
    let folder = &dir.path().join("data");
    unsettled(folder);
    put(folder, "ai/decks/d1.md", b"- written since\n");
    let root = taken(folder);
    assert!(matches!(start::begin(&root, "2.0.0"), Ok(Began::AsEver)));
    let kept = folder.join("backups/before-1.3.3/files");
    assert_eq!(fs::read(kept.join("ai/decks/d1.md")).expect("there"), b"");
    assert_eq!(fs::read(kept.join("present/p1/show.json")).expect("again"), b"{\"made\":\"up\"}");
    start::ask_back(&root, "backups/before-1.3.3").expect("asked");
    assert!(matches!(start::begin(&root, "2.0.0"), Ok(Began::NotPutBack(Stops::Damaged(_)))));
    assert_eq!(data(folder)[Path::new("ai/decks/d1.md")], b"- written since\n");
}

/// The next start on the same slow disk: the files are right by then, and are looked at until they were waited for once.
#[test]
fn a_copy_is_looked_at_until_all_of_it_was_waited_for() {
    let dir = tempfile::tempdir().expect("a folder");
    let folder = &dir.path().join("data");
    unsettled(folder);
    let root = taken(folder);
    for _ in 0..2 {
        assert!(matches!(start::begin_watched(&root, "2.0.0", &Watch::on_a_slow_disk()), Ok(Began::AsEver)));
        assert_eq!(root.read(super::UNSETTLED).expect("named still"), b"backups/before-1.3.3\t0");
    }
    // Closed while it is looked at, it is looked at again.
    assert!(matches!(start::begin_watched(&root, "2.0.0", &Watch::closed_after(1)), Err(Stops::Asked)));
    assert!(root.read(super::UNSETTLED).is_ok());
    assert!(matches!(start::begin(&root, "2.0.0"), Ok(Began::AsEver)));
    assert!(root.read(super::UNSETTLED).is_err());
    goes_back(folder, "after");
}

/// A start gives it so long and no longer: the next goes on where it stood, and one that puts the copy back looks at all of it.
#[test]
fn a_copy_is_looked_at_a_part_at_each_start() {
    let made = || {
        let dir = tempfile::tempdir().expect("a folder");
        unsettled(&dir.path().join("data"));
        dir
    };
    let dir = made();
    let folder = &dir.path().join("data");
    let root = taken(folder);
    for done in ["1", "2"] {
        let watch = Watch::one_file_at_a_start();
        assert!(matches!(start::begin_watched(&root, "2.0.0", &watch), Ok(Began::AsEver)));
        assert_eq!(root.read(super::UNSETTLED).expect("named"), format!("backups/before-1.3.3\t{done}").as_bytes());
        assert_eq!(watch.far(), crate::watch::Far::default(), "nothing of it is left on the page");
    }
    assert!(matches!(start::begin_watched(&root, "2.0.0", &Watch::one_file_at_a_start()), Ok(Began::AsEver)));
    assert!(root.read(super::UNSETTLED).is_err(), "the last of the three");
    goes_back(folder, "in three starts");

    let dir = made();
    let folder = &dir.path().join("data");
    let root = taken(folder);
    start::ask_back(&root, "backups/before-1.3.3").expect("asked");
    let began = start::begin_watched(&root, "2.0.0", &Watch::one_file_at_a_start());
    assert!(matches!(began, Ok(Began::PutBack(_))), "{began:?}");
}

/// A list of sums somebody wrote in leads nowhere out of the copy, and one that does not read is asked again.
#[test]
fn a_list_of_sums_leads_nowhere_else() {
    let dir = tempfile::tempdir().expect("a folder");
    let folder = &dir.path().join("data");
    unsettled(folder);
    let root = taken(folder);
    let sums = folder.join("backups/before-1.3.3").join(super::SUMS);
    let was = fs::read_to_string(&sums).expect("there");
    // Its sum is right and its place is not: it would be written beside the copy's files, from beside the person's folder.
    fs::write(dir.path().join("x"), b"made up").expect("written");
    let sum = neue_core::sync::sha256::hex(b"made up");
    let absolute = dir.path().join("x").display().to_string();
    // The last is a device in every folder of Windows, and nothing at all elsewhere.
    let out = ["../x", "ai/../../x", &absolute, "c:x", "ai/nul"];
    let lines = out.map(|name| format!("{sum}  files/{name}\n")).concat();
    fs::write(&sums, format!("{was}{lines}")).expect("written");
    let before = data(folder);
    assert!(matches!(start::begin(&root, "2.0.0"), Ok(Began::AsEver)));
    assert!(data(folder) == before && !sums.with_file_name("x").exists());
    assert!(root.read(super::UNSETTLED).is_err(), "they are passed by, and the rest is done with");
    assert_eq!(fs::read(sums.with_file_name("files").join("ai/decks/d1.md")).expect("again"), b"- a made-up note\n");

    let other = tempfile::tempdir().expect("a folder");
    let folder = &other.path().join("data");
    unsettled(folder);
    fs::write(folder.join("backups/before-1.3.3").join(super::SUMS), [0xFF, 0xFE]).expect("spoilt");
    let root = taken(folder);
    assert!(matches!(start::begin(&root, "2.0.0"), Ok(Began::AsEver)));
    assert!(root.read(super::UNSETTLED).is_ok(), "it stays on the list");
}

/// B1087. A full disk as the copy is settled was called a damaged library, and the person told to move a whole one away.
#[test]
fn only_what_is_wrong_with_the_file_is_damage() {
    use rusqlite::ffi;
    let said = |code: i32| super::unread(&rusqlite::Error::SqliteFailure(ffi::Error::new(code), None));
    for code in [ffi::SQLITE_CORRUPT, ffi::SQLITE_NOTADB, ffi::SQLITE_IOERR_SHORT_READ, ffi::SQLITE_ERROR] {
        assert!(matches!(said(code), Stops::Damaged(_)), "{code}");
    }
    for code in [ffi::SQLITE_FULL, ffi::SQLITE_IOERR_SHMSIZE] {
        assert_eq!(said(code), Stops::NoRoom(0), "{code}");
    }
    for code in
        [ffi::SQLITE_IOERR_WRITE, ffi::SQLITE_IOERR_READ, ffi::SQLITE_CANTOPEN, ffi::SQLITE_READONLY, ffi::SQLITE_BUSY]
    {
        assert!(matches!(said(code), Stops::Io(_)), "{code}");
    }
    let dir = tempfile::tempdir().expect("a folder");
    let folder = &dir.path().join("data");
    home(folder);
    let library = library(folder);
    let long = |path: &Path| fs::metadata(path).expect("there").len();
    let files = long(&folder.join("ai/decks/d1.md")) + long(&folder.join("present/p1/show.json"));
    assert_eq!(super::takes(super::Home { folder, library: &library }), 2 * long(&library) + files);
}

/// Two hundred files, eight of them at once, and one that is not there: it is the one named, and no more are begun for nothing.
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
    assert!(watch.far().done < 150, "the rest was copied for nothing: {}", watch.far().done);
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

/// How long a short file of the next test is.
const SHORT: u64 = 5_000;

/// Two hundred short files and three long ones: a long one is never copied beside another file.
#[test]
fn a_long_file_is_copied_alone() {
    let dir = tempfile::tempdir().expect("a folder");
    let (from, to) = (dir.path().join("data"), dir.path().join("copy"));
    let named = |n: usize| format!("world/w{}/{n:03}", n % 3);
    for n in 0..203 {
        let long = if n % 70 == 0 {
            usize::try_from(super::LONG).expect("small")
        } else {
            usize::try_from(SHORT).expect("small")
        };
        put(&from, &named(n), &vec![7; long]);
    }
    let sources: Vec<_> = (0..203).map(|n| (from.join(named(n)), to.join(named(n)))).collect();
    super::all(&from, &sources, &Watch::default()).expect("every one copied");
    assert_eq!(everything(&to), everything(&from));
    let seen = LONG_ONES.lock().unwrap_or_else(PoisonError::into_inner);
    let beside: Vec<usize> = seen.iter().filter(|(at, _)| at.starts_with(&to)).map(|(_, whole)| *whole).collect();
    assert_eq!(beside, [200; 3], "each long one begins with every short one copied");
}

/// The rest of a copy waited for while the app is open: its line is taken out and no other's.
#[test]
fn a_copy_waited_for_while_the_app_is_open_is_not_looked_at_again() {
    let dir = tempfile::tempdir().expect("a folder");
    let folder = &dir.path().join("data");
    home(folder);
    let root = taken(folder);
    let slow = Watch::on_a_slow_disk();
    assert!(matches!(start::begin_watched(&root, "2.0.0", &slow), Ok(Began::Kept(_))));
    super::relist(folder, "backups/before-1.3.2", Some(4)).expect("another");
    let both = root.read(super::UNSETTLED).expect("both");
    super::rest_settled(folder, "backups/before-1.3.1").expect_err("no such copy");
    assert_eq!(root.read(super::UNSETTLED).expect("still"), both);
    super::rest_settled(folder, "backups/before-1.3.3").expect("waited for");
    assert_eq!(root.read(super::UNSETTLED).expect("the other"), b"backups/before-1.3.2\t4");
    root.write("backups/last-version.txt", b"2.0.0").expect("used here");
    goes_back(folder, "waited for later");
}

/// A disk that never answers holds the first start no longer than it was given, or an update would take the app for one that does not open.
#[test]
fn a_disk_that_never_answers_is_not_waited_for() {
    let (over, never) = std::sync::mpsc::channel::<()>();
    let (tell, told) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let until = Instant::now() + Duration::from_millis(200);
        super::asked_by(until, &Watch::default(), move || {
            let _ = never.recv();
        });
        let _ = tell.send(Instant::now() >= until);
    });
    assert_eq!(told.recv_timeout(Duration::from_secs(30)), Ok(true), "it waits on, or it did not wait at all");
    drop(over);
}

/// Several copies put on the list and taken from it at once: each line is there, or gone, whoever wrote last.
#[test]
fn the_list_of_copies_is_written_by_one_at_a_time() {
    let dir = tempfile::tempdir().expect("a folder");
    let folder = dir.path();
    fs::create_dir_all(folder.join("backups")).expect("made");
    let places: Vec<String> = (0..8).map(|n| format!("{}1.0.{n}", super::KEPT)).collect();
    let all = |done: Option<usize>| {
        let together = std::sync::Barrier::new(places.len());
        std::thread::scope(|threads| {
            for place in &places {
                threads.spawn(|| {
                    together.wait();
                    super::relist(folder, place, done).expect("written");
                });
            }
        });
        super::unsettled(folder).len()
    };
    for _ in 0..5 {
        assert_eq!(all(Some(3)), places.len());
        assert_eq!(all(None), 0);
    }
}
