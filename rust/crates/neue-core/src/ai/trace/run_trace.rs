//! `core/ai/trace/RunTrace.kt`: one run of Ai, traced, and never a word of the conversation. A run's events fed in order
//! ([`RunTracer`], [`feed`]), finished once; a day's file of runs (`TraceBook`) read leniently or strictly; and runs in
//! words (`TraceWords`).
//!
//! A run is traced as it passes ([`Traced`]): each event fed, and the trace handed over when it ends, a Stop as
//! stopped and a throw as failed, as Kotlin's `onCompletion` hands it.
//!
//! Parity lane: `ai-trace`.

use std::collections::HashMap;

use crate::kotlin;
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;

use super::super::agent_loop::{AgentEvent, BackendEvent};
use super::super::chat::Usage;
use super::super::long_to_double;
use super::super::providers::prices;
use super::super::tool_tiers;

/// `RunTrace.VERSION`.
pub const VERSION: i32 = 1;
/// `RunTrace.DONE`.
pub const DONE: &str = "done";
/// `RunTrace.STOPPED`: the person's Stop.
pub const STOPPED: &str = "stopped";
/// `RunTrace.FAILED`.
pub const FAILED: &str = "failed";
/// `RunTrace.OUT_OF_STEPS`.
pub const OUT_OF_STEPS: &str = "out of steps";
/// `RunTrace.FAILURE_MAX`: the longest failure kept.
pub const FAILURE_MAX: usize = 300;

kotlinx_class! {
    /// `RunTrace.Round`: what one round read and wrote.
    #[derive(Debug, Clone, PartialEq, Default)]
    pub struct Round {
        /// Input.
        "input" => pub input: i64 = 0,
        /// Output.
        "output" => pub output: i64 = 0,
        /// Cache reads.
        "cacheRead" => pub cache_read: i64 = 0,
        /// Cache writes.
        "cacheWrite" => pub cache_write: i64 = 0,
    }
}

kotlinx_class! {
    /// `RunTrace.ToolCall`: one tool call.
    #[derive(Debug, Clone, PartialEq, Default)]
    pub struct ToolCall {
        /// Its name.
        "name" => pub name: String = String::new(),
        /// From call to answer.
        "ms" => pub ms: i64 = 0,
        /// It failed.
        "failed" => pub failed: bool = false,
        /// The person refused it.
        "refused" => pub refused: bool = false,
        /// The answer's length.
        "chars" => pub chars: i32 = 0,
    }
}

kotlinx_class! {
    /// `RunTrace`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct RunTrace {
        /// The trace's version.
        "version" => pub version: i32 = VERSION,
        /// The run's id.
        "id" => pub id: String = String::new(),
        /// The conversation's id.
        "session" => pub session: String = String::new(),
        /// The conversation's mode.
        "mode" => pub mode: String = String::new(),
        /// The provider.
        "provider" => pub provider: String = String::new(),
        /// The model set.
        "model" => pub model: String = String::new(),
        /// When it began.
        "started" => pub started: i64 = 0,
        /// When it ended.
        "ended" => pub ended: i64 = 0,
        /// Each round.
        "rounds" => pub rounds: Vec<Round> = Vec::new(),
        /// Each tool call.
        "tools" => pub tools: Vec<ToolCall> = Vec::new(),
        /// The retries.
        "retries" => pub retries: i32 = 0,
        /// How it ended.
        "end" => pub end: String = String::new(),
        /// The provider's words when it failed, cut short.
        "failure" => pub failure: String = String::new(),
        /// What it spent.
        "usage" => pub usage: Usage = Usage::default(),
        /// In US dollars, when known.
        "costUsd" => pub cost_usd: Option<f64> = None,
        /// The model the provider said answered.
        "served" => pub served: String = String::new(),
        /// It ran in a plan's command-line app, and an API key paid for it.
        "byKey" => pub by_key: bool = false,
    }
}

