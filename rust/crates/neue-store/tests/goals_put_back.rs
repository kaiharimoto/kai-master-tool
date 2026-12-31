//! A deck's goals out of a backup are joined with what is there: neither the person's word since nor what was tried since is lost to it. The
//! deck and its goals are made up.

use neue_core::ai::goal::record::{self, DROPPED, GoalBook, OPEN, PERSON, Piece};
use neue_profile::DataRoot;
use neue_store::backup;

#[test]
fn a_restore_joins_a_decks_goals_with_what_was_decided_since() {
    let folder = tempfile::tempdir().expect("a temporary folder");
    let root = DataRoot::open_at(&folder.path().join("data")).expect("a data folder");
    let connection = neue_store::open(&root).expect("the database");
    let path = format!("ai/{}", record::path("deck-1"));
    let keeps = |book: &GoalBook| {
        root.create_dir("ai/goals").expect("made");
        root.write(&path, record::write(book).expect("finite").as_bytes()).expect("kept");
    };
    let mut book = GoalBook::new("deck-1");
    let goal = record::goal(PERSON, "Win going second", "", "", 10);
    let lost = record::goal(PERSON, "Learn the mirror", "", "", 11);
    book.goals.extend([("g".to_string(), goal.clone()), ("lost".to_string(), lost)]);
    keeps(&book);
    let made = backup::Made { version: "2.0.0", reason: "By hand", device: "Desk", at: 1_798_243_200_000 };
    let bytes = backup::write(&connection, &root, &made).expect("a backup");
    // Since then it was worked on and put aside, and another goal was lost.
    let mut tried = goal;
    let piece = Piece { at: 25, run: "n".into(), did: "Looked".into(), found: vec![], refused: vec![], outside: false };
    tried.tried.insert("n/1".into(), piece);
    let aside = record::dropped_by(&tried, PERSON, "Enough", "p", 30).expect("theirs");
    book.goals = [("g".to_string(), aside)].into();
    keeps(&book);
    let read = backup::read(&bytes).expect("read");
    let done = backup::restore(&connection, &root, &read, 40).expect("restored");
    assert!(done.left.is_empty(), "{:?}", done.left);
    let text = String::from_utf8(root.read(&path).expect("there")).expect("text");
    let now = record::read(&text).expect("a book");
    assert_eq!((now.goals["g"].state.as_str(), now.goals["g"].tried.len()), (DROPPED, 1));
    assert_eq!(now.goals["lost"].state, OPEN, "what only the backup has comes back");
}
