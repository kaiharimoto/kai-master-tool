//! What is said and kept when a write or a read fails: a full disk, a database another program holds, a folder that cannot
//! be used, a restore under a duel in play.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use neue_core::model::card::CardId;
use neue_core::stored::documents;
use neue_host::{Host, Leaves, builder, seed};
use neue_kit::fonts::Fonts;
use neue_pages::ai::face::hold_still;
use neue_pages::desk::{Button, Input, Outcome};
use neue_pages::menus::Ask;
use neue_pages::prep::Prep;
use neue_pages::shell::Held;
use neue_pages::webs::Webs;
use neue_pages::world::Worlds;
use neue_profile::DataRoot;
use neue_store::{backup, prefs};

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
    hold_still(&mut host.app, true);
    host.set_window(1600, 900, 1.0);
    (host, said)
}

fn says(host: &mut Host, words: &str) -> bool {
    host.lay_out().expect("a page").placed.readings().iter().any(|r| r.value.contains(words))
}

/// The names in the data folder itself.
fn files(root: &DataRoot) -> Vec<String> {
    let database = root.file_path(neue_store::FILE).expect("its path");
    let entries = std::fs::read_dir(database.parent().expect("its folder")).expect("read");
    entries.map(|entry| entry.expect("read").file_name().into_string().expect("text")).collect()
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
    host.app.library.as_deref().expect("one").busy_timeout(Duration::from_millis(10)).expect("set");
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
    host.app.library.as_deref().expect("one").busy_timeout(Duration::from_millis(10)).expect("set");
    let other = held(&root);
    host.app.update_settings(|s| s.scale = 1.25);
    host.stands(neue_core::kotlinx::constant(r#"{"x":1,"y":2,"width":800,"height":600}"#));
    host.keep_settings();
    drop(other);
    host.keep_settings();
    let kept = prefs::neue_ui(host.app.library.as_deref().expect("one")).expect("read").value;
    assert_eq!(kept.scale.to_string(), "1.25");
}

/// The settings and the classic choices, each owed until it is written, tried again by itself and said once.
#[test]
fn settings_the_disk_refused_are_tried_again_by_themselves_and_said_once() {
    use neue_core::model::card::Format;
    let (_dir, root) = root();
    let (mut host, _said) = open(&root);
    host.app.library.as_deref().expect("one").busy_timeout(Duration::from_millis(10)).expect("set");
    host.app.update_settings(|s| s.scale = 1.25);
    host.app.builder.format = Format::Ocg;
    host.dispatch(neue_pages::desk::Input::Tick);
    let other = held(&root);
    host.keep_settings();
    assert!(says(&mut host, "could not be kept"));
    host.app.notes = neue_pages::shell::Notes::default();
    host.invalidate();
    for _ in 0..2 {
        host.keep_settings();
        assert!(!says(&mut host, "could not be kept"), "said once");
        let next = host.tick().expect("tried again");
        assert!(next <= std::time::Instant::now() + neue_host::TRY_AGAIN);
    }
    drop(other);
    host.keep_settings();
    let library = host.app.library.as_deref().expect("one");
    assert_eq!(prefs::neue_ui(library).expect("read").value.scale.to_string(), "1.25");
    assert_eq!(prefs::classic_ui(library).expect("read").value.format, Format::Ocg);
    host.tick();
    assert!(says(&mut host, "Everything is saved now."), "and that it is over is said as well");
    host.app.notes = neue_pages::shell::Notes::default();
    assert!(host.tick().is_none(), "nothing is owed any more");
}

/// Over the row the tablet app of August left, with a key that no later version has, the format chosen lasted until the app closed.
#[test]
fn the_format_chosen_stands_after_a_restart_beside_a_key_no_later_version_has() {
    use neue_core::model::card::Format;
    use neue_core::stored::documents::CLASSIC_UI;
    let (_dir, root) = root();
    let library = neue_store::open(&root).expect("opened");
    prefs::upsert(&library, CLASSIC_UI, r#"{"cardBack":"OVAL","format":"TCG"}"#).expect("stored");
    drop(library);
    let (mut host, _said) = open(&root);
    host.app.builder.format = Format::Ocg;
    host.dispatch(neue_pages::desk::Input::Tick);
    host.keep_settings();
    assert!(!says(&mut host, "The settings kept here"), "nothing is wrong with them");
    drop(host);
    let (host, _said) = open(&root);
    assert_eq!(host.app.builder.format, Format::Ocg);
    let kept = prefs::get(host.app.library.as_deref().expect("one"), CLASSIC_UI).expect("read").expect("kept");
    assert!(kept.contains(r#""cardBack":"OVAL""#), "{kept}");
}

/// Settings this version cannot read whole are never written over, so they are not tried for ever.
#[test]
fn settings_that_cannot_be_read_whole_are_not_tried_again_and_again() {
    let (_dir, root) = root();
    let library = neue_store::open(&root).expect("opened");
    prefs::upsert(&library, neue_core::stored::documents::NEUE_UI, r#"{"scale":"a later app's"}"#).expect("stored");
    let (mut host, _said) = open(&root);
    host.app.update_settings(|s| s.scale = 1.25);
    host.dispatch(neue_pages::desk::Input::Tick);
    host.keep_settings();
    assert!(says(&mut host, "cannot read whole"));
    host.app.notes = neue_pages::shell::Notes::default();
    host.invalidate();
    assert!(host.tick().is_none(), "nothing is tried again");
}

/// What was typed a moment ago is in a backup made now, and is not lost to one put back.
#[test]
fn a_backup_holds_what_was_typed_a_moment_before_it() {
    let (_dir, root) = root();
    let (mut host, _said) = open(&root);
    neue_pages::backups::at_once(&mut host.app, neue_pages::library::now);
    let web = host.app.with(|webs: &mut Webs, app| webs.create(app, "Lake"));
    host.app.with(|webs: &mut Webs, app| webs.set_notes(app, &web, "bog"));
    neue_pages::backups::export(&mut host.app);
    let library = neue_store::open(&root).expect("opened");
    assert_eq!(prefs::webs(&library).expect("read").value.webs[0].notes, "bog");
}

/// B1256: where the library refuses them, a backup holds the webs and Prep as the window has them, and not as they were before.
#[test]
fn a_backup_holds_the_webs_and_prep_that_the_library_refused() {
    let (_dir, root) = root();
    let (mut host, _said) = open(&root);
    neue_pages::backups::at_once(&mut host.app, neue_pages::library::now);
    let library = host.app.library.as_deref().expect("one");
    library.execute_batch("PRAGMA query_only = ON").expect("set");
    host.app.with(|webs: &mut Webs, app| webs.create(app, "Lake"));
    host.app.with(|prep: &mut Prep, app| prep.new_event(app));
    neue_pages::backups::export(&mut host.app);
    let made = root.files("backups").expect("read").into_iter().find(|name| name.ends_with(".nmtbackup")).expect("one");
    let backup = backup::read(&root.read(&made).expect("read")).expect("a backup");
    let text = |name: &str| String::from_utf8_lossy(backup.get(name).expect("there")).into_owned();
    assert!(text("prefs/neue.webs.json").contains("Lake"));
    let events = documents::prep(Some(&text("prefs/neue.prep.json"))).value.events.len();
    assert_eq!(events, 1);
}

#[test]
fn prep_and_webs_that_could_not_be_read_are_never_written_over() {
    let (_dir, root) = root();
    let (mut before, _said) = open(&root);
    before.app.with(|prep: &mut Prep, app| prep.new_event(app));
    let web = before.app.with(|webs: &mut Webs, app| webs.create(app, "Lake"));
    drop(before);
    let (mut host, _said) = open(&root);
    host.app.library.as_deref().expect("one").busy_timeout(Duration::from_millis(10)).expect("set");
    let other = held(&root);
    host.app.with(|_: &mut Prep, _| ());
    host.app.with(|webs: &mut Webs, app| *webs = Webs::make(app));
    drop(other);
    host.app.with(|prep: &mut Prep, app| prep.new_event(app));
    host.app.with(|webs: &mut Webs, app| webs.create(app, "Hill"));
    turn(&mut host);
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
    host.app.with(|d: &mut Duels, _| d.keep_ruling(None, None, "Agreed in the first round").expect("kept"));
    neue_pages::backups::export(&mut host.app);
    let asked = host.take_window_asks();
    let [neue_pages::menus::Ask::KeepDocument { bytes, .. }] = &asked[..] else { panic!("one backup") };
    let first = host.app.held::<Duels>().expect("made").rulings.rulings[0].id.clone();
    host.app.with(|d: &mut Duels, _| d.forget_ruling(&first));
    neue_pages::backups::restore(&mut host.app, "one.nmtbackup".into(), bytes.clone());
    host.app.with(|d: &mut Duels, _| d.keep_ruling(None, None, "Agreed in the second").expect("kept"));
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
    neue_pages::backups::restore(&mut host.app, "one.nmtbackup".into(), bytes.clone());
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
    // The web itself is written by the library's own thread.
    host.app.library.as_ref().expect("one").settle();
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

#[test]
fn a_large_pool_is_searched_once_the_typing_stops_or_something_acts_on_what_was_found() {
    use neue_core::model::card::Card;
    use neue_core::search::card_index::CardIndex;
    use neue_pages::desk::{Button, Input};
    let card = |n: i32| Card {
        id: CardId(900_100_000 + n),
        name: format!("{} Lantern {n}", if n % 2 == 0 { "Even" } else { "Odd" }),
        ..Card::default()
    };
    let matched = |host: &Host| host.app.builder.results().1;
    let typed = || {
        let (dir, root) = root();
        let (mut host, _said) = open(&root);
        host.app.builder.renew_pool(CardIndex::build((0..3_000).map(card).collect()));
        host.app.builder.away = Some(host.app.waker.clone());
        host.app.builder.search_focused = true;
        host.lay_out();
        assert_eq!(matched(&host), 3_000);
        host.dispatch(Input::Query("eve"));
        host.dispatch(Input::Query("even"));
        host.lay_out();
        (matched(&host) == 3_000).then_some((dir, host))
    };
    // On a computer that stands still for a moment the search may be done before it is looked at: it is given more goes.
    let found = (0..20).find_map(|_| typed());
    let (_dir, mut host) = found.expect("what was found before stands while it is typed");
    let begun = std::time::Instant::now();
    while matched(&host) == 3_000 {
        assert!(begun.elapsed() < Duration::from_mins(1), "it is never searched");
        std::thread::sleep(Duration::from_millis(5));
        host.tick();
    }
    assert_eq!(matched(&host), 1_500);
    host.dispatch(Input::Query("even lantern 2998"));
    // A press meanwhile is on the card that is drawn.
    let cards = host.lay_out().expect("a page").placed.targets("card:pool:");
    let card = cards.iter().find(|(name, _)| name == "card:pool:2").expect("the third card in sight").1;
    let drawn = host.app.builder.results().0[2].id;
    let at = (f32::midpoint(card[0], card[2]), f32::midpoint(card[1], card[3]));
    host.dispatch(Input::Pressed(at.0, at.1, Button::Secondary, false));
    host.dispatch(Input::Released(at.0, at.1, Button::Secondary));
    assert_eq!(host.app.builder.deck.main.last(), Some(&drawn));
    // A key that acts on the first of them acts on what is asked for now.
    host.dispatch(Input::Key("enter", false, false, false));
    assert!(matched(&host) < 1_500, "{}", matched(&host));
    assert_eq!(host.app.builder.results().0[0].name, "Even Lantern 2998");
}

#[test]
fn prep_and_webs_that_could_not_be_written_are_said_once_and_written_later() {
    let (_dir, root) = root();
    let (mut host, _said) = open(&root);
    host.app.with(|_: &mut Prep, _| ());
    host.app.library.as_deref().expect("one").busy_timeout(Duration::from_millis(10)).expect("set");
    let other = held(&root);
    host.app.with(|prep: &mut Prep, app| prep.new_event(app));
    host.app.with(|webs: &mut Webs, app| webs.create(app, "Lake"));
    turn(&mut host);
    assert!(says(&mut host, "not saved"));
    host.keep_settings();
    // Said once, though each is tried again: the note put away does not come back.
    host.app.notes = neue_pages::shell::Notes::default();
    host.invalidate();
    for _ in 0..2 {
        host.keep_settings();
        assert!(!says(&mut host, "not saved"), "said once");
    }
    let next = host.tick().expect("tried again");
    let wait = next.saturating_duration_since(std::time::Instant::now());
    assert!(wait > Duration::from_secs(1) && wait <= neue_host::TRY_AGAIN, "and not at once: {wait:?}");
    drop(other);
    host.keep_settings();
    let library = neue_store::open(&root).expect("opened");
    assert_eq!(prefs::prep(&library).expect("read").value.events.len(), 1);
    assert_eq!(prefs::webs(&library).expect("read").value.webs.len(), 1);
}

/// `B519`: a damaged library is set aside, and what was backed up can be put back into the new one.
#[test]
fn a_damaged_library_is_set_aside_and_a_backup_is_put_back_into_a_new_one() {
    for (at, what) in [(0, "its first page"), (4096 * 3, "a page within")] {
        let (_dir, root) = root();
        let (mut host, _said) = open(&root);
        let decks = |host: &Host| {
            neue_store::decks::all(host.app.library.as_deref().expect("a library"))
                .expect("read")
                .into_iter()
                .map(|d| d.entry)
        };
        let before: Vec<_> = decks(&host).map(|deck| (deck.name, deck.deck)).collect();
        assert!(!before.is_empty());
        neue_pages::backups::at_once(&mut host.app, neue_pages::library::now);
        neue_pages::backups::export(&mut host.app);
        let asked = host.take_window_asks();
        let [neue_pages::menus::Ask::KeepDocument { bytes: backup, .. }] = &asked[..] else { panic!("one backup") };
        drop(host);

        let path = root.file_path(neue_store::FILE).expect("its path");
        let mut damaged = std::fs::read(&path).expect("read");
        let until = if at == 0 { 4096 } else { damaged.len() };
        damaged[at..until].fill(0xA5);
        std::fs::write(&path, &damaged).expect("damaged");
        assert!(neue_store::damaged(&root), "{what}");

        let (mut host, _said) = open(&root);
        assert!(says(&mut host, "damaged file was kept"), "{what}: the person is told");
        assert_eq!(decks(&host).count(), 0, "{what}: a library with nothing in it");
        let kept = files(&root).into_iter().find(|name| name.contains(".damaged-")).expect("kept");
        assert_eq!(root.read(&kept).expect("read"), damaged, "{what}: as it was, to the byte");
        neue_pages::backups::at_once(&mut host.app, neue_pages::library::now);
        neue_pages::backups::restore(&mut host.app, "one.nmtbackup".into(), backup.clone());
        let after: Vec<_> = decks(&host).map(|deck| (deck.name, deck.deck)).collect();
        assert_eq!(after, before, "{what}: the decks are back");
        drop(host);
        // The next start says nothing of it, and another damaged file never takes the first one's name.
        let (mut host, _said) = open(&root);
        assert!(!says(&mut host, "damaged file was kept"), "{what}");
        drop(host);
        std::fs::write(&path, &damaged).expect("damaged again");
        drop(open(&root));
        let aside = files(&root).into_iter().filter(|name| name.contains(".damaged-")).count();
        assert_eq!(aside, 2, "{what}");
    }
}

#[test]
fn a_library_that_is_busy_or_newer_is_left_where_it_is() {
    let (_dir, root) = root();
    let other = held(&root);
    assert!(!neue_store::damaged(&root), "busy is not damaged");
    drop(other);
    let newer = neue_store::open(&root).expect("opened");
    newer.pragma_update(None, "user_version", 99).expect("a later app's");
    drop(newer);
    // The app itself does not open so, and says this: the preview opens, and keeps nothing.
    let why = builder::own(Ok(&root)).unkept.expect("why nothing is kept");
    assert!(why.contains("written by a newer app"), "{why}");
    let (mut host, _said) = open(&root);
    assert!(host.app.library.is_none() && says(&mut host, "Nothing you do here will be kept"));
    assert!(!files(&root).iter().any(|name| name.contains(".damaged-")));
}

/// The window's look, what it asked of the library's thread written, and heard of.
fn turn(host: &mut Host) -> Option<Instant> {
    host.tick();
    if let Some(library) = &host.app.library {
        library.settle();
    }
    host.tick()
}

/// With Auto save off a save that failed is the person's to ask for again: what stands on the builder later was never asked for.
#[test]
fn a_save_by_hand_that_failed_is_not_made_later_unasked() {
    let (_dir, root) = root();
    let (mut host, _said) = open(&root);
    host.app.builder.prefs.auto_save = false;
    host.app.library.as_deref().expect("one").busy_timeout(Duration::from_millis(10)).expect("set");
    let other = held(&root);
    change(&mut host);
    host.edited(Outcome { edited: true, save: true, ..Outcome::default() });
    turn(&mut host);
    let shown = host.lay_out().expect("a page").placed.readings();
    let told: Vec<&str> = shown.iter().map(|r| r.value.as_str()).filter(|words| words.contains("not saved")).collect();
    assert!(told.iter().any(|words| words.contains("Save it again")), "the person is told what to do: {told:?}");
    // The note's own end is a time the window looks again at too.
    host.app.notes = neue_pages::shell::Notes::default();
    host.invalidate();
    // The library lets everybody write again, and longer than Auto save waits goes by.
    drop(other);
    for _ in 0..2 {
        turn(&mut host);
        std::thread::sleep(neue_host::AUTO_SAVE + Duration::from_millis(50));
    }
    let soon = std::time::Instant::now() + Duration::from_mins(1);
    assert!(turn(&mut host).is_none_or(|at| at > soon) && host.app.builder.dirty, "nothing is written unasked");
}

/// No backup is put back while a duel is played with another device, and what else writes its files leaves the duel and its line.
#[test]
fn a_restore_during_a_duel_across_the_network_leaves_the_duel_and_its_line() {
    use neue_pages::pages::duel::{duels::Duels, net::Role};
    let (_dir, root) = root();
    let (mut host, _said) = open(&root);
    neue_pages::backups::at_once(&mut host.app, neue_pages::library::now);
    host.app.with(|d: &mut Duels, _| d.keep_ruling(None, None, "Agreed in the first round").expect("kept"));
    neue_pages::backups::export(&mut host.app);
    let asked = host.take_window_asks();
    let [neue_pages::menus::Ask::KeepDocument { bytes, .. }] = &asked[..] else { panic!("one backup") };
    let rulings = root.read("duel/rulings.json").expect("kept");
    let first = host.app.held::<Duels>().expect("made").rulings.rulings[0].id.clone();
    host.app.with(|d: &mut Duels, _| {
        d.forget_ruling(&first);
        d.net.role = Some(Role::Host);
        d.chat = "written and not sent".into();
        d.load_results();
    });
    // What the folder has of the others now: a file of each this version cannot read is counted.
    for file in ["duel/replays/other.json", "duel/records/other.json"] {
        root.create_dir(file.rsplit_once('/').expect("its folder").0).expect("made");
        root.write(file, b"not one").expect("written");
    }
    neue_pages::backups::restore(&mut host.app, "one.nmtbackup".into(), bytes.clone());
    assert!(says(&mut host, "Leave the table first"));
    assert_eq!(host.app.held::<Duels>().expect("kept").rulings.rulings.len(), 0, "nothing was put back");
    // What else writes those files, as a sync does, leaves the duel and its line too.
    root.write("duel/rulings.json", &rulings).expect("written");
    host.app.with(|d: &mut Duels, app| d.reload(app));
    let duels = host.app.held::<Duels>().expect("kept");
    assert_eq!((duels.net.role, duels.chat.as_str()), (Some(Role::Host), "written and not sent"));
    assert_eq!(duels.rulings.rulings.len(), 1, "the ruling is back");
    let read = host.app.with(|d: &mut Duels, _| {
        d.load_replays();
        d.load_results();
        (d.library.unread, d.records.unread())
    });
    assert_eq!(read, (1, 1), "the replays and the results are read again");
}

/// A disk with no room left: the library takes no deck, and nothing is written in the folder of copies or for the next start.
fn no_room(host: &Host, root: &DataRoot) {
    let library = host.app.library.as_deref().expect("a library");
    library
        .execute_batch(
            "CREATE TEMP TRIGGER no_room BEFORE UPDATE ON main.deckEntity BEGIN SELECT RAISE(ABORT, 'database or disk is full'); END;
             CREATE TEMP TRIGGER no_room_new BEFORE INSERT ON main.deckEntity BEGIN SELECT RAISE(ABORT, 'database or disk is full'); END;",
        )
        .expect("refuses");
    root.write("recovered", b"in its way").expect("written");
}

fn room_again(host: &Host, root: &DataRoot) {
    let library = host.app.library.as_deref().expect("a library");
    library.execute_batch("DROP TRIGGER temp.no_room; DROP TRIGGER temp.no_room_new").expect("takes again");
    root.remove_file("recovered").expect("out of its way");
}

fn press(host: &mut Host, name: &str) {
    let at = host.lay_out().expect("a page").placed.press_at(name).unwrap_or_else(|| panic!("no {name}"));
    let (x, y) = (f32::midpoint(at[0], at[2]), f32::midpoint(at[1], at[3]));
    for input in
        [Input::Moved(x, y), Input::Pressed(x, y, Button::Primary, false), Input::Released(x, y, Button::Primary)]
    {
        host.dispatch(input);
    }
}

const ASKED: &str = "Close without saving?";

/// B1747: the deck was nowhere but in memory, and the window closed on it without a word.
#[test]
fn a_deck_that_could_be_kept_nowhere_holds_the_window_open_until_the_person_says() {
    for auto_save in [true, false] {
        let (_dir, root) = root();
        let (mut host, _) = open(&root);
        host.app.update_settings(|s| s.auto_save_on = auto_save);
        host.app.builder.name = "Lantern Parade".into();
        assert!(host.closes(), "with nothing owed it closes");
        let before = host.app.builder.deck.main.len();
        change(&mut host);
        no_room(&host, &root);
        assert!(!host.closes() && !host.closes(), "asked once, however often its X is pressed");
        assert!(says(&mut host, ASKED) && says(&mut host, "\u{201c}Lantern Parade\u{201d}"), "auto save {auto_save}");
        assert_eq!(says(&mut host, "the disk is full"), auto_save);
        press(&mut host, "unkept:keep");
        assert!(!host.closes_anyway() && !says(&mut host, ASKED) && !host.app.dialog_open());

        // Asked again, and let go.
        assert!(!host.closes() && says(&mut host, ASKED));
        press(&mut host, "unkept:close");
        assert!(host.closes_anyway() && !host.closes_anyway());

        // With room again nothing is asked: it is in the library, or a copy lies beside it that the next start tells of.
        room_again(&host, &root);
        assert!(host.closes() && !says(&mut host, ASKED));
        host.closing();
        assert_eq!(host.app.builder.dirty, !auto_save);
        let (mut next, _) = open(&root);
        next.restarted(&root);
        assert_eq!(next.app.builder.deck.main.len(), before + usize::from(auto_save));
        assert_eq!(says(&mut next, "Your unsaved deck was kept as"), !auto_save);
    }
}

/// Told to leave, the app leaves: a script waits for it by then and ends it by force, so nothing holds it up. Who tells it to asks before.
#[test]
fn an_app_that_was_told_to_leave_is_held_up_by_no_question() {
    let (_dir, root) = root();
    let (mut host, _) = open(&root);
    change(&mut host);
    no_room(&host, &root);
    for how in [Leaves::HandedOver, Leaves::Again] {
        host.leaves = Some(how);
        assert_eq!(host.leaving(), Some(how));
    }
    assert!(!host.keeps_the_deck() && !says(&mut host, ASKED), "asked by another program, it says no and asks nobody");
    assert!(!host.closes() && says(&mut host, ASKED));
}

/// What is kept aside for a full disk is there from a start on, whole.
#[test]
fn a_start_keeps_some_room_aside() {
    let (_dir, root) = root();
    let (mut host, _) = open(&root);
    host.restarted(&root);
    host.app.library.as_ref().expect("a library").settle();
    let size = root.size(neue_host::spare::PATH).expect("kept aside");
    assert_eq!(size, 256 * 1024);
    // A start that finds it writes it no more, and one that finds half of it makes it whole.
    root.write(neue_host::spare::PATH, b"half").expect("written");
    neue_host::spare::is_kept(&root);
    assert_eq!(root.size(neue_host::spare::PATH).expect("whole"), size);
}

/// B1902: a start that found no room keeps some aside once there is, without another start; and so does one that gave it away.
#[test]
fn room_is_kept_aside_again_as_the_app_is_looked_at_and_as_something_is_saved() {
    let (_dir, root) = root();
    // The folder it lies in cannot be made, as on a disk with no room.
    root.write("operator", b"in its way").expect("written");
    let (mut host, _) = open(&root);
    host.restarted(&root);
    let settle = |host: &Host| host.app.library.as_ref().expect("a library").settle();
    let aside = || root.size(neue_host::spare::PATH).is_ok_and(|size| size == 256 * 1024);
    settle(&host);
    assert!(!aside());
    root.remove_file("operator").expect("room is made");
    host.set_focused(true);
    settle(&host);
    assert!(aside(), "the app is looked at again");

    root.remove_file(neue_host::spare::PATH).expect("given away");
    // What was lost is still told at the next start.
    root.cut("operator/unkept", 2).expect("said");
    change(&mut host);
    host.save();
    settle(&host);
    host.tick();
    settle(&host);
    assert!(aside(), "the deck was saved");
    assert_eq!(root.size("operator/unkept").expect("there"), 2);
}

/// A duel, a talk or what was typed to Ai may be in memory alone as well, with the deck saved: they are named.
#[test]
fn whatever_else_could_not_be_kept_is_asked_about_by_its_name() {
    let (_dir, root) = root();
    let (mut host, _) = open(&root);
    host.app.with(|prep: &mut Prep, app| {
        prep.new_event(app);
        let event = prep.active().expect("an event").clone();
        prep.put_event(
            app,
            neue_core::stored::generated::PrepEvent { name: "The Lantern Op".into(), ..event },
            true,
            true,
        );
    });
    let library = host.app.library.as_deref().expect("a library");
    library
        .execute_batch(
            "CREATE TEMP TRIGGER no_room BEFORE UPDATE ON main.preferenceEntity BEGIN SELECT RAISE(ABORT, 'database or disk is full'); END;
             CREATE TEMP TRIGGER no_room_new BEFORE INSERT ON main.preferenceEntity BEGIN SELECT RAISE(ABORT, 'database or disk is full'); END;",
        )
        .expect("refuses");
    assert!(!host.closes());
    assert!(says(
        &mut host,
        "Your events could not be saved: the disk is full. Make some room, and they are saved by themselves."
    ));
    press(&mut host, "unkept:keep");
    let library = host.app.library.as_deref().expect("a library");
    library.execute_batch("DROP TRIGGER temp.no_room; DROP TRIGGER temp.no_room_new").expect("takes again");
    assert!(host.closes());
}

/// The question's third way, which needs no disk: the deck's code on the clipboard, and the window stays. Only where it is the deck.
#[test]
fn the_deck_may_be_copied_out_of_the_question_and_what_was_refused_is_said_to_be_saved_once_it_is() {
    let (_dir, root) = root();
    let (mut host, _) = open(&root);
    change(&mut host);
    no_room(&host, &root);
    assert!(!host.closes());
    press(&mut host, "unkept:copy");
    let code = neue_core::ydk::deck_exports::ydke_encode(&host.app.builder.deck);
    let copied = host.take_window_asks().into_iter().any(|ask| matches!(ask, Ask::Copy { text, .. } if text == code));
    assert!(copied && says(&mut host, ASKED), "it stands still");
    press(&mut host, "unkept:keep");
    assert!(!host.closes_anyway());
    room_again(&host, &root);
    // Nobody has to guess whether it is saved by now.
    until(&mut host, "Everything is saved now.");
    assert!(!host.app.builder.dirty && host.closes());
}

/// With Auto save off nobody saves the deck but the person, so nothing says that it is saved until they did.
#[test]
fn a_deck_only_the_person_saves_is_never_said_to_be_saved_unasked() {
    let (_dir, root) = root();
    let (mut host, _) = open(&root);
    host.app.update_settings(|settings| settings.auto_save_on = false);
    host.dispatch(Input::Tick);
    change(&mut host);
    no_room(&host, &root);
    assert!(!host.closes());
    press(&mut host, "unkept:keep");
    for _ in 0..3 {
        host.dispatch(Input::Tick);
        host.tick();
    }
    assert!(host.app.builder.dirty && !says(&mut host, "saved now"));
    room_again(&host, &root);
    for _ in 0..3 {
        host.tick();
    }
    assert!(host.app.builder.dirty && !says(&mut host, "saved now"));
}

/// A world the disk refused is not waited for by its next change: it is written as soon as the disk takes it, which is said, and until then a close
/// asks about it. Nothing else has to fail with it.
#[test]
fn a_world_that_was_refused_is_tried_again_by_itself_and_asked_about() {
    let (_dir, root) = root();
    let (mut host, _) = open(&root);
    let id = host.app.with(|worlds: &mut Worlds, app| {
        assert!(worlds.create(app, "Kiln", None, "you"));
        worlds.open.as_ref().expect("a world").id.clone()
    });
    let at = format!("world/{id}/world.json");
    let kept = root.read(&at).expect("its file");
    root.refuse_place(&at, true);
    host.app.with(|worlds: &mut Worlds, app| {
        worlds.write(app, "LANTERN.md", "# Lantern", "you").expect("its own file has room");
    });
    host.tick();
    assert!(!host.closes());
    assert!(says(&mut host, "The World could not be saved."));
    press(&mut host, "unkept:keep");
    root.refuse_place(&at, false);
    assert_eq!(root.read(&at).expect("its file"), kept, "it was refused");
    until(&mut host, "Everything is saved now.");
    assert!(String::from_utf8(root.read(&at).expect("its file")).expect("text").contains("LANTERN.md"));
    assert!(host.closes());
}

/// Ticks until the window says `words`.
fn until(host: &mut Host, words: &str) {
    let end = Instant::now() + Duration::from_mins(1);
    while !says(host, words) {
        assert!(Instant::now() < end, "never said: {words}");
        host.tick();
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// As Android puts the app down: told that nobody looks, and ended with no word.
fn put_down(mut host: Host) {
    host.save();
    host.out_of_sight();
    std::mem::forget(host);
}

fn started(root: &DataRoot) -> Host {
    let (mut host, _) = open(root);
    host.app.android = true;
    host.restarted(root);
    host
}

/// B1869: a phone asks nobody and ends the app without closing it. What the library would not take lay nowhere, and nothing said so.
#[test]
fn a_deck_the_library_refused_lies_beside_it_when_a_phone_puts_the_app_down() {
    for auto_save in [true, false] {
        let (_dir, root) = root();
        let mut host = started(&root);
        host.app.update_settings(|settings| settings.auto_save_on = auto_save);
        host.dispatch(Input::Tick);
        change(&mut host);
        let cards = host.app.builder.deck.main.len();
        no_room(&host, &root);
        root.remove_file("recovered").expect("a file beside it can be written");
        put_down(host);
        let mut next = started(&root);
        assert!(says(&mut next, "Your unsaved deck was kept as"), "Auto save {auto_save}");
        press(&mut next, "shell:note");
        assert_eq!(next.app.builder.deck.main.len(), cards, "Auto save {auto_save}");
    }
}

/// Whoever comes back to the app goes on as they were: a later change has the one copy there is, and none is left once the library takes the deck.
#[test]
fn a_copy_made_as_the_app_was_put_down_goes_once_the_library_has_the_deck() {
    let (_dir, root) = root();
    let mut host = started(&root);
    change(&mut host);
    no_room(&host, &root);
    root.remove_file("recovered").expect("a file beside it can be written");
    for n in 0..3 {
        host.save();
        host.out_of_sight();
        let copies = root.files("recovered").expect("listed");
        assert_eq!(copies.len(), 1, "{copies:?}");
        let text = String::from_utf8(root.read(&copies[0]).expect("read")).expect("text");
        let deck = neue_core::ydk::ydk_codec::parse(&text).document.deck;
        assert_eq!(deck, host.app.builder.deck, "as it is now, change {n}");
        change(&mut host);
    }
    let library = host.app.library.as_deref().expect("a library");
    library.execute_batch("DROP TRIGGER temp.no_room; DROP TRIGGER temp.no_room_new").expect("takes again");
    until(&mut host, "Everything is saved now.");
    assert!(root.files("recovered").expect("listed").is_empty() && root.is_none("operator/guard-restart.txt"));
    put_down(host);
    assert!(started(&root).app.notes.said().is_none());
}

/// Not a byte is free: no copy, no word of one, and the next start says all the same what was lost.
#[test]
fn what_was_lost_is_said_at_the_next_start_though_nothing_could_be_written() {
    const WORD: &str = "operator/guard-restart.txt";
    let (_dir, root) = root();
    let mut host = started(&root);
    until_there(&root, "operator/unkept");
    change(&mut host);
    no_room(&host, &root);
    root.refuse_place(WORD, true);
    put_down(host);
    root.refuse_place(WORD, false);
    assert!(root.is_none(WORD));
    let words = "The last time Neue closed, this could not be kept: the deck. Look at what you changed last.";
    assert!(says(&mut started(&root), words));
    until_there(&root, "operator/unkept");
    std::thread::sleep(Duration::from_millis(200));
    assert!(!says(&mut started(&root), words), "once");
}

/// Somebody came back to the app, there was room, and the deck was saved: no start may say that it is lost (reviewer A).
#[test]
fn what_was_said_to_be_lost_is_taken_back_once_it_is_kept() {
    const WORD: &str = "operator/guard-restart.txt";
    for auto_save in [true, false] {
        let (_dir, root) = root();
        let mut host = started(&root);
        until_there(&root, "operator/unkept");
        host.app.update_settings(|settings| settings.auto_save_on = auto_save);
        host.dispatch(Input::Tick);
        change(&mut host);
        no_room(&host, &root);
        root.refuse_place(WORD, true);
        host.save();
        host.out_of_sight();
        assert_eq!(root.size("operator/unkept").ok(), Some(1), "the deck, by its length");
        root.refuse_place(WORD, false);
        room_again(&host, &root);
        put_down(host);
        let mut next = started(&root);
        next.tick();
        assert!(
            next.app.notes.said().is_none(),
            "Auto save {auto_save}: {:?}",
            next.app.notes.said().map(|n| n.words().to_string())
        );
        assert!(root.files("recovered").unwrap_or_default().is_empty());
    }
}

/// Waits for what the library's own thread writes as the app opens.
fn until_there(root: &DataRoot, file: &str) {
    let end = Instant::now() + Duration::from_mins(1);
    while root.size(file).ok() != Some(256) {
        assert!(Instant::now() < end, "never there: {file}");
        std::thread::sleep(Duration::from_millis(10));
    }
}
