//! What a part's rating rests on: what is proven of it, never how many entries there are. Four principles of any content said
//! that a game plan was understood, and forty said the same. An entry counts whole where a run of the app or the person's own word
//! stands behind it, by [`HALF`] where a named source does and no run could, and not at all otherwise.
//!
//! What a run can check, a line, a decision and a ruling, is worth nothing until one has. A principle can be run by nobody: it
//! counts by the proven entries it names as its sources, each of them once, so that forty that lean on one line say no more than
//! one does.

use super::competency::{COVERAGE, GAMES, MISPLAYS, Reading};
use crate::ai::brain::brain_items::{AUTHOR, BrainState, PERSON, source_of};
use crate::ai::playbook::matchup_words;
use crate::ai::playbook::playbook::{Kind, Play, line_print};
use crate::ai::swarm::keep::keep_gates;
use crate::ai::{distinct, long_to_double};
use crate::kotlin;
use crate::siding::deck_siding::Turn;
use crate::world::world_stats::wilson_of;

/// What a named source is worth beside a run's proof.
const HALF: f64 = 0.5;
/// A rating's range is 80 %.
const Z80: f64 = 1.2816;

/// A playbook's entries, each with its state.
#[derive(Debug, Clone, Copy)]
pub struct Known<'a> {
    /// The entries.
    pub entries: &'a [Play],
    /// Each one's state, by the brain's name of it (`p:line-3`).
    pub states: &'a [(String, BrainState)],
}

fn whole(n: usize) -> f64 {
    long_to_double(i64::try_from(n).unwrap_or(i64::MAX))
}

fn count(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

/// The newest of what some entries say: when each was written or checked.
fn dated(ps: &[&Play]) -> i64 {
    ps.iter().map(|p| p.updated_at.max(p.check.as_ref().map_or(0, |c| c.at))).max().unwrap_or(0)
}

/// Whether the person marked a part wrong with it: theirs, and no part of what the study found.
fn correction(p: &Play) -> bool {
    p.sources.iter().any(|s| s.note.starts_with("steer:"))
}

/// Whether a source is something that was read: neither general knowledge nor Ai's own study of the deck.
fn read_somewhere(reference: &str) -> bool {
    let first = kotlin::lowercase(kotlin::trim(reference));
    let first = first.split(|c: char| !c.is_alphanumeric()).next().unwrap_or_default();
    first != "ai" && !matchup_words::general(reference)
}

impl<'a> Known<'a> {
    /// An entry's state; none where the brain does not know it.
    #[must_use]
    pub fn state(&self, id: &str) -> Option<BrainState> {
        let item = format!("p:{id}");
        self.states.iter().find(|(i, _)| *i == item).map(|(_, s)| *s)
    }

    /// Whether a run of the app stands behind it as it is now.
    #[must_use]
    pub fn proven(&self, p: &Play) -> bool {
        matches!(self.state(&p.id), Some(BrainState::Checked | BrainState::Measured))
    }

    /// The proven entries `p` names as its sources, by their ids as the playbook has them.
    #[must_use]
    pub fn rests_on(&self, p: &Play) -> Vec<&'a str> {
        let named = |s: &str| {
            let id = kotlin::trim(s);
            let id = id.strip_prefix("p:").unwrap_or(id);
            let is = |e: &&Play| e.id != p.id && kotlin::equals_ignore_case(&e.id, id);
            self.entries.iter().find(is).filter(|e| self.proven(e)).map(|e| e.id.as_str())
        };
        distinct(p.sources.iter().filter_map(|s| named(&s.ref_)))
    }

    /// What one entry is worth: 1, [`HALF`] or nothing.
    #[must_use]
    pub fn worth(&self, p: &Play) -> f64 {
        if self.proven(p) {
            return 1.0;
        }
        if self.state(&p.id) == Some(BrainState::Contradicted)
            || matches!(p.kind, Kind::Line | Kind::Decision | Kind::Ruling)
        {
            return 0.0;
        }
        match source_of(p) {
            PERSON => 1.0,
            _ if !self.rests_on(p).is_empty() => 1.0,
            AUTHOR if p.sources.iter().any(|s| read_somewhere(&s.ref_)) => HALF,
            _ => 0.0,
        }
    }

    fn of(&self, of: impl Fn(&Play) -> bool) -> Vec<&'a Play> {
        self.entries.iter().filter(|p| of(p)).collect()
    }

    /// How many of `target` a kind of entry has proven, of those `which` takes.
    #[must_use]
    pub fn proofs(&self, what: &str, target: usize, which: impl Fn(&Play) -> bool) -> Reading {
        let all = self.of(which);
        // The same line written twice is one: by what its run ran, or, where no run plays it, by what it says.
        let same = |p: &&Play| match p.kind {
            Kind::Line | Kind::Decision => format!("{}|{}", p.against_id, line_print(p)),
            _ => keep_gates::text(p),
        };
        let have = distinct(all.iter().copied().filter(|p| self.proven(p)).map(|p| same(&p))).len();
        let source = format!("{have} of {target} {what} proven; {} written", all.len());
        coverage(whole(have.min(target)), target, source, &all)
    }

    /// The game plan: its own principles, against `target`. Those that lean on proven entries count each of these once, whoever
    /// leans on it; the person's own word counts whole. What was only read somewhere never makes more than half of the target, however
    /// much of it there is: nothing says that anybody read it.
    #[must_use]
    pub fn plan(&self, target: usize) -> Reading {
        let own = |p: &Play| p.kind == Kind::Principle && kotlin::is_blank(&p.against_id) && !correction(p);
        let all = self.of(own);
        let stands: Vec<&Play> = all.iter().copied().filter(|p| self.worth(p) > 0.0).collect();
        let (leans, rest): (Vec<&Play>, Vec<&Play>) = stands.iter().partition(|p| !self.rests_on(p).is_empty());
        let behind = distinct(leans.iter().flat_map(|p| self.rests_on(p))).len().min(leans.len());
        let sum = |of: &dyn Fn(f64) -> bool| rest.iter().map(|p| self.worth(p)).filter(|w| of(*w)).sum::<f64>();
        let said = sum(&|w| w >= 1.0) + sum(&|w| w < 1.0).min(HALF * whole(target));
        let source = format!(
            "{} principle{} of the game plan: {behind} proven {} behind them",
            all.len(),
            if all.len() == 1 { "" } else { "s" },
            if behind == 1 { "entry" } else { "entries" },
        );
        coverage(whole(behind) + said, target, source, &all)
    }

    /// The best that is known of each of `targets` against the deck called `id`, `what` saying what they are.
    fn best(&self, id: &str, what: &str, targets: &[&dyn Fn(&Play) -> bool]) -> Reading {
        let all = self.of(|p| p.against_id == id);
        let best =
            |of: &&dyn Fn(&Play) -> bool| all.iter().filter(|p| of(p)).fold(0.0_f64, |best, p| best.max(self.worth(p)));
        let worths: Vec<f64> = targets.iter().map(best).collect();
        let whole = worths.iter().filter(|w| **w >= 1.0).count();
        let read = worths.iter().filter(|w| **w > 0.0 && **w < 1.0).count();
        let source = format!("{what}: {whole} of {} proven, {read} only read somewhere", worths.len());
        coverage(worths.iter().sum(), worths.len(), source, &all)
    }

    /// How the deck called `id` plays: its plan and its choke points.
    #[must_use]
    pub fn field(&self, id: &str) -> Reading {
        let of = |kinds: &'static [Kind]| move |p: &Play| kinds.contains(&p.kind);
        self.best(
            id,
            "their plan and their choke points",
            &[&of(&[Kind::Matchup]), &of(&[Kind::Card, Kind::Principle])],
        )
    }

    /// Against the deck called `id`: its plan, its choke points and this deck's own line, each by the best of what is known.
    #[must_use]
    pub fn against(&self, id: &str) -> Reading {
        let of = |kinds: &'static [Kind]| move |p: &Play| kinds.contains(&p.kind);
        let targets: [&dyn Fn(&Play) -> bool; 3] =
            [&of(&[Kind::Matchup]), &of(&[Kind::Card, Kind::Principle]), &of(&[Kind::Line, Kind::Decision])];
        self.best(id, "their plan, their choke points and your line", &targets)
    }

    /// Siding against the deck called `id`: a plan that can be read as one, going first and going second.
    #[must_use]
    pub fn siding(&self, id: &str) -> Reading {
        let on = |turn: Turn| {
            move |p: &Play| {
                let plans = matchup_words::plans(&keep_gates::text(p));
                p.kind == Kind::Matchup && plans.iter().any(|w| w.turn.is_none_or(|t| t == turn))
            }
        };
        self.best(id, "what to side going first and second", &[&on(Turn::First), &on(Turn::Second)])
    }
}

