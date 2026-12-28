//! `core/prep/Drill.kt`: siding drills by Leitner boxes, an answer scored against the plan copy by copy.

use crate::shootout::double_of;
use crate::stored::generated::DrillStat;

/// `TOP_BOX`.
pub const TOP_BOX: i32 = 4;

const HOUR: i64 = 60 * 60 * 1000;
const DAY: i64 = 24 * HOUR;

/// How long after its last answer a drill in each box is due again.
const DUE_AFTER: [i64; 5] = [0, HOUR, DAY, 3 * DAY, 7 * DAY];

/// `Score`: out and in apart, each its copies right, wrong and missed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Score {
    /// Taken out as the plan does.
    pub out_right: usize,
    /// Taken out though the plan keeps them.
    pub out_wrong: usize,
    /// Not taken out though the plan does.
    pub out_missed: usize,
    /// Brought in as the plan does.
    pub in_right: usize,
    /// Brought in though the plan does not.
    pub in_wrong: usize,
    /// Not brought in though the plan does.
    pub in_missed: usize,
}

impl Score {
    /// `perfect`.
    #[must_use]
    pub fn perfect(self) -> bool {
        self.out_wrong == 0 && self.out_missed == 0 && self.in_wrong == 0 && self.in_missed == 0
    }

    /// `fraction`: right copies over everything the plan or the answer named; an empty plan answered so is 1.
    #[must_use]
    pub fn fraction(self) -> f64 {
        let right = self.out_right + self.in_right;
        let all = right + self.out_wrong + self.out_missed + self.in_wrong + self.in_missed;
        if all == 0 { 1.0 } else { double_of(right) / double_of(all) }
    }
}

/// `score(planOut, planIn, pickedOut, pickedIn)`: as multisets, order never counting.
#[must_use]
pub fn score(plan_out: &[i32], plan_in: &[i32], picked_out: &[i32], picked_in: &[i32]) -> Score {
    let (out_right, out_wrong, out_missed) = compare(plan_out, picked_out);
    let (in_right, in_wrong, in_missed) = compare(plan_in, picked_in);
    Score { out_right, out_wrong, out_missed, in_right, in_wrong, in_missed }
}

/// Right, wrong, missed.
fn compare(plan: &[i32], picked: &[i32]) -> (usize, usize, usize) {
    let mut left = plan.to_vec();
    let mut right = 0;
    for id in picked {
        if let Some(at) = left.iter().position(|p| p == id) {
            left.swap_remove(at);
            right += 1;
        }
    }
    (right, picked.len() - right, plan.len() - right)
}

/// `update(stat, score, now)`: perfect climbs a box, three quarters right drops one, anything worse goes to the first.
#[must_use]
pub fn update(stat: &DrillStat, score: Score, now: i64) -> DrillStat {
    let box_ = if score.perfect() {
        stat.box_.wrapping_add(1).min(TOP_BOX)
    } else if score.fraction() >= 0.75 {
        stat.box_.wrapping_sub(1).max(0)
    } else {
        0
    };
    after(stat, score.perfect(), box_, now)
}

fn after(stat: &DrillStat, right: bool, box_: i32, now: i64) -> DrillStat {
    DrillStat {
        seen: stat.seen.wrapping_add(1),
        correct: stat.correct.wrapping_add(i32::from(right)),
        last_at: now,
        box_,
    }
}

/// How long a drill in `box_` waits.
fn wait(box_: i32) -> i64 {
    DUE_AFTER[usize::try_from(box_.clamp(0, TOP_BOX)).unwrap_or(0)]
}

/// `next(keys, stats, now)`: due before not due, the one just answered after another, then the lowest box, the one
/// answered longest ago, and the order given. None for no keys.
#[must_use]
pub fn next<'k>(keys: &[&'k str], stats: &[(String, DrillStat)], now: i64) -> Option<&'k str> {
    // (seen, last_at, box): a drill never asked is box 0, never answered.
    let stat = |key: &str| stats.iter().find(|(k, _)| k == key).map_or((0, 0, 0), |(_, s)| (s.seen, s.last_at, s.box_));
    let latest = keys.iter().map(|k| stat(k).1).max()?;
    keys.iter()
        .enumerate()
        .min_by_key(|(at, key)| {
            let (seen, last, box_) = stat(key);
            let due = seen == 0 || now.wrapping_sub(last) >= wait(box_) || ahead(last, now);
            let just = keys.len() > 1 && seen > 0 && last == latest;
            (!due, just, box_, last, *at)
        })
        .map(|(_, key)| *key)
}

/// `dueAt(stat)`: at once for a new one, else its box's wait after the last try.
#[must_use]
pub fn due_at(stat: Option<&DrillStat>) -> i64 {
    stat.filter(|s| s.seen != 0).map_or(0, |s| s.last_at.wrapping_add(wait(s.box_)))
}

/// `isDue(stat, now)`.
#[must_use]
pub fn is_due(stat: Option<&DrillStat>, now: i64) -> bool {
    due_at(stat) <= now || stat.is_some_and(|s| ahead(s.last_at, now))
}

/// Answered in a time still to come, while the clock stood ahead (B1307): its wait would be as long as that. Another device's may run
/// on a little.
fn ahead(last: i64, now: i64) -> bool {
    last.wrapping_sub(now) > HOUR
}

/// `dueWords(stat, now)`: "due now", "due in 5 hours", "due in 3 days".
#[must_use]
pub fn due_words(stat: Option<&DrillStat>, now: i64) -> String {
    let wait = due_at(stat).wrapping_sub(now);
    if is_due(stat, now) {
        "due now".to_string()
    } else if wait < DAY {
        format!("due in {} {}", ((wait + HOUR - 1) / HOUR).max(1), if wait <= HOUR { "hour" } else { "hours" })
    } else {
        format!("due in {} days", wait.wrapping_add(DAY - 1) / DAY)
    }
}

/// `answered(stat, right, now)`: a drill from a mistake, simply right or wrong.
#[must_use]
pub fn answered(stat: &DrillStat, right: bool, now: i64) -> DrillStat {
    after(stat, right, if right { stat.box_.wrapping_add(1).min(TOP_BOX) } else { 0 }, now)
}

/// `key(matchupId, turn)`.
#[must_use]
pub fn key(matchup_id: &str, turn: &str) -> String {
    format!("{matchup_id}:{turn}")
}

/// `MisplayDrills.PREFIX`: a drill made from a mistake, kept in the same boxes as the siding drills (`misplay:<replay>:
/// <step>`). The drills themselves are the coach's (`core/duel/coach`, R6.6); a reader of the boxes tells the kinds apart.
pub const MISPLAY: &str = "misplay:";

/// `MisplayDrills.key(replay, at)`.
#[must_use]
pub fn misplay_key(replay: &str, at: i32) -> String {
    format!("{MISPLAY}{replay}:{at}")
}

/// `MisplayDrills.isMisplay(key)`.
#[must_use]
pub fn is_misplay(key: &str) -> bool {
    key.starts_with(MISPLAY)
}
