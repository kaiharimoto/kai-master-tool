//! `core/shootout/sim/TrustStudy.kt`: a person and an Ai judge of known accuracy answering the same hands, kept as the app
//! keeps them, so the gate and the audits can be proved.

use super::sim_judge::SimJudge;
use super::synthetic_deck::{ROLES, SyntheticDeck};
use crate::kotlin::random::Random;
use crate::shootout::Thrown;
use crate::shootout::math::everywhere::exp;
use crate::shootout::model::hand::Hand;
use crate::shootout::model::model_spec::ModelSpec;
use crate::shootout::model::trial::{Rated, Stratum, Trial};
use crate::shootout::select::proposal::{Rate, Reason};
use crate::shootout::store::shootout_log::{AI, AiVerdict, COMPARE, StoredTrial, TrustSettings};
use crate::shootout::teach::agreement::{APPRENTICE, AUDIT, SOLO};
use crate::shootout::teach::hand_kinds::{HandKind, HandKinds};
use crate::shootout::teach::trust::{self, Route, TrustState};

/// `PRINT`.
pub const PRINT: &str = "sim";

/// `TrustStudy`.
pub struct TrustStudy<'w> {
    /// Ai: a judge answering as judge 1, which may be changed mid-study.
    pub ai: SimJudge<'w>,
    /// Every answer as the app keeps it.
    pub stored: Vec<StoredTrial>,
    /// Every answer as the model reads it.
    pub model: Vec<Trial>,
    /// Ai's solo hands.
    pub solos: usize,
    /// The audits.
    pub audits: usize,
    /// Each kind the audits closed, and Ai's solo hands in all when it was.
    pub closed: Vec<(String, usize)>,
    world: &'w SyntheticDeck,
    person: SimJudge<'w>,
    settings: TrustSettings,
    random: Random,
    kinds: HandKinds,
    n: usize,
    clock: i64,
}

impl<'w> TrustStudy<'w> {
    /// `TrustStudy(world, person, ai, seed, settings)`. Kotlin's default settings let Ai judge alone.
    #[must_use]
    pub fn new(
        world: &'w SyntheticDeck,
        person: SimJudge<'w>,
        ai: SimJudge<'w>,
        seed: i64,
        settings: TrustSettings,
    ) -> Self {
        let starters = ROLES.iter().zip(0..).filter(|(role, _)| **role == 0).map(|(_, card)| card).collect();
        Self {
            ai,
            stored: Vec::new(),
            model: Vec::new(),
            solos: 0,
            audits: 0,
            closed: Vec::new(),
            world,
            person,
            settings,
            random: Random::new(seed),
            kinds: HandKinds { starters, interaction: vec![0, 1, 2, 3] },
            n: 0,
            clock: 1_000,
        }
    }

    /// `trust()`.
    #[must_use]
    pub fn trust(&self) -> TrustState {
        let kind_of = |t: &StoredTrial| {
            let stratum = Stratum::ENTRIES.into_iter().find(|s| s.name() == t.stratum)?;
            let hand = if t.kind == COMPARE { &t.left } else { &t.hand };
            Some(self.kinds.of(stratum, hand, t.opponent.as_deref(), None).key())
        };
        trust::read(&self.stored, self.settings, false, Some(PRINT), &kind_of)
    }

    /// `apprentice(count)`: hands the person judges and Ai predicts silently.
    pub fn apprentice(&mut self, count: usize) -> Result<(), Thrown> {
        for _ in 0..count {
            let p = self.deal()?;
            let (said, sure) = self.ai_answer(&p);
            let id = self.keep_person(&p, APPRENTICE);
            self.keep_ai(&p, said, sure, Some(id), APPRENTICE);
        }
        Ok(())
    }

