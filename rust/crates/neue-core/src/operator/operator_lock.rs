//! `core/operator/OperatorLock.kt`: the target lock. Nothing is done because Ai asked: from the moment a message of Ai's is
//! posted until Claude first reads it, everything the operator could do that Ai could have asked for is refused, whatever the
//! message names. Reads and what only narrows stay open. An unread message holds an update or a restart two hours at most.
//!
//! Parity lane: `operator-lock`.

use std::collections::BTreeMap;

use super::operator_inbox::{self, AI_REPLY, AI_TURN, AI_TURN_END, InboxMessage};
use super::operator_log::{LENIENT, OperatorCall, listed};
use super::{operator_codes, operator_tools};
use crate::ai::lab::lab_desk;
use crate::ai::tool_spec;
use crate::ai::tool_tiers::{self, ToolTier};
use crate::ai::web::one_line;
use crate::ai::{ai_tools, distinct};
use crate::input::desk_shortcuts::DeskAction;
use crate::json::{Element, Object};
use crate::kotlin;
use crate::kotlinx::{self, Map};

/// `UNREAD_MS`: the longest an unread message holds an update or a restart.
pub const UNREAD_MS: i64 = 2 * 60 * 60_000;

/// `Reach`: how a call stands under the lock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// Not an exception and no change.
    Open,
    /// Only narrows what runs.
    Narrowing,
    /// A change as kai.
    Changing,
    /// An exception on a crew or a campaign.
    Targeted,
    /// An exception on everything.
    Always,
    /// Kai's unattended update and restart.
    Unattended,
}

impl Reach {
    /// Every one, in order.
    pub const ENTRIES: [Self; 6] =
        [Self::Open, Self::Narrowing, Self::Changing, Self::Targeted, Self::Always, Self::Unattended];

    /// `name`, as the log keeps it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Open => "OPEN",
            Self::Narrowing => "NARROWING",
            Self::Changing => "CHANGING",
            Self::Targeted => "TARGETED",
            Self::Always => "ALWAYS",
            Self::Unattended => "UNATTENDED",
        }
    }
}

/// When each message was first read, by [`key`].
pub type Reads = BTreeMap<String, i64>;

/// `targets(m)`: what an Ai message is about, as code stamped it, its deck with it.
#[must_use]
pub fn targets(m: &InboxMessage) -> Vec<String> {
    if !m.is_ai() {
        return Vec::new();
    }
    let deck = (!m.deck.is_empty()).then(|| format!("deck:{}", m.deck));
    distinct(m.about.iter().cloned().chain(deck))
}

/// `light(m)`: Ai's answer to Claude's own turn in a thread Claude opened, from a root that read nothing outside. A word for
/// the log: it holds as any other does.
#[must_use]
pub fn light(m: &InboxMessage) -> bool {
    m.kind == AI_REPLY && m.reply_to > 0 && m.taint.is_empty() && m.opened
}

/// `released(turn, messages, delivered)`: whether a turn's hold is let go: its answer, or code's word that none came, was read.
#[must_use]
pub fn released(turn: &InboxMessage, messages: &[InboxMessage], delivered: &Reads) -> bool {
    let turn_key = operator_inbox::turn_key(turn.source(), turn.reply_to);
    messages.iter().any(|r| {
        let answers = r.kind == AI_REPLY && r.reply_to == turn.reply_to && r.source() == turn.source();
        let ends = (r.kind == AI_TURN_END || !r.is_ai()) && r.about.contains(&turn_key);
        r.id > turn.id && delivered.contains_key(&key(r)) && (answers || ends)
    })
}

/// Whether an unread message of `at` holds a call of `reach`.
fn unread_holds(at: i64, now: i64, reach: Reach) -> bool {
    match reach {
        Reach::Open | Reach::Narrowing => false,
        Reach::Unattended => now.wrapping_sub(at) < UNREAD_MS,
        Reach::Changing | Reach::Targeted | Reach::Always => true,
    }
}

/// `holds(m, deliveredAt, now, reach)`: whether a message holds a call. A turn's hold is let go by what answers it, never by
/// its own read ([`released`]); a turn's end holds nothing.
#[must_use]
pub fn holds(m: &InboxMessage, delivered_at: Option<i64>, now: i64, reach: Reach) -> bool {
    let unread = m.kind == AI_TURN || delivered_at.is_none();
    m.is_ai() && m.kind != AI_TURN_END && unread && unread_holds(m.at, now, reach)
}

