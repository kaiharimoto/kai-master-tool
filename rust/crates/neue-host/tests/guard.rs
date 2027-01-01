//! The memory guard as the window runs it (`MemoryGuardRunner.kt`): told a made-up memory a minute at a time, what it writes
//! down, what it says to the person, when the app ends and starts again, and what the next run finds. What it decides is held to
//! Kotlin by `operator-updates`.

use std::path::PathBuf;
use std::sync::Arc;

use neue_core::crash::CrashEntry;
use neue_core::duel::log::{DuelHeader, SeatSetup};
use neue_core::duel::matches::match_referee::MatchRules;
use neue_core::duel::matches::match_table::MatchSeat;
use neue_core::model::deck::DeckSection;
use neue_core::update::release_track::{Release, ReleaseAsset, Update};
use neue_host::guard::{Guard, blockers};
use neue_host::health::Memory;
use neue_host::log::Log;
use neue_host::system::{Answer, Installs, Opens, Pasted, Saves, System};
use neue_host::{Host, builder, crash, seed};
use neue_kit::fonts::Fonts;
use neue_pages::backups;
use neue_pages::menus::Ask;
use neue_pages::pages::duel::duels::Duels;
use neue_pages::pages::duel::matches::{self, MatchChoice};
use neue_pages::pages::duel::net::Role;
use neue_pages::shell::PageId;
use neue_pages::updates;
use neue_profile::DataRoot;

const MINUTE: i64 = 60_000;

struct Desk {
    _dir: tempfile::TempDir,
    root: Arc<DataRoot>,
    host: Host,
    guard: Guard,
}

fn desk() -> Desk {
    let dir = tempfile::tempdir().expect("a folder");
    let root = Arc::new(DataRoot::open_at(&dir.path().join("data")).expect("a data folder"));
    let scene = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder");
    seed::seed(&root, &scene, 1_797_893_759_000).expect("the made-up scene");
    let (host, guard) = run(&root);
    Desk { _dir: dir, root, host, guard }
}

/// A run of the app on `root`.
fn run(root: &Arc<DataRoot>) -> (Host, Guard) {
    let mut host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(root)), None, Box::new(|_| {}));
    host.set_window(1600, 900, 1.0);
    let log = Log::started(Arc::clone(root), "Neue (Rust preview) 1.2.3", |_| 0);
    (host, Guard::new(log, "1.2.3", "Neue (Rust preview) 1.2.3 \u{b7} here"))
}

/// A process of so many MB on a computer of 16 GB: warned at 4,096 MB, started again from 8,192 and past 16,384 at once.
fn memory(process: u64) -> Memory {
    Memory { own: Some(process), resident: Some(1), free: Some(8_000), total: Some(16_384), commit: None }
}

impl Desk {
    fn minute(&mut self, process: u64) -> bool {
        self.host.guard(&mut self.guard, &memory(process))
    }

    /// Nobody touched it for so many minutes.
    fn left_for(&mut self, minutes: i64) {
        let now = self.host.now();
        self.host.app.ambient.input(now - minutes * MINUTE);
    }

    fn journal(&self) -> Vec<CrashEntry> {
        let mut all = crash::entries(&self.root);
        all.sort_by(|a, b| a.headline.cmp(&b.headline));
        all
    }

    fn log(&self) -> String {
        String::from_utf8(self.root.read("logs/neue.log").expect("a log")).expect("words")
    }

    fn press(&mut self, name: &str) {
        self.host.lay_out().expect("a page");
        let at = self.host.laid().expect("a page").placed.press_at(name).expect(name);
        let (x, y) = (at[0].midpoint(at[2]), at[1].midpoint(at[3]));
        self.host.dispatch(neue_pages::desk::Input::Pressed(x, y, neue_pages::desk::Button::Primary, false));
        self.host.dispatch(neue_pages::desk::Input::Released(x, y, neue_pages::desk::Button::Primary));
    }

