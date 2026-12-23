//! `core/world/HandMath.kt`'s `HandCounter` and `Bound`: exact odds over a deck seen as named sets of cards that may
//! overlap, by dynamic programming over each set's count; `RoleOdds`, the same over disjoint roles; and `Matching`, a
//! hand that fills every need of a combo.
//!
//! The states are a `java.util.HashMap` from a key to its ways, and a hand's chance is the sum of its states' ways in
//! the map's order, so the map is Java's here ([`JavaHashMap`]): the sum is Kotlin's, bit for bit.
//!
//! Parity lanes: `world-hands`, `mapper-library`.

use crate::hand;
use crate::kotlin::java_hash_map::JavaHashMap;
use crate::kotlin::random::Random;
use crate::kotlinx::Set;

/// `Bound`: a clause on the `set`th set, between `min` and `max` of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bound {
    /// `set`.
    pub set: usize,
    /// `min`.
    pub min: i32,
    /// `max`.
    pub max: i32,
}

/// `HandCounter.MAX_SETS`.
pub const MAX_SETS: usize = 62;

/// `HandCounter.TooBig`: the states would not fit a `Long`'s key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TooBig;

impl TooBig {
    /// Its message.
    pub const WORDS: &'static str = "too many groups at once to count exactly";
}

/// `HandCounter`: a deck's atoms, the cards that belong to exactly the same sets, and how many there are of each.
#[derive(Debug, Clone)]
pub struct HandCounter {
    /// `size`.
    pub size: i32,
    atoms: Vec<(i64, i32)>,
    /// The mask of sets each card of the deck belongs to.
    cards: Vec<i64>,
    /// `sets`.
    pub sets: usize,
}

impl HandCounter {
    /// `HandCounter.of(deck, sets)`: `deck`'s cards by name, and the named sets a condition reads.
    ///
    /// # Panics
    ///
    /// More than [`MAX_SETS`] sets, where Kotlin's `require` throws.
    #[must_use]
    pub fn of(deck: &[String], sets: &[Vec<String>]) -> Self {
        assert!(sets.len() <= MAX_SETS, "at most {MAX_SETS} groups and cards at once");
        let masks: Vec<i64> = deck
            .iter()
            .map(|name| {
                sets.iter()
                    .enumerate()
                    .fold(0_i64, |acc, (i, s)| if s.contains(name) { acc | (1_i64 << i) } else { acc })
            })
            .collect();
        let mut atoms: Vec<(i64, i32)> = Vec::new();
        for m in &masks {
            match atoms.iter_mut().find(|(k, _)| k == m) {
                Some(a) => a.1 += 1,
                None => atoms.push((*m, 1)),
            }
        }
        atoms.sort_by_key(|a| a.0);
        Self { size: i32::try_from(deck.len()).expect("a deck"), atoms, cards: masks, sets: sets.len() }
    }

    /// `HandCounter.ofCounts(counts, size)`: a deck of `counts` cards in disjoint sets and the rest in none.
    ///
    /// # Errors
    ///
    /// Too many roles, or more cards in them than the deck has, in Kotlin's words.
    pub fn of_counts(counts: &[i32], size: i32) -> Result<Self, String> {
        if counts.len() > MAX_SETS {
            return Err(format!("at most {MAX_SETS} roles"));
        }
        let rest = size.wrapping_sub(counts.iter().fold(0, |a, n| a.wrapping_add(*n)));
        if rest < 0 {
            return Err("the roles hold more cards than the deck".to_string());
        }
        let mut atoms: Vec<(i64, i32)> =
            counts.iter().enumerate().map(|(i, n)| (1_i64 << i, *n)).filter(|(_, n)| *n > 0).collect();
        atoms.push((0, rest));
        let cards = atoms.iter().flat_map(|(m, n)| std::iter::repeat_n(*m, usize::try_from(*n).unwrap_or(0))).collect();
        Ok(Self { size, atoms, cards, sets: counts.len() })
    }

    /// `distribution(hand)`: every hand by how many of each set it holds, with its chance.
    ///
    /// # Errors
    ///
    /// The states would not fit a `Long`'s key.
    pub fn distribution(&self, hand: i32) -> Result<Vec<(Vec<i32>, f64)>, TooBig> {
        let h = hand.clamp(0, self.size);
        self.walk(h, &vec![h; self.sets])
    }

