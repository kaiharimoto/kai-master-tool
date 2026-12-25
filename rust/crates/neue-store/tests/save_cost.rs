//! What one save costs on the disk it runs on, in milliseconds: each waits for the disk, which on a Mac empties the drive's own memory
//! (`docs/rust/R8.md`). `cargo test -p neue-store --test save_cost -- --ignored --nocapture`. It holds nothing: it is for reading.
use std::time::Instant;

use neue_core::model::deck::Deck;
use neue_profile::DataRoot;
use neue_store::{decks, prefs};

#[test]
#[ignore = "it measures a disk"]
fn what_a_save_costs() {
    const TIMES: u32 = 100;
    let dir = tempfile::tempdir().expect("a folder");
    let root = DataRoot::open_at(&dir.path().join("data")).expect("a data folder");
    let library = neue_store::open(&root).expect("a library");
    let told = |what: &str, save: &dyn Fn(u32)| {
        let mut each: Vec<f64> = (0..TIMES)
            .map(|n| {
                let begun = Instant::now();
                save(n);
                begun.elapsed().as_secs_f64() * 1000.0
            })
            .collect();
        each.sort_by(f64::total_cmp);
        println!(
            "save cost: {what}: {:.1} ms in the middle, {:.1} ms at the worst",
            each[each.len() / 2],
            each[each.len() - 1]
        );
    };
    told("a deck", &|n| {
        decks::save(&library, "d1", &format!("Deck {n}"), &Deck::default(), None, "", 1).expect("saved");
    });
    let settings = prefs::neue_ui(&library).expect("settings").value;
    told("the settings", &|_| prefs::save_neue_ui(&library, &settings).expect("saved"));
    told("a file", &|n| root.write("made-up.json", n.to_string().repeat(1000).as_bytes()).expect("written"));
    library.pragma_update(None, "fullfsync", false).expect("off");
    told("a deck, without fullfsync", &|n| {
        decks::save(&library, "d1", &format!("Deck {n}"), &Deck::default(), None, "", 1).expect("saved");
    });
}
