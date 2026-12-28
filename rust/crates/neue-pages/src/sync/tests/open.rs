//! What is open on a page here and was changed on another device (B1382 to B1384): the next edit here is made on what came, and what is
//! written here and not saved yet is not written over. Nothing either device did is lost.

use super::*;
use crate::pages::duel::duels::Duels;
use neue_core::duel::log::{DuelCodec, DuelGame, DuelHeader};
use neue_core::duel::replay::replays;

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