/// `reach(tool, op, personOnly, confirm, changes)`.
#[must_use]
pub fn reach(tool: &str, op: Option<&str>, person_only: bool, confirm: bool, changes: bool) -> Reach {
    let changing = if changes { Reach::Changing } else { Reach::Open };
    match tool {
        operator_tools::UPDATE if !confirm => Reach::Open,
        operator_tools::UPDATE | operator_tools::RESTART => Reach::Unattended,
        operator_tools::ACTION if person_only => Reach::Always,
        operator_tools::ACTION | operator_tools::AI_TOOL | operator_tools::SET_PREFS => changing,
        operator_tools::NOTE => Reach::Narrowing,
        // The harness lab: its reads are open, a stop narrows, and making, starting, judging or deciding is a change.
        operator_tools::LAB if op == Some(lab_desk::STOP) => Reach::Narrowing,
        operator_tools::LAB if lab_desk::reads(op) => Reach::Open,
        // A deck's goals: read, or changed.
        operator_tools::GOAL if op == Some("read") => Reach::Open,
        operator_tools::LAB | operator_tools::GOAL => Reach::Changing,
        // A campaign: a pause narrows and its parts are a read; one begun, gone on with, marked or ended for good is an exception.
        operator_tools::CAMPAIGN => match op {
            Some("start") => Reach::Always,
            Some("pause") => Reach::Narrowing,
            Some("parts") => Reach::Open,
            _ => Reach::Targeted,
        },
        operator_tools::CREW => match op {
            Some("start") => Reach::Always,
            Some("keep" | "answer" | "resume" | "open" | "say") => Reach::Targeted,
            _ => Reach::Narrowing,
        },
        _ => Reach::Open,
    }
}

/// `aiToolChanges(tool, input)`: whether one of Ai's tools is held as a change: all but a plain read, and a tool this build
/// does not know.
#[must_use]
pub fn ai_tool_changes(tool: &str, input: &Object) -> bool {
    let Some(spec) = ai_tools::named(tool) else { return true };
    let named = |names: &[String]| names.iter().any(|n| n == tool);
    !named(ai_tools::read_only())
        || named(&tool_tiers::conversation())
        || tool_tiers::tiers_of(spec, Some(input)) != [ToolTier::Read]
}

/// `reachOf(tool, input)`: how a call stands, from its tool and its arguments alone.
#[must_use]
pub fn reach_of(tool: &str, input: &Object) -> Reach {
    let trimmed = |key: &str| tool_spec::string(input, key).map(kotlin::trim);
    let is = |name: &str| tool == name;
    let action = trimmed("action").filter(|_| is(operator_tools::ACTION)).and_then(action_named);
    let changes = match tool {
        operator_tools::ACTION => action_changes(action),
        operator_tools::AI_TOOL => {
            let none = Object::default();
            let given = input.get("input").and_then(Element::as_object).unwrap_or(&none);
            tool_spec::string(input, "page_of").is_none() && ai_tool_changes(trimmed("tool").unwrap_or_default(), given)
        }
        operator_tools::SET_PREFS => prefs_change(input.get("patch").and_then(Element::as_object)),
        _ => false,
    };
    reach(
        tool,
        trimmed("op"),
        action.is_some_and(|a| DeskAction::person_only().contains(&a)),
        is(operator_tools::UPDATE) && tool_spec::bool(input, "confirm") == Some(true),
        changes,
    )
}

/// The action of a name, in any letter case.
fn action_named(name: &str) -> Option<DeskAction> {
    let name = kotlin::uppercase(name);
    DeskAction::ENTRIES.iter().copied().find(|a| a.name() == name)
}

/// `acts(reach)`: whether the lock can hold a call of this reach.
#[must_use]
pub fn acts(reach: Reach) -> bool {
    !matches!(reach, Reach::Open | Reach::Narrowing)
}

