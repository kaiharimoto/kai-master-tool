//! What the first start on a folder of many files costs on the disk it runs on (`docs/rust/R8.md`, "The first start on somebody's
//! data"). `tools/rewrite/first-start.sh` makes a folder here, has the system forget what it read, and times the start in another
//! process. It holds nothing: it is for reading. Every file is made up.
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use neue_core::model::deck::Deck;
use neue_core::sync::sha256;
use neue_profile::DataRoot;
use neue_store::check::DATABASE;
use neue_store::start::{self, Began};
use neue_store::watch::Watch;
use neue_store::{decks, schema};
use rusqlite::Connection;

/// Where what a person makes most of lies, `{m}` one of many folders, and what it is.
const KINDS: [(&str, &str); 9] = [
    ("ai/sessions", "json"),
    ("ai/traces", "jsonl"),
    ("ai/crews/c{m}", "jsonl"),
    ("duel/replays", "json"),
    ("deckversions/d{m}", "json"),
    ("world/w{m}/files", "txt"),
    ("ai/courses/k{m}", "json"),
    ("ai/decks", "md"),
    ("guide-art/g{m}", "png"),
];
/// How many files the look at the disk itself reads.
const LOOKED_AT: u32 = 100;

fn asked() -> Option<(PathBuf, u32)> {
    let folder = PathBuf::from(std::env::var_os("NEUE_FIRST_START")?);
    Some((folder, std::env::var("NEUE_FIRST_FILES").ok()?.parse().expect("how many files")))
}

/// Numbers that look like chance and are the same every time (xorshift).
struct Chance(u64);

impl Chance {
    fn below(&mut self, most: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % most
    }

    fn bytes(&mut self, long: u64) -> Vec<u8> {
        let mut out = Vec::new();
        while u64::try_from(out.len()).expect("a length") < long {
            out.extend(self.below(u64::MAX).to_le_bytes());
        }
        out
    }
}

fn put(to: &Path, bytes: &[u8]) {
    fs::create_dir_all(to.parent().expect("a folder")).expect("made");
    fs::File::create(to).and_then(|mut file| file.write_all(bytes)).expect("written");
}

/// Notes, JSON and logs of half a kilobyte to 64, small ones the most; one in nine a picture of 100 to 500. Nobody has said what
/// a real folder's come to, so this is a guess.
#[test]
#[ignore = "first-start.sh asks for it"]
fn a_folder_is_made() {
    let Some((folder, files)) = asked() else { return };
    let mut chance = Chance(0x4E45_5545);
    let mut all = 0;
    for n in 0..files {
        let (place, kind) = KINDS[usize::try_from(chance.below(9)).expect("small")];
        let long = if kind == "png" {
            100_000 + chance.below(400_000)
        } else {
            let most = 1 << (10 + chance.below(7));
            most / 2 + chance.below(most / 2)
        };
        all += long;
        let place = place.replace("{m}", &chance.below(40).to_string());
        put(&folder.join(place).join(format!("{n}.{kind}")), &chance.bytes(long));
    }
    for n in 0..LOOKED_AT {
        put(&folder.with_extension("look").join(n.to_string()), &chance.bytes(8_000));
    }
    put(&folder.join("backups/last-version.txt"), b"1.3.3");
    let mut library = Connection::open(folder.join(DATABASE)).expect("a library");
    schema::bring_up(&mut library).expect("made");
    for n in 0..200 {
        decks::save(&library, &format!("d{n}"), &format!("Deck {n}"), &Deck::default(), None, "", n).expect("a deck");
    }
    println!("{files} files, {} MB", all / 1_000_000);
}

/// Every file under `folder`.
fn all_in(folder: &Path) -> Vec<PathBuf> {
    let (mut out, mut folders) = (Vec::new(), vec![folder.to_path_buf()]);
    while let Some(at) = folders.pop() {
        for entry in fs::read_dir(at).expect("listed").map(|entry| entry.expect("one")) {
            let to = if entry.file_type().expect("its kind").is_dir() { &mut folders } else { &mut out };
            to.push(entry.path());
        }
    }
    out
}

#[test]
#[ignore = "first-start.sh asks for it"]
fn the_first_start_is_timed() {
    let Some((folder, files)) = asked() else { return };
    let begun = Instant::now();
    for n in 0..LOOKED_AT {
        fs::read(folder.with_extension("look").join(n.to_string())).expect("read");
    }
    let look = begun.elapsed().as_secs_f64() * 1000.0 / f64::from(LOOKED_AT);

    let root = DataRoot::open_taken_at(&folder).expect("the folder");
    let _held = root.hold(Duration::from_secs(5)).expect("a lock").expect("nobody else has it");
    let at_once = std::env::var("NEUE_FIRST_AT_ONCE").ok().filter(|n| !n.is_empty());
    let watch = at_once.as_ref().map_or_else(Watch::default, |n| Watch::at_once(n.parse().expect("how many at once")));
    let begun = Instant::now();
    start::opens(&root).expect("it opens");
    let [first, last, all] = std::thread::scope(|scope| {
        let start = scope.spawn(|| (start::begin_watched(&root, "2.0.0", &watch), begun.elapsed()));
        let (mut first, mut last) = (None, None);
        while !start.is_finished() {
            let far = watch.far();
            if far.done > 0 {
                first.get_or_insert_with(|| begun.elapsed());
            }
            if far.of > 0 && far.done == far.of {
                last.get_or_insert_with(|| begun.elapsed());
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let (kept, all) = start.join().expect("a start");
        assert!(matches!(&kept, Ok(Began::Kept(copy)) if copy.files == files as usize), "{kept:?}");
        [first.unwrap_or(all), last.unwrap_or(all), all].map(|at| at.as_secs_f64())
    });
    let opened = Instant::now();
    drop(neue_store::open(&root).expect("a library"));
    let opened = opened.elapsed().as_secs_f64();

    // What else lies between the last file copied and the end, done again by itself: the sums of what is in memory by now.
    let kept = folder.join(start::kept(&root).last().expect("a copy"));
    let again = Instant::now();
    for path in all_in(&kept) {
        std::hint::black_box(sha256::hex(&fs::read(path).expect("read")));
    }
    let sums = again.elapsed().as_secs_f64();
    println!(
        "| {} | {files} | {} | {look:.2} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} |",
        std::env::consts::OS,
        at_once.as_deref().unwrap_or("the app's"),
        first,
        last - first,
        all - last,
        sums,
        opened,
        all + opened,
    );
}
