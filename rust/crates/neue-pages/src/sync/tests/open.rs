//! What stands open here while a sync brings another device's version of it: a presentation in the editor, a replay on the table and
//! a file in the World's editor. The next change is made to what came, and never written over it, though the sync goes on (B1380's kin).

use super::*;
use crate::backups;
use crate::effects::Effects;
use crate::pages::duel::Duels;
use crate::present::holder::Presentations;
use crate::world::Worlds;
use neue_core::duel::log::{DuelCodec, DuelGame, DuelHeader, DuelRecord};
use neue_core::duel::replay::replays;
use neue_core::present::present_codec;
use neue_core::present::present_model::Presentation;
use neue_core::world::world::{Board, BoardKind, World};
use neue_core::world::world_api::Shown;
use neue_core::world::world_codec;

/// `at` on both devices, and `from` in it made `to` on the phone, on its way to the desk.
fn changed(pair: &Pair, at: &str, from: &str, to: &str) {
    pair.settle();
    let was = pair.phone.read(at).expect("on the phone");
    assert!(was.contains(from), "{was}");
    pair.phone.write(at, &was.replace(from, to));
    pair.sync(&pair.phone);
}

/// What the desk put aside of `at`'s folder.
fn aside(pair: &Pair, folder: &str) -> Vec<String> {
    let kept = std::fs::read_dir(pair.desk.dir.path().join("data/sync/kept").join(folder));
    kept.into_iter().flatten().flatten().map(|file| std::fs::read_to_string(file.path()).expect("read")).collect()
}

