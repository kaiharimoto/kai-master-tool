//! What stands open here while a sync brings another device's version of it: a presentation in the editor, a replay on the table and
//! a file in the World's editor. The next change is made to what came, and never written over it, though the sync goes on (B1380's kin).

use super::*;
use crate::pages::duel::Duels;
use crate::present::holder::Presentations;
use crate::world::Worlds;
use neue_core::duel::log::{DuelCodec, DuelRecord};
use neue_core::present::present_codec;
use neue_core::present::present_model::Presentation;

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
