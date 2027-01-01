//! How often an opening hand is of a pattern, beside Shootout's *Opening patterns*: the exact chance of the first five cards, held against every
//! five there is, each with the ways it can be dealt (B1799). Kotlin counted it over 4,000 dealt hands.

use std::collections::BTreeMap;

use neue_core::deck::deck_groups::{DeckGroup, DeckGroups};
use neue_core::hand::binomial;
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::Deck;
use neue_core::shootout::bench::deck_bench::{Bench, BenchInput, Opponent};
use neue_core::shootout::bench::shootout_patterns::PatternSorter;
use neue_core::shootout::bench::shootout_run::ShootoutRun;
use neue_core::shootout::model::hand::{DeckList, Hand};
use neue_core::shootout::store::shootout_log::ShootoutLog;

fn card(n: i32, text: &str) -> Card {
    Card {
        id: CardId(900_000_000 + n),
        name: format!("Made-up {n}"),
        type_name: "Effect Monster".into(),
        frame_type: "effect".into(),
        description: text.into(),
        ..Card::default()
    }
}

fn deck(copies: &[(i32, usize)]) -> Deck {
    let main = copies.iter().flat_map(|(n, of)| vec![CardId(900_000_000 + n); *of]).collect();
    Deck { main, ..Deck::default() }
}

/// Every five of `deck` with the chance it is dealt.
fn fives(deck: &DeckList) -> Vec<(Hand, f64)> {
    fn go(deck: &DeckList, at: usize, left: i32, held: &mut Vec<i32>, ways: f64, out: &mut Vec<(Hand, f64)>) {
        if at == deck.universe() {
            if left == 0 {
                out.push((Hand::new(held, Hand::NONE).expect("a hand"), ways));
            }
            return;
        }
        for n in 0..=deck.get(at).min(left) {
            held.push(n);
            go(deck, at + 1, left - n, held, ways * binomial(deck.get(at), n), out);
            held.pop();
        }
    }
    let mut out = Vec::new();
    go(deck, 0, 5, &mut Vec::new(), 1.0, &mut out);
    let all = binomial(deck.size(), 5);
    for (_, ways) in &mut out {
        *ways /= all;
    }
    out
}

#[test]
fn a_pattern_s_share_is_the_exact_chance_of_the_first_five() {
    let stops = "You can discard this card; negate that effect. (Quick Effect)";
    let cards: Vec<Card> = (1..=6).map(|n| card(n, if n == 6 { stops } else { "" })).collect();
    let find = |id: CardId| cards.iter().find(|card| card.id == id);
    let group = |id: &str, name: &str, order: i32| DeckGroup { id: id.into(), name: name.into(), color: 0, order };
    let groups = DeckGroups {
        groups: vec![group("s", "Starters", 0), group("e", "Extenders", 1), group("b", "Bricks", 2)],
        assignments: [(1, "s"), (2, "s"), (3, "e"), (4, "b")].map(|(n, g)| (CardId(900_000_000 + n), g.into())).into(),
        ..DeckGroups::default()
    };
    let (mine, theirs) = (deck(&[(1, 6), (2, 5), (3, 9), (4, 4), (5, 16)]), deck(&[(5, 31), (6, 9)]));
    let mut asked = 0;
    for opponent in [None, Some(Opponent { id: "b", name: "Reed", deck: &theirs })] {
        let input = BenchInput {
            deck: &mine,
            cards: &find,
            groups: &groups,
            opponent,
            mine: [None, None],
            theirs: [None, None],
            trials: &[],
            swap: None,
            priors: None,
        };
        let bench = Bench::of(&input).expect("a bench");
        let run = ShootoutRun::new(&bench, ShootoutLog::new("a"), None, 7, true).expect("a run");
        let sorter = PatternSorter::new(&bench, &[]);
        let rows = run.results(&[]).expect("results").patterns;
        for stratum in &bench.strata {
            let stopped = bench.decks.theirs(*stratum).map(|deck| {
                let stops =
                    |hand: &Hand| hand.cards().iter().any(|c| bench.kinds.interaction.contains(&bench.theirs[*c]));
                fives(deck).iter().filter(|(hand, _)| stops(hand)).map(|(_, p)| p).sum::<f64>()
            });
            let mut truth: BTreeMap<String, f64> = BTreeMap::new();
            for (hand, p) in fives(bench.decks.own(*stratum).expect("a deck")) {
                let met = match stopped {
                    None => vec![(None, 1.0)],
                    Some(stops) => vec![(Some(true), stops), (Some(false), 1.0 - stops)],
                };
                for (interaction, part) in met {
                    for key in sorter.keys_with(&hand, interaction) {
                        *truth.entry(key).or_default() += p * part;
                    }
                }
            }
            for row in &rows {
                let said = row.shares.iter().find(|(s, _)| s == stratum).expect("each situation's").1;
                let is = truth.get(&row.pattern.key).copied().unwrap_or_default();
                assert!((said - is).abs() < 1e-9, "{} of {}: {said} and not {is}", row.pattern.words, stratum.name());
                if let Some(cell) = row.cell(*stratum) {
                    assert!((cell.share - is).abs() < 1e-9, "{}", row.pattern.words);
                }
                asked += 1;
            }
            assert!(stopped.is_none_or(|p| p > 0.5), "{stopped:?}");
        }
        let has = |family: &str| rows.iter().any(|row| row.pattern.key.starts_with(family));
        assert!(has("kind:") && has("role:") && has("mix:"));
    }
    assert!(asked > 50, "{asked}");
}
