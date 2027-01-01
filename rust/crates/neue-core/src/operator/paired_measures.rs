//! `core/operator/PairedMeasures.kt`: each thing the loop changes read against records it never writes: a release against the one
//! before, a deck's exam beside its playbook, the people's games by the deck's version. Below the counts each needs a number is
//! said to be unmeasured, never guessed.
//!
//! Parity lane: `operator-measures`.

use std::fmt::Write;

use super::run_hours::{RunHours, Span, UNKNOWN};
use crate::ai::exam::author_exam::ExamRun;
use crate::ai::trace::run_trace::{FAILED, RunTrace};
use crate::ai::web::one_line;
use crate::ai::{distinct, first_max, long_to_double};
use crate::crash::crash_entry::CrashEntry;
use crate::kotlin::{self, double_to_string, round_to_long};
use crate::prep::matchup_ledger;
use crate::prep::test_stats::Rate;
use crate::stored::generated::TestGame;

/// `MIN_LAUNCHES`.
pub const MIN_LAUNCHES: i32 = 10;
/// `MIN_RUNS`.
pub const MIN_RUNS: i32 = 20;
/// `MIN_ASKED`.
pub const MIN_ASKED: i32 = 10;
/// `MIN_GAMES`.
pub const MIN_GAMES: i32 = 8;
/// `SLACK_MS`: a run begun this long after a version's last minute is still that version's.
pub const SLACK_MS: i64 = 5 * 60_000;
/// `RELEASES`.
pub const RELEASES: usize = 6;
/// `SITTINGS`.
pub const SITTINGS: usize = 6;

/// `Deck`: a deck's exam sittings and the games played with it.
#[derive(Debug, Clone, PartialEq)]
pub struct MeasuredDeck {
    /// Its id.
    pub id: String,
    /// Its name.
    pub name: String,
    /// Its sittings.
    pub exams: Vec<ExamRun>,
    /// Its games.
    pub games: Vec<TestGame>,
}

/// `Input`.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MeasuresInput {
    /// How long each version has run.
    pub hours: RunHours,
    /// The crash journal.
    pub crashes: Vec<CrashEntry>,
    /// Ai's runs.
    pub traces: Vec<RunTrace>,
    /// The decks.
    pub decks: Vec<MeasuredDeck>,
}

/// `Release`: a release as measured.
#[derive(Debug, Clone, PartialEq)]
pub struct Release {
    /// Its time here.
    pub span: Span,
    /// The launches a crash ended.
    pub crashed: Rate,
    /// The crashes seen in it.
    pub fingerprints: Vec<String>,
    /// Those first seen in it.
    pub new: Vec<String>,
    /// Ai's runs.
    pub runs: i32,
    /// Those that failed.
    pub failed: Rate,
    /// Its tools' refusals.
    pub refusals: i32,
    /// The runs with a price.
    pub priced: i32,
    /// What they cost.
    pub cost_usd: f64,
}

fn int(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

/// `releases(input)`: every release with its measures, the first to run here first.
#[must_use]
pub fn releases(input: &MeasuresInput) -> Vec<Release> {
    let mut spans: Vec<Span> = input.hours.versions.iter().filter(|s| s.version != UNKNOWN).cloned().collect();
    spans.sort_by_key(|s| s.first);
    let mut seen: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for s in &spans {
        let mine: Vec<&CrashEntry> = input.crashes.iter().filter(|c| c.version == s.version).collect();
        // A launch a crash ended counts once, however many entries it left: its session names it, else its time.
        let named = |a: &str, b: String| if kotlin::is_blank(a) { b } else { a.to_string() };
        let ended = distinct(mine.iter().map(|c| named(&c.session, c.at.to_string()))).len();
        let prints = mine.iter().map(|c| named(&c.id, c.fingerprint.clone())).filter(|p| !kotlin::is_blank(p));
        let prints = distinct(prints);
        let new: Vec<String> = prints.iter().filter(|p| !seen.contains(p)).cloned().collect();
        seen.extend(new.iter().cloned());
        let of = |t: &&RunTrace| version_at(&spans, t.started).is_some_and(|v| v.version == s.version);
        let runs: Vec<&RunTrace> = input.traces.iter().filter(of).collect();
        let priced: Vec<f64> = runs.iter().filter_map(|r| r.cost_usd).collect();
        out.push(Release {
            crashed: Rate::new(int(ended).min(s.launches), s.launches),
            fingerprints: prints,
            new,
            runs: int(runs.len()),
            failed: Rate::new(int(runs.iter().filter(|r| r.end == FAILED).count()), int(runs.len())),
            refusals: int(runs.iter().map(|r| r.refusals()).sum()),
            priced: int(priced.len()),
            cost_usd: priced.iter().fold(0.0, |a, b| a + b),
            span: s.clone(),
        });
    }
    out
}

/// `versionAt(spans, t)`: the version running at a moment: the newest begun by then whose last minute is not long before it.
#[must_use]
pub fn version_at(spans: &[Span], t: i64) -> Option<&Span> {
    first_max(spans.iter().filter(|s| s.first <= t && t <= s.last.wrapping_add(SLACK_MS)), |s| s.first)
}

/// What stands before the first that equals `item`, as `getOrNull(indexOf(item) - 1)` finds it.
fn before<'a, T: PartialEq>(all: &'a [T], item: &T) -> Option<&'a T> {
    all.iter().position(|x| x == item)?.checked_sub(1).map(|i| &all[i])
}

