//! `core/world/HandMath.kt`'s `HandCounter` and `Bound`: exact odds over a deck seen as named sets of cards that may
//! overlap, by dynamic programming over each set's count. Only what the starter odds read is here.
//!
//! The states are a `java.util.HashMap` from a key to its ways, and a hand's chance is the sum of its states' ways in
//! the map's order, so the map is Java's here ([`JavaHashMap`]): the sum is Kotlin's, bit for bit.
//!
//! Parity lane: `mapper-library`.

use crate::hand;
use crate::kotlin::java_hash_map::JavaHashMap;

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

/// `HandCounter`: a deck's atoms, the cards that belong to exactly the same sets, and how many there are of each.
#[derive(Debug, Clone)]
pub struct HandCounter {
    /// `size`.
    pub size: i32,
    atoms: Vec<(i64, i32)>,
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
        for m in masks {
            match atoms.iter_mut().find(|(k, _)| *k == m) {
                Some(a) => a.1 += 1,
                None => atoms.push((m, 1)),
            }
        }
        atoms.sort_by_key(|a| a.0);
        Self { size: i32::try_from(deck.len()).expect("a deck"), atoms, sets: sets.len() }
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
