//! A goal's chance over what comes after the opening hand as well: the cards drawn, and the cards looked at or dug through. Rust's own;
//! `hand_further` holds it to a count of every deal one by one.

use std::collections::BTreeMap;

use crate::hand;
use crate::hand::goal_count::{Odds, Over, inside, named};
use crate::hand::hand_goal::HandGoal;
use crate::kotlin;
use crate::model::card::CardId;
use crate::world::goals::{self, NO_MAX};

/// What is seen of the deck beyond the opening hand: cards drawn, and after them cards looked at, on top of the deck or dug through.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Further {
    /// How many are drawn.
    pub draws: i32,
    /// How many are looked at after those.
    pub look: i32,
}

/// The cards a clause counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Zone {
    /// The opening hand.
    Hand,
    /// `draw(X)`: the cards drawn after it.
    Draw,
    /// `seen(X)`: both.
    Seen,
    /// `look(X)`: the cards looked at.
    Look,
}

impl Zone {
    /// How many of a card's copies count, of `[in the hand, drawn, looked at]`.
    fn of(self, n: [i32; 3]) -> i32 {
        match self {
            Self::Hand => n[0],
            Self::Draw => n[1],
            Self::Seen => n[0] + n[1],
            Self::Look => n[2],
        }
    }
}

/// So many steps are taken over one hand, and no more: the window waits for the answer, and a question with too many words is refused, never
/// answered slowly or nearly.
const STEPS: u32 = 150_000;
/// More than any deck has: a number beyond it is as good as this one, and refused like it.
const MOST: i32 = 10_000;

/// Whether a goal's condition asks of cards beyond the opening hand.
#[must_use]
pub fn beyond(goal: &HandGoal) -> bool {
    let of = |word: &str| ["draw", "seen", "look"].iter().any(|w| inside(kotlin::trim(word), w).is_some());
    goals::parse(&goal.condition).is_ok_and(|read| read.words().into_iter().any(of))
}

/// `goal`'s condition over the opening hand and what comes after it, exact, in one count: a plain word is of the opening hand, `draw(X)` of the
/// cards drawn, `seen(X)` of both and `look(X)` of the cards looked at. A chance worked out in steps and multiplied together is wrong where
/// the steps share cards, and nobody sees it. Not Kotlin's.
///
/// # Errors
///
/// As [`super::goal_count::odds`]; what is drawn or looked at is asked of and not given, or given and not asked of; or the deck has too few cards.
pub fn further(goal: &HandGoal, over: Over, more: Further) -> Result<Odds, String> {
    let read = goals::parse(&goal.condition)?;
    let mut absent = Vec::new();
    let mut asks: Vec<Vec<(usize, i32, i32)>> = Vec::new();
    // Each word once: what it counts, and where.
    let mut words: Vec<(Zone, Vec<CardId>)> = Vec::new();
    for all in &read.any {
        let mut of = Vec::new();
        for c in all {
            let word = kotlin::trim(&c.word);
            let zones = [("draw", Zone::Draw), ("seen", Zone::Seen), ("look", Zone::Look)];
            let placed = zones.into_iter().find_map(|(w, zone)| Some((zone, inside(word, w)?)));
            let (zone, inner) = placed.unwrap_or((Zone::Hand, word));
            // A name in quotes is the name, as it is in a list.
            let entry = (zone, named(kotlin::trim(inner).trim_matches('"'), over, &mut absent)?);
            let at = words.iter().position(|w| *w == entry).unwrap_or_else(|| {
                words.push(entry);
                words.len() - 1
            });
            of.push((at, c.min, c.max));
        }
        asks.push(of);
    }
    let any = |zones: &[Zone]| words.iter().any(|(zone, _)| zones.contains(zone));
    for (given, asked, name, how) in [
        (
            more.draws,
            any(&[Zone::Draw, Zone::Seen]),
            "draws",
            "draw(X)>=1 for the cards drawn, or seen(X)>=1 for the hand with them",
        ),
        (more.look, any(&[Zone::Look]), "look", "look(X)>=1 for the cards looked at"),
    ] {
        if given <= 0 && asked {
            return Err(format!("The condition asks of {name}, and {name} does not say how many cards that is."));
        }
        if given > 0 && !asked {
            return Err(format!("{name} is given and the condition asks nothing of it: write {how}."));
        }
    }
    let at = |hand: i32| joint(over.main, &words, &asks, [hand, more.draws.clamp(0, MOST), more.look.clamp(0, MOST)]);
    Ok(Odds { first: at(5)?, second: at(6)? })
}