    /// `simulate(goal, hand, trials, seed)`: hands met out of `trials` seeded shuffles, the check on
    /// [`HandCounter::probability`].
    #[must_use]
    pub fn simulate(&self, goal: &[Vec<Bound>], hand: i32, trials: i32, seed: i64) -> i32 {
        let h = hand.clamp(0, self.size);
        let mut random = Random::new(seed);
        let mut deck = self.cards.clone();
        let mut hits = 0;
        for _ in 0..trials {
            let mut counts = vec![0_i32; self.sets];
            // A partial Fisher and Yates over whatever order the last trial left: each draw is still a fair one.
            for i in 0..h {
                let j = i + random.next_int_until(self.size - i);
                let at = |k: i32| usize::try_from(k).expect("a card of the deck");
                deck.swap(at(i), at(j));
                let mut bits = deck[at(i)];
                while bits != 0 {
                    counts[usize::try_from(bits.trailing_zeros()).expect("a set")] += 1;
                    bits &= bits - 1;
                }
            }
            if meets(&counts, goal) {
                hits += 1;
            }
        }
        hits
    }

    /// `probability(goal, hand)`: the chance a hand of `hand` meets any of `goal`'s lists, each all of its bounds.
    ///
    /// # Errors
    ///
    /// The states would not fit a `Long`'s key, where Kotlin throws `TooBig`.
    pub fn probability(&self, goal: &[Vec<Bound>], hand: i32) -> Result<f64, TooBig> {
        let h = hand.clamp(0, self.size);
        let mut cap = vec![0_i32; self.sets];
        for b in goal.iter().flatten() {
            let wide = if b.max < h { b.max + 1 } else { 0 };
            cap[b.set] = cap[b.set].max(b.min.min(h + 1)).max(wide).clamp(0, h + 1);
        }
        let mut p = 0.0;
        for (counts, w) in self.walk(h, &cap)? {
            if meets(&counts, goal) {
                p += w;
            }
        }
        Ok(p.clamp(0.0, 1.0))
    }

    fn walk(&self, h: i32, cap: &[i32]) -> Result<Vec<(Vec<i32>, f64)>, TooBig> {
        let base: Vec<i64> = (0..=self.sets).map(|i| i64::from(if i == 0 { h + 1 } else { cap[i - 1] + 1 })).collect();
        let mut mul = vec![0_i64; self.sets + 1];
        let mut m: i64 = 1;
        for i in 0..base.len() {
            mul[i] = m;
            if m > i64::MAX / base[i] {
                return Err(TooBig);
            }
            m *= base[i];
        }
        let digit = |key: i64, i: usize| i32::try_from((key / mul[i]) % base[i]).expect("a digit");
        let mut states: JavaHashMap<i64, f64> = JavaHashMap::new();
        states.put(0, 1.0);
        for (mask, copies) in &self.atoms {
            let mut next: JavaHashMap<i64, f64> = JavaHashMap::with_capacity(states.len() * 2);
            for (key, ways) in states.iter() {
                let drawn = digit(*key, 0);
                for k in 0..=(*copies).min(h - drawn) {
                    let mut nk = key + i64::from(k) * mul[0];
                    if k > 0 {
                        let mut bits = *mask;
                        while bits != 0 {
                            let s = usize::try_from(bits.trailing_zeros()).expect("a set");
                            bits &= bits - 1;
                            let d = digit(*key, s + 1);
                            let up = cap[s].min(d + k);
                            nk += i64::from(up - d) * mul[s + 1];
                        }
                    }
                    let w = ways * hand::binomial(*copies, k);
                    let had = next.get(nk).copied().unwrap_or(0.0);
                    next.put(nk, had + w);
                }
            }
            states = next;
        }
        let all = hand::binomial(self.size, h);
        Ok(states
            .iter()
            .filter(|(key, _)| digit(*key, 0) == h)
            .map(|(key, ways)| ((0..self.sets).map(|i| digit(*key, i + 1)).collect(), ways / all))
            .collect())
    }
}

/// `HandCounter.meets(counts, goal)`: any of the lists holds, each all of its bounds.
#[must_use]
pub fn meets(counts: &[i32], goal: &[Vec<Bound>]) -> bool {
    goal.iter().any(|all| all.iter().all(|b| counts[b.set] >= b.min && counts[b.set] <= b.max))
}

/// `RoleOdds`: exact odds over a deck of disjoint roles and the rest. The hands that meet the goal are listed once, and
/// every deck tried is a sum over that list.
#[derive(Debug, Clone)]
pub struct RoleOdds {
    /// `hits`: every count of each role a hand can hold that meets the goal.
    pub hits: Vec<Vec<i32>>,
    hand: i32,
}

