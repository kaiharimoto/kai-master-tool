//! B1601: a data folder on a share is opened: the backup on this computer first, who else has it open, and this computer's own word last.
//! Nothing of the folder moves before that. All made up, and the share with it.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use neue_core::files::open_there::{Here, OpenThere, stamp};
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use neue_profile::{DataRoot, lock::Hold};
use neue_store::adopt::Stops;
use neue_store::backup::{self, Made};
use neue_store::share::Watched;
use neue_store::watch::Watch;
use neue_store::{check::DATABASE, share};

const AT: i64 = 1_798_985_400_000;
const MINUTE: i64 = 60_000;
const SOON: Duration = Duration::from_millis(30);

struct Share {
    dir: tempfile::TempDir,
    root: DataRoot,
    here: DataRoot,
    hold: Option<Hold>,
}

fn saves(root: &DataRoot, cards: usize) {
    let library = neue_store::open(root).expect("a library");
    let deck = Deck { main: vec![CardId(900_000_001); cards], ..Deck::default() };
    neue_store::decks::save(&library, "made-up", "Made up", &deck, None, "", 1).expect("saved");
}

impl Share {
    fn empty() -> Self {
        let dir = tempfile::tempdir().expect("a scratch folder");
        fs::create_dir(dir.path().join("data")).expect("made");
        let root = DataRoot::open_shared_at(&dir.path().join("data")).expect("a share");
        let hold = root.hold(Duration::ZERO).expect("it can be locked");
        let here = root.on_this_computer().expect("a place on this computer");
        Share { dir, root, here, hold }
    }

    fn new() -> Self {
        let share = Self::empty();
        saves(&share.root, 40);
        share.root.create_dir("ai/decks").expect("made");
        share.root.write("ai/decks/a.md", b"a note").expect("written");
        share
    }

    fn data(&self) -> PathBuf {
        self.dir.path().join("data")
    }

    fn keep(&self, at: i64) -> Result<Option<share::Kept>, Stops> {
        let made = Made { version: "2.0.0", reason: "Before opening", device: "Here", at };
        share::keep(&self.root, &self.here, &made, &stamp(at, 0), &Watch::default())
    }

    fn copy(&self, file: &str) -> backup::Backup {
        backup::read(&self.here.read(&format!("{}/{file}", share::COPIES)).expect("there")).expect("a backup")
    }
}

/// Every file below `at`, by what is in it and when it was last changed.
fn all(at: &Path) -> BTreeMap<PathBuf, (Vec<u8>, std::time::SystemTime)> {
    let mut out = BTreeMap::new();
    for one in fs::read_dir(at).expect("listed").map(|one| one.expect("one").path()) {
        if one.is_dir() {
            out.extend(all(&one));
        } else if !one.ends_with("neue.lock") {
            let about = fs::metadata(&one).expect("there").modified().expect("a time");
            out.insert(one.clone(), (fs::read(&one).expect("read"), about));
        }
    }
    out
}

fn desk() -> OpenThere {
    let (id, name, run) = ("desk1234".into(), "Desk".into(), "r7".into());
    OpenThere { id, name, run, opened: AT, renewed: AT + 52 * MINUTE, closed: false }
}

fn mine() -> OpenThere {
    OpenThere { id: "here1234".into(), name: "Here".into(), ..desk() }
}

/// Another computer's file, which the wall here knows nothing of.
fn puts(share: &Share, one: &OpenThere) {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    fs::create_dir_all(share.data().join("open")).expect("made");
    // In one step, as the app writes every file.
    let half = share.data().join(format!("open/x.writing-9-{}.tmp", NEXT.fetch_add(1, Ordering::Relaxed)));
    fs::write(&half, one.text()).expect("written");
    fs::rename(&half, share.data().join("open").join(one.file())).expect("in its place");
}

#[test]
fn a_backup_is_made_here_and_nothing_there_moves() {
    let share = Share::new();
    // What another program of the app's left half written is nobody's to clear yet.
    fs::write(share.data().join("ai/decks/b.md.writing-1-1.tmp"), "half").expect("left");
    let before = all(&share.data());
    let kept = share.keep(AT).expect("kept").expect("something");
    assert_eq!(all(&share.data()), before);
    assert_eq!(kept, share::Kept { file: "20270103-141000.nmtbackup".into(), anew: true });
    let backup = share.copy(&kept.file);
    assert_eq!((backup.manifest.decks, backup.get("ai/decks/a.md")), (1, Some(&b"a note"[..])));
    assert_eq!(share.here.files("settling").expect("listed"), Vec::<String>::new(), "no half of it is left");
    // It lies on this computer, and not in the folder.
    assert!(share.dir.path().join("NeueKept").is_dir());
}

