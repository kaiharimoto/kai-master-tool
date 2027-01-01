//! A desk's disk that is really full: NTFS, APFS and Linux's refuse in ways of their own, and `SQLite` on each of them. A process of its own
//! fills a small disk to its last byte, changes the deck and the duel on it, and is closed by its X or ended by force; then it is
//! opened again, with room and without.
//!
//! By hand, on a disk made for it, which has the system's temporary files of these processes too, as a full system disk has:
//!
//!     NEUE_SMALL_DISK=<its folder> cargo test -p neue-host --test full_disk -- --ignored --exact a_full_disk_of_a_desk --nocapture
//!
//! Nothing else is ever filled: at [`MOST`] it gives up, and takes its file away.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use neue_core::duel::log::DuelHeader;
use neue_core::model::card::CardId;
use neue_host::{Host, builder, seed};
use neue_kit::fonts::Fonts;
use neue_pages::ai::face::hold_still;
use neue_pages::desk::Input;
use neue_pages::pages::duel::Duels;
use neue_profile::DataRoot;

const DISK: &str = "NEUE_SMALL_DISK";
const WAY: &str = "NEUE_FULL_WAY";
/// The largest disk this fills.
const MOST: u64 = 512 * 1024 * 1024;
const BEFORE: &str = "Lanterns while there was room";
const AFTER: &str = "Lanterns on the full disk";

fn disk() -> PathBuf {
    PathBuf::from(std::env::var_os(DISK).expect("a small disk of its own: NEUE_SMALL_DISK"))
}

fn open(root: &DataRoot) -> Host {
    let fonts = Fonts::new().expect("the fonts");
    let mut host = Host::new(fonts, builder::own(Ok(root)), None, Box::new(|words| println!("log: {words}")));
    hold_still(&mut host.app, true);
    host.restarted(root);
    host.set_window(1920, 1080, 1.0);
    host
}

