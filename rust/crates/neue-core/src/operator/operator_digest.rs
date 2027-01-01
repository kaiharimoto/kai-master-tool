//! `core/operator/OperatorDigest.kt`: what ran, ended, was decided, refused and spent since the last digest, worked out from the
//! app's own logs and never written by a model; and the check-ins a reader missed.
//!
//! Parity lane: `operator-digest`.

use std::fmt::Write;

use super::decision_log::{DecidedWho, Decision, SETTING};
use super::operator_inbox::{InboxMessage, NOTICE, OperatorReader, from_ai};
use super::operator_log::{LENIENT, OperatorAlive, OperatorCall};
use super::runs_brief::tallied;
use super::{operator_codes, operator_tools};
use crate::ai::crew::crew_fold::{CrewSnapshot, TaskState};
use crate::ai::feedback::{self, Tap};
use crate::ai::trace::run_trace::RunTrace;
use crate::ai::web::one_line;
use crate::ai::{distinct, double_to_long, long_to_double, take};
use crate::crash::crash_entry::{CrashEntry, crash_journal};
use crate::kotlin::{self, double_to_string};
use crate::kotlinx::{self, Map};
use crate::kotlinx_class;

/// `DigestCrew`: a crew's run, with when its log began and when it last said something.
#[derive(Debug, Clone, PartialEq)]
pub struct DigestCrew {
    /// Its conversation.
    pub conversation: String,
    /// When its log began.
    pub started: i64,
    /// When it last said something.
    pub last: i64,
    /// Its log, folded.
    pub snapshot: CrewSnapshot,
}

/// `DigestInput`: everything the digest reads, each from a log the app's own code wrote.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DigestInput {
    /// The window's start.
    pub from: i64,
    /// Its end: now.
    pub to: i64,
    /// Ai's crews.
    pub crews: Vec<DigestCrew>,
    /// The operator's calls.
    pub calls: Vec<OperatorCall>,
    /// The inbox, whole.
    pub inbox: Vec<InboxMessage>,
    /// The decisions on record.
    pub decisions: Vec<Decision>,
    /// Ai's runs.
    pub traces: Vec<RunTrace>,
    /// The crash journal.
    pub crashes: Vec<CrashEntry>,
    /// The inbox's readers.
    pub readers: Map<String, OperatorReader>,
    /// This launch's stamps.
    pub alive: Option<OperatorAlive>,
    /// Knocks refused at the door in the window.
    pub knocks_refused: i32,
    /// When a digest was last read, or 0.
    pub last_digest: i64,
    /// The newest release's measures, or nothing.
    pub measures: String,
    /// kai's taps; none where they could not be read.
    pub feedback: Option<Vec<Tap>>,
    /// The campaigns that wait for the person's review, each as [`waits`] says it.
    pub reviews: Vec<String>,
}

/// `NAMED`: items named in one line at most.
pub const NAMED: usize = 5;

