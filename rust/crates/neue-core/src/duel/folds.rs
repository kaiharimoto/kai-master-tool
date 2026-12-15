//! `core/duel/DuelFolds.kt`: the log folded once and kept. What was read of each entry, and the table every
//! [`DuelFolds::EVERY`] entries; on each sync only the entries not seen are read, and an edit before the end goes back
//! to the nearest table kept before it.
//!
//! Parity lane: `duel-log`.

use std::rc::Rc;

use super::Thrown;
use super::log::{DuelEntry, DuelHeader, DuelSetup};
use super::rules::{self, Outcome};
use super::state::DuelState;

/// What to keep of each entry, read with the table before and after it, and whether the table took it.
pub type Read<T> = Box<dyn Fn(&DuelEntry, &DuelState, &DuelState, bool) -> T>;

/// `DuelFolds<T>`.
pub struct DuelFolds<T> {
    read: Option<Read<T>>,
    entries: Vec<DuelEntry>,
    results: Vec<T>,
    snapshots: Vec<Rc<DuelState>>,
    tip: Rc<DuelState>,
}

impl<T: Clone> DuelFolds<T> {
    /// `EVERY`.
    pub const EVERY: usize = 32;

    /// `DuelFolds(header, read)`.
    #[must_use]
    pub fn new(header: &DuelHeader, read: Option<Read<T>>) -> Self {
        let tip = Rc::new(DuelSetup::initial(header));
        Self { read, entries: Vec::new(), results: Vec::new(), snapshots: vec![tip.clone()], tip }
    }

    /// `size`: how many entries of the log it holds.
    #[must_use]
    pub fn size(&self) -> usize {
        self.entries.len()
    }

    /// `sync(log)`: brought up to `log`; whatever it held past the first entry that differs is read again.
    ///
    /// # Errors
    ///
    /// Where Kotlin throws.
    pub fn sync(&mut self, log: &[DuelEntry]) -> Result<&mut Self, Thrown> {
        let m = self.entries.len().min(log.len());
        let mut k = 0;
        while k < m && self.entries[k] == log[k] {
            k += 1;
        }
        if k < self.entries.len() {
            self.truncate(k)?;
        }
        for e in &log[k..] {
            self.extend(e)?;
        }
        Ok(self)
    }

    /// `results(n)`: what was read of the first `n` entries.
    #[must_use]
    pub fn results(&self, n: usize) -> &[T] {
        &self.results[..n.min(self.results.len())]
    }

    /// `stateAt(n)`: the table after the first `n` entries of the log last synced.
    ///
    /// # Errors
    ///
    /// Where Kotlin throws.
    pub fn state_at(&self, n: usize) -> Result<Rc<DuelState>, Thrown> {
        let target = n.min(self.entries.len());
        if target == self.entries.len() {
            return Ok(self.tip.clone());
        }
        let base = target / Self::EVERY;
        let mut s = self.snapshots[base].clone();
        for e in &self.entries[base * Self::EVERY..target] {
            s = Self::fold(&s, e)?;
        }
        Ok(s)
    }

    fn fold(s: &Rc<DuelState>, e: &DuelEntry) -> Result<Rc<DuelState>, Thrown> {
        Ok(match rules::apply(s, &e.action, e.seat)? {
            Outcome::Ok(next) => next,
            Outcome::Refused(_) => s.clone(),
        })
    }

    fn extend(&mut self, e: &DuelEntry) -> Result<(), Thrown> {
        let (after, applied) = match rules::apply(&self.tip, &e.action, e.seat)? {
            Outcome::Ok(next) => (next, true),
            Outcome::Refused(_) => (self.tip.clone(), false),
        };
        if let Some(read) = &self.read {
            self.results.push(read(e, &self.tip, &after, applied));
        }
        self.entries.push(e.clone());
        self.tip = after;
        if self.entries.len().is_multiple_of(Self::EVERY) {
            self.snapshots.push(self.tip.clone());
        }
        Ok(())
    }

    fn truncate(&mut self, k: usize) -> Result<(), Thrown> {
        let state = self.state_at(k)?;
        self.entries.truncate(k);
        self.results.truncate(k);
        self.snapshots.truncate(k / Self::EVERY + 1);
        self.tip = state;
        Ok(())
    }
}
