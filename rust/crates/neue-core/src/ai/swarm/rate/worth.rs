//! What a part is worth to the event: how often it comes up, by the share of the field it is about, by what a mistake there
//! costs. All three are the app's own counts, and one that nobody has counted weighs nothing either way.
//!
//! What a mistake costs is the misplay finder's: the points of win chance given up at the decisions it marked. Of few of them it
//! says little, so it is drawn toward an ordinary mistake's, [`ORDINARY`] points, as if [`UNSURE`] more had been counted.

use crate::ai::long_to_double;
use crate::ai::round_to_int;

/// What an ordinary mistake gives up, in points of win chance: where the misplay finder's own mark for one begins.
const ORDINARY: f64 = 10.0;
/// How many ordinary mistakes stand beside those counted.
const UNSURE: i64 = 5;
/// However cheap a part's mistakes are, it keeps this much of its weight.
pub const CHEAPEST: f64 = 0.5;
/// However dear, it never has more than this many times its weight.
pub const DEAREST: f64 = 2.0;
/// A part that comes up in fewer than so many of a hundred is looked up once and left.
pub const RARE: f64 = 0.02;

/// The mistakes marked at a part: how many, and the points of win chance they gave up together.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Mistakes {
    /// How many.
    pub n: i32,
    /// The points, together.
    pub points: f64,
}

impl Mistakes {
    /// One that gave up `points`, added.
    #[must_use]
    pub fn and(self, points: f64) -> Self {
        // A number that is none, out of a damaged file, is no mistake.
        if points.is_finite() && points > 0.0 {
            Self { n: self.n.saturating_add(1), points: self.points + points }
        } else {
            self
        }
    }

    /// Times an ordinary mistake: 1 where none was counted.
    #[must_use]
    pub fn dear(self) -> f64 {
        let n = i64::from(self.n.max(0));
        let all = self.points.max(0.0) / ORDINARY + long_to_double(UNSURE);
        (all / long_to_double(n + UNSURE)).clamp(CHEAPEST, DEAREST)
    }

    /// "4 mistakes, 14 points each"; none where none was counted.
    #[must_use]
    pub fn words(self) -> Option<String> {
        if self.n <= 0 {
            return None;
        }
        let each = round_to_int(self.points / f64::from(self.n));
        let (s, p) = (if self.n == 1 { "" } else { "s" }, if each == 1 { "" } else { "s" });
        Some(format!("{} mistake{s} there, about {each} point{p} of win chance each", self.n))
    }
}

/// How often it comes up, by its share of the field, by what a mistake there costs.
#[must_use]
pub fn weight(often: f64, share: f64, mistakes: Mistakes) -> f64 {
    let part = |x: f64| if x.is_finite() { x.clamp(0.0, 1.0) } else { 0.0 };
    part(often) * part(share) * mistakes.dear()
}

/// Whether a part of `often` that has something already takes no more writing: what comes up in one hand of two hundred is noted
/// once, and never studied again. How often alone says so, never what a mistake there costs.
#[must_use]
pub fn noted(often: f64, has: bool) -> bool {
    has && often < RARE
}