/// `LOOKS`: the actions that only look or move the view. Every other is a change, one added later among them.
pub const LOOKS: &[DeskAction] = &[
    DeskAction::Palette,
    DeskAction::Help,
    DeskAction::Dismiss,
    DeskAction::GoDecks,
    DeskAction::GoBuilder,
    DeskAction::GoSiding,
    DeskAction::GoFormat,
    DeskAction::GoPrep,
    DeskAction::GoSettings,
    DeskAction::GoPresent,
    DeskAction::GoDuel,
    DeskAction::GoWorld,
    DeskAction::GoShootout,
    DeskAction::GoMapper,
    DeskAction::FocusSearch,
    DeskAction::PoolPrevious,
    DeskAction::PoolNext,
    DeskAction::ViewSelected,
    DeskAction::ToggleInspector,
    DeskAction::TogglePool,
    DeskAction::ToggleFilters,
    DeskAction::Issues,
    DeskAction::ZoomIn,
    DeskAction::ZoomOut,
    DeskAction::ZoomReset,
    DeskAction::Zen,
    DeskAction::Immersive,
    DeskAction::SelectLeft,
    DeskAction::SelectRight,
    DeskAction::AdvancedSearch,
    DeskAction::AiPanel,
    DeskAction::PresentZoomIn,
    DeskAction::PresentZoomOut,
    DeskAction::PresentZoomFit,
    DeskAction::DuelFocusUp,
    DeskAction::DuelFocusDown,
    DeskAction::DuelFocusLeft,
    DeskAction::DuelFocusRight,
    DeskAction::DuelFocusRowStart,
    DeskAction::DuelFocusRowEnd,
    DeskAction::DuelCoordinates,
    DeskAction::ReplayBack,
    DeskAction::ReplayForward,
    DeskAction::ReplayBackPhase,
    DeskAction::ReplayForwardPhase,
    DeskAction::ReplayBackTurn,
    DeskAction::ReplayForwardTurn,
    DeskAction::ReplayStart,
    DeskAction::ReplayEnd,
    DeskAction::ShootoutResults,
    DeskAction::MapperLibrary,
    DeskAction::MapperStarters,
];

/// `actionChanges(action)`: anything not in [`LOOKS`], and a name this build does not know.
#[must_use]
pub fn action_changes(action: Option<DeskAction>) -> bool {
    action.is_none_or(|a| !LOOKS.contains(&a))
}

/// `(e as? JsonPrimitive)?.booleanOrNull`.
pub(super) fn boolean(e: &Element) -> Option<bool> {
    let Element::Primitive { content, .. } = e else { return None };
    [true, false].into_iter().find(|b| kotlin::equals_ignore_case(content, &b.to_string()))
}

/// The only key of `object` is `key`.
fn only<'a>(object: &'a Object, key: &str) -> Option<&'a Element> {
    if object.keys().eq([key]) { object.get(key) } else { None }
}

/// `prefsChange(patch)`: anything but turning the operator off, alone.
#[must_use]
pub fn prefs_change(patch: Option<&Object>) -> bool {
    let on = patch.and_then(|p| only(p, "operator")).and_then(Element::as_object).and_then(|o| only(o, "on"));
    // The word "false" in quotes turns nothing off: it is refused as any patch of the switch is.
    let bare = |e: &&Element| matches!(e, Element::Primitive { is_string: false, .. });
    on.filter(bare).and_then(boolean) != Some(false)
}

/// `Refusal`: a code and its words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    /// One of [`operator_codes::ALL`].
    pub code: &'static str,
    /// Why.
    pub words: String,
}

impl Refusal {
    /// `said`.
    #[must_use]
    pub fn said(&self) -> String {
        operator_codes::say(self.code, &self.words)
    }

    fn lock(words: String) -> Self {
        Self { code: operator_codes::LOCK, words }
    }
}

fn or_else(named: String, other: &str) -> String {
    if named.is_empty() { other.to_string() } else { named }
}

/// `refusal(reach, messages, delivered, now)`: why a call is refused, by the first message that holds it, or none.
#[must_use]
pub fn refusal(reach: Reach, messages: &[InboxMessage], delivered: &Reads, now: i64) -> Option<Refusal> {
    let hit = messages.iter().find(|m| {
        if m.kind == AI_TURN {
            return unread_holds(m.at, now, reach) && !released(m, messages, delivered);
        }
        holds(m, delivered.get(&key(m)).copied(), now, reach)
    })?;
    let named = |text: &str| {
        if kotlin::is_blank(text) { one_line::joined(text) } else { one_line::called(text, one_line::MAX) }
    };
    let (id, source) = (hit.id, named(hit.source()));
    if hit.kind == AI_TURN {
        return Some(Refusal::lock(format!(
            "This waits: your turn in conversation {source} is with Ai (its hold, #{id}). Its answer — or the app's notice that none came — comes to your inbox: read it (desk_wait, desk_inbox), and this opens as that answer allows. Reads, stop, hold, undo, notes and turning this server off stay open."
        )));
    }
    let about = or_else(targets(hit).iter().map(|t| named(t)).collect::<Vec<_>>().join(", "), "its conversation");
    let what = match reach {
        Reach::Changing => "Changes as the owner wait",
        Reach::Unattended => "An update or a restart waits",
        _ => "This waits",
    };
    let before = id.wrapping_sub(1);
    let tail = "What Ai asks is never done because Ai asked. Reads, stop, hold, undo, notes and turning this server off stay open.";
    let how = if reach == Reach::Unattended {
        let left = hit.at.wrapping_add(UNREAD_MS).wrapping_sub(now).wrapping_add(59_999) / 60_000;
        format!(
            "Read it first (desk_inbox with after: {before}); unread, it holds an update or a restart for at most {} minutes from its posting, {left} minutes from now.",
            UNREAD_MS / 60_000
        )
    } else {
        format!(
            "Read it first (desk_inbox with after: {before}): unread, it holds this without end; once read, it opens."
        )
    };
    Some(Refusal::lock(format!(
        "{what}: Ai's message #{id} (from {source}, about {about}) has not been read. {how} {tail}"
    )))
}

