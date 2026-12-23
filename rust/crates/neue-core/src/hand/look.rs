//! A hand and the cards on top of the Deck after it, counted together and exactly (`docs/improve/draws-and-looks.md`).
//! Not Kotlin's, whose questions end at the opening hand.
//!
//! The looks a question makes cut the top of the Deck into stretches that do not overlap. The hand is one more stretch.
//! A card is as likely to lie in one place as in another, so only the stretches' lengths matter, and each kind of card
//! is dealt over them in every way there is.

use std::collections::BTreeMap;

use crate::hand;
use crate::hand::goal_count;
use crate::hand::hand_goal::HandGoal;
use crate::world::goals;

/// What the answer to a question that looks at the Deck leaves out ([`looks`]).
pub const LOOKS_AT: &str =
    "This counts the Deck as it was shuffled: a search, or a shuffle, before the look changes it.";

/// How a look is written, for the place a question is: it stands there once, with [`LOOKS_AT`] after it.
pub const HOW: &str = "next(3, Traps)>=1 looks at the top three cards of the Deck, and next(3 after 1, Traps)>=1 at the three after a draw.";

/// Whether a goal's condition looks at the Deck after the hand, with `next(…)`: then its answer says [`LOOKS_AT`].
#[must_use]
pub fn looks(goal: &HandGoal) -> bool {
    let read = goals::parse(&goal.condition);
    read.is_ok_and(|g| g.any.iter().flatten().any(|c| goal_count::next(&c.word).is_some()))
}

/// Where a clause counts: in the opening hand, or in some of the cards after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Place {
    /// The opening hand.
    Hand,
    /// `cards` cards of the Deck, once `after` have been passed over.
    Next {
        /// How many cards are looked at.
        cards: i32,
        /// How many lie above them.
        after: i32,
    },
}

/// A clause: between `min` and `max` cards of the `set`th set at a place.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Clause {
    pub(crate) place: Place,
    pub(crate) set: usize,
    pub(crate) min: i32,
    pub(crate) max: i32,
}

/// What a question too large to count is told.
pub(crate) const TOO_MANY: &str = "too many looks at once to count exactly. Ask about fewer cards, or fewer looks";

/// The most steps a whole question may take: a state met with a way to deal the next kind of card. One that people ask takes
/// a few hundred. Of 3,600 questions timed in a release build, none that this lets through took more than 20 ms.
const MOST_STEPS: usize = 50_000;

/// The most stretches and counters a question may have together.
const PLACES: usize = 48;

/// How full each stretch is, then each counter.
type State = [u8; PLACES];

/// What one clause counts, and the stretches it counts it in.
struct Counter {
    place: Place,
    set: usize,
    from: usize,
    to: usize,
    /// The highest count that is told from the one below it.
    cap: i32,
}

