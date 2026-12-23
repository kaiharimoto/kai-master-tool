//! What is said and kept when a write or a read fails: a full disk, a database another program holds, a folder that cannot
//! be used, a restore under a duel in play.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

use neue_core::model::card::CardId;
use neue_host::{Host, builder, seed};
use neue_kit::fonts::Fonts;
use neue_pages::desk::Outcome;
use neue_pages::prep::Prep;
use neue_pages::shell::Held;
use neue_pages::webs::Webs;
use neue_profile::DataRoot;
use neue_store::prefs;

fn root() -> (tempfile::TempDir, DataRoot) {
    let dir = tempfile::tempdir().expect("a folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    let scene = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ui/builder");
    seed::seed(&root, &scene, 1_797_893_759_000).expect("the made-up scene");
    (dir, root)
}

fn open(root: &DataRoot) -> (Host, Rc<RefCell<Vec<String>>>) {
    let said = Rc::new(RefCell::new(Vec::new()));
    let heard = Rc::clone(&said);
    let say = Box::new(move |words: &str| heard.borrow_mut().push(words.to_string()));
    let mut host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(root)), None, say);
    host.set_window(1600, 900, 1.0);
    (host, said)
}

fn says(host: &mut Host, words: &str) -> bool {
    host.lay_out().expect("a page").placed.readings().iter().any(|r| r.value.contains(words))
}

/// The database held by another connection for writing, until it is let go of.
fn held(root: &DataRoot) -> neue_store::Database {
    let other = neue_store::open(root).expect("opened");
    other.execute_batch("BEGIN EXCLUSIVE").expect("held");
    other
}

fn change(host: &mut Host) {
    host.app.builder.deck.main.push(CardId(900_000_001));
    host.app.builder.dirty = true;
}

#[test]
fn a_deck_that_could_not_be_saved_is_said_and_saved_later() {
    let (_dir, root) = root();
    let (mut host, _said) = open(&root);
    host.app.library.as_ref().expect("one").busy_timeout(Duration::from_millis(10)).expect("set");
    let other = held(&root);
    change(&mut host);
    host.edited(Outcome { edited: true, ..Outcome::default() });
    host.save();
    assert!(host.app.builder.dirty);
    assert!(says(&mut host, "not saved"), "the person is told on the window");
    assert!(host.tick().is_some_and(|at| at < std::time::Instant::now() + Duration::from_mins(1)), "tried again");
    drop(other);
}