/// `HANDOVER_CHARS`: the most of messages' words one refusal hands over.
pub const HANDOVER_CHARS: usize = 10_000;

/// `unread(messages, delivered)`: Ai's messages no reader has read, oldest first.
#[must_use]
pub fn unread(messages: &[InboxMessage], delivered: &Reads) -> Vec<InboxMessage> {
    let mut out: Vec<InboxMessage> =
        messages.iter().filter(|m| m.is_ai() && !delivered.contains_key(&key(m))).cloned().collect();
    out.sort_by_key(|m| m.id);
    out
}

/// `handOver(unread, cap)`: which of them one refusal hands over: as many as fit, and always the first.
#[must_use]
pub fn hand_over(unread: &[InboxMessage], cap: usize) -> &[InboxMessage] {
    let mut size = 0;
    let fits = unread.iter().enumerate().take_while(|(i, m)| {
        size += kotlin::length(&operator_inbox::words(m));
        *i == 0 || size <= cap
    });
    let n = fits.count();
    &unread[..n]
}

/// `handedOver(after, given, left)`: the refusal of a call that handed messages over: the call was not made, for it was asked
/// before they were read. The code's own words come first and run past what the log keeps of a refusal, so none of Ai's does.
#[must_use]
pub fn handed_over(after: Option<&Refusal>, given: &[InboxMessage], left: usize) -> Refusal {
    let ids = given.iter().map(|m| format!("#{}", m.id)).collect::<Vec<_>>().join(", ");
    let what = if given.len() == 1 { "message" } else { "messages" };
    let now = after.map_or_else(
        || "Now that you have read it, nothing holds a call like this: make it again if you still mean to.".to_string(),
        |r| format!("Now: {}", r.words),
    );
    let more = if left > 0 {
        format!(" {left} more of Ai's messages are unread: the next call held by them hands them over, or desk_inbox.")
    } else {
        String::new()
    };
    let each = given.iter().map(operator_inbox::words).collect::<Vec<_>>().join("\n\n");
    let words = format!(
        "This call was not made: it was asked before you had read Ai's {what} {ids}, which this refusal now hands you below — kept as your read, as desk_inbox keeps one, so your tool list need not have desk_inbox. {now}{more}\n\n{each}"
    );
    Refusal::lock(kotlin::trim_end(&words).to_string())
}

/// `keepNeedsRead(targets, messages, delivered, calls)`: once Claude read a message of Ai's, a Keep needs Claude's own read of
/// what it keeps, logged after it.
#[must_use]
pub fn keep_needs_read(
    targets: &[String],
    messages: &[InboxMessage],
    delivered: &Reads,
    calls: &[OperatorCall],
) -> Option<Refusal> {
    let read = messages
        .iter()
        .filter(|m| operator_inbox::from_ai(m))
        .filter_map(|m| delivered.get(&key(m)).map(|at| (m, *at)));
    let (m, read) = crate::ai::first_max(read, |(_, at)| *at)?;
    if read_after(targets, read, calls) {
        return None;
    }
    let what = or_else(listed(targets), "it");
    Some(Refusal::lock(format!(
        "You read Ai's message #{} before this Keep: Keep {what} after reading it yourself, after the message (desk_runs with its id, or desk_read of its log). A Keep is never taken on Ai's word for what a write holds.",
        m.id
    )))
}

/// Whether one of `calls` made after `since` read any of `targets`.
pub(super) fn read_after(targets: &[String], since: i64, calls: &[OperatorCall]) -> bool {
    calls.iter().any(|c| c.ok && c.at > since && c.reads.iter().any(|r| targets.contains(r)))
}

