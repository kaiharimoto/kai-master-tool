// Put this at the end of rust/crates/neue-store/src/ends.rs. It fails at bf554e2ba.

/// Critic: used in turn by both apps, the kept library has a mark, and a sync cut off since left what it took under that mark.
#[test]
fn critic_what_a_cut_off_sync_took_does_not_outlive_its_library() {
    let dir = tempfile::tempdir().expect("a folder");
    let folder = dir.path();
    home(folder);
    let library = Connection::open(folder.join(DATABASE)).unwrap();
    crate::prefs::upsert(&library, "neue.sync.library", "mark-m").unwrap();
    drop(library);
    for (n, b) in [("sync/place.txt", "folder:p"), ("sync/state.json", "{}"), ("sync/library.txt", "mark-m")] { put(folder, n, b.as_bytes()); }
    let root = DataRoot::open_taken_at(folder).unwrap();
    assert!(matches!(start::begin(&root, "2.0.0"), Ok(Began::Kept(_))));
    root.write("backups/last-version.txt", b"2.0.0").unwrap();
    let library = Connection::open(folder.join(DATABASE)).unwrap();
    decks::save(&library, "d2", "Came", &Deck::default(), None, "", 9).unwrap();
    drop(library);
    put(folder, "sync/taken.jsonl", b"{\"device\":\"mark-m\",\"items\":{\"decks/d2.json\":{\"hash\":\"h\",\"at\":9}}}\n");
    start::ask_back(&root, "backups/before-1.3.3").unwrap();
    assert!(matches!(start::begin(&root, "2.0.0"), Ok(Began::PutBack(_))));
    assert_eq!(decks_of(&folder.join(DATABASE)), ["First"]);
    assert!(root.read("sync/taken.jsonl").is_err(), "it says d2 was agreed: the next sync takes it for deleted here");
}
