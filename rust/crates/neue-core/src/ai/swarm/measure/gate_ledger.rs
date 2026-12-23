//! `core/ai/swarm/measure/GateLedger.kt`: a question's gate is declared before it runs, with its seeds, and never run again
//! with more of them: kai's stored data, `gates.jsonl`, append-only.
//!
//! Parity lane: `swarm-measure`.

use crate::ai::swarm::campaign_log::{line_of, lines_of, next_of};
use crate::ai::{count, take};
use crate::kotlin::{self, java_hash_map::in_java_order};
use crate::kotlinx::Failure;
use crate::kotlinx_class;
use crate::sync::sha256;

kotlinx_class! {
    /// `GateEntry`: one line of the ledger.
    #[derive(Debug, Clone, PartialEq)]
    pub struct GateEntry {
        /// Its number.
        "n" => pub n: i32,
        /// When.
        "at" => pub at: i64,
        /// [`DECLARED`] or [`VERDICT`].
        "kind" => pub kind: String,
        /// The question's key.
        "key" => pub key: String,
        /// The question.
        "question" => pub question: String = String::new(),
        /// One arm.
        "armA" => pub arm_a: String = String::new(),
        /// The other.
        "armB" => pub arm_b: String = String::new(),
        /// The deck's print.
        "print" => pub print: String = String::new(),
        /// The seeds it is played on.
        "seeds" => pub seeds: Vec<i64> = Vec::new(),
        /// How many deals.
        "deals" => pub deals: i32 = 0,
        /// When it stops.
        "stop" => pub stop: String = String::new(),
        /// The week, whose verdicts are called together.
        "week" => pub week: String = String::new(),
        /// Whether it passed.
        "pass" => pub pass: Option<bool> = None,
        /// Its p-value.
        "p" => pub p: Option<f64> = None,
        /// In words.
        "words" => pub words: String = String::new(),
        /// The playbook's print when it was declared.
        "book" => pub book: String = String::new(),
    }
}

/// `GateEntry.DECLARED`.
pub const DECLARED: &str = "declared";
/// `GateEntry.VERDICT`.
pub const VERDICT: &str = "verdict";
/// `GateLedger.WEEKLY`.
pub const WEEKLY: usize = 3;
/// `GateLedger.ALPHA`.
pub const ALPHA: f64 = 0.05;

/// `GateLedger.read(text)`.
#[must_use]
pub fn read(text: Option<&str>) -> Vec<GateEntry> {
    lines_of(text)
}

/// `GateLedger.line(e)`.
///
/// # Errors
///
/// A number that is not finite.
pub fn line(e: &GateEntry) -> Result<String, Failure> {
    line_of(e)
}

/// `GateLedger.next(all)`.
#[must_use]
pub fn next(all: &[GateEntry]) -> i32 {
    next_of(all.iter().map(|e| e.n))
}

/// `GateLedger.key(armA, armB, print, book)`.
#[must_use]
pub fn key(arm_a: &str, arm_b: &str, print: &str, book: &str) -> String {
    let mut parts = vec![arm_a, arm_b, print];
    if !kotlin::is_blank(book) {
        parts.push(book);
    }
    take(&sha256::hex_text(&parts.join("\n")), 24)
}

fn declared<'a>(all: &'a [GateEntry], key: &str) -> Option<&'a GateEntry> {
    all.iter().find(|e| e.kind == DECLARED && e.key == key)
}

fn decided(all: &[GateEntry], key: &str) -> bool {
    all.iter().any(|e| e.kind == VERDICT && e.key == key)
}

/// `GateLedger.refusal(all, key, week)`: why a question may not be declared.
#[must_use]
pub fn refusal(all: &[GateEntry], key: &str, week: &str) -> Option<&'static str> {
    if decided(all, key) {
        Some("this question has its verdict: a gate is never run again with more seeds")
    } else if declared(all, key).is_some() {
        Some("this question is declared and waiting for its verdict")
    } else {
        let asked = all.iter().filter(|e| e.kind == DECLARED && e.week == week).count();
        (asked >= WEEKLY).then_some("three gates this week already")
    }
}

/// What a gate asks, fixed before it runs.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Question {
    /// The question.
    pub question: String,
    /// One arm.
    pub arm_a: String,
    /// The other.
    pub arm_b: String,
    /// The deck's print.
    pub print: String,
    /// The seeds.
    pub seeds: Vec<i64>,
    /// How many deals.
    pub deals: i32,
    /// When it stops.
    pub stop: String,
    /// The week.
    pub week: String,
    /// The playbook's print.
    pub book: String,
}