    /// `solo(count, every)`: hands routed by the gate, its state read again every so many. Kotlin's default is 5.
    pub fn solo(&mut self, count: usize, every: usize) -> Result<(), Thrown> {
        let mut state = self.trust();
        for i in 0..count {
            if i % every == 0 {
                state = self.trust();
            }
            let p = self.deal()?;
            let (said, sure) = self.ai_answer(&p);
            let kind = self.kind_of(&p).key();
            match trust::route(&state, Some(&kind), Some(sure), &mut self.random) {
                Route::Solo => {
                    self.solos += 1;
                    self.keep_ai(&p, said, sure, None, SOLO);
                }
                Route::Audit => {
                    self.audits += 1;
                    let id = self.keep_person(&p, AUDIT);
                    self.keep_ai(&p, said, sure, Some(id), AUDIT);
                    state = self.trust();
                    for k in state.kinds.iter().filter(|k| k.closed_at.is_some()) {
                        let key = k.kind.key();
                        if !self.closed.iter().any(|(closed, _)| *closed == key) {
                            self.closed.push((key, self.solos));
                        }
                    }
                }
                Route::Person => {
                    let id = self.keep_person(&p, APPRENTICE);
                    self.keep_ai(&p, said, sure, Some(id), APPRENTICE);
                }
            }
        }
        Ok(())
    }

    fn deal(&mut self) -> Result<Rate, Thrown> {
        let strata = &self.world.spec.strata;
        let at = self.random.next_int_until(i32::try_from(strata.len()).expect("a few strata"));
        let stratum = strata[usize::try_from(at).expect("from 0")];
        let (hand, opponent) = self.world.decks.deal(stratum, &mut self.random)?;
        Ok(Rate { hand, opponent, stratum, reason: Reason::Plain })
    }

    fn kind_of(&self, p: &Rate) -> HandKind {
        self.kinds.of(p.stratum, &ids(&p.hand), p.opponent.as_ref().map(ids).as_deref(), None)
    }

    /// Ai's answer, and how sure it says it is: surer the further its reading sits from the nearest cut-off.
    fn ai_answer(&mut self, p: &Rate) -> (Rated, f64) {
        let said = self.ai.rate(p, self.n);
        let read = self.ai.last_read();
        let margin = ModelSpec::nominal_cuts().iter().map(|cut| (read - cut).abs()).fold(f64::INFINITY, f64::min);
        (said, 0.6 + 0.38 * (1.0 - exp(-margin / 0.25)))
    }

    fn keep_person(&mut self, p: &Rate, mode: &str) -> String {
        let said = self.person.rate(p, self.n);
        self.n += 1;
        self.clock += 5_000;
        let id = format!("p{}", self.n);
        self.stored.push(StoredTrial { reason: Reason::Plain.word().to_string(), ..self.kept(&id, p, &said, mode) });
        self.model.push(Trial::Rated(said));
        id
    }

    fn keep_ai(&mut self, p: &Rate, said: Rated, sure: f64, of: Option<String>, mode: &str) {
        self.clock += 1;
        let id = format!("a{}", self.stored.len());
        // Asked before the person answered, shown none of their answers: held out by construction.
        let verdict = AiVerdict {
            answer: Some(said.answer.name().to_string()),
            sure: Some(sure),
            kind: Some(self.kind_of(p).key()),
            print: Some(PRINT.to_string()),
            asked: Some(self.clock - 2_000),
            ..AiVerdict::default()
        };
        self.stored.push(StoredTrial {
            judge: AI.to_string(),
            of,
            ai: Some(verdict),
            ..self.kept(&id, p, &said, mode)
        });
        self.model.push(Trial::Rated(said));
    }

    fn kept(&self, id: &str, p: &Rate, said: &Rated, mode: &str) -> StoredTrial {
        StoredTrial {
            at: self.clock,
            hand: ids(&p.hand),
            opponent: p.opponent.as_ref().map(ids),
            answer: Some(said.answer.name().to_string()),
            mode: Some(mode.to_string()),
            ..StoredTrial::new(id, p.stratum.name())
        }
    }
}

/// A hand as the model's numbers, one a copy.
fn ids(hand: &Hand) -> Vec<i32> {
    let mut out = Vec::new();
    for c in hand.cards() {
        let card = i32::try_from(*c).expect("a card's number");
        out.extend((0..hand.get(*c)).map(|_| card));
    }
    out
}