/// The same once more is not made once more: every picture would come over the line at each start. Anything else is.
#[test]
fn a_backup_is_made_anew_only_where_something_changed_or_the_old_one_is_not_whole() {
    let share = Share::new();
    let first = share.keep(AT).expect("kept").expect("one").file;
    let mut at = AT;
    let mut again = |anew: bool, why: &str| {
        at += MINUTE;
        let kept = share.keep(at).expect("kept").expect("one");
        assert_eq!(kept.anew, anew, "{why}");
        kept.file
    };
    assert_eq!(again(false, "nothing changed"), first);
    saves(&share.root, 41);
    let second = again(true, "the library changed");
    share.root.write("ai/decks/a.md", b"a word").expect("written");
    again(true, "a file changed, and is as long as it was");
    share.root.create_dir("operator").expect("made");
    share.root.write("operator/x.json", b"not in a backup").expect("written");
    let last = again(false, "what no backup carries");
    // Cut short, it is as none at all, though its name is there.
    let bytes = share.here.read(&format!("copies/{last}")).expect("there");
    share.here.write(&format!("copies/{last}"), &bytes[..bytes.len() / 2]).expect("spoilt");
    let mended = again(true, "the one that was there is not whole");
    // Another whole one under its name is not it.
    let other = share.here.read(&format!("copies/{first}")).expect("there");
    share.here.write(&format!("copies/{mended}"), &other).expect("put in its place");
    let own = again(true, "another lies under its name");
    share.here.remove_file(&format!("copies/{own}")).expect("gone");
    again(true, "the one that was there is gone");
    assert_eq!(share.copy(&second).manifest.decks, 1);
}

/// A computer that died in the middle of a write left a journal. The backup is of what stood before that write, and the journal stays where it
/// is, for whoever opens the folder.
#[test]
fn a_write_that_was_cut_off_is_settled_on_the_copy_alone() {
    let share = Share::new();
    let (db, journal) = (share.data().join(DATABASE), share.data().join(format!("{DATABASE}-journal")));
    {
        let library = neue_store::open(&share.root).expect("a library");
        library.pragma_update(None, "cache_spill", 1).expect("set");
        library.pragma_update(None, "cache_size", 2).expect("set");
        library.execute_batch("BEGIN IMMEDIATE; DELETE FROM deckEntity;").expect("begun");
        for n in 0..50 {
            let put = "INSERT INTO preferenceEntity (prefKey, prefValue) VALUES (?1, ?2)";
            library.execute(put, (format!("made-up.{n}"), "x".repeat(10_000))).expect("written");
        }
        // As the disk stands while the write goes on: what a computer that loses its power leaves.
        let (half, beside) = (fs::read(&db).expect("read"), fs::read(&journal).expect("a journal"));
        drop(library);
        fs::write(&db, half).expect("left");
        fs::write(&journal, beside).expect("left");
    }
    let before = all(&share.data());
    let kept = share.keep(AT).expect("kept").expect("one");
    assert_eq!(all(&share.data()), before);
    assert_eq!(share.copy(&kept.file).manifest.decks, 1, "the deck that the write was taking away");
}

#[test]
fn a_backup_that_cannot_be_made_is_said_and_one_that_is_stopped_leaves_nothing() {
    let share = Share::new();
    fs::write(share.data().join(DATABASE), "no library at all, and as long as one may be").expect("spoilt");
    // One that does not read is no reason to keep nothing: it is kept as it is, once, and the rest as ever.
    let spoilt = fs::read(share.data().join(DATABASE)).expect("there");
    for _ in 0..2 {
        let kept = share.keep(AT).expect("kept").expect("something to keep");
        assert!(share.copy(&kept.file).get("ai/decks/a.md").is_some());
    }
    let as_it_is = share.here.files(share::DAMAGED).expect("listed");
    assert_eq!(as_it_is.len(), 1, "{as_it_is:?}");
    assert_eq!(share.here.read(&as_it_is[0]).expect("there"), spoilt);
    let share = Share::new();
    let watch = Watch::default();
    watch.stop();
    let made = Made { version: "2.0.0", reason: "Before opening", device: "Here", at: AT };
    let went = share::keep(&share.root, &share.here, &made, &stamp(AT, 0), &watch);
    assert!(matches!(went, Err(Stops::Asked)));
    assert!(share::copies(&share.here).expect("listed").is_empty());
    // Somebody new has nothing to keep.
    assert_eq!(Share::empty().keep(AT).expect("nothing wrong"), None);
}

/// An open Neue with nobody at it only renews its file: it moves, and that is said at once. One that stands still is waited for, three renewals long.
#[test]
fn a_file_that_moves_is_told_from_one_that_stands_still() {
    assert_eq!(share::every(), Duration::from_secs(20), "as an open Neue renews it");
    let share = Share::new();
    puts(&share, &desk());
    let began = Instant::now();
    assert_eq!(share::stands_still(&share.root, &desk(), SOON, &Watch::default()), Ok(Watched::Still));
    assert!(began.elapsed() >= SOON * 3, "not before the third");
    for beat in 1..=3 {
        puts(&share, &desk());
        std::thread::scope(|both| {
            both.spawn(|| {
                std::thread::sleep(SOON * (beat * 2 - 1) / 2);
                puts(&share, &OpenThere { renewed: desk().renewed + 20_000, ..desk() });
            });
            let did = share::stands_still(&share.root, &desk(), SOON, &Watch::default());
            assert_eq!(did, Ok(Watched::Moves), "moved in the {beat}th");
        });
    }
    // Closed while we looked on it is closed, and so is one that is gone.
    for gone in [false, true] {
        puts(&share, &desk());
        std::thread::scope(|both| {
            both.spawn(|| {
                std::thread::sleep(SOON);
                if gone {
                    fs::remove_file(share.data().join("open/desk1234.json")).expect("cleared");
                } else {
                    puts(&share, &OpenThere { closed: true, ..desk() });
                }
            });
            let did = share::stands_still(&share.root, &desk(), SOON * 2, &Watch::default());
            assert_eq!(did, Ok(Watched::Closed), "gone: {gone}");
        });
    }
    let watch = Watch::default();
    watch.stop();
    assert!(matches!(share::stands_still(&share.root, &desk(), SOON, &watch), Err(Stops::Asked)));
}

