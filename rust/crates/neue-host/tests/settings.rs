//! What Settings, setup and immersive mode ask of the window that hosts them: the page laid out once as the window changes
//! size, where the window stood kept, the pool asked after and told of, what a crash last time said, and a scene that asks
//! nothing.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use neue_core::data::pool_sync::PoolCheck;
use neue_core::input::desk_shortcuts::{self, DeskAction};
use neue_core::search::card_index::CardIndex;
use neue_core::stored::generated::{PrepDoc, PrepProfile, WindowBounds};
use neue_host::pool::Ended;
use neue_host::{Host, builder, crash, crash_report, seed};
use neue_kit::fonts::Fonts;
use neue_pages::ai::face::hold_still;
use neue_pages::desk::Input;
use neue_pages::menus::Ask;
use neue_pages::offline::{self, Job};
use neue_pages::prep::Prep;
use neue_pages::shell::{App, PageId};
use neue_pages::webs::Webs;
use neue_pages::{backups, start, updates};
use neue_profile::DataRoot;
use neue_store::pool::{PoolError, SyncResult};
use neue_store::{backup, prefs};

const WINDOW: (u32, u32) = (1600, 900);
const SCREEN: (u32, u32) = (1920, 1080);

fn root() -> (tempfile::TempDir, DataRoot) {
    let dir = tempfile::tempdir().expect("a folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    let scene = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder");
    seed::seed(&root, &scene, 1_797_893_759_000).expect("the made-up scene");
    (dir, root)
}

fn open(root: &DataRoot) -> Host {
    let mut host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(root)), None, Box::new(|_| {}));
    hold_still(&mut host.app, true);
    host.set_window(WINDOW.0, WINDOW.1, 1.0);
    host
}

fn says(host: &mut Host, words: &str) -> bool {
    host.lay_out().expect("a page").placed.readings().iter().any(|r| r.value.contains(words))
}

/// The chord that does `action`, pressed; a moment after the last, since one press arriving twice is one (`ActionEcho`).
fn press(host: &mut Host, action: DeskAction) {
    std::thread::sleep(Duration::from_millis(30));
    let chord = desk_shortcuts::chord_for(action).expect("it has keys");
    assert!(host.dispatch(Input::Key(chord.key, chord.ctrl, chord.shift, chord.alt)).handled, "{chord:?}");
}

#[test]
fn the_window_filling_the_screen_lays_the_page_out_once_at_the_screens_size() {
    let (_dir, root) = root();
    let mut host = open(&root);
    host.lay_out();
    let full = [(true, SCREEN), (false, WINDOW)];
    for (immersive, size) in full {
        press(&mut host, DeskAction::Immersive);
        assert_eq!(host.app.immersive(), immersive);
        assert!(host.laid().is_none(), "nothing is laid out at the size the window is about to lose");
        assert!(host.take_redraw(), "and a frame is owed");
        host.set_window(size.0, size.1, 1.0);
        assert_eq!(host.lay_out().expect("a page").size, size);
    }
}

#[test]
fn a_window_taken_out_of_the_screen_by_something_else_leaves_immersive_mode() {
    let (_dir, root) = root();
    let mut host = open(&root);
    host.left_full_screen();
    host.lay_out();
    host.take_redraw();
    host.left_full_screen();
    assert!(!host.take_redraw(), "it was not in it");
    press(&mut host, DeskAction::Immersive);
    host.left_full_screen();
    assert!(!host.app.immersive());
    assert!(host.take_redraw());
    press(&mut host, DeskAction::Immersive);
    assert!(host.app.immersive(), "and the next press enters it again");
}

#[test]
fn where_the_window_stood_is_kept_and_nothing_is_drawn_for_it() {
    let (_dir, root) = root();
    let mut host = open(&root);
    host.lay_out();
    host.take_redraw();
    let bounds = WindowBounds { x: 40.0, y: 60.0, width: 1300.0, height: 800.0, maximised: false };
    host.stands(bounds.clone());
    assert!(!host.take_redraw());
    assert!(host.tick().expect("it is owed") <= Instant::now() + neue_host::KEEP_SETTINGS);
    std::thread::sleep(neue_host::KEEP_SETTINGS + Duration::from_millis(20));
    assert_eq!(host.tick(), None);
    host.stands(bounds.clone());
    assert_eq!(host.tick(), None, "it stands where it stood");
    drop(host);
    assert_eq!(open(&root).app.settings().window, Some(bounds));
}

