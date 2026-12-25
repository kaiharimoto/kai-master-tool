//! The move of a person's data and the way back, cut off by the power rather than by the program's end: `tools/rewrite/power-cut.sh`
//! has each step here run under `strace`, makes by hand every disk a cut could have left after each of its calls, and has every one
//! of them started again here (`docs/rust/R8.md`). Without `NEUE_CUT` there is nothing to do.
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use neue_core::kotlin;
use neue_core::model::deck::Deck;
use neue_profile::DataRoot;
use neue_store::check::{DATABASE, Snapshot};
use neue_store::start::{self, Began};
use neue_store::{decks, prefs, schema};
use rusqlite::Connection;

type Files = BTreeMap<String, Vec<u8>>;

const LAST: &str = "backups/last-version.txt";
const REPLACED: &str = "backups/replaced";
/// What this app agreed with its place after the switch, over what Kotlin had.
const SINCE: [(&str, &[u8]); 2] = [("sync/state.json", b"{\"since\":1}"), ("sync/place.txt", b"folder:since")];

fn env(name: &str) -> Option<PathBuf> {
    std::env::var_os(name).filter(|value| !value.is_empty()).map(PathBuf::from)
}

fn put(folder: &Path, path: &str, bytes: &[u8]) {
    let to = folder.join(path);
    fs::create_dir_all(to.parent().unwrap()).unwrap();
    fs::write(to, bytes).unwrap();
}

/// Every file of `folder` but the lock.
fn everything(folder: &Path) -> Files {
    let (mut out, mut all) = (Files::new(), vec![folder.to_path_buf()]);
    while let Some(at) = all.pop() {
        for entry in fs::read_dir(at).unwrap().map(Result::unwrap) {
            let path = entry.path();
            if entry.file_type().unwrap().is_dir() {
                all.push(path);
            } else if path != folder.join("neue.lock") {
                let name = path.strip_prefix(folder).unwrap().to_string_lossy().replace('\\', "/");
                out.insert(name, fs::read(path).unwrap());
            }
        }
    }
    out
}

/// What a person has: the library is looked at by itself.
fn persons(all: &Files) -> impl Iterator<Item = (&String, &Vec<u8>)> {
    all.iter().filter(|(path, _)| !path.starts_with("backups/") && !path.starts_with(DATABASE))
}

/// The library in `folder` with whatever lies beside it, read on a copy.
fn library(folder: &Path) -> Result<Snapshot, String> {
    let copy = tempfile::tempdir().unwrap();
    for beside in ["", "-journal", "-wal"] {
        let from = folder.join(format!("{DATABASE}{beside}"));
        if from.exists() {
            fs::copy(from, copy.path().join(format!("{DATABASE}{beside}"))).unwrap();
        }
    }
    let library = Connection::open(copy.path().join(DATABASE)).map_err(|why| why.to_string())?;
    let looked: String =
        library.query_row("PRAGMA integrity_check", [], |row| row.get(0)).map_err(|w| w.to_string())?;
    if looked != "ok" || schema::version(&library).map_err(|why| why.to_string())? < 1 {
        return Err(looked);
    }
    Snapshot::of(&library).map_err(|why| why.to_string())
}

/// What the step does, as the app does it: a start, and the first things written after it.
fn step(name: &str, folder: &Path) {
    let root = DataRoot::open_taken_at(folder).unwrap();
    if name == "ask" {
        return start::ask_back(&root, start::kept(&root).last().unwrap()).unwrap();
    }
    start::opens(&root).unwrap();
    let _held = root.hold(Duration::from_secs(5)).unwrap().unwrap();
    let began = start::begin(&root, "2.0.0").unwrap();
    let library = neue_store::open(&root).unwrap();
    if name == "back" {
        assert!(matches!(began, Began::PutBack(_)), "{began:?}");
        return;
    }
    root.write(LAST, b"2.0.0").unwrap();
    decks::save(&library, "since", "Since", &Deck::default(), None, "", 9).unwrap();
    prefs::upsert(&library, "made.up", "{\"since\":1}").unwrap();
    root.write("ai/MEMORY.md", b"- written since\n").unwrap();
    root.create_dir("ai/decks").unwrap();
    root.write("ai/decks/since.md", b"- made since\n").unwrap();
    root.append_line("ai/feedback.jsonl", b"{\"since\":1}\n").unwrap();
    root.create_dir("custom-art").unwrap();
    root.append("custom-art/7.png.part", b"half of it, ").unwrap();
    root.append("custom-art/7.png.part", b"and the rest").unwrap();
    root.put_in_place("custom-art/7.png.part", "custom-art/7.png").unwrap();
    root.create_dir("sync").unwrap();
    for (name, bytes) in SINCE {
        root.write(name, bytes).unwrap();
    }
}