#[test]
fn the_folder_says_who_has_it_and_forgets_who_closed_long_ago() {
    let share = Share::new();
    let gone = OpenThere { id: "old12345".into(), closed: true, renewed: AT - 40 * 24 * 60 * MINUTE, ..desk() };
    for one in [&gone, &desk()] {
        puts(&share, one);
    }
    fs::write(share.data().join("open/half.json"), "{\"id\":").expect("written");
    share.hold.as_ref().expect("held");
    let ids = |share: &Share| share::who(&share.root).into_iter().map(|one| (one.id, one.closed)).collect::<Vec<_>>();
    assert_eq!(ids(&share), [("desk1234".into(), false), ("old12345".to_string(), true)]);
    share::opens(&share.root, &mine(), &[desk()]).expect("opened");
    // Closed by the person's own word, it is not asked about again.
    let mut now = ids(&share);
    now.sort();
    assert_eq!(now, [("desk1234".to_string(), true), ("here1234".into(), false)]);
    // None of that is another computer's coming.
    share.root.share_waits(Duration::from_secs(11));
    share::renews(&share.root, &OpenThere { renewed: AT + 60 * MINUTE, ..mine() }).expect("it stands");
    share.root.share_waits(Duration::from_secs(11));
    share.root.write("a.json", b"a").expect("its own renewals are no others'");
    puts(&share, &desk());
    share.root.share_waits(Duration::from_secs(11));
    assert!(share.root.write("a.json", b"b").is_err(), "and the other's are");
}

/// Nothing is written before the folder is opened, whatever comes before.
#[test]
fn all_that_comes_before_the_opening_changes_nothing_there() {
    let share = Share::new();
    puts(&share, &desk());
    let before = all(&share.data());
    let _ = share::who(&share.root);
    let _ = share::stands_still(&share.root, &desk(), SOON, &Watch::default());
    share.keep(AT).expect("kept");
    let now = Here { now: AT, ahead: 0 };
    let _ = share::were_both_open(&share.here, &mine(), &[desk()], now);
    share::computer(&share.here, || Ok("here1234".into())).expect("a word");
    assert_eq!(all(&share.data()), before);
}

/// A clock that was set back gives the newest the oldest name, and it stays.
#[test]
fn the_backup_just_made_is_never_let_go_of() {
    let share = Share::new();
    for day in 1..=14 {
        saves(&share.root, 40 + day);
        share.keep(AT + i64::try_from(day).expect("few") * 24 * 60 * MINUTE).expect("kept");
    }
    saves(&share.root, 60);
    let kept = share.keep(AT - 300 * 24 * 60 * MINUTE).expect("kept").expect("something to keep");
    assert!(share::copies(&share.here).expect("listed").contains(&kept.file));
    share.copy(&kept.file);
}

#[test]
fn a_computer_has_one_made_up_word_and_keeps_it() {
    let share = Share::new();
    assert_eq!(share::computer(&share.here, || Ok("first123".into())), Ok("first123".into()));
    assert_eq!(share::computer(&share.here, || Ok("other123".into())), Ok("first123".into()));
    share.here.write("computer.txt", b"../no").expect("spoilt");
    assert_eq!(share::computer(&share.here, || Ok("other123".into())), Ok("other123".into()));
}

#[test]
fn two_that_were_open_at_once_are_said_and_the_backup_from_before_never_goes() {
    let share = Share::new();
    let early = share.keep(AT - 60 * MINUTE).expect("kept").expect("one").file;
    let now = Here { now: AT + 100 * MINUTE, ahead: 0 };
    assert_eq!(share::were_both_open(&share.here, &mine(), &[mine()], now), None, "not with itself");
    let said = share::were_both_open(&share.here, &mine(), &[mine(), desk()], now).expect("said");
    assert!(said.contains("\u{201c}Desk\u{201d} at the same time, from 3 Jan, 14:10 to 3 Jan, 15:02"), "{said}");
    // Of a day on which many more are made, and of more days than are kept.
    for n in 0..40 {
        saves(&share.root, 41 + usize::try_from(n).expect("few"));
        share.keep(AT + n * 12 * 60 * MINUTE).expect("kept");
    }
    let stays = share::copies(&share.here).expect("listed");
    assert!(stays.contains(&early), "{stays:?}");
    assert_eq!(stays.len(), 13, "the newest five, seven days and that one: {stays:?}");
}