    /// What the window says in its corner.
    fn note(&self) -> Option<&str> {
        self.host.app.notes.said().map(neue_pages::shell::Note::words)
    }
}

#[test]
fn past_the_warning_it_is_written_down_once_and_nobody_is_told() {
    let mut desk = desk();
    assert!(!desk.minute(4_095) && desk.journal().is_empty(), "nothing below it");
    for _ in 0..3 {
        assert!(!desk.minute(4_096));
    }
    let journal = desk.journal();
    assert_eq!(journal.len(), 1);
    let said = "The app's memory is 4.0 GB (warning at 4096 MB, restart at 8192 MB)";
    assert_eq!((journal[0].kind.as_str(), journal[0].headline.as_str()), ("guard", said));
    assert_eq!((journal[0].page.as_str(), journal[0].version.as_str()), ("Builder", "1.2.3"));
    assert!(!journal[0].session.is_empty() && journal[0].log.last().is_some_and(|line| line.ends_with(said)));
    assert!(crash::crashes(&desk.root).is_empty(), "the guard's word is no crash");
    assert_eq!(desk.note(), None);
    // A system that says nothing of itself is left alone.
    assert!(!desk.host.guard(&mut desk.guard, &Memory { total: Some(16_384), ..Memory::default() }));
    assert!(!desk.host.guard(&mut desk.guard, &Memory { own: Some(90_000), ..Memory::default() }));
}

#[test]
fn over_the_line_and_in_use_the_person_is_told_with_a_button() {
    let mut desk = desk();
    assert!(!desk.minute(9_000));
    let said = desk.note().expect("told").to_string();
    assert!(said.starts_with("Neue's memory has grown to 8.8 GB. Restart it when convenient: "), "{said}");
    assert!(desk.log().contains("memory-guard: 8.8 GB, over 8192 MB; not restarted: in use"), "{}", desk.log());
    let unread = || panic!("the memory is read for nothing");
    assert!(!desk.host.start_again(&mut desk.guard, unread), "not until it is asked for");
    // The deck was changed and is not saved: its copy is kept, whole, under a plain name.
    desk.host.app.builder.name = "Lantern: Parade / \u{2116} 2".into();
    let first = desk.host.app.builder.deck.section(DeckSection::Main)[0];
    desk.host.app.builder.deck.main.push(first);
    desk.host.app.builder.dirty = true;
    let cards = desk.host.app.builder.deck.main.len();
    desk.press("shell:note");
    assert!(desk.host.start_again(&mut desk.guard, || memory(9_000)));
    assert!(!desk.host.start_again(&mut desk.guard, unread), "once");
    // It closes after that, and makes no second copy, nor says less than was said.
    desk.host.app.builder.prefs.auto_save = false;
    desk.host.closing();
    let kept = desk.root.files("recovered").expect("the folder");
    let [copy] = &kept[..] else { panic!("{kept:?}") };
    assert!(copy.starts_with("recovered/Lantern  Parade   \u{2116} 2 20"), "{copy}");
    let text = String::from_utf8(desk.root.read(copy).expect("the copy")).expect("words");
    let read = neue_core::ydk::ydk_codec::parse(&text).document;
    assert_eq!(read.deck.main.len(), cards);
    let last = desk.journal().into_iter().find(|e| e.headline.starts_with("Restarted")).expect("in the journal");
    assert_eq!(last.headline, "Restarted at 8.8 GB, unsaved deck kept in the recovered folder");
    let log = String::from_utf8(desk.root.read("logs/neue.log").expect("the log")).expect("words");
    assert!(!log.contains("Lantern"), "a deck's name is the person's word: {log}");
    // The next run says so once.
    let (mut host, _) = run(&desk.root);
    host.restarted(&desk.root);
    let said = host.app.notes.said().expect("told").words().to_string();
    assert!(
        said.contains(" because its memory had grown to 8.8 GB, and opened again on the deck you saved last."),
        "{said}"
    );
    assert!(said.contains("Your unsaved deck was kept as Lantern  Parade   \u{2116} 2 20"), "{said}");
    // Another's note takes its place, and it comes back once that one is gone. It is let go of when it has gone by itself.
    host.app.note("Something else");
    host.tick();
    host.app.notes.over("Something else");
    host.tick();
    assert_eq!(host.app.notes.said().expect("again").words(), said);
    host.app.notes.over(&said);
    host.tick();
    let (mut host, _) = run(&desk.root);
    host.restarted(&desk.root);
    assert!(host.app.notes.said().is_none());
}