impl Default for RunTrace {
    fn default() -> Self {
        Self {
            version: VERSION,
            id: String::new(),
            session: String::new(),
            mode: String::new(),
            provider: String::new(),
            model: String::new(),
            started: 0,
            ended: 0,
            rounds: Vec::new(),
            tools: Vec::new(),
            retries: 0,
            end: String::new(),
            failure: String::new(),
            usage: Usage::default(),
            cost_usd: None,
            served: String::new(),
            by_key: false,
        }
    }
}

impl RunTrace {
    /// `ms`.
    #[must_use]
    pub fn ms(&self) -> i64 {
        self.ended.wrapping_sub(self.started).max(0)
    }

    /// `refusals`.
    #[must_use]
    pub fn refusals(&self) -> usize {
        self.tools.iter().filter(|t| t.refused).count()
    }

    /// `toolErrors`: the calls that failed and were not refused.
    #[must_use]
    pub fn tool_errors(&self) -> usize {
        self.tools.iter().filter(|t| t.failed && !t.refused).count()
    }
}

/// `RunTracer`: a run traced as it goes, fed the loop's events in order and finished once.
#[derive(Debug, Clone)]
pub struct RunTracer {
    id: String,
    session: String,
    mode: String,
    provider: String,
    model: String,
    started: i64,
    rounds: Vec<Round>,
    tools: Vec<ToolCall>,
    open: Vec<(String, (String, i64))>,
    retries: i32,
    usage: Usage,
    failure: String,
    out_of_steps: bool,
    served: String,
    /// Where an OpenAI-like one is asked: it is priced by that.
    base_url: Option<String>,
    /// What its rounds cost, each by itself; none once one of them has no price.
    spent: Option<f64>,
}

impl RunTracer {
    /// `RunTracer(id, session, mode, provider, model, started)`.
    #[must_use]
    pub fn new(id: &str, session: &str, mode: &str, provider: &str, model: &str, started: i64) -> Self {
        Self {
            id: id.to_string(),
            session: session.to_string(),
            mode: mode.to_string(),
            provider: provider.to_string(),
            model: model.to_string(),
            started,
            rounds: Vec::new(),
            tools: Vec::new(),
            open: Vec::new(),
            retries: 0,
            usage: Usage::default(),
            failure: String::new(),
            out_of_steps: false,
            served: String::new(),
            base_url: None,
            spent: Some(0.0),
        }
    }

    /// The same, of a provider asked at `base_url`.
    #[must_use]
    pub fn at(self, base_url: Option<&str>) -> Self {
        Self { base_url: base_url.map(str::to_string), ..self }
    }

    /// What `used` cost: the provider's own word first, then the list price of the model that answered, then that of the one asked.
    fn cost(&self, used: &Usage) -> Option<f64> {
        let of = |model: &str| prices::of_connection(&self.provider, self.base_url.as_deref(), model);
        used.cost_usd.or_else(|| of(&self.served).or_else(|| of(&self.model)).map(|p| prices::cost(p, used)))
    }

    /// `live()`: the run so far, its spend before it ends.
    #[must_use]
    pub fn live(&self) -> RunTrace {
        RunTrace {
            id: self.id.clone(),
            session: self.session.clone(),
            mode: self.mode.clone(),
            provider: self.provider.clone(),
            model: self.model.clone(),
            started: self.started,
            usage: self.usage.clone(),
            ..RunTrace::default()
        }
    }

    /// `served(model)`: the model the provider says answered; the latest said wins.
    pub fn served(&mut self, model: &str) {
        if !kotlin::is_blank(model) {
            self.served = model.to_string();
        }
    }

    /// `round(u)`.
    pub fn round(&mut self, u: &Usage) {
        self.rounds.push(Round {
            input: u.input,
            output: u.output,
            cache_read: u.cache_read,
            cache_write: u.cache_write,
        });
        self.spent = self.spent.zip(self.cost(u)).map(|(sum, one)| sum + one);
        self.usage = self.usage.plus(u);
    }

