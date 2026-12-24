//! Critic A: goes at the end of rust/crates/neue-ai/tests/swarm.rs. Both fail at 5c6765315.

#[test]
fn zz_a_keep_whose_journal_cannot_be_written_never_lands() {
    let bed = bed();
    let c = bed.campaign("deck-nojournal");
    bed.brains.book(&c.deck, Vec::new());
    advisor(&bed, "keep");
    let d = adding(&c, &principle("principle-1"));
    bed.put(&d);
    let path = bed.room.root.file_path(&format!("ai/{}", swarm_paths::journal(&c.id))).expect("a path");
    std::fs::create_dir_all(&path).expect("in its place");
    let said = bed.judge(&d);
    let left = read(bed.files(), &c.deck).entries.len();
    assert_eq!(left, 0, "said {said:?}, state {}, journal {:?}", bed.state(&d), bed.outcomes(&c.id));
}

#[test]
fn zz_marks_that_cannot_be_read_are_not_taken_for_none() {
    let bed = bed();
    bed.brains.book("deck-marks", vec![principle("principle-1")]);
    let path = bed.room.root.file_path(&format!("ai/{}", neue_core::ai::brain::sleep::sleep::archive_path("deck-marks"))).expect("a path");
    std::fs::create_dir_all(&path).expect("in its place");
    let r = Sleep::new((*bed.room.crews).clone(), bed.brains.clone(), true).light("deck-marks");
    assert!(r.is_err(), "it slept on a brain it could not read whole");
}