fn deck_of_slides(name: &str) -> Presentation {
    let text = format!(r#"{{"id":"p1","name":"{name}","updatedAt":5,"slides":[{{"id":"s-one"}}]}}"#);
    present_codec::decode(Some(&text)).expect("a presentation")
}

const TALK: &str = "present/p1.json";

fn present<T>(device: &Device, does: impl FnOnce(&mut Presentations) -> T) -> T {
    device.app.borrow_mut().with(|present: &mut Presentations, _| does(present))
}

#[test]
fn an_edit_of_an_open_presentation_is_made_to_what_came() {
    let pair = Pair::new();
    present(&pair.desk, |present| {
        present.ensure_loaded();
        present.create(deck_of_slides("As it was"));
        present.flush_now();
    });
    changed(&pair, TALK, "s-one", "s-phone");
    // The sync has put it there, and goes on: nothing has told the page yet.
    pair.sync(&pair.desk);
    present(&pair.desk, |present| {
        present.rename("Renamed at the desk");
        present.flush_now();
    });
    let now = pair.desk.read(TALK).expect("there");
    assert!(now.contains("s-phone") && now.contains("Renamed at the desk"), "{now}");
}

#[test]
fn an_edit_of_a_presentation_not_written_yet_waits_beside_what_came() {
    let pair = Pair::new();
    present(&pair.desk, |present| {
        present.ensure_loaded();
        present.create(deck_of_slides("As it was"));
        present.flush_now();
    });
    changed(&pair, TALK, "As it was", "Named on the phone");
    present(&pair.desk, |present| present.rename("Named at the desk"));
    pair.sync(&pair.desk);
    present(&pair.desk, Presentations::flush_now);
    assert_eq!(pair.sync(&pair.desk).aside, [TALK]);
    assert!(pair.desk.read(TALK).expect("there").contains("Named at the desk"));
    assert!(aside(&pair, "present").iter().any(|text| text.contains("Named on the phone")));
    pair.settle();
}

#[test]
fn a_note_on_an_open_replay_goes_into_what_came() {
    let pair = Pair::new();
    let at = "duel/replays/r1.json";
    let record = DuelRecord { name: "Long game".into(), saved: 5, ..DuelRecord::default() };
    pair.desk.write(at, &DuelCodec::encode(&record).expect("written"));
    pair.desk.app.borrow_mut().with(|duels: &mut Duels, _| assert!(duels.open_replay("r1", None)));
    changed(&pair, at, "Long game", "Named on the phone");
    pair.sync(&pair.desk);
    pair.desk.app.borrow_mut().with(|duels: &mut Duels, _| duels.annotate("Noted at the desk"));
    let now = pair.desk.read(at).expect("there");
    assert!(now.contains("Named on the phone") && now.contains("Noted at the desk"), "{now}");
}

#[test]
fn the_worlds_editor_shows_what_came_and_keeps_what_is_typed() {
    let pair = Pair::new();
    let id = pair.desk.app.borrow_mut().with(|worlds: &mut Worlds, app| {
        assert!(worlds.create(app, "Lamps", None, "you"));
        worlds.open.as_ref().expect("open").id.clone()
    });
    let (at, record) = (format!("world/{id}/files/README.md"), format!("world/{id}/world.json"));
    pair.desk.app.borrow_mut().with(|worlds: &mut Worlds, _| worlds.show_file(Some("README.md".into())));
    changed(&pair, &at, "# Lamps", "# Lamps, by the phone");
    changed(&pair, &record, "Lamps", "Lanterns");
    pair.sync(&pair.desk);
    pair.desk.app.borrow_mut().with(|worlds: &mut Worlds, app| {
        assert!(worlds.editor_text.contains("by the phone"), "{}", worlds.editor_text);
        worlds.person_edited(format!("{}\nMore at the desk", worlds.editor_text));
        assert!(worlds.keep_editor(app));
    });
    assert!(pair.desk.read(&at).expect("there").contains("by the phone"));
    assert!(pair.desk.read(&record).expect("there").contains("Lanterns"), "its record is written on from what came");

    // Typed and not saved: it is not written over, and what came is kept beside it.
    changed(&pair, &at, "by the phone", "by the phone again");
    pair.desk.app.borrow_mut().with(|worlds: &mut Worlds, _| worlds.person_edited("Typed at the desk".into()));
    pair.sync(&pair.desk);
    pair.desk.app.borrow_mut().with(|worlds: &mut Worlds, app| assert!(worlds.keep_editor(app)));
    pair.sync(&pair.desk);
    assert_eq!(pair.desk.read(&at).as_deref(), Some("Typed at the desk"));
    assert!(aside(&pair, &format!("world/{id}/files")).iter().any(|text| text.contains("by the phone again")));
}

/// Two worlds, the first of them open with `path` in its editor, and what `at` holds.
fn world_open(pair: &Pair, path: &str, at: &str) {
    for id in ["w1", "w2"] {
        let at = format!("world/{id}/world.json");
        pair.desk.write(&at, &world_codec::encode(&World::new(id, "Made up")).expect("written"));
    }
    pair.desk.write(at, "// at first\n");
    pair.settle();
    // The written effects are every world's, where the app has read them.
    pair.desk.app.borrow_mut().with(|_: &mut Effects, _| ());
    pair.desk.app.borrow_mut().with(|worlds: &mut Worlds, app| {
        worlds.reload(app);
        assert!(worlds.open_world(app, "w1"));
        worlds.show_file(Some(path.into()));
        assert_eq!(worlds.editor_text, "// at first\n", "{path}");
    });
}

/// The editor writes in more than a world's own files: an app's code, and a written effect.
#[test]
fn an_apps_code_and_an_effect_in_the_editor_are_what_came() {
    let places = [
        ("apps/made-up/main.js", "world/w1/apps/made-up/main.js"),
        ("lib/effects/900000001.js", "effects/900000001.js"),
    ];
    for (path, at) in places {
        let pair = Pair::new();
        world_open(&pair, path, at);
        changed(&pair, at, "at first", "from the phone");
        pair.sync(&pair.desk);
        let shown = || pair.desk.app.borrow_mut().with(|worlds: &mut Worlds, _| worlds.editor_text.clone());
        assert_eq!(shown(), "// from the phone\n", "{at}");
        // Typed and not saved: what came next waits.
        pair.desk.app.borrow_mut().with(|worlds: &mut Worlds, _| worlds.person_edited("// typed\n".into()));
        changed(&pair, at, "from the phone", "again");
        pair.sync(&pair.desk);
        assert_eq!(pair.desk.read(at).as_deref(), Some("// from the phone\n"), "{at}");
        assert_eq!(shown(), "// typed\n", "{at}");
    }
}

#[test]
fn a_board_is_pinned_beside_the_other_devices_in_the_open_world_and_in_one_opened_before_the_sync_ends() {
    let pair = Pair::new();
    world_open(&pair, "a.js", "world/w1/files/a.js");
    for id in ["w1", "w2"] {
        let at = format!("world/{id}/world.json");
        let there = world_codec::decode(pair.phone.read(&at).as_deref()).expect("a world");
        let board = Board { title: "Pinned on the phone".into(), ..Board::new("phone") };
        pair.phone.write(&at, &world_codec::encode(&there.put(&board)).expect("written"));
    }
    pair.sync(&pair.phone);
    pair.sync(&pair.desk);
    for id in ["w1", "w2"] {
        pair.desk.app.borrow_mut().with(|worlds: &mut Worlds, app| {
            assert!(worlds.open.as_ref().is_some_and(|w| w.id == id) || worlds.open_world(app, id));
            assert!(pins(worlds, app, "Pinned at the desk"));
        });
        let now = world_codec::decode(pair.desk.read(&format!("world/{id}/world.json")).as_deref()).expect("a world");
        assert_eq!(boards(&now), ["Pinned on the phone", "Pinned at the desk"], "{id}");
    }
}

/// Pins a board of this name in the open world.
fn pins(worlds: &mut Worlds, app: &mut App, title: &str) -> bool {
    let asked = Shown {
        id: None,
        title: title.into(),
        kind: BoardKind::of("markdown").expect("a kind"),
        payload: "words".into(),
        note: String::new(),
    };
    worlds.put_board(app, &asked, "markdown", "you", true).is_ok()
}

/// `does`, while the disk takes nothing in the desk's `folder`: it is not there.
fn refused(pair: &Pair, folder: &str, does: impl FnOnce(&mut App)) {
    let at = pair.desk.dir.path().join("data").join(folder);
    let away = at.with_extension("away");
    std::fs::rename(&at, &away).expect("away");
    std::fs::write(&at, "in its place").expect("a file");
    does(&mut pair.desk.app.borrow_mut());
    std::fs::remove_file(&at).expect("gone");
    std::fs::rename(&away, &at).expect("back");
}

fn boards(w: &World) -> Vec<&str> {
    w.boards.iter().map(|b| b.title.as_str()).collect()
}

/// A board the disk refused is on the screen alone: neither the other device's world nor the folder read again takes it away there, and
/// a backup does.
#[test]
fn a_board_the_disk_refused_stays_in_the_world_until_a_backup_is_put_back() {
    let pair = Pair::new();
    world_open(&pair, "a.js", "world/w1/files/a.js");
    refused(&pair, "world/w1", |app| {
        app.with(|worlds: &mut Worlds, app| pins(worlds, app, "Pinned at the desk"));
    });
    let shown = || {
        let app = &mut pair.desk.app.borrow_mut();
        app.with(|worlds: &mut Worlds, _| boards(worlds.open.as_ref().expect("open")).join(", "))
    };
    assert_eq!(shown(), "Pinned at the desk");
    changed(&pair, "world/w1/files/a.js", "at first", "from the phone");
    changed(&pair, "world/w1/world.json", "Made up", "Named on the phone");
    pair.sync(&pair.desk);
    pair.desk.app.borrow_mut().with(|worlds: &mut Worlds, app| worlds.reload(app));
    assert_eq!(shown(), "Pinned at the desk");
    assert!(!pair.desk.read("world/w1/world.json").expect("there").contains("Named on the phone"), "it waits");
    pair.desk.app.borrow_mut().with(|worlds: &mut Worlds, app| pins(worlds, app, "And again"));
    let now = world_codec::decode(pair.desk.read("world/w1/world.json").as_deref()).expect("a world");
    assert_eq!(boards(&now), ["Pinned at the desk", "And again"]);

    // With a duel in play, which stays on its table, and without one.
    for plays in [true, false] {
        refused(&pair, "world/w1", |app| {
            app.with(|worlds: &mut Worlds, app| pins(worlds, app, "Refused again"));
        });
        assert_eq!(shown(), "Pinned at the desk, And again, Refused again");
        let app = &mut pair.desk.app.borrow_mut();
        app.with(|duels: &mut Duels, app| {
            if plays {
                duels.start(app, &DuelHeader { id: "made-up".into(), seed: 5, ..DuelHeader::default() });
            } else {
                duels.game = None;
            }
        });
        backups::another_library(app);
        let now = app.with(|worlds: &mut Worlds, _| boards(worlds.open.as_ref().expect("open")).join(", "));
        assert_eq!(now, "Pinned at the desk, And again", "{plays}");
    }
}

#[test]
fn a_note_the_disk_refused_stays_on_the_table() {
    let pair = Pair::new();
    let at = "duel/replays/r1.json";
    let record = DuelRecord { name: "Long game".into(), saved: 5, ..DuelRecord::default() };
    pair.desk.write(at, &DuelCodec::encode(&record).expect("written"));
    pair.desk.app.borrow_mut().with(|duels: &mut Duels, _| assert!(duels.open_replay("r1", None)));
    pair.settle();
    refused(&pair, "duel/replays", |app| app.with(|duels: &mut Duels, _| duels.annotate("Noted at the desk")));
    changed(&pair, at, "Long game", "Named on the phone");
    pair.sync(&pair.desk);
    pair.desk.app.borrow_mut().with(|duels: &mut Duels, _| duels.annotate("Noted again"));
    let now = pair.desk.read(at).expect("there");
    assert!(now.contains("Noted at the desk") && now.contains("Noted again"), "{now}");
    pair.sync(&pair.desk);
    assert!(aside(&pair, "duel/replays").iter().any(|text| text.contains("Named on the phone")));
}

/// A sync that ended between the screen and the file: what the screen holds is the other device's, and is no edit of the person's.
#[test]
fn what_was_shown_and_never_written_comes_with_the_next_sync() {
    let pair = Pair::new();
    let replay = "duel/replays/r1.json";
    let record = DuelRecord { name: "Made up".into(), saved: 5, ..DuelRecord::default() };
    pair.desk.write(replay, &DuelCodec::encode(&record).expect("written"));
    world_open(&pair, "a.js", "world/w1/files/a.js");
    pair.desk.app.borrow_mut().with(|duels: &mut Duels, _| assert!(duels.open_replay("r1", None)));
    for at in [replay, "world/w1/world.json", "world/w2/world.json"] {
        changed(&pair, at, "Made up", "Named on the phone");
        let came = pair.phone.read(at).expect("there");
        assert!(window::open_here(&mut pair.desk.app.borrow_mut(), at, &came), "{at}");
        assert!(!pair.desk.read(at).expect("there").contains("Named on the phone"));
        pair.sync(&pair.desk);
        assert!(pair.desk.read(at).expect("there").contains("Named on the phone"), "{at}");
    }
}

/// A file of the world came, and nothing of the world itself: the folder is read again, and the refused board is still there.
#[test]
fn a_refused_board_stays_where_something_else_of_a_world_came() {
    let pair = Pair::new();
    world_open(&pair, "a.js", "world/w1/files/a.js");
    refused(&pair, "world/w1", |app| {
        app.with(|worlds: &mut Worlds, app| pins(worlds, app, "First"));
    });
    pair.phone.write("world/w1/files/b.js", "// from the phone\n");
    pair.sync(&pair.phone);
    pair.sync(&pair.desk);
    assert!(pair.desk.read("world/w1/files/b.js").is_some(), "it came");
    pair.desk.app.borrow_mut().with(|worlds: &mut Worlds, app| {
        worlds.reload(app);
        assert!(pins(worlds, app, "Second"));
    });
    let now = world_codec::decode(pair.desk.read("world/w1/world.json").as_deref()).expect("a world");
    assert_eq!(boards(&now), ["First", "Second"]);
}

/// The table let go of what the disk refused: the replay opened again is its file, and nothing is owed.
#[test]
fn a_replay_opened_again_after_a_refused_note_takes_what_came() {
    let pair = Pair::new();
    let at = "duel/replays/r1.json";
    let record = DuelRecord { name: "Made up".into(), saved: 5, ..DuelRecord::default() };
    pair.desk.write(at, &DuelCodec::encode(&record).expect("written"));
    let opens = || pair.desk.app.borrow_mut().with(|duels: &mut Duels, _| assert!(duels.open_replay("r1", None)));
    opens();
    refused(&pair, "duel/replays", |app| app.with(|duels: &mut Duels, _| duels.annotate("Noted at the desk")));
    let came = DuelCodec::encode(&DuelRecord { name: "Named on the phone".into(), ..record }).expect("written");
    let taken = || window::open_here(&mut pair.desk.app.borrow_mut(), at, &came);
    assert!(!taken(), "the note is on the table alone");
    pair.desk.app.borrow_mut().with(|duels: &mut Duels, _| duels.close_replay());
    opens();
    assert!(taken());
}

/// A newer version's file, that this one cannot read, is not put under what is open, whose next change would be written over it.
#[test]
fn what_cannot_be_read_waits_while_it_is_open() {
    let pair = Pair::new();
    let replay = "duel/replays/r1.json";
    let record = DuelRecord { name: "Made up".into(), saved: 5, ..DuelRecord::default() };
    pair.desk.write(replay, &DuelCodec::encode(&record).expect("written"));
    world_open(&pair, "a.js", "world/w1/files/a.js");
    pair.desk.app.borrow_mut().with(|duels: &mut Duels, _| assert!(duels.open_replay("r1", None)));
    present(&pair.desk, |present| {
        present.ensure_loaded();
        present.create(deck_of_slides("Made up"));
        present.flush_now();
    });
    let taken = |at: &str| window::open_here(&mut pair.desk.app.borrow_mut(), at, "{\"made\": \"later\"");
    let open = [replay, TALK, "world/w1/world.json"].map(taken);
    assert_eq!(open, [false; 3]);
    assert!(taken("world/w2/world.json"), "nothing is open there");
}

/// What came may be of another deal: every step of it is of that one, and the replay keeps the speed it was given.
#[test]
fn a_replay_that_came_is_stepped_through_from_its_own_deal() {
    let pair = Pair::new();
    let at = "duel/replays/r1.json";
    let dealt = |start_lp: i32| {
        let header = DuelHeader { start_lp, ..DuelHeader::default() };
        let game = DuelGame::start(&header, 0).expect("a duel");
        let record = game.record("Made up", None, None, 5);
        DuelCodec::encode(&replays::annotate(&record, 0, "Said", Some(0)).expect("a note")).expect("written")
    };
    pair.desk.write(at, &dealt(8_000));
    let app = &mut pair.desk.app.borrow_mut();
    app.with(|duels: &mut Duels, _| {
        assert!(duels.open_replay("r1", None));
        duels.speed(2.0);
    });
    assert!(window::open_here(app, at, &dealt(4_000)));
    app.with(|duels: &mut Duels, _| {
        for to in [0, 1, 0] {
            duels.seek(to);
            let r = duels.replay.as_ref().expect("open");
            assert_eq!((r.at, r.game().state.seats[0].lp), (to, 4_000));
        }
        assert!((duels.replay.as_ref().expect("open").speed - 2.0).abs() < f32::EPSILON);
    });
}

/// A world that is not open, with a change the disk refused: a newer version's file does not take that away either.
#[test]
fn what_cannot_be_read_does_not_take_a_refused_change_of_a_world_that_is_not_open() {
    let pair = Pair::new();
    world_open(&pair, "a.js", "world/w1/files/a.js");
    refused(&pair, "world/w1", |app| {
        app.with(|worlds: &mut Worlds, app| {
            pins(worlds, app, "Pinned at the desk");
            assert!(worlds.open_world(app, "w2"));
        });
    });
    let app = &mut pair.desk.app.borrow_mut();
    assert!(!window::open_here(app, "world/w1/world.json", "{\"made\": \"later\""));
}
