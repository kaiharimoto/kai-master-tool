//! The duel in play kept away from the window (`Duels.save`): in order, its last move always, and why not said once.

use neue_pages_common as common;

use std::fs;
use std::path::PathBuf;

use common::table::Table;
use neue_core::duel::log::DuelCodec;
use neue_pages::shell::Waker;

/// A table whose duel is written on a thread, as the app's window has it.
fn away() -> Table {
    let mut t = Table::desk();
    let waker: Waker = t.window.hands.app.waker.clone();
    t.window.hands.app.builder.away = Some(waker);
    t.duels(|d, app| d.reload(app));
    t
}

fn file(t: &Table) -> PathBuf {
    t.window.dir.path().join("data").join("duel").join("current.json")
}

#[test]
fn the_last_move_is_always_kept_and_none_lands_over_a_later_one() {
    let mut t = away();
    let mut last = 0;
    for n in 0..200 {
        t.played("lp -10");
        if n % 7 == 0 {
            let there = DuelCodec::decode(&fs::read_to_string(file(&t)).expect("kept")).expect("a whole duel").cursor;
            assert!(there >= last, "{there} after {last}");
            last = there;
        }
    }
    assert!(t.duels(|d, _| d.close()));
    assert_eq!(fs::read_to_string(file(&t)).expect("kept"), t.log());
}

#[test]
fn a_table_put_away_has_kept_its_last_move() {
    let mut t = away();
    t.played("lp -700");
    let log = t.log();
    t.opened_again();
    assert_eq!(t.log(), log);
}

#[test]
fn why_it_is_not_kept_is_said_once_and_it_is_tried_again_as_the_app_closes() {
    let mut t = away();
    assert!(t.duels(|d, _| d.close()));
    let there = fs::read(file(&t)).expect("kept");
    // A folder stands where it goes.
    fs::remove_file(file(&t)).expect("gone");
    fs::create_dir_all(file(&t).join("in the way")).expect("made");
    let mut said = 0;
    for _ in 0..3 {
        t.played("lp -100");
        assert!(!t.duels(|d, _| d.close()), "it cannot be");
        t.still();
        said += usize::from(t.note().starts_with("The duel could not be kept: "));
        // Read, and put away.
        let read = t.note();
        t.window.hands.app.notes.over(&read);
    }
    assert_eq!(said, 1);
    fs::remove_dir_all(file(&t)).expect("gone");
    fs::write(file(&t), there).expect("as it was");
    assert!(t.duels(|d, _| d.close()), "it was still owed");
    assert_eq!(fs::read_to_string(file(&t)).expect("kept"), t.log());
    // What was said of it is so no more.
    t.window.hands.app.failed("The duel could not be kept: the disk is full");
    t.still();
    assert_eq!(t.note(), "");
    // Kept since, it is said again if it goes wrong again.
    fs::remove_file(file(&t)).expect("gone");
    fs::create_dir_all(file(&t).join("in the way")).expect("made");
    t.played("lp -100");
    t.duels(|d, _| d.close());
    t.still();
    assert!(t.note().starts_with("The duel could not be kept: "), "{}", t.note());
}

#[test]
fn a_move_still_on_its_way_never_lands_over_a_duel_put_back() {
    let mut t = away();
    let was = t.log();
    for _ in 0..50 {
        t.played("lp -10");
    }
    // As a backup is put back: what is owed is written first, then its files, then they are read.
    assert!(t.duels(|d, _| d.close()));
    fs::write(file(&t), &was).expect("put back");
    t.duels(|d, app| d.reload(app));
    assert!(t.duels(|d, _| d.close()));
    assert_eq!(t.log(), was);
    assert_eq!(fs::read_to_string(file(&t)).expect("there"), was);
}

/// A fork holds the table it began on, which crosses to the thread as its text.
#[test]
fn a_duel_played_on_from_a_table_is_kept_as_it_is() {
    let mut t = away();
    t.key("d");
    let mut header = common::table::header(&t.window);
    header.id = "made-up fork".into();
    header.start = Some(t.state());
    t.duels(|d, app| d.start(app, &header));
    t.played("lp -700");
    assert!(t.duels(|d, _| d.close()));
    let log = t.log();
    assert!(log.contains("\"start\""), "{log}");
    assert_eq!(fs::read_to_string(file(&t)).expect("kept"), log);
}
