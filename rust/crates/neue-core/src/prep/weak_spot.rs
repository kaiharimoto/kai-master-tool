//! Where the person loses most at an event, by the games logged. Not Kotlin's, which names the games that narrow the range alone:
//! two strangers who had lost twice going second were told to play going first, and doubted it (`docs/usability/event-week.md`).

use super::test_stats::{Prior, Row, row_of, smooth};
use crate::shootout::double;

/// Fewer games of a turn than this, and losing them is one day's luck: nothing is said.
const ENOUGH: i32 = 2;

/// An opponent and a turn: the deck, its name as the games keep it, and the record there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeakSpot {
    /// The opponent's key.
    pub opponent: String,
    /// Its name.
    pub name: String,
    /// Going second, and not first.
    pub second: bool,
    /// Won.
    pub won: i32,
    /// Lost.
    pub lost: i32,
}

impl WeakSpot {
    /// "going second against `name`, where you are 0–2".
    #[must_use]
    pub fn words(&self, name: &str) -> String {
        let turn = if self.second { "going second" } else { "going first" };
        format!("{turn} against {name}, where you are {}\u{2013}{}", self.won, self.lost)
    }
}

/// The turn against a deck of the field that costs most: its share times how far the rate there, leaning on even as every rate
/// does, stands under even. Only a turn lost more than it was won; none where there is none.
#[must_use]
pub fn of(rows: &[Row], shares: &[(String, i32)]) -> Option<WeakSpot> {
    let mut worst: Option<(f64, WeakSpot)> = None;
    for (key, share) in shares.iter().filter(|(_, share)| *share > 0) {
        let Some(row) = row_of(rows, key) else { continue };
        for (second, rate) in [(false, row.first), (true, row.second)] {
            let (won, lost) = (rate.wins, rate.games - rate.wins);
            let costs = double(*share) * (0.5 - smooth(Some(rate), Prior::default()));
            if rate.games >= ENOUGH && lost > won && worst.as_ref().is_none_or(|(most, _)| costs > *most) {
                let (opponent, name) = (key.clone(), row.name.clone());
                worst = Some((costs, WeakSpot { opponent, name, second, won, lost }));
            }
        }
    }
    worst.map(|(_, spot)| spot)
}