#[test]
fn settings_that_could_not_be_kept_are_still_owed() {
    let (_dir, root) = root();
    let (mut host, _said) = open(&root);
    host.app.library.as_ref().expect("one").busy_timeout(Duration::from_millis(10)).expect("set");
    let other = held(&root);
    host.app.update_settings(|s| s.scale = 1.25);
    host.stands(neue_core::kotlinx::constant(r#"{"x":1,"y":2,"width":800,"height":600}"#));
    host.keep_settings();
    drop(other);
    host.keep_settings();
    let kept = prefs::neue_ui(host.app.library.as_ref().expect("one")).expect("read").value;
    assert_eq!(kept.scale.to_string(), "1.25");
}

#[test]
fn prep_and_webs_that_could_not_be_read_are_never_written_over() {
    let (_dir, root) = root();
    let (mut before, _said) = open(&root);
    before.app.with(|prep: &mut Prep, app| prep.new_event(app));
    let web = before.app.with(|webs: &mut Webs, app| webs.create(app, "Lake"));
    drop(before);
    let (mut host, _said) = open(&root);
    host.app.library.as_ref().expect("one").busy_timeout(Duration::from_millis(10)).expect("set");
    let other = held(&root);
    host.app.with(|_: &mut Prep, _| ());
    host.app.with(|webs: &mut Webs, app| *webs = Webs::make(app));
    drop(other);
    host.app.with(|prep: &mut Prep, app| prep.new_event(app));
    host.app.with(|webs: &mut Webs, app| webs.create(app, "Hill"));
    let library = neue_store::open(&root).expect("opened");
    let events = prefs::prep(&library).expect("read").value.events.len();
    let webs = prefs::webs(&library).expect("read").value.webs;
    assert!(events >= 1 && webs.iter().any(|w| w.id == web), "{events} events, {} webs", webs.len());
    assert_eq!(events, 2);
}

#[test]
fn a_folder_that_cannot_be_used_is_said_on_the_window() {
    let (_dir, root) = root();
    let library = neue_store::open(&root).expect("opened");
    library.pragma_update(None, "user_version", 9).expect("a newer version");
    drop(library);
    let (mut host, _said) = open(&root);
    assert!(says(&mut host, "newer"), "why nothing made here will be kept");
}

#[test]
fn a_duel_and_its_rulings_restored_are_the_ones_on_the_table() {
    use neue_pages::pages::duel::duels::Duels;
    let (_dir, root) = root();
    let (mut host, _said) = open(&root);
    neue_pages::backups::at_once(&mut host.app, neue_pages::library::now);
    host.app.with(|d: &mut Duels, _| d.keep_ruling(None, None, "Agreed in the first round"));
    neue_pages::backups::export(&mut host.app);
    let asked = host.take_window_asks();
    let [neue_pages::menus::Ask::KeepDocument { bytes, .. }] = &asked[..] else { panic!("one backup") };
    let first = host.app.held::<Duels>().expect("made").rulings.rulings[0].id.clone();
    host.app.with(|d: &mut Duels, _| d.forget_ruling(&first));
    neue_pages::backups::restore(&mut host.app, bytes.clone());
    host.app.with(|d: &mut Duels, _| d.keep_ruling(None, None, "Agreed in the second"));
    let kept = String::from_utf8(root.read("duel/rulings.json").expect("there")).expect("text");
    assert!(kept.contains("first round") && kept.contains("second"), "{kept}");
}

#[test]
fn the_hands_of_a_shootout_restored_are_the_ones_the_page_goes_on_from() {
    use neue_pages::shootout::Shootouts;
    let (_dir, root) = root();
    let (mut host, _said) = open(&root);
    let deck = host.app.builder.deck_id.clone().expect("a deck");
    let file = neue_core::shootout::store::shootout_paths::file(&deck, None);
    let folder = file.rsplit_once('/').expect("in a folder").0;
    root.create_dir(folder).expect("made");
    let hands = format!(r#"{{"deck":"{deck}","notes":[{{"trial":"t1","text":"Kept"}}]}}"#);
    root.write(&file, hands.as_bytes()).expect("the hands kept");
    neue_pages::backups::at_once(&mut host.app, neue_pages::library::now);
    neue_pages::backups::export(&mut host.app);
    let asked = host.take_window_asks();
    let [neue_pages::menus::Ask::KeepDocument { bytes, .. }] = &asked[..] else { panic!("one backup") };
    root.remove_file(&file).expect("lost");
    host.app.with(|s: &mut Shootouts, app| s.look(app));
    let notes = |host: &Host| host.app.held::<Shootouts>().and_then(|s| Some(s.log.as_ref()?.notes.len()));
    assert_eq!(notes(&host), Some(0));
    neue_pages::backups::restore(&mut host.app, bytes.clone());
    assert_eq!(notes(&host), Some(1));
}

#[cfg(unix)]
#[test]
fn hands_the_system_will_not_hand_over_are_not_begun_again() {
    use neue_pages::shootout::Shootouts;
    let (_dir, root) = root();
    let (mut host, _said) = open(&root);
    let deck = host.app.builder.deck_id.clone().expect("a deck");
    let file = neue_core::shootout::store::shootout_paths::file(&deck, None);
    // A folder in the file's place is there and cannot be read, whoever runs the test.
    root.create_dir(&file).expect("made");
    host.app.with(|s: &mut Shootouts, app| s.look(app));
    let shootouts = host.app.held::<Shootouts>().expect("made");
    assert!(shootouts.log.is_none() && shootouts.problem.as_ref().is_some_and(|why| why.contains("left as it is")));
}

#[test]
fn a_webs_typed_notes_are_written_a_moment_after_the_last_key_and_as_the_window_closes() {
    let (_dir, root) = root();
    let (mut host, _said) = open(&root);
    let web = host.app.with(|webs: &mut Webs, app| webs.create(app, "Lake"));
    let library = neue_store::open(&root).expect("opened");
    let kept = || prefs::webs(&library).expect("read").value.webs[0].notes.clone();
    for notes in ["b", "bo", "bog"] {
        host.app.with(|webs: &mut Webs, app| webs.set_notes(app, &web, notes));
        host.edited(Outcome::default());
        host.dispatch(neue_pages::desk::Input::Tick);
    }
    assert_eq!(kept(), "", "not at each key");
    assert!(host.tick().is_some_and(|at| at <= std::time::Instant::now() + neue_host::KEEP_SETTINGS));
    host.keep_settings();
    assert_eq!(kept(), "bog");
}