#[test]
fn left_alone_it_starts_again_unless_something_runs_and_never_in_a_loop() {
    let mut desk = desk();
    desk.host.app.builder.prefs.auto_save = false;
    desk.host.app.builder.dirty = true;
    assert_eq!(blockers(&desk.host.app), ["unsaved changes to the deck"]);
    desk.left_for(10);
    assert!(!desk.minute(9_000), "a deck would be lost");
    assert!(desk.log().contains("not restarted: unsaved changes to the deck"));
    desk.host.app.builder.dirty = false;
    desk.left_for(9);
    assert!(!desk.minute(9_000), "somebody was here nine minutes ago");
    desk.left_for(10);
    assert!(desk.minute(9_000));
    assert_eq!(desk.root.files("recovered").expect("no folder"), [""; 0], "nothing to recover");
    // Its count is the journal's, so it survives the restarts it made: two in six hours, and then it only says so.
    for again in [true, false] {
        let (host, guard) = run(&desk.root);
        (desk.host, desk.guard) = (host, guard);
        desk.left_for(10);
        assert_eq!(desk.minute(9_000), again);
    }
    assert!(desk.note().is_some(), "told instead");
}

#[test]
fn past_the_ceiling_it_starts_again_in_use_and_nearly_out_of_memory_to_give_is_as_good() {
    let mut desk = desk();
    desk.host.app.go(PageId::Prep, None);
    desk.host.app.builder.name = "/".into();
    desk.host.app.builder.dirty = true;
    let short = |left| Memory { commit: Some((60_000, left)), ..memory(17_000) };
    let limits = neue_core::perf::memory_guard::limits(16_384, Some(60_000));
    assert!(limits.restart_mb < 17_000 && limits.ceiling_mb > 17_000, "{limits:?}");
    assert!(!desk.host.guard(&mut desk.guard, &short(None)), "what is left is not known");
    assert!(!desk.host.guard(&mut desk.guard, &short(Some(3_072))));
    assert!(desk.host.guard(&mut desk.guard, &short(Some(3_071))));
    let kept = desk.root.files("recovered").expect("the folder");
    assert!(kept.len() == 1 && kept[0].starts_with("recovered/deck 20"), "{kept:?}");
    let mut desk = self::desk();
    assert!(desk.minute(60_000), "past the ceiling");
}

#[test]
fn a_steady_rise_is_written_down_once_a_run() {
    let mut desk = desk();
    for minute in 0..=20 {
        assert!(!desk.minute(500 + 40 * minute));
    }
    let journal = desk.journal();
    assert_eq!(journal.len(), 1, "{journal:?}");
    assert_eq!(journal[0].headline, "The app's memory rose 40 MB a minute for 10 minutes: now 900 MB");
}

#[test]
fn a_duel_with_somebody_and_a_backup_being_written_are_not_cut_short() {
    let mut desk = desk();
    desk.host.app.go(PageId::Duel, None);
    desk.host.app.with::<Duels, _>(|duels, _| duels.net.role = Some(Role::Host));
    assert_eq!(blockers(&desk.host.app), ["a duel over the network"]);
    backups::back_up(&mut desk.host.app);
    assert_eq!(blockers(&desk.host.app), ["a duel over the network", "a backup"]);
    desk.left_for(10);
    assert!(!desk.minute(9_000));
    assert!(desk.log().contains("not restarted: a duel over the network, a backup"), "{}", desk.log());
}

