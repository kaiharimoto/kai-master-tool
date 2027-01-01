//! What a small mistake in the backups' own code would change and no window's test saw: what goes into one that the library has not
//! got yet, what a restore reads again once it is through, and the words for what does not happen on a sound disk.

use std::io::{Cursor, Write as _};

use neue_core::model::deck::Deck;
use neue_core::present::present_model::{Presentation, Slide};
use neue_core::stored::generated::{AiConnection, PrepEvent};
use neue_core::world::desk::app_ref::AppRef;
use neue_store::adopt;
use neue_store::start;
use present::holder::Presentations;

use super::*;

const NOW: i64 = 1_797_893_759_000;
const MINUTE: i64 = 60_000;

/// An app over a folder of its own, whose backups are made as they are asked for.
struct One {
    _dir: tempfile::TempDir,
    root: DataRoot,
    app: App,
}

fn one() -> One {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    let mut app = crate::sync::app_in(&root);
    app.version = "0.4.0".into();
    app.zone = |_| 0;
    at_once(&mut app, || NOW);
    One { _dir: dir, root, app }
}

impl One {
    fn library(&self) -> &neue_store::Database {
        self.app.library.as_deref().expect("a library")
    }

    fn deck(&self, id: &str, name: &str) {
        decks::save(self.library(), id, name, &Deck::default(), None, "", 5).expect("a deck");
    }

    /// The bytes of the newest backup in the folder.
    fn newest(&self) -> Vec<u8> {
        let name = files(&self.root).into_iter().next().expect("a backup");
        self.root.read(&format!("{DIR}/{name}")).expect("its bytes")
    }

    fn backed_up(&mut self) -> Backup {
        back_up(&mut self.app);
        assert_eq!(self.said(), "Backed up");
        store::read(&self.newest()).expect("it reads")
    }

    fn said(&self) -> String {
        self.app.notes.said().map(|note| note.words().to_string()).unwrap_or_default()
    }

    /// The library takes nothing more, as on a disk that went away for writing.
    fn refuses(&self) {
        self.library().execute_batch("PRAGMA query_only = 1").expect("held");
    }
}

/// `entries` and what they say of themselves, as a backup's file.
fn zipped(entries: &[(&str, &str)]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    let how = zip::write::SimpleFileOptions::default();
    let manifest = r#"{"format":1,"version":"0.3.0","at":1760000000000,"reason":"By hand"}"#;
    for (name, text) in entries.iter().chain(&[("manifest.json", manifest)]) {
        zip.start_file(*name, how).expect("an entry");
        zip.write_all(text.as_bytes()).expect("its bytes");
    }
    zip.finish().expect("a zip").into_inner()
}

fn words_of(backup: &Backup, entry: &str) -> String {
    String::from_utf8(backup.get(entry).unwrap_or_else(|| panic!("{entry} is in it")).to_vec()).expect("words")
}

