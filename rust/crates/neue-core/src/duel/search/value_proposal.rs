//! `core/duel/search/SearchVersion.kt`, `ValueProposal`: value weights proposed by Ai (`value_propose`), checked before
//! they are kept. Only known weights, each from 0 to 20, the hold from 0.05 to 0.95, a why, and something changed from
//! the version in use; the rest stay that version's.
//!
//! Parity lane: `ladder-book`.

use super::search_version::{COORDINATES, PROPOSED, SearchVersion};
use super::turn_value::ValueWeights;

/// `ValueProposal.MAX_WEIGHT`.
pub const MAX_WEIGHT: f64 = 20.0;

/// The weights alone, `hold` left out: what `COORDINATES` names before it.
fn known() -> &'static [&'static str] {
    &COORDINATES[..COORDINATES.len() - 1]
}

fn slot<'a>(w: &'a mut ValueWeights, name: &str) -> Option<&'a mut f64> {
    Some(match name {
        "interruptions" => &mut w.interruptions,
        "negates" => &mut w.negates,
        "bodies" => &mut w.bodies,
        "set" => &mut w.set,
        "hand" => &mut w.hand,
        "handTraps" => &mut w.hand_traps,
        "damage" => &mut w.damage,
        "taken" => &mut w.taken,
        "theirBodies" => &mut w.their_bodies,
        "theirInterruptions" => &mut w.their_interruptions,
        _ => return None,
    })
}

/// A data class's own equality: its doubles compared as they are held, so 0 and -0 differ.
fn same(mut a: ValueWeights, mut b: ValueWeights) -> bool {
    a.version == b.version
        && known().iter().all(|k| slot(&mut a, k).map(|x| x.to_bits()) == slot(&mut b, k).map(|x| x.to_bits()))
}

/// `ValueProposal.of(from, weights, hold, chance, why)`: the proposal as a version made from `from`, its number set when it
/// is kept.
///
/// # Errors
///
/// Why it is refused, in words.
pub fn of(
    from: &SearchVersion,
    weights: &[(String, f64)],
    hold: Option<f64>,
    chance: Option<bool>,
    why: &str,
) -> Result<SearchVersion, String> {
    let mut unknown: Vec<&str> = weights.iter().map(|(k, _)| k.as_str()).filter(|k| !COORDINATES.contains(k)).collect();
    if !unknown.is_empty() {
        unknown.sort_by(|a, b| crate::kotlin::compare(a, b));
        return Err(format!("No such weight: {}. The weights are {}.", unknown.join(", "), known().join(", ")));
    }
    if let Some((k, _)) = weights.iter().find(|(_, x)| !x.is_finite() || *x < 0.0 || *x > MAX_WEIGHT) {
        return Err(format!("{k} must be from 0 to {MAX_WEIGHT:.0}."));
    }
    if hold.is_some_and(|h| !h.is_finite() || !(0.05..=0.95).contains(&h)) {
        return Err("hold must be from 0.05 to 0.95.".to_string());
    }
    if crate::kotlin::is_blank(why) {
        return Err("Say why: what you expect it to play better.".to_string());
    }
    let mut next = from.weights;
    for (k, x) in weights {
        if let Some(place) = slot(&mut next, k) {
            *place = *x;
        }
    }
    let v = SearchVersion {
        weights: next,
        hold: hold.unwrap_or(from.hold),
        chance: chance.unwrap_or(from.chance),
        parent: Some(from.n),
        source: PROPOSED.to_string(),
        note: crate::ai::take(crate::kotlin::trim(why), 400),
        ..SearchVersion::new(0)
    };
    #[allow(clippy::float_cmp)] // Kotlin's own `==` between the two.
    let still = v.hold == from.hold && v.chance == from.chance && same(v.weights, from.weights);
    if still {
        return Err(format!("Nothing changed from v{}.", from.n));
    }
    Ok(v)
}
