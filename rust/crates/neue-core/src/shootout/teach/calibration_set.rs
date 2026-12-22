//! `core/shootout/teach/CalibrationSet.kt`: a fixed set of hands that covers the matchup's kinds of hand evenly, the
//! hands the model is least sure of first.

use super::hand_kinds::HandKind;
use super::trust::RECHECK;
use crate::kotlin::random::Random;
use crate::shootout::Thrown;
use crate::shootout::bench::deck_bench::Bench;
use crate::shootout::model::trial::Stratum;
use crate::shootout::select::proposal::{Proposal, Rate, Reason};

/// `MIN`.
pub const MIN: usize = 24;
/// `MAX`.
pub const MAX: usize = 40;
/// `SIZE`.
pub const SIZE: usize = 32;
/// `SHORT_PER_KIND`: hands a kind in a short set.
pub const SHORT_PER_KIND: usize = RECHECK;
/// `DEALT`: hands dealt a stratum to choose from.
pub const DEALT: usize = 300;

/// `pick(bench, size, random, uncertainty, strata)`: Kotlin's default random is `Random(1)`.
pub fn pick(
    bench: &Bench<'_>,
    size: usize,
    random: &mut Random,
    uncertainty: &dyn Fn(&Rate) -> f64,
    strata: &[Stratum],
) -> Result<Vec<Rate>, Thrown> {
    choose(bench, size.clamp(MIN, MAX), usize::MAX, random, uncertainty, strata)
}

/// `short(bench, random, uncertainty, strata)`: [`SHORT_PER_KIND`] hands of each kind that occurs.
pub fn short(
    bench: &Bench<'_>,
    random: &mut Random,
    uncertainty: &dyn Fn(&Rate) -> f64,
    strata: &[Stratum],
) -> Result<Vec<Rate>, Thrown> {
    choose(bench, usize::MAX, SHORT_PER_KIND, random, uncertainty, strata)
}

fn choose(
    bench: &Bench<'_>,
    size: usize,
    per_kind: usize,
    random: &mut Random,
    uncertainty: &dyn Fn(&Rate) -> f64,
    strata: &[Stratum],
) -> Result<Vec<Rate>, Thrown> {
    let mut dealt: Vec<Stratum> = bench.strata.iter().copied().filter(|s| strata.contains(s)).collect();
    if dealt.is_empty() {
        dealt.clone_from(&bench.strata);
    }
    let kinds = HandKind::all(bench.alone());
    let mut buckets: Vec<Vec<Proposal>> = vec![Vec::new(); kinds.len()];
    for stratum in dealt {
        for _ in 0..DEALT {
            let (hand, opponent) = bench.decks.deal(stratum, random)?;
            let p = Proposal::Rate(Rate { hand, opponent, stratum, reason: Reason::Chosen });
            // The same cards on both sides in the same stratum are the same hand.
            if buckets.iter().flatten().any(|seen| *seen == p) {
                continue;
            }
            let kind = bench.kind_of(&p);
            let at = kinds.iter().position(|k| *k == kind).expect("a kind the bench has");
            buckets[at].push(p);
        }
    }
    let mut queues: Vec<Vec<Rate>> = Vec::new();
    for bucket in buckets.into_iter().filter(|b| !b.is_empty()) {
        let mut weighed: Vec<(f64, Rate)> = bucket
            .into_iter()
            .filter_map(|p| match p {
                Proposal::Rate(r) => Some((uncertainty(&r), r)),
                Proposal::Compare(_) => None,
            })
            .collect();
        weighed.sort_by(|a, b| b.0.total_cmp(&a.0));
        queues.push(weighed.into_iter().map(|(_, r)| r).collect());
    }
    let mut out = Vec::new();
    let rounds = queues.iter().map(Vec::len).max().unwrap_or(0).min(per_kind);
    for round in 0..rounds {
        for queue in &queues {
            if out.len() < size
                && let Some(r) = queue.get(round)
            {
                out.push(r.clone());
            }
        }
    }
    Ok(out)
}