#[test]
fn one_step() {
    if let (Some(name), Some(folder)) = (env("NEUE_CUT_STEP"), env("NEUE_CUT")) {
        step(name.to_str().unwrap(), &folder);
    }
}

/// A made-up folder as the Kotlin app leaves one; with `hot`, one it was ended in the middle of a write to, and with `wal`,
/// one whose last deck is in the log alone.
#[test]
fn a_home() {
    let (Some(folder), Some(kind)) = (env("NEUE_CUT"), env("NEUE_CUT_HOME")) else { return };
    let path = folder.join(DATABASE);
    let mut library = Connection::open(&path).unwrap();
    schema::bring_up(&mut library).unwrap();
    for n in 0..40 {
        decks::save(&library, &format!("d{n}"), &format!("Deck {n}"), &Deck::default(), None, "", n).unwrap();
    }
    put(&folder, "ai/MEMORY.md", b"- a made-up note\n");
    put(&folder, "ai/decks/d1.md", b"- another\n");
    put(&folder, "ai/feedback.jsonl", b"{\"made\":1}\n");
    put(&folder, "ai/guides/d1.book.json", b"{\"made\":\"up\"}");
    put(&folder, "ai/playbooks/d1.json", b"{\"made\":\"up\"}");
    put(&folder, "ai/seminars/d1/s1.json", b"{\"made\":\"up\"}");
    put(&folder, "custom-art/7.png", b"a made-up picture");
    put(&folder, "sync/state.json", b"{\"kept\":1}");
    put(&folder, "sync/place.txt", b"folder:kept");
    put(&folder, LAST, b"1.3.3");
    if kind == Path::new("wal") {
        // A log no one read into the library yet, without the index beside it, as Android may leave one.
        let _: String = library.query_row("PRAGMA journal_mode = WAL", [], |row| row.get(0)).unwrap();
        decks::save(&library, "logged", "In the log alone", &Deck::default(), None, "", 50).unwrap();
        let both = ["", "-wal"].map(|beside| fs::read(folder.join(format!("{DATABASE}{beside}"))).unwrap());
        drop(library);
        put(&folder, DATABASE, &both[0]);
        put(&folder, &format!("{DATABASE}-wal"), &both[1]);
    } else if kind == Path::new("hot") {
        // Ended with a transaction half in the file: its journal is there, and what it changed is in the library.
        library.execute_batch("PRAGMA cache_size = 1; PRAGMA cache_spill = 1; BEGIN").unwrap();
        for n in 100..400 {
            decks::save(&library, &format!("d{n}"), &"Never saved ".repeat(20), &Deck::default(), None, "", n).unwrap();
        }
        let both = ["", "-journal"].map(|beside| fs::read(folder.join(format!("{DATABASE}{beside}"))).unwrap());
        library.execute_batch("ROLLBACK").unwrap();
        drop(library);
        put(&folder, DATABASE, &both[0]);
        put(&folder, &format!("{DATABASE}-journal"), &both[1]);
    }
}

/// Whether `path` gains a line at a time.
fn is_a_log(path: &str) -> bool {
    Path::new(path).extension().is_some_and(|kind| kind == "jsonl")
}

/// The disks to start, and what the folder held before the step, and after it where nothing was cut.
struct Cut {
    of: PathBuf,
    was: Files,
    is: Files,
    lib_was: Snapshot,
    lib_is: Snapshot,
    /// What the Kotlin app had, before the first start.
    home: Files,
    lib_home: Snapshot,
}

