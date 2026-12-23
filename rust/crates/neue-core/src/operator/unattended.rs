//! `Unattended.crashLoop` of `core/operator/Unattended.kt`: whether the app cannot open its window.
//!
//! Parity lane: `crash-loop`.

/// `Unattended.AT_START_MS`: a crash this soon after its run started counts as a crash at start.
pub const AT_START_MS: i64 = 20_000;

/// `Unattended.crashLoop`: whether the last two runs each crashed within [`AT_START_MS`] of starting, so the next start
/// shows the report that needs neither the kit nor the theme instead of a note that would never be drawn.
///
/// `runs` are each entry's `(run started, crashed)`, in any order; one run's several entries count once, by its first
/// crash. `previous` is when the run just before this one started: the newest crashed run must be that one, or a loop left
/// behind would bring the report back at every start after it.
#[must_use]
pub fn crash_loop(runs: &[(i64, i64)], previous: Option<i64>) -> bool {
    let Some(previous) = previous else { return false };
    let mut first_crash: Vec<(i64, i64)> = Vec::new();
    for &(start, crashed) in runs {
        match first_crash.iter_mut().find(|(s, _)| *s == start) {
            Some((_, first)) => *first = crashed.min(*first),
            None => first_crash.push((start, crashed)),
        }
    }
    first_crash.sort_by_key(|(start, _)| std::cmp::Reverse(*start));
    let [newest, before, ..] = first_crash[..] else { return false };
    let at_start = |(start, crashed): (i64, i64)| crashed >= start && crashed.wrapping_sub(start) <= AT_START_MS;
    newest.0 == previous && at_start(newest) && at_start(before)
}
