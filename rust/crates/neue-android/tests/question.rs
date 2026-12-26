//! The duel `walk-life.sh` puts on the phone to have a card's name asked for (20n): one player's Main Phase 1 with a spell of the
//! made-up scene in the hand, and the effect written for it. They are files, since the walk has the app as anybody has it and
//! hands it a folder; `NEUE_WALK_WRITE=1` writes them again when what the app stores moves.

use std::path::Path;
use std::rc::Rc;

use neue_core::board::board_card::DuelPhase;
use neue_core::duel::action::{self, DuelAction, Place};
use neue_core::duel::effects::fx_codec::FxCodec;
use neue_core::duel::effects::fx_samples;
use neue_core::duel::log::{DuelCodec, DuelGame, DuelHeader, DuelSetup, SeatSetup};
use neue_core::duel::state::PileKind;
use neue_core::duel::word::Word;

/// The scene's spell, `Made-up Rafter`.
const SPELL: i32 = 900_000_025;
/// What else is in the deck: cards of the scene.
const REST: [i32; 5] = [900_000_028, 900_000_031, 900_000_055, 900_000_028, 900_000_031];

/// The spell in the hand and the rest in the deck.
fn table() -> DuelGame {
    let main = std::iter::once(SPELL).chain(REST).collect();
    let header = DuelHeader {
        id: "walk-question".to_string(),
        seed: 7,
        seats: vec![
            SeatSetup { name: "You".to_string(), main, ..SeatSetup::default() },
            SeatSetup { name: "Nobody".to_string(), ..SeatSetup::default() },
        ],
        hand_size: 0,
        solo: true,
        first: 0,
        opening_roll: false,
        ..DuelHeader::default()
    };
    let hand = Place::Pile(action::Pile { seat: 0, kind: PileKind::Hand, at: None });
    let lay = [
        DuelAction::Move(action::Move { uid: 1, to: hand, pos: None, how: Some(Word::Known("place")), over: false }),
        DuelAction::Phase(action::Phase { phase: DuelPhase::Main1 }),
    ];
    let dealt =
        DuelGame { state: Rc::new(DuelSetup::initial(&header)), header, entries: Vec::new(), cursor: 0, floor: 0 };
    let done = dealt.act(&lay, None, 0, false, None, &[]).expect("it reads");
    assert!(done.problem.is_none(), "{:?}", done.problem);
    done.game
}

/// The samples' spell that declares a card's name, written for the scene's.
fn effect() -> String {
    let mut script = fx_samples::scripts().into_iter().find(|s| s.card == fx_samples::OATH).expect("written");
    script.card = SPELL;
    script.name = "Made-up Rafter".to_string();
    FxCodec::encode(&script)
}

#[test]
fn the_walk_s_question_is_as_the_app_stores_it() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("walk-question");
    let record = table().record("", None, None, 0);
    let files = [("current.json", DuelCodec::encode(&record).expect("written")), ("900000025.json", effect())];
    let write = std::env::var_os("NEUE_WALK_WRITE").is_some();
    for (name, text) in files {
        let at = folder.join(name);
        if write {
            std::fs::create_dir_all(&folder).expect("a folder");
            std::fs::write(&at, &text).expect("written");
        }
        assert_eq!(std::fs::read_to_string(&at).expect(name), text, "{name}: NEUE_WALK_WRITE=1 writes it again");
    }
}
