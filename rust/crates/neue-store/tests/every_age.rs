//! A backup of every shape an older build stored (`fixtures/old/documents.json`), put back by this one: into an empty folder, over a
//! library that stands, cut short at any place, and given on in a backup of this build's own. `kotlin_backups.rs` has the whole files
//! the Kotlin app made; here is what each age had in them.
#![allow(clippy::expect_used, clippy::panic)] // A test says what is missing by failing.

mod old_data;

use std::collections::BTreeMap;
use std::io::{Cursor, Write as _};

use neue_core::backup::{self as shape_of, paths};
use neue_core::duel::log::{DuelCodec, DuelHeader, DuelRecord};
use neue_core::json::{self, Element};
use neue_core::kotlinx;
use neue_core::stored::documents;
use neue_core::stored::generated::{NeuePreferences, WebLibrary};
use neue_profile::DataRoot;
use neue_store::files::{self, Reading};
use neue_store::{backup, decks, prefs};
use old_data::Shape;
use rusqlite::Connection;

const NOW: i64 = 1_798_761_600_000;

/// What the manifest of the first version that made one said (1.0.69), with nothing that came since.
const FIRST: &str = r#"{"format":1,"version":"1.0.69","at":1759300000000,"reason":"By hand","decks":0,"files":0}"#;

/// The folders a backup goes through.
const FOLDERS: [&str; 8] = ["ai", "custom-art", "present", "duel", "world", "shootout", "deckversions", "effects"];

fn zipped(entries: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, data) in entries {
        zip.start_file(name.as_str(), zip::write::SimpleFileOptions::default()).expect("an entry");
        zip.write_all(data).expect("written");
    }
    zip.finish().expect("closed").into_inner()
}

struct Home {
    _dir: tempfile::TempDir,
    root: DataRoot,
    library: Connection,
}