/// A match between two of Ai's is what somebody leaves running and walks away from.
#[test]
fn a_match_under_way_is_not_cut_short_and_one_that_is_over_holds_nothing_up() {
    let mut desk = desk();
    let app = &mut desk.host.app;
    app.update_settings(|s| s.ai.enabled = true);
    let seat = |name: &str| MatchSeat { name: name.into(), main: vec![900_000_001; 40], ..MatchSeat::default() };
    let choice = MatchChoice {
        seats: [seat("Search A"), seat("Search B")],
        connections: [matches::search(), matches::search()],
        seed: Some(41),
        // Every move stands for an hour, so it is under way for as long as the test looks.
        rules: MatchRules { pace_ms: 60 * MINUTE, ..MatchRules::default() },
        series: None,
    };
    assert_eq!(matches::start(app, &choice), None);
    // Whatever page is on show.
    app.go(PageId::Prep, None);
    assert_eq!(blockers(&desk.host.app), ["an Ai vs Ai match"]);
    desk.left_for(11);
    assert!(!desk.minute(9_000));
    assert!(desk.log().contains("not restarted: an Ai vs Ai match"), "{}", desk.log());
    desk.host.app.with::<Duels, _>(|duels, _| duels.matches.stop());
    let since = std::time::Instant::now();
    while !blockers(&desk.host.app).is_empty() {
        assert!(since.elapsed() < std::time::Duration::from_mins(1), "it never ended");
        std::thread::sleep(std::time::Duration::from_millis(5));
        desk.host.dispatch(neue_pages::desk::Input::Tick);
    }
    assert!(desk.host.app.held::<Duels>().expect("the page").spectating(), "its table stays to be read");
    desk.left_for(11);
    assert!(desk.minute(9_000), "over, it holds nothing up");
}

/// A made-up newer version, with an installer.
fn newer() -> Update {
    let installer = ReleaseAsset {
        name: "neue-rs-preview-9.0.0.msi".into(),
        url: "https://example.invalid/9.0.0.msi".into(),
        size_bytes: 100_000,
        digest: Some(format!("sha256:{}", "0".repeat(64))),
    };
    let release = Release {
        version_name: "9.0.0".into(),
        tag_name: "v9.0.0".into(),
        notes: "One line.".into(),
        html_url: "https://example.invalid/releases/9.0.0".into(),
        pre_release: true,
        assets: Vec::new(),
    };
    Update { version_name: "9.0.0".into(), release, installer: Some(installer) }
}

/// The download ends when it ends. What the person does by then is not cut short: the installer waits for another press, which goes on.
#[test]
fn an_update_that_came_in_the_middle_of_something_waits_for_the_person() {
    let mut desk = desk();
    desk.host.set_system(Box::new(Stands { by_itself: true }));
    updates::goes_over(&mut desk.host.app, true);
    let came = |desk: &mut Desk| {
        desk.host.app.asked.push(neue_pages::menus::Ask::OpenInstaller("made-up-9.9.9.msi".into()));
        desk.host.answer_asks();
        desk.host.leaving()
    };
    desk.host.app.builder.prefs.auto_save = false;
    desk.host.app.builder.dirty = true;
    assert_eq!(came(&mut desk), None, "its window is closed: a note says so");
    assert!(desk.note().is_some_and(|note| note.contains("The update is downloaded and waits")));
    updates::offer(&mut desk.host.app, newer());
    for _ in 0..2 {
        assert_eq!(came(&mut desk), None);
        let says = desk.host.app.top_dialog().and_then(|dialog| dialog.describes(&desk.host.app)).expect("its words");
        assert!(says.contains("ends what goes on: unsaved changes to the deck. Press Install again"), "{says}");
        // Put away and opened again, it is a new question.
        desk.press("update:later");
        updates::open(&mut desk.host.app);
    }
    assert_eq!(came(&mut desk), None);
    assert_eq!(came(&mut desk), Some(neue_host::Leaves::HandedOver), "told once, the next press goes on");
    desk.host.app.builder.dirty = false;
    assert_eq!(came(&mut desk), Some(neue_host::Leaves::HandedOver), "nothing goes on: nothing is asked");
}

