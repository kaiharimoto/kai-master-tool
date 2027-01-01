//! Backups and the newer version: one made by itself and by hand, the list of them restored from, and what GitHub's answer
//! opens, pressed as a window presses them.

use neue_pages_common as common;

use common::window::Window;
use neue_core::ai::better::skill_versions;
use neue_core::duel::log::DuelHeader;
use neue_core::model::card::Format;
use neue_core::model::deck::Deck;
use neue_core::update::release_track::{Release, ReleaseAsset, Update};
use neue_pages::backups::{self, Backups, Entry};
use neue_pages::builder::Form;
use neue_pages::desk::{Input, Wheel, WheelSystem};
use neue_pages::menus::Ask;
use neue_pages::pages::duel::duels::Duels;
use neue_pages::saved_keys;
use neue_pages::shell::{Held, Note, Notes, PageId};
use neue_pages::updates;
use neue_pages::webs::Webs;
use neue_profile::DataRoot;
use neue_store::secrets::{Seal, Secrets};
use neue_store::start;
use std::cell::Cell;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

const PHONE: Form = Form::Phone { tall: true };
const DAY: i64 = 24 * 60 * 60 * 1000;
/// 2026-12-21 22:55:59 UTC, a Monday.
const FIRST: i64 = 1_797_893_759_000;

thread_local! {
    static NOW: Cell<i64> = const { Cell::new(FIRST) };
}

fn now() -> i64 {
    NOW.get()
}

fn later(by: i64) {
    NOW.set(NOW.get() + by);
}

/// A window of version 0.4.0 over a library of one deck, whose backups are made as they are asked for.
fn sized(form: Form, size: (i32, i32), density: f32) -> Window {
    let mut window = Window::bare(form, size, density);
    window.hands.app.version = "0.4.0".into();
    window.hands.app.device = "A desk".into();
    window.hands.app.zone = |_| 0;
    backups::at_once(&mut window.hands.app, now);
    window.keep("d1", "Lantern Parade", &[0, 0, 1], None);
    window
}

fn desk() -> Window {
    sized(Form::Desk, (1920, 1080), 1.0)
}

fn kept(window: &Window) -> Vec<Entry> {
    window.hands.app.held::<Backups>().map(|backups| backups.kept().to_vec()).unwrap_or_default()
}

fn reasons(window: &Window) -> Vec<String> {
    kept(window).into_iter().map(|entry| entry.manifest.reason).collect()
}

/// The app opened again at `version`.
fn opened(window: &mut Window, version: &str) {
    window.hands.app.version = version.into();
    backups::opened(&mut window.hands.app);
    window.settled();
}

fn note(window: &Window) -> String {
    window.hands.app.notes.said().map(|note| note.words().to_string()).unwrap_or_default()
}

/// `path` in the window's folder, written `days` ago.
fn left(window: &Window, path: &str, days: u32) -> std::path::PathBuf {
    let root = window.hands.app.folder.as_ref().expect("a folder");
    root.create_dir(path.rsplit_once('/').expect("a folder").0).expect("made");
    let place = root.file_path(path).expect("inside");
    std::fs::write(&place, "words").expect("left");
    let ago = std::time::Duration::from_hours(24) * days;
    let file = std::fs::File::options().write(true).open(&place).expect("open");
    file.set_modified(std::time::SystemTime::now() - ago).expect("its time");
    place
}

/// B1375: neither app read what it left half written, nor took the other's away, and a person's words can be in it.
#[test]
fn what_either_app_left_half_written_long_ago_goes_as_the_app_opens() {
    let mut window = desk();
    for path in ["duel/replays/r.json", "secrets/keys.json"] {
        left(&window, path, 9);
    }
    let gone = [
        "ai/decks/.a.md.0a1b2c3d.ahead.tmp",
        "ai/guides/.guide-184467.tmp",
        "backups/.2026-12-01 Weekly.nmtbackup.tmp",
        "duel/replays/.r.json.tmp",
        "duel/replays/r.json.writing-1-2.tmp",
        "present/pending-12.tmp",
        "secrets/.keys.json.tmp",
        "world/w/files/.b.js.0a1b2c3d.ahead.tmp",
    ]
    .map(|path| left(&window, path, 2));
    let stays = [
        // Of this very day; the only words there are; a kept copy; a seminar's, which its own start reads; and a person's own.
        ("ai/decks/.b.md.0a1b2c3d.ahead.tmp", 0),
        ("ai/decks/.gone.md.tmp", 9),
        ("backups/before-1/ai/decks/.a.md.0a1b2c3d.ahead.tmp", 9),
        ("browser/.a.json.0a1b2c3d.ahead.tmp", 9),
        ("seminar-audio/d1/.s.working.json.0a1b2c3d.ahead.tmp", 9),
        ("ai/decks/my list.tmp", 9),
    ]
    .map(|(path, days)| left(&window, path, days));
    opened(&mut window, "0.4.0");
    assert_eq!(gone.iter().filter(|half| half.exists()).collect::<Vec<_>>(), Vec::<&std::path::PathBuf>::new());
    assert_eq!(stays.iter().filter(|half| !half.exists()).collect::<Vec<_>>(), Vec::<&std::path::PathBuf>::new());
}

#[test]
fn a_deck_deleted_takes_every_half_of_its_files_with_it() {
    let mut window = desk();
    let of = |deck: &str| {
        [
            format!("ai/decks/.{deck}.md.tmp"),
            format!("ai/guides/{deck}.book.json.writing-1-2.tmp"),
            format!("deckversions/{deck}/.p.json.tmp"),
            format!("shootout/{deck}/.alone.json.0a1b2c3d.ahead.tmp"),
            format!("sync/kept/ai/decks/.{deck} (from Desk) 1a2b3c4d.md.tmp"),
        ]
        .map(|path| left(&window, &path, 0))
    };
    let (gone, stays) = (of("d1"), of("d10"));
    neue_pages::library::delete(&mut window.hands.app, "d1").expect("deleted");
    let there = |halves: &[std::path::PathBuf]| halves.iter().map(|half| half.exists()).collect::<Vec<_>>();
    assert_eq!((there(&gone), there(&stays)), (vec![false; 5], vec![true; 5]));
}

#[test]
fn one_is_made_by_itself_before_a_new_version_and_once_a_week() {
    let mut window = desk();
    opened(&mut window, "0.4.0");
    assert_eq!(reasons(&window), ["Before 0.4.0"]);
    assert_eq!(kept(&window)[0].file, "2026-12-21 2255 Before 0.4.0.nmtbackup");
    assert_eq!((kept(&window)[0].manifest.decks, kept(&window)[0].manifest.device.as_str()), (1, "A desk"));
    assert_eq!(note(&window), "", "nobody asked, and nobody is told");
    // The same version again makes none, until a week has passed.
    later(7 * DAY - 1);
    opened(&mut window, "0.4.0");
    assert_eq!(reasons(&window).len(), 1);
    later(1);
    opened(&mut window, "0.4.0");
    assert_eq!(reasons(&window), ["Weekly", "Before 0.4.0"]);
    later(60_000);
    opened(&mut window, "0.5.0");
    assert_eq!(reasons(&window)[0], "Before 0.5.0 (from 0.4.0)");
    // Nothing to keep, nothing kept; and the first deck since then is.
    let mut window = Window::bare(Form::Desk, (1920, 1080), 1.0);
    backups::at_once(&mut window.hands.app, now);
    opened(&mut window, "0.4.0");
    later(8 * DAY);
    opened(&mut window, "0.4.0");
    assert_eq!(reasons(&window), Vec::<String>::new());
    window.keep("d1", "Lantern Parade", &[0], None);
    opened(&mut window, "0.4.0");
    assert_eq!(reasons(&window), ["Weekly"]);
}

/// B116: it failed without a word, and the version was marked as backed up, so it was never tried again.
#[test]
fn one_that_cannot_be_made_before_a_new_version_says_so_and_is_tried_again() {
    let mut window = desk();
    opened(&mut window, "0.4.0");
    later(60_000);
    // A folder with something in it stands where the backup goes, which no system lets a file replace.
    let root = window.hands.app.folder.clone().expect("a folder");
    let in_the_way = "backups/2026-12-21 2256 Before 0.5.0 from 0.4.0.nmtbackup";
    root.create_dir(in_the_way).expect("made");
    root.write(&format!("{in_the_way}/held"), b"x").expect("written");
    opened(&mut window, "0.5.0");
    let said = note(&window);
    assert!(said.starts_with("A backup could not be made: "), "{said}");
    assert!(said.ends_with(". Neue tries again when it next opens") && !said.contains("os error"), "{said}");
    // Who was here is written all the same, since a start goes by it; what is owed is written beside it.
    assert_eq!(root.read("backups/last-version.txt").expect("there"), b"0.5.0");
    assert_eq!(root.read("backups/owed.txt").expect("owed"), b"0.4.0");
    // The version after that owes it still, and from the version it was owed from.
    later(60_000);
    let next = "backups/2026-12-21 2257 Before 0.6.0 from 0.4.0.nmtbackup";
    root.create_dir(next).expect("made");
    root.write(&format!("{next}/held"), b"x").expect("written");
    opened(&mut window, "0.6.0");
    assert_eq!(root.read("backups/owed.txt").expect("owed"), b"0.4.0");
    root.rename(next, "backups/aside-too").expect("out of the way");
    later(-60_000);

    root.rename(in_the_way, "backups/aside").expect("out of the way");
    opened(&mut window, "0.5.0");
    assert_eq!(reasons(&window), ["Before 0.5.0 (from 0.4.0)", "Before 0.4.0"]);
    assert_eq!(root.read("backups/last-version.txt").expect("there"), b"0.5.0");
    assert!(root.read("backups/owed.txt").is_err(), "nothing is owed once it is made");
}

/// A library another program holds is no library with nothing in it: what could not be looked at could not be backed up.
#[test]
fn a_library_that_cannot_be_read_is_a_backup_that_failed() {
    let mut window = desk();
    opened(&mut window, "0.4.0");
    later(60_000);
    let root = window.hands.app.folder.clone().expect("a folder");
    let other = neue_store::open(&root).expect("another program");
    other.execute_batch("PRAGMA journal_mode=DELETE; BEGIN EXCLUSIVE").expect("held");
    opened(&mut window, "0.5.0");
    assert!(note(&window).starts_with("A backup could not be made: "), "{}", note(&window));
    assert_eq!(root.read("backups/owed.txt").expect("owed"), b"0.4.0");
    other.execute_batch("ROLLBACK").expect("let go");
    opened(&mut window, "0.5.0");
    assert_eq!(reasons(&window), ["Before 0.5.0 (from 0.4.0)", "Before 0.4.0"]);
}

/// The start tells by the version last here whose data a folder holds. A first backup that failed left the Kotlin app's there, so the
/// next start took this app's own data for that app's: copied it all again, forgot a way back that was asked for, and with no room
/// for the copy did not open (B116).
#[test]
fn a_first_backup_that_failed_leaves_a_folder_taken_over_this_apps() {
    let dir = tempfile::tempdir().expect("a folder");
    std::fs::create_dir_all(dir.path().join("backups")).expect("made");
    std::fs::write(dir.path().join("backups/last-version.txt"), b"1.3.3").expect("written");
    neue_store::decks::save(
        &neue_store::open(&DataRoot::open_taken_at(dir.path()).expect("a made-up one")).expect("a database"),
        "d1",
        "Lantern Parade",
        &Deck::default(),
        None,
        "",
        5,
    )
    .expect("a deck");
    // Whatever the hour is here, a folder with something in it stands where the backup goes.
    for hour in 0..48 {
        let (day, hour) = (21 + hour / 24, hour % 24);
        let there = format!("backups/2026-12-{day} {hour:02}55 Before 2.0.0 from 1.3.3.nmtbackup/held");
        std::fs::create_dir_all(dir.path().join(there)).expect("in the way");
    }
    let window = on_a_taken_folder(dir.path(), Form::Desk, (1920, 1080), 1.0);
    drop(window);
    let root = DataRoot::open_taken_at(dir.path()).expect("a made-up one");
    assert_eq!(root.read("backups/owed.txt").expect("it could not be made"), b"1.3.3");
    assert!(matches!(start::begin(&root, "2.0.0"), Ok(start::Began::AsEver)));
    assert_eq!(start::kept(&root).len(), 1, "nothing was copied twice");
}