fn coverage(worth: f64, target: usize, source: String, ps: &[&Play]) -> Reading {
    let v = if target == 0 { 0.0 } else { (worth / whole(target)).clamp(0.0, 1.0) };
    Reading { what: COVERAGE.to_string(), value: v, low: v, high: v, n: count(target), source, at: dated(ps) }
}

/// How much of what is proven the guide teaches: `taught` of `all`.
#[must_use]
pub fn taught(taught: usize, all: usize, at: i64) -> Reading {
    let source = format!("the guide teaches {taught} of {all} proven entries as they stand");
    Reading { at, ..coverage(whole(taught), all, source, &[]) }
}

/// Of `n` things `k`, with their range; none where there was none.
fn share(what: &str, (k, n): (i32, i32), source: String, at: i64) -> Option<Reading> {
    let (k, n) = (usize::try_from(k).ok()?, usize::try_from(n).ok().filter(|n| *n > 0)?);
    let k = k.min(n);
    let (low, high) = wilson_of(k, n, Z80);
    Some(Reading { what: what.to_string(), value: whole(k) / whole(n), low, high, n: count(n), source, at })
}

/// The person's own games: `won` of `played`.
#[must_use]
pub fn games(won: i32, played: i32, at: i64) -> Option<Reading> {
    share(GAMES, (won, played), format!("{won} of {played} logged games won"), at)
}

/// The decisions the misplay finder judged: how many of them were no misplay.
#[must_use]
pub fn played(misplays: i32, judged: i32, at: i64) -> Option<Reading> {
    let well = judged.saturating_sub(misplays).max(0);
    share(MISPLAYS, (well, judged), format!("{well} of {judged} judged decisions played without a mistake"), at)
}