/// The person's own Update, which closes the app by a script's leave: a deck nobody saved, with Auto save off, is kept first and the next
/// start names it, as by any other close.
#[test]
fn an_update_keeps_the_deck_nobody_saved() {
    let mut desk = desk();
    desk.host.set_system(Box::new(Stands { by_itself: true }));
    desk.host.app.builder.prefs.auto_save = false;
    desk.host.app.builder.name = "Lantern".into();
    desk.host.app.builder.dirty = true;
    desk.host.app.asked.push(neue_pages::menus::Ask::OpenInstaller("made-up-9.9.9.msi".into()));
    desk.host.answer_asks();
    assert_eq!(desk.host.leaving(), Some(neue_host::Leaves::HandedOver));
    let kept = desk.root.files("recovered").expect("the folder");
    assert!(kept.len() == 1 && kept[0].starts_with("recovered/Lantern 20"), "{kept:?}");
    assert_eq!(desk.host.leaving(), None, "once");
}

/// The installer of a newer version, half here: started again now, the app would leave it there.
#[test]
fn an_installer_on_its_way_is_not_cut_short() {
    let mut desk = desk();
    let (_gate, waits) = std::sync::mpsc::channel::<()>();
    let waits = std::sync::Mutex::new(waits);
    let fetch = move |_: &str, _: u64, _: neue_pages::installers::OnPiece<'_>| {
        let _ = waits.lock().expect("the gate").recv();
        Err("let go".to_string())
    };
    updates::installers_by(&mut desk.host.app, Arc::new(fetch));
    updates::offer(&mut desk.host.app, newer());
    desk.press("update:install");
    assert_eq!(updates::coming(&desk.host.app), Some(0), "on its way");
    assert_eq!(blockers(&desk.host.app), ["an update downloading"]);
    desk.left_for(10);
    assert!(!desk.minute(9_000));
    assert!(desk.log().contains("not restarted: an update downloading"), "{}", desk.log());
}

/// Two in six hours are counted: not its other entries, nor a crash's, nor one from before.
#[test]
fn only_its_own_restarts_of_the_last_hours_are_counted() {
    let mut desk = desk();
    desk.left_for(10);
    assert!(desk.minute(9_000));
    let restarted = desk.journal().pop().expect("its entry");
    let now = restarted.at;
    let old = CrashEntry { at: now - 6 * 60 * MINUTE - MINUTE, ..restarted.clone() };
    let warned = CrashEntry { id: "another".into(), ..restarted.clone() };
    let crashed = CrashEntry { kind: "caught".into(), ..restarted.clone() };
    for (nth, entry) in [old, warned, crashed].into_iter().enumerate() {
        // Each at a second of its own, which is its file's name.
        let nth = i64::try_from(nth).expect("small");
        crash::write(&desk.root, &CrashEntry { at: entry.at - 2_000 * (nth + 1), ..entry }, |_| 0);
    }
    assert_eq!(desk.journal().len(), 4);
    let (host, guard) = run(&desk.root);
    (desk.host, desk.guard) = (host, guard);
    desk.left_for(10);
    // A setting changed a moment before is kept, though the write put off for it never came.
    let on = desk.host.app.settings().auto_save_on;
    desk.host.app.update_settings(|s| s.auto_save_on = !s.auto_save_on);
    desk.host.dispatch(neue_pages::desk::Input::Moved(1.0, 1.0));
    desk.left_for(10);
    assert!(desk.minute(9_000), "one restart is counted, not four");
    assert_eq!(run(&desk.root).0.app.settings().auto_save_on, !on);
}

