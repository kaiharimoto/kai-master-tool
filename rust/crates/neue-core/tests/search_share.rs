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

/// Duel 330 of the same evening: a battle here sets off an effect of the other player's that then waits. It was no end to a turn at any
/// effort, so the battle was never made; past the share it counted for the table it left, the effect unseen, and a Summon was
/// made for it. It is weighed with the effect used and not, and every effort comes to the same.
#[test]
fn a_battle_that_leaves_an_effect_waiting_is_weighed_with_it() {
    let text = include_str!("moments/battle_unfinished.json");
    let game = DuelGame::of(&DuelCodec::decode(text).expect("a duel")).expect("it opens");
    let kit = bench::kit();
    let seen = Seen::of(&game, 1, &kit, brief::SELF);
    for strength in [Strength::Fast, Strength::Strong, Strength::Max] {
        let d = regret::decide(&seen, &Prior::Blank, &kit, &Ask::new(strength.worlds(), strength.moves()));
        let chosen = d.choice.map(|way| way.root);
        assert_eq!(chosen, Some(Root::Battle), "{strength:?}");
    }
}
