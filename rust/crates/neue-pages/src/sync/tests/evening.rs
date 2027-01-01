//! The evening of an event: the rounds written on a phone with no network all day, and what was done on the desk meanwhile, meet in one
//! sync. What either wrote is there, as it was last written; what either took out is out; and the phone's own next round and the round it
//! is mending are left as they were.

use neue_core::prep::prep_model::{FIRST, LOSS, WIN};
use neue_core::stored::generated::{PrepEvent, TestGame};

use super::*;
use crate::prep::Prep;

fn prep<T>(device: &Device, does: impl FnOnce(&mut Prep, &mut App) -> T) -> T {
    device.app.borrow_mut().with(does)
}

fn game(id: String, round: Option<i32>, won: bool) -> TestGame {
    TestGame {
        id,
        round,
        event_id: round.map(|_| "event".to_string()),
        opponent: "Glass Heron".into(),
        opponent_name: "Glass Heron".into(),
        result: if won { WIN } else { LOSS }.into(),
        turn: FIRST.into(),
        game: 1,
        ..neue_core::kotlinx::constant(
            r#"{"id":"","at":0,"deckId":null,"opponent":"","opponentName":"","turn":"","result":""}"#,
        )
    }
}

/// Every game it has by its id: the round and how it ended.
fn holds(device: &Device) -> BTreeMap<String, (Option<i32>, String)> {
    prep(device, |prep, _| prep.doc().games.iter().map(|g| (g.id.clone(), (g.round, g.result.clone()))).collect())
}

#[test]
fn what_a_phone_wrote_all_day_and_the_desk_meanwhile_are_both_there_in_the_evening() {
    for seed in 1..=60_u64 {
        let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut below = |n: u64| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 11) % n
        };
        let pair = Pair::new();
        prep(&pair.desk, |prep, app| {
            let event = PrepEvent {
                id: "event".into(),
                name: "The regional".into(),
                ..neue_core::kotlinx::constant(r#"{"id":"","name":"","date":""}"#)
            };
            prep.put_event(app, event, true, false);
            (0..4).for_each(|n| prep.log(app, game(format!("before{n}"), None, n % 2 == 0)));
        });
        pair.settle();
        let mut want = holds(&pair.desk);
        assert_eq!(holds(&pair.phone), want, "both have the morning");

        // The phone's day, and the desk's: neither knows of the other's.
        for (device, name, round) in [(&pair.phone, "round", true), (&pair.desk, "practised", false)] {
            let mut own: Vec<String> = Vec::new();
            for n in 1..=12 {
                NOW.set(NOW.get() + 60_000);
                match below(6) {
                    // Written again, as a round mended is.
                    0 if !own.is_empty() => {
                        let id = own[usize::try_from(below(own.len() as u64)).expect("small")].clone();
                        let round = want[&id].0;
                        let again = game(id.clone(), round, below(2) == 0);
                        want.insert(id, (round, again.result.clone()));
                        prep(device, |prep, app| prep.put_back(app, again));
                    }
                    // Taken out.
                    1 if !own.is_empty() => {
                        let id = own.remove(usize::try_from(below(own.len() as u64)).expect("small"));
                        want.remove(&id);
                        prep(device, |prep, app| prep.remove_game(app, &id));
                    }
                    // One of the morning's, which the other device has too: each has two of its own to change.
                    2 => {
                        let id = format!("before{}", below(2) + if round { 0 } else { 2 });
                        if want.contains_key(&id) {
                            want.remove(&id);
                            prep(device, |prep, app| prep.remove_game(app, &id));
                        }
                    }
                    _ => {
                        let new = game(format!("{name}{n}"), round.then_some(n), below(2) == 0);
                        want.insert(new.id.clone(), (new.round, new.result.clone()));
                        own.push(new.id.clone());
                        prep(device, |prep, app| prep.log(app, new));
                    }
                }
            }
        }
        // The next round is chosen and an older one is being mended as the sync comes.
        prep(&pair.phone, |prep, _| {
            prep.set_against("Marsh Choir");
            prep.mends("Tin Orchard");
        });
        NOW.set(NOW.get() + 60_000);
        pair.settle();
        for device in [&pair.desk, &pair.phone] {
            assert_eq!(holds(device), want, "seed {seed}: {}", device.name);
        }
        prep(&pair.phone, |prep, _| {
            assert_eq!(prep.against(), "Tin Orchard", "seed {seed}: the round being mended");
            prep.mended();
            assert_eq!(prep.against(), "Marsh Choir", "seed {seed}: who is next");
        });
        // And opened again, each has it from its own disk.
        for device in [&pair.desk, &pair.phone] {
            prep(device, |_, app| crate::prep::keep(app));
            device.restart();
            assert_eq!(holds(device), want, "seed {seed}: {} opened again", device.name);
        }
    }
}