    /// `retry()`.
    pub fn retry(&mut self) {
        self.retries = self.retries.wrapping_add(1);
    }

    /// `toolStarted(callId, name, at)`.
    pub fn tool_started(&mut self, call_id: &str, name: &str, at: i64) {
        match self.open.iter_mut().find(|(id, _)| id == call_id) {
            Some(entry) => entry.1 = (name.to_string(), at),
            None => self.open.push((call_id.to_string(), (name.to_string(), at))),
        }
    }

    /// `toolDone(callId, name, error, content, at)`: `content` read only to tell a refusal and to measure.
    pub fn tool_done(&mut self, call_id: &str, name: &str, error: bool, content: &str, at: i64) {
        let (n, from) = match self.open.iter().position(|(id, _)| id == call_id) {
            Some(i) => self.open.remove(i).1,
            None => (name.to_string(), at),
        };
        let refused = error && tool_tiers::refused(content);
        self.tools.push(ToolCall {
            name: if n.is_empty() { name.to_string() } else { n },
            ms: at.wrapping_sub(from).max(0),
            failed: error,
            refused,
            chars: i32::try_from(kotlin::length(content)).unwrap_or(i32::MAX),
        });
    }

    /// `done(total, outOfSteps)`: the loop's own total, kept when it says more than the rounds did.
    pub fn done(&mut self, total: &Usage, out_of_steps: bool) {
        if total.cost_usd.is_some() {
            self.usage.cost_usd = total.cost_usd;
        }
        // Rounds it was not told of, or not whole, are in the total alone.
        if total.input.wrapping_add(total.output) > self.usage.input.wrapping_add(self.usage.output) {
            self.usage = Usage { cost_usd: total.cost_usd.or(self.usage.cost_usd), ..total.clone() };
            self.spent = None;
        }
        self.out_of_steps = out_of_steps;
    }

    /// `failed(message)`.
    pub fn failed(&mut self, message: &str) {
        self.failure = super::super::take(message, FAILURE_MAX);
    }

    /// `finish(at, stopped)`: the trace, ended at `at`; a call still open is kept as unanswered.
    #[must_use]
    pub fn finish(&mut self, at: i64, stopped: bool) -> RunTrace {
        let end = if !self.failure.is_empty() {
            FAILED
        } else if stopped {
            STOPPED
        } else if self.out_of_steps {
            OUT_OF_STEPS
        } else {
            DONE
        };
        for (_, (name, from)) in std::mem::take(&mut self.open) {
            self.tools.push(ToolCall {
                name,
                ms: at.wrapping_sub(from).max(0),
                failed: true,
                refused: false,
                chars: 0,
            });
        }
        // With no round told, what its end said it cost is all there is.
        let cost = self.spent.filter(|_| !self.rounds.is_empty()).or_else(|| self.cost(&self.usage));
        RunTrace {
            version: VERSION,
            id: self.id.clone(),
            session: self.session.clone(),
            mode: self.mode.clone(),
            provider: self.provider.clone(),
            model: self.model.clone(),
            started: self.started,
            ended: at,
            rounds: self.rounds.clone(),
            tools: self.tools.clone(),
            retries: self.retries,
            end: end.to_string(),
            failure: self.failure.clone(),
            usage: self.usage.clone(),
            cost_usd: cost,
            served: self.served.clone(),
            by_key: false,
        }
    }
}

/// `RunTracer.feed(e, at)`: the loop's event fed to the trace, the words passed over.
pub fn feed(tracer: &mut RunTracer, e: &AgentEvent, at: i64) {
    match e {
        AgentEvent::Round { usage, served, .. } => {
            tracer.served(served);
            tracer.round(usage);
        }
        AgentEvent::Retrying => tracer.retry(),
        AgentEvent::ToolRunning(call) => tracer.tool_started(&call.id, &call.name, at),
        AgentEvent::ToolDone(result) => {
            tracer.tool_done(&result.id, &result.name, result.is_error, &result.content, at);
        }
        AgentEvent::Done { usage, out_of_steps, served, .. } => {
            tracer.served(served);
            tracer.done(usage, *out_of_steps);
        }
        AgentEvent::Failed { message, .. } => tracer.failed(message),
        _ => {}
    }
}