#[test]
fn the_pool_is_asked_after_and_fetched_from_settings_and_how_it_went_is_told_there() {
    let (_dir, root) = root();
    let mut host = open(&root);
    let asked = Arc::new(Mutex::new(Vec::new()));
    let heard = Arc::clone(&asked);
    offline::worked_by(&mut host.app, Arc::new(move |job| heard.lock().expect("heard").push(job)));
    offline::check(&mut host.app);
    offline::check(&mut host.app);
    assert_eq!(*asked.lock().expect("heard"), [Job::Check], "once while it is under way");
    host.pool_checked(Some(PoolCheck::Current { version: None, cards: 60, checked_at: 1 }));
    assert_eq!(host.app.pool.check, Some(PoolCheck::Current { version: None, cards: 60, checked_at: 1 }));
    offline::update(&mut host.app);
    assert_eq!(asked.lock().expect("heard").last(), Some(&Job::Update));
    host.pool_ended(&Ended::failed("no network".into()), None);
    offline::check(&mut host.app);
    assert_eq!(asked.lock().expect("heard").len(), 3, "it is over, and may be asked again");
    host.pool_checked(None);
    offline::check(&mut host.app);
    assert_eq!(asked.lock().expect("heard").len(), 4, "a check with no answer is over too");
}

/// The regions come on a thread of their own, and were lost until the next start when they came while the pool was read.
#[test]
fn regions_fetched_while_the_new_pool_was_read_are_laid_over_it() {
    let (_dir, root) = root();
    let mut host = open(&root);
    let fresh = builder::pool_in(&root).expect("the pool");
    let mut cards = fresh.cards().to_vec();
    cards[0].formats = vec!["TCG".into()];
    let (id, name) = (cards[0].id, cards[0].name.clone());
    root.create_dir("banlists").expect("a folder");
    let kept = format!("{{\"checked\":1,\"tcg\":[\"{name}\"],\"ocg\":[\"Another\"]}}");
    root.write("banlists/regions.json", kept.as_bytes()).expect("written");
    host.pool_ended(&Ended::failed("made up".into()), Some(Arc::new(CardIndex::build(cards))));
    let card = host.app.builder.cards.cards().iter().find(|card| card.id == id).expect("there").clone();
    assert!(card.absent_from.contains("OCG"), "{card:?}");
}

#[test]
fn a_crash_last_time_is_said_in_a_note_with_a_report_to_copy() {
    let (_dir, root) = root();
    let mut host = open(&root);
    let long = format!("{}\u{1f0cf}", "x".repeat(159));
    let trace = format!("  Neue (Rust preview) 0.0.1 \u{b7} linux\n\n  {long} and more\n\tat a::b\n");
    host.app.notes.say(crash::note(&trace));
    let page = host.lay_out().expect("a page").placed.readings();
    let said = page.iter().find(|r| r.value.contains("closed after an error")).expect("the note").value.clone();
    // A pair cut in half is no letter: what fits before it is said.
    assert!(said.contains(&"x".repeat(159)) && !said.contains("and more"), "{said}");
    assert!(said.starts_with("Neue closed after an error last time: x") && said.contains("last-crash.txt"), "{said}");
    let copy = page.iter().find(|r| r.value == "Copy report").expect("its action").bounds;
    let (x, y) = (copy.x as f32 + 4.0, copy.y as f32 + 4.0);
    host.dispatch(Input::Pressed(x, y, neue_pages::desk::Button::Primary, false));
    host.dispatch(Input::Released(x, y, neue_pages::desk::Button::Primary));
    let copied = host.take_window_asks();
    assert!(
        matches!(&copied[..], [Ask::Copy { text, said }] if *text == crash_report::named(&trace) && !text.contains("xx") && said.is_empty()),
        "{copied:?}"
    );
    assert!(!says(&mut host, "closed after an error"), "and the note goes");
    host.app.notes.say(crash::note("only one line"));
    host.invalidate();
    assert!(says(&mut host, "last time: an error. The trace"));
}

