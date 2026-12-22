//! `core/prep/TestStats.kt`, borrowed: only [`Rate`]. The matrix and what it is worth in matches are Prep's slice.
//!
//! Parity lane: `ai-proposals`.

/// `TestStats.Rate`: `wins` out of `games` decided games.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rate {
    /// The games won.
    pub wins: i32,
    /// The decided games.
    pub games: i32,
}

impl Rate {
    /// `pct`: the share won, 0 of none.
    #[must_use]
    pub fn pct(self) -> f64 {
        if self.games == 0 { 0.0 } else { f64::from(self.wins) / f64::from(self.games) }
    }

    /// `wilson(z)`: the Wilson score interval; no games is no knowledge, 0 to 1.
    #[must_use]
    pub fn wilson(self, z: f64) -> (f64, f64) {
        if self.games == 0 {
            return (0.0, 1.0);
        }
        let n = f64::from(self.games);
        let p = self.pct();
        let z2 = z * z;
        let centre = p + z2 / (2.0 * n);
        let spread = z * (p * (1.0 - p) / n + z2 / (4.0 * n * n)).sqrt();
        let denominator = 1.0 + z2 / n;
        (((centre - spread) / denominator).clamp(0.0, 1.0), ((centre + spread) / denominator).clamp(0.0, 1.0))
    }
}