fn s(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

fn listed(all: &[String]) -> String {
    let more = all.len().saturating_sub(NAMED);
    let more = if more > 0 { format!(" and {more} more") } else { String::new() };
    format!("{}{more}", all[..all.len().min(NAMED)].join(", "))
}

/// A name or a word out of a file: as it is where it is one plain word, and else quoted on this line.
fn named(text: &str) -> String {
    one_line::called(text, one_line::MAX)
}

/// What came of a decision: what a setting was set to is Claude's own word, and the rest are words of a file's.
fn outcome(x: &Decision) -> String {
    if x.kind == SETTING { one_line::of(&x.outcome, one_line::MAX, false) } else { named(&x.outcome) }
}

/// Each value and how many, as "value n".
fn counted(items: impl Iterator<Item = String>) -> String {
    tallied(items).iter().map(|(k, n)| format!("{} {n}", named(k))).collect::<Vec<_>>().join(", ")
}

fn because(why: Option<&str>) -> String {
    why.map(|w| format!(": {}", one_line::quoted(w, 120))).unwrap_or_default()
}

/// `of(d, time)`: the digest.
#[must_use]
pub fn of(d: &DigestInput, time: impl Fn(i64) -> String) -> String {
    let window = d.from..=d.to;
    let runs: Vec<&RunTrace> = d.traces.iter().filter(|t| window.contains(&t.started)).collect();
    let calls: Vec<&OperatorCall> = d.calls.iter().filter(|c| window.contains(&c.at)).collect();
    let mut out = format!(
        "Digest of {} to {} ({}), computed from the app's logs; no model wrote it.\n",
        time(d.from),
        time(d.to),
        hours(d.to.wrapping_sub(d.from))
    );
    if d.last_digest > 0 {
        let ago = hours(d.to.wrapping_sub(d.last_digest));
        let _ = writeln!(out, "Your last digest: {}, {ago} ago.", time(d.last_digest));
    } else {
        out += "No digest was read before this one.\n";
    }
    // A window with a crash in it begins with that: Kotlin says it after what was spent.
    let crashed = !crashes(d).is_empty();
    if crashed {
        health(&mut out, d, &time);
    }
    ran(&mut out, d, &runs);
    ended(&mut out, d);
    decided(&mut out, d);
    // A campaign with many drafts held for the person; it goes on meanwhile.
    if !d.reviews.is_empty() {
        let _ = writeln!(out, "Waiting for review: {}. [ai/swarm/]", listed(&d.reviews));
    }
    refused(&mut out, d, &calls);
    channel(&mut out, d, &calls);
    spent(&mut out, &runs);
    if !crashed {
        health(&mut out, d, &time);
    }
    if !kotlin::is_blank(&d.measures) {
        let _ = writeln!(out, "Measures: {} [operator/hours.json, crashes/, ai/traces/; desk_measures]", d.measures);
    }
    if let Some(taps) = &d.feedback {
        out += &feedback::digest(taps, d.from, d.to);
        out.push('\n');
    }
    for m in missed(&d.readers, d.to) {
        let _ = writeln!(out, "Missed: {} [operator/readers.json]", missed_words(&m, &time));
    }
    contact(&mut out, d);
    out
}

/// `waits(id, name, words)`: campaign `id` waiting for the person, `words` as the app tells them (`ForReview.words`).
#[must_use]
pub fn waits(id: &str, name: &str, words: &str) -> String {
    let name = one_line::called(if kotlin::is_blank(name) { id } else { name }, 80);
    format!("{name} ({id}) tells the owner \u{201c}{words}\u{201d}")
}

fn ran(out: &mut String, d: &DigestInput, runs: &[&RunTrace]) {
    let begun = d.crews.iter().filter(|c| (d.from..=d.to).contains(&c.started));
    let begun: Vec<String> = begun.map(|c| named(&c.conversation)).collect();
    if runs.is_empty() && begun.is_empty() {
        out.push_str("Ran: nothing.\n");
        return;
    }
    let _ = write!(out, "Ran: {} run{} of Ai", runs.len(), s(runs.len()));
    if !runs.is_empty() {
        let mode = |r: &&RunTrace| if kotlin::is_blank(&r.mode) { "chat".to_string() } else { r.mode.clone() };
        let mut modes = tallied(runs.iter().map(mode));
        modes.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        let modes: Vec<String> = modes.iter().map(|(m, n)| format!("{} {n}", named(m))).collect();
        let _ = write!(out, " ({})", modes.join(", "));
    }
    if !begun.is_empty() {
        let _ = write!(out, "; {} crew{} begun: {}", begun.len(), s(begun.len()), listed(&begun));
    }
    out.push_str(". [ai/traces/, ai/crews/]\n");
}

fn ended(out: &mut String, d: &DigestInput) {
    let window = d.from..=d.to;
    let over: Vec<&DigestCrew> = d.crews.iter().filter(|c| c.snapshot.over && window.contains(&c.last)).collect();
    let short: Vec<_> = d
        .crews
        .iter()
        .flat_map(|c| c.snapshot.tasks.iter().map(move |t| (c, t)))
        .filter(|(_, t)| t.state.ended() && t.state != TaskState::Done && window.contains(&t.ended_at.unwrap_or(0)))
        .collect();
    if over.is_empty() && short.is_empty() {
        return;
    }
    out.push_str("Ended:");
    for c in over.iter().take(NAMED) {
        let _ = write!(out, " crew {} over{};", named(&c.conversation), because(c.snapshot.over_why.as_deref()));
    }
    if over.len() > NAMED {
        let _ = write!(out, " {} more crews over;", over.len() - NAMED);
    }
    for (c, t) in short.iter().take(NAMED) {
        let why = Some(t.why.as_str()).filter(|w| !kotlin::is_blank(w));
        let _ = write!(out, " {}/{} {}{};", named(&c.conversation), named(&t.id), t.state.word(), because(why));
    }
    if short.len() > NAMED {
        let _ = write!(out, " {} more tasks short of done;", short.len() - NAMED);
    }
    out.push_str(" [ai/crews/]\n");
}

fn decided(out: &mut String, d: &DigestInput) {
    let of: Vec<&Decision> = d.decisions.iter().filter(|x| (d.from..=d.to).contains(&x.at)).collect();
    if of.is_empty() {
        return;
    }
    let whose: Vec<DecidedWho> = distinct(of.iter().map(|x| x.who));
    let each = whose.iter().map(|who| {
        let theirs = of.iter().filter(|x| x.who == *who).map(|x| format!("{} {}", x.kind, outcome(x)));
        let theirs: Vec<String> = tallied(theirs).iter().map(|(what, n)| format!("{n} {what}")).collect();
        format!("{}: {}", who.words(), theirs.join(", "))
    });
    let _ = writeln!(out, "Decided: {}. [desk_decisions]", each.collect::<Vec<_>>().join("; "));
}

fn refused(out: &mut String, d: &DigestInput, calls: &[&OperatorCall]) {
    let codes: Vec<String> = calls.iter().filter(|c| !c.ok && !c.code.is_empty()).map(|c| c.code.clone()).collect();
    let by_governor = |m: &&InboxMessage| {
        (d.from..=d.to).contains(&m.at) && m.kind == NOTICE && m.words.contains(operator_codes::GOVERNOR)
    };
    let governor = d.inbox.iter().filter(by_governor).count();
    if codes.is_empty() && governor == 0 && d.knocks_refused == 0 {
        out.push_str("Refused: nothing.\n");
        return;
    }
    out.push_str("Refused:");
    if !codes.is_empty() {
        let _ = write!(out, " your calls {} ({});", codes.len(), counted(codes.into_iter()));
    }
    if governor > 0 {
        let _ = write!(out, " Ai's messages {governor} by the governor;");
    }
    if d.knocks_refused > 0 {
        let _ = write!(out, " knocks at the door {};", d.knocks_refused);
    }
    out.push_str(" [operator/log.jsonl, operator/inbox.jsonl, operator/refused.jsonl]\n");
}

fn channel(out: &mut String, d: &DigestInput, calls: &[&OperatorCall]) {
    let sent: Vec<&InboxMessage> = d.inbox.iter().filter(|m| from_ai(m) && (d.from..=d.to).contains(&m.at)).collect();
    let turns = calls.iter().filter(|c| c.ok && c.tool == operator_tools::AI_SAY).count();
    if sent.is_empty() && turns == 0 {
        return;
    }
    let _ = write!(out, "Channel: Ai sent {}", sent.len());
    if !sent.is_empty() {
        let kinds = sent.iter().map(|m| m.kind.strip_prefix("ai_").unwrap_or(&m.kind).to_string());
        let _ = write!(out, " ({})", counted(kinds));
    }
    let _ = writeln!(out, "; your turns to Ai {turns}. [operator/channel.json]");
}

fn spent(out: &mut String, runs: &[&RunTrace]) {
    if runs.is_empty() {
        return;
    }
    let sum = |of: fn(&RunTrace) -> i64| runs.iter().fold(0_i64, |n, r| n.wrapping_add(of(r)));
    let dollars = runs.iter().filter_map(|r| r.cost_usd).fold(0.0, |a, b| a + b);
    let unpriced =
        runs.iter().filter(|r| r.cost_usd.is_none() && r.usage.read().wrapping_add(r.usage.output) > 0).count();
    let (read, written) = (tokens(sum(|r| r.usage.read())), tokens(sum(|r| r.usage.output)));
    let _ = write!(out, "Spent: {read} tokens read, {written} written");
    if dollars > 0.0 {
        let _ = write!(out, ", about ${} at list prices", cents(dollars));
    }
    if unpriced > 0 {
        let _ = write!(out, " ({unpriced} run{} with no price: a plan's, counted in tokens only)", s(unpriced));
    }
    out.push_str(". [ai/traces/]\n");
}

/// The crashes of its window.
fn crashes(d: &DigestInput) -> Vec<CrashEntry> {
    crash_journal::crashes(d.crashes.clone()).into_iter().filter(|c| (d.from..=d.to).contains(&c.at)).collect()
}

fn health(out: &mut String, d: &DigestInput, time: impl Fn(i64) -> String) {
    let crashes = crashes(d);
    out.push_str("Health: ");
    if crashes.is_empty() {
        out.push_str("no crash");
    } else {
        let n = crashes.len();
        let es = if n == 1 { "" } else { "es" };
        let prints = distinct(crashes.iter().map(|c| named(&take(&c.fingerprint, 12))));
        let kinds = counted(crashes.iter().map(|c| c.kind.clone()));
        let _ = write!(out, "{n} crash{es} ({kinds}; fingerprints {})", listed(&prints));
    }
    if let Some(a) = &d.alive {
        let server = if a.server_at > 0 { format!("open since {}", time(a.server_at)) } else { "not open".to_string() };
        let _ = write!(out, "; {} running since {}, its server {server}", named(&a.version), time(a.at));
    }
    out.push_str(". [crashes/, operator/alive.json]\n");
}

fn contact(out: &mut String, d: &DigestInput) {
    if d.readers.0.is_empty() {
        out.push_str("Contact: no reader has read the inbox.\n");
        return;
    }
    let newest = d.inbox.iter().map(|m| m.id).max().unwrap_or(0);
    let each = d.readers.0.iter().map(|(name, r)| {
        let unread = d.inbox.iter().filter(|m| m.id > r.cursor).count();
        let last = if r.at > 0 { format!("{} ago", hours(d.to.wrapping_sub(r.at))) } else { "never".to_string() };
        let left =
            if unread == 0 { "nothing unread".to_string() } else { format!("{unread} unread (newest #{newest})") };
        format!("{} last here {last}, {left}", named(name))
    });
    let _ = writeln!(out, "Contact: {}. [operator/readers.json]", each.collect::<Vec<_>>().join("; "));
}

/// `hours(ms)`: how long, in words.
#[must_use]
pub fn hours(ms: i64) -> String {
    let m = (ms / 60_000).max(0);
    if m < 60 {
        format!("{m} min")
    } else if m >= 48 * 60 {
        format!("{} days", m / (24 * 60))
    } else if m % 60 >= 1 && m < 6 * 60 {
        format!("{} h {} min", m / 60, m % 60)
    } else {
        format!("{} h", m / 60)
    }
}

fn tokens(n: i64) -> String {
    if n >= 1_000_000 {
        format!("{}M", double_to_string(long_to_double(n / 100_000) / 10.0))
    } else if n >= 1_000 {
        format!("{}k", n / 1_000)
    } else {
        n.to_string()
    }
}

fn cents(d: f64) -> String {
    let c = double_to_long((d * 100.0).round_ties_even());
    format!("{}.{:02}", c / 100, c % 100)
}

/// `CheckIns.HOUR_MS`.
pub const HOUR_MS: i64 = 3_600_000;
/// `CheckIns.MAX_HOURS`: the longest cadence a reader may declare.
pub const MAX_HOURS: i32 = 168;
/// `CheckIns.FILE`.
pub const FILE: &str = "checkins.json";
const KEEP: usize = 200;

/// `CheckIns.Missed`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Missed {
    /// The reader.
    pub reader: String,
    /// When it last read.
    pub last: i64,
    /// How often it said it would.
    pub every: i64,
    /// How late it is.
    pub late: i64,
}