/// How a traced run ended: as Kotlin's `onCompletion` sees its cause.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ending {
    /// The flow completed.
    Completed,
    /// The person's Stop cancelled it.
    Stopped,
    /// It threw: the throw's message, or its class's name.
    Threw(String),
}

/// `Flow<AgentEvent>.traced(tracer, now, keep)` and `Flow<BackendEvent>.tracedTurn(…)`: events fed as they pass, and
/// the trace made when the run ends.
pub struct Traced<'a> {
    tracer: RunTracer,
    now: &'a mut dyn FnMut() -> i64,
}

impl<'a> Traced<'a> {
    /// A run traced into `tracer` on the clock `now`.
    pub fn new(tracer: RunTracer, now: &'a mut dyn FnMut() -> i64) -> Self {
        Self { tracer, now }
    }

    /// `RunTracer.live()` of the run so far.
    #[must_use]
    pub fn live(&self) -> RunTrace {
        self.tracer.live()
    }

    /// `traced`'s `onEach`: a loop's event, fed at the time it passes.
    pub fn event(&mut self, e: &AgentEvent) {
        let at = (self.now)();
        feed(&mut self.tracer, e, at);
    }

    /// `tracedTurn`'s `onEach`: a backend's answer counted as a round, its failure as failed; the words unread.
    pub fn turn_event(&mut self, e: &BackendEvent) {
        match e {
            BackendEvent::Finished { usage, served, .. } => {
                self.tracer.served(served);
                if let Some(u) = usage {
                    self.tracer.round(u);
                }
            }
            BackendEvent::Spent(u) | BackendEvent::Lost { usage: Some(u), .. } => self.tracer.round(u),
            BackendEvent::Failed { message, .. } => self.tracer.failed(message),
            _ => {}
        }
    }

    /// `onCompletion`: the trace, a throw kept as the failure and a Stop as stopped.
    #[must_use]
    pub fn complete(mut self, ending: &Ending) -> RunTrace {
        if let Ending::Threw(why) = ending {
            self.tracer.failed(why);
        }
        let at = (self.now)();
        self.tracer.finish(at, *ending == Ending::Stopped)
    }
}

/// `TraceBook.FOLDER`.
pub const FOLDER: &str = "traces";

/// `TraceBook.KEEP_DAYS`.
pub const KEEP_DAYS: i64 = 14;

/// `TraceBook.JSON`: `Json { ignoreUnknownKeys = true; encodeDefaults = false }`.
pub const TRACE_JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

/// `TraceBook.file(day)`.
#[must_use]
pub fn file(day: &str) -> String {
    format!("{day}.jsonl")
}

/// `TraceBook.line(t)`: one line for a trace.
///
/// # Errors
///
/// A cost that is not finite.
pub fn line(t: &RunTrace) -> Result<String, Failure> {
    kotlinx::encode(t, &TRACE_JSON)
}

