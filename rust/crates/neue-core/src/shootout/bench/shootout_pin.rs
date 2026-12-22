//! `core/shootout/bench/ShootoutPin.kt`: a pin carried onto what the bench can deal now, every change said.

use super::shootout_words::situation;
use crate::shootout::model::trial::Stratum;

/// `carry(pin, strata, waiting, opponent)`: the same stratum, else the same turn in the nearest game, else no pin; with
/// the words for a change.
#[must_use]
pub fn carry(
    pin: Option<Stratum>,
    strata: &[Stratum],
    waiting: &[(Stratum, String)],
) -> (Option<Stratum>, Option<String>) {
    let Some(was) = pin.filter(|p| !strata.contains(p)) else { return (pin, None) };
    let why = waiting.iter().find(|(s, _)| *s == was).map_or_else(String::new, |(_, why)| format!(" ({why})"));
    let turn = || strata.iter().copied().filter(|s| s.going_first() == was.going_first());
    let near = turn().find(|s| !s.sided()).or_else(|| turn().next());
    let end = near.map_or_else(
        || "so the pin is off and the picker chooses.".to_string(),
        |near| format!("so the session deals “{}” only.", situation(near)),
    );
    (near, Some(format!("“{}” cannot be dealt here{why}, {end}", situation(was))))
}
