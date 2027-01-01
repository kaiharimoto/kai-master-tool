//! B1601: a folder on a share is written to only while the line to it stands, and after another computer was there by nobody who began
//! before. The share is a made-up one in a plain folder, whose server a test sends away.

use std::fs;
use std::path::Path;
use std::time::Duration;

use neue_profile::lock::Hold;
use neue_profile::together::Together;
use neue_profile::{DataRoot, Refusal, line};

const PAUSE: Duration = Duration::from_secs(11);

struct Share {
    dir: tempfile::TempDir,
    root: DataRoot,
    hold: Option<Hold>,
}

impl Share {
    fn new() -> Self {
        let dir = tempfile::tempdir().expect("a scratch folder");
        let root = DataRoot::open_shared_at(&dir.path().join("data")).expect("a share");
        fs::create_dir_all(dir.path().join("data")).expect("made");
        let mut share = Share { dir, root, hold: None };
        share.holds();
        share.root.is_own_there("mine.json");
        share.root.create_dir(line::OPEN).expect("made");
        share
    }

    fn holds(&mut self) {
        self.hold = None;
        self.hold = self.root.hold(Duration::ZERO).expect("it can be locked");
        assert!(self.hold.is_some());
    }

    /// The server gone as the app asks it, and back.
    fn cut(&self) {
        self.root.share_goes(true);
        assert!(matches!(self.root.line_stands(), Err(Refusal::Cut)));
        self.root.share_goes(false);
    }

    /// Another computer, which the wall here knows nothing of.
    fn another_writes(&self, name: &str, text: &str) {
        fs::write(self.at().join(line::OPEN).join(name), text).expect("written");
    }

    fn at(&self) -> std::path::PathBuf {
        self.dir.path().join("data")
    }
}

/// Every file below `at`, and what is in it, but the lock's own.
fn all(at: &Path) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    for one in fs::read_dir(at).expect("listed").map(|one| one.expect("one").path()) {
        if one.is_dir() {
            out.push((format!("{}/", one.display()), Vec::new()));
            out.extend(all(&one));
        } else if !one.ends_with("neue.lock") {
            out.push((one.display().to_string(), fs::read(&one).expect("read")));
        }
    }
    out.sort();
    out
}