/// `TraceBook.session(kind, id)`: a trace's session for work whose own id says what it is about, `kind` and a short
/// FNV-1a hash of `id`'s UTF-16 units.
#[must_use]
pub fn session(kind: &str, id: &str) -> String {
    let mut h: i64 = -0x340d_631b_7bdd_dcdb;
    for unit in id.encode_utf16() {
        h ^= i64::from(unit);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    let hex = format!("{:016x}", h.cast_unsigned());
    format!("{kind}-{}", &hex[..10])
}

/// `TraceBook.read(text)`: every run a day's text holds, a line this build cannot read passed over.
#[must_use]
pub fn read(text: &str) -> Vec<RunTrace> {
    kotlin::lines(text)
        .into_iter()
        .filter(|l| !kotlin::is_blank(l))
        .filter_map(|l| kotlinx::decode(l, &TRACE_JSON).ok())
        .collect()
}

/// `TraceBook.readStrict(text)`: the runs, or a failure when a whole line does not read; only an unfinished last line,
/// with no line end, is let pass.
///
/// # Errors
///
/// A whole line does not read.
pub fn read_strict(text: &str) -> Result<Vec<RunTrace>, String> {
    let lines: Vec<&str> = kotlin::split(text, '\n').collect();
    let last = lines.len().saturating_sub(1);
    let mut out = Vec::new();
    for (i, l) in lines.iter().enumerate() {
        if kotlin::is_blank(l) {
            continue;
        }
        let unfinished = i == last && !text.ends_with('\n');
        match kotlinx::decode::<RunTrace>(l, &TRACE_JSON) {
            Ok(t) => out.push(t),
            Err(_) if unfinished => {}
            Err(e) => return Err(format!("A trace line does not read: {e}")),
        }
    }
    Ok(out)
}

/// `TraceBook.stale(files, today)`: the day files older than [`KEEP_DAYS`] days before `today`.
#[must_use]
pub fn stale<'a>(files: &[&'a str], today: &str) -> Vec<&'a str> {
    let cut = day_number(today) - KEEP_DAYS;
    files
        .iter()
        .copied()
        .filter(|f| f.strip_suffix(".jsonl").is_some_and(|day| (1..cut).contains(&day_number(day))))
        .collect()
}

/// `TraceBook.dayNumber(day)`: days since 1970 of `yyyy-mm-dd`, or 0 when it is not one.
#[must_use]
pub fn day_number(day: &str) -> i64 {
    let p: Vec<i32> = kotlin::split(day, '-').filter_map(kotlin::to_int_or_null).collect();
    if p.len() != 3 || !(1..=12).contains(&p[1]) || !(1..=31).contains(&p[2]) {
        return 0;
    }
    // Days from civil (Howard Hinnant's algorithm), in Kotlin's Int arithmetic until the last step.
    let y = if p[1] <= 2 { p[0].wrapping_sub(1) } else { p[0] };
    let era = (if y >= 0 { y } else { y.wrapping_sub(399) }) / 400;
    let yoe = y.wrapping_sub(era.wrapping_mul(400));
    let mp = (p[1] + 9) % 12;
    let doy = (153 * mp + 2) / 5 + p[2] - 1;
    let doe = yoe.wrapping_mul(365).wrapping_add(yoe / 4).wrapping_sub(yoe / 100).wrapping_add(doy);
    i64::from(era).wrapping_mul(146_097).wrapping_add(i64::from(doe)).wrapping_sub(719_468)
}

/// `TraceWords.seconds(ms)`.
#[must_use]
pub fn seconds(ms: i64) -> String {
    if ms < 1_000 {
        format!("{ms} ms")
    } else if ms < 60_000 {
        format!("{} s", kotlin::double_to_string(long_to_double(ms.wrapping_add(50) / 100) / 10.0))
            .replace(".0 s", " s")
    } else {
        format!("{} min {} s", ms / 60_000, (ms % 60_000) / 1_000)
    }
}

