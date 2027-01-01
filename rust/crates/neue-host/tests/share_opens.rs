//! B1601: the app started on a data folder on a share: what it does in which order, what the person is asked and told, and that nothing of the
//! folder moves where it is not opened. The share is a made-up one, and so are the other computers.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use neue_core::files::open_there::{Here, OpenThere};
use neue_core::model::card::CardId;
use neue_core::model::deck::Deck;
use neue_host::share_opens::{self, Desk, No, Opener};
use neue_profile::{DataRoot, lock::Hold};
use neue_store::adopt::Stops;
use neue_store::watch::Watch;
use neue_store::{check::DATABASE, share};

const AT: i64 = 1_798_985_400_000;
const MINUTE: i64 = 60_000;
const BY: Opener<'static> =
    Opener { version: "2.0.0", device: "Here", by_itself: false, every: Duration::from_millis(30) };

/// The person, and what they saw.
struct Person {
    at: i64,
    /// What they answer.
    opens: bool,
    /// The window with these words closed by them.
    closes: Option<&'static str>,
    saw: Vec<String>,
    words: u32,
}

impl Person {
    fn new(opens: bool) -> Self {
        Person { at: AT + 600 * MINUTE, opens, closes: None, saw: Vec::new(), words: 0 }
    }
}

impl Desk for Person {
    fn waits<T: Send + 'static>(
        &mut self,
        says: [String; 3],
        does: impl FnOnce(&Watch) -> Result<T, Stops> + Clone + Send + 'static,
    ) -> Result<T, Stops> {
        let watch = Watch::default();
        if self.closes.is_some_and(|closes| says[0].contains(closes)) {
            watch.stop();
        }
        self.saw.push(format!("waits: {}", says[0]));
        does(&watch)
    }

    fn asks(&mut self, title: &str, words: &str) -> bool {
        self.saw.push(format!("asked: {title} {words}"));
        self.opens
    }

    fn word(&mut self) -> Result<String, String> {
        self.words += 1;
        Ok(format!("madeup{:04}", self.words))
    }

    fn here(&self) -> Here {
        Here { now: self.at, ahead: 0 }
    }
}

struct Share {
    dir: tempfile::TempDir,
    root: DataRoot,
    _hold: Option<Hold>,
}