type Door = (&'static str, fn(&DataRoot) -> bool);

/// Every door that writes, by its name in the source, and whether it refuses.
const DOORS: &[Door] = &[
    ("write", |r| cut(&r.write("a.json", b"new"))),
    ("write_again", |r| cut(&r.write_again("new/b.json", b"new"))),
    ("write_if", |r| cut(&r.write_if("a.json", b"new", || true))),
    ("write_private", |r| cut(&r.write_private("a.json", b"new"))),
    ("append", |r| cut(&r.append("a.json", b"new"))),
    ("put_in_place", |r| cut(&r.put_in_place("b.json", "a.json"))),
    ("append_line", |r| cut(&r.append_line("a.json", b"new\n"))),
    ("append_entry", |r| cut(&r.append_entry("a.json", b"new\n"))),
    ("cut", |r| cut(&r.cut("a.json", 1))),
    ("file_to_write", |r| cut(&r.file_to_write("a.json"))),
    ("create_dir", |r| cut(&r.create_dir("made"))),
    ("rename", |r| cut(&r.rename("a.json", "c.json"))),
    ("no_place", |r| cut(&r.no_place("empty", true))),
    ("remove_file", |r| cut(&r.remove_file("a.json"))),
    ("clear_halves", |r| r.clear_halves("halves", true, Duration::ZERO) == 0),
    ("together", |r| {
        let mut all = Together::new(r);
        all.ahead([("a.json", b"new".to_vec()), ("d.json", b"new".to_vec())]);
        cut(&all.write("a.json", b"new")) && cut(&all.write("d.json", b"new"))
    }),
    ("others_stand_so", |r| cut(&r.others_stand_so())),
    ("files_seen", |r| r.files_seen("halves").is_ok()),
];

fn cut<T>(went: &Result<T, Refusal>) -> bool {
    matches!(went, Err(Refusal::Cut))
}

/// Cut, every door is shut and nothing in the folder moves; held anew, the same doors are open.
#[test]
fn a_line_that_was_cut_shuts_every_door_until_the_folder_is_held_anew() {
    let mut share = Share::new();
    for (file, text) in [("a.json", "a"), ("b.json", "b")] {
        share.root.write(file, text.as_bytes()).expect("written");
    }
    share.root.create_dir("empty/in it").expect("made");
    share.root.create_dir("halves").expect("made");
    fs::write(share.at().join("halves/x.writing-1-1.tmp"), "half").expect("left");
    let before = all(&share.at());
    share.cut();
    for (name, refuses) in DOORS {
        assert!(refuses(&share.root), "{name}");
        assert!(refuses(&share.root.clone()), "{name}, by another that began before");
        assert_eq!(all(&share.at()), before, "{name}");
    }
    assert_eq!(share.root.read("a.json").expect("what is there is read"), b"a");
    share.holds();
    // Held, and nobody has looked yet.
    for (name, refuses) in DOORS {
        assert!(refuses(&share.root), "{name}, before anybody looked");
        assert_eq!(all(&share.at()), before, "{name}");
    }
    share.root.nobody_was_here();
    assert!(!share.root.another_was_here());
    share.root.write("a.json", b"new").expect("the one way back");
}

/// A way back that comes to nothing, as where the share goes again: who waited waits, and goes on once one succeeds.
#[test]
fn who_waits_goes_on_after_a_way_back_that_failed_halfway() {
    let mut share = Share::new();
    let before = share.root.clone();
    for _ in 0..3 {
        share.cut();
        share.holds();
        let looks = share.root.renewed();
        looks.write("a.json", b"looked").expect("who looks may write");
        assert!(cut(&before.write("a.json", b"old")));
    }
    let looked = share.root.renewed();
    share.root.nobody_was_here();
    for one in [&before, &looked] {
        one.write("a.json", b"on").expect("both go on");
    }
}

/// Another was here by a sign that only the looking found. The line is cut once more: whoever looks then finds nobody, and that is no word of
/// the time before.
#[test]
fn who_was_shut_out_is_not_let_in_by_the_next_way_back() {
    let mut share = Share::new();
    let old = share.root.clone();
    share.cut();
    share.holds();
    share.root.somebody_was_here();
    let now = share.root.renewed();
    share.cut();
    share.holds();
    now.nobody_was_here();
    now.write("a.json", b"new").expect("it goes on");
    assert!(cut(&old.write("a.json", b"old")) && old.another_was_here());
}

/// What only adds goes on whoever was here, as long as the line stands.
#[test]
fn the_log_goes_on_in_any_turn() {
    let mut share = Share::new();
    let log = share.root.for_what_only_adds();
    share.cut();
    assert!(cut(&log.append("log", b"lost\n")));
    share.another_writes("desk.json", "closed");
    share.holds();
    log.append("log", b"closed\n").expect("its last line");
    assert!(cut(&share.root.append("log", b"old\n")));
}

/// The list above has every door there is: whatever in the source makes, moves, changes or removes a file.
#[test]
fn every_door_that_writes_is_on_the_list() {
    // Folders made in the temporary one, before there is a root to ask.
    let made_first = |name: &str| ["scratch", "open_taken_apk_at", "on_this_computer"].contains(&name);
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = Vec::new();
    for file in ["lib.rs", "halves.rs"] {
        let text = fs::read_to_string(source.join(file)).expect("the source");
        for block in text.split("\nimpl DataRoot {\n").skip(1) {
            let block = block.split("\n}\n").next().expect("its end");
            for one in block.split("\n    pub fn ").skip(1) {
                let name = one.split(['(', '<']).next().expect("a name").to_string();
                let body = one.split("\n    }\n").next().expect("its end");
                let asks = ["may_write(", "line_stands()", "self.write_as(", "self.make_dir(", "self.adds_line("];
                let writes = [
                    "OpenOptions",
                    "fs::write",
                    "fs::rename",
                    "fs::remove",
                    "in_its_place",
                    "set_len",
                    "make_private(",
                ];
                if writes.iter().any(|word| body.contains(word)) {
                    assert!(
                        asks.iter().any(|word| body.contains(word)) || made_first(&name),
                        "{name} never asks the line"
                    );
                }
                if asks.iter().any(|word| body.contains(word)) {
                    found.push(name);
                }
            }
        }
    }
    found.retain(|name| name != "line_stands");
    assert!(found.len() >= 13, "{found:?}");
    for name in found {
        assert!(DOORS.iter().any(|(door, _)| *door == name), "{name} is not tried on a line that was cut");
    }
}

/// An app that holds no folder writes nothing on a share, and one whose hold was let go no more.
#[test]
fn nothing_is_written_before_the_folder_is_held_or_after_it_is_let_go() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    fs::create_dir(dir.path().join("data")).expect("made");
    let root = DataRoot::open_shared_at(&dir.path().join("data")).expect("a share");
    assert!(cut(&root.write("a.json", b"a")));
    let hold = root.hold(Duration::ZERO).expect("locked").expect("free");
    root.write("a.json", b"a").expect("held");
    drop(hold);
    assert!(cut(&root.write("a.json", b"b")));
    assert_eq!(root.read("a.json").expect("read"), b"a");
}