impl Missed {
    /// `CheckIns.key(m)`: a miss by its reader and the call it is late after: said once, dismissed once.
    #[must_use]
    pub fn key(&self) -> String {
        format!("{}@{}", self.reader, self.last)
    }
}

/// `CheckIns.grace(every)`: a quarter of it, and at least a quarter of an hour.
#[must_use]
pub fn grace(every: i64) -> i64 {
    (every / 4).max(15 * 60_000)
}

/// `CheckIns.missed(readers, now)`.
#[must_use]
pub fn missed(readers: &Map<String, OperatorReader>, now: i64) -> Vec<Missed> {
    let declared = readers.0.iter().filter(|(_, r)| r.every > 0 && r.at > 0);
    declared
        .map(|(name, r)| Missed {
            reader: name.clone(),
            last: r.at,
            every: r.every,
            late: now.wrapping_sub(r.at).wrapping_sub(r.every),
        })
        .filter(|m| m.late > grace(m.every))
        .collect()
}

/// `CheckIns.words(m, time)`: the line kai reads.
#[must_use]
pub fn missed_words(m: &Missed, time: impl Fn(i64) -> String) -> String {
    format!(
        "Claude ({}) has not called since {}: it said it would check in every {}.",
        one_line::quoted(&m.reader, 40),
        time(m.last),
        hours(m.every)
    )
}

