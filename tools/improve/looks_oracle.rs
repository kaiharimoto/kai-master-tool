//! The critic's second method for looks: every order of a small deck, dealt out. Made-up names.
#![allow(missing_docs)]
use neue_core::deck::deck_groups::DeckGroups;
use neue_core::hand::goal_count::{self, Over};
use neue_core::hand::hand_goal::HandGoal;
use neue_core::model::card::CardId;

struct Seeded(u64);
impl Seeded {
    fn below(&mut self, n: i32) -> i32 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        i32::try_from((self.0 >> 33) % u64::try_from(n).unwrap()).unwrap()
    }
}
fn orders(deck: &mut Vec<i32>, k: usize, each: &mut impl FnMut(&[i32])) {
    if k == deck.len() { each(deck); return; }
    for i in k..deck.len() { deck.swap(k, i); orders(deck, k + 1, each); deck.swap(k, i); }
}
const NAMES: [&str; 3] = ["Trap", "Dig, the Deep", "Pull"];

#[test]
fn random_looks_count_as_every_order_dealt_says() {
    let mut r = Seeded(24);
    let mut between = 0;
    for turn in 0..60 {
        let deck: Vec<i32> = (0..8).map(|_| r.below(4)).collect();
        // (place: None is the hand, cards of a set as bits, min, max)
        let mut goal: Vec<Vec<(Option<(i32, i32)>, i32, i32, i32)>> = Vec::new();
        for _ in 0..=r.below(2) {
            goal.push((0..=r.below(3)).map(|_| {
                let place = (r.below(3) > 0).then(|| (1 + r.below(4), r.below(4)));
                let (min, max) = match r.below(3) { 0 => (1, 99), 1 => (0, r.below(2)), _ => (2, 99) };
                (place, 1 + r.below(7), min, max)
            }).collect());
        }
        let clause = |(place, bits, min, max): &(Option<(i32, i32)>, i32, i32, i32)| {
            let set: Vec<String> = (0..3).filter(|i| bits >> i & 1 == 1).map(|i| format!("\"{}\"", NAMES[i])).collect();
            let set = format!("any({})", set.join(", "));
            let word = match place { None => set, Some((n, 0)) => format!("next({n}, {set})"), Some((n, a)) => format!("next({n} after {a}, {set})") };
            if *max == 99 { format!("{word}>={min}") } else { format!("{word}<={max}") }
        };
        let condition = goal.iter().map(|all| all.iter().map(clause).collect::<Vec<_>>().join(" & ")).collect::<Vec<_>>().join(" | ");
        // Each name is in the deck at least once more would change it: names absent are refused, so skip those.
        if (0..3).any(|k| !deck.contains(&k)) { continue; }
        let main: Vec<CardId> = deck.iter().map(|k| CardId(900_000_001 + k)).collect();
        let name = |c: CardId| usize::try_from(c.0 - 900_000_001).ok().and_then(|i| NAMES.get(i)).map(|n| (*n).to_string());
        let q = HandGoal { id: "q".into(), name: String::new(), hand_size: 5, asks: vec![], condition: condition.clone() };
        let odds = goal_count::odds(&q, Over { main: &main, groups: &DeckGroups::default(), name: &name, searchers: None }).unwrap_or_else(|e| panic!("{condition}: {e}"));
        for (hand, said) in [(5_usize, odds.first), (6, odds.second)] {
            let (mut met, mut all) = (0_u32, 0_u32);
            orders(&mut deck.clone(), 0, &mut |o| {
                all += 1;
                let ok = goal.iter().any(|every| every.iter().all(|(place, bits, min, max)| {
                    let (from, to) = place.map_or((0, hand), |(n, a)| (hand + usize::try_from(a).unwrap(), hand + usize::try_from(a + n).unwrap()));
                    let n = (from..to).filter_map(|i| o.get(i)).filter(|k| **k < 3 && bits >> **k & 1 == 1).count();
                    (*min..=*max).contains(&i32::try_from(n).unwrap())
                }));
                met += u32::from(ok);
            });
            let p = f64::from(met) / f64::from(all);
            if met > 0 && met < all { between += 1; }
            assert!((p - said).abs() < 1e-9, "{turn} {hand} {condition} {deck:?}: {said} for {p}");
        }
    }
    println!("neither never nor always: {between}");
    assert!(between > 25);
}
#[test]
fn worst_time() {
    let main: Vec<CardId> = (0..60).map(|i| CardId(900_000_001 + i / 3)).collect();
    let name = |c: CardId| Some(format!("N{}", c.0 - 900_000_000));
    for (sets, looks) in [(3, 2), (4, 3), (6, 2), (8, 2), (10, 2), (10, 4)] {
        let c: Vec<String> = (0..looks).flat_map(|l| (0..sets).map(move |s| format!("next({} after {}, N{})>=1", 3, l * 3, s + 1))).collect();
        let q = HandGoal { id: "q".into(), name: String::new(), hand_size: 5, asks: vec![], condition: c.join(" | ") };
        let t = std::time::Instant::now();
        let o = goal_count::steps(&q, CardId(900_000_001), Over { main: &main, groups: &DeckGroups::default(), name: &name, searchers: None });
        println!("TIME {sets} sets {looks} looks {:?} {:?}", t.elapsed(), o.map(|o| o.now.first));
    }
}