impl Cut {
    fn made(&self, state: &str, folder: &Path) {
        for line in fs::read_to_string(self.of.join("states").join(state)).unwrap().lines() {
            let (sum, path) = line.split_once('\t').unwrap();
            put(folder, path, &fs::read(self.of.join("blobs").join(sum)).unwrap());
        }
    }

    /// Whether what a file holds is what it held before the step, or after it, or a log's part of the way there.
    fn known(&self, path: &str, held: Option<&Vec<u8>>) -> bool {
        let (was, is) = (self.was.get(path), self.is.get(path));
        // A line that was not waited for may be there in part, or as nothing at all: the next one added ends it, and readers pass it by.
        let between = |held: &Vec<u8>, was: &Vec<u8>, is: &Vec<u8>| {
            let more = held.strip_prefix(was.as_slice());
            more.is_some_and(|more| is[was.len()..].starts_with(more) || more.iter().all(|byte| *byte == 0))
        };
        held == was
            || held == is
            || matches!((held, was, is), (Some(held), Some(was), Some(is)) if is_a_log(path) && between(held, was, is))
    }

    /// A start on the first step's disk. What is wrong with it, or how it went.
    fn first(&self, folder: &Path) -> Result<String, String> {
        let root = DataRoot::open_taken_at(folder).unwrap();
        start::opens(&root).map_err(|why| format!("STOPPED {why}"))?;
        let _held = root.hold(Duration::from_secs(5)).unwrap().unwrap();
        let began = start::begin(&root, "2.0.0").map_err(|why| format!("STOPPED {why}"))?;
        let now = everything(folder);
        self.whole(folder, &now)?;
        let kept = start::kept(&root);
        // One of them is the Kotlin app's data as it was, and goes back.
        for place in &kept {
            start::ask_back(&root, place).unwrap();
            root.write(LAST, b"2.0.0").unwrap();
            match start::begin(&root, "2.0.0") {
                Ok(Began::PutBack(_)) => {}
                other => return Err(format!("LOST the kept copy at {place} does not go back: {other:?}")),
            }
            let back = everything(folder);
            let wrong = persons(&self.home).find(|(path, held)| back.get(*path) != Some(*held)).map(|(path, _)| path);
            if let Some(path) = wrong {
                return Err(format!("LOST {path} is not in the copy at {place} as it was"));
            }
            if library(folder)? != self.lib_home {
                return Err(format!("LOST the copy at {place} holds another library"));
            }
        }
        if kept.is_empty() {
            return Err("LOST no copy was kept".to_string());
        }
        Ok(match began {
            Began::Kept(_) => "kept now",
            _ => "kept already",
        }
        .to_string())
    }

    /// Every deck and file there, each as it was or as it was written since.
    fn whole(&self, folder: &Path, now: &Files) -> Result<(), String> {
        let lib = library(folder).map_err(|why| format!("LOST the library: {why}"))?;
        let has = |other: &Snapshot| other.decks.iter().all(|deck| lib.decks.contains(deck));
        if !has(&self.lib_was) && !has(&self.lib_is) {
            return Err("LOST a deck".to_string());
        }
        for path in self.was.keys().chain(self.is.keys()).filter(|path| !path.starts_with("backups/")) {
            if !path.starts_with(DATABASE) && !self.known(path, now.get(path)) {
                return Err(format!("LOST {path} is neither as it was nor as it was written"));
            }
        }
        Ok(())
    }