fn last<T>(all: &[T], n: usize) -> &[T] {
    &all[all.len().saturating_sub(n)..]
}

/// `report(input, day)`: what `desk_measures` says.
#[must_use]
pub fn report(input: &MeasuresInput, day: impl Fn(i64) -> String) -> String {
    let mut out = format!(
        "Paired measures: each change the loop makes, read against records it never writes. Below the counts each needs (launches {MIN_LAUNCHES}, Ai runs {MIN_RUNS}, exam positions {MIN_ASKED}, games {MIN_GAMES}) a number is unmeasured, never guessed.\n\nReleases (operator/hours.json, crashes/, ai/traces/):\n"
    );
    let rows = releases(input);
    if rows.is_empty() {
        out += "- No release has run here since the hours were first kept.\n";
    }
    for r in last(&rows, RELEASES) {
        let _ = writeln!(out, "- {}", release(r, before(&rows, r), &day));
    }
    for d in input.decks.iter().filter(|d| !d.exams.is_empty() || !d.games.is_empty()) {
        let name = if kotlin::is_blank(&d.name) { &d.id } else { &d.name };
        let _ = writeln!(out, "\nDeck {} ({}):", one_line::quoted(name, 80), one_line::called(&d.id, one_line::MAX));
        for line in exams(d, &day).into_iter().chain(games(d, &day)) {
            let _ = writeln!(out, "- {line}");
        }
    }
    kotlin::trim_end(&out).to_string()
}

/// `latest(input, day)`: the newest release's line, for the digest.
#[must_use]
pub fn latest(input: &MeasuresInput, day: impl Fn(i64) -> String) -> String {
    match &releases(input)[..] {
        [] => String::new(),
        [only] => release(only, None, &day),
        [.., before, newest] => release(newest, Some(before), &day),
    }
}

/// How a rate moved from another's, in words.
fn moved(from: Rate, to: Rate) -> Option<String> {
    matchup_ledger::difference(from, to).map(matchup_ledger::difference_words)
}

fn release(r: &Release, before: Option<&Release>, day: impl Fn(i64) -> String) -> String {
    let launches = r.span.launches;
    let mut out = format!(
        "{} (from {}, {launches} launches, {}): crashes ",
        version(&r.span),
        day(r.span.first),
        hours(r.span.minutes)
    );
    if launches < MIN_LAUNCHES {
        let _ = write!(out, "unmeasured ({} in {launches} launches)", r.crashed.wins);
    } else {
        let _ = write!(out, "{} of {launches} launches {}", r.crashed.wins, pct(r.crashed));
        let was = before.filter(|b| b.span.launches >= MIN_LAUNCHES);
        if let Some((b, words)) = was.and_then(|b| Some((b, moved(b.crashed, r.crashed)?))) {
            let _ = write!(out, ", against {} {words}", version(&b.span));
        }
    }
    if !r.new.is_empty() {
        let mut new = r.new.clone();
        new.sort_by(|a, b| kotlin::compare(a, b));
        let named: Vec<String> = new.iter().take(4).map(|id| one_line::called(id, one_line::MAX)).collect();
        let _ = write!(out, "; first seen here: {}", named.join(", "));
        if new.len() > 4 {
            let _ = write!(out, " and {} more", new.len() - 4);
        }
    }
    if r.runs < MIN_RUNS {
        let _ = write!(out, "; Ai unmeasured ({} runs)", r.runs);
        return out;
    }
    let _ = write!(out, "; Ai {} runs, {} failed {}, {} refusals", r.runs, r.failed.wins, pct(r.failed), r.refusals);
    if r.priced > 0 {
        let _ = write!(out, ", ${} a run ({} priced)", money(r.cost_usd / f64::from(r.priced)), r.priced);
    }
    let was = before.filter(|b| b.runs >= MIN_RUNS);
    if let Some((b, words)) = was.and_then(|b| Some((b, moved(b.failed, r.failed)?))) {
        let _ = write!(out, "; failed runs against {} {words}", version(&b.span));
    }
    out
}