fn home() -> Home {
    let dir = tempfile::tempdir().expect("a folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    let library = neue_store::open(&root).expect("the library");
    Home { _dir: dir, root, library }
}

impl Home {
    fn files(&self) -> BTreeMap<String, Vec<u8>> {
        let all = FOLDERS.iter().flat_map(|folder| self.root.files(folder).expect("listed"));
        all.map(|name| (name.clone(), self.root.read(&name).expect("read"))).collect()
    }

    fn put(&self, name: &str, data: &[u8]) {
        if let Some((folder, _)) = name.rsplit_once('/') {
            self.root.create_dir(folder).expect("its folder");
        }
        self.root.write(name, data).expect("written");
    }

    /// The backup `entries` with the first manifest there was, put back here.
    fn takes(&self, entries: &[(String, Vec<u8>)]) -> backup::Restored {
        let mut all = entries.to_vec();
        all.push((shape_of::MANIFEST.to_string(), FIRST.into()));
        let read = backup::read(&zipped(&all)).expect("a backup");
        backup::restore(&self.library, &self.root, &read, NOW).expect("put back")
    }

    fn gives(&self) -> Vec<u8> {
        let made = backup::Made { version: "2.0.0", reason: "By hand", device: "Another", at: NOW };
        backup::write(&self.library, &self.root, &made).expect("made")
    }
}

/// The entry of a backup each document of the database was, and whether it is one.
fn entry(shape: &Shape) -> Option<String> {
    let of = match shape.reads.as_str() {
        "NeuePreferences" => shape_of::NEUE_UI,
        "WebLibrary" => shape_of::WEBS,
        "PrepCodec.decode" => shape_of::PREP,
        // A card's script and its review are called by its passcode, and by no other name.
        "FxCodec.decode" => return Some("effects/900000001.json".to_string()),
        "FxReviews.decode" => return Some("effects/900000001.review.json".to_string()),
        _ if shape.part.is_none() => return Some(shape.path.clone()),
        _ => return None,
    };
    Some(of.to_string())
}

/// What is a file of the data folder and in no backup, for it is this device's own: a crew's log, a run and its trace, what a campaign
/// has drafted and nobody has kept, what was measured of a deck's brain here, and a take. A kind that is lost in a backup and is not
/// here falls.
const STAYS: [&str; 7] = [
    "ai/run/",
    "ai/crews/",
    "ai/traces/",
    "ai/swarm/c/drafts/",
    "ai/brain/*.checks.json",
    "ai/brain/*/playbook-series.json",
    "present/p/takes/",
];

fn stays(name: &str) -> bool {
    STAYS.iter().any(|own| match own.split_once('*') {
        None => name.starts_with(own),
        Some((before, after)) => name.starts_with(before) && name.ends_with(after),
    })
}

#[test]
fn each_shape_of_each_age_comes_back_is_read_and_is_given_on() {
    let mut wrong = Vec::new();
    let mut back = 0;
    for shape in old_data::shapes().iter().filter(|shape| !shape.refused) {
        let Some(name) = entry(shape) else { continue };
        if stays(&name) {
            assert_eq!(home().takes(&[(name.clone(), shape.text.clone().into())]).files, 0, "{name}");
            continue;
        }
        back += 1;
        let here = home();
        let done = here.takes(&[(name.clone(), shape.text.clone().into())]);
        if !done.left.is_empty() || done.files + done.settings.len() != 1 {
            wrong.push(format!("{} ({name}): {done:?}", shape.test));
            continue;
        }
        let there = home();
        backup::restore(&there.library, &there.root, &backup::read(&here.gives()).expect("a backup"), NOW)
            .expect("put back");
        for (home, whose) in [(&here, "here"), (&there, "given on")] {
            if let Some(why) = lost(home, shape, &name) {
                wrong.push(format!("{} ({name}), {whose}: {why}", shape.test));
            }
        }
    }
    assert!(wrong.is_empty(), "{} of {back}:\n{}", wrong.len(), wrong.join("\n"));
    assert!(back > 100, "{back}");
}

/// What of `shape` is not in `home` as it was.
fn lost(home: &Home, shape: &Shape, name: &str) -> Option<String> {
    let text = shape.text.as_str();
    match name {
        shape_of::NEUE_UI => {
            let was: NeuePreferences = kotlinx::decode(text, &shape_of::CONFIG).expect("read");
            let is = prefs::neue_ui(&home.library).expect("read").value;
            let fresh = prefs::neue_ui(&self::home().library).expect("read").value;
            let held = backup::kept_on_this_device(was, &fresh);
            (is != held).then(|| {
                let words = |p: &NeuePreferences| kotlinx::encode(p, &shape_of::CONFIG).expect("written");
                let (is, was) = (words(&is), words(&held));
                let at = is.bytes().zip(was.bytes()).position(|(a, b)| a != b).unwrap_or(0).saturating_sub(40);
                format!("{}\nis\n{}", &was[at..(at + 120).min(was.len())], &is[at..(at + 120).min(is.len())])
            })
        }
        shape_of::WEBS => {
            let was: WebLibrary = kotlinx::decode(text, &shape_of::CONFIG).expect("read");
            (prefs::webs(&home.library).expect("read").value != was).then(|| "the webs are others".to_string())
        }
        shape_of::PREP => {
            let was = documents::prep(Some(text)).value;
            (prefs::prep(&home.library).expect("read").value != was).then(|| "Prep is another".to_string())
        }
        _ => {
            let Ok(data) = home.root.read(name) else { return Some("it is not there".to_string()) };
            let is = String::from_utf8(data).expect("words");
            if is == text {
                return None;
            }
            // A campaign waits, and so does a course that was being studied: the rest of it is as it was.
            let waits = paths::route(name) == paths::Route::AiCampaign || name.ends_with("/course.json");
            let reads = !matches!(files::read(name, &is), Reading::Unread | Reading::Unknown);
            (!waits || !reads).then(|| format!("{text}\nis\n{is}"))
        }
    }
}

/// What a person chose is the backup's and what is a device's own stays, by name and not by what puts them back.
#[test]
fn an_old_backup_brings_what_was_chosen_and_leaves_what_is_this_devices() {
    let here = home();
    let set = |home: &Home, text: &str| {
        prefs::upsert(&home.library, documents::NEUE_UI, text).expect("stored");
    };
    set(
        &here,
        r#"{"foil":"mine","scale":1.0,"poolColumns":2,"operator":{"port":4001},"ai":{"name":"Here","panelWidth":500}}"#,
    );
    let old = r#"{"foil":"old","scale":1.25,"poolColumns":5,"operator":{"port":4002},"ai":{"name":"There","panelWidth":600}}"#;
    here.takes(&[(shape_of::NEUE_UI.to_string(), old.into())]);
    let now = prefs::neue_ui(&here.library).expect("read").value;
    assert_eq!((now.foil.as_str(), now.pool_columns, now.ai.name.as_str()), ("old", 5, "There"));
    assert!((now.scale - 1.25).abs() < 1e-6);
    assert_eq!((now.operator.port, now.ai.panel_width as i32), (4001, 500));
}

/// A deck's groups and siding as older builds wrote them, in a deck of a backup.
#[test]
fn a_deck_of_each_age_comes_back_with_its_groups_and_its_siding() {
    let mut all = 0;
    for shape in old_data::shapes().iter().filter(|shape| shape.reads == "DeckPayload" && !shape.refused) {
        let Ok(Element::Object(payload)) = json::parse(&shape.text) else { panic!("{}", shape.test) };
        let deck = format!(r#"{{"id":"old","name":"Made up","main":[900000001],"extended":{}}}"#, shape.text);
        let here = home();
        assert_eq!(here.takes(&[("decks/old.json".to_string(), deck.into())]).decks, 1, "{}", shape.test);
        let there = home();
        backup::restore(&there.library, &there.root, &backup::read(&here.gives()).expect("one"), NOW).expect("back");
        for home in [here, there] {
            let kept = decks::by_id(&home.library, "old").expect("asked").expect("there");
            assert_eq!(kept.extended.as_ref(), Some(&payload), "{}", shape.test);
        }
        all += 1;
    }
    assert!(all >= 3, "{all}");
}

/// Every file of every age in one backup: a shape whose path another has too is there once.
fn all_files() -> Vec<(String, Vec<u8>)> {
    let mut all: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    for shape in old_data::shapes().iter().filter(|shape| !shape.refused && shape.part.is_none()) {
        let name = entry(shape).expect("a file");
        if !stays(&name) {
            all.insert(name, shape.text.clone().into());
        }
    }
    // A campaign is one by its log too.
    let campaigns =
        all.keys().filter_map(|name| name.strip_suffix("/campaign.json")).map(|of| format!("{of}/log.jsonl"));
    for log in campaigns.collect::<Vec<_>>() {
        all.entry(log).or_default();
    }
    // So is a study by the notes of its chapters, after its own file.
    let studies = all.keys().filter_map(|name| name.strip_suffix("/course.json")).map(|of| format!("{of}/notes/1.md"));
    for note in studies.collect::<Vec<_>>() {
        all.insert(note, b"What the first chapter says".to_vec());
    }
    all.into_iter().collect()
}

/// A library that stands keeps what the backup says nothing of, to the byte, and has the rest as the backup has it.
#[test]
fn a_library_that_stands_loses_nothing_an_old_backup_does_not_name() {
    let here = home();
    let all = all_files();
    let mine: Vec<(String, Vec<u8>)> =
        all.iter().step_by(3).map(|(name, _)| (format!("{name}.mine.json"), b"{\"mine\":1}".to_vec())).collect();
    for (name, data) in &mine {
        here.put(name, data);
    }
    for (name, _) in all.iter().step_by(2) {
        here.put(name, b"{\"another\":1}");
    }
    let done = here.takes(&all);
    assert_eq!((done.left.as_slice(), done.files), (&[][..], all.len()));
    let now = here.files();
    for (name, data) in &mine {
        assert_eq!(now.get(name), Some(data), "{name}");
    }
    assert_eq!(now.len(), all.len() + mine.len());
    for (name, data) in &all {
        let waits = paths::route(name) == paths::Route::AiCampaign || name.ends_with("/course.json");
        assert!(now[name] == *data || waits, "{name}: {}", String::from_utf8_lossy(&now[name]));
    }
}

/// Cut short anywhere, what comes back of it came back whole, and no campaign and no study comes back in part.
#[test]
fn a_backup_of_every_age_that_was_cut_short_gives_only_what_is_whole() {
    // Its decks come first, and show that it is one.
    let mut all = vec![("decks/old.json".to_string(), br#"{"id":"old","name":"Made up","main":[900000001]}"#.to_vec())];
    all.extend(all_files());
    all.push((shape_of::MANIFEST.to_string(), FIRST.into()));
    let bytes = zipped(&all);
    let whole: BTreeMap<&str, &[u8]> = all.iter().map(|(name, data)| (name.as_str(), data.as_slice())).collect();
    let mut most = 0;
    // In parts of a hundredth, and as each entry begins and has begun.
    let begins = bytes.windows(4).enumerate().filter(|(_, four)| *four == b"PK\x03\x04").map(|(at, _)| at);
    let places = (1..100).map(|part| bytes.len() * part / 100).chain(begins.flat_map(|at| [at, at + 10]));
    for part in places {
        let cut = &bytes[..part];
        // Only the list at its end is cut off: all of it is there, and is found without the list.
        if let Ok(read) = backup::read(cut) {
            assert_eq!(read.entries().count(), all.len(), "{part}");
        }
        let Ok(rest) = backup::read_rest(cut) else { continue };
        let came: Vec<&str> = rest.backup.entries().map(|(name, _)| name).collect();
        most = most.max(came.len());
        for (name, data) in rest.backup.entries() {
            assert_eq!(whole.get(name), Some(&data), "{part}: {name}");
        }
        // A study has as many of its files as the whole one: its notes are files of their own.
        for of in came.iter().filter_map(|name| name.strip_suffix("/course.json")) {
            let files = |all: &[&str]| {
                all.iter().filter(|name| name.strip_prefix(of).is_some_and(|n| n.starts_with('/'))).count()
            };
            assert_eq!(files(&came), files(&whole.keys().copied().collect::<Vec<_>>()), "{part}: {of} in part");
        }
        for of in came.iter().filter_map(|name| name.strip_suffix("/campaign.json")) {
            assert!(came.contains(&format!("{of}/log.jsonl").as_str()), "{part}: {of} would run");
        }
    }
    println!("{most} of {}", all.len());
}

/// One of everything this build keeps, for an older one to take: `NEUE_AGES` names a folder, `gives` leaves `laid.nmtbackup` there, and
/// each older build that took it leaves one of its own, `taken-*.nmtbackup`, which `takes_back` holds against what was given. What the
/// older ones run is in `docs/rust/handoff/tests/`: `taking.rs` in the `neue-store/tests` of a Rust one, `TakingTest.kt` in the
/// `neue/src/jvmTest` of a Kotlin one. Without the folder there is nothing to do.
mod over_the_years {
    use super::*;
    use std::fs;
    use std::path::{Path, PathBuf};

    const DECK: &str = r#"{"id":"old","name":"Made up \u0130","main":[900000001,900000001],"side":[900000002],"notes":"1,5",
        "extended":{"groups":[],"goalsSomebodyHas":{"n":1234.5}},"createdAt":5,"updatedAt":6}"#;
    const SETTINGS: &str = r#"{"scale":1.15,"foil":"across","foilOfALaterOne":{"n":1}}"#;
    const WEBS: &str = r#"{"webs":[{"id":"w","name":"Field","entries":[{"deckId":"old","mine":true,"share":25}]}]}"#;
    const PREP: &str = r#"{"notOfThisAge":[1]}"#;

    fn folder() -> Option<PathBuf> {
        std::env::var_os("NEUE_AGES").map(PathBuf::from)
    }

    /// A file for every store on the list: a `*` is a made-up name, and a folder has one file in it.
    fn every_store() -> Vec<(String, Vec<u8>)> {
        let list = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/stores.txt");
        let list = fs::read_to_string(list).expect("the list");
        let rows =
            list.lines().filter(|line| !line.starts_with([' ', '#', '-'])).filter_map(|line| line.split_once(" | "));
        // Each place of a row: a name with no folder of its own lies beside the one before it.
        let places = rows.flat_map(|(places, _)| {
            let mut folder = String::new();
            let beside = |place: &str| {
                let place = place.split(" (").next().unwrap_or(place).trim_ascii();
                let own = place.trim_end_matches('/').contains('/');
                let whole = if own || folder.is_empty() { place.to_string() } else { format!("{folder}{place}") };
                if own && !place.ends_with('/') {
                    folder = place.rsplit_once('/').map_or(String::new(), |(of, _)| format!("{of}/"));
                }
                whole
            };
            places.split(", ").map(beside).collect::<Vec<_>>()
        });
        let named = places
            .map(|place| place.replace('*', "made-up"))
            .filter(|place| place.contains('/') && !place.contains(' '));
        let file = |place: String| if place.ends_with('/') { format!("{place}made-up.txt") } else { place };
        named.map(file).map(|name| (name.clone(), format!("made up for {name}").into_bytes())).collect()
    }

    fn given() -> Home {
        let here = home();
        // What is on the list and is no document goes first: where a shape is known, it lies there as it is.
        let all = every_store().into_iter().chain(all_files());
        for (name, data) in all.filter(|(name, _)| FOLDERS.iter().any(|folder| name.starts_with(&format!("{folder}/"))))
        {
            here.put(&name, &data);
        }
        // The duel on the table reads: an app sets one aside that does not, in its own `backups/unread`, and none comes back.
        let header = DuelHeader { id: "a-duel".into(), ..DuelHeader::default() };
        let duel = DuelRecord { header, name: "Made up".into(), ..DuelRecord::default() };
        here.put("duel/current.json", DuelCodec::encode(&duel).expect("a duel").as_bytes());
        let words =
            [("decks/old.json", DECK), (shape_of::NEUE_UI, SETTINGS), (shape_of::WEBS, WEBS), (shape_of::PREP, PREP)];
        let done = here.takes(&words.map(|(name, text)| (name.to_string(), text.into())));
        assert_eq!((done.decks, done.settings.len(), done.left.len()), (1, 3, 0), "{done:?}");
        here
    }

    #[test]
    fn gives() {
        let Some(folder) = folder() else { return };
        fs::write(folder.join("laid.nmtbackup"), given().gives()).expect("there");
    }

    /// Whether a document of the library says the same: how it is written may differ, a deck counts as made and changed when it is
    /// put back, and what is a device's own is that one's.
    fn same(name: &str, was: &str, is: &str) -> bool {
        if name == shape_of::NEUE_UI {
            let read = |text: &str| kotlinx::decode::<NeuePreferences>(text, &shape_of::CONFIG).expect("read");
            let fresh = prefs::neue_ui(&home().library).expect("read").value;
            return backup::kept_on_this_device(read(was), &fresh) == backup::kept_on_this_device(read(is), &fresh);
        }
        if name.starts_with("decks/") {
            let read = |text: &str| {
                shape_of::deck(text).map(|deck| shape_of::BackupDeck { created_at: 0, updated_at: 0, ..deck })
            };
            return read(was) == read(is);
        }
        name.starts_with("prefs/") && json::parse(was).ok() == json::parse(is).ok()
    }

    #[test]
    fn takes_back() {
        let Some(folder) = folder() else { return };
        let given = backup::read(&fs::read(folder.join("laid.nmtbackup")).expect("given")).expect("a backup");
        let mut wrong = Vec::new();
        let back = fs::read_dir(&folder).expect("the folder").map(|entry| entry.expect("an entry").path());
        let back: Vec<PathBuf> =
            back.filter(|file| file.file_name().is_some_and(|n| n.to_string_lossy().starts_with("taken-"))).collect();
        for file in &back {
            let read = backup::read(&fs::read(file).expect("read")).expect("a backup");
            for (name, data) in given.entries().filter(|(name, _)| *name != shape_of::MANIFEST) {
                let Some(now) = read.get(name) else {
                    wrong.push(format!("{}: {name} is lost", file.display()));
                    continue;
                };
                let (was, is) = (String::from_utf8_lossy(data), String::from_utf8_lossy(now));
                // A campaign waits after a restore: its log has that line more.
                let waits = name.ends_with("/log.jsonl") && is.starts_with(&*was);
                if was != is && !waits && !same(name, &was, &is) {
                    wrong.push(format!("{}: {name}\n  was {was}\n  is  {is}", file.display()));
                }
            }
            let here = home();
            let done = backup::restore(&here.library, &here.root, &read, NOW).expect("put back");
            if !done.left.is_empty() {
                wrong.push(format!("{}: left {:?}", file.display(), done.left));
            }
        }
        assert!(!back.is_empty(), "nobody took it");
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }
}
