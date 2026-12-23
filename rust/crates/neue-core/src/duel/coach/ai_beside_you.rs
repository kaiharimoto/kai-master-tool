//! `core/duel/coach/AiBesideYou.kt`: Ai's misplays beside the person's, by one judge, in the duels they played against each
//! other. The app's own search at Ai's seat is never Ai, nor is a move made with the other hand in view.
//!
//! Parity lane: `misplay-words`.

use crate::duel::ai::brief;
use crate::duel::mapper::compare::paired;
use crate::duel::provenance::Provenance;
use crate::{ai, kotlin};

use super::misplay_rate::{self, judged};
use super::review::{Judged, ReviewBook};
use super::win_chance::is_misplay;

/// `AiBesideYou.Side`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Side {
    /// `judged`.
    pub judged: i32,
    /// `total`.
    pub total: i32,
    /// `misplays`.
    pub misplays: i32,
    /// `inaccuracies`.
    pub inaccuracies: i32,
    /// `drop`: points of win chance given up in all.
    pub drop: f64,
}

impl Side {
    /// `rate`: per hundred judged.
    #[must_use]
    pub fn rate(&self) -> f64 {
        misplay_rate::rate(self.misplays, self.judged)
    }

    /// `range`: 95 %.
    #[must_use]
    pub fn range(&self) -> (f64, f64) {
        misplay_rate::range(self.misplays, self.judged.max(1))
    }

    /// `meanDrop`.
    #[must_use]
    pub fn mean_drop(&self) -> f64 {
        if self.judged == 0 { 0.0 } else { self.drop / f64::from(self.judged) }
    }
}

/// `AiBesideYou.Reading`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reading {
    /// `ai`.
    pub ai: Side,
    /// `you`.
    pub you: Side,
    /// `replays`.
    pub replays: i32,
    /// `aiLower`: the replays Ai's rate was the lower in.
    pub ai_lower: i32,
    /// `youLower`.
    pub you_lower: i32,
    /// `p`.
    pub p: f64,
}

impl Reading {
    fn fewer(&self, a: &Side, b: &Side) -> bool {
        a.judged > 0 && b.judged > 0 && a.rate() < b.rate() && (self.p < 0.05 || a.range().1 < b.range().0)
    }

    /// `aiFewer`.
    #[must_use]
    pub fn ai_fewer(&self) -> bool {
        self.fewer(&self.ai, &self.you)
    }

    /// `youFewer`.
    #[must_use]
    pub fn you_fewer(&self) -> bool {
        self.fewer(&self.you, &self.ai)
    }
}

/// `aisOwn(j)`: a decision of the language model's, made knowing its own seat alone.
#[must_use]
pub fn ais_own(j: &Judged) -> bool {
    j.by.as_deref() == Some(Provenance::AI) && j.engine.is_none() && j.knows.as_deref() == Some(brief::SELF)
}

fn persons(j: &Judged) -> bool {
    j.by.as_deref() == Some(Provenance::PERSON)
}

/// `read(books)`: over the replays both decided in; none where there is none.
#[must_use]
pub fn read(books: &[ReviewBook]) -> Option<Reading> {
    let both = |b: &&ReviewBook| b.decisions.iter().any(persons) && b.decisions.iter().any(ais_own);
    let met: Vec<&ReviewBook> = books.iter().filter(both).collect();
    if met.is_empty() {
        return None;
    }
    let side = |of: fn(&Judged) -> bool| {
        let all: Vec<&Judged> = met.iter().flat_map(|b| &b.decisions).filter(|j| of(j)).collect();
        let told: Vec<&Judged> = all.iter().copied().filter(|j| judged(j)).collect();
        Side {
            judged: misplay_rate::count(&told, |_| true),
            total: misplay_rate::count(&all, |_| true),
            misplays: misplay_rate::count(&told, |j| is_misplay(j.mark.as_deref())),
            inaccuracies: misplay_rate::count(&told, |j| j.mark.as_deref() == Some("INACCURACY")),
            drop: told.iter().map(|j| j.drop).fold(0.0, |a, b| a + b),
        }
    };
    let (mut ai_lower, mut you_lower) = (0_i32, 0_i32);
    for b in &met {
        let rate = |of: fn(&Judged) -> bool| {
            let told: Vec<&Judged> = b.decisions.iter().filter(|j| of(j) && judged(j)).collect();
            let misplays = misplay_rate::count(&told, |j| is_misplay(j.mark.as_deref()));
            (!told.is_empty()).then(|| f64::from(misplays) / f64::from(misplay_rate::count(&told, |_| true)))
        };
        let (Some(a), Some(y)) = (rate(ais_own), rate(persons)) else { continue };
        if a < y {
            ai_lower += 1;
        } else if y < a {
            you_lower += 1;
        }
    }
    Some(Reading {
        ai: side(ais_own),
        you: side(persons),
        replays: i32::try_from(met.len()).expect("as many reviews as a folder holds"),
        ai_lower,
        you_lower,
        p: paired::mcnemar(ai_lower, you_lower),
    })
}

/// A number to one decimal, as every rate here is said.
#[must_use]
pub(crate) fn per(x: f64) -> String {
    kotlin::double_to_string(f64::from(ai::round_to_int(x * 10.0)) / 10.0)
}

/// `words(r, aiName)`.
#[must_use]
pub fn words(r: &Reading, ai_name: &str) -> String {
    let side = |s: &Side| {
        let (low, high) = s.range();
        format!(
            "{} mistakes and blunders per 100 decisions (95 % range {}\u{2013}{}), {} of {} judged",
            per(s.rate()),
            per(low),
            per(high),
            s.judged,
            s.total
        )
    };
    let verdict = if r.ai_fewer() {
        format!("{ai_name} misplays less than you")
    } else if r.you_fewer() {
        format!("You misplay less than {ai_name}")
    } else {
        "No difference the reviews can see yet".to_string()
    };
    format!(
        concat!(
            "{}, over {} reviewed duel{} you played against each other. {}: {}. You: {}. ",
            "{}'s rate was the lower in {}, yours in {} (sign test p {})."
        ),
        verdict,
        r.replays,
        if r.replays == 1 { "" } else { "s" },
        ai_name,
        side(&r.ai),
        side(&r.you),
        ai_name,
        r.ai_lower,
        r.you_lower,
        kotlin::double_to_string(f64::from(ai::round_to_int(r.p * 1000.0)) / 1000.0)
    )
}
