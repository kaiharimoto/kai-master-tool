//! What is open on a page here and was changed on another device (B1382 to B1384): the next edit here is made on what came, and what is
//! written here and not saved yet is not written over. Nothing either device did is lost.

use std::sync::Arc;

use super::*;
use crate::pages::duel::duels::Duels;
use crate::present::holder::Presentations;
use crate::world::Worlds;
use neue_core::duel::log::{DuelCodec, DuelGame, DuelHeader};
use neue_core::duel::replay::replays;
use neue_core::present::present_codec;
use neue_core::present::present_model::Presentation;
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

/// `body`, while nothing can be put in the place of the desk's file `at`: a folder of its name stands there.
fn held_back(pair: &Pair, at: &str, body: impl FnOnce()) {
    let file = pair.desk.dir.path().join("data").join(at);
    let aside = file.with_extension("aside");
    std::fs::rename(&file, &aside).expect("aside");
    std::fs::create_dir(&file).expect("a folder");
    body();
    std::fs::remove_dir(&file).expect("gone");
    std::fs::rename(&aside, &file).expect("back");
}

fn pin(pair: &Pair, id: &str) {
    let kind = BoardKind::of("markdown").expect("a kind");
    let asked =
        Shown { id: Some(id.to_string()), title: id.to_string(), kind, payload: "words".into(), note: String::new() };
    pair.desk.app.borrow_mut().with(|worlds: &mut Worlds, app| {
        worlds.put_board(app, &asked, "markdown", "you", true).expect("pinned");
    });
}

fn boards(w: &World) -> Vec<String> {
    w.boards.iter().map(|b| b.title.clone()).collect()
}

/// What the disk refused of a world, and then another file of it comes: the folder is read again, and the board is still there.
#[test]
fn a_refused_board_stays_where_something_else_of_a_world_came() {
    const AT: &str = "world/w1/world.json";
    let pair = world_open();
    let on_screen =
        || pair.desk.app.borrow_mut().with(|worlds: &mut Worlds, _| boards(worlds.open.as_ref().expect("open")));
    let read_again = || pair.desk.app.borrow_mut().with(|worlds: &mut Worlds, app| worlds.reload(app));
    held_back(&pair, AT, || pin(&pair, "first"));
    pair.phone.write("world/w1/files/b.js", "// from the phone\n");
    pair.sync(&pair.phone);
    pair.sync(&pair.desk);
    read_again();
    assert_eq!(on_screen(), ["first"]);
    // What came for the world itself waits.
    let there = world_codec::decode(pair.phone.read(AT).as_deref()).expect("a world");
    let board = Board { title: "Pinned on the phone".into(), ..Board::new("phone") };
    pair.phone.write(AT, &world_codec::encode(&there.put(&board)).expect("written"));
    pair.sync(&pair.phone);
    pair.sync(&pair.desk);
    read_again();
    assert_eq!(on_screen(), ["first"]);
    // The next change writes all of it.
    pin(&pair, "second");
    let now = world_codec::decode(pair.desk.read(AT).as_deref()).expect("a world");
    assert_eq!(boards(&now), ["first", "second"]);
}

/// A sync that ended between the screen and the file: what is on the screen is nobody's edit, and the next sync writes the file.
#[test]
fn what_is_on_the_screen_and_not_in_its_file_yet_is_taken_by_the_next_sync() {
    const AT: &str = "world/w1/world.json";
    const REPLAY: &str = "duel/replays/r7.json";
    let pair = world_open();
    let header = DuelHeader { id: "made-up".into(), seed: 5, ..DuelHeader::default() };
    let record = DuelGame::start(&header, 0).expect("a duel").record("Made up", None, None, 1);
    pair.desk.write(REPLAY, &DuelCodec::encode(&record).expect("written"));
    pair.settle();
    pair.desk.app.borrow_mut().with(|duels: &mut Duels, _| assert!(duels.open_replay("r7", None)));
    // A note the disk refused is an edit, though: what came waits for it.
    held_back(&pair, REPLAY, || {
        pair.desk.app.borrow_mut().with(|duels: &mut Duels, _| duels.annotate("Said at the desk"));
    });
    let text = DuelCodec::encode(&record).expect("written");
    assert!(!window::may_take(&mut pair.desk.app.borrow_mut(), REPLAY, &text));
    pair.desk.app.borrow_mut().with(|duels: &mut Duels, _| {
        duels.close_replay();
        assert!(duels.open_replay("r7", None));
    });
    let said = replays::annotate(&record, 0, "Said on the phone", Some(0)).expect("a note");
    let there = world_codec::decode(pair.phone.read(AT).as_deref()).expect("a world");
    let world = there.put(&Board { title: "Pinned on the phone".into(), ..Board::new("phone") });
    let came =
        [(REPLAY, DuelCodec::encode(&said).expect("written")), (AT, world_codec::encode(&world).expect("written"))];
    for (at, text) in &came {
        assert!(window::may_take(&mut pair.desk.app.borrow_mut(), at, text), "{at}");
        pair.phone.write(at, text);
    }
    pair.sync(&pair.phone);
    pair.sync(&pair.desk);
    for (at, text) in &came {
        assert_eq!(pair.desk.read(at).as_ref(), Some(text), "{at}");
    }
    pair.settle();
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

#[test]
fn an_edit_made_in_a_presentation_before_the_sync_ends_is_made_on_what_came() {
    const AT: &str = "present/p7.json";
    let pair = Pair::new();
    let made = |slides: &str| {
        present_codec::decode(Some(&format!(r#"{{"id":"p7","name":"Made up","slides":[{slides}],"updatedAt":1}}"#)))
    };
    let first = made(r#"{"id":"s1"}"#).expect("a presentation");
    let put = |device: &Device, p: &Presentation| device.write(AT, &present_codec::encode(p).expect("written"));
    let now = |device: &Device| present_codec::decode(device.read(AT).as_deref()).expect("a presentation");
    put(&pair.desk, &first);
    pair.settle();
    let edits = |name: &str, written: bool| {
        pair.desk.app.borrow_mut().with(|present: &mut Presentations, _| {
            present.rename(name);
            if written {
                present.flush_now();
            }
        });
    };
    pair.desk.app.borrow_mut().with(|present: &mut Presentations, _| {
        present.ensure_loaded();
        let own = present.library.iter().find(|p| p.id == "p7").map(Arc::clone).expect("there");
        present.open_it(&own);
    });
    put(&pair.phone, &Presentation { updated_at: 2, ..made(r#"{"id":"s1"},{"id":"s2"}"#).expect("a presentation") });
    pair.sync(&pair.phone);
    pair.sync(&pair.desk);
    edits("Named at the desk", true);
    assert_eq!((now(&pair.desk).name.as_str(), now(&pair.desk).slides.len()), ("Named at the desk", 2));
    pair.settle();
    // One not written yet is not written over: what came waits, and is kept beside it.
    put(&pair.phone, &Presentation { name: "On the phone".into(), ..now(&pair.phone) });
    pair.sync(&pair.phone);
    edits("Again", false);
    pair.sync(&pair.desk);
    edits("Again", true);
    assert_eq!(now(&pair.desk).name, "Again");
    pair.sync(&pair.desk);
    assert!(aside(&pair, "present").iter().any(|text| text.contains("On the phone")));
}
