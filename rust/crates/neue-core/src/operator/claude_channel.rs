//! `core/operator/ClaudeChannel.kt`: the governor of Ai's messages to Claude, judged on the messages the inbox keeps, so a
//! restart reads the same counts; and a conversation's thread, read off its turns by code. A thread goes on for as long as
//! something kept rises, and stops after [`NO_CHANGE`] steps that moved nothing; how many turns it has had is no limit.
//!
//! Parity lane: `operator-channel`.

use super::operator_codes;
use super::operator_inbox::{AI_TURN_END, InboxMessage, NOTICE, from_ai};
use crate::ai::chat::{ChatTurn, Role};
use crate::ai::operator_words::BY;
use crate::ai::tool_tiers::{self, ToolTier};
use crate::ai::{ai_tools, long_to_double};
use crate::kotlin::{double_to_string, to_long_or_null};

/// `ChannelAsk`: what the governor is asked about a message of Ai's, every number worked out by code.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelAsk {
    /// The conversation that speaks.
    pub source: String,
    /// Its thread ([`thread`]).
    pub thread: String,
    /// Claude's turns in that thread.
    pub claude_turns: i32,
    /// The changes kept in the conversation now.
    pub changes: i64,
    /// Tokens Ai's runs used in the last day.
    pub spent_today: i64,
    /// And in the six days before it.
    pub spent_before: i64,
    /// Whether what they used could be read.
    pub spend_known: bool,
}

impl ChannelAsk {
    /// `ChannelAsk(source, thread)`.
    #[must_use]
    pub fn new(source: &str, thread: &str) -> Self {
        Self {
            source: source.to_string(),
            thread: thread.to_string(),
            claude_turns: 0,
            changes: 0,
            spent_today: 0,
            spent_before: 0,
            spend_known: true,
        }
    }
}

/// `ChannelVerdict`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChannelVerdict {
    /// Let through.
    pub ok: bool,
    /// At which hop.
    pub hop: i32,
    /// The refusal's code.
    pub code: String,
    /// Why, said with its code.
    pub why: String,
    /// The first refusal of its kind this hour: a notice is put up.
    pub notify: bool,
    /// What that notice is about.
    pub about: Vec<String>,
    /// The channel is paused: the app puts up a note for kai.
    pub pause: bool,
}

/// `PER_DAY`: messages a day from all of Ai.
pub const PER_DAY: usize = 40;
/// `PER_SOURCE_HOUR`: messages an hour from one conversation.
pub const PER_SOURCE_HOUR: usize = 6;
/// `NO_CHANGE`: the steps of a thread that may move nothing: a message of Ai's, or a turn of Claude's that brought no answer.
pub const NO_CHANGE: usize = 3;
/// `SPIKE`.
pub const SPIKE: f64 = 2.0;
/// `SPIKE_FLOOR`.
pub const SPIKE_FLOOR: i64 = 100_000;
/// `DAY_CEILING`: the most tokens a day may use before Ai's messages pause.
pub const DAY_CEILING: i64 = 100_000_000;
/// `HOUR_MS`.
pub const HOUR_MS: i64 = 3_600_000;
/// `DAY_MS`.
pub const DAY_MS: i64 = 24 * HOUR_MS;
/// `PAUSED`: what a paused channel's notice is about.
pub const PAUSED: &str = "channel:paused";

/// `ChannelGovernor.judge(ask, kept, now)`.
#[must_use]
pub fn judge(ask: &ChannelAsk, kept: &[InboxMessage], now: i64) -> ChannelVerdict {
    let within = |m: &InboxMessage, ms: i64| now.wrapping_sub(m.at) < ms;
    let no = |why: &str, about: &[&str], pause: bool| ChannelVerdict {
        code: operator_codes::GOVERNOR.to_string(),
        why: operator_codes::say(operator_codes::GOVERNOR, why),
        notify: !kept.iter().any(|m| m.kind == NOTICE && m.about == about && within(m, HOUR_MS)),
        about: about.iter().map(ToString::to_string).collect(),
        pause,
        ..ChannelVerdict::default()
    };
    // Ai's own messages: a turn's hold is the app's, and never counted against Ai.
    let ai: Vec<&InboxMessage> = kept.iter().filter(|m| from_ai(m)).collect();
    let from = format!("conversation:{}", ask.source);
    let today = ask.spent_today;
    if !ask.spend_known {
        let why = "Ai's messages to Claude are paused: what Ai's runs spent today could not be read, and an unmeasured day is never let through. They open again by themselves once it can be read.";
        return no(why, &[PAUSED], true);
    }
    if today >= DAY_CEILING {
        let why = format!(
            "Ai's messages to Claude are paused: the last day's use ({today} tokens) is past the most a day ({DAY_CEILING}), whatever the days before were. They open again by themselves as it passes."
        );
        return no(&why, &[PAUSED], true);
    }
    if spike(today, ask.spent_before) {
        let why = format!(
            "Ai's messages to Claude are paused: the last day's use ({today} tokens) is over {} times the daily average of the six days before ({}). They open again by themselves as it passes.",
            double_to_string(SPIKE),
            ask.spent_before / 6
        );
        return no(&why, &[PAUSED], true);
    }
    if ai.iter().filter(|m| within(m, DAY_MS)).count() >= PER_DAY {
        let why = format!("A message from {from} was not sent: Ai has sent {PER_DAY} in the last day, the most a day.");
        return no(&why, &["channel:day"], false);
    }
    if ai.iter().filter(|m| m.source() == ask.source && within(m, HOUR_MS)).count() >= PER_SOURCE_HOUR {
        let why = format!(
            "A message from {from} was not sent: it has sent {PER_SOURCE_HOUR} in the last hour, the most an hour."
        );
        return no(&why, &["channel:hour", &from], false);
    }
    let thread: Vec<&InboxMessage> = ai.into_iter().filter(|m| m.thread == ask.thread).collect();
    let sent = i32::try_from(thread.len()).unwrap_or(i32::MAX);
    let hop = sent.wrapping_add(ask.claude_turns).wrapping_add(1);
    if stands_still(ask, kept) {
        let why = format!(
            "A message from {from} was not sent: the last {NO_CHANGE} exchanges of its thread moved nothing, since no more is kept there than before them. The next goes once more is, or when the person speaks in that conversation."
        );
        return no(&why, &["channel:no-change", &from], false);
    }
    ChannelVerdict { ok: true, hop, ..ChannelVerdict::default() }
}

