//! What is open on a page here and was changed on another device (B1382 to B1384): the next edit here is made on what came, and what is
//! written here and not saved yet is not written over. Nothing either device did is lost.

use super::*;
use crate::pages::duel::duels::Duels;
use crate::world::Worlds;
use neue_core::duel::log::{DuelCodec, DuelGame, DuelHeader};
use neue_core::duel::replay::replays;
use neue_core::world::world::{Board, BoardKind, World};
use neue_core::world::world_api::Shown;
use neue_core::world::world_codec;

/// What of `path` is kept aside on the desk, whoever wrote it.
fn aside(pair: &Pair, folder: &str) -> Vec<String> {
    let kept = pair.desk.dir.path().join("data/sync/kept").join(folder);
    let files = std::fs::read_dir(kept).into_iter().flatten().flatten();
    files.map(|file| std::fs::read_to_string(file.path()).expect("read")).collect()
}

#[test]
fn a_note_made_in_an_open_replay_is_put_beside_the_other_devices_note() {
    const AT: &str = "duel/replays/r7.json";
    let pair = Pair::new();
    let header = DuelHeader { id: "made-up".into(), seed: 5, ..DuelHeader::default() };
    let game = DuelGame::start(&header, 0).expect("a duel");
    let record = game.record("Made up", None, None, 1);
    pair.desk.write(AT, &DuelCodec::encode(&record).expect("written"));
    pair.settle();
    pair.desk.app.borrow_mut().with(|duels: &mut Duels, _| assert!(duels.open_replay("r7", None)));
    let said = replays::annotate(&record, 0, "Said on the phone", Some(0)).expect("a note");
    pair.phone.write(AT, &DuelCodec::encode(&said).expect("written"));
    pair.sync(&pair.phone);
    pair.sync(&pair.desk);
    pair.desk.app.borrow_mut().with(|duels: &mut Duels, _| duels.annotate("Said at the desk"));
    let now = pair.desk.read(AT).expect("there");
    assert!(now.contains("Said on the phone") && now.contains("Said at the desk"), "{now}");
    pair.settle();
}

/// The desk with a world open, and `a.js` in its editor.
fn world_open() -> Pair {
    let pair = Pair::new();
    let world = World { title: "Made up".into(), open: Some("a.js".into()), ..World::new("w1", "Made up") };
    pair.desk.write("world/w1/world.json", &world_codec::encode(&world).expect("written"));
    pair.desk.write("world/w1/files/a.js", "// at first\n");
    pair.settle();
    pair.desk.app.borrow_mut().with(|worlds: &mut Worlds, app| {
        worlds.reload(app);
        assert!(worlds.open_world(app, "w1"));
        assert_eq!(worlds.editor_text, "// at first\n");
    });
    pair
}

#[test]
fn a_board_and_a_file_that_came_are_on_the_screen_before_the_sync_has_ended() {
    let pair = world_open();
    let board = Board { title: "Pinned on the phone".into(), ..Board::new("phone") };
    let there = world_codec::decode(pair.phone.read("world/w1/world.json").as_deref()).expect("a world");
    pair.phone.write("world/w1/world.json", &world_codec::encode(&there.put(&board)).expect("written"));
    pair.phone.write("world/w1/files/a.js", "// from the phone\n");
    pair.sync(&pair.phone);
    // No page is told that the sync has ended here.
    pair.sync(&pair.desk);
    pair.desk.app.borrow_mut().with(|worlds: &mut Worlds, app| {
        assert_eq!(worlds.editor_text, "// from the phone\n");
        let kind = BoardKind::of("markdown").expect("a kind");
        let words = |words: &str| words.to_string();
        let asked = Shown {
            id: Some(words("desk")),
            title: words("Pinned at the desk"),
            kind,
            payload: words("words"),
            note: words(""),
        };
        worlds.put_board(app, &asked, "markdown", "you", true).expect("pinned");
    });
    let now = world_codec::decode(pair.desk.read("world/w1/world.json").as_deref()).expect("a world");
    let titles: Vec<&str> = now.boards.iter().map(|b| b.title.as_str()).collect();
    assert_eq!(titles, ["Pinned on the phone", "Pinned at the desk"]);
}

#[test]
fn words_in_the_worlds_editor_that_are_not_saved_are_not_written_over_what_came_unsaid() {
    let pair = world_open();
    pair.desk.app.borrow_mut().with(|worlds: &mut Worlds, _| worlds.person_edited("// from the desk\n".to_string()));
    pair.phone.write("world/w1/files/a.js", "// from the phone\n");
    pair.sync(&pair.phone);
    pair.sync(&pair.desk);
    assert_eq!(pair.desk.read("world/w1/files/a.js").as_deref(), Some("// at first\n"), "it waits");
    assert!(pair.desk.app.borrow_mut().with(|worlds: &mut Worlds, app| worlds.keep_editor(app)));
    pair.sync(&pair.desk);
    assert_eq!(pair.desk.read("world/w1/files/a.js").as_deref(), Some("// from the desk\n"));
    assert_eq!(aside(&pair, "world/w1/files"), ["// from the phone\n"]);
    pair.settle();
}
