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
pub(crate) const TOO_MANY: &str = "too many looks at once to count exactly";

/// The most ways of dealing a kind of card that are tried over a whole question. One that people ask takes a few hundred. A
/// million took 86 ms in a release build, which a page that counts a question as it is drawn would show.
const MOST_STEPS: u32 = 250_000;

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
    // How full each stretch is, then each counter: the ways to come to it.
    let mut states: BTreeMap<Vec<i32>, f64> = BTreeMap::from([(vec![0; sizes.len() + counters.len()], 1.0)]);
    let mut steps = 0;
    for (kind, copies) in kinds {
        let mut next = BTreeMap::new();
        for (state, ways) in &states {
            let mut dealing = Dealing { kind, sizes: &sizes, counters: &counters, next: &mut next, steps: &mut steps };
            dealing.deal(&mut state.clone(), 0, copies, *ways)?;
        }
        states = next;
    }
    let mut met = 0.0;
    for (state, ways) in &states {
        let (full, counts) = state.split_at(sizes.len());
        let mut at = read.iter();
        let holds = goal.iter().fold(false, |any, all| {
            // Every clause takes its own counter, whether or not the ones before it hold.
            let all = all.iter().zip(at.by_ref()).filter(|(c, i)| !(c.min..=c.max).contains(&counts[**i])).count() == 0;
            any || all
        });
        if holds {
            met += ways * dealt(rest, sizes.iter().zip(full).map(|(size, full)| size - full));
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

/// One kind of card being dealt over the stretches from one state.
struct Dealing<'a> {
    kind: u64,
    sizes: &'a [i32],
    counters: &'a [Counter],
    next: &'a mut BTreeMap<Vec<i32>, f64>,
    steps: &'a mut u32,
}

impl Dealing<'_> {
    /// Every way to put some of `left` copies in the stretches from the `at`th on.
    fn deal(&mut self, state: &mut Vec<i32>, at: usize, left: i32, ways: f64) -> Result<(), String> {
        let Some(size) = self.sizes.get(at) else {
            *self.next.entry(state.clone()).or_default() += ways;
            return Ok(());
        };
        let before = state.clone();
        for put in 0..=left.min(size - state[at]) {
            *self.steps += 1;
            if *self.steps > MOST_STEPS {
                return Err(TOO_MANY.to_string());
            }
            state[at] = before[at] + put;
            for (i, c) in self.counters.iter().enumerate() {
                if self.kind & 1 << c.set != 0 && (c.from..c.to).contains(&at) {
                    let i = self.sizes.len() + i;
                    state[i] = (before[i] + put).min(c.cap);
                }
            }
            self.deal(state, at + 1, left - put, ways * hand::binomial(left, put))?;
        }
        *state = before;
        Ok(())
    }
}