/// So long of the app's own life; what it says to the person meanwhile is printed, each thing once.
fn lives(host: &mut Host, long: Duration, last: &mut String) {
    let until = Instant::now() + long;
    while Instant::now() < until {
        host.dispatch(Input::Tick);
        host.tick();
        let now = host.app.notes.said().map_or("", |note| note.words());
        if now != last {
            *last = now.to_string();
            if !now.is_empty() {
                println!("said: {now}");
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn says(host: &mut Host, line: &str) {
    host.app.with(|duels: &mut Duels, app| duels.say(app, line));
}

/// The disk filled until not a byte more is taken, three times over with a moment between.
fn fills(filler: &Path) -> u64 {
    let mut file = OpenOptions::new().create(true).append(true).open(filler).expect("the filler");
    let (mut long, mut full) = (0, 0);
    // Of no pattern: a disk that makes files smaller would take it for ever.
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    let piece: Vec<u8> = std::iter::repeat_with(|| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state.to_le_bytes()
    })
    .take(1 << 17)
    .flatten()
    .collect();
    while full < 3 {
        let was = long;
        for size in [piece.len(), 64 * 1024, 4 * 1024, 256, 1] {
            while let Ok(wrote @ 1..) = file.write(&piece[..size]) {
                long += wrote as u64;
                if long > MOST {
                    drop(file);
                    std::fs::remove_file(filler).expect("taken away");
                    panic!("{} is no small disk", filler.display());
                }
            }
        }
        let _ = file.sync_all();
        full = if long == was { full + 1 } else { 0 };
        std::thread::sleep(Duration::from_millis(300));
    }
    long
}

/// The room given back. A disk that is full to the last byte may have none to take a name out of a folder, and has to cut a file shorter.
fn empties(filler: &Path) {
    if std::fs::remove_file(filler).is_err()
        && let Ok(file) = File::options().write(true).open(filler)
    {
        file.set_len(0).expect("cut to nothing");
        drop(file);
        let _ = std::fs::remove_file(filler);
    }
}

/// A desk's hour on a disk that fills, until its end.
#[test]
#[ignore = "begun by the test below, in a process that is ended"]
fn works_on_it() {
    let (disk, Ok(way)) = (disk(), std::env::var(WAY)) else { return };
    let root = DataRoot::open_at(&disk.join("data")).expect("a data folder");
    let mut host = open(&root);
    let mut last = String::new();
    host.app.with(|duels: &mut Duels, app| duels.start(app, &DuelHeader::default()));
    says(&mut host, BEFORE);
    host.app.builder.deck.main.push(CardId(900_000_001));
    host.app.builder.dirty = true;
    lives(&mut host, Duration::from_secs(4), &mut last);
    assert!(!host.app.builder.dirty, "with room it is saved");
    if way == "asked" {
        // As where the app opened on a full disk, and had no room to keep aside.
        root.remove_file("operator/spare").expect("no room kept aside");
    }
    println!("filled: {} bytes", fills(&disk.join("filler")));
    host.app.builder.deck.main.push(CardId(900_000_002));
    host.app.builder.dirty = true;
    says(&mut host, AFTER);
    lives(&mut host, Duration::from_secs(8), &mut last);
    if way == "killed" {
        std::process::abort();
    }
    let may = host.closes();
    let read = host.lay_out().expect("a page").placed.readings();
    let asked = read.iter().find(|r| r.value.contains("nowhere") || r.value.contains("Close without saving"));
    println!("closes: {may}");
    println!("asked: {}", asked.map_or("", |r| r.value.as_str()));
    host.closing();
    std::process::exit(0);
}

/// Opened again: what stands.
#[test]
#[ignore = "begun by the test below"]
fn opens_on_it() {
    let root = DataRoot::open_at(&disk().join("data")).expect("a data folder");
    let mut host = open(&root);
    let mut last = String::new();
    println!("deck: {}", host.app.builder.deck.main.len());
    lives(&mut host, Duration::from_secs(3), &mut last);
    let duel = host.app.with(|duels: &mut Duels, app| {
        duels.reload(app);
        duels.shown().map(|g| g.played().iter().map(|e| format!("{:?}", e.action)).collect::<Vec<_>>().concat())
    });
    println!("duel: {}", duel.unwrap_or_default());
    for copy in root.files("recovered").unwrap_or_default() {
        println!("copy: {copy}");
    }
    host.closing();
    std::process::exit(0);
}

/// What a process of ours said, its lines by what they begin with.
struct Told(String);

impl Told {
    fn of(test: &str, way: &str, ends: bool) -> Self {
        let disk = disk();
        let ended = Command::new(std::env::current_exe().expect("this program"))
            .args(["--ignored", "--exact", test, "--nocapture"])
            .env(WAY, way)
            .envs(["TMPDIR", "TEMP", "TMP"].map(|name| (name, &disk)))
            .output()
            .expect("it ran");
        let said = String::from_utf8_lossy(&ended.stdout).into_owned();
        println!("--- {test}, {way}\n{said}{}", String::from_utf8_lossy(&ended.stderr));
        assert_eq!(ended.status.success(), ends, "{way}: how {test} ended");
        Told(said)
    }

    fn all(&self, what: &str) -> Vec<&str> {
        self.0.lines().filter_map(|line| line.strip_prefix(what)?.strip_prefix(": ")).collect()
    }

    fn one(&self, what: &str) -> &str {
        self.all(what).first().copied().unwrap_or_else(|| panic!("no {what} in {}", self.0))
    }
}

#[test]
#[ignore = "by hand: it fills a small disk made for it (NEUE_SMALL_DISK)"]
fn a_full_disk_of_a_desk() {
    let disk = disk();
    let (data, filler) = (disk.join("data"), disk.join("filler"));
    let scene = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder");
    let mut wrong = Vec::new();
    for (way, still_full) in
        [("closed", false), ("closed", true), ("asked", false), ("asked", true), ("killed", false), ("killed", true)]
    {
        let case = format!("{way}, opened again {}", if still_full { "with the disk still full" } else { "with room" });
        empties(&filler);
        if data.exists() {
            std::fs::remove_dir_all(&data).expect("the last one goes");
        }
        // Put there by this process, whose temporary folder is the system's: the folder is made beside it and copied.
        let whole = tempfile::tempdir().expect("a folder");
        let root = DataRoot::open_at(&whole.path().join("data")).expect("a data folder");
        seed::seed(&root, &scene, 1_797_893_759_000).expect("the made-up scene");
        drop(root);
        copied(&whole.path().join("data"), &data);

        let first = Told::of("works_on_it", way, way != "killed");
        if !still_full {
            empties(&filler);
        }
        let again = Told::of("opens_on_it", way, true);
        let mut held = |right: bool, words: &str| {
            println!("{}: {case}: {words}", if right { "ok" } else { "FAILED" });
            if !right {
                wrong.push(format!("{case}: {words}"));
            }
        };
        held(first.all("said").iter().any(|said| said.contains("not saved")), "that the deck is not saved is said");
        let deck = again.one("deck").parse::<usize>().expect("a number");
        let before = builder_cards();
        let copied = !again.all("copy").is_empty() && again.all("said").iter().any(|said| said.contains("kept as"));
        let (stands, duel) = (deck == before + 2, again.one("duel").contains(AFTER));
        let told =
            again.all("said").iter().any(|said| said.contains("could not be kept") || said.contains("could be kept"));
        held(deck > before, "what was saved while there was room stands");
        held(again.one("duel").contains(BEFORE), "and what was said at the table then");
        match way {
            "closed" => {
                held(first.one("closes") == "true", "with the room kept aside it may close, and nobody is asked");
                held(stands || copied, "the deck's last change stands, or a copy of it is offered");
                held(duel, "and the duel's");
            }
            "asked" => {
                held(
                    first.one("closes") == "false" && !first.one("asked").is_empty(),
                    "the person is asked before it closes",
                );
                held(stands || copied || told, "closed all the same, what is gone is said as it opens again");
            }
            _ => held(stands || copied || told || !first.all("said").is_empty(), "ended by force, it had said so"),
        }
        println!("   deck {deck} of {}, copy {copied}, the duel whole: {duel}, told as it opened: {told}", before + 2);
    }
    empties(&filler);
    let _ = std::fs::remove_dir_all(&data);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// How many cards the made-up scene's deck has in its main part.
fn builder_cards() -> usize {
    let dir = tempfile::tempdir().expect("a folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    let scene = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder");
    seed::seed(&root, &scene, 1_797_893_759_000).expect("the made-up scene");
    open(&root).app.builder.deck.main.len()
}

fn copied(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).expect("made");
    for entry in std::fs::read_dir(from).expect("listed").flatten() {
        let (from, to) = (entry.path(), to.join(entry.file_name()));
        if from.is_dir() {
            copied(&from, &to);
        } else {
            std::fs::copy(&from, &to).expect("copied");
        }
    }
}