#[test]
fn the_newest_ten_are_kept_and_the_setting_says_the_last() {
    let mut window = desk();
    window.go(PageId::Settings);
    window.click("settings:family:3");
    window.click("settings:topic:11");
    assert!(window.mentions("None yet. One is made by itself"));
    for n in 0..12 {
        window.click("settings:backup");
        assert_eq!(note(&window), "Backed up");
        assert!(window.mentions("Last: ") && window.mentions(" \u{b7} by hand. "), "{n}");
        later(60_000);
    }
    let files: Vec<String> = kept(&window).into_iter().map(|entry| entry.file).collect();
    let made = |minute: i32| format!("2026-12-21 23{minute:02} By hand.nmtbackup");
    assert_eq!(
        files,
        (0..=6).rev().map(made).chain([59, 58, 57].map(|m| made(m).replace("21 23", "21 22"))).collect::<Vec<_>>()
    );
    assert!(window.mentions("the last ten are kept"));
}

/// B109: the second took the first one's name and its place.
#[test]
fn two_for_one_reason_in_one_minute_are_both_kept() {
    let mut window = desk();
    window.go(PageId::Settings);
    window.click("settings:family:3");
    window.click("settings:topic:11");
    window.click("settings:backup");
    let root = window.hands.app.folder.clone().expect("a folder");
    let first = root.read("backups/2026-12-21 2255 By hand.nmtbackup").expect("made");
    window.click("settings:backup");
    let files: Vec<String> = kept(&window).into_iter().map(|entry| entry.file).collect();
    assert_eq!(files, ["2026-12-21 2255 By hand_2.nmtbackup", "2026-12-21 2255 By hand.nmtbackup"]);
    assert_eq!(reasons(&window), ["By hand", "By hand"]);
    assert_eq!(root.read("backups/2026-12-21 2255 By hand.nmtbackup").expect("there"), first);
}

#[test]
fn one_is_handed_over_to_be_kept_elsewhere() {
    let mut window = desk();
    backups::export(&mut window.hands.app);
    let asked = window.asked();
    let [Ask::KeepDocument { name, bytes, .. }] = &asked[..] else { panic!("{asked:?}") };
    assert_eq!(name, "2026-12-21 2255 Export.nmtbackup");
    let read = neue_store::backup::read(bytes).expect("a backup");
    assert_eq!((read.manifest.reason.as_str(), read.manifest.decks), ("Export", 1));
    assert_eq!(reasons(&window), ["Export"], "and one is kept here too");
}

/// How much wider the control `name` is than the words `words` in it: the room round them, and the mark of what opens or goes
/// where it has one.
fn beside(window: &Window, name: &str, words: &str) -> f32 {
    let r = window.hands.page.press_at(name).expect("the control");
    let inside = |read: &&neue_kit::layout::Reading| {
        read.value == words
            && read.exact[0] >= r[0]
            && read.exact[1] >= r[1]
            && read.exact[2] <= r[2]
            && read.exact[3] <= r[3]
    };
    let words = window.hands.page.readings().into_iter().find(|read| inside(&read)).expect("its words").exact;
    (r[2] - r[0]) - (words[2] - words[0])
}

#[test]
fn what_was_kept_before_is_there_from_the_start() {
    let mut window = Window::bare(Form::Desk, (1920, 1080), 1.0);
    window.hands.app.version = "0.4.0".into();
    window.keep("d1", "Lantern Parade", &[0], None);
    let root = window.hands.app.folder.clone().expect("a folder");
    root.create_dir("backups").expect("made");
    root.write("backups/2026-12-20 1000 By hand.nmtbackup", b"unreadable, and still one").expect("written");
    root.write("backups/last-version.txt", b" 0.4.0\n").expect("written");
    // The file says when it was written, which is within the week: nothing is due.
    backups::at_once(&mut window.hands.app, || {
        let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).expect("after 1970");
        i64::try_from(since.as_millis()).expect("in range")
    });
    backups::opened(&mut window.hands.app);
    assert_eq!(reasons(&window), ["1000 By hand"]);
}

#[test]
fn what_opens_or_goes_says_so() {
    let mut window = desk();
    backups::back_up(&mut window.hands.app);
    backups::ask(&mut window.hands.app);
    window.settled();
    let cancel = beside(&window, "restore:cancel", "Cancel");
    assert!(
        beside(&window, "restore:0", "Restore") > cancel + 4.0
            && beside(&window, "restore:file", "From a file") > cancel + 4.0
    );
    window.click("restore:cancel");
    updates::offer(&mut window.hands.app, newer("0.5.0", ""));
    window.settled();
    assert!(beside(&window, "update:page", "Release page") > beside(&window, "update:later", "Later") + 4.0);
    window.is_set(&[("tm", "Release page"), ("t", "Later")]);
}

#[test]
fn nothing_is_put_back_where_no_backup_can_be_made_first() {
    let mut window = desk();
    backups::export(&mut window.hands.app);
    let asked = window.asked();
    let [Ask::KeepDocument { bytes, .. }] = &asked[..] else { panic!("{asked:?}") };
    window.keep("d1", "Marsh Choir", &[4], None);
    // The folder of them can be neither read nor written: a file stands in its place.
    let root = window.hands.app.folder.clone().expect("a folder");
    let file = kept(&window).remove(0).file;
    root.remove_file(&format!("backups/{file}")).expect("removed");
    std::fs::remove_dir_all(root.file_path("backups/x").expect("inside").parent().expect("a folder")).expect("removed");
    root.write("backups", b"in the way").expect("written");
    backups::back_up(&mut window.hands.app);
    assert_eq!(note(&window), "The backup could not be made");
    backups::export(&mut window.hands.app);
    assert_eq!((note(&window).as_str(), window.asked().len()), ("The backup could not be made", 0));
    backups::restore(&mut window.hands.app, "one.nmtbackup".into(), bytes.clone());
    assert!(note(&window).starts_with("The backup could not be restored: "), "{}", note(&window));
    assert_eq!(window.deck("d1").entry.name, "Marsh Choir", "nothing is put over what could not be kept");
    assert_eq!(backups::working(&window.hands.app), None);
}

/// `B318`: put back in the middle of a duel, it would take the table away while the other device plays on.
#[test]
fn a_backup_is_not_put_back_while_a_duel_is_open_to_another_device() {
    use neue_pages::pages::duel::{duels::Duels, net::Role};
    let mut window = desk();
    backups::export(&mut window.hands.app);
    let asked = window.asked();
    let [Ask::KeepDocument { bytes, .. }] = &asked[..] else { panic!("{asked:?}") };
    window.keep("d1", "Marsh Choir", &[4], None);
    let was = kept(&window).len();
    let at_the_table = |window: &mut Window, role| window.hands.app.with(|duels: &mut Duels, _| duels.net.role = role);
    for role in [Role::Host, Role::Guest] {
        at_the_table(&mut window, Some(role));
        backups::restore(&mut window.hands.app, "one.nmtbackup".into(), bytes.clone());
        assert!(note(&window).starts_with("Leave the table first: "), "{}", note(&window));
        assert_eq!((window.deck("d1").entry.name.as_str(), kept(&window).len()), ("Marsh Choir", was));
        // One in the folder of them is not either.
        window.hands.app.notes = neue_pages::shell::Notes::default();
        backups::ask(&mut window.hands.app);
        window.hands.lay_out();
        window.click(&format!("restore:{}", 0));
        assert!(note(&window).starts_with("Leave the table first: "), "{}", note(&window));
    }
    at_the_table(&mut window, None);
    backups::restore(&mut window.hands.app, "one.nmtbackup".into(), bytes.clone());
    assert_eq!(kept(&window).len(), was + 1, "the table left, it is put back");
}