impl RoleOdds {
    /// `RoleOdds(roles, words, goal, hand)`: `words` are the goal's words as sets of roles.
    #[must_use]
    pub fn new(roles: usize, words: &[Vec<usize>], goal: &[Vec<Bound>], hand: i32) -> Self {
        fn deal(k: &mut Vec<i32>, roles: usize, left: i32, met: &mut dyn FnMut(&[i32])) {
            if k.len() == roles {
                met(k);
                return;
            }
            for x in 0..=left {
                k.push(x);
                deal(k, roles, left - x, met);
                k.pop();
            }
        }
        let mut hits = Vec::new();
        deal(&mut Vec::new(), roles, hand, &mut |k| {
            let counts: Vec<i32> = words.iter().map(|w| w.iter().map(|i| k[*i]).sum()).collect();
            if meets(&counts, goal) {
                hits.push(k.to_vec());
            }
        });
        Self { hits, hand }
    }

    /// `probability(counts, size)`: from a deck of `size` holding `counts` of each role.
    #[must_use]
    pub fn probability(&self, counts: &[i32], size: i32) -> f64 {
        let rest = size.wrapping_sub(counts.iter().fold(0, |a, n| a.wrapping_add(*n)));
        if rest < 0 || size < self.hand {
            return 0.0;
        }
        let mut p = 0.0;
        for k in &self.hits {
            let mut w = hand::binomial(rest, self.hand - k.iter().sum::<i32>());
            for (n, k) in counts.iter().zip(k) {
                if w == 0.0 {
                    break;
                }
                w *= hand::binomial(*n, *k);
            }
            p += w;
        }
        (p / hand::binomial(size, self.hand)).clamp(0.0, 1.0)
    }

    /// `RoleOdds.compositions(roles, hand)`: how many hits there are at worst.
    #[must_use]
    pub fn compositions(roles: i32, hand: i32) -> i64 {
        (1..=roles).fold(1_i64, |a, i| a * i64::from(hand + i) / i64::from(i))
    }
}

/// `Matching.fits(hand, needs)`: whether each need is filled by a different card of the hand.
#[must_use]
pub fn fits(hand: &[String], needs: &[Set<String>]) -> bool {
    fn go(hand: &[String], order: &[&Set<String>], used: &mut [bool]) -> bool {
        let Some((need, rest)) = order.split_first() else { return true };
        (0..hand.len()).any(|j| {
            if used[j] || !need.0.contains(&hand[j]) {
                return false;
            }
            used[j] = true;
            let done = go(hand, rest, used);
            used[j] = done;
            done
        })
    }
    let mut order: Vec<&Set<String>> = needs.iter().collect();
    order.sort_by_key(|s| hand.iter().filter(|c| s.0.contains(c)).count());
    go(hand, &order, &mut vec![false; hand.len()])
}

/// `Matching.MAX_OVERLAPPING`.
pub const MAX_OVERLAPPING: usize = 5;

/// `Matching.hall(needs)`: the needs as at-least clauses on unions of them, by Hall's theorem, so they can be counted.
///
/// # Errors
///
/// Too many different needs that share cards, in Kotlin's words.
pub fn hall(needs: &[(Set<String>, i32)]) -> Result<Vec<(Set<String>, i32)>, String> {
    let apart = |a: &Set<String>, b: &Set<String>| !a.0.iter().any(|x| b.0.contains(x));
    if needs.iter().enumerate().all(|(i, a)| needs[i + 1..].iter().all(|b| apart(&a.0, &b.0))) {
        return Ok(needs.to_vec());
    }
    if needs.len() > MAX_OVERLAPPING {
        return Err(format!(
            "a combo with more than {MAX_OVERLAPPING} different needs that share cards cannot be counted exactly: name fewer, or name cards rather than groups"
        ));
    }
    let mut out: Vec<(Set<String>, i32)> = Vec::new();
    for mask in 1_usize..1 << needs.len() {
        let some = || needs.iter().enumerate().filter(|(i, _)| mask & (1 << i) != 0).map(|(_, n)| n);
        let union = Set(crate::ai::distinct(some().flat_map(|(s, _)| s.0.iter().cloned())));
        let n: i32 = some().map(|(_, n)| n).sum();
        match out.iter_mut().find(|(s, _)| *s == union) {
            Some((_, most)) => *most = n.max(*most),
            None => out.push((union, n)),
        }
    }
    Ok(out)
}