fn version(s: &Span) -> String {
    one_line::called(&s.version, 40)
}

/// `exams(d, day)`: the exam's sittings, each beside the one before: the playbook's size, and the first plays it agreed on.
#[must_use]
pub fn exams(d: &MeasuredDeck, day: impl Fn(i64) -> String) -> Vec<String> {
    let mut runs: Vec<&ExamRun> = d.exams.iter().filter(|r| !r.control).collect();
    runs.sort_by_key(|r| r.at);
    let first = |r: &ExamRun| Rate::new(int(r.firsts()), int(r.asked()));
    let line = |r: &&ExamRun| {
        let mut out = format!(
            "Exam {} (ai/exams/, exam {}): playbook {} entries; first plays ",
            day(r.at),
            r.version,
            r.playbook
        );
        let rate = first(r);
        if rate.games < MIN_ASKED {
            let _ = write!(out, "unmeasured ({} positions)", rate.games);
            return out;
        }
        let _ = write!(out, "{} of {} {}", rate.wins, rate.games, pct(rate));
        let was = before(&runs, r).filter(|p| p.version == r.version && int(p.asked()) >= MIN_ASKED);
        if let Some(p) = was {
            let _ = write!(
                out,
                "; against {} (playbook {} entries) {}",
                day(p.at),
                p.playbook,
                moved(first(p), rate).unwrap_or_default()
            );
        }
        out
    };
    last(&runs, SITTINGS).iter().map(line).collect()
}

/// `games(d, day)`: the people's games by the deck's version, each beside the version before. Those Ai logged never count.
#[must_use]
pub fn games(d: &MeasuredDeck, day: impl Fn(i64) -> String) -> Vec<String> {
    let mine: Vec<TestGame> = d.games.iter().filter(|g| g.by.is_none() && matchup_ledger::people(g)).cloned().collect();
    let mut versions = matchup_ledger::by_version(&mine);
    versions.sort_by_key(|v| v.last);
    let line = |v: &matchup_ledger::ByVersion| {
        let print = v.print.as_deref().unwrap_or("before prints were kept");
        let mut out = format!(
            "Games at version {} (to {}, the Prep log and duel/records/): ",
            one_line::called(print, 24),
            day(v.last)
        );
        if v.all.games < MIN_GAMES {
            let _ = write!(out, "unmeasured ({} decided)", v.all.games);
            return out;
        }
        out += &matchup_ledger::rate_words(v.all);
        let was = before(&versions, v).filter(|p| p.all.games >= MIN_GAMES);
        if let Some(words) = was.and_then(|p| moved(p.all, v.all)) {
            let _ = write!(out, "; against the version before {words}");
        }
        out
    };
    last(&versions, SITTINGS).iter().map(line).collect()
}

fn pct(r: Rate) -> String {
    let (low, high) = r.wilson(1.96);
    let p = |x: f64| round_to_long(x * 100.0);
    format!("({}%, 95% {}–{}%)", p(r.pct()), p(low), p(high))
}

fn hours(minutes: i64) -> String {
    if minutes < 60 {
        format!("{minutes} min")
    } else {
        let tenths = round_to_long(long_to_double(minutes) / 6.0);
        format!("{} h", double_to_string(long_to_double(tenths) / 10.0))
    }
}

fn money(x: f64) -> String {
    double_to_string(long_to_double(round_to_long(x * 1000.0)) / 1000.0)
}