#[test]
fn what_is_shown_is_what_was_restored() {
    let mut window = desk();
    let web = |id: &str, name: &str| format!(r#"{{"id":"{id}","name":"{name}","entries":[]}}"#);
    let webs = |all: &[String]| format!(r#"{{"webs":[{}]}}"#, all.join(","));
    let put = |window: &mut Window, text: String| {
        let library = neue_core::kotlinx::constant::<neue_core::stored::generated::WebLibrary>;
        let library = library(Box::leak(text.into_boxed_str()));
        neue_store::prefs::save_webs(window.hands.app.library.as_deref().expect("a library"), &library).expect("saved");
        window.hands.app.with(|webs: &mut Webs, app| *webs = Webs::make(app));
    };
    put(&mut window, webs(&[web("w1", "Lake"), web("w2", "Hill")]));
    window.hands.app.builder.format = Format::Ocg;
    window.hands.app.builder.prefs.search_effects = false;
    backups::back_up(&mut window.hands.app);
    later(60_000);
    put(&mut window, webs(&[web("w1", "Lake"), web("w2", "Dune")]));
    window.hands.app.with(|webs: &mut Webs, _| webs.select("w2"));
    window.hands.app.builder.format = Format::Tcg;
    window.hands.app.builder.prefs.search_effects = true;
    backups::ask(&mut window.hands.app);
    window.settled();
    window.click("restore:0");
    assert_eq!(window.web().name, "Hill", "the web that was open, as it was kept");
    let builder = &window.hands.app.builder;
    assert_eq!((builder.format, builder.prefs.search_effects), (Format::Ocg, false));
}

/// A restore said that the backup's settings could not be read, where they could: it was the row here that had a key of August's in it.
#[test]
fn a_restore_brings_the_format_back_beside_a_key_no_later_version_has() {
    use neue_core::stored::documents::CLASSIC_UI;
    fn library(window: &Window) -> &neue_store::Database {
        window.hands.app.library.as_deref().expect("a library")
    }
    let mut window = desk();
    let row = r#"{"cardBack":"OVAL","format":"OCG"}"#;
    neue_store::prefs::upsert(library(&window), CLASSIC_UI, row).expect("written");
    window.hands.app.builder.format = Format::Ocg;
    backups::back_up(&mut window.hands.app);
    later(60_000);
    window.hands.app.builder.format = Format::Tcg;
    backups::ask(&mut window.hands.app);
    window.settled();
    window.click("restore:0");
    assert_eq!(window.hands.app.builder.format, Format::Ocg);
    let said = note(&window);
    assert!(said.starts_with("Restored") && !said.contains("could not be read"), "{said}");
    let kept = neue_store::prefs::get(library(&window), CLASSIC_UI).expect("read").expect("kept");
    assert!(kept.contains(r#""cardBack":"OVAL""#) && kept.contains(r#""format":"OCG""#), "{kept}");
}

/// Three backups, each of another name for the one deck and another size of the window's words.
fn three(window: &mut Window) {
    for (name, scale) in [("Lantern Parade", 1.0), ("Marsh Choir", 1.25), ("Glass Heron", 1.5)] {
        window.keep("d1", name, &[0, 1], None);
        window.hands.app.update_settings(|s| s.scale = scale);
        backups::back_up(&mut window.hands.app);
        later(60_000);
    }
    window.keep("d1", "Quiet Harbour", &[2], None);
    window.keep("d2", "Tin Orchard", &[3], None);
    window.hands.app.update_settings(|s| s.scale = 2.0);
}

/// A deck left for a new one and restored meanwhile comes back by Undo as it was restored (B1331).
#[test]
fn undo_brings_back_a_deck_as_it_was_restored() {
    let mut window = desk();
    window.keep("d1", "Marsh Choir", &[0, 1], None);
    backups::back_up(&mut window.hands.app);
    later(60_000);
    window.keep("d1", "Quiet Harbour", &[2], None);
    assert!(neue_pages::library::load(&mut window.hands.app, "d1"));
    window.hands.app.builder.new_deck();
    backups::ask(&mut window.hands.app);
    window.settled();
    window.click("restore:0");
    assert_eq!(window.deck("d1").entry.name, "Marsh Choir");
    window.hands.app.builder.undo();
    neue_pages::library::save_builder(&mut window.hands.app).expect("saved");
    assert_eq!((window.deck("d1").entry.name, window.deck("d1").entry.deck.main.len()), ("Marsh Choir".into(), 2));
}

#[test]
fn the_one_chosen_is_restored_over_a_backup_of_how_things_were() {
    let mut window = desk();
    three(&mut window);
    backups::ask(&mut window.hands.app);
    window.settled();
    window.is_set(&[("T", "Restore a backup"), ("tq", "By hand \u{b7} 1 decks \u{b7} v0.4.0"), ("t", "Cancel")]);
    let dates: Vec<String> = window.set().into_iter().filter(|words| words.starts_with("tm ")).collect();
    assert!(window.has("restore:0") && window.has("restore:2") && !window.has("restore:3"), "{dates:?}");
    // The middle one, which is neither the newest nor the oldest.
    window.click("restore:1");
    assert!(!window.hands.app.dialog_open());
    let names: Vec<String> = window.kept().into_iter().map(|deck| deck.entry.name).collect();
    assert!(names.contains(&"Marsh Choir".to_string()) && names.contains(&"Tin Orchard".to_string()), "{names:?}");
    assert_eq!(window.deck("d1").entry.deck.main.len(), 2);
    assert_eq!(window.hands.app.settings().scale.to_string(), "1.25");
    assert!(note(&window).starts_with("Restored 1 decks from "), "{}", note(&window));
    assert_eq!(backups::working(&window.hands.app), None);
    assert_eq!(reasons(&window), ["Before restoring", "By hand", "By hand", "By hand"]);
    // How things were is a restore away.
    later(60_000);
    backups::ask(&mut window.hands.app);
    window.settled();
    window.click("restore:0");
    assert_eq!((window.deck("d1").entry.name.as_str(), window.hands.app.settings().scale), ("Quiet Harbour", 2.0));
}

/// A skill of Ai's as the app opens, and as a backup is about to go over it: what it says is written down, whoever wrote it, so that a
/// restore takes no text away (improvement 133).
#[test]
fn what_a_skill_said_is_kept_as_the_app_opens_and_before_a_restore() {
    const SKILL: &str = "ai/skills/pond-folding/SKILL.md";
    let mut window = desk();
    let root = window.hands.app.folder.clone().expect("a folder");
    root.create_dir("ai/skills/pond-folding").expect("a folder");
    let texts = || -> Vec<String> {
        let all = root.files("ai/better/skills/pond-folding").expect("listed").into_iter();
        let mut all: Vec<_> = all
            .filter_map(|file| {
                skill_versions::read(&String::from_utf8(root.read(&file).expect("read")).expect("words"))
            })
            .collect();
        all.sort_by_key(|v| v.at);
        all.into_iter().filter_map(|v| v.text).collect()
    };
    root.write(SKILL, b"Fold once.\n").expect("written");
    opened(&mut window, "0.4.0");
    assert_eq!(texts(), ["Fold once.\n"]);
    three(&mut window);
    root.write(SKILL, b"Fold twice.\n").expect("written");
    later(60_000);
    backups::ask(&mut window.hands.app);
    window.settled();
    window.click("restore:0");
    assert_eq!(root.read(SKILL).expect("there"), b"Fold once.\n");
    assert_eq!(texts(), ["Fold once.\n", "Fold twice.\n"]);
}

/// The deck on the builder is the one restored, unsaved edits or none. The edits stayed there and went over it at the next save,
/// while it was said to be restored, and no backup had them: they are saved first now, for the one made before.
#[test]
fn the_deck_on_the_builder_is_the_one_restored_and_its_edits_are_in_the_backup_before() {
    for dirty in [false, true] {
        let mut window = desk();
        backups::back_up(&mut window.hands.app);
        later(60_000);
        window.keep("d1", "Marsh Choir", &[4, 5, 6, 7], None);
        neue_pages::library::load(&mut window.hands.app, "d1");
        if dirty {
            window.hands.app.builder.deck.main.pop();
            window.hands.app.builder.dirty = true;
        }
        for (at, len, name) in [(0, 3, "Lantern Parade"), (0, if dirty { 3 } else { 4 }, "Marsh Choir")] {
            backups::ask(&mut window.hands.app);
            window.settled();
            window.click(&format!("restore:{at}"));
            let builder = &window.hands.app.builder;
            assert_eq!((builder.deck.main.len(), builder.name.as_str(), builder.dirty), (len, name, false));
            assert_eq!(window.deck("d1").entry.name, name);
            later(60_000);
        }
    }
}

/// An edit made while the backup is put back: the restored deck is what stands there, and the edit is a step of Undo. So it is where
/// the deck was opened meanwhile: the edit lay over the restored one at the next save, and nothing said so (B1370).
#[test]
fn an_edit_made_while_a_backup_is_put_back_is_a_step_of_undo() {
    for (restored, opened) in [(true, false), (false, false), (true, true)] {
        // On threads of their own, as in the app.
        let mut window = Window::bare(Form::Desk, (1920, 1080), 1.0);
        window.hands.app.zone = |_| 0;
        window.keep("d1", "Lantern Parade", &[0, 0, 1], None);
        let until = |window: &mut Window, done: &dyn Fn(&Window) -> bool| {
            for _ in 0..12_000 {
                backups::follow(&mut window.hands.app);
                if done(window) {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(5));
            }
            panic!("never: {:?}", window.said());
        };
        backups::export(&mut window.hands.app);
        until(&mut window, &|w| !w.hands.app.asked.is_empty());
        let asked = window.asked();
        let [Ask::KeepDocument { bytes, .. }] = &asked[..] else { panic!("{asked:?}") };
        until(&mut window, &|w| backups::working(&w.hands.app).is_none());
        // The other is not in the backup: it is not put back, and its edits stay as they are.
        let id = if restored { "d1" } else { "d9" };
        window.keep(id, "Marsh Choir", &[4, 5, 6, 7], None);
        window.keep("d8", "Reed Bank", &[8, 9], None);
        neue_pages::library::load(&mut window.hands.app, if opened { "d8" } else { id });
        // The library is held until the deck is opened and changed.
        let turn = backups::turn(&mut window.hands.app);
        let held = turn.lock().expect("held");
        backups::restore(&mut window.hands.app, "one.nmtbackup".into(), bytes.clone());
        assert!(backups::restoring(&window.hands.app));
        if opened {
            assert!(neue_pages::library::step_to(&mut window.hands.app, id));
        }
        window.hands.app.builder.deck.main.pop();
        window.hands.app.builder.dirty = true;
        // Left for another it would be saved, over the one restored: it stays until that is done.
        assert!(!neue_pages::library::step_to(&mut window.hands.app, "d8"));
        assert!(note(&window).contains("can be saved once that is done"), "{}", note(&window));
        assert_eq!(window.hands.app.builder.deck_id.as_deref(), Some(id));
        drop(held);
        until(&mut window, &|w| !backups::restoring(&w.hands.app));
        let stands = |w: &Window| {
            let builder = &w.hands.app.builder;
            (builder.deck.main.len(), builder.name.clone(), builder.dirty)
        };
        assert_eq!(note(&window).contains("Undo brings that back"), restored, "{}", note(&window));
        if restored {
            assert_eq!(stands(&window), (3, "Lantern Parade".to_string(), false));
            window.hands.app.builder.undo();
        }
        assert_eq!(stands(&window), (3, "Marsh Choir".to_string(), true));
    }
}

/// The table's rulings and the duel on it are those that were restored, so the next thing kept there is not written over them.
#[test]
fn what_the_table_holds_is_what_was_restored() {
    let mut window = desk();
    let rulings = |window: &Window| {
        let duels = window.hands.app.held::<Duels>().expect("a table");
        duels.rulings.rulings.iter().map(|r| r.text.clone()).collect::<Vec<_>>()
    };
    let rule = |window: &mut Window, text: &str| {
        window.hands.app.with(|duels: &mut Duels, _| {
            duels.clock = now;
            duels.keep_ruling(None, None, text).expect("kept");
        });
    };
    let on_the_table = |window: &mut Window, id: &str| {
        let header = DuelHeader { id: id.into(), ..DuelHeader::default() };
        window.hands.app.with(|duels: &mut Duels, app| duels.start(app, &header));
    };
    rule(&mut window, "As it was");
    on_the_table(&mut window, "then");
    backups::back_up(&mut window.hands.app);
    later(60_000);
    rule(&mut window, "Since");
    on_the_table(&mut window, "now");
    assert_eq!(rulings(&window).len(), 2);
    backups::ask(&mut window.hands.app);
    window.settled();
    window.click("restore:0");
    let kept = std::fs::read_to_string(window.dir.path().join("data/duel/rulings.json")).expect("there");
    assert_eq!(rulings(&window), ["As it was"], "{kept}");
    let game = window.hands.app.held::<Duels>().and_then(|duels| duels.game.as_ref()).map(|g| g.header.id.clone());
    assert_eq!(game.as_deref(), Some("then"));
}

#[test]
fn cancel_esc_and_a_file_leave_everything_as_it_is() {
    let mut window = desk();
    three(&mut window);
    let was = (window.kept().len(), window.hands.app.settings().clone(), kept(&window));
    for name in ["restore:cancel", "restore:file", "escape"] {
        backups::ask(&mut window.hands.app);
        window.settled();
        assert!(window.hands.app.dialog_open());
        if name == "escape" {
            window.key(name);
        } else {
            window.click(name);
        }
        assert!(!window.hands.app.dialog_open(), "{name}");
        assert_eq!(window.asked(), if name == "restore:file" { vec![Ask::ChooseBackup] } else { Vec::new() });
        assert_eq!((window.kept().len(), window.hands.app.settings().clone(), kept(&window)), was, "{name}");
    }
    // The file chosen, and one that is not a backup.
    let entry = kept(&window).remove(2);
    let root = window.hands.app.folder.clone().expect("a folder");
    let bytes = root.read(&format!("backups/{}", entry.file)).expect("its bytes");
    backups::restore(&mut window.hands.app, "one.nmtbackup".into(), bytes);
    assert_eq!(window.deck("d1").entry.name, "Lantern Parade");
    let held = kept(&window);
    for wrong in [b"nothing of the kind".to_vec(), Vec::new()] {
        backups::restore(&mut window.hands.app, "one.nmtbackup".into(), wrong);
        assert_eq!(note(&window), "That file is not a Neue Master Tool backup", "as Kotlin says it");
        assert_eq!(kept(&window), held, "nothing is made for one that cannot be read");
    }
}

/// Auto save waits while a backup is put back, and goes on once that has ended, whichever way it ended.
#[test]
fn a_restore_that_does_not_go_through_leaves_auto_save_to_go_on() {
    let mut window = desk();
    backups::back_up(&mut window.hands.app);
    window.keep("d1", "Marsh Choir", &[4], None);
    let ended = |window: &Window, how: &str| {
        let app = &window.hands.app;
        assert_eq!((backups::restoring(app), backups::working(app)), (false, None), "{how}");
        assert_eq!(window.deck("d1").entry.name, "Marsh Choir", "{how}");
    };
    let root = window.hands.app.folder.clone().expect("a folder");
    let file = format!("backups/{}", kept(&window)[0].file);
    let bytes = root.read(&file).expect("its bytes");
    backups::restore(&mut window.hands.app, "one.nmtbackup".into(), b"nothing of the kind".to_vec());
    ended(&window, "one that is no backup");

    // It went from the folder while the list was open.
    backups::ask(&mut window.hands.app);
    window.settled();
    root.remove_file(&file).expect("gone");
    window.click("restore:0");
    assert!(note(&window).starts_with("The backup could not be restored: "), "{}", note(&window));
    ended(&window, "one that is gone");

    // Nothing is put over what is here where that cannot be kept first.
    std::fs::remove_dir_all(window.dir.path().join("data/backups")).expect("gone");
    std::fs::write(window.dir.path().join("data/backups"), b"in the way").expect("written");
    backups::restore(&mut window.hands.app, "one.nmtbackup".into(), bytes);
    assert!(note(&window).starts_with("The backup could not be restored: "), "{}", note(&window));
    ended(&window, "with no room for how things are");
}

#[test]
fn with_none_there_is_only_a_file_and_a_window_that_keeps_nothing_says_so() {
    let mut window = desk();
    backups::ask(&mut window.hands.app);
    window.settled();
    window.is_set(&[("tq", "No backups on this device yet."), ("t", "From a file")]);
    assert!(!window.has("restore:0") && window.has("restore:file"));
    window.click("restore:cancel");
    window.hands.app.folder = None;
    backups::back_up(&mut window.hands.app);
    assert_eq!(note(&window), "This window keeps nothing, so there is nothing to back up");
}

#[test]
fn a_file_that_does_not_read_is_listed_by_its_name() {
    let mut window = desk();
    backups::back_up(&mut window.hands.app);
    let root = window.hands.app.folder.clone().expect("a folder");
    root.write("backups/2026-12-22 1000 Before 9.9.nmtbackup", b"cut short").expect("written");
    root.write("backups/notes.txt", b"not one").expect("written");
    backups::ask(&mut window.hands.app);
    window.settled();
    assert_eq!(reasons(&window), ["1000 Before 9.9", "By hand"]);
    window.click("restore:0");
    assert_eq!(note(&window), "That file is not a Neue Master Tool backup");
}

#[test]
fn a_list_longer_than_the_window_scrolls_under_its_footer() {
    let mut window = sized(PHONE, (360, 420), 1.0);
    for _ in 0..10 {
        backups::back_up(&mut window.hands.app);
        later(60_000);
    }
    backups::ask(&mut window.hands.app);
    window.settled();
    let list = "scroll:dialog:0";
    assert!(window.hands.page.scroll(list).expect("the list").1 > 0);
    for read in window.hands.page.readings() {
        assert!(read.exact[2] <= 360.0, "{:?} at {:?}", read.value, read.exact);
    }
    let cancel = window.hands.page.press_at("restore:cancel").expect("the footer");
    assert!(cancel[3] <= 420.0 && cancel[3] > cancel[1]);
    let r = window.hands.rect(list);
    let (x, top, foot) = (f32::midpoint(r[0], r[2]), r[1] + 4.0, r[3] - 4.0);
    for _ in 0..30 {
        window.hands.clock += 1_000;
        window.hands.drag((x, foot), (x, top), 6);
    }
    let (at, most) = window.hands.page.scroll(list).expect("the list");
    assert_eq!(at, most, "a finger takes it to its end");
    window.tap("restore:9");
    assert!(!window.hands.app.dialog_open() && reasons(&window)[0] == "Before restoring");
}

/// How many more times [`stepped`] answers.
static STEPS: (Mutex<usize>, Condvar) = (Mutex::new(0), Condvar::new());
/// One test at a time has [`STEPS`].
static STEPPING: Mutex<()> = Mutex::new(());

/// A clock that answers once for each [`step`], so a thread asking it stands where it asks.
fn stepped() -> i64 {
    let (left, told) = &STEPS;
    let left = left.lock().unwrap_or_else(PoisonError::into_inner);
    let mut left = told.wait_while(left, |left| *left == 0).unwrap_or_else(PoisonError::into_inner);
    *left -= 1;
    FIRST
}

fn step() {
    *STEPS.0.lock().unwrap_or_else(PoisonError::into_inner) += 1;
    STEPS.1.notify_all();
}

/// Asked until `done`, as the window's ticks ask.
fn waited(window: &mut Window, done: impl Fn(&Window) -> bool) {
    let until = Instant::now() + Duration::from_mins(1);
    while !done(window) {
        assert!(Instant::now() < until, "it never came");
        std::thread::sleep(Duration::from_millis(2));
        backups::follow(&mut window.hands.app);
        updates::follow(&mut window.hands.app);
        window.settled();
    }
}

#[test]
fn while_one_is_being_made_its_row_says_so_and_begins_no_other() {
    let mut window = Window::bare(Form::Desk, (1920, 1080), 1.0);
    window.hands.app.version = "0.4.0".into();
    window.keep("d1", "Lantern Parade", &[0], None);
    window.go(PageId::Settings);
    window.click("settings:family:3");
    window.click("settings:topic:11");
    let _alone = STEPPING.lock().unwrap_or_else(PoisonError::into_inner);
    backups::timed(&mut window.hands.app, stepped);
    window.click("settings:backup");
    assert_eq!(backups::working(&window.hands.app), Some("Backing up"));
    for name in ["settings:backup", "settings:backup:export", "settings:backup:restore"] {
        assert_eq!(window.why_not(name).as_deref(), Some("Working"), "{name}");
    }
    window.click("settings:backup:export");
    window.click("settings:backup:restore");
    assert!(!window.hands.app.dialog_open());
    // Once there is one to say the date of, the page asks the clock too.
    window.go(PageId::Builder);
    step();
    waited(&mut window, |window| backups::working(&window.hands.app).is_none() && !kept(window).is_empty());
    assert_eq!(note(&window), "Backed up");
    assert_eq!(reasons(&window), ["By hand"]);
    assert!(window.asked().is_empty());
}

#[test]
fn what_is_under_way_is_said_as_it_goes() {
    let _alone = STEPPING.lock().unwrap_or_else(PoisonError::into_inner);
    let mut window = Window::bare(Form::Desk, (1920, 1080), 1.0);
    window.hands.app.version = "0.4.0".into();
    window.keep("d1", "Lantern Parade", &[0], None);
    backups::timed(&mut window.hands.app, stepped);
    // One made by itself says nothing until it is known to be due.
    backups::opened(&mut window.hands.app);
    assert_eq!(backups::working(&window.hands.app), None);
    step();
    waited(&mut window, |window| backups::working(&window.hands.app) == Some("Backing up"));
    step();
    waited(&mut window, |window| backups::working(&window.hands.app).is_none() && !kept(window).is_empty());
    assert_eq!(note(&window), "");
    // A restore says so, then that it keeps how things are, then so again.
    let root = window.hands.app.folder.clone().expect("a folder");
    let bytes = root.read(&format!("backups/{}", kept(&window)[0].file)).expect("its bytes");
    backups::restore(&mut window.hands.app, "one.nmtbackup".into(), bytes);
    waited(&mut window, |window| backups::working(&window.hands.app) == Some("Backing up"));
    step();
    waited(&mut window, |window| backups::working(&window.hands.app) == Some("Restoring"));
    step();
    waited(&mut window, |window| backups::working(&window.hands.app).is_none());
    assert!(note(&window).starts_with("Restored 1 decks from "), "{}", note(&window));
}

// ---- The newer version -------------------------------------------------------------------------------------------------

/// The preview's release `version`, whose notes are `notes`.
fn release(version: &str, notes: &str) -> Release {
    Release {
        version_name: format!("neue-rs-v{version}"),
        tag_name: format!("neue-rs-v{version}"),
        notes: notes.into(),
        html_url: format!("https://example.invalid/releases/{version}"),
        pre_release: true,
        assets: Vec::<ReleaseAsset>::new(),
    }
}

fn newer(version: &str, notes: &str) -> Update {
    Update { version_name: version.into(), release: release(version, notes), installer: None }
}

/// The notes are shorter on a phone lying down, and what is to be done about them stands under them: it lay under the phone's edge
/// (B1371).
#[test]
fn what_is_done_about_a_newer_version_is_in_sight_on_a_phone_lying_down() {
    let notes = "- A made-up line that is long enough to go on over the edge of a phone.\n".repeat(30);
    for size in [(2400, 985), (1680, 945)] {
        let mut window = sized(Form::Phone { tall: false }, size, 2.625);
        updates::offer(&mut window.hands.app, newer("0.5.0", &notes));
        window.settled();
        for name in ["update:later", "update:page"] {
            let [_, top, _, foot] = window.hands.page.press_at(name).expect("drawn");
            assert!(foot - top > 100.0 && foot <= size.1 as f32, "{size:?}: {name} from {top} to {foot}");
        }
        let [_, top, _, foot] = window.hands.page.whole("scroll:dialog:update").expect("the notes");
        assert!(foot - top > 200.0, "{size:?}: the notes have {}", foot - top);
    }
}

#[test]
fn a_newer_version_is_offered_on_the_bar_and_read_before_anything() {
    let mut window = desk();
    assert!(!window.has("shell:update"));
    updates::offer(&mut window.hands.app, newer("0.5.0", "One line."));
    window.settled();
    window.is_set(&[("T", "Neue (Rust preview) 0.5.0"), ("t", "One line."), ("t", "Later")]);
    assert!(window.mentions("You have 0.4.0. This release has no installer for this system yet."));
    assert_eq!(window.drags("One line.").as_deref(), Some("One line."));
    window.click("update:page");
    assert_eq!(window.asked(), [Ask::Browse("https://example.invalid/releases/0.5.0".into())]);
    assert!(window.hands.app.dialog_open(), "the notes stay to be read beside its page");
    window.click("update:later");
    assert!(!window.hands.app.dialog_open());
    assert!(window.has("shell:update"), "it is still there");
    window.click("shell:update");
    assert!(window.says("Neue (Rust preview) 0.5.0"));
    window.key("escape");
    assert!(!window.hands.app.dialog_open());
    let clock = window.hands.clock + 60_000;
    assert_eq!(window.hands.shell.wakes(&window.hands.app, clock), None);
}

/// The markdown a release's page is written in is never seen: its words are, their headings in the medium weight (B1086).
#[test]
fn the_notes_are_words_under_their_headings() {
    let mut window = desk();
    let notes = "## Fixes\n\n**Decks**\n\n- *Undo* brings `it` back.\n- **Two**: more.";
    updates::offer(&mut window.hands.app, newer("0.5.0", notes));
    window.settled();
    let said = "Fixes\n\nDecks\n\n\u{2013} Undo brings it back.\n\u{2013} Two: more.";
    assert!(window.says(said), "{:?}", window.said());
}

#[test]
fn long_notes_scroll_above_a_footer_that_stays() {
    let notes = (1..=60).map(|n| format!("- Line {n} of what changed.")).collect::<Vec<_>>().join("\n");
    for (form, size) in [(Form::Desk, (900, 420)), (PHONE, (360, 420))] {
        let mut window = sized(form, size, 1.0);
        updates::offer(&mut window.hands.app, newer("0.5.0", &notes));
        window.settled();
        let list = "scroll:dialog:update";
        let (at, most) = window.hands.page.scroll(list).expect("the notes");
        assert!(at == 0 && most > 0);
        let r = window.hands.rect(list);
        let (x, y) = (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]));
        window.point((x, y));
        window.hands.dispatch(Input::Wheel(Wheel {
            notches: 2.0,
            shift: false,
            system: WheelSystem::Windows,
            lines: 3.0,
        }));
        assert!(window.hands.app.scrolled(list) > 0, "{form:?}");
        let page = window.hands.page.press_at("update:page").expect("the footer");
        assert!(page[3] <= size.1 as f32 && page[3] - page[1] > 20.0 && page[2] <= size.0 as f32, "{page:?}");
        // Opened again it begins at its top.
        window.click("update:later");
        updates::open(&mut window.hands.app);
        window.settled();
        assert_eq!(window.hands.page.scroll(list).expect("the notes").0, 0);
    }
}

#[test]
fn github_is_asked_once_at_a_time_and_its_answer_said_only_to_who_asked() {
    type Answer = Result<Option<Release>, String>;
    let answer: Arc<Mutex<Answer>> = Arc::new(Mutex::new(Ok(None)));
    let asks = Arc::new(Mutex::new(0));
    let mut window = desk();
    let (gives, counts) = (Arc::clone(&answer), Arc::clone(&asks));
    updates::fetched_by(
        &mut window.hands.app,
        Arc::new(move || {
            *counts.lock().expect("a count") += 1;
            gives.lock().expect("an answer").clone()
        }),
    );
    window.go(PageId::Settings);
    window.click("settings:family:5");
    window.click("settings:topic:16");
    assert!(window.says("Not checked yet"), "{:?}", window.said());
    let ask = |window: &mut Window, says: Answer| {
        window.hands.app.notes = Notes::default();
        let waiting = answer.lock().expect("an answer");
        window.click("settings:updates:check");
        assert_eq!(window.why_not("settings:updates:check").as_deref(), Some("Checking"));
        assert!(window.says("Checking"), "and in its place");
        window.click("settings:updates:check");
        updates::check(&mut window.hands.app, true);
        drop(waiting);
        *answer.lock().expect("an answer") = says;
    };
    // What it is asked while the lock is held is answered by what is there once it is let go, so each is asked in turn.
    ask(&mut window, Ok(None));
    waited(&mut window, |window| !updates::checking(&window.hands.app));
    assert_eq!((note(&window).as_str(), *asks.lock().expect("a count")), ("Up to date", 1));
    window.hands.app.notes = Notes::default();
    window.settled();
    assert!(window.says("Up to date"), "and in its row");
    *answer.lock().expect("an answer") = Err("no way there".into());
    ask(&mut window, Err("no way there".into()));
    waited(&mut window, |window| !updates::checking(&window.hands.app));
    assert_eq!(note(&window), "Update check failed: no way there");
    assert!(window.mentions("Could not check \u{b7} no way there"));
    // One of the app's own track, or no newer, is not one.
    for tag in ["neue-v9.9.9", "v9.9.9", "neue-rs-v0.4.0", "neue-rs-v0.3.9"] {
        let other = Release { tag_name: tag.into(), ..release("9.9.9", "") };
        *answer.lock().expect("an answer") = Ok(Some(other.clone()));
        ask(&mut window, Ok(Some(other)));
        waited(&mut window, |window| !updates::checking(&window.hands.app));
        assert_eq!((note(&window).as_str(), window.has("shell:update")), ("Up to date", false), "{tag}");
    }
    *answer.lock().expect("an answer") = Ok(Some(release("0.4.1", "")));
    ask(&mut window, Ok(Some(release("0.4.1", ""))));
    waited(&mut window, |window| !updates::checking(&window.hands.app));
    assert!(window.says("No notes for this release.") && window.has("shell:update"));
    assert_eq!(note(&window), "", "its notes are the answer");
    window.click("update:later");
    assert!(window.says("0.4.1 is available"));
    // Asked by nobody, an answer is only on the bar, and one that failed keeps what was known.
    *answer.lock().expect("an answer") = Err(String::new());
    updates::check(&mut window.hands.app, false);
    waited(&mut window, |window| !updates::checking(&window.hands.app));
    assert_eq!((note(&window).as_str(), window.hands.app.dialog_open()), ("", false));
    assert!(window.has("shell:update") && window.mentions("Could not check \u{b7} "));
    // What the releases said is kept, for whoever asks which of them mended a crash (B359).
    let kept = window.hands.app.folder.as_ref().expect("a folder").read("updates/notes.json").expect("kept");
    let kept: serde_json::Value = serde_json::from_slice(&kept).expect("notes");
    let versions: Vec<&String> = kept.as_object().expect("by version").keys().collect();
    assert_eq!(versions, ["0.3.9", "0.4.0", "0.4.1"]);
}

/// What nobody asked for is on the bar and in no one's way, and what is no longer so goes from there again.
#[test]
fn a_newer_version_nobody_asked_after_opens_nothing() {
    type Answer = Result<Option<Release>, String>;
    let mut window = desk();
    // A window with no way to GitHub says so to who asks, and nothing to who did not.
    updates::check(&mut window.hands.app, false);
    assert_eq!(note(&window), "");
    updates::check(&mut window.hands.app, true);
    assert_eq!(note(&window), "This window has no releases to ask after");
    window.hands.app.notes = Notes::default();
    assert!(!updates::follow(&mut window.hands.app), "nothing came");

    let answer: Arc<Mutex<Answer>> = Arc::new(Mutex::new(Ok(None)));
    let gives = Arc::clone(&answer);
    updates::fetched_by(&mut window.hands.app, Arc::new(move || gives.lock().expect("an answer").clone()));
    let told = |window: &mut Window, says: Answer, asked: bool| {
        *answer.lock().expect("an answer") = says;
        updates::check(&mut window.hands.app, asked);
        let until = Instant::now() + Duration::from_mins(1);
        // It says that something came, or the window would not be drawn again.
        while !updates::follow(&mut window.hands.app) {
            assert!(Instant::now() < until, "it never came");
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(!updates::checking(&window.hands.app));
        window.settled();
    };
    told(&mut window, Ok(Some(release("0.4.1", "One line."))), false);
    assert_eq!((window.has("shell:update"), window.hands.app.dialog_open(), note(&window).as_str()), (true, false, ""));
    // Opened twice, it is one dialog.
    updates::open(&mut window.hands.app);
    updates::open(&mut window.hands.app);
    window.settled();
    window.click("update:later");
    assert!(!window.hands.app.dialog_open());
    // A failure without words has the app's own.
    told(&mut window, Err(" ".into()), true);
    assert_eq!(note(&window), "Update check failed: Could not reach GitHub");
    assert!(window.has("shell:update"), "what was known stays");
    window.hands.app.notes = Notes::default();
    // Taken back by who published it.
    told(&mut window, Ok(None), false);
    assert!(!window.has("shell:update") && updates::available(&window.hands.app).is_none());
    assert_eq!(note(&window), "");
}

/// The phone's menu opened, and run up by a finger until its last row is in sight.
fn more(window: &mut Window) {
    window.tap("action:more");
    let (name, r) = window.hands.page.targets("scroll:menu:").remove(0);
    let (x, top, foot) = (f32::midpoint(r[0], r[2]), r[1] + 4.0, r[3] - 4.0);
    while window.hands.page.scroll(&name).is_some_and(|(at, most)| at < most) {
        window.hands.clock += 1_000;
        window.hands.drag((x, foot), (x, top), 6);
    }
    window.hands.clock += 1_000;
}

#[test]
fn a_phones_menu_asks_and_then_opens_what_was_found() {
    let mut window = sized(PHONE, (360, 800), 1.0);
    let asks = Arc::new(Mutex::new(0));
    let counts = Arc::clone(&asks);
    updates::fetched_by(
        &mut window.hands.app,
        Arc::new(move || {
            *counts.lock().expect("a count") += 1;
            Ok(None)
        }),
    );
    more(&mut window);
    assert!(window.menu().contains(&"Check for updates | v0.4.0".to_string()), "{:?}", window.menu());
    window.tap("menu:more:updates");
    waited(&mut window, |window| !updates::checking(&window.hands.app));
    assert_eq!((*asks.lock().expect("a count"), note(&window).as_str()), (1, "Up to date"));
    updates::offer(&mut window.hands.app, newer("0.5.0", ""));
    window.settled();
    window.tap("update:later");
    more(&mut window);
    assert!(window.menu().contains(&"Update to 0.5.0 | v0.4.0".to_string()), "{:?}", window.menu());
    window.tap("menu:more:updates");
    assert!(window.says("Neue (Rust preview) 0.5.0"));
    assert_eq!(*asks.lock().expect("a count"), 1, "nobody is asked for what is known");
}

/// A newer version whose installer can be fetched and checked, and the bytes it is.
fn with_installer(sound: bool) -> (Update, Vec<u8>) {
    use sha2::{Digest, Sha256};
    let bytes = vec![7; 100_000];
    let mut digest = String::new();
    for byte in Sha256::digest(&bytes) {
        digest.push_str(&format!("{byte:02x}"));
    }
    let installer = ReleaseAsset {
        name: "neue-rs-preview-0.5.0.msi".into(),
        url: "https://example.invalid/0.5.0.msi".into(),
        size_bytes: 100_000,
        digest: sound.then(|| format!("sha256:{digest}")),
    };
    (Update { installer: Some(installer), ..newer("0.5.0", "One line.") }, bytes)
}

#[test]
fn a_newer_version_is_downloaded_checked_and_opened() {
    let mut window = Window::bare(Form::Desk, (1920, 1080), 1.0);
    window.hands.app.version = "0.4.0".into();
    let (update, bytes) = with_installer(true);
    let cut = Arc::new(AtomicBool::new(true));
    let (gate, waits) = std::sync::mpsc::channel::<()>();
    let waits = Mutex::new(waits);
    let cut_off = Arc::clone(&cut);
    updates::installers_by(
        &mut window.hands.app,
        Arc::new(move |_, from, on_piece| {
            let from = usize::try_from(from).expect("small");
            let end = if cut_off.load(Ordering::SeqCst) { 40_000 } else { bytes.len() };
            on_piece(from as u64, &bytes[from..end])?;
            waits.lock().expect("the gate").recv().expect("let go on");
            if end < bytes.len() { Err("the connection was lost".into()) } else { Ok(()) }
        }),
    );
    updates::offer(&mut window.hands.app, update);
    window.settled();
    assert!(window.mentions("You have 0.4.0. The installer downloads and opens."));

    // Cut off: said, and nothing is opened.
    window.click("update:install");
    waited(&mut window, |window| updates::coming(&window.hands.app) == Some(40));
    window.settled();
    assert!(window.says("Downloading 40%"));
    window.click("update:install");
    gate.send(()).expect("sent");
    waited(&mut window, |window| updates::coming(&window.hands.app).is_none());
    assert_eq!(note(&window), "Download failed: the download was cut off. It goes on from there next time");
    assert!(window.asked().is_empty());

    // Again: gone on with from where it was, and opened once it is whole.
    cut.store(false, Ordering::SeqCst);
    window.click("update:install");
    gate.send(()).expect("sent");
    waited(&mut window, |window| updates::coming(&window.hands.app).is_none());
    assert_eq!(window.asked(), [Ask::OpenInstaller("neue-rs-preview-0.5.0.msi".into())]);
    let root = window.hands.app.folder.clone().expect("a folder");
    assert_eq!(root.read("updates/neue-rs-preview-0.5.0.msi").expect("there").len(), 100_000);
}

/// Claude at the desk may be installing the same version: the installer it goes back with, and the one it is about to run, are not the
/// person's download's to take away. What is older than both is.
#[test]
fn a_download_leaves_what_an_update_by_claude_goes_back_with() {
    let mut window = Window::bare(Form::Desk, (1920, 1080), 1.0);
    window.hands.app.version = "0.4.0".into();
    let (update, bytes) = with_installer(true);
    updates::installers_by(&mut window.hands.app, Arc::new(move |_, _, on_piece| on_piece(0, &bytes)));
    let root = window.hands.app.folder.clone().expect("a folder");
    root.create_dir("updates").expect("made");
    for name in ["neue-rs-0.3.0.msi", "neue-rs-0.4.0.msi", "neue-rs-0.5.0.msi.part", "neue-rs-0.5.0.msi"] {
        root.write(&format!("updates/{name}"), b"made up").expect("written");
    }
    updates::offer(&mut window.hands.app, update);
    window.settled();
    window.click("update:install");
    waited(&mut window, |window| updates::coming(&window.hands.app).is_none());
    let mut there = root.list("updates").expect("listed");
    there.sort();
    assert_eq!(
        there,
        ["neue-rs-0.4.0.msi", "neue-rs-0.5.0.msi", "neue-rs-0.5.0.msi.part", "neue-rs-preview-0.5.0.msi"]
    );
}

/// Where the app puts the newer version over itself, it says so before it is asked to: it closes once the installer is here.
#[test]
fn an_update_that_goes_by_itself_says_so() {
    let mut window = Window::bare(Form::Desk, (1920, 1080), 1.0);
    window.hands.app.version = "0.4.0".into();
    updates::installers_by(&mut window.hands.app, Arc::new(|_, _, _| panic!("asked for")));
    updates::goes_over(&mut window.hands.app, true);
    updates::offer(&mut window.hands.app, with_installer(true).0);
    window.settled();
    assert!(window.mentions("You have 0.4.0. It installs over this one and reopens."));
    assert!(window.says("Install") && !window.says("Download"));
}

/// Android opens its own page over the app where updates are to be allowed, and the person is there for as long as they like: what to do
/// next stands in the dialog they come back to, over none of its buttons, and nothing is fetched again.
#[test]
fn what_to_do_once_updates_are_allowed_waits_for_the_person() {
    let mut window = sized(PHONE, (360, 800), 1.0);
    let (update, bytes) = with_installer(true);
    let fetched = Arc::new(Mutex::new(0));
    let counts = Arc::clone(&fetched);
    updates::installers_by(
        &mut window.hands.app,
        Arc::new(move |_, _, on_piece| {
            *counts.lock().expect("a count") += 1;
            on_piece(0, &bytes)
        }),
    );
    updates::offer(&mut window.hands.app, update);
    window.settled();
    for _ in 0..2 {
        window.tap("update:install");
        waited(&mut window, |window| updates::coming(&window.hands.app).is_none());
        assert_eq!(window.asked(), [Ask::OpenInstaller("neue-rs-preview-0.5.0.msi".into())]);
        assert!(!window.mentions("Allow installing"), "handed over, and Android not heard yet");
        updates::asks_leave(&mut window.hands.app);
        window.hands.wait(60_000);
        window.settled();
        assert!(window.mentions(
            "The new version is downloaded. Allow installing updates for Neue (Rust preview), then press Install."
        ));
        assert!(window.says("Install") && !window.says("Download"), "the button says what the words do");
        assert!(window.hands.app.notes.said().is_none(), "nothing over the button");
    }
    assert_eq!(*fetched.lock().expect("a count"), 1);
    // Told of again it is still here; another version is not, and has to be fetched first.
    updates::offer(&mut window.hands.app, with_installer(true).0);
    window.settled();
    assert!(window.mentions("The new version is downloaded."));
    updates::offer(&mut window.hands.app, newer("0.5.1", "One line more."));
    window.settled();
    assert!(!window.mentions("The new version is downloaded.") && !window.mentions("Allow installing"));
    // Put away meanwhile, it is said where the person is.
    window.tap("update:later");
    updates::asks_leave(&mut window.hands.app);
    assert_eq!(note(&window), "Allow installing updates for Neue (Rust preview), then press Download again");
}

/// On a phone the installer closes the app, so it waits for a second press where that would cut something short: the button says what the words
/// do, and neither is said of another version, which is not here yet.
#[test]
fn an_update_that_waits_on_a_phone_says_install_on_its_button_until_another_is_offered() {
    let mut window = sized(PHONE, (360, 800), 1.0);
    window.hands.app.android = true;
    updates::installers_by(&mut window.hands.app, Arc::new(|_, _, _| panic!("asked for")));
    updates::offer(&mut window.hands.app, with_installer(true).0);
    window.settled();
    assert!(window.says("Download") && !window.says("Install"));
    assert!(updates::waits(&mut window.hands.app, &["a backup".to_string()]));
    window.settled();
    assert!(window.mentions("ends what goes on: a backup. Press Install to go on."));
    assert!(window.says("Install") && !window.says("Download"));
    let (update, _) = with_installer(true);
    let release = release("0.5.1", "One line more.");
    updates::offer(&mut window.hands.app, Update { version_name: "0.5.1".into(), release, ..update });
    window.settled();
    assert!(window.says("Download") && !window.says("Install") && !window.mentions("is downloaded"));
}

#[test]
fn an_installer_that_cannot_be_checked_is_not_downloaded() {
    let mut window = Window::bare(Form::Desk, (1920, 1080), 1.0);
    updates::installers_by(&mut window.hands.app, Arc::new(|_, _, _| panic!("asked for")));
    updates::offer(&mut window.hands.app, with_installer(false).0);
    window.settled();
    assert!(window.mentions("Its page has the installer."));
    assert!(!window.has("update:install") && window.has("update:page"));
}

/// A window on a made-up folder of the Kotlin app's, its library opened there as this start left it.
fn on_a_taken_folder(folder: &std::path::Path, form: Form, size: (i32, i32), density: f32) -> Window {
    let root = DataRoot::open_taken_at(folder).expect("a made-up one");
    let began = start::begin(&root, "2.0.0").expect("begun");
    let mut window = Window::bare(form, size, density);
    let app = &mut window.hands.app;
    app.version = "2.0.0".into();
    app.zone = |_| 0;
    app.library = Some(neue_store::shelf::Shelf::new(neue_store::open(&root).expect("the library")));
    app.folder = Some(root);
    backups::at_once(app, now);
    backups::opened(app);
    backups::began(app, &began);
    window.settled();
    window
}

/// A row that does not read here is never saved over: each start says so, before anything is changed. One that holds something this
/// version does not know is, with that in it still, so nothing is said of it (B1531).
#[test]
fn what_is_not_kept_is_said_as_the_app_opens() {
    let holding = |text: &str, rows: &[&str], used: bool| {
        let dir = tempfile::tempdir().expect("a scratch folder");
        let root = DataRoot::open_taken_at(dir.path()).expect("a made-up one");
        let library = neue_store::open(&root).expect("a database");
        for key in rows {
            neue_store::prefs::upsert(&library, key, text).expect("written");
        }
        drop((library, root));
        std::fs::create_dir_all(dir.path().join("backups")).expect("made");
        std::fs::write(dir.path().join("backups/last-version.txt"), b"1.3.3").expect("written");
        if used {
            drop(on_a_taken_folder(dir.path(), Form::Desk, (1920, 1080), 1.0));
        }
        note(&on_a_taken_folder(dir.path(), Form::Desk, (1920, 1080), 1.0))
    };
    let opens = |rows: &[&str], used: bool| holding("[1]", rows, used);
    let rest = "hold something this version cannot read, as a newer Neue writes it. They are left as they are, and what you change in \
                them is not kept once Neue closes.";
    assert_eq!(opens(&["neue.prep"], true), format!("Your events and games {rest}"));
    let all = opens(&["neue.ui", "neue.webs", "neue.prep"], false);
    assert!(all.starts_with("This is the new Neue. "), "{all}");
    assert!(all.ends_with(&format!(" Your settings, webs and events and games {rest}")), "{all}");
    assert_eq!(opens(&[], true), "");
    assert_eq!(holding(r#"{"aLaterBuildsKey":1}"#, &["neue.ui", "neue.webs", "neue.prep"], true), "");
}

/// A deck's groups that do not read are said this once, so the first start's own words stand beside them, and a crash's with its
/// press (B1525).
#[test]
fn what_is_said_once_is_not_covered_by_what_else_a_start_says() {
    let mut window = Window::bare(Form::Desk, (1920, 1080), 1.0);
    window.keep("d1", "Lantern Parade", &[0], None);
    let app = &mut window.hands.app;
    let sql = "UPDATE deckEntity SET extendedJson = '{\"groups\":'";
    app.library.as_ref().expect("a library").execute(sql, []).expect("written");
    neue_pages::library::set_aside(app);
    backups::began(app, &start::Began::Gone);
    app.notes.beside(Note::new("It closed after an error.").with("Copy report", |_| ()).lasting(20_000).staying());
    let said = app.notes.said().expect("said");
    let words = said.words();
    assert!(words.starts_with("The groups and siding of \u{201c}Lantern Parade\u{201d} could not be read."), "{words}");
    assert!(words.contains(" The file with your decks is not in the data folder"), "{words}");
    assert!(words.ends_with(" It closed after an error.") && said.acts() && said.lasts() == 30_000, "{words}");
}

/// The page Decks leaves a web's decks to Format: told of five decks and shown two, somebody took the other three for lost.
#[test]
fn the_first_start_says_which_decks_the_page_does_not_show() {
    let says = |decks: usize, on_format: &[&str]| {
        let dir = tempfile::tempdir().expect("a scratch folder");
        {
            let library =
                neue_store::open(&DataRoot::open_taken_at(dir.path()).expect("a made-up one")).expect("a database");
            for n in 1..=decks {
                neue_store::decks::save(&library, &format!("d{n}"), "Paper Boats", &Deck::default(), None, "", 5)
                    .expect("a deck");
            }
            // One the web names and nobody has is no deck of theirs.
            let entries: Vec<String> =
                on_format.iter().chain(&["gone"]).map(|id| format!(r#"{{"deckId":"{id}"}}"#)).collect();
            let webs = format!(r#"{{"webs":[{{"id":"w","name":"Spring","entries":[{}]}}]}}"#, entries.join(","));
            neue_store::prefs::upsert(&library, "neue.webs", &webs).expect("written");
        }
        std::fs::create_dir_all(dir.path().join("backups")).expect("made");
        std::fs::write(dir.path().join("backups/last-version.txt"), b"1.3.3").expect("written");
        let mut window = on_a_taken_folder(dir.path(), Form::Desk, (1920, 1080), 1.0);
        let words = note(&window);
        // The window was made before its library, which it is not in the app.
        window.hands.app.with(|webs: &mut Webs, app| *webs = Webs::make(app));
        neue_pages::webs::reread(&mut window.hands.app);
        window.go(PageId::Decks);
        let shown = decks - on_format.len();
        if shown > 0 {
            let many = if shown == 1 { "1 deck".to_string() } else { format!("{shown} decks") };
            assert!(window.says(&many), "{many}: {:?}", window.said());
        }
        let said =
            words.strip_prefix("This is the new Neue. ").and_then(|words| words.split_once(" Everything as it was"));
        said.unwrap_or_else(|| panic!("{words}")).0.to_string()
    };
    assert_eq!(says(5, &["d1", "d3", "d4"]), "Your 5 decks are here, 3 of them on Format.");
    assert_eq!(says(2, &[]), "Your 2 decks are here.");
    assert_eq!(says(2, &["d1", "d2"]), "Your 2 decks are here, all of them on Format.");
    assert_eq!((says(1, &["d1"]), says(1, &[])), ("Your deck is here, on Format.".into(), "Your deck is here.".into()));
    assert_eq!(says(0, &[]), "Your settings are here.");
}

/// The first start on the Kotlin app's data, what it says, and the way back as a person presses it, at a desk and on a phone.
#[test]
fn what_the_kotlin_app_left_is_kept_said_and_put_back_from_settings() {
    for (form, size, density) in [(Form::Desk, (1920, 1080), 1.0), (Form::Phone { tall: true }, (1080, 2400), 3.0)] {
        let dir = tempfile::tempdir().expect("a scratch folder");
        let file = |name: &str| dir.path().join(name);
        {
            let library =
                neue_store::open(&DataRoot::open_taken_at(dir.path()).expect("a made-up one")).expect("a database");
            for (id, name) in [("d1", "Lantern Parade"), ("d2", "Paper Boats")] {
                neue_store::decks::save(&library, id, name, &Deck::default(), None, "", 5).expect("a deck");
            }
        }
        std::fs::create_dir_all(file("duel/replays")).expect("made");
        std::fs::create_dir_all(file("backups")).expect("made");
        std::fs::write(file("duel/replays/broken.json"), b"{\"header\":{").expect("written");
        std::fs::write(file("backups/last-version.txt"), b"1.3.3").expect("written");

        let mut window = on_a_taken_folder(dir.path(), form, size, density);
        let words = note(&window);
        let new = "This is the new Neue. Your 2 decks are here. Everything as it was is kept too, in Settings \u{203a} Data & offline \u{203a} Backups & restore.";
        let unread = "One file could not be read and was left as it is, in duel.";
        assert_eq!(words, format!("{new} {unread}"));
        // The note of a crash at the same start stands beside it with its press, and takes the place of nothing (B1644).
        let crash = Note::new("It closed after an error.").with("Copy report", |_| ()).lasting(20_000).staying();
        window.hands.app.notes.beside(crash);
        assert_eq!(note(&window), format!("{new} {unread} It closed after an error."));
        assert!(window.hands.app.notes.said().is_some_and(Note::acts));

        neue_store::decks::save(
            window.hands.app.library.as_deref().expect("it"),
            "d1",
            "Changed",
            &Deck::default(),
            None,
            "",
            9,
        )
        .expect("changed");
        window.go(PageId::Settings);
        if form == Form::Desk {
            window.click("settings:family:3");
            window.click("settings:topic:11");
        } else {
            window.tap("settings:topics");
            window.tap("settings:family:3");
            window.tap("settings:topic:11");
        }
        window.settled();
        let row = |window: &Window| window.said().into_iter().find(|said| said.contains("Neue 1.3.3 left it"));
        assert!(row(&window).is_some_and(|said| said.contains("only if something is wrong")), "{:?}", window.said());
        let row_says = row(&window).expect("the row");
        assert_eq!(row_says.contains("you need only install it"), form == Form::Desk, "{row_says}");
        assert_eq!(row_says.contains("removing it deletes your decks"), form != Form::Desk, "{row_says}");
        window.click("settings:backup:before");
        assert!(window.said().iter().any(|said| said == "Put everything back as it was?"), "{:?}", window.said());
        window.click("before:cancel");
        assert!(row(&window).is_some_and(|said| said.contains("only if something is wrong")));
        window.click("settings:backup:before");
        window.click("before:yes");
        assert!(row(&window).is_some_and(|said| said.contains("the next time this Neue opens")));
        let first = row(&window).is_some_and(|said| said.contains("open this one once more first"));
        assert_eq!(first, form == Form::Desk, "an older one is installed over it on a computer alone");
        window.click("settings:backup:not-before");
        assert!(row(&window).is_some_and(|said| said.contains("only if something is wrong")));
        window.click("settings:backup:before");
        window.click("before:yes");
        drop(window);

        let window = on_a_taken_folder(dir.path(), form, size, density);
        let words = note(&window);
        assert!(
            words.starts_with("Your decks, settings and files are as Neue 1.3.3 left them, kept on ")
                && words.contains("backups/replaced"),
            "{words}"
        );
        let decks = neue_store::decks::all(window.hands.app.library.as_deref().expect("it")).expect("decks");
        let mut names: Vec<_> = decks.iter().map(|deck| deck.entry.name.as_str()).collect();
        names.sort_unstable();
        assert_eq!(names, ["Lantern Parade", "Paper Boats"]);
    }
}

/// B1193: Kotlin, this one, Kotlin, this one. The newest copy is of the second time, and may be the spoilt one: the person says which
/// goes back, and is told which did.
#[test]
fn of_two_copies_the_person_says_which_goes_back() {
    for (form, size, density) in [(Form::Desk, (1920, 1080), 1.0), (Form::Phone { tall: true }, (1080, 2400), 3.0)] {
        let dir = tempfile::tempdir().expect("a scratch folder");
        let last = |version: &str| {
            std::fs::create_dir_all(dir.path().join("backups")).expect("made");
            std::fs::write(dir.path().join("backups/last-version.txt"), version).expect("written");
        };
        let named = |name: &str| {
            let library =
                neue_store::open(&DataRoot::open_taken_at(dir.path()).expect("a made-up one")).expect("a database");
            neue_store::decks::save(&library, "d1", name, &Deck::default(), None, "", 5).expect("a deck");
        };
        named("Lantern Parade");
        last("1.3.3");
        drop(on_a_taken_folder(dir.path(), form, size, density));
        named("Spoilt");
        last("1.3.7");
        let mut window = on_a_taken_folder(dir.path(), form, size, density);
        window.go(PageId::Settings);
        if form == Form::Desk {
            window.click("settings:family:3");
        } else {
            window.tap("settings:topics");
            window.tap("settings:family:3");
        }
        window.click("settings:topic:11");
        window.settled();
        let says = |window: &Window, words: &str| window.said().iter().any(|said| said.contains(words));
        assert!(says(&window, "2 copies of everything are kept"), "{:?}", window.said());
        window.click("settings:backup:before");
        let rows: Vec<(String, String)> = window
            .hands
            .app
            .menu
            .as_ref()
            .expect("which")
            .rows
            .iter()
            .map(|r| (r.key.clone(), r.entry.label.clone()))
            .collect();
        assert_eq!(rows.len(), 2, "{rows:?}");
        assert!(rows[0].1.starts_with("Neue 1.3.7 \u{b7} ") && rows[1].1.starts_with("Neue 1.3.3 \u{b7} "), "{rows:?}");
        let does = window.hands.app.menu.take().expect("which").rows[1].does.clone().expect("a deed");
        does(&mut window.hands.app);
        window.settled();
        assert!(says(&window, "go back to how Neue 1.3.3 left them, kept on "), "{:?}", window.said());
        window.click("before:yes");
        assert!(says(&window, "Everything as Neue 1.3.3 left it, kept on "), "the row says which: {:?}", window.said());
        drop(window);

        let window = on_a_taken_folder(dir.path(), form, size, density);
        assert!(
            note(&window).starts_with("Your decks, settings and files are as Neue 1.3.3 left them, kept on "),
            "{}",
            note(&window)
        );
        let decks = neue_store::decks::all(window.hands.app.library.as_ref().expect("it")).expect("decks");
        assert_eq!(decks.iter().map(|d| d.entry.name.as_str()).collect::<Vec<_>>(), ["Lantern Parade"]);
    }
}

/// Two kept in one minute, by one version, are told apart by their seconds.
#[test]
fn two_copies_of_one_minute_do_not_read_the_same() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    drop(neue_store::open(&DataRoot::open_taken_at(dir.path()).expect("a made-up one")).expect("a database"));
    std::fs::create_dir_all(dir.path().join("backups")).expect("made");
    for _ in 0..2 {
        std::fs::write(dir.path().join("backups/last-version.txt"), "1.3.7").expect("written");
        drop(on_a_taken_folder(dir.path(), Form::Desk, (1920, 1080), 1.0));
    }
    let root = DataRoot::open_taken_at(dir.path()).expect("the same");
    for (place, at) in start::kept(&root).iter().zip([1_766_716_807, 1_766_716_841]) {
        let sums = std::fs::File::options().write(true).open(dir.path().join(place).join("sums.txt")).expect("it");
        sums.set_modified(std::time::UNIX_EPOCH + std::time::Duration::from_secs(at)).expect("set");
    }
    drop(root);
    let mut window = on_a_taken_folder(dir.path(), Form::Desk, (1920, 1080), 1.0);
    window.go(PageId::Settings);
    window.click("settings:family:3");
    window.click("settings:topic:11");
    window.click("settings:backup:before");
    let rows: Vec<String> =
        window.hands.app.menu.as_ref().expect("which").rows.iter().map(|r| r.entry.label.clone()).collect();
    assert_eq!(rows.len(), 2, "{rows:?}");
    assert!(rows[0].ends_with(":40:41") && rows[1].ends_with(":40:07"), "{rows:?}");
}

/// Shuts by turning every byte over, and opens nothing while it refuses: for now, or for good.
struct Refuses(Arc<Mutex<Option<bool>>>);

impl Seal for Refuses {
    fn shut(&self, plain: &[u8]) -> Result<Vec<u8>, String> {
        Ok(plain.iter().map(|b| !b).collect())
    }
    fn open(&self, kept: &[u8]) -> Result<Vec<u8>, String> {
        let refuses = self.0.lock().unwrap_or_else(PoisonError::into_inner).is_some();
        if refuses { Err("not opened".into()) } else { Ok(kept.iter().map(|b| !b).collect()) }
    }
    fn lost(&self, _: &[u8]) -> bool {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) == Some(true)
    }
}

/// Keys that cannot be read are said as the app opens, beside what the first start says; they are written over by nothing, and begun
/// anew only where they can never be opened, by the person's own press.
#[test]
fn saved_keys_that_cannot_be_read_are_said_and_begun_anew_by_a_press_alone() {
    for for_good in [false, true] {
        let dir = tempfile::tempdir().expect("a scratch folder");
        let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
        let refuses = Arc::new(Mutex::new(None));
        let secrets = Secrets::new(root.clone(), Some(Box::new(Refuses(Arc::clone(&refuses)))));
        secrets.put("sync:webdav", "made-up word").expect("kept");
        let mut w = Window::bare(Form::Desk, (1920, 1080), 1.0);
        assert!(!saved_keys::looked_at(&mut w.hands.app, &secrets) && w.hands.app.notes.said().is_none());

        *refuses.lock().expect("free") = Some(for_good);
        let kept = root.read("secrets/credentials.bin").expect("there");
        w.hands.app.notes.say(Note::new("This is the new Neue."));
        assert!(saved_keys::looked_at(&mut w.hands.app, &secrets));
        w.settled();
        let said = w.hands.app.notes.said().expect("said").words().to_string();
        assert!(said.starts_with("This is the new Neue. The keys saved on this device ") && !said.contains("made-up"));
        // What is said of the files a moment later does not take its place, nor its press.
        w.hands.app.notes.beside(Note::new("Two files could not be read."));
        w.settled();
        assert!(w.mentions(&said) && w.mentions("Two files could not be read."), "{:?}", w.said());
        assert_eq!(w.says("Begin anew"), for_good, "{:?}", w.said());
        assert!(secrets.put("another", "word").is_err());
        assert_eq!(root.read("secrets/credentials.bin").expect("there"), kept, "nothing is written over them");
        if for_good {
            w.click("shell:note");
            assert!(root.read("secrets/credentials.bin").is_err());
            *refuses.lock().expect("free") = None;
            secrets.put("sync:webdav", "another word").expect("asked for again, and kept");
            assert!(w.hands.app.notes.said().is_some_and(|note| note.words().contains("begun anew")));
        }
    }
}

/// The pool stood empty without a word before its cards came, as on a first run (B1015).
#[test]
fn a_pool_that_has_not_come_yet_says_so() {
    let mut window = desk();
    let cards = window.hands.app.builder.cards.cards().to_vec();
    let empty = || neue_core::search::card_index::CardIndex::build(Vec::new());
    window.hands.app.builder.renew_pool(empty());
    window.settled();
    assert!(window.says("No cards yet"), "{:?}", window.said());
    window.hands.app.syncing = true;
    window.settled();
    assert!(window.says("Fetching the cards") && !window.says("No cards yet"), "{:?}", window.said());
    window.hands.app.builder.renew_pool(neue_core::search::card_index::CardIndex::build(cards));
    window.settled();
    assert!(!window.says("Fetching the cards") && window.mentions("Search 60 cards"), "{:?}", window.said());
}

/// B1000: the backup of how things are makes eleven, and the oldest of them was let go of though it was the one going back.
#[test]
fn the_one_being_restored_is_never_let_go_of() {
    let mut window = desk();
    for i in 0..10 {
        window.keep("d1", &format!("State {i}"), &[0], None);
        backups::back_up(&mut window.hands.app);
        later(60_000);
    }
    let files = |window: &Window| kept(window).into_iter().map(|entry| entry.file).collect::<Vec<_>>();
    let ten = files(&window);
    backups::ask(&mut window.hands.app);
    window.settled();
    window.click("restore:9");
    assert_eq!(window.deck("d1").entry.name, "State 0");
    assert_eq!(files(&window)[1..], ten[..], "it is there still, and no other went in its place");
    // The next one made lets the oldest go again, as ever, and not the one that was put back.
    later(60_000);
    backups::back_up(&mut window.hands.app);
    assert_eq!((files(&window).len(), files(&window)[8..].to_vec()), (10, vec![ten[6].clone(), ten[9].clone()]));
}

/// B1000: a clock that was ahead gave the ten later names, so the new one was the oldest by its own and was let go of as it was
/// made; and whoever looks for the good one from the newest back lost the oldest, one a restore, before coming to it.
#[test]
fn a_backup_never_lets_go_of_itself_and_a_restore_of_none() {
    let mut window = desk();
    later(100_000_000_000);
    for _ in 0..10 {
        backups::back_up(&mut window.hands.app);
        later(60_000);
    }
    let files = |window: &Window| kept(window).into_iter().map(|entry| entry.file).collect::<Vec<_>>();
    let ten = files(&window);
    later(-100_000_000_000);
    for (i, reason) in ["Before restoring", "Before restoring_2", "Before restoring_3"].into_iter().enumerate() {
        backups::ask(&mut window.hands.app);
        window.settled();
        window.click(&format!("restore:{i}"));
        assert_eq!(files(&window)[..10], ten[..], "none is let go of");
        assert!(files(&window)[10..].iter().any(|file| file.ends_with(&format!(" {reason}.nmtbackup"))));
    }
    // The next one made brings them back to ten, and is one of them, as is the one last put back.
    backups::back_up(&mut window.hands.app);
    let left = files(&window);
    assert!(left.len() == 10 && left.contains(&ten[2]) && left[9].ends_with(" By hand.nmtbackup"), "{left:?}");
}

/// A zip of `entries`, as a backup is one.
fn zipped(entries: &[(&str, &str)]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let how = zip::write::SimpleFileOptions::default();
    for (name, text) in entries {
        zip.start_file(*name, how).expect("an entry");
        std::io::Write::write_all(&mut zip, text.as_bytes()).expect("its bytes");
    }
    zip.finish().expect("a zip").into_inner()
}

const MANIFEST: &str = r#"{"format":1,"version":"0.3.0","at":1760000000000,"reason":"By hand","decks":3}"#;

/// B1003: a deck of a shape this version does not read was left out, and the note told of the others alone.
#[test]
fn a_deck_that_is_not_put_back_is_said() {
    let good = r#"{"id":"g1","name":"Good","main":[900000001]}"#;
    let newer = r#"{"id":"n1","name":"Newer","main":[{"id":900000001,"art":2}]}"#;
    let said = |decks: &[(&str, &str)]| {
        let mut window = desk();
        backups::restore(
            &mut window.hands.app,
            "one.nmtbackup".into(),
            zipped(&[decks, &[("manifest.json", MANIFEST)]].concat()),
        );
        assert_eq!(window.deck("g1").entry.name, "Good");
        note(&window)
    };
    let one = said(&[("decks/n1.json", newer), ("decks/g1.json", good)]);
    assert_eq!(one, "Restored 1 decks from 9 Oct 2025, 08:53. One of its decks could not be read, and was left out");
    let two = said(&[("decks/n1.json", newer), ("decks/g1.json", good), ("decks/n2.json", "{}")]);
    assert_eq!(two, "Restored 1 decks from 9 Oct 2025, 08:53. 2 of its decks could not be read, and were left out");
}

/// B1001: a file the system does not take stopped a restore half-way, and what was in the way of one was never said.
#[test]
fn a_file_that_cannot_be_written_is_left_out_and_the_rest_comes_back() {
    let mut window = desk();
    let files = window.dir.path().join("data/world/w1/files");
    std::fs::create_dir_all(files.join("a.js")).expect("a folder where the file goes");
    std::fs::write(files.join("b"), "a file of this device").expect("a file where its folder goes");
    // No system takes a name this long.
    let long = format!("world/w1/files/{}.js", "d".repeat(300));
    let deck = r#"{"id":"g1","name":"After them","main":[900000001]}"#;
    let entries = [
        ("world/w1/files/a.js", "made up"),
        ("world/w1/files/b/c.js", "made up"),
        (long.as_str(), "made up"),
        ("world/w1/files/e.js", "kept"),
        ("decks/g1.json", deck),
        ("manifest.json", MANIFEST),
    ];
    backups::restore(&mut window.hands.app, "one.nmtbackup".into(), zipped(&entries));
    let clipped = format!("{}\u{2026}", "d".repeat(39));
    let left = format!("3 files could not be written, and were left out (a.js, c.js, {clipped})");
    assert_eq!(note(&window), format!("Restored 1 decks from 9 Oct 2025, 08:53. {left}"));
    assert_eq!(window.deck("g1").entry.name, "After them");
    assert_eq!(std::fs::read_to_string(files.join("e.js")).expect("the one after"), "kept");
    assert_eq!(std::fs::read_dir(&files).expect("listed").count(), 3, "nothing half-written stays");
}

/// A file cut short, or never one, is said in words, and nothing here is changed by it.
#[test]
fn a_damaged_backup_is_said_in_words() {
    let mut window = desk();
    window.keep("g1", "Here", &[0], None);
    let there = zipped(&[("decks/g1.json", r#"{"id":"g1","name":"There"}"#), ("manifest.json", MANIFEST)]);
    // The first entry's own bytes changed.
    let mut hurt = there.clone();
    hurt[43 + 5] ^= 0x55;
    for (bytes, said) in [
        (hurt, "The backup could not be restored: the file is damaged"),
        (there[..60].to_vec(), "The backup could not be restored: the file is damaged"),
        (b"not a zip".to_vec(), "That file is not a Neue Master Tool backup"),
    ] {
        backups::restore(&mut window.hands.app, "one.nmtbackup".into(), bytes);
        assert_eq!(note(&window), said);
        assert_eq!(window.deck("g1").entry.name, "Here");
        assert_eq!(kept(&window).len(), 0, "and none is made for it");
    }
}

/// IMPROVEMENTS 113: a damaged one says what is damaged and puts back the rest, once the person says so and not before.
#[test]
fn what_still_reads_of_a_damaged_backup_is_offered_and_put_back() {
    let deck = |id: &str, name: &str| format!(r#"{{"id":"{id}","name":"{name}","main":[900000001]}}"#);
    let (one, two) = (deck("g1", "There"), deck("g2", "Beside it"));
    let entries = [
        ("decks/g1.json", one.as_str()),
        ("decks/g2.json", two.as_str()),
        ("ai/MEMORY.md", "- kept"),
        ("manifest.json", MANIFEST),
    ];
    let whole = zipped(&entries);
    let place = |of: &[u8]| whole.windows(of.len()).position(|at| at == of).expect("it is there");
    let mut hurt = whole.clone();
    hurt[43 + 5] ^= 0x55;
    let mut window = desk();
    window.keep("g1", "Here", &[0], None);
    let restore = |window: &mut Window, bytes: &[u8]| {
        backups::restore(&mut window.hands.app, "one.nmtbackup".into(), bytes.to_vec());
        window.settled();
    };

    restore(&mut window, &hurt);
    let said = "One of its decks is damaged (\u{201c}Here\u{201d}). 1 of its 3 decks can be put back, with what else is in it. That takes the \
                place of what you have here of the same decks and files. What cannot be read is left out, and what you have \
                here of it stays. How things are now is backed up first.";
    assert!(window.mentions(said), "{:?}", window.said());
    window.click("hurt:cancel");
    assert!(window.kept().iter().all(|d| d.entry.id != "g2") && kept(&window).is_empty(), "nothing before the yes");

    restore(&mut window, &hurt);
    window.click("hurt:yes");
    assert_eq!(note(&window), "Restored 1 decks from 9 Oct 2025, 08:53. What could not be read of it was left out");
    assert_eq!((window.deck("g1").entry.name.as_str(), window.deck("g2").entry.name.as_str()), ("Here", "Beside it"));
    assert_eq!(kept(&window).len(), 1, "of how things were");

    // Cut short, it does not say when it was made, nor what else was in it.
    let mut window = desk();
    restore(&mut window, &whole[..place(b"ai/MEMORY.md") + 14]);
    assert!(
        window.mentions(
            "It can be read only part of the way, so nobody can say what else was in it. Its 2 decks can be put back"
        ),
        "{:?}",
        window.said()
    );
    window.click("hurt:yes");
    assert_eq!(note(&window), "Restored 2 decks from the backup. What could not be read of it was left out");
    assert_eq!(window.deck("g1").entry.name, "There");
}

/// While the person is asked about a damaged one nothing is put back, so Auto save goes on; and what stands unsaved in the open deck is
/// saved before the rest goes over it, as with a whole one.
#[test]
fn an_edit_beside_the_question_of_a_damaged_backup_is_neither_held_up_nor_lost() {
    let two = r#"{"id":"g2","name":"There","main":[900000001]}"#;
    let mut hurt = zipped(&[("decks/g1.json", r#"{"id":"g1"}"#), ("decks/g2.json", two), ("manifest.json", MANIFEST)]);
    hurt[43 + 5] ^= 0x55;
    for yes in [false, true] {
        let mut window = desk();
        window.keep("g2", "Marsh Choir", &[4, 5, 6], None);
        neue_pages::library::load(&mut window.hands.app, "g2");
        backups::restore(&mut window.hands.app, "one.nmtbackup".into(), hurt.clone());
        window.settled();
        let app = &mut window.hands.app;
        assert!(app.dialog_open());
        assert_eq!((backups::restoring(app), backups::working(app)), (false, None), "nothing is under way yet");
        app.builder.deck.main.pop();
        app.builder.dirty = true;
        window.click(if yes { "hurt:yes" } else { "hurt:cancel" });
        let builder = &window.hands.app.builder;
        let stands = (builder.name.as_str(), builder.deck.main.len(), builder.dirty);
        assert_eq!(stands, if yes { ("There", 1, false) } else { ("Marsh Choir", 2, true) });
        assert!(!backups::restoring(&window.hands.app));
        assert_eq!(window.deck("g2").entry.name, stands.0);
        let held = kept(&window);
        assert_eq!(held.len(), usize::from(yes));
        // The edit is in the backup of how things were: it is nowhere else once the rest is over it.
        for entry in held {
            let root = window.hands.app.folder.clone().expect("a folder");
            let bytes = root.read(&format!("backups/{}", entry.file)).expect("its bytes");
            let backup = neue_store::backup::read(&bytes).expect("it reads");
            let (_, g2) = backup.entries().find(|(name, _)| *name == "decks/g2.json").expect("the deck");
            let g2: serde_json::Value = serde_json::from_slice(g2).expect("a deck");
            assert_eq!((g2["name"].as_str(), g2["main"].as_array().map(Vec::len)), (Some("Marsh Choir"), Some(2)));
        }
    }
}

/// A table opened to another device while the question of a damaged backup stands is left first, as with a whole one.
#[test]
fn the_rest_of_a_damaged_backup_waits_for_an_open_table_to_be_left() {
    let two = r#"{"id":"g2","name":"There","main":[900000001]}"#;
    let mut hurt = zipped(&[("decks/g1.json", r#"{"id":"g1"}"#), ("decks/g2.json", two), ("manifest.json", MANIFEST)]);
    hurt[43 + 5] ^= 0x55;
    let mut window = desk();
    window.keep("g2", "Marsh Choir", &[4, 5, 6], None);
    backups::restore(&mut window.hands.app, "one.nmtbackup".into(), hurt);
    window.settled();
    window.hands.app.with(|duels: &mut Duels, _| duels.net.role = Some(neue_pages::pages::duel::net::Role::Host));
    window.click("hurt:yes");
    assert!(note(&window).starts_with("Leave the table first: "), "{}", note(&window));
    assert_eq!((window.deck("g2").entry.name.as_str(), kept(&window).len()), ("Marsh Choir", 0));
}

/// B1004: a backup whose list of entries was cut off at its end is read entry by entry, as Kotlin reads every one.
#[test]
fn a_backup_whose_list_does_not_read_comes_back_whole() {
    let mut window = desk();
    let deck = r#"{"id":"g1","name":"There","main":[900000001]}"#;
    let whole = zipped(&[("decks/g1.json", deck), ("ai/MEMORY.md", "- kept"), ("manifest.json", MANIFEST)]);
    let list = whole.windows(4).position(|at| at == b"PK\x01\x02").expect("its list");
    backups::restore(&mut window.hands.app, "one.nmtbackup".into(), whole[..list + 20].to_vec());
    assert_eq!(note(&window), "Restored 1 decks from 9 Oct 2025, 08:53");
    assert_eq!(window.deck("g1").entry.name, "There");
}

/// B1070: the newest was dated ahead of the clock, and none was made weekly until that day came.
#[test]
fn the_weekly_one_is_made_whatever_is_dated_ahead() {
    let mut window = desk();
    later(90 * DAY);
    backups::back_up(&mut window.hands.app);
    later(-90 * DAY);
    opened(&mut window, "0.4.0");
    assert_eq!(reasons(&window), ["By hand", "Before 0.4.0"]);
    later(8 * DAY);
    opened(&mut window, "0.4.0");
    assert_eq!(reasons(&window), ["By hand", "Weekly", "Before 0.4.0"]);
    // And not at every opening from then on.
    later(DAY);
    opened(&mut window, "0.4.0");
    assert_eq!(kept(&window).len(), 3);
}

/// B1000: which was last put back is written down, so the weekly one does not let go of it when the app opens again.
#[test]
fn the_one_put_back_is_kept_when_the_app_opens_again() {
    let mut window = desk();
    opened(&mut window, "0.4.0");
    let root = window.hands.app.folder.clone().expect("a folder");
    let oldest = kept(&window)[0].file.clone();
    backups::ask(&mut window.hands.app);
    window.settled();
    window.click("restore:0");
    let last = "backups/last-restored.txt";
    assert_eq!(root.read(last).expect("written down"), oldest.as_bytes());
    // As another start finds it: this one was put back before, and nothing since.
    for _ in 0..9 {
        later(60_000);
        backups::back_up(&mut window.hands.app);
    }
    let mut next = Window::bare(Form::Desk, (1920, 1080), 1.0);
    backups::at_once(&mut next.hands.app, now);
    let there = next.hands.app.folder.clone().expect("a folder");
    next.keep("d1", "Lantern Parade", &[0], None);
    there.create_dir("backups").expect("made");
    for file in root.files("backups").expect("listed") {
        there.write(&file, &root.read(&file).expect("read")).expect("written");
    }
    later(8 * DAY);
    opened(&mut next, "0.4.0");
    let files: Vec<String> = kept(&next).into_iter().map(|entry| entry.file).collect();
    assert_eq!((files.len(), files[0].ends_with(" Weekly.nmtbackup")), (10, true));
    assert_eq!(files.last(), Some(&oldest));
}

/// B1126: what the disk had refused of a World's desktop as a restore began was written over the one put back, once it took it.
#[test]
fn a_desktop_that_was_refused_is_not_written_over_the_one_put_back() {
    use neue_core::world::desk::app_ref::AppRef;
    use neue_pages::world::Worlds;
    thread_local! {
        static IN_THE_WAY: std::cell::RefCell<Option<std::path::PathBuf>> = const { std::cell::RefCell::new(None) };
    }
    // The first thing a restore does after the window's own is a backup, which asks the time: the disk takes files again then.
    let clears = || {
        if let Some(at) = IN_THE_WAY.take() {
            std::fs::remove_dir(at).expect("out of the way");
        }
        FIRST
    };
    let mut window = Window::bare(Form::Desk, (1920, 1080), 1.0);
    window.hands.app.version = "0.4.0".into();
    backups::at_once(&mut window.hands.app, clears);
    let on = |window: &mut Window, key: &str| {
        let app = AppRef::parse(key).expect("an app");
        window.hands.app.with(|w: &mut Worlds, _| w.desk.open(&app));
    };
    let world = window.hands.app.with(|w: &mut Worlds, app| {
        w.create(app, "Lamps", None, "user");
        w.open.as_ref().expect("a world").id.clone()
    });
    on(&mut window, "files");
    let at = format!("world/{world}/desk.json");
    let place = window.dir.path().join("data").join(&at);
    window.hands.app.with(|w: &mut Worlds, _| assert!(w.desk.flush()));
    let kept = std::fs::read_to_string(&place).expect("a desk");
    on(&mut window, "terminal");
    std::fs::remove_file(&place).expect("gone");
    std::fs::create_dir(&place).expect("in the way");
    IN_THE_WAY.set(Some(place.clone()));
    let entries = zipped(&[(at.as_str(), kept.as_str()), ("manifest.json", MANIFEST)]);
    // Of a damaged file nothing is put back, and what is on the desk is owed still.
    backups::restore(&mut window.hands.app, "half.nmtbackup".into(), entries[..entries.len() / 2].to_vec());
    assert!(!note(&window).starts_with("Restored "), "{}", note(&window));
    assert!(place.is_dir() && neue_pages::world::owes(&window.hands.app), "refused, and not let go of");
    backups::restore(&mut window.hands.app, "one.nmtbackup".into(), entries);
    assert!(note(&window).starts_with("Restored "), "{}", note(&window));
    let open = window
        .hands
        .app
        .with(|w: &mut Worlds, _| w.desk.desk.windows.iter().map(|w| w.app.clone()).collect::<Vec<_>>());
    assert_eq!(open, ["files"]);
    window.hands.app.with(|w: &mut Worlds, _| w.desk.flush());
    assert!(!std::fs::read_to_string(&place).expect("a desk").contains("terminal"));
}