/// The server goes while a file is being written: it is written beside, and never takes the other's place.
#[test]
fn a_file_that_was_held_up_by_a_cut_never_takes_anothers_place() {
    let share = Share::new();
    share.root.write("a.json", b"a").expect("written");
    let root = &share.root;
    let went = root.write_if("a.json", b"new", || {
        root.share_goes(true);
        true
    });
    assert!(cut(&went));
    root.share_goes(false);
    assert_eq!(root.read("a.json").expect("read"), b"a");
    assert!(!all(&share.at()).iter().any(|(name, _)| name.contains(".writing-")), "nothing is left beside it");
}

/// An answer stands for a second of a row of writes, and never for a file about to take another's place.
#[test]
fn the_server_is_asked_before_each_file_has_its_place_and_else_once_a_second() {
    let share = Share::new();
    share.root.share_was_asked();
    for _ in 0..5 {
        share.root.append("log", b"a line\n").expect("added");
    }
    assert_eq!(share.root.share_was_asked(), 0);
    share.root.write("a.json", b"a").expect("written");
    assert_eq!(share.root.share_was_asked(), 1);
    share.root.share_waits(Duration::from_secs(2));
    share.root.append("log", b"a line\n").expect("added");
    assert_eq!(share.root.share_was_asked(), 1);
}

/// Another computer was here between: what began before writes no more, though the line stands again, and what begins now does.
#[test]
fn whoever_began_before_another_was_here_is_shut_out_for_good() {
    let mut share = Share::new();
    let at_first = share.root.clone();
    share.another_writes("desk.json", "closed");
    share.holds();
    let (at_work, before) = (share.root.renewed(), at_first);
    at_work.write("a.json", b"a").expect("it stands");
    share.cut();
    share.another_writes("desk.json", "opened, and closed again");
    share.holds();
    // Whatever whoever looked may say: the folder itself has it.
    share.root.nobody_was_here();
    for old in [&at_work, &before, &share.root, &at_work.clone()] {
        assert!(old.another_was_here() && cut(&old.write("a.json", b"old")));
    }
    let now = share.root.renewed();
    assert!(!now.another_was_here());
    now.write("a.json", b"new").expect("it stands");
    assert_eq!(now.read("a.json").expect("read"), b"new");
}

/// Windows may make the line anew by itself, lock and all, and then nothing says that it was cut: after a pause the others' files do.
#[test]
fn after_a_pause_the_others_are_looked_for_though_the_line_seems_to_stand() {
    let share = Share::new();
    share.another_writes("desk.json", "opened");
    // Within a pause as short as this nobody else can have been here.
    share.root.line_stands().expect("it stands");
    share.root.share_waits(PAUSE);
    assert!(cut(&share.root.write("a.json", b"a")));
    assert!(cut(&share.root.write("a.json", b"a")), "and it does not mend by itself");
}

/// This computer's own file moves with each beat, and a half one is its writer's yet.
#[test]
fn its_own_file_is_no_others() {
    let share = Share::new();
    share.root.write("open/mine.json", b"renewed").expect("written");
    share.another_writes("desk.json.writing-7-1.tmp", "half");
    share.root.share_waits(PAUSE);
    share.root.write("a.json", b"a").expect("nobody came");
}

/// A folder on this computer's own disk has no line, and is written to without being held, as ever.
#[test]
fn a_folder_of_ones_own_is_asked_nothing() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let root = DataRoot::open_at(&dir.path().join("preview")).expect("a folder of the preview's own");
    assert!(!root.on_a_share() && !root.another_was_here() && !root.renewed().on_a_share());
    root.line_stands().expect("always");
    root.write("a.json", b"a").expect("written");
    assert!(!dir.path().join("preview").join(line::OPEN).exists());
}