/// The chance that `asks` holds of a deck dealt out into a hand, cards drawn and cards looked at of these sizes.
fn joint(
    main: &[CardId],
    words: &[(Zone, Vec<CardId>)],
    asks: &[Vec<(usize, i32, i32)>],
    sizes: [i32; 3],
) -> Result<f64, String> {
    let deck = i32::try_from(main.len()).unwrap_or(i32::MAX);
    if sizes.iter().sum::<i32>() > deck {
        return Err(format!("The deck has {deck} cards, fewer than are dealt, drawn and looked at."));
    }
    // Cards that count for the same words are alike.
    let mut alike: BTreeMap<Vec<bool>, i32> = BTreeMap::new();
    for card in main {
        *alike.entry(words.iter().map(|(_, cards)| cards.contains(card)).collect()).or_default() += 1;
    }
    // More of a word than anything asks for is one more than that.
    let most: Vec<i32> = (0..words.len())
        .map(|w| {
            let of = asks.iter().flatten().filter(|(at, ..)| *at == w);
            of.map(|(_, min, max)| if *max == NO_MAX { *min } else { (*min).max(max.saturating_add(1)) })
                .max()
                .unwrap_or(0)
        })
        .collect();
    // The largest kind first: what the small ones after it can still fill leaves it few ways to lie, and each of them the fewer states.
    let mut kinds: Vec<(&Vec<bool>, i32)> = alike.iter().map(|(counts, copies)| (counts, *copies)).collect();
    kinds.sort_by_key(|(_, copies)| std::cmp::Reverse(*copies));
    // By how many cards lie in each place and how many each word has, the ways to it.
    let mut states: BTreeMap<([i32; 3], Vec<i32>), f64> = BTreeMap::from([(([0; 3], vec![0; words.len()]), 1.0)]);
    let mut left = STEPS;
    for (n, (counts, copies)) in kinds.iter().enumerate() {
        let after: i32 = kinds[n + 1..].iter().map(|(_, copies)| copies).sum();
        let mut next: BTreeMap<([i32; 3], Vec<i32>), f64> = BTreeMap::new();
        for ((held, has), ways) in &states {
            let short = [sizes[0] - held[0], sizes[1] - held[1], sizes[2] - held[2]];
            // At least so many of these, or the rest cannot fill the places.
            let least = short.iter().sum::<i32>() - after;
            for a in 0..=(*copies).min(short[0]) {
                for b in 0..=(copies - a).min(short[1]) {
                    for c in (least - a - b).max(0)..=(copies - a - b).min(short[2]) {
                        if left == 0 {
                            return Err("too many groups at once to count exactly".to_string());
                        }
                        left -= 1;
                        let each = words.iter().zip(*counts).zip(has).zip(&most);
                        let has = each
                            .map(
                                |((((zone, _), in_it), had), most)| {
                                    if *in_it { (had + zone.of([a, b, c])).min(*most) } else { *had }
                                },
                            )
                            .collect();
                        let how = hand::binomial(*copies, a)
                            * hand::binomial(copies - a, b)
                            * hand::binomial(copies - a - b, c);
                        *next.entry(([held[0] + a, held[1] + b, held[2] + c], has)).or_default() += ways * how;
                    }
                }
            }
        }
        states = next;
    }
    let all = hand::binomial(deck, sizes[0])
        * hand::binomial(deck - sizes[0], sizes[1])
        * hand::binomial(deck - sizes[0] - sizes[1], sizes[2]);
    let holds = |has: &[i32]| asks.iter().any(|all| all.iter().all(|(w, min, max)| (*min..=*max).contains(&has[*w])));
    let good: f64 = states.iter().filter(|((held, has), _)| *held == sizes && holds(has)).map(|(_, ways)| ways).sum();
    Ok((good / all).clamp(0.0, 1.0))
}