    /// The same for the way back.
    fn back(&self, folder: &Path, kind: &str) -> Result<String, String> {
        let before = everything(folder);
        self.aside(folder, &before)?;
        let root = DataRoot::open_taken_at(folder).unwrap();
        start::opens(&root).map_err(|why| format!("STOPPED {why}"))?;
        let _held = root.hold(Duration::from_secs(5)).unwrap().unwrap();
        let began = start::begin(&root, "2.0.0").map_err(|why| format!("STOPPED {why}"))?;
        let now = everything(folder);
        self.aside(folder, &now)?;
        if start::is_asked(&root) {
            return Err("LOST it is asked for still".to_string());
        }
        // Refused for want of room as it was tried, which is said, with nothing changed.
        if kind == "full" && persons(&self.was).all(|(path, held)| now.get(path) == Some(held)) {
            return if library(folder)? == self.lib_was {
                Ok("not put back, and all as it stood".to_string())
            } else {
                Err("LOST the library was changed though it was not put back".to_string())
            };
        }
        for (path, held) in persons(&self.home) {
            if now.get(path) != Some(held) {
                return Err(format!("LOST {path} did not go back"));
            }
        }
        if library(folder)? != self.lib_home {
            return Err("LOST the library did not go back".to_string());
        }
        let half = now.keys().find(|path| path.contains(".putting") || path.contains(".making"));
        half.map_or(Ok(()), |path| Err(format!("LEFT {path}")))?;
        Ok(match began {
            Began::PutBack(_) => "put back now",
            Began::AsEver => "put back already",
            _ => return Err(format!("LOST {began:?}")),
        }
        .to_string())
    }

    /// What stood before the way back is in its place or set aside, and never what was agreed since beside the older library.
    fn aside(&self, folder: &Path, now: &Files) -> Result<(), String> {
        let asides: Vec<&str> = now
            .keys()
            .filter_map(|path| path.strip_prefix("backups/")?.split_once('/'))
            .map(|(name, _)| name)
            .filter(|name| name.starts_with("replaced") && !name.ends_with(".making"))
            .collect();
        for (path, held) in persons(&self.was) {
            let safe = now.get(path) == Some(held)
                || asides.iter().any(|name| now.get(&format!("backups/{name}/{path}")) == Some(held));
            if !safe {
                return Err(format!("LOST {path}, as it stood before the way back"));
            }
        }
        let here = library(folder).map_err(|why| format!("LOST the library: {why}"))?;
        let safe = here == self.lib_was
            || asides
                .iter()
                .any(|name| library(&folder.join("backups").join(name)).is_ok_and(|aside| aside == self.lib_was));
        if !safe {
            return Err(format!("LOST the library as it stood before the way back ({REPLACED})"));
        }
        let since = SINCE.iter().any(|(path, held)| now.get(*path).is_some_and(|now| now == held));
        let place = now.contains_key("sync/place.txt") && now.contains_key("sync/state.json");
        if since && place && here == self.lib_home {
            return Err("LOST the older library lies beside what was agreed since".to_string());
        }
        Ok(())
    }
}

#[test]
fn every_disk_is_started() {
    let (Some(of), Some(name)) = (env("NEUE_CUT"), env("NEUE_CUT_KIND")) else { return };
    let whole = |which: &str| (everything(&of.join(which)), library(&of.join(which)).unwrap());
    let ((was, lib_was), (is, lib_is), (home, lib_home)) = (whole("was"), whole("is"), whole("home"));
    let cut = Cut { of: of.clone(), was, is, lib_was, lib_is, home, lib_home };
    let said = fs::read_to_string(of.join("states.tsv")).unwrap();
    let rows: Vec<Vec<&str>> = said.lines().map(|line| line.split('\t').collect()).collect();
    let (next, out) = (AtomicUsize::new(0), Mutex::new(BTreeMap::new()));
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().map_or(4, usize::from) {
            scope.spawn(|| {
                while let Some(row) = rows.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let dir = tempfile::tempdir().unwrap();
                    let folder = dir.path().join("data");
                    fs::create_dir_all(&folder).unwrap();
                    cut.made(row[0], &folder);
                    let went = if name == Path::new("first") { cut.first(&folder) } else { cut.back(&folder, row[2]) };
                    let said = went
                        .unwrap_or_else(|why| kotlin::trim(&why).to_string())
                        .replace(&*folder.to_string_lossy(), "");
                    out.lock()
                        .unwrap()
                        .insert(row[0].parse::<usize>().unwrap(), format!("{}\t{said}", row[1..].join("\t")));
                }
            });
        }
    });
    let mut text = String::new();
    for (state, line) in out.into_inner().unwrap() {
        writeln!(text, "{state}\t{line}").unwrap();
    }
    fs::write(of.join("went.tsv"), text).unwrap();
}