/// The chance that any of `goal`'s lists holds, each all of its clauses, for a hand of `hand` cards. `deck` holds a card's
/// sets, one bit a set, for each card.
///
/// # Errors
///
/// [`TOO_MANY`].
pub(crate) fn probability(deck: &[u64], goal: &[Vec<Clause>], hand: i32) -> Result<f64, String> {
    let size = i32::try_from(deck.len()).map_err(|_| TOO_MANY)?;
    let hand = hand.clamp(0, size);
    let span = |place: Place| match place {
        Place::Hand => (0, hand),
        Place::Next { cards, after } => {
            let from = hand.saturating_add(after).min(size);
            (from, from.saturating_add(cards).min(size))
        }
    };
    let clauses: Vec<&Clause> = goal.iter().flatten().collect();
    let spans: Vec<(i32, i32)> = clauses.iter().map(|c| span(c.place)).collect();
    let mut edges: Vec<i32> = spans.iter().flat_map(|(from, to)| [*from, *to]).collect();
    edges.sort_unstable();
    edges.dedup();
    // Cards nobody looks at are the rest of the Deck, wherever they lie.
    let stretches: Vec<(i32, i32)> = edges
        .windows(2)
        .map(|w| (w[0], w[1]))
        .filter(|(from, to)| spans.iter().any(|(a, b)| a <= from && to <= b))
        .collect();
    let mut counters: Vec<Counter> = Vec::new();
    let mut read: Vec<usize> = Vec::new();
    for (clause, (from, to)) in clauses.iter().zip(&spans) {
        let long = to - from;
        // Above the most it may hold, one count is as good as another.
        let told = clause.min.min(long + 1).max(if clause.max < long { clause.max + 1 } else { 0 }).max(0);
        let at = counters.iter().position(|c| c.place == clause.place && c.set == clause.set).unwrap_or_else(|| {
            let first = stretches.iter().position(|s| s.0 >= *from && s.1 <= *to).unwrap_or(0);
            let many = stretches.iter().filter(|s| s.0 >= *from && s.1 <= *to).count();
            counters.push(Counter { place: clause.place, set: clause.set, from: first, to: first + many, cap: 0 });
            counters.len() - 1
        });
        counters[at].cap = counters[at].cap.max(told);
        read.push(at);
    }
    let asked = counters.iter().fold(0_u64, |all, c| all | 1 << c.set);
    let mut kinds: BTreeMap<u64, i32> = BTreeMap::new();
    for card in deck {
        *kinds.entry(card & asked).or_default() += 1;
    }
    let rest = kinds.remove(&0).unwrap_or(0);
    let sizes: Vec<i32> = stretches.iter().map(|(from, to)| to - from).collect();
    if sizes.len() + counters.len() > PLACES {
        return Err(TOO_MANY.to_string());
    }
    let caps: Vec<u8> = sizes.iter().copied().chain(counters.iter().map(|c| c.cap)).map(small).collect();
    let mut states: BTreeMap<State, f64> = BTreeMap::from([([0; PLACES], 1.0)]);
    let mut steps = 0;
    for (kind, copies) in kinds {
        // Counted while they are listed: a look of one card more can double the list.
        let room = (MOST_STEPS - steps) / states.len().max(1);
        let mut deals = Vec::new();
        if !every_deal(&sizes, copies, 1.0, &mut Vec::new(), &mut deals, room) {
            return Err(TOO_MANY.to_string());
        }
        // What each deal adds to a state, and in how many ways.
        let deals: Vec<(State, f64)> = deals
            .into_iter()
            .map(|(put, ways)| {
                let mut adds = [0; PLACES];
                for (add, put) in adds.iter_mut().zip(&put) {
                    *add = small(*put);
                }
                for (add, c) in adds[sizes.len()..].iter_mut().zip(&counters) {
                    if kind & 1 << c.set != 0 {
                        *add = small(put[c.from..c.to].iter().sum());
                    }
                }
                (adds, ways)
            })
            .collect();
        steps += states.len() * deals.len();
        let mut next = BTreeMap::new();
        for (state, ways) in &states {
            for (adds, more) in &deals {
                if state.iter().zip(adds).zip(&caps[..sizes.len()]).any(|((full, add), size)| full + add > *size) {
                    continue;
                }
                let mut after = *state;
                for ((count, add), cap) in after.iter_mut().zip(adds).zip(&caps) {
                    *count = (*count + add).min(*cap);
                }
                *next.entry(after).or_default() += ways * more;
            }
        }
        states = next;
    }
    let mut met = 0.0;
    for (state, ways) in &states {
        let counts = &state[sizes.len()..];
        let mut at = read.iter();
        let holds = goal.iter().fold(false, |any, all| {
            // Every clause takes its own counter, whether or not the ones before it hold.
            let all =
                all.iter().zip(at.by_ref()).filter(|(c, i)| !(c.min..=c.max).contains(&i32::from(counts[**i]))).count()
                    == 0;
            any || all
        });
        if holds {
            met += ways * dealt(rest, sizes.iter().zip(state).map(|(size, full)| size - i32::from(*full)));
        }
    }
    Ok((met / dealt(size, sizes.iter().copied())).clamp(0.0, 1.0))
}

/// The ways to fill stretches of these lengths from `cards` cards.
fn dealt(cards: i32, lengths: impl Iterator<Item = i32>) -> f64 {
    let mut left = cards;
    let mut ways = 1.0;
    for length in lengths {
        ways *= hand::binomial(left, length);
        left -= length;
    }
    ways
}

/// A count of cards, which a Deck's size bounds.
fn small(cards: i32) -> u8 {
    u8::try_from(cards.clamp(0, 100)).unwrap_or(100)
}

/// Every way to put some of `left` copies of a card in stretches of these `sizes`: how many in each, and in how many ways.
/// Whether there were at most `most` of them; it stops at the first one more.
fn every_deal(
    sizes: &[i32],
    left: i32,
    ways: f64,
    put: &mut Vec<i32>,
    out: &mut Vec<(Vec<i32>, f64)>,
    most: usize,
) -> bool {
    let Some(size) = sizes.get(put.len()) else {
        if out.len() == most {
            return false;
        }
        out.push((put.clone(), ways));
        return true;
    };
    for n in 0..=left.min(*size) {
        put.push(n);
        if !every_deal(sizes, left - n, ways * hand::binomial(left, n), put, out, most) {
            return false;
        }
        put.pop();
    }
    true
}
