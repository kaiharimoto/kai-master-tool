//! One way of going on never spends what the others are weighed with.

use neue_core::duel::ai::brief;
use neue_core::duel::log::{DuelCodec, DuelGame};
use neue_core::duel::search::ladder::bench;
use neue_core::duel::search::regret::{self, Ask};
use neue_core::duel::search::search_player::Strength;
use neue_core::duel::search::seen::Seen;
use neue_core::duel::search::turn_search::Root;
use neue_core::duel::search::worlds::Prior;

/// B1709: a moment of the evening's duel 803, four monsters against two, one of them Set. The battles of the first way were
/// planned with the effort of all, no other way was weighed, the turn's end with them, and the app ended its turn for want of a
/// choice. Held at the two lesser of the three efforts a person can choose.
#[test]
fn many_battles_leave_every_other_way_its_share() {
    let text = include_str!("moments/many_battles.json");
    let game = DuelGame::of(&DuelCodec::decode(text).expect("a duel")).expect("it opens");
    let kit = bench::kit();
    let seen = Seen::of(&game, 0, &kit, brief::SELF);
    for strength in [Strength::Fast, Strength::Strong] {
        let d = regret::decide(&seen, &Prior::Blank, &kit, &Ask::new(strength.worlds(), strength.moves()));
        let ends = d.all.iter().any(|w| matches!(w.root, Root::End(_)));
        let fights = d.all.iter().any(|w| w.root == Root::Battle);
        assert!(d.choice.is_some() && ends && fights, "{strength:?}: {:?}", d.all);
        assert!(d.moves <= 2 * strength.moves(), "{strength:?}: {} moves", d.moves);
    }
}

/// Duel 330 of the same evening: after a Summon from the Extra Deck the battle sets off an effect that then waits, and no turn
/// goes on from there. Past the share such a battle counted for the table it left, and the Summon was chosen for it; the search
/// with more effort never did.
#[test]
fn a_battle_that_leaves_an_effect_waiting_is_no_end_to_a_turn() {
    let text = include_str!("moments/battle_unfinished.json");
    let game = DuelGame::of(&DuelCodec::decode(text).expect("a duel")).expect("it opens");
    let kit = bench::kit();
    let seen = Seen::of(&game, 1, &kit, brief::SELF);
    for strength in [Strength::Fast, Strength::Strong] {
        let d = regret::decide(&seen, &Prior::Blank, &kit, &Ask::new(strength.worlds(), strength.moves()));
        let chosen = d.choice.map(|way| way.root);
        assert_eq!(chosen, Some(Root::End(Vec::new())), "{strength:?}");
    }
}