/// The settings, the search, a web's name and Prep's own name made `n`'s, the last as it is typed.
fn made(app: &mut App, n: u8) {
    app.update_settings(|s| (s.scale, s.pool_columns) = (1.0 + f32::from(n) / 10.0, i32::from(n)));
    app.builder.prefs.search_effects = n.is_multiple_of(2);
    app.with(|webs: &mut Webs, app| {
        let first = webs.library().webs.first().map(|web| web.id.clone());
        let id = first.unwrap_or_else(|| webs.create(app, "Made-up"));
        webs.rename(app, &id, &format!("Field {n}"));
    });
    let doc = PrepDoc { profile: PrepProfile { name: format!("Player {n}"), ..prep_doc().profile }, ..prep_doc() };
    app.with(|prep: &mut Prep, app| prep.commit(app, doc, true));
}

fn prep_doc() -> PrepDoc {
    neue_core::kotlinx::constant("{}")
}

/// What [`made`] made, as the app holds it.
fn held(app: &App) -> (f32, i32, bool, String, String) {
    let (settings, webs) = (app.settings(), app.held::<Webs>().expect("the webs"));
    let prep = app.held::<Prep>().expect("Prep").doc().profile.name.clone();
    let web = webs.library().webs.first().expect("a web").name.clone();
    (settings.scale, settings.pool_columns, app.builder.prefs.search_effects, web, prep)
}

/// The same, as the store keeps it.
fn stored(root: &DataRoot) -> (f32, i32, bool, String, String) {
    let db = neue_store::open(root).expect("the store");
    let settings = prefs::neue_ui(&db).expect("the settings").value;
    let effects = prefs::classic_ui(&db).expect("the classic row").value.search_effects;
    let web = prefs::webs(&db).expect("the webs").value.webs.first().expect("a web").name.clone();
    (settings.scale, settings.pool_columns, effects, web, prefs::prep(&db).expect("Prep").value.profile.name)
}

/// The window's look, what it asked of the library's thread written, and heard of.
fn turn(host: &mut Host) -> Option<Instant> {
    host.tick();
    if let Some(library) = &host.app.library {
        library.settle();
    }
    host.tick()
}

#[test]
fn what_a_restore_puts_back_stands_over_what_was_still_to_be_kept() {
    let (_dir, root) = root();
    let mut host = open(&root);
    made(&mut host.app, 3);
    host.dispatch(Input::Tick);
    host.keep_settings();
    let backed = held(&host.app);
    assert_eq!(stored(&root), backed);
    let (by, db) = ("By hand", neue_store::open(&root).expect("the store"));
    let of = backup::Made { version: "0.0.1", reason: by, device: "made-up", at: 1_797_893_759_000 };
    let bytes = backup::write(&db, &root, &of).expect("a backup");

    // A change still owed as the restore begins, more while it runs, and where the window stands, which is this device's own.
    made(&mut host.app, 6);
    host.dispatch(Input::Tick);
    assert!(host.tick().is_some(), "it is owed");
    backups::restore(&mut host.app, "one.nmtbackup".into(), bytes);
    let until = Instant::now() + Duration::from_mins(1);
    // Its thread has ended by then, or nearly: the settings are the window's to put back, once it hears.
    std::thread::sleep(Duration::from_millis(200));
    made(&mut host.app, 8);
    let bounds = WindowBounds { x: 40.0, y: 60.0, width: 1300.0, height: 800.0, maximised: false };
    host.stands(bounds.clone());
    // The owed save falls due before the window has heard of the restore.
    host.keep_settings();
    made(&mut host.app, 10);
    while backups::working(&host.app).is_some() {
        assert!(Instant::now() < until, "the window hears of it");
        turn(&mut host);
    }
    turn(&mut host);
    assert_eq!(held(&host.app), backed, "in the app");
    assert_eq!(stored(&root), backed, "and in the store");
    let said = host.lay_out().expect("a page").placed.readings();
    assert!(said.iter().any(|r| r.value.starts_with("Restored 1 decks from ")), "{said:?}");
    // Whatever was still owed after it writes nothing else.
    std::thread::sleep(neue_host::KEEP_SETTINGS + Duration::from_millis(20));
    host.tick();
    host.keep_settings();
    assert_eq!((held(&host.app), stored(&root)), (backed.clone(), backed));
    assert_eq!(host.app.settings().window, Some(bounds), "this device's own stays as it is now");
}

/// Closed as a restore's settings go in, or as they are there and the window has not heard: they are what the next start finds.
#[test]
fn an_app_that_closes_as_a_restore_ends_leaves_what_was_restored() {
    closes_as_a_restore_ends(|host| {
        host.app.update_settings(|settings| settings.scale = 1.75);
        host.dispatch(Input::Tick);
    });
}