/// Whether the thread `ask` speaks in stands still: its last [`NO_CHANGE`] steps each left no more kept in the conversation than the
/// most there had been before it, and no more is now. The most, and not what was kept just then: a write kept, undone and kept
/// again moves nothing. What was there before its first step is not known, so whatever that one left counts for it.
fn stands_still(ask: &ChannelAsk, kept: &[InboxMessage]) -> bool {
    let began = ask.thread.rsplit_once('@').and_then(|(_, at)| to_long_or_null(at)).unwrap_or(0);
    let unanswered = |m: &InboxMessage| m.kind == AI_TURN_END && m.source() == ask.source && m.reply_to >= began;
    let (mut most, mut still) = (0, 0);
    for m in kept.iter().filter(|m| (from_ai(m) && m.thread == ask.thread) || unanswered(m)) {
        still = if m.changes > most { 0 } else { still + 1 };
        most = most.max(m.changes);
    }
    still >= NO_CHANGE && ask.changes <= most
}

/// Why Claude says nothing more to a crew at work, or none: when it spoke there before is `said`, and when something moved in it (a
/// task began or ended, something was written) is `moved`. Three notes that nothing followed are enough.
#[must_use]
pub fn may_note(said: &[i64], moved: &[i64]) -> Option<String> {
    let first = said.len().checked_sub(NO_CHANGE).and_then(|at| said.get(at))?;
    if moved.iter().any(|at| at > first) {
        return None;
    }
    let why = format!(
        "Not said: nothing began, ended or was written in this crew since the first of your last {NO_CHANGE} notes to it. The next goes once something has."
    );
    Some(operator_codes::say(operator_codes::GOVERNOR, &why))
}

/// `ChannelGovernor.mayTurn(ask, kept, now)`: whether Claude may take a turn: only when Ai's answer to it could still arrive.
/// It never puts a notice up.
#[must_use]
pub fn may_turn(ask: &ChannelAsk, kept: &[InboxMessage], now: i64) -> ChannelVerdict {
    let ask = ChannelAsk { claude_turns: ask.claude_turns.wrapping_add(1), ..ask.clone() };
    ChannelVerdict { notify: false, ..judge(&ask, kept, now) }
}

/// `ChannelGovernor.spike(today, before)`.
#[must_use]
pub fn spike(today: i64, before: i64) -> bool {
    today >= SPIKE_FLOOR && before > 0 && long_to_double(today) > SPIKE * (long_to_double(before) / 6.0)
}

/// Whether a turn is somebody's words: the person's, Claude's, the app's.
fn spoken(t: &ChatTurn) -> bool {
    t.role == Role::User && !t.is_tool_results()
}

/// `ChannelThread.of(conversation, turns)`: the thread a message belongs to, and Claude's turns in it. It begins at the
/// person's latest words, else at Claude's opening brief: no other turn resets the hops.
#[must_use]
pub fn thread(conversation: &str, turns: &[ChatTurn]) -> (String, usize) {
    let person = turns.iter().rposition(|t| !t.person_words().is_empty());
    let start = person.or_else(|| turns.iter().position(spoken).filter(|_| claude_opened(turns)));
    let claude = |turns: &[ChatTurn]| turns.iter().filter(|t| t.by == BY).count();
    let Some(start) = start else { return (format!("{conversation}@0"), claude(turns)) };
    let at = turns[start].at;
    let mark = if at > 0 { at.to_string() } else { start.to_string() };
    (format!("{conversation}@{mark}"), claude(&turns[start + 1..]))
}

/// `ChannelThread.claudeOpened(turns)`: whether its first words are Claude's.
#[must_use]
pub fn claude_opened(turns: &[ChatTurn]) -> bool {
    turns.iter().find(|t| spoken(t)).is_some_and(|t| t.by == BY)
}

/// `ChannelThread.writes(turns)`: the writes that went through.
#[must_use]
pub fn writes(turns: &[ChatTurn]) -> usize {
    let failed: Vec<&str> =
        turns.iter().flat_map(ChatTurn::tool_results).filter(|r| r.is_error).map(|r| r.id.as_str()).collect();
    let wrote = |name: &str, input| {
        let tiers = ai_tools::named(name).map(|spec| tool_tiers::tiers_of(spec, Some(input))).unwrap_or_default();
        tiers.iter().any(|t| matches!(t, ToolTier::Write | ToolTier::Destructive))
    };
    turns
        .iter()
        .flat_map(ChatTurn::tool_uses)
        .filter(|u| !failed.contains(&u.id.as_str()) && wrote(&u.name, &u.input))
        .count()
}