/// `TraceWords.tokens(n)`.
#[must_use]
pub fn tokens(n: i64) -> String {
    if n < 1_000 {
        n.to_string()
    } else if n < 1_000_000 {
        format!("{}k", kotlin::double_to_string(long_to_double(n.wrapping_add(50) / 100) / 10.0)).replace(".0k", "k")
    } else {
        format!("{}M", kotlin::double_to_string(long_to_double(n.wrapping_add(50_000) / 100_000) / 10.0))
            .replace(".0M", "M")
    }
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// The mode of a run that is a video being watched (B1744).
pub const VIDEO: &str = "video";

/// `TraceWords.run(t)`: one run in a line.
#[must_use]
pub fn run_words(t: &RunTrace) -> String {
    let mut parts = vec![plural(t.rounds.len(), "round", "rounds")];
    let mut notes = Vec::new();
    if t.tool_errors() > 0 {
        notes.push(format!("{} failed", t.tool_errors()));
    }
    if t.refusals() > 0 {
        notes.push(format!("{} refused", t.refusals()));
    }
    let notes = notes.join(", ");
    parts.push(format!(
        "{}{}",
        plural(t.tools.len(), "tool", "tools"),
        if notes.is_empty() { String::new() } else { format!(" ({notes})") }
    ));
    parts.push(seconds(t.ms()));
    parts.push(format!("{} read, {} written", tokens(t.usage.read()), tokens(t.usage.output)));
    if t.retries > 0 {
        parts.push(format!("{} retr{}", t.retries, if t.retries == 1 { "y" } else { "ies" }));
    }
    if let Some(cost) = t.cost_usd {
        parts.push(format!("\u{2248} {}", prices::dollars(cost)));
    }
    if t.mode == VIDEO {
        // No talk of its own, and watched by another model than the conversation's: said, and where its price is not known that too.
        parts[0] = format!("A video watched by {}", t.model);
        parts.remove(1);
        if t.cost_usd.is_none() && t.usage.read() > 0 {
            parts.push("no price known, counted as nothing".to_string());
        }
    }
    if t.end != DONE {
        parts.push(t.end.clone());
    }
    parts.join(" \u{b7} ")
}

/// `TraceWords.total(ts)`: several runs together.
#[must_use]
pub fn total(ts: &[RunTrace]) -> String {
    if ts.is_empty() {
        return "No runs yet.".to_string();
    }
    let cost: Vec<f64> = ts.iter().filter_map(|t| t.cost_usd).collect();
    let mut parts = vec![
        plural(ts.len(), "run", "runs"),
        format!("{} rounds", ts.iter().map(|t| t.rounds.len()).sum::<usize>()),
        format!("{} tools", ts.iter().map(|t| t.tools.len()).sum::<usize>()),
    ];
    let refused: usize = ts.iter().map(RunTrace::refusals).sum();
    if refused > 0 {
        parts.push(format!("{refused} refused"));
    }
    let retries = ts.iter().fold(0i32, |sum, t| sum.wrapping_add(t.retries));
    if retries > 0 {
        parts.push(format!("{retries} retries"));
    }
    let failed = ts.iter().filter(|t| t.end == FAILED).count();
    if failed > 0 {
        parts.push(format!("{failed} failed"));
    }
    if !cost.is_empty() {
        let sum = cost.iter().fold(0.0, |a, b| a + b);
        parts.push(format!(
            "\u{2248} {}{}",
            prices::dollars(sum),
            if cost.len() < ts.len() { " (of the runs priced)" } else { "" }
        ));
    }
    parts.join(" \u{b7} ")
}

/// `TraceWords.slowest(ts, n)`: the slowest tools by name, "name count × mean".
#[must_use]
pub fn slowest(ts: &[RunTrace], n: usize) -> Vec<String> {
    // `groupBy` keeps the names in the order first met; `sortedByDescending` is stable.
    let mut order: Vec<&str> = Vec::new();
    let mut by: HashMap<&str, (i64, i64)> = HashMap::new();
    for call in ts.iter().flat_map(|t| &t.tools) {
        let entry = by.entry(call.name.as_str()).or_insert_with(|| {
            order.push(call.name.as_str());
            (0, 0)
        });
        entry.0 += 1;
        entry.1 = entry.1.wrapping_add(call.ms);
    }
    let mut rows: Vec<(&str, i64, i64)> = order.iter().map(|name| (*name, by[name].0, by[name].1)).collect();
    rows.sort_by_key(|row| std::cmp::Reverse(row.2));
    rows.into_iter()
        .take(n)
        .map(|(name, count, ms)| format!("{name} {count} \u{d7} {}", seconds(ms / count.max(1))))
        .collect()
}