/// `readTargets(tool, id, path)`: what a read of Claude's covers, by code. A path that climbs or starts at a root covers
/// nothing.
#[must_use]
pub fn read_targets(tool: &str, id: Option<&str>, path: Option<&str>) -> Vec<String> {
    match tool {
        operator_tools::RUNS => {
            let id = kotlin::trim(id.unwrap_or_default());
            let plain = !id.is_empty() && operator_inbox::one(id) == id && !id.contains(['/', '\\']);
            if plain { ["crew", "campaign", "study"].map(|k| format!("{k}:{id}")).to_vec() } else { Vec::new() }
        }
        operator_tools::READ => {
            let raw = kotlin::trim(path.unwrap_or_default()).replace('\\', "/");
            // A drive: one unit and a colon. A character of two units is no drive in Kotlin either.
            let drive = raw.chars().next().is_some_and(|c| c.len_utf16() == 1 && raw[c.len_utf8()..].starts_with(':'));
            if drive || raw.starts_with(['/', '~']) || raw.split('/').any(|s| s == "..") {
                return Vec::new();
            }
            let parts: Vec<&str> = raw.split('/').filter(|s| !s.is_empty() && *s != ".").collect();
            match parts[..] {
                ["ai", "crews", id, ..] => vec![format!("crew:{id}")],
                ["ai", "swarm", id, ..] => vec![format!("campaign:{id}")],
                _ => Vec::new(),
            }
        }
        _ => Vec::new(),
    }
}

/// `OperatorDeliveries`: when each message of Ai's was first read by any reader: what ends the lock's hold.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct OperatorDeliveries {
    first: Reads,
}

/// `OperatorDeliveries.FILE`.
pub const DELIVERED: &str = "delivered.json";

/// `OperatorDeliveries.key(m)`: its id and its time, so an inbox begun again never finds an old message's read.
#[must_use]
pub fn key(m: &InboxMessage) -> String {
    format!("{}@{}", m.id, m.at)
}

impl OperatorDeliveries {
    /// `OperatorDeliveries(initial)`.
    #[must_use]
    pub fn new(initial: Reads) -> Self {
        Self { first: initial }
    }

    /// `all`.
    #[must_use]
    pub fn all(&self) -> &Reads {
        &self.first
    }

    /// `read(messages, now)`: each one's first read kept; true when any was new.
    pub fn read(&mut self, messages: &[InboxMessage], now: i64) -> bool {
        let before = self.first.len();
        for m in messages {
            self.first.entry(key(m)).or_insert(now);
        }
        self.first.len() != before
    }

    /// `retain(kept)`: a record goes with its message, never before it; true when any went.
    pub fn retain(&mut self, kept: &[InboxMessage]) -> bool {
        let before = self.first.len();
        let keys: Vec<String> = kept.iter().map(key).collect();
        self.first.retain(|k, _| keys.contains(k));
        self.first.len() != before
    }

    /// `decode(text, messages)`: the file's reads; none when it is there and does not read, which reads every message as
    /// unread. A key of an id alone, as an older build wrote it, is matched to the message of that id posted before the read.
    #[must_use]
    pub fn decode(text: Option<&str>, messages: &[InboxMessage]) -> Option<Reads> {
        let Some(text) = text else { return Some(Reads::new()) };
        let raw = kotlinx::decode::<Map<String, i64>>(text, &LENIENT).ok()?;
        let matched = raw.0.into_iter().filter_map(|(k, at)| {
            if k.contains('@') {
                return Some((k, at));
            }
            let id = kotlin::to_long_or_null(&k)?;
            messages.iter().find(|m| m.id == id && m.at <= at).map(|m| (key(m), at))
        });
        Some(matched.collect())
    }

    /// `encode(d)`. Kotlin writes them in its hash table's order, which no reader looks at; here they go by their keys.
    #[must_use]
    pub fn encode(d: &Reads) -> String {
        let map = Map(d.iter().map(|(k, v)| (k.clone(), *v)).collect());
        kotlinx::encode(&map, &LENIENT).unwrap_or_default()
    }
}

/// `OperatorBecause`: the messages read since Claude's last operate call, written by code into that call's line.
#[derive(Debug, Clone, Default)]
pub struct OperatorBecause {
    since: Vec<i64>,
}

impl OperatorBecause {
    /// `MAX`.
    pub const MAX: usize = 100;

    /// `read(ids)`.
    pub fn read(&mut self, ids: &[i64]) {
        self.since = distinct(self.since.iter().chain(ids).copied());
        self.since.drain(..self.since.len().saturating_sub(Self::MAX));
    }

    /// `take()`: the ids read since, taken.
    pub fn take(&mut self) -> Vec<i64> {
        std::mem::take(&mut self.since)
    }
}
