//! What a release of long ago kept under `duel/`, laid in the app's folder and opened as a person opens it: every replay is in
//! the library, is watched to its end and says its words, the duel left in play stands on the table, and nothing is passed over.
//! `NEUE_LONG_AGO` names the folder `tools/rewrite/long-ago.py` filled.

use neue_pages_common as common;

use std::fs;
use std::path::Path;

use common::table::Table;
use neue_core::duel::ai::combos::ComboBook;
use neue_core::duel::log::DuelCodec;
use neue_pages::builder::Form;

fn copied(from: &Path, to: &Path) {
    fs::create_dir_all(to).expect("a folder");
    for f in fs::read_dir(from).expect("a folder").map(|f| f.expect("a file")) {
        let at = to.join(f.file_name());
        if f.path().is_dir() {
            copied(&f.path(), &at);
        } else {
            fs::copy(f.path(), at).expect("copied");
        }
    }
}

/// The page over a copy of what was kept, `current` the replay that was the duel left in play, if any was.
fn over(kept: &Path, current: Option<&str>) -> Table {
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    let folder = t.window.dir.path().join("data/duel");
    copied(kept, &folder);
    if let Some(current) = current {
        fs::copy(kept.join("replays").join(current), folder.join("current.json")).expect("copied");
    }
    t.opened_again();
    t
}

#[test]
fn everything_a_release_of_long_ago_kept_is_opened() {
    let Some(folder) = std::env::var_os("NEUE_LONG_AGO") else { return };
    let kept = Path::new(&folder).join("kept/duel");
    let mut names: Vec<String> = fs::read_dir(kept.join("replays"))
        .expect("replays")
        .map(|f| f.expect("a file").file_name().into_string().expect("a name"))
        .collect();
    names.sort();
    for current in names.iter().take(6) {
        let t = over(&kept, Some(current));
        let was =
            DuelCodec::decode(&fs::read_to_string(kept.join("replays").join(current)).expect("read")).expect("a duel");
        let game = t.duel().game.as_ref().expect("the duel left in play stands on the table");
        assert_eq!(
            (&game.entries, game.cursor),
            (&was.entries, usize::try_from(was.cursor).expect("a place")),
            "{current}"
        );
        assert!(!t.window.mentions("could not be read") && !t.window.mentions("set aside"), "{:?}", t.window.said());
    }
    let mut t = over(&kept, None);
    t.click("duel:bar:replays");
    common::bench::until(&mut t, "the library", |t| !t.duel().library.is_reading());
    assert_eq!((t.duel().library.replays.len(), t.duel().library.unread), (names.len(), 0));
    t.window.key("escape");
    for name in &names {
        let id = name.trim_end_matches(".json");
        assert!(t.duels(|d, _| d.open_replay(id, None)), "{id} is opened");
        let steps = t.duel().replay.as_ref().expect("a replay").record.entries.len();
        for at in [steps, steps / 2] {
            t.duels(|d, _| d.seek(at));
            t.still();
            let r = t.duel().replay.as_ref().expect("a replay");
            assert_eq!(r.at, at, "{id}");
            assert!(t.window.says(&format!("{at} of {steps}")), "{id}: {:?}", t.window.said());
        }
        println!("{id}: {steps} steps, {} struck", t.duel().replay.as_ref().expect("a replay").refused.len());
        t.duels(|d, _| d.close_replay());
    }
    assert_eq!(t.duel().rulings.rulings.len(), if kept.join("rulings.json").exists() { 2 } else { 0 });
    let records = fs::read_dir(kept.join("records")).map_or(0, Iterator::count);
    assert_eq!(t.duel().records.results.len(), records);
    // Nothing kept was written over by being looked at.
    let folder = t.window.dir.path().join("data/duel");
    for sort in ["replays", "combos", "records", "puzzles"] {
        for f in fs::read_dir(kept.join(sort)).into_iter().flatten().map(|f| f.expect("a file")) {
            let now = fs::read(folder.join(sort).join(f.file_name())).expect("still there");
            assert_eq!(now, fs::read(f.path()).expect("read"), "{sort}/{:?}", f.file_name());
        }
    }
    let book = fs::read_to_string(folder.join("combos/d0.json")).expect("combos");
    assert!(!ComboBook::decode(&book).combos.is_empty());
}