/// The same where what was changed meanwhile is written already, the settings by their own time and the rest at once.
#[test]
fn what_was_written_since_does_not_stay_over_what_was_restored() {
    closes_as_a_restore_ends(|host| {
        host.app.update_settings(|settings| settings.scale = 1.75);
        host.keep_settings();
    });
    closes_as_a_restore_ends(|host| made(&mut host.app, 8));
}

fn closes_as_a_restore_ends(meanwhile: impl Fn(&mut Host)) {
    let (_dir, root) = root();
    let mut host = open(&root);
    made(&mut host.app, 3);
    host.keep_settings();
    turn(&mut host);
    let backed = stored(&root);
    let db = neue_store::open(&root).expect("the store");
    let of = backup::Made { version: "0.0.1", reason: "By hand", device: "made-up", at: 1_797_893_759_000 };
    let bytes = backup::write(&db, &root, &of).expect("a backup");
    made(&mut host.app, 6);
    host.keep_settings();
    turn(&mut host);
    assert_ne!(stored(&root), backed);
    backups::restore(&mut host.app, "one.nmtbackup".into(), bytes);
    let until = Instant::now() + Duration::from_mins(1);
    while !backups::settling(&host.app) {
        assert!(Instant::now() < until, "the window hears of it");
        if host.app.settings().scale < 1.5 {
            // The library's thread was the quicker: it was heard of in the same look, and there is nothing left to go wrong.
            return;
        }
        std::thread::sleep(Duration::from_millis(1));
        backups::follow(&mut host.app);
    }
    meanwhile(&mut host);
    host.closing();
    drop(host);
    assert_eq!(stored(&root), backed);
}

#[test]
fn a_seeded_scene_opens_on_its_page_and_asks_nothing_of_anyone() {
    let (_dir, root) = root();
    let mut host = open(&root);
    host.app.version = "0.0.1".into();
    start::offer(&mut host.app, false);
    assert!(!start::open(&host.app), "it is not somebody new");
    updates::check(&mut host.app, false);
    host.lay_out();
    host.take_redraw();
    assert_eq!(host.tick(), None);
    assert!(!host.take_redraw());
    assert_eq!(host.shell.page(), PageId::Builder);
}

/// A deck whose groups do not read (B643), from the window's start: they are kept in a file and said, and an edit is Auto save's
/// and still there after New deck. Broken later, the edit cannot be saved: that is said once, and the edit stays.
#[test]
fn a_deck_whose_groups_do_not_read_is_edited_and_saved_as_any_other() {
    let (_dir, root) = root();
    let broken = |of: &neue_store::Database| {
        of.execute("UPDATE deckEntity SET extendedJson = '{\"groups\":'", []).expect("written");
    };
    broken(&neue_store::open(&root).expect("the database"));
    let mut host = open(&root);
    assert!(says(&mut host, "could not be read. Nothing was deleted"));
    assert_eq!(root.list("backups/unread").expect("kept").len(), 1);
    let id = host.app.builder.deck_id.clone().expect("the scene's deck");
    let edit = |host: &mut Host, name: &str| {
        (host.app.builder.name, host.app.builder.dirty) = (name.to_string(), true);
        host.save();
    };
    let stored = || {
        let all = neue_store::decks::all(&neue_store::open(&root).expect("the database")).expect("the decks");
        all.into_iter().find(|deck| deck.entry.id == id).expect("the deck").entry.name
    };
    edit(&mut host, "Edited");
    press(&mut host, DeskAction::NewDeck);
    assert_eq!((stored().as_str(), host.app.builder.deck_id.as_deref()), ("Edited", None));

    assert!(neue_pages::library::load(&mut host.app, &id));
    broken(host.app.library.as_deref().expect("a library"));
    edit(&mut host, "Edited again");
    assert!(says(&mut host, "The deck was not saved"));
    press(&mut host, DeskAction::NewDeck);
    assert_eq!((stored().as_str(), host.app.builder.name.as_str()), ("Edited", "Edited again"));
}

