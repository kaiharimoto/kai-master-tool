//! `core/duel/mapper/MapLine.kt`: a line kept in the board library, the deal it starts from and its moves with their
//! answers, by uid. Making a line again on the Duel page (`MapReplay`) is R7's, with the page.
//!
//! Parity lanes: `mapper-run`, `mapper-library`.

use crate::board::board_card::DuelPhase;
use crate::duel::effects::fx_engine::FxMove;
use crate::duel::effects::goldfish::goldfish_search::LineStep;
use crate::duel::effects::goldfish::table_key::push_list;
use crate::kotlinx_class;

use super::map_deal::MapDeal;
use super::map_search::End;

kotlinx_class! {
    /// `MapStep`: one move of a kept line; `kind` a, n, s, p, f, x or r.
    #[derive(Debug, Clone, PartialEq, Eq, Hash)]
    pub struct MapStep {
        /// `seat`.
        "seat" => pub seat: i32 = 0,
        /// `kind`.
        "kind" => pub kind: String,
        /// `uid`.
        "uid" => pub uid: i32 = 0,
        /// `what`: the effect's id, the procedure's index as text, or the phase's name.
        "what" => pub what: String = String::new(),
        /// `answers`.
        "answers" => pub answers: Vec<Vec<i32>> = Vec::new(),
        /// `card`: the card the move is about, canonical.
        "card" => pub card: Option<i32> = None,
    }
}

impl MapStep {
    /// `move()`: the move, or none when this build cannot read it.
    #[must_use]
    pub fn mv(&self) -> Option<FxMove> {
        match self.kind.as_str() {
            "a" => Some(FxMove::Activate { uid: self.uid, effect: self.what.as_str().into() }),
            "n" => Some(FxMove::NormalSummon { uid: self.uid, set: false }),
            "s" => Some(FxMove::NormalSummon { uid: self.uid, set: true }),
            "p" => crate::kotlin::to_int_or_null(&self.what).map(|proc| FxMove::Procedure { uid: self.uid, proc }),
            "f" => DuelPhase::ENTRIES.iter().copied().find(|p| p.serial_name() == self.what).map(FxMove::Phase),
            "x" => Some(FxMove::Pass),
            "r" => Some(FxMove::Resolve),
            _ => None,
        }
    }

    /// `MapStep.of(s)`.
    #[must_use]
    pub fn of(s: &LineStep) -> Self {
        let step = |kind: &str, uid: i32, what: String, card: Option<i32>| Self {
            seat: s.seat,
            kind: kind.to_string(),
            uid,
            what,
            answers: s.answers.clone(),
            card,
        };
        match &s.mv {
            FxMove::Activate { uid, effect } => step("a", *uid, effect.to_string(), s.card),
            FxMove::NormalSummon { uid, set } => step(if *set { "s" } else { "n" }, *uid, String::new(), s.card),
            FxMove::Procedure { uid, proc } => step("p", *uid, proc.to_string(), s.card),
            FxMove::Phase(to) => step("f", 0, to.serial_name().to_string(), None),
            FxMove::Pass => step("x", 0, String::new(), None),
            FxMove::Resolve => step("r", 0, String::new(), None),
        }
    }
}

kotlinx_class! {
    /// `MapLine`: a kept line, its deal, its steps, the cards Set at the turn's end (uids) and the deck's print it was
    /// found on.
    #[derive(Debug, Clone, PartialEq, Eq, Hash)]
    pub struct MapLine {
        /// `deal`.
        "deal" => pub deal: MapDeal,
        /// `steps`.
        "steps" => pub steps: Vec<MapStep>,
        /// `sets`.
        "sets" => pub sets: Vec<i32> = Vec::new(),
        /// `deck`.
        "deck" => pub deck: String = String::new(),
    }
}

impl MapLine {
    /// `starter`: the cards the deal starts with, sorted.
    #[must_use]
    pub fn starter(&self) -> Vec<i32> {
        let mut out = self.deal.hand.clone();
        out.sort_unstable();
        out
    }

    /// `cost`: fewer starting cards, then fewer moves.
    #[must_use]
    pub fn cost(&self) -> i32 {
        let n = |x: usize| i32::try_from(x).expect("a few");
        n(self.deal.hand.len()).wrapping_mul(1_000).wrapping_add(n(self.steps.len()))
    }

    /// `text`: the line in one canonical text, what breaks a tie between lines of one cost.
    #[must_use]
    pub fn text(&self) -> String {
        self.deal_text() + &self.text_from(0)
    }

    /// [`MapLine::text`]'s beginning: the deal.
    fn deal_text(&self) -> String {
        let join = |v: &[i32], by: &str| v.iter().map(i32::to_string).collect::<Vec<_>>().join(by);
        format!(
            "{}+{}/{}/{}",
            join(&self.deal.hand, "."),
            join(&self.deal.fodder, "."),
            self.deal.first,
            self.deal.seed
        )
    }

    /// [`MapLine::text`]'s steps from the one at `from`, then its Sets.
    fn text_from(&self, from: usize) -> String {
        let mut out = String::new();
        for s in &self.steps[from..] {
            out.push_str(&format!(";{}{}{}:{}{}", s.seat, s.kind, s.uid, s.what, list_text(&s.answers)));
        }
        out.push_str("|S");
        out.push_str(&self.sets.iter().map(i32::to_string).collect::<Vec<_>>().join(","));
        out
    }

    /// `compareValuesBy(a, b) { it.text }`: the two texts in order, what they begin alike never written out. A deal's
    /// text that begins the other's leaves the order to what follows it, so then both are written whole.
    pub(crate) fn text_order(&self, other: &Self) -> std::cmp::Ordering {
        if self.deal != other.deal {
            let (a, b) = (self.deal_text(), other.deal_text());
            if !a.starts_with(&b) && !b.starts_with(&a) {
                return crate::kotlin::compare(&a, &b);
            }
            return crate::kotlin::compare(&self.text(), &other.text());
        }
        let same = self.steps.iter().zip(&other.steps).take_while(|(a, b)| a == b).count();
        crate::kotlin::compare(&self.text_from(same), &other.text_from(same))
    }

    /// `MapLine.of(deal, end, deck)`.
    #[must_use]
    pub fn of(deal: &MapDeal, end: &End, deck: &str) -> Self {
        Self {
            deal: deal.clone(),
            steps: end.line.iter().map(MapStep::of).collect(),
            sets: end.sets.clone(),
            deck: deck.to_string(),
        }
    }
}

/// Kotlin's `List<List<Int>>.toString()`: `[[1, 2], []]`.
#[must_use]
pub fn list_text(a: &[Vec<i32>]) -> String {
    let mut out = "[".to_string();
    for (i, l) in a.iter().enumerate() {
        out.push_str(if i > 0 { ", [" } else { "[" });
        push_list(&mut out, l, ", ");
        out.push(']');
    }
    out.push(']');
    out
}
