/// Writes and deletions in no order over names that differ in capitals alone, on a disk that has one file for both and one that
/// has two: nothing that nobody deleted is gone from the phone, no sync stops, and it comes to rest.
#[test]
fn names_that_fold_shaken() {
    if cfg!(any(windows, target_os = "macos")) {
        return;
    }
    let names = ["Notes.md", "notes.md", "NOTES.md", "Dir/a.md", "dir/a.md", "dir/B.md", "DIR/b.md", "k.md"];
    for seed in 0..150u64 {
        let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut dice = |n: usize| {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            (x >> 20) as usize % n
        };
        let mut pair = Pair::new();
        pair.desk.folds = true;
        // What the phone holds, as it was written there; its disk has a file for every name.
        let mut held = BTreeMap::new();
        for step in 0..14 {
            let name = names[dice(names.len())];
            let at = format!("world/w/files/{name}");
            let clash = held.keys().any(|k: &String| k.starts_with(&format!("{name}/")) || name.starts_with(&format!("{k}/")));
            match dice(4) {
                0 | 1 if !clash => {
                    let text = format!("{name} {seed} {step}");
                    pair.phone.write(&at, &text);
                    held.insert(name.to_string(), text);
                }
                2 if held.remove(name).is_some() => {
                    pair.phone.root.remove_file(&at).expect("removed");
                    // An empty folder is no file's: taken away, so that a file may have its name.
                    if let Some((folder, _)) = at.rsplit_once('/')
                        && folder != "world/w/files"
                        && pair.phone.root.list(folder).expect("listed").is_empty()
                    {
                        std::fs::remove_dir(pair.phone.root.file_path(folder).expect("inside")).expect("empty");
                    }
                }
                _ => {}
            }
            if dice(2) == 0 {
                pair.sync(&pair.phone);
            }
            if dice(2) == 0 {
                pair.sync(&pair.desk);
            }
            assert_eq!(world(&pair.phone), held, "{seed} {step}");
        }
        for _ in 0..5 {
            pair.sync(&pair.phone);
            pair.sync(&pair.desk);
        }
        assert_eq!(world(&pair.phone), held, "{seed}");
        let desk = world(&pair.desk);
        assert!(desk.iter().all(|(name, text)| held.get(name) == Some(text)), "{seed}: {desk:?} of {held:?}");
        assert!(pair.sync(&pair.phone).nothing() && pair.sync(&pair.desk).nothing(), "{seed} rests");
    }
}

