//! `core/ai/chessy/gifts/GiftCollection.kt`: what she has given you: each gift's id and how many times, kept as
//! `AiPrefs.chessyGifts`. Once received, a gift is yours for good.
//!
//! Parity lane: `chessy-gifts`.

use super::gift_catalog::{GiftCatalog, GiftKind};
use crate::kotlin::is_blank;
use crate::kotlinx::Map;
use crate::layout::float;

/// `GiftCollection`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct GiftCollection {
    /// Each gift's id and how many times it was given.
    pub counts: Map<String, i32>,
}

/// `Progress`: how much of a catalogue is collected: overall, per kind as (have, of), and every gift ever given, repeats
/// too.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(missing_docs)]
pub struct Progress {
    pub have: i32,
    pub of: i32,
    pub per_kind: Vec<(GiftKind, (i32, i32))>,
    pub received: i32,
}

impl Progress {
    /// `share`.
    #[must_use]
    pub fn share(&self) -> f32 {
        if self.of == 0 { 0.0 } else { float(self.have) / float(self.of) }
    }
}

fn count(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

impl GiftCollection {
    /// `owned`.
    #[must_use]
    pub fn owned(&self, id: &str) -> bool {
        self.times(id) > 0
    }

    /// `times`.
    #[must_use]
    pub fn times(&self, id: &str) -> i32 {
        self.counts.0.iter().find(|(k, _)| k == id).map_or(0, |(_, n)| *n)
    }

    /// `record`: one more of `id`.
    #[must_use]
    pub fn record(&self, id: &str) -> Self {
        let mut counts = self.counts.clone();
        let next = self.times(id).wrapping_add(1);
        match counts.0.iter_mut().find(|(k, _)| k == id) {
            Some((_, n)) => *n = next,
            None => counts.0.push((id.to_string(), next)),
        }
        Self { counts }
    }

    /// `progress`: how much of `catalog` is collected.
    #[must_use]
    pub fn progress(&self, catalog: &GiftCatalog) -> Progress {
        let per_kind: Vec<(GiftKind, (i32, i32))> = GiftKind::ENTRIES
            .into_iter()
            .map(|k| {
                let items = catalog.of_kind(k);
                (k, (count(items.iter().filter(|i| self.owned(&i.id)).count()), count(items.len())))
            })
            .collect();
        Progress {
            have: per_kind.iter().map(|(_, (have, _))| have).sum(),
            of: per_kind.iter().map(|(_, (_, of))| of).sum(),
            per_kind,
            received: self.counts.0.iter().fold(0, |sum: i32, (_, n)| sum.wrapping_add(*n)),
        }
    }
}

/// `GiftCollection.sanitised`: a stored map made safe: blank ids and counts below one dropped.
#[must_use]
pub fn sanitised(raw: &Map<String, i32>) -> Map<String, i32> {
    Map(raw.0.iter().filter(|(k, n)| !is_blank(k) && *n > 0).cloned().collect())
}
