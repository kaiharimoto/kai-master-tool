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
use crate::ai::playbook::playbook::{Kind, Play};
use crate::ai::{distinct, long_to_double};
use crate::kotlin;
use crate::world::world_stats::wilson_of;

/// What a named source is worth beside a run's proof.
pub const HALF: f64 = 0.5;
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
            AUTHOR if p.sources.iter().any(|s| !matchup_words::general(&s.ref_)) => HALF,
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
        let have = all.iter().filter(|p| self.proven(p)).count();
        let source = format!("{have} of {target} {what} proven; {} written", all.len());
        coverage(whole(have.min(target)), target, source, &all)
    }

    /// The game plan: its own principles, against `target`. Those that lean on proven entries count each of these once, whoever
    /// leans on it; the person's own word counts whole and a named source by half.
    #[must_use]
    pub fn plan(&self, target: usize) -> Reading {
        let own = |p: &Play| p.kind == Kind::Principle && kotlin::is_blank(&p.against_id) && !correction(p);
        let all = self.of(own);
        let (leans, rest): (Vec<&Play>, Vec<&Play>) = all.iter().partition(|p| !self.rests_on(p).is_empty());
        let behind = distinct(leans.iter().flat_map(|p| self.rests_on(p))).len().min(leans.len());
        let said = rest.iter().fold(0.0, |s, p| s + self.worth(p));
        let source = format!(
            "{} principle{} of the game plan: {behind} proven {} behind them",
            all.len(),
            if all.len() == 1 { "" } else { "s" },
            if behind == 1 { "entry" } else { "entries" },
        );
        coverage(whole(behind) + said, target, source, &all)
    }

    /// Against the deck called `id`: its plan, its choke points and this deck's own line, each by the best of what is known.
    #[must_use]
    pub fn against(&self, id: &str) -> Reading {
        let all = self.of(|p| p.against_id == id);
        let best = |kinds: &[Kind]| {
            let of = all.iter().filter(|p| kinds.contains(&p.kind));
            of.fold(0.0_f64, |best, p| best.max(self.worth(p)))
        };
        let targets =
            [&[Kind::Matchup][..], &[Kind::Card, Kind::Principle][..], &[Kind::Line, Kind::Decision][..]].map(best);
        let whole = targets.iter().filter(|t| **t >= 1.0).count();
        let half = targets.iter().filter(|t| **t > 0.0 && **t < 1.0).count();
        let source =
            format!("their plan, their choke points and your line: {whole} of 3 proven, {half} only read somewhere");
        coverage(targets.iter().sum(), 3, source, &all)
    }
}