/// The deck the person made their default is the one the app opens with, whichever was saved last (`StartingDeck.pick`, B349).
#[test]
fn the_default_deck_is_the_one_it_opens_with() {
    let (_dir, root) = root();
    let mut host = open(&root);
    let first = host.app.builder.deck_id.clone().expect("a deck");
    host.app.builder.new_deck();
    host.app.builder.name = "Lanterns".into();
    std::thread::sleep(Duration::from_millis(5));
    neue_pages::library::save_builder(&mut host.app).expect("saved");
    let last = host.app.builder.deck_id.clone().expect("a deck");
    host.closing();
    drop(host);
    let mut host = open(&root);
    assert_eq!(host.app.builder.deck_id.as_ref(), Some(&last), "with none, the one saved last");
    host.app.update_settings(|s| s.default_deck_id = Some(first.clone()));
    host.dispatch(Input::Tick);
    host.closing();
    drop(host);
    let mut host = open(&root);
    assert_eq!(host.app.builder.deck_id.as_ref(), Some(&first));
    // One that is not there any more is nobody's default.
    host.app.update_settings(|s| s.default_deck_id = Some("gone".into()));
    host.dispatch(Input::Tick);
    host.closing();
    drop(host);
    assert_eq!(open(&root).app.builder.deck_id.as_ref(), Some(&last));
}

/// What is this device's own fault is not put down to the network: the page says why the cards could not be kept.
#[test]
fn cards_that_cannot_be_kept_say_why() {
    let (_dir, root) = root();
    let mut host = open(&root);
    host.app.builder.renew_pool(CardIndex::build(Vec::new()));
    host.pool_ended(&Ended::failed("The database cannot be used: it is locked.".into()), None);
    assert!(says(
        &mut host,
        "could not be kept on this device: The database cannot be used: it is locked. It tries again"
    ));
    let full = PoolError::Sqlite(rusqlite::Error::SqliteFailure(
        rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_FULL),
        Some("database or disk is full".into()),
    ));
    host.pool_ended(&Ended::of(Err(full), false, 1), None);
    assert!(says(&mut host, "there is no room left on it. Make some room."));
    assert!(!says(&mut host, "internet") && !says(&mut host, "database or disk is full"));
}

/// B1748, B1749: a first start without the internet. The window wakes itself a minute after a try that reached nobody; a list pasted
/// meanwhile is kept, and is the deck once the cards are there to read it by.
#[test]
fn a_list_pasted_before_there_are_cards_is_read_when_they_come() {
    let (_dir, root) = root();
    let mut host = open(&root);
    let cards = host.app.builder.cards.clone();
    let asked = Arc::new(Mutex::new(0));
    let heard = Arc::clone(&asked);
    offline::worked_by(&mut host.app, Arc::new(move |_| *heard.lock().expect("heard") += 1));
    host.app.builder.renew_pool(CardIndex::build(Vec::new()));
    offline::opens(&mut host.app);
    let missed = SyncResult::Failed { why: "No way out.".into(), cards: 0, answered: false };
    host.pool_ended(&Ended::of(Ok(missed), false, 1), None);
    assert!(
        says(&mut host, offline::NOBODY) && !says(&mut host, "Couldn't reach"),
        "said once, and where the cards would be"
    );
    let next = host.tick().expect("it wakes itself").saturating_duration_since(Instant::now());
    assert!(next <= Duration::from_mins(1), "{next:?}");
    let names: Vec<&str> = cards.cards().iter().take(2).map(|card| card.name.as_str()).collect();
    let list = format!("Main Deck\n3 {}\n2 {}\n", names[0], names[1]);
    let before = host.app.builder.deck.clone();
    host.pasted_deck(&list);
    host.invalidate();
    assert!(says(&mut host, offline::KEPT) && !says(&mut host, "is not a deck"));
    assert_eq!(host.app.builder.deck, before);
    // A try that fails leaves it waiting.
    host.pool_ended(&Ended::failed("made up".into()), None);
    assert_eq!(host.app.builder.deck, before);
    host.pool_ended(&Ended { changed: true, missed: None, ..Ended::failed("made up".into()) }, Some(cards));
    assert_eq!(host.app.builder.deck.main.len(), 5, "{:?}", host.app.builder.deck);
    assert!(!says(&mut host, offline::NOBODY) && says(&mut host, offline::READ) && says(&mut host, "Undo"));
    // Read once, and then no more: a pool brought up to date later brings no deck.
    let fresh = Arc::clone(&host.app.builder.cards);
    host.app.builder.deck = before.clone();
    host.pool_ended(&Ended { changed: true, missed: None, ..Ended::failed("made up".into()) }, Some(fresh));
    assert_eq!(host.app.builder.deck, before);
}