/// `GateLedger.declare(all, at, …)`: the declaration.
///
/// # Errors
///
/// Why not, in words.
pub fn declare(all: &[GateEntry], at: i64, q: &Question) -> Result<GateEntry, &'static str> {
    let key = key(&q.arm_a, &q.arm_b, &q.print, &q.book);
    if let Some(why) = refusal(all, &key, &q.week) {
        return Err(why);
    }
    if q.seeds.is_empty() || usize::try_from(q.deals) != Ok(q.seeds.len()) {
        return Err("a gate fixes its seeds and how many deals before it runs");
    }
    let q = q.clone();
    Ok(GateEntry {
        n: next(all),
        at,
        kind: DECLARED.to_string(),
        key,
        question: q.question,
        arm_a: q.arm_a,
        arm_b: q.arm_b,
        print: q.print,
        seeds: q.seeds,
        deals: q.deals,
        stop: q.stop,
        week: q.week,
        pass: None,
        p: None,
        words: String::new(),
        book: q.book,
    })
}

/// `GateLedger.runRefusal(d, seeds)`: only the deals the declaration fixed, all of them, answer it.
#[must_use]
pub fn run_refusal(d: &GateEntry, seeds: &[i64]) -> Option<&'static str> {
    let same = seeds == d.seeds && usize::try_from(d.deals) == Ok(seeds.len());
    (!same).then_some("the run's deals are not the ones declared: it answers nothing")
}

/// What a run found.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Found<'a> {
    /// Whether it passed.
    pub pass: bool,
    /// Its p-value.
    pub p: Option<f64>,
    /// In words.
    pub words: &'a str,
}

const UNDECLARED: &str = "not declared";

/// `GateLedger.verdictOf(all, key, at, …, print, book)`: from a run on a deck and a playbook: only those declared.
///
/// # Errors
///
/// Why not, in words.
pub fn verdict_of(
    all: &[GateEntry],
    key: &str,
    at: i64,
    found: &Found<'_>,
    print: &str,
    book: &str,
) -> Result<GateEntry, &'static str> {
    let d = declared(all, key).ok_or(UNDECLARED)?;
    if d.print != print || d.book != book {
        return Err("the deck or its playbook changed since the question was declared");
    }
    verdict(all, key, at, found)
}

/// `GateLedger.verdict(all, key, at, pass, p, words)`: after its declaration, and once.
///
/// # Errors
///
/// Why not, in words.
pub fn verdict(all: &[GateEntry], key: &str, at: i64, found: &Found<'_>) -> Result<GateEntry, &'static str> {
    let d = declared(all, key).ok_or(UNDECLARED)?;
    if decided(all, key) {
        return Err("already decided");
    }
    if at < d.at {
        return Err("a verdict before its declaration");
    }
    Ok(GateEntry {
        n: next(all),
        at,
        kind: VERDICT.to_string(),
        pass: Some(found.pass),
        p: found.p,
        words: take(found.words, 600),
        ..d.clone()
    })
}

/// `GateLedger.called(all, week)`: a week's verdicts called by Holm at 95 %, one with no p-value by its own word. Nothing in
/// the app reads it yet, as Kotlin's says.
#[must_use]
pub fn called(all: &[GateEntry], week: &str) -> Vec<(String, bool)> {
    let of_week = all.iter().filter(|e| e.kind == VERDICT && e.week == week);
    let (own, mut tested): (Vec<&GateEntry>, Vec<&GateEntry>) = of_week.partition(|e| e.p.is_none());
    let p = |e: &GateEntry| e.p.unwrap_or(f64::NAN);
    tested.sort_by(|a, b| p(a).total_cmp(&p(b)));
    let mut out: Vec<(String, bool)> = Vec::new();
    let mut put = |key: &str, passed: bool| match out.iter_mut().find(|(k, _)| k == key) {
        Some((_, was)) => *was = passed,
        None => out.push((key.to_string(), passed)),
    };
    let mut rejecting = true;
    for (i, v) in tested.iter().enumerate() {
        rejecting = rejecting && p(v) <= ALPHA / count(tested.len() - i);
        put(&v.key, rejecting && v.pass == Some(true));
    }
    for v in own {
        put(&v.key, v.pass == Some(true));
    }
    in_java_order(out)
}

/// `GateLedger.regressed(all)`: the questions whose last verdict fell after one that passed.
#[must_use]
pub fn regressed(all: &[GateEntry]) -> Vec<&str> {
    let mut by_question: Vec<(&str, Vec<&GateEntry>)> = Vec::new();
    for v in all.iter().filter(|e| e.kind == VERDICT) {
        match by_question.iter_mut().find(|(q, _)| *q == v.question) {
            Some((_, vs)) => vs.push(v),
            None => by_question.push((&v.question, vec![v])),
        }
    }
    let fell = |vs: &mut Vec<&GateEntry>| {
        vs.sort_by_key(|v| v.at);
        matches!(vs[..], [.., before, last] if before.pass == Some(true) && last.pass == Some(false))
    };
    by_question.into_iter().filter_map(|(q, mut vs)| fell(&mut vs).then_some(q)).collect()
}