/// An event called `name`, typed and not written yet.
fn types_an_event(app: &mut App, name: &str) {
    let event = PrepEvent {
        id: "e".into(),
        name: name.into(),
        ..neue_core::kotlinx::constant(r#"{"id":"e","name":"","date":""}"#)
    };
    app.with(|prep: &mut prep::Prep, app| {
        let next = prep.doc().put(event);
        prep.commit(app, next, true);
    });
}

fn events(app: &App) -> Vec<String> {
    app.held::<prep::Prep>().map(|prep| prep.doc().events.iter().map(|e| e.name.clone()).collect()).unwrap_or_default()
}

#[test]
fn what_is_not_written_yet_is_written_and_goes_into_the_backup() {
    let mut one = one();
    let app = &mut one.app;
    types_an_event(app, "Lake Cup");
    let web = app.with(|webs: &mut Webs, app| webs.create(app, "Spring"));
    app.with(|webs: &mut Webs, app| webs.rename(app, &web, "Dune"));
    app.with(|worlds: &mut Worlds, app| {
        assert!(worlds.create(app, "Lamps", None, "user"));
        assert!(worlds.desk.flush());
        worlds.desk.open(&AppRef::parse("terminal").expect("an app"));
    });
    let world = app.with(|worlds: &mut Worlds, _| worlds.open.as_ref().expect("a world").id.clone());
    app.with(|present: &mut Presentations, _| {
        present.create(Presentation { slides: vec![Slide::new("s")], ..Presentation::new("p", "A talk") });
    });
    assert!(webs::owed(app) && prep::owed(app) && world::owes(app));
    let backup = one.backed_up();
    assert!(words_of(&backup, rules::PREP).contains("Lake Cup"));
    assert!(words_of(&backup, rules::WEBS).contains("Dune"));
    assert!(words_of(&backup, &format!("world/{world}/desk.json")).contains("terminal"));
    assert!(words_of(&backup, "present/p.json").contains("A talk"));
    // And it is in its place here, not in the backup alone.
    assert!(!webs::owed(&one.app) && !prep::owed(&one.app) && !world::owes(&one.app));
    assert_eq!(prefs::webs(one.library()).expect("read").value.webs[0].name, "Dune");
    assert_eq!(prefs::prep(one.library()).expect("read").value.events[0].name, "Lake Cup");
}

/// A move of the duel the disk refused is tried once more as a backup is made, so that the backup has it.
#[test]
fn a_move_that_was_refused_goes_into_the_backup() {
    let mut one = one();
    let place = one.root.file_path("duel/current.json").expect("inside");
    // The table is there before what stands in its way: one that could not be read is never written over.
    one.app.with(|duels: &mut Duels, _| assert!(duels.game.is_none()));
    std::fs::create_dir_all(place.join("in the way")).expect("in the way");
    let header = neue_core::duel::log::DuelHeader { id: "then".into(), ..Default::default() };
    one.app.with(|duels: &mut Duels, app| {
        duels.start(app, &header);
        assert!(!duels.close(), "refused");
    });
    std::fs::remove_dir_all(&place).expect("out of the way");
    assert!(words_of(&one.backed_up(), "duel/current.json").contains("then"));
}

/// The window has them and the library does not take them: the backup says what the person sees.
#[test]
fn what_the_library_does_not_take_goes_into_the_backup_as_the_window_has_it() {
    let mut one = one();
    let app = &mut one.app;
    types_an_event(app, "Lake Cup");
    let web = app.with(|webs: &mut Webs, app| webs.create(app, "Spring"));
    app.with(|webs: &mut Webs, app| webs.rename(app, &web, "Dune"));
    let ours = |app: &App| (app.settings().scale.to_bits(), app.builder.format, app.builder.prefs.search_effects);
    let was = ours(app);
    one.refuses();
    let app = &mut one.app;
    app.update_settings(|settings| settings.scale = 1.25);
    (app.builder.format, app.builder.prefs.search_effects) = (Format::Ocg, !app.builder.prefs.search_effects);
    let shown = ours(app);
    assert!(shown.0 != was.0 && shown.1 != was.1 && shown.2 != was.2);
    back_up(&mut one.app);
    let backup = store::read(&one.newest()).expect("it reads");
    assert!(words_of(&backup, rules::PREP).contains("Lake Cup"));
    assert!(words_of(&backup, rules::WEBS).contains("Dune"));
    let settings = documents::neue_ui(Some(&words_of(&backup, rules::NEUE_UI))).value;
    let classic = documents::classic_ui(Some(&words_of(&backup, rules::CLASSIC_UI))).value;
    assert_eq!((settings.scale.to_bits(), classic.format, classic.search_effects), shown);
    assert_eq!(prefs::webs(one.library()).expect("read").value.webs[0].name, "Spring", "it was refused");
}

/// Webs and events this version does not read are shown as none. A backup holds them as they are stored, not the nothing that is shown.
#[test]
fn what_this_version_does_not_read_goes_into_the_backup_as_it_is_stored() {
    let mut one = one();
    let stored = [(documents::WEBS, rules::WEBS, r#"{"webs":7}"#), (documents::PREP, rules::PREP, r#"{"events":7}"#)];
    for (key, _, text) in stored {
        prefs::upsert(one.library(), key, text).expect("written");
    }
    one.app.with(|webs: &mut Webs, app| *webs = Webs::make(app));
    one.app.with(|prep: &mut prep::Prep, app| *prep = prep::Prep::make(app));
    assert!(events(&one.app).is_empty());
    let backup = one.backed_up();
    for (_, entry, text) in stored {
        assert_eq!(words_of(&backup, entry), text);
    }
}

#[test]
fn everything_shown_is_read_again_once_a_backup_is_put_back() {
    let mut one = one();
    one.deck("d1", "Lantern Parade");
    types_an_event(&mut one.app, "Lake Cup");
    one.root.create_dir("custom-art/900000001").expect("made");
    one.root.write("custom-art/900000001/a.png", b"made up").expect("written");
    back_up(&mut one.app);
    let bytes = one.newest();
    one.deck("d1", "Marsh Choir");
    types_an_event(&mut one.app, "Changed since");
    one.root.remove_file("custom-art/900000001/a.png").expect("gone");
    let app = &mut one.app;
    own_art::reread(app);
    webs::reread(app);
    assert!(own_art::files(app).is_empty());
    app.update_settings(|settings| settings.scale = 1.25);
    assert!(app.unsaved());

    restore(app, "one.nmtbackup".into(), bytes);
    assert!(one.said().starts_with("Restored 1 deck from "), "{}", one.said());
    let app = &mut one.app;
    assert_eq!(events(app), ["Lake Cup"]);
    assert_eq!(
        app.held::<Webs>().and_then(|webs| webs.deck("d1")).map(|d| d.entry.name.as_str()),
        Some("Lantern Parade")
    );
    assert_eq!(own_art::files(app).values().map(Vec::len).collect::<Vec<_>>(), [1]);
    assert!(!app.unsaved(), "what was owed of the settings is not written over those put back");
    assert_eq!((settling(app), restoring(app), working(app)), (false, false, None));
    assert!(one.root.read(HALF).is_err());
    // What is made in Present from now on is written again.
    one.app.with(|present: &mut Presentations, _| {
        present.create(Presentation { slides: vec![Slide::new("s")], ..Presentation::new("p", "After it") });
        present.flush_now();
    });
    assert!(one.root.read("present/p.json").is_ok());
}

/// Until the window has heard of them, an app that closes is not to write what it holds of the settings over the restored ones; and where
/// it closes before that, the next start does not say that a restore was cut off.
#[test]
fn a_window_that_closes_before_it_hears_of_the_settings_leaves_them_as_they_were_put_back() {
    // So many words that the window is done with its part before the library is with its own.
    let webs =
        format!(r#"{{"webs":[{{"id":"w","name":"Spring","notes":"{}","entries":[]}}]}}"#, "a line ".repeat(400_000));
    let backup = store::read(&zipped(&[(rules::WEBS, &webs), (rules::NEUE_UI, r#"{"scale":1.5}"#)])).expect("it reads");
    let closes_before = || {
        let mut one = one();
        one.app.library.as_mut().expect("a library").goes_away(|| ());
        one.app.update_settings(|settings| settings.scale = 1.25);
        one.root.create_dir(DIR).expect("made");
        one.root.write(HALF, b"one.nmtbackup").expect("written");
        one.app.with(|backups: &mut Backups, _| {
            backups.at_once = false;
            backups.told.0.send(Told::Restored(Box::new(backup.clone()), "Restored".into())).expect("told");
        });
        follow(&mut one.app);
        if !one.said().is_empty() {
            return false;
        }
        assert!(settling(&one.app));
        one.app.library.as_ref().expect("a library").settle();
        assert!(one.root.read(HALF).is_err(), "they are in");
        assert!((prefs::neue_ui(one.library()).expect("read").value.scale - 1.5).abs() < f32::EPSILON);
        follow(&mut one.app);
        assert!(!settling(&one.app) && one.said() == "Restored");
        true
    };
    assert!((0..20).any(|_| closes_before()), "the window always waited for it");
}

/// The settings of a backup that do not read, each by what a person calls it.
#[test]
fn what_of_the_settings_does_not_read_is_said() {
    for (entries, left) in [
        (&[(rules::NEUE_UI, "7"), (rules::CLASSIC_UI, "7")][..], "settings"),
        (&[(rules::CLASSIC_UI, "7")][..], "settings"),
        (&[(rules::WEBS, "7")][..], "webs"),
        (&[(rules::PREP, r#"{"events":7}"#)][..], "events and games"),
        (&[(rules::WEBS, "7"), (rules::PREP, r#"{"events":7}"#)][..], "events and games and webs"),
    ] {
        let mut one = one();
        types_an_event(&mut one.app, "Lake Cup");
        restore(&mut one.app, "one.nmtbackup".into(), zipped(entries));
        let said = format!(
            "Restored 0 decks from 9 Oct 2025, 08:53. Its {left} could not be read, so yours stay as they were"
        );
        assert_eq!(one.said(), said);
        assert_eq!(events(&one.app), ["Lake Cup"]);
    }
    assert_eq!(in_words("ai/MEMORY.md"), None);
}

/// The decks came back and the settings did not: it is said which, and why where it is the room.
#[test]
fn settings_that_cannot_be_put_in_place_are_said() {
    let notes = "a made-up line of notes ".repeat(20_000);
    let webs = format!(r#"{{"webs":[{{"id":"w","name":"Spring","notes":"{notes}","entries":[]}}]}}"#);
    let deck = r#"{"id":"g1","name":"There","main":[900000001]}"#;
    let bytes = zipped(&[("decks/g1.json", deck), (rules::WEBS, &webs)]);
    for (full, why) in [
        (true, "The disk is full, so its settings did not all come back"),
        (false, "Its settings could not all be put in place"),
    ] {
        let mut one = one();
        if full {
            // The window's own may grow no more; the thread's has room for the decks.
            let pages: i64 = one.library().query_row("PRAGMA page_count", [], |row| row.get(0)).expect("counted");
            let held = format!("PRAGMA max_page_count = {}", pages + 8);
            one.library().query_row(&held, [], |_| Ok(())).expect("held");
        } else {
            one.refuses();
        }
        restore(&mut one.app, "one.nmtbackup".into(), bytes.clone());
        assert_eq!(one.said(), format!("Restored 1 deck from 9 Oct 2025, 08:53. {why}"));
        assert!(decks::by_id(one.library(), "g1").expect("read").is_some());
        assert!(one.app.held::<Webs>().is_some_and(|webs| webs.library().webs.is_empty()));
        assert!(!settling(&one.app) && !restoring(&one.app));
        assert!(one.root.read(HALF).is_err(), "it was said, and the next start says nothing of it");
    }
}

#[test]
fn a_backup_made_where_ai_was_connected_says_that_it_is_to_be_connected_again() {
    let connected = |app: &mut App| {
        app.update_settings(|settings| {
            settings.ai.connections = vec![AiConnection {
                id: "c".into(),
                provider: "anthropic".into(),
                ..neue_core::kotlinx::constant(r#"{"id":"c","provider":"anthropic"}"#)
            }];
        });
    };
    let mut there = one();
    connected(&mut there.app);
    back_up(&mut there.app);
    let bytes = there.newest();
    for here in [false, true] {
        let mut one = one();
        if here {
            connected(&mut one.app);
        }
        restore(&mut one.app, "one.nmtbackup".into(), bytes.clone());
        assert!(one.said().starts_with("Restored 0 decks"), "{}", one.said());
        assert_eq!(one.said().ends_with(&format!(". {CONNECT}")), !here, "{}", one.said());
    }
}

/// Somebody with no deck yet and much that Ai knows of them is somebody with data.
#[test]
fn what_ai_remembers_alone_is_worth_a_backup() {
    for (memory, made) in [(false, 0), (true, 1)] {
        let mut one = one();
        if memory {
            one.root.create_dir("ai").expect("made");
            one.root.write("ai/MEMORY.md", b"- plays on Fridays").expect("written");
        }
        opened(&mut one.app);
        assert_eq!(files(&one.root).len(), made);
    }
}

#[test]
fn one_made_this_very_moment_is_this_weeks() {
    let mut one = one();
    one.deck("d1", "Lantern Parade");
    opened(&mut one.app);
    assert_eq!(files(&one.root).len(), 1);
    opened(&mut one.app);
    assert_eq!(files(&one.root).len(), 1, "{:?}", files(&one.root));
}

/// Another computer's folder is opened: the duel on this table stays on it, and without one the duel left in play there is on it.
#[test]
fn another_librarys_duel_comes_to_an_empty_table_alone() {
    let header = |id: &str| neue_core::duel::log::DuelHeader { id: id.into(), ..Default::default() };
    for (plays, on_it) in [(false, "theirs"), (true, "ours")] {
        let mut theirs = one();
        theirs.app.with(|duels: &mut Duels, app| {
            duels.start(app, &header("theirs"));
            assert!(duels.close());
        });
        let left = theirs.root.read("duel/current.json").expect("there");
        let mut one = one();
        one.app.with(|duels: &mut Duels, app| {
            if plays {
                duels.start(app, &header("ours"));
                assert!(duels.close());
            }
        });
        one.root.create_dir("duel").expect("made");
        one.root.write("duel/current.json", &left).expect("written");
        another_library(&mut one.app);
        let game = one.app.held::<Duels>().and_then(|duels| duels.game.as_ref()).map(|game| game.header.id.clone());
        assert_eq!(game.as_deref(), Some(on_it));
    }
}

/// A file's name and the words for a backup are by the clock on the person's wall.
#[test]
fn when_one_was_made_is_by_the_persons_own_clock() {
    const AHEAD: i64 = 90 * MINUTE;
    // 31 December 2026, 23:00 UTC.
    let at = 1_798_758_000_000;
    assert_eq!(stamp(at, 0), "2026-12-31 2300");
    assert_eq!(stamp(at, AHEAD), "2027-01-01 0030");
    assert_eq!(stamp(at, -AHEAD), "2026-12-31 2130");
    assert_eq!((stamp(at + 59_999, 0), stamp(at + MINUTE, 0)), ("2026-12-31 2300".into(), "2026-12-31 2301".into()));
    assert_eq!(date(at, |_| AHEAD, at), "1 Jan, 00:30");
    assert_eq!(date(at, |_| -AHEAD, at), "31 Dec, 21:30");
}

/// What still reads of a damaged backup, of `decks` that do, `said` to have been so many.
fn rest(damaged: &[&str], decks: usize, said: i32) -> Rest {
    let names: Vec<String> = (0..decks).map(|n| format!("decks/k{n}.json")).collect();
    let texts: Vec<String> = (0..decks).map(|n| format!(r#"{{"id":"k{n}","name":"Kept","main":[]}}"#)).collect();
    let entries: Vec<(&str, &str)> = names.iter().map(String::as_str).zip(texts.iter().map(String::as_str)).collect();
    let mut backup = store::read(&zipped(&entries)).expect("it reads");
    backup.manifest.decks = said;
    Rest { backup, damaged: damaged.iter().map(ToString::to_string).collect(), campaigns: 0, courses: 0, cut: false }
}

#[test]
fn what_is_damaged_is_said_by_its_kind_and_its_name() {
    const AFTER: &str = " That takes the place of what you have here of the same decks and files. What cannot be read is left out, and \
                         what you have here of it stays. How things are now is backed up first.";
    let known: HashMap<String, String> = ["Ash", "Birch", "Cedar", "Dune"]
        .iter()
        .enumerate()
        .map(|(n, name)| (format!("d{n}"), (*name).into()))
        .collect();
    let says = |rest: &Rest| {
        let said = hurt_words(rest, &known);
        said.strip_suffix(AFTER).unwrap_or_else(|| panic!("{said}")).to_string()
    };
    let deck = |n: usize| format!("decks/d{n}.json");
    let (one, two, three, four) = (deck(0), deck(1), deck(2), deck(3));
    let (ash, birch, cedar) = ("\u{201c}Ash\u{201d}", "\u{201c}Birch\u{201d}", "\u{201c}Cedar\u{201d}");
    for (damaged, of_it) in [
        (vec!["decks/x.json"], "One of its decks is damaged.".to_string()),
        (vec![&*one], format!("One of its decks is damaged ({ash}).")),
        (vec![&*one, "decks/x.json"], format!("2 of its decks are damaged ({ash} among them).")),
        (vec![&*one, &*two, &*three], format!("3 of its decks are damaged ({ash}, {birch}, {cedar}).")),
        (
            vec![&*one, &*two, &*three, &*four],
            format!("4 of its decks are damaged ({ash}, {birch}, {cedar} among them)."),
        ),
        (
            vec![rules::WEBS, rules::NEUE_UI, rules::PREP, rules::CLASSIC_UI],
            "Its events and games and settings and webs are damaged.".into(),
        ),
        (vec!["ai/MEMORY.md"], "One of its files is damaged (MEMORY.md).".into()),
        (vec!["ai/MEMORY.md", "present/p.json"], "2 of its files are damaged (MEMORY.md, p.json).".into()),
        (vec![], "Some of it is damaged.".into()),
    ] {
        assert_eq!(says(&rest(&damaged, 0, 9)), format!("{of_it} What else is in it can be put back."));
    }
    for (decks, all, what) in [
        (1, 1, "One deck can be put back, with what else is in it."),
        (1, 4, "1 of its 4 decks can be put back, with what else is in it."),
        (3, 3, "Its 3 decks can be put back, with what else is in it."),
        (3, 4, "3 of its 4 decks can be put back, with what else is in it."),
    ] {
        assert_eq!(says(&rest(&[], decks, all)), format!("Some of it is damaged. {what}"));
    }
    let whole = |campaigns, courses| says(&Rest { campaigns, courses, ..rest(&[], 0, 0) });
    for (campaigns, courses, what) in [
        (1, 0, "a Heavy Swarm campaign"),
        (2, 0, "2 Heavy Swarm campaigns"),
        (0, 1, "a course study"),
        (3, 2, "3 Heavy Swarm campaigns and 2 course studies"),
    ] {
        let said =
            format!("Not all of {what} can be read, so none of it is put back. What else is in it can be put back.");
        assert_eq!(whole(campaigns, courses), said);
    }
}

#[test]
fn three_names_are_said_and_more_are_counted() {
    assert_eq!(names(&["ai/1", "ai/2", "ai/3"]), "1, 2, 3");
    assert_eq!(names(&["ai/1", "ai/2", "ai/3", "ai/4"]), "1, 2, 3 and 1 more");
    let forty = "a".repeat(40);
    assert_eq!(names(&[&format!("ai/{forty}")]), forty);
    let three = ". 3 files were left out, each differing from one here only in capitals: ai/a, ai/b, ai/c";
    assert_eq!(same(&["ai/a", "ai/b", "ai/c"]), three);
}

#[test]
fn why_what_was_kept_is_not_put_back_is_said_in_words() {
    for (why, said) in [
        (Stops::Damaged("made up".into()), "the kept copy is damaged. A backup may hold what you need."),
        (Stops::Newer(99), "the kept copy is damaged. A backup may hold what you need."),
        (Stops::Nothing, "the kept copy is not there."),
        (Stops::Io("a file is in use".into()), "a file is in use."),
    ] {
        assert_eq!(why_not(&why), said);
    }
    let unread = [("ai".to_string(), 1), ("present".to_string(), 2)];
    assert_eq!(unread_words(&unread[..1]), "One file could not be read and was left as it is, in ai");
    assert_eq!(unread_words(&unread), "3 files could not be read and were left as they are, in ai, present");
}

/// Two copies of one version in one minute are told apart by their seconds, and no others are.
#[test]
fn a_kept_copy_is_said_by_its_version_and_its_moment() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    drop(neue_store::open(&DataRoot::open_taken_at(dir.path()).expect("a made-up one")).expect("a database"));
    let root = DataRoot::open_taken_at(dir.path()).expect("the same");
    let mut app = crate::sync::app_in(&root);
    app.folder = Some(root.clone());
    app.zone = |_| 0;
    at_once(&mut app, || NOW);
    let keeps = |name: &str, at: i64| {
        let place = format!("backups/before-{name}");
        root.create_dir(&place).expect("made");
        let sums = root.file_path(&format!("{place}/sums.txt")).expect("inside");
        let file = std::fs::File::create(sums).expect("written");
        let at = UNIX_EPOCH + std::time::Duration::from_millis(u64::try_from(at).expect("after 1970"));
        file.set_modified(at).expect("its time");
        place
    };
    let minute = NOW.div_euclid(MINUTE) * MINUTE;
    let (first, another) = (keeps("1.3.7-1", minute + 7_999), keeps("1.3.9-1", minute + 8_000));
    let alone = |place: &str| kept_of(&app, &root, place);
    assert_eq!(alone(&first), ("Neue 1.3.7".into(), "21 Dec, 22:55".into()), "another version's is no other of it");
    let after = keeps("1.3.7-2", minute + MINUTE);
    assert_eq!((alone(&first).1, alone(&after).1), ("21 Dec, 22:55".into(), "21 Dec, 22:56".into()));
    let beside = keeps("1.3.7-3", minute + 41_000);
    assert_eq!((alone(&first).1, alone(&beside).1), ("21 Dec, 22:55:07".into(), "21 Dec, 22:55:41".into()));
    assert_eq!(alone(&another).1, "21 Dec, 22:55");
    assert_eq!(left_by(&app, &root, &another), "Neue 1.3.9 left them, kept on 21 Dec, 22:55");
    let earlier = keeps("earlier-1", minute - 5 * MINUTE);
    assert_eq!(left_by(&app, &root, &earlier), "an earlier Neue left them, kept on 21 Dec, 22:50");
    // The last of them is the one the row speaks of, until another is asked for.
    let words = before_words(&app).expect("a row").0;
    assert!(
        words.starts_with("5 copies of everything are kept, each as an earlier Neue left it. Put one back only if "),
        "{words}"
    );
    start::ask_back(&root, &earlier).expect("asked");
    let (words, asked) = before_words(&app).expect("a row");
    let goes = "Everything as an earlier Neue left it, kept on 21 Dec, 22:50, goes back the next time this Neue opens.";
    assert!(asked && words.starts_with(goes), "{words}");
    assert_eq!(left_by(&app, &root, "backups/before-1.3.3-9"), "Neue 1.3.3 left them", "one that is gone");
}

/// Present writes again once a restore is over, whatever came of it.
#[test]
fn present_writes_by_itself_again_after_a_restore() {
    let whole = zipped(&[("decks/g1.json", r#"{"id":"g1","name":"There","main":[]}"#)]);
    for (bytes, says) in [(whole, "Restored 1 deck from "), (b"no backup".to_vec(), "That file is not a ")] {
        let mut one = one();
        let create = |app: &mut App, id: &str| {
            app.with(|present: &mut Presentations, _| {
                present.create(Presentation { slides: vec![Slide::new("s")], ..Presentation::new(id, "A talk") });
                present.wakes()
            })
        };
        assert!(create(&mut one.app, "p").is_some());
        restore(&mut one.app, "one.nmtbackup".into(), bytes);
        assert!(one.said().starts_with(says), "{}", one.said());
        assert!(create(&mut one.app, "q").is_some(), "{says}");
    }
}

/// Another device's conversations are noted as such before any of them is in its place; where they cannot be, they stay out.
#[test]
fn a_conversation_that_cannot_be_noted_as_anothers_stays_out() {
    let (talk, here) = (r#"{"id":"t","turns":[{"role":"user","text":"made up"}]}"#, "ai/sessions/t.json");
    for (entries, noted, asks, comes) in [
        (&[(here, talk), ("ai/MEMORY.md", "- kept")][..], true, 1, true),
        (&[(here, talk), ("ai/MEMORY.md", "- kept")][..], false, 1, false),
        (&[("ai/MEMORY.md", "- kept")][..], false, 0, false),
    ] {
        let one = one();
        let asked = Arc::new(Mutex::new(Vec::new()));
        let (told, root) = (Arc::clone(&asked), one.root.clone());
        let arrivals: Arrivals = Arc::new(move |talks: &[String]| {
            assert!(root.read(here).is_err(), "before it is in its place");
            told.lock().expect("held").extend(talks.iter().cloned());
            if noted { Ok(()) } else { Err("made up".into()) }
        });
        let (tell, heard) = channel();
        let work = Work {
            newer: Newer::default(),
            root: one.root.clone(),
            version: "0.4.0".into(),
            device: "A desk".into(),
            arrivals: Some(arrivals),
            zone: |_| 0,
            clock: || NOW,
            came_from: Arc::default(),
            tell,
            waker: one.app.waker.clone(),
        };
        work.restore("one.nmtbackup", &zipped(entries));
        assert_eq!(*asked.lock().expect("held"), vec!["t"; asks]);
        assert_eq!(one.root.read(here).is_ok(), comes);
        assert_eq!(one.root.read("ai/MEMORY.md").expect("the rest"), b"- kept");
        let said = heard.try_iter().find_map(|told| match told {
            Told::Restored(_, said) => Some(said),
            _ => None,
        });
        let out = "One file could not be written, and was left out (t.json)";
        assert_eq!(said.expect("restored").contains(out), !noted && asks == 1);
    }
}

#[test]
fn what_a_start_did_with_what_was_there_is_said() {
    let says = |began_as: &Began| {
        let mut one = one();
        began(&mut one.app, began_as);
        one.said()
    };
    assert_eq!(
        says(&Began::Gone),
        "The file with your decks is not in the data folder, though Neue was used here, so this is an empty Neue. If the file may \
         come back, close Neue and wait for it. If not, Settings \u{203a} Data & offline \u{203a} Backups & restore can restore your \
         decks."
    );
    assert_eq!(
        says(&Began::NotPutBack(Stops::Nothing)),
        "Nothing was put back, and everything is as it was: the kept copy is not there."
    );
    assert_eq!(
        says(&Began::NotPutBack(Stops::Midway("a file is in use".into()))),
        "Not everything could be put back: a file is in use. What was kept is in the data folder's backups/before-\u{2026}, and what \
         it replaced in backups/replaced."
    );
    let back = |aside: Option<&str>| {
        let place = "backups/before-1.3.7-1".into();
        says(&Began::PutBack(adopt::Back { place, put: 1, aside: aside.map(str::to_string), since: 0 }))
    };
    assert_eq!(back(None), "Your decks, settings and files are as Neue 1.3.7 left them.");
    let aside =
        "Your decks, settings and files are as Neue 1.3.7 left them. What they replaced is kept in backups/replaced.";
    assert_eq!(back(Some("backups/replaced")), aside);
    for (links, said) in [
        (0, ""),
        (1, " What one link in the data folder leads to is not in the copy."),
        (2, " What 2 links in the data folder lead to is not in the copy."),
    ] {
        let held = neue_store::check::Snapshot { decks: Vec::new(), cards: Vec::new(), saved: None, prefs: Vec::new() };
        let place = "backups/before-1.3.7-1".into();
        let kept = adopt::Copied { place, version: 1, held, files: 0, links, recovered: 0, unrecovered: 0 };
        let whole = format!(
            "This is the new Neue. Your settings are here. Everything as it was is kept too, in Settings \u{203a} Data & offline \
             \u{203a} Backups & restore.{said}"
        );
        assert_eq!(says(&Began::Kept(kept)), whole);
    }
}

/// The press that asks for what was kept says what is to be done then, or why nothing will be.
#[test]
fn what_was_kept_goes_back_once_neue_is_opened_again() {
    for gone in [false, true] {
        let dir = tempfile::tempdir().expect("a scratch folder");
        let root = DataRoot::open_taken_at(dir.path()).expect("a made-up one");
        let mut app = crate::sync::app_in(&root);
        let place = "backups/before-1.3.7-1";
        root.create_dir(place).expect("made");
        root.write(&format!("{place}/sums.txt"), b"").expect("written");
        let mut asks = PuttingBack(place.into());
        if gone {
            root.remove_file(&format!("{place}/sums.txt")).expect("gone");
        }
        assert_eq!(asks.chose(&mut app, BEFORE_CANCEL), After::Closes);
        assert!(app.notes.said().is_none() && !start::is_asked(&root));
        assert_eq!(asks.chose(&mut app, BEFORE_YES), After::Closes);
        let said = app.notes.said().map(|note| note.words().to_string()).unwrap_or_default();
        let (words, asked) = if gone {
            ("Nothing will be put back: the kept copy is not there.", None)
        } else {
            ("Close Neue and open it again to put everything back", Some(place.to_string()))
        };
        assert_eq!((said.as_str(), start::asked(&root)), (words, asked));
    }
}

#[test]
fn the_setting_says_the_last_one_and_when_the_others_are_made() {
    const WHEN: &str = "One is made by itself the first time a new version opens, before it changes anything, and once a week; the last \
                        ten are kept. Each holds your decks, webs, Prep, settings, Ai's notes and your own pictures.";
    let mut one = one();
    one.app.with(|_: &mut Backups, _| ());
    assert_eq!(help(&one.app), format!("None yet. {WHEN}"));
    one.deck("d1", "Lantern Parade");
    opened(&mut one.app);
    at_once(&mut one.app, || NOW + MINUTE);
    back_up(&mut one.app);
    assert_eq!(files(&one.root).len(), 2);
    assert_eq!(help(&one.app), format!("Last: 21 Dec, 22:56 \u{b7} by hand. {WHEN}"));
}

/// What is recorded here is in no backup, and is counted for whoever gives the device away (B1893).
#[test]
fn what_a_backup_lacks_is_said() {
    let dir = tempfile::tempdir().expect("a scratch folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    assert_eq!(
        (Recorded::of(&root).lacks(false), Recorded::of(&root).lacks(true)),
        (None, Some("Ai's connection and its key".into()))
    );
    let put = |path: &str, size: usize| {
        root.create_dir(path.rsplit_once('/').expect("a folder").0).expect("made");
        root.write(path, &vec![1; size]).expect("written");
    };
    put("present/p1.json", 10);
    put("present/media/a.png", 5_000_000);
    put("present/p1/takes/t1/camera.mp4", 2_000_000);
    put("present/p1/takes/t2/camera.mp4", 1_000_000);
    assert_eq!(Recorded::of(&root).lacks(false).as_deref(), Some("the recordings of 1 talk (3 MB)"));
    put("present/p2/takes/t1/take.json", 10);
    put("seminar-audio/d1/s1.wav", 1_500_000);
    put("seminar-audio/d1/s1.timeline.json", 10);
    assert_eq!(
        Recorded::of(&root).lacks(true).as_deref(),
        Some("Ai's connection and its key, and the recordings of 2 talks and 1 seminar (4 MB)")
    );
}

/// A backup that comes where a deck is looked for is asked about, and put back by the press alone; any other file is somebody else's.
#[test]
fn a_backup_is_known_wherever_it_comes() {
    let mut one = one();
    one.deck("d1", "Lantern Parade");
    back_up(&mut one.app);
    let bytes = one.newest();
    for (name, of) in [("mine.nmtbackup", &bytes[..]), ("no name", &bytes[..]), ("hurt.NMTBACKUP", b"nothing")] {
        assert!(offered(&mut one.app, name, of), "{name}");
        assert!(one.app.dialog_is::<Offered>());
        assert!(one.app.close_dialog());
    }
    for (name, of) in [("deck.ydk", &b"#main\n900000001"[..]), ("other.zip", b"PK\x05\x06"), ("words.txt", b"")] {
        assert!(!offered(&mut one.app, name, of), "{name}");
    }
}