#[test]
fn a_deck_with_nothing_unsaved_is_not_copied() {
    let mut desk = desk();
    desk.host.app.builder.dirty = false;
    assert!(desk.minute(25_000), "past the ceiling");
    assert_eq!(desk.root.files("recovered").expect("no folder"), [""; 0]);
    let (mut host, _) = run(&desk.root);
    host.lay_out().expect("a page");
    host.take_redraw();
    host.restarted(&desk.root);
    assert!(host.take_redraw(), "what it left is said at once");
    assert!(!host.app.notes.said().expect("said").words().contains("unsaved"));
}

#[test]
fn the_window_is_drawn_again_only_for_what_it_says() {
    let mut desk = desk();
    desk.host.lay_out().expect("a page");
    desk.host.take_redraw();
    assert!(!desk.minute(4_096));
    assert!(!desk.host.take_redraw(), "nothing to say, nothing to draw");
    assert!(!desk.minute(9_000));
    assert!(desk.host.take_redraw(), "the note is drawn");
}

/// A changed deck Auto save is to write, and whether its library still takes one.
fn owed(desk: &mut Desk, takes: bool) {
    desk.host.app.builder.prefs.auto_save = true;
    let first = desk.host.app.builder.deck.section(DeckSection::Main)[0];
    desk.host.app.builder.deck.main.push(first);
    desk.host.app.builder.dirty = true;
    if !takes {
        let place = desk.root.file_path("neue-rs-store.db").expect("a place");
        let library = rusqlite::Connection::open(place).expect("open");
        library.execute_batch("DROP TABLE deckEntity").expect("a library that takes no deck");
    }
}

/// Kotlin takes the deck for saved with Auto save on, whose write may have failed, and starts again without it.
#[test]
fn a_deck_auto_save_could_not_write_is_never_lost_to_a_restart() {
    let mut desk = desk();
    owed(&mut desk, false);
    desk.host.save();
    assert!(desk.host.app.builder.dirty, "it could not be written");
    desk.left_for(11);
    assert!(!desk.minute(9_000), "nobody is there, and it stays open");
    assert!(desk.log().contains("not restarted: unsaved changes to the deck"), "{}", desk.log());
    assert!(desk.minute(60_000), "past the ceiling it ends");
    assert_eq!(desk.root.files("recovered").expect("the folder").len(), 1, "and the deck is copied first");
}

#[test]
fn a_deck_auto_save_still_owes_is_saved_before_the_app_starts_again() {
    let mut desk = desk();
    owed(&mut desk, true);
    desk.left_for(11);
    assert!(desk.minute(9_000));
    assert!(!desk.host.app.builder.dirty);
    assert_eq!(desk.root.files("recovered").expect("no folder"), [""; 0]);
}

/// Auto save has its moment still while somebody is there: the deck is no reason, and the log does not name it as one.
#[test]
fn a_deck_auto_save_is_about_to_write_is_no_reason_while_somebody_is_there() {
    let mut desk = desk();
    owed(&mut desk, true);
    assert!(!desk.minute(9_000));
    assert!(desk.log().contains("not restarted: in use"), "{}", desk.log());
}

#[test]
fn a_table_that_was_left_holds_nothing_up() {
    let mut desk = desk();
    desk.host.app.go(PageId::Duel, None);
    desk.host.app.with::<Duels, _>(|duels, app| {
        let seat = |name: &str| SeatSetup { name: name.into(), main: vec![900_000_001; 40], ..SeatSetup::default() };
        // The name a duel over the network is given.
        let id = "n1797893759000".to_string();
        let seats = vec![seat("You"), seat("Rival")];
        duels.start(app, &DuelHeader { id, seed: 41, seats, ..DuelHeader::default() });
        duels.net.role = Some(Role::Host);
        assert!(duels.left());
    });
    assert!(blockers(&desk.host.app).is_empty());
    desk.left_for(11);
    assert!(desk.minute(9_000));
}

