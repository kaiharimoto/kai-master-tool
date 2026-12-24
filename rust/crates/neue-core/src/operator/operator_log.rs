//! `core/operator/OperatorLog.kt`: what is written down of the operator: each call, when it was last alive, and the knocks
//! its door refused.
//!
//! Parity lane: `operator-log`.

use super::operator_tools;
use crate::ai::{distinct, take, units};
use crate::json::{self, Element, Object};
use crate::kotlin;
use crate::kotlinx::{self, Config};
use crate::kotlinx_class;

kotlinx_class! {
    /// `OperatorCall`: one call at the door, a line of the log. Never the token.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct OperatorCall {
        /// When.
        "at" => pub at: i64,
        /// `here` or `tunnel`.
        "door" => pub door: String,
        /// From where.
        "address" => pub address: String,
        /// The method, or the tool.
        "tool" => pub tool: String,
        /// Its input, short.
        "input" => pub input: String = String::new(),
        /// Whether it was answered.
        "ok" => pub ok: bool = true,
        /// How long it took.
        "ms" => pub ms: i64 = 0,
        /// The client's name and version.
        "client" => pub client: String = String::new(),
        /// Why it failed.
        "why" => pub why: String = String::new(),
        /// The refusal's code.
        "code" => pub code: String = String::new(),
        /// The messages read since the operate call before it.
        "because" => pub because: Vec<i64> = Vec::new(),
        /// The crews, campaigns and studies a read covered.
        "reads" => pub reads: Vec<String> = Vec::new(),
        /// An operate call's reach, its word.
        "reach" => pub reach: String = String::new(),
    }
}

impl OperatorCall {
    /// `OperatorCall(at, door, address, tool)`.
    #[must_use]
    pub fn new(at: i64, door: &str, address: &str, tool: &str) -> Self {
        Self {
            at,
            door: door.to_string(),
            address: address.to_string(),
            tool: tool.to_string(),
            input: String::new(),
            ok: true,
            ms: 0,
            client: String::new(),
            why: String::new(),
            code: String::new(),
            because: Vec::new(),
            reads: Vec::new(),
            reach: String::new(),
        }
    }
}

/// `OperatorLog.FOLDER`.
pub const FOLDER: &str = "operator";
/// `OperatorLog.FILE`.
pub const FILE: &str = "log.jsonl";
/// `OperatorLog.LIMIT`: past this many bytes the log is rolled to `log.1.jsonl`.
pub const LIMIT: i64 = 2 * 1024 * 1024;
const INPUT: usize = 200;
const NOTE: usize = 600;

const JSON: Config = Config { ignore_unknown_keys: true, explicit_nulls: false, ..Config::DEFAULT };
/// `Json { ignoreUnknownKeys = true }`.
pub(super) const LENIENT: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };
const WHOLE: Config = Config { ignore_unknown_keys: true, encode_defaults: true, ..Config::DEFAULT };

/// The lines of a file, each read on its own: one that does not read is passed over.
pub(super) fn read_lines<T: kotlinx::Typed>(text: &str, config: &Config) -> Vec<T> {
    let lines = kotlin::lines(text).into_iter().filter(|l| !kotlin::is_blank(l));
    lines.filter_map(|l| kotlinx::decode(l, config).ok()).collect()
}

/// `OperatorLog.line(call)`. A call holds no float, so it always writes.
#[must_use]
pub fn line(call: &OperatorCall) -> String {
    kotlinx::encode(call, &JSON).unwrap_or_default()
}

/// `OperatorLog.read(text)`.
#[must_use]
pub fn read(text: &str) -> Vec<OperatorCall> {
    read_lines(text, &JSON)
}

/// `OperatorLog.newest(text, n)`: the newest calls, newest first.
#[must_use]
pub fn newest(text: &str, n: usize) -> Vec<OperatorCall> {
    let mut all = read(text);
    let mut last = all.split_off(all.len().saturating_sub(n));
    last.reverse();
    last
}

/// `JsonElement?.toString()`.
fn said(e: Option<&Element>) -> String {
    e.map_or_else(|| "null".to_string(), json::to_text)
}

/// `(e as? JsonPrimitive)?.content.orEmpty()`.
fn content(input: &Object, key: &str) -> String {
    input.get(key).and_then(Element::content).unwrap_or_default().to_string()
}

/// `OperatorLog.short(input)`: each value cut, a long text counted and never kept whole.
#[must_use]
pub fn short(input: &Object) -> String {
    let each = input.entries().map(|(k, v)| {
        let text = v.content().map_or_else(|| json::to_text(v), str::to_string);
        let n = kotlin::length(&text);
        if n > 80 { format!("{k}: {n} characters") } else { format!("{k}: {text}") }
    });
    take(&each.collect::<Vec<_>>().join(", "), INPUT)
}