kotlinx_class! {
    /// `CheckIns.Marks`: the misses already said, and those kai dismissed.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct Marks {
        /// Said.
        "said" => pub said: Vec<String> = Vec::new(),
        /// Dismissed.
        "dismissed" => pub dismissed: Vec<String> = Vec::new(),
    }
}

/// `(list - key + key).takeLast(KEEP)`: the first of it taken out, and it put last.
fn marked(list: &[String], key: &str) -> Vec<String> {
    let mut out = list.to_vec();
    if let Some(at) = out.iter().position(|k| k == key) {
        out.remove(at);
    }
    out.push(key.to_string());
    out.split_off(out.len().saturating_sub(KEEP))
}

impl Marks {
    /// `said(key)`.
    #[must_use]
    pub fn say(&self, key: &str) -> Self {
        Self { said: marked(&self.said, key), ..self.clone() }
    }

    /// `dismissed(key)`.
    #[must_use]
    pub fn dismiss(&self, key: &str) -> Self {
        Self { dismissed: marked(&self.dismissed, key), ..self.clone() }
    }

    /// `CheckIns.read(text)`.
    #[must_use]
    pub fn read(text: Option<&str>) -> Self {
        text.and_then(|t| kotlinx::decode(t, &LENIENT).ok()).unwrap_or_default()
    }

    /// `CheckIns.write(marks)`.
    #[must_use]
    pub fn write(&self) -> String {
        kotlinx::encode(self, &LENIENT).unwrap_or_default()
    }
}