#[test]
fn an_empty_deck_that_was_never_saved_holds_nothing_up() {
    let mut desk = desk();
    let builder = &mut desk.host.app.builder;
    (builder.deck_id, builder.dirty) = (None, true);
    builder.name = "Untitled deck".to_string();
    (builder.deck.main, builder.deck.extra, builder.deck.side) = (Vec::new(), Vec::new(), Vec::new());
    for auto in [true, false] {
        desk.host.app.builder.prefs.auto_save = auto;
        assert!(blockers(&desk.host.app).is_empty(), "{auto}");
    }
    desk.host.app.builder.prefs.auto_save = true;
    desk.left_for(11);
    assert!(desk.minute(9_000));
    assert_eq!(desk.root.files("recovered").expect("no folder"), [""; 0], "nor is there anything to copy");
}

#[test]
fn minutes_that_waited_together_end_it_once() {
    let mut desk = desk();
    desk.left_for(11);
    assert!(desk.minute(9_000) && desk.minute(9_000) && desk.minute(9_000));
    let restarts = desk.journal().iter().filter(|e| e.headline.starts_with("Restarted at")).count();
    assert_eq!(restarts, 1, "two of them are all that six hours may have");
}

/// A system whose dialogs stand until the test says how they ended.
#[derive(Default)]
struct Stands {
    /// An installer is put over the app by a script.
    by_itself: bool,
}

impl System for Stands {
    fn keep(&mut self, _: &str, _: std::path::PathBuf) {}

    fn open_own(&mut self, _: &std::path::Path) -> Result<(), String> {
        Ok(())
    }

    fn folder(&mut self, _title: &str) {}
    fn open(&mut self, _: Opens) {}
    fn save(&mut self, _: Saves, _: &str, _: Vec<u8>) {}
    fn copy(&mut self, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn paste(&mut self) -> Result<Option<Pasted>, String> {
        Ok(None)
    }
    fn browse(&mut self, _: &str) -> Result<(), String> {
        Ok(())
    }
    fn reveal(&mut self, _: &DataRoot) -> Result<(), String> {
        Ok(())
    }
    fn words(&mut self) -> Result<Option<String>, String> {
        Ok(None)
    }
    fn install(&mut self, _: &std::path::Path) -> Result<Installs, String> {
        Ok(if self.by_itself { Installs::ByItself } else { Installs::ByHand })
    }
    fn show(&mut self, _: &DataRoot, _: &str) -> Result<(), String> {
        Ok(())
    }
}

#[test]
fn whoever_is_choosing_a_file_is_there() {
    let mut desk = desk();
    desk.host.set_system(Box::new(Stands::default()));
    desk.host.app.asked.push(Ask::ImportFile);
    desk.host.answer_asks();
    desk.left_for(11);
    assert!(!desk.minute(9_000), "the dialog stands");
    desk.host.answered(Answer::Closed);
    assert!(!desk.minute(9_000), "and closing it is something done");
    desk.left_for(11);
    assert!(desk.minute(9_000));
}

/// B1747: nobody is there to be asked as it starts again by itself, so it does not while the deck can be copied nowhere; and whoever asks
/// for it is asked first.
#[test]
fn it_does_not_start_again_with_a_deck_that_is_nowhere_else() {
    let mut desk = desk();
    desk.host.app.builder.name = "Lantern Parade".into();
    desk.host.app.builder.dirty = true;
    desk.root.write("recovered", b"in its way").expect("written");
    assert!(!desk.minute(60_000), "past the ceiling");
    desk.host.app.start_again = true;
    assert!(!desk.host.start_again(&mut desk.guard, || memory(9_000)));
    desk.press("unkept:close");
    assert!(!desk.host.closes_anyway(), "it starts again, by its own way");
    assert!(desk.host.start_again(&mut desk.guard, || memory(9_000)));
}