/// `OperatorLog.inputFor(tool, input)`: what the log keeps of a tool's input: a note whole, what an operate call named, else
/// [`short`].
#[must_use]
pub fn input_for(tool: &str, input: &Object) -> String {
    match tool {
        operator_tools::NOTE => format!("text: {}", take(&content(input, "text"), NOTE)),
        // What Claude said to Ai is kept as a note is, so kai reads the turns between them.
        operator_tools::AI_SAY => format!("words: {}", take(&content(input, "words"), NOTE)),
        operator_tools::SET_PREFS => format!("patch: {}", take(&said(input.get("patch")), NOTE)),
        operator_tools::AI_TOOL => {
            format!("tool: {}, input: {}", content(input, "tool"), take(&said(input.get("input")), INPUT))
        }
        _ => short(input),
    }
}

kotlinx_class! {
    /// `OperatorAlive`: `operator/alive.json`, which an update's check reads after an install.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct OperatorAlive {
        /// The version that started.
        "version" => pub version: String,
        /// When this launch began.
        "at" => pub at: i64,
        /// The server's port.
        "port" => pub port: i32 = 0,
        /// When the server opened at this launch, 0 until it has.
        "serverAt" => pub server_at: i64 = 0,
    }
}

impl OperatorAlive {
    /// `encode(a)`: compact with every default, as the scripts' `findstr` and `grep` look for it.
    #[must_use]
    pub fn encode(&self) -> String {
        kotlinx::encode(self, &WHOLE).unwrap_or_default()
    }

    /// `decode(text)`.
    #[must_use]
    pub fn decode(text: &str) -> Option<Self> {
        kotlinx::decode(text, &WHOLE).ok()
    }
}

kotlinx_class! {
    /// `OperatorRefusal`: the knocks refused from one address in one minute.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct OperatorRefusal {
        /// The minute, at its start.
        "minute" => pub minute: i64,
        /// Which door.
        "door" => pub door: String,
        /// From where.
        "address" => pub address: String,
        /// How many.
        "count" => pub count: i32,
        /// The last reason given that minute.
        "why" => pub why: String = String::new(),
    }
}

impl OperatorRefusal {
    fn key(&self) -> String {
        format!("{} {} {}", self.minute, self.door, self.address)
    }

    /// `RefusalTally.line(r)`.
    #[must_use]
    pub fn line(&self) -> String {
        kotlinx::encode(self, &LENIENT).unwrap_or_default()
    }

    /// `RefusalTally.read(text)`.
    #[must_use]
    pub fn read(text: &str) -> Vec<Self> {
        read_lines(text, &LENIENT)
    }
}

/// `RefusalTally`: refusals gathered a minute at a time, so a stranger's knocking never floods a log.
#[derive(Debug, Clone, Default)]
pub struct RefusalTally {
    rows: Vec<(String, OperatorRefusal)>,
}

/// `now - now % 60_000`.
fn minute(now: i64) -> i64 {
    now - now % 60_000
}

impl RefusalTally {
    /// `MAX`: rows a minute at most.
    pub const MAX: usize = 4096;

    /// `add(now, door, address, why)`: one refusal; the rows of the minutes before it, to be written.
    pub fn add(&mut self, now: i64, door: &str, address: &str, why: &str) -> Vec<OperatorRefusal> {
        let done = self.due(now);
        let row = OperatorRefusal {
            minute: minute(now),
            door: door.to_string(),
            address: address.to_string(),
            count: 1,
            why: why.to_string(),
        };
        let key = row.key();
        match self.rows.iter_mut().find(|(k, _)| *k == key) {
            Some((_, old)) => *old = OperatorRefusal { count: old.count.wrapping_add(1), ..row },
            None => {
                if self.rows.len() < Self::MAX {
                    self.rows.push((key, row));
                }
            }
        }
        done
    }

    /// `due(now)`: the rows of the minutes before `now`'s, taken out.
    pub fn due(&mut self, now: i64) -> Vec<OperatorRefusal> {
        let minute = minute(now);
        self.rows.extract_if(.., |(_, r)| r.minute < minute).map(|(_, r)| r).collect()
    }

    /// `all()`: every row, taken out.
    pub fn all(&mut self) -> Vec<OperatorRefusal> {
        std::mem::take(&mut self.rows).into_iter().map(|(_, r)| r).collect()
    }
}

/// `toSet()` then `joinToString()`, as refusals name what they are about.
pub(super) fn listed(names: &[String]) -> String {
    distinct(names.iter().cloned()).join(", ")
}

/// `text.substring(from, to)` by UTF-16 units.
pub(super) fn cut(text: &str, from: usize, to: usize) -> String {
    crate::ai::text_of(units(text).get(from..to).unwrap_or_default())
}
