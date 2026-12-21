//! `core/ai/proposals`: Ai's proposals are a later slice. Only what may measure an expected value is here, which
//! `deck_propose`'s schema offers.
//!
//! Parity lane: `ai-catalogue`.

/// `Expect.KINDS` (`Proposals.kt`): series, goldfish, shootout, games and exact.
pub(crate) const EXPECT_KINDS: &[&str] = &["series", "goldfish", "shootout", "games", "exact"];
