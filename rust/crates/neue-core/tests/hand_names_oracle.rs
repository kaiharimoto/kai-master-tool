//! A second method for lists of names (`docs/improve/names-with-commas.md`), the critic's: every way a list could be read,
//! tried one by one. Made-up names.

use std::collections::BTreeSet;

use neue_core::deck::deck_groups::DeckGroups;
use neue_core::hand::goal_count::{self, Over};
use neue_core::hand::hand_goal::HandGoal;
use neue_core::model::card::CardId;

const WORDS: [&str; 4] = ["Fern", "Moss", "Salt", "Rain"];

struct Seeded(u64);
impl Seeded {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        usize::try_from((self.0 >> 33) % u64::try_from(n).unwrap()).unwrap()
    }
    fn words(&mut self, most: usize) -> Vec<&'static str> {
        (0..=self.below(most)).map(|_| WORDS[self.below(4)]).collect()
    }
}

/// Each set of cards a full reading counts. A piece is its words and whether quotes stood round it.
fn readings(
    pieces: &[(Vec<&str>, bool)],
    cards: &[Vec<&str>],
    got: &BTreeSet<usize>,
    out: &mut BTreeSet<BTreeSet<usize>>,
) {
    let Some(first) = pieces.first() else {
        out.insert(got.clone());
        return;
    };
    let longest = if first.1 { 1 } else { pieces.iter().take_while(|p| !p.1).count() };
    for n in 1..=longest {
        let name: Vec<&str> = pieces[..n].iter().flat_map(|p| p.0.iter().copied()).collect();
        if let Some(card) = cards.iter().position(|c| *c == name) {
            let mut next = got.clone();
            next.insert(card);
            readings(&pieces[n..], cards, &next, out);
        }
    }
}

#[test]
fn random_lists_read_as_every_reading_tried_says() {
    let mut r = Seeded(20_261_223);
    let mut seen = [0; 3];
    for turn in 0..10_000 {
        let mut cards: Vec<Vec<&str>> = Vec::new();
        for _ in 0..2 + r.below(5) {
            let c = r.words(3);
            if !cards.contains(&c) {
                cards.push(c);
            }
        }
        // Lists made mostly of the deck's own names, so that many of them read.
        let mut pieces: Vec<(Vec<&str>, bool)> = Vec::new();
        for _ in 0..=r.below(4) {
            let words = if r.below(6) == 0 { r.words(2) } else { cards[r.below(cards.len())].clone() };
            if r.below(3) == 0 {
                pieces.push((words, true));
            } else {
                pieces.extend(words.into_iter().map(|w| (vec![w], false)));
            }
        }
        let said: Vec<String> =
            pieces.iter().map(|(w, q)| if *q { format!("\"{}\"", w.join(", ")) } else { w.join(", ") }).collect();
        let condition = format!("any({})>=1", said.join(", "));
        // Copies are powers of two, so each set of cards has its own number.
        let id = |i: usize| CardId(900_000_001 + i32::try_from(i).unwrap());
        let main: Vec<CardId> = (0..cards.len()).flat_map(|i| vec![id(i); 1 << i]).chain([id(99); 5]).collect();
        let name = |c: CardId| usize::try_from(c.0 - 900_000_001).ok().and_then(|i| cards.get(i)).map(|w| w.join(", "));
        let goal =
            HandGoal { id: "q".into(), name: String::new(), hand_size: 5, asks: vec![], condition: condition.clone() };
        let answer = goal_count::odds(
            &goal,
            Over { main: &main, groups: &DeckGroups::default(), name: &name, searchers: None, known: None },
        );
        let mut every = BTreeSet::new();
        readings(&pieces, &cards, &BTreeSet::new(), &mut every);
        let ways = every.len().min(2);
        seen[ways] += 1;
        match (ways, answer) {
            (0, Err(e)) => assert!(e.contains("is neither"), "{turn} {condition} {cards:?}: {e}"),
            (2, Err(e)) => assert!(e.contains("two ways"), "{turn} {condition} {cards:?}: {e}"),
            (1, Ok(o)) => {
                let copies: usize = every.first().unwrap().iter().map(|i| 1 << i).sum();
                let none: f64 = (0..5)
                    .map(|k| {
                        f64::from(i32::try_from(main.len() - copies).unwrap() - k)
                            / f64::from(i32::try_from(main.len()).unwrap() - k)
                    })
                    .product();
                assert!(
                    (o.first - (1.0 - none)).abs() < 1e-9,
                    "{turn} {condition} {cards:?}: {} for {copies}",
                    o.first
                );
            }
            (_, a) => panic!("{turn} {condition} {cards:?}: {a:?}, readings {every:?}"),
        }
    }
    println!("refused {}, one way {}, two ways {}", seen[0], seen[1], seen[2]);
    assert!(seen.iter().all(|n| *n > 100), "{seen:?}");
}