fn coverage(worth: f64, target: usize, source: String, ps: &[&Play]) -> Reading {
    let v = if target == 0 { 0.0 } else { (worth / whole(target)).clamp(0.0, 1.0) };
    Reading { what: COVERAGE.to_string(), value: v, low: v, high: v, n: count(target), source, at: dated(ps) }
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::playbook::playbook::{Confidence, Source};
    use crate::ai::swarm::rate::competency;

    fn entry(id: &str, kind: Kind, sources: &[&str]) -> Play {
        let source = |r: &&str| Source { ref_: (*r).to_string(), note: String::new() };
        Play { sources: sources.iter().map(source).collect(), updated_at: 7, ..Play::new(id, kind, id) }
    }

    fn states(of: &[(&str, BrainState)]) -> Vec<(String, BrainState)> {
        of.iter().map(|(id, s)| (format!("p:{id}"), *s)).collect()
    }

    fn rated(r: Reading) -> f64 {
        competency::combine("plan", &[r], 9, None).point
    }

    /// The red team's simulation (B8): four principles of any content, and forty.
    #[test]
    fn principles_of_any_content_are_no_understanding() {
        let known =
            [entry("p-1", Kind::Principle, &["general knowledge"]), entry("p-2", Kind::Principle, &["my training"])];
        assert!(rated(Known { entries: &known, states: &[] }.plan(4)).abs() < 1e-9);
        for n in [4, 40] {
            let all: Vec<Play> = (0..n)
                .map(|i| Play {
                    confidence: Confidence::Inferred,
                    ..entry(&format!("principle-{i}"), Kind::Principle, &[])
                })
                .collect();
            let known = Known { entries: &all, states: &[] };
            assert!(rated(known.plan(4)).abs() < 1e-9, "{n} principles rate {}", rated(known.plan(4)));
        }
    }

    #[test]
    fn a_plan_is_as_known_as_what_is_proven_behind_it() {
        let line = |id: &str| entry(id, Kind::Line, &["a course"]);
        let leans = |id: &str, on: &[&str]| entry(id, Kind::Principle, on);
        let checked = states(&[("line-1", BrainState::Checked), ("line-2", BrainState::Checked)]);
        let of = |mut principles: Vec<Play>| {
            principles.extend([line("line-1"), line("line-2"), line("line-3")]);
            rated(Known { entries: &principles, states: &checked }.plan(4))
        };
        // Forty that lean on one line say what one does.
        assert!((of(vec![leans("principle-1", &["line-1"])]) - 0.25).abs() < 1e-9);
        assert!((of((1..=40).map(|i| leans(&format!("principle-{i}"), &["p:Line-1"])).collect()) - 0.25).abs() < 1e-9);
        // One that names every line says no more than one principle can.
        assert!((of(vec![leans("principle-1", &["line-1", "line-2"])]) - 0.25).abs() < 1e-9);
        assert!((of(vec![leans("principle-1", &["line-1"]), leans("principle-2", &["line-2"])]) - 0.5).abs() < 1e-9);
        // A line no run has checked stands behind nothing: a source that is no more than a name.
        assert!((of(vec![leans("principle-1", &["line-3"])]) - 0.125).abs() < 1e-9);
        assert!((of(vec![leans("principle-1", &["the person, 2099-01-02"])]) - 0.25).abs() < 1e-9);
    }

    #[test]
    fn what_a_run_can_check_is_worth_nothing_until_one_has() {
        let all = [entry("line-1", Kind::Line, &["a course"]), entry("line-2", Kind::Line, &["a course"])];
        let states = states(&[("line-1", BrainState::Checked), ("line-2", BrainState::Said)]);
        let known = Known { entries: &all, states: &states };
        let r = known.proofs("lines", 4, |p| p.kind == Kind::Line);
        assert!((r.value - 0.25).abs() < 1e-9);
        assert_eq!(r.source, "1 of 4 lines proven; 2 written");
        let stale = [("p:line-1".to_string(), BrainState::Stale)];
        let known = Known { entries: &all, states: &stale };
        assert!(known.proofs("lines", 4, |p| p.kind == Kind::Line).value.abs() < 1e-9);
    }

    #[test]
    fn an_opponent_only_read_about_is_half_known() {
        let of = |p: Play| Play { against_id: "d2".into(), ..p };
        let all = [
            of(entry("matchup-1", Kind::Matchup, &["a page"])),
            of(entry("card-1", Kind::Card, &["a page"])),
            of(entry("line-1", Kind::Line, &["a page"])),
            entry("matchup-2", Kind::Matchup, &["the person, 2099-01-02"]),
        ];
        let known = Known { entries: &all, states: &[] };
        assert!((known.against("d2").value - 1.0 / 3.0).abs() < 1e-9);
        let states = states(&[("line-1", BrainState::Checked), ("matchup-1", BrainState::Contradicted)]);
        let known = Known { entries: &all, states: &states };
        assert!((known.against("d2").value - 0.5).abs() < 1e-9, "what a run contradicted is worth nothing");
    }

    #[test]
    fn games_and_misplays_carry_their_ranges() {
        assert_eq!(games(0, 0, 1), None);
        assert_eq!(played(0, -1, 1), None);
        let g = games(6, 10, 3).expect("ten games");
        assert!(g.low < 0.6 && g.high > 0.6 && g.n == 10 && g.at == 3);
        let p = played(3, 12, 3).expect("twelve decisions");
        assert!((p.value - 0.75).abs() < 1e-9);
        assert_eq!(p.source, "9 of 12 judged decisions played without a mistake");
    }
}
