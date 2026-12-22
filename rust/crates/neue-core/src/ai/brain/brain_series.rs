//! `core/ai/brain/BrainSeries.kt`: Ai vs Ai with its brain against without, paired by deal, read from the records. A
//! deal played one way is unpaired and left out; a series ended short is said beside the number.
//!
//! Parity lane: `ai-predict`.

use crate::ai::{distinct, double_to_int};
use crate::duel::mapper::compare::paired;
use crate::duel::record::duel_results::{AI_VS_AI, DuelResult};
use crate::kotlin;
use crate::kotlin::java_hash_map::JavaHashMap;

use super::brain_pairs;

/// `BrainSeries.Reading`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Reading {
    /// `pairs`.
    pub pairs: i32,
    /// `both`.
    pub both: i32,
    /// `onlyWith`.
    pub only_with: i32,
    /// `onlyWithout`.
    pub only_without: i32,
    /// `neither`.
    pub neither: i32,
    /// `unpaired`.
    pub unpaired: i32,
    /// `short`: each series that ended short, its complete pairs and the pairs it planned.
    pub short: Vec<(i32, i32)>,
    /// `drawn`: games drawn at a limit, whose deals pair nothing.
    pub drawn: i32,
}

/// The z `PairedMath.newcombe` stands at by default.
const Z: f64 = 1.96;

impl Reading {
    /// `difference`: with minus without, in wins per game.
    #[must_use]
    pub fn difference(&self) -> f64 {
        if self.pairs == 0 { 0.0 } else { f64::from(self.only_with - self.only_without) / f64::from(self.pairs) }
    }

    /// `range`: its 95 % range.
    #[must_use]
    pub fn range(&self) -> (f64, f64) {
        paired::newcombe(self.both, self.only_without, self.only_with, self.neither, Z)
    }

    /// `p`: `McNemar`'s.
    #[must_use]
    pub fn p(&self) -> f64 {
        paired::mcnemar(self.only_without, self.only_with)
    }

    /// `words()`.
    #[must_use]
    pub fn words(&self) -> String {
        if self.pairs == 0 {
            let left = if self.unpaired > 0 { format!(" ({} games unpaired).", self.unpaired) } else { ".".into() };
            return format!("not measured — no deal has been played both with the brain and without{left}");
        }
        let (low, high) = self.range();
        let p = kotlin::double_to_string(f64::from(double_to_int(self.p() * 1000.0)) / 1000.0);
        let left = if self.unpaired > 0 {
            format!("; {} games unpaired, not counted.", self.unpaired)
        } else {
            ".".to_string()
        };
        format!(
            "Ai vs Ai with its brain against without, on {} deals played both ways: {} points of wins (95 % {} to {}), \
             McNemar p {p}{left}{}{}",
            self.pairs,
            paired::points(self.difference()),
            paired::points(low),
            paired::points(high),
            self.short_words(),
            self.drawn_words(),
        )
    }

    fn short_words(&self) -> String {
        if self.short.is_empty() {
            return String::new();
        }
        let each: Vec<String> = self.short.iter().map(|(k, n)| format!("stopped at {k} of {n} pairs")).collect();
        // `replaceFirstChar { it.uppercase() }` on the sentence's own "s".
        let said = each.join("; ").replacen('s', "S", 1);
        format!(" {said}: read with care, a stop chosen while watching can flatter either arm.")
    }

    fn drawn_words(&self) -> String {
        match self.drawn {
            0 => String::new(),
            1 => " 1 game was drawn at a limit; its deal pairs nothing.".to_string(),
            n => format!(" {n} games were drawn at a limit; their deals pair nothing."),
        }
    }
}

struct Arm<'a> {
    key: String,
    with_brain: bool,
    won: bool,
    series: Option<&'a str>,
}

fn seat_of(r: &DuelResult, deck: &str) -> Option<usize> {
    r.seats.iter().position(|s| s.deck_id.as_deref() == Some(deck))
}

/// One arm of a deal: `deck`'s seat in a match somebody won.
fn arm<'a>(r: &'a DuelResult, deck: &str) -> Option<Arm<'a>> {
    let seat = seat_of(r, deck)?;
    let other = 1_usize.checked_sub(seat).and_then(|o| r.seats.get(o)).and_then(|s| s.deck_id.as_deref());
    Some(Arm {
        key: format!("{}|{seat}|{}", r.seed?, other.unwrap_or_default()),
        with_brain: !r.seats[seat].no_brain,
        won: r.winner? == i32::try_from(seat).ok()?,
        series: r.series.as_deref(),
    })
}

/// `BrainSeries.read(results, deck, playing)`.
#[must_use]
pub fn read(results: &[DuelResult], deck: &str, playing: Option<&str>) -> Reading {
    let matches: Vec<&DuelResult> =
        results.iter().filter(|r| r.kind.as_deref() == Some(AI_VS_AI) && !r.what_if && r.seed.is_some()).collect();
    // Every game of a series played, a draw too, by its deal and arm: a series is short only when games are missing.
    let mut order: JavaHashMap<&str, ()> = JavaHashMap::new();
    let mut played: Vec<(&str, String)> = Vec::new();
    let mut out = Reading::default();
    for r in &matches {
        let (Some(series), Some(seat)) = (r.series.as_deref(), seat_of(r, deck)) else { continue };
        order.put(series, ());
        played.push((series, format!("{:?}|{}", r.seed, r.seats[seat].no_brain)));
        if r.winner.is_none() && Some(series) != playing {
            out.drawn += 1;
        }
    }
    let mut groups: Vec<(String, Vec<Arm>)> = Vec::new();
    for a in matches.iter().filter_map(|r| arm(r, deck)) {
        match groups.iter_mut().find(|(k, _)| *k == a.key) {
            Some((_, of)) => of.push(a),
            None => groups.push((a.key.clone(), vec![a])),
        }
    }
    let mut complete: Vec<&str> = Vec::new();
    for (_, g) in &groups {
        let size = i32::try_from(g.len()).unwrap_or(i32::MAX);
        let (Some(w), Some(wo)) = (g.iter().find(|a| a.with_brain), g.iter().find(|a| !a.with_brain)) else {
            out.unpaired += size;
            continue;
        };
        out.unpaired += size - 2;
        if w.series == wo.series {
            complete.extend(w.series);
        }
        match (w.won, wo.won) {
            (true, true) => out.both += 1,
            (true, false) => out.only_with += 1,
            (false, true) => out.only_without += 1,
            (false, false) => out.neither += 1,
        }
    }
    let of = |all: usize| i32::try_from(all).unwrap_or(i32::MAX);
    let short = |tag: &str| {
        let n = brain_pairs::planned(Some(tag))?;
        let games = distinct(played.iter().filter(|(t, _)| *t == tag).map(|(_, game)| game)).len();
        (of(games) < n.wrapping_mul(2)).then(|| (of(complete.iter().filter(|t| **t == tag).count()), n))
    };
    out.short = order.iter().map(|(tag, ())| *tag).filter(|t| Some(*t) != playing).filter_map(short).collect();
    out.pairs = out.both + out.only_with + out.only_without + out.neither;
    out
}