impl Share {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("a scratch folder");
        fs::create_dir(dir.path().join("data")).expect("made");
        let root = DataRoot::open_shared_at(&dir.path().join("data")).expect("a share");
        let hold = root.hold(Duration::ZERO).expect("it can be locked");
        let library = neue_store::open(&root).expect("a library");
        let deck = Deck { main: vec![CardId(900_000_001); 40], ..Deck::default() };
        neue_store::decks::save(&library, "made-up", "Made up", &deck, None, "", 1).expect("saved");
        Share { dir, root, _hold: hold }
    }

    fn data(&self) -> PathBuf {
        self.dir.path().join("data")
    }

    fn says(&self, one: &OpenThere) {
        let open = self.data().join("open");
        fs::create_dir_all(&open).expect("made");
        fs::write(open.join(".new"), one.text()).expect("written");
        fs::rename(open.join(".new"), open.join(one.file())).expect("in its place");
    }

    /// The folder opened by `person`, and whether anything of it moved.
    fn opens(&self, by: Opener<'_>, person: &mut Person) -> (Result<OpenThere, No>, bool) {
        let before = all(&self.data());
        let opened = share_opens::opens(&self.root, by, person);
        (opened, all(&self.data()) != before)
    }

    fn copies(&self) -> usize {
        share::copies(&self.root.on_this_computer().expect("here")).expect("listed").len()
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

fn said(no: &No) -> &str {
    if let No::Said(words) = no { words } else { panic!("{no:?}") }
}

/// A folder nobody has: a copy here, this computer's word there, and no question. And again after a crash, which closed nothing: its own
/// word is no question either.
#[test]
fn it_opens_with_a_copy_first_and_its_own_word_last() {
    let (share, mut person) = (Share::new(), Person::new(false));
    let (opened, _) = share.opens(BY, &mut person);
    let mine = opened.expect("it opens");
    assert_eq!((mine.name.as_str(), mine.closed, mine.opened), ("Here", false, person.at));
    assert_eq!(share::who(&share.root), std::slice::from_ref(&mine));
    assert_eq!((person.saw.len(), share.copies()), (1, 1), "{:?}", person.saw);
    assert!(person.saw[0].contains("Making a copy"), "{:?}", person.saw);
    person.at += MINUTE;
    let (again, _) = share.opens(BY, &mut person);
    let again = again.expect("it opens");
    assert!(again.id == mine.id && again.run != mine.run && again.opened == person.at, "{again:?}");
    assert!(!person.saw.iter().any(|saw| saw.contains("asked") || saw.contains("still open")), "{:?}", person.saw);
}

/// Another computer's file that moves is refused and nobody asked.
#[test]
fn one_that_moves_is_refused_without_a_question() {
    let (share, mut person) = (Share::new(), Person::new(true));
    share.says(&desk());
    let (data, until) = (share.data(), Instant::now() + Duration::from_secs(5));
    let (stop, stopped) = std::sync::mpsc::channel::<()>();
    let other = std::thread::spawn(move || {
        let mut one = desk();
        while stopped.try_recv().is_err() && Instant::now() < until {
            one.renewed += 1;
            fs::write(data.join("open/.new"), one.text()).expect("written");
            fs::rename(data.join("open/.new"), data.join("open/desk1234.json")).expect("renewed");
            std::thread::sleep(Duration::from_millis(10));
        }
    });
    let opened = share_opens::opens(&share.root, BY, &mut person);
    let _ = stop.send(());
    other.join().expect("it ended");
    let no = opened.expect_err("it does not open");
    assert!(said(&no).contains("Neue is open on \u{201c}Desk\u{201d} now"), "{no:?}");
    assert!(!person.saw.iter().any(|saw| saw.contains("asked")), "{:?}", person.saw);
    assert_eq!((share::who(&share.root).len(), share.copies()), (1, 1), "its copy was made, and nothing said there");
}

/// One that stands still is asked about: a no leaves all as it was, a yes opens and closes that one's, so that it is asked once.
#[test]
fn one_that_stands_still_is_asked_about() {
    let share = Share::new();
    share.says(&desk());
    let mut stays = Person::new(false);
    let (opened, moved) = share.opens(BY, &mut stays);
    assert_eq!((opened, moved), (Err(No::Known), false));
    let asked = stays.saw.last().expect("asked");
    for words in [
        "asked: Is Neue still open on \u{201c}Desk\u{201d}?",
        "close it first",
        "A copy of your data was just made on this computer",
    ] {
        assert!(asked.contains(words), "{asked}");
    }
    assert!(stays.saw[1].contains("Seeing whether Neue is still open"), "{:?}", stays.saw);
    let mut opens = Person::new(true);
    share.opens(BY, &mut opens).0.expect("it opens");
    let all = share::who(&share.root);
    assert!(all.iter().any(|one| one.id == "desk1234" && one.closed), "{all:?}");
    let mut again = Person::new(false);
    share.opens(BY, &mut again).0.expect("asked no more");
    assert_eq!(again.saw.len(), 1, "{:?}", again.saw);
}

/// Where nobody began the start, nobody is asked and no window waits.
#[test]
fn a_start_that_nobody_began_asks_nothing() {
    let (share, mut person) = (Share::new(), Person::new(true));
    share.says(&desk());
    let by = Opener { by_itself: true, ..BY };
    assert_eq!(share.opens(by, &mut person), (Err(No::Known), false));
    assert_eq!(person.saw.len(), 1, "{:?}", person.saw);
    share.says(&OpenThere { closed: true, ..desk() });
    share.opens(by, &mut person).0.expect("with nobody to ask about it opens");
}

/// A window the person closes opens nothing, either of them.
#[test]
fn a_window_that_is_closed_opens_nothing() {
    for window in ["Making a copy", "Seeing whether"] {
        let (share, mut person) = (Share::new(), Person::new(true));
        share.says(&desk());
        person.closes = Some(window);
        assert_eq!(share.opens(BY, &mut person), (Err(No::Known), false), "{window}");
        assert!(!person.saw.iter().any(|saw| saw.contains("asked")), "{:?}", person.saw);
    }
}

/// No copy, no opening; but a library that does not read is kept as it is, and the app goes on to set it aside as it does anywhere.
#[test]
fn without_a_copy_here_it_does_not_open() {
    let (share, mut person) = (Share::new(), Person::new(true));
    fs::write(share.data().join(DATABASE), b"no library at all, and long enough to be looked at").expect("spoilt");
    let (opened, moved) = share.opens(BY, &mut person);
    opened.expect("it opens");
    assert!(moved);
    let here = share.root.on_this_computer().expect("here");
    assert_eq!(here.files(share::DAMAGED).expect("listed").len(), 1);
    let share = Share::new();
    let here = share.root.on_this_computer().expect("here");
    here.write("copies", b"a file in the way").expect("written");
    let (opened, moved) = share.opens(BY, &mut person);
    let no = opened.expect_err("it does not open");
    assert!(said(&no).contains("so Neue did not open") && !moved, "{no:?}");
}

/// A line that is cut before the last step: nothing is said there, and the person is told that it did not open.
#[test]
fn a_line_cut_meanwhile_opens_nothing() {
    let (share, mut person) = (Share::new(), Person::new(true));
    share.root.share_goes(true);
    let (opened, moved) = share.opens(BY, &mut person);
    let no = opened.expect_err("it does not open");
    assert!(said(&no).contains("could not write in its folder") && !moved, "{no:?}");
}

/// Two that were open at once: it opens, and the words are left for the window, once.
#[test]
fn two_that_were_open_at_once_are_told_of_it() {
    let (share, mut person) = (Share::new(), Person::new(true));
    let mine = share.opens(BY, &mut person).0.expect("it opens");
    share.says(&OpenThere { renewed: mine.opened + 60 * MINUTE, closed: true, ..mine });
    share.says(&OpenThere { opened: person.at, renewed: person.at + 30 * MINUTE, closed: true, ..desk() });
    person.at += 90 * MINUTE;
    share.opens(BY, &mut person).0.expect("it opens");
    let word = || fs::read_to_string(share.data().join("operator/guard-restart.txt")).expect("left for the window");
    assert!(word().contains("and on \u{201c}Desk\u{201d} at the same time"), "{}", word());
    let before = word();
    person.at += MINUTE;
    share.opens(BY, &mut person).0.expect("it opens");
    assert_eq!(word(), before, "said once");
}

/// A start that finds the lock another's names who has it, and never this computer itself.
#[test]
fn who_has_it_is_named() {
    let (share, mut person) = (Share::new(), Person::new(true));
    let mine = share.opens(BY, &mut person).0.expect("it opens");
    assert!(share_opens::taken(&share.root, person.here()).contains("open on another computer,"));
    share.says(&OpenThere { renewed: mine.renewed - MINUTE, ..desk() });
    let told = share_opens::taken(&share.root, person.here());
    assert!(told.contains("open on \u{201c}Desk\u{201d} since"), "{told}");
}
