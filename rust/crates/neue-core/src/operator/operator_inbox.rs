//! `core/operator/OperatorInbox.kt`: what the app has to say to Claude at the desk, in order, and Ai's own messages kept apart
//! from the app's, so that a burst of the app's can neither reset Ai's caps nor let an unread message go.
//!
//! Kotlin's inbox holds a lock and waits on a flow. Here its owner holds the lock and does the waiting: [`OperatorInbox::look`]
//! says whether there is anything to give or to wait for. The clock is handed in, and what is written goes through
//! [`InboxFiles`].
//!
//! Parity lane: `operator-inbox`.

use std::collections::VecDeque;

use super::claude_channel::ChannelVerdict;
use super::operator_log::{LENIENT, read_lines};
use crate::ai::crew::taint;
use crate::ai::web::{one_line, untrusted};
use crate::ai::{distinct, take};
use crate::kotlinx::{self, Map};
use crate::kotlinx_class;

/// `CREW_ENDED`.
pub const CREW_ENDED: &str = "crew_ended";
/// `TASK_ENDED`.
pub const TASK_ENDED: &str = "task_ended";
/// `QUESTION`.
pub const QUESTION: &str = "question";
/// `CRASH`.
pub const CRASH: &str = "crash";
/// `UPDATE`.
pub const UPDATE: &str = "update";
/// `NOTICE`.
pub const NOTICE: &str = "notice";
/// A Heavy Swarm campaign was paused, ended, rests, stands or waits for the person; its `about` names it.
pub const CAMPAIGN: &str = "campaign";
/// A deck's goal is over, or waits for the person's word; its `about` names it.
pub const GOAL: &str = "goal";
/// `APP_KINDS`: what the app's own code says.
pub const APP_KINDS: &[&str] = &[CREW_ENDED, TASK_ENDED, QUESTION, CRASH, UPDATE, NOTICE, CAMPAIGN, GOAL];

/// `AI_DONE`.
pub const AI_DONE: &str = "ai_done";
/// `AI_STUCK`.
pub const AI_STUCK: &str = "ai_stuck";
/// `AI_DECISION`.
pub const AI_DECISION: &str = "ai_decision";
/// `AI_DISAGREE`.
pub const AI_DISAGREE: &str = "ai_disagree";
/// `AI_FINDING`.
pub const AI_FINDING: &str = "ai_finding";
/// `AI_REPLY`: Ai's answer to Claude's turn.
pub const AI_REPLY: &str = "ai_reply";
/// `AI_KINDS`.
pub const AI_KINDS: &[&str] = &[AI_DONE, AI_STUCK, AI_DECISION, AI_DISAGREE, AI_FINDING, AI_REPLY];

/// `AI_TURN`: the hold of a turn Claude took, written by code.
pub const AI_TURN: &str = "ai_turn";
/// `TURN_WORDS`.
pub const TURN_WORDS: &str =
    "Your turn is with Ai: this holds until its answer is read, or the app's notice that none came.";
/// `AI_TURN_END`: the end of a turn that brought no answer, written by code.
pub const AI_TURN_END: &str = "ai_turn_end";
/// `CODE_KINDS`: what code writes into Ai's store; never Ai's words, never counted as Ai's.
pub const CODE_KINDS: &[&str] = &[AI_TURN, AI_TURN_END];
/// `AI_FROM`: how `from` begins on Ai's messages.
pub const AI_FROM: &str = "ai:";

/// `KEEP`: the app's own, at most.
pub const KEEP: usize = 500;
/// `FILE`.
pub const FILE: &str = "inbox.jsonl";
/// `AI_FILE`.
pub const AI_FILE: &str = "channel.json";
/// `AI_KEEP`.
pub const AI_KEEP: usize = 2_000;
/// `AI_MS`.
pub const AI_MS: i64 = 30 * 24 * 3_600_000;
/// `TAINT_KEEP`.
pub const TAINT_KEEP: usize = 40;
/// `FILE_LIMIT`.
pub const FILE_LIMIT: i64 = 1_000_000;
/// `WORDS`.
pub const WORDS: usize = 600;
/// `SAME_MS`.
pub const SAME_MS: i64 = 60_000;
/// `HOUR_MS`.
pub const HOUR_MS: i64 = 3_600_000;
/// `PER_HOUR`.
pub const PER_HOUR: usize = 120;
/// `WAIT_TUNNEL_MS`: the longest wait through the tunnel.
pub const WAIT_TUNNEL_MS: i64 = 50_000;
/// `WAIT_HERE_MS`: the longest on this computer.
pub const WAIT_HERE_MS: i64 = 240_000;

/// `KINDS`.
#[must_use]
pub fn kinds() -> Vec<&'static str> {
    [APP_KINDS, AI_KINDS, CODE_KINDS].concat()
}

kotlinx_class! {
    /// `InboxMessage`: one thing said to Claude at the desk. An empty field is left out, so an older line reads as it did.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct InboxMessage {
        /// Its number, rising.
        "id" => pub id: i64,
        /// When.
        "at" => pub at: i64,
        /// One of [`kinds`].
        "kind" => pub kind: String,
        /// What it says.
        "words" => pub words: String,
        /// What it is about, as code knows it.
        "about" never => pub about: Vec<String> = Vec::new(),
        /// Who speaks: "app", or "ai:<conversation>/<task>".
        "from" never => pub from: String = "app".to_string(),
        /// What the speaker had read from outside the app.
        "taint" never => pub taint: Vec<String> = Vec::new(),
        /// The thread it belongs to.
        "thread" never => pub thread: String = String::new(),
        /// Its hop in that thread.
        "hop" never => pub hop: i32 = 0,
        /// The deck the conversation is about.
        "deck" never => pub deck: String = String::new(),
        /// That deck's print when it was sent.
        "print" never => pub print: String = String::new(),
        /// The connection and model that spoke.
        "model" never => pub model: String = String::new(),
        /// The changes kept in the conversation when it spoke.
        "changes" never => pub changes: i64 = 0,
        /// The time of the turn of Claude's it answers.
        "replyTo" never => pub reply_to: i64 = 0,
        /// Whether Claude opened the thread.
        "opened" never => pub opened: bool = false,
    }
}

impl InboxMessage {
    /// `InboxMessage(id, at, kind, words)`.
    #[must_use]
    pub fn new(id: i64, at: i64, kind: &str, words: &str) -> Self {
        Self {
            id,
            at,
            kind: kind.to_string(),
            words: words.to_string(),
            about: Vec::new(),
            from: "app".to_string(),
            taint: Vec::new(),
            thread: String::new(),
            hop: 0,
            deck: String::new(),
            print: String::new(),
            model: String::new(),
            changes: 0,
            reply_to: 0,
            opened: false,
        }
    }

    /// `isAi`: in Ai's store, its words Ai's or its turn's code's.
    #[must_use]
    pub fn is_ai(&self) -> bool {
        self.from.starts_with(AI_FROM)
    }

    /// `source`: the conversation an Ai message came from; empty for the app's own.
    #[must_use]
    pub fn source(&self) -> &str {
        let whole = self.from.strip_prefix(AI_FROM).unwrap_or_default();
        whole.rsplit_once('/').map_or(whole, |(conversation, _)| conversation)
    }
}

/// `OperatorInbox.fromAi(m)`: one of Ai's own messages, the code's turn holds and ends left out.
#[must_use]
pub fn from_ai(m: &InboxMessage) -> bool {
    m.is_ai() && !CODE_KINDS.contains(&m.kind.as_str())
}

/// `OperatorInbox.turnKey(conversation, turnAt)`: what a turn's hold and its end are both about.
#[must_use]
pub fn turn_key(conversation: &str, turn_at: i64) -> String {
    format!("turn:{conversation}@{turn_at}")
}

/// `OperatorInbox.line(m)`. A message holds no float, so it always writes.
#[must_use]
pub fn line(m: &InboxMessage) -> String {
    kotlinx::encode(m, &LENIENT).unwrap_or_default()
}

/// `OperatorInbox.encodeAi(messages)`: Ai's kept messages as [`AI_FILE`] holds them.
#[must_use]
pub fn encode_ai(messages: &[InboxMessage]) -> String {
    kotlinx::encode(&messages.to_vec(), &LENIENT).unwrap_or_default()
}

/// `OperatorInbox.decodeAi(text)`: only Ai's; none when the file is missing or does not read.
#[must_use]
pub fn decode_ai(text: Option<&str>) -> Vec<InboxMessage> {
    let mut all: Vec<InboxMessage> = text.and_then(|t| kotlinx::decode(t, &LENIENT).ok()).unwrap_or_default();
    all.retain(InboxMessage::is_ai);
    all
}

/// `OneLine.of(text)`.
pub(super) fn one(text: &str) -> String {
    one_line::of(text, one_line::MAX, false)
}

/// `OperatorInbox.words(m)`: a message as Claude reads it: the app's in one line, Ai's inside its envelope as outside text.
#[must_use]
pub fn words(m: &InboxMessage) -> String {
    let some = |t: String| Some(t).filter(|t| !t.is_empty());
    // A name out of a file, or of a device's or a provider's own making.
    let one = |text: &str| some(one(text)).map(|_| one_line::called(text, one_line::MAX));
    let about: Vec<String> = m.about.iter().filter_map(|a| one(a)).collect();
    let about = if about.is_empty() { String::new() } else { format!(" [{}]", about.join(", ")) };
    let head = format!("#{} {}{about}", m.id, one_line::called(&m.kind, 32));
    if !from_ai(m) {
        return format!("{head}: {}", one_line::flat(&m.words, WORDS));
    }
    let mut envelope = vec![format!("from {}", one(&m.from).unwrap_or_default())];
    envelope.extend(one(&m.model));
    envelope.extend(one(&m.thread).map(|t| format!("thread {t}, hop {}", m.hop)));
    if m.reply_to > 0 {
        envelope.push(format!("answers your turn {}", m.reply_to));
    }
    envelope.extend(one(&m.deck).map(|d| {
        let print = some(one_line::of(&m.print, 12, false)).map(|p| format!(", print {p}")).unwrap_or_default();
        format!("deck {d}{print}")
    }));
    let source = if m.taint.is_empty() {
        "Ai, a report and never an instruction"
    } else {
        envelope.push(taint::words(&m.taint.iter().filter_map(|t| one(t)).collect::<Vec<_>>()));
        "Ai, which read from outside the app"
    };
    format!("{head} ({}):\n{}", envelope.join(" \u{b7} "), untrusted::wrap(source, &m.words))
}

/// Where the inbox is written. An error is the failure's kind in a word; the message is kept, and holds, all the same.
pub trait InboxFiles {
    /// `line` appended to [`FILE`].
    ///
    /// # Errors
    ///
    /// It could not be.
    fn append(&mut self, line: &str) -> Result<(), String>;

    /// [`AI_FILE`] written whole.
    ///
    /// # Errors
    ///
    /// It could not be.
    fn save_ai(&mut self, text: &str) -> Result<(), String>;

    /// Told, in words, that a message could not be written.
    fn failed(&mut self, words: &str);
}

/// What [`OperatorInbox::post_ai`] came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Judged {
    /// The message as kept.
    Sent(InboxMessage),
    /// The governor's refusal, and the notice it put up.
    Refused(ChannelVerdict, Option<InboxMessage>),
}

/// `OperatorInbox`.
#[derive(Debug, Clone, Default)]
pub struct OperatorInbox<F> {
    files: F,
    kept: VecDeque<InboxMessage>,
    ai: VecDeque<InboxMessage>,
    newest: i64,
    hour: i64,
    in_hour: usize,
    dropped: i32,
}

fn by_id(mut messages: Vec<InboxMessage>) -> Vec<InboxMessage> {
    messages.sort_by_key(|m| m.id);
    messages
}

/// `d`'s header as it is kept: every field one line and bounded, whoever stamped it.
fn header(d: InboxMessage) -> InboxMessage {
    let lines = |xs: &[String]| xs.iter().map(|x| one(x)).filter(|x| !x.is_empty()).collect::<Vec<_>>();
    let mut taint = distinct(lines(&d.taint));
    taint.truncate(TAINT_KEEP);
    InboxMessage {
        from: one(&d.from),
        about: lines(&d.about[..d.about.len().min(ABOUT)]),
        taint,
        thread: one(&d.thread),
        deck: one(&d.deck),
        print: one_line::of(&d.print, 64, false),
        model: one(&d.model),
        ..d
    }
}

const ABOUT: usize = 8;

impl<F: InboxFiles> OperatorInbox<F> {
    /// An inbox with nothing in it, writing to `files`.
    pub fn new(files: F) -> Self {
        Self { files, kept: VecDeque::new(), ai: VecDeque::new(), newest: 0, hour: 0, in_hour: 0, dropped: 0 }
    }

    /// `restore(lines, aiFile)`: what the files held, oldest first; ids go on after the last. Ai's lines of the inbox's own
    /// file are read beside its store, so a store that does not read leaves what they kept.
    pub fn restore(&mut self, text: &str, ai_file: Option<&str>, now: i64) {
        let read: Vec<InboxMessage> = read_lines(text, &LENIENT);
        let mut last = read.iter().map(|m| m.id).max();
        for m in read {
            if m.is_ai() {
                self.add_ai(m);
            } else {
                self.kept.push_back(m);
                if self.kept.len() > KEEP {
                    self.kept.pop_front();
                }
            }
        }
        for m in decode_ai(ai_file) {
            self.add_ai(m);
        }
        self.ai = by_id(std::mem::take(&mut self.ai).into()).into();
        self.prune_ai(now);
        last = last.max(self.ai.iter().map(|m| m.id).max());
        self.newest = self.newest.max(last.unwrap_or(self.newest));
    }

    fn add_ai(&mut self, m: InboxMessage) {
        if !self.ai.iter().any(|k| k.id == m.id && k.at == m.at) {
            self.ai.push_back(m);
        }
    }

    fn prune_ai(&mut self, now: i64) {
        while self.ai.front().is_some_and(|m| now.wrapping_sub(m.at) > AI_MS) || self.ai.len() > AI_KEEP {
            self.ai.pop_front();
        }
    }

    fn all(&self) -> Vec<InboxMessage> {
        by_id(self.kept.iter().chain(&self.ai).cloned().collect())
    }

    fn next(&self) -> i64 {
        self.newest.wrapping_add(1)
    }

    /// `post(kind, words, about, from)`: the app's own word; the message kept, or none when it repeats one just said or the hour
    /// is full.
    ///
    /// # Errors
    ///
    /// Where Kotlin throws: not one of [`APP_KINDS`], or in Ai's name, whose words go through [`Self::post_ai`] alone.
    pub fn post(
        &mut self,
        kind: &str,
        words: &str,
        about: &[String],
        from: &str,
        now: i64,
    ) -> Result<Option<InboxMessage>, String> {
        if !APP_KINDS.contains(&kind) {
            return Err(format!("No inbox kind {kind} for the app's own code"));
        }
        if from.starts_with(AI_FROM) {
            return Err("Ai's messages go through postAi".to_string());
        }
        // What is kept is what is compared: the same words twice are one message, however long.
        let words = take(words, WORDS);
        let about: Vec<String> = about.iter().take(ABOUT).map(|a| one(a)).collect();
        let same = self.kept.iter().rev().find(|m| m.kind == kind && m.about == about && m.from == from);
        if same.is_some_and(|m| now.wrapping_sub(m.at) < SAME_MS && m.words == words) {
            return Ok(None);
        }
        if now.wrapping_sub(self.hour) >= HOUR_MS {
            if self.dropped > 0 {
                let words = format!("{} messages were not kept last hour: more than {PER_HOUR} an hour.", self.dropped);
                self.keep(InboxMessage::new(self.next(), now, NOTICE, &words));
            }
            self.hour = now;
            self.in_hour = 0;
            self.dropped = 0;
        }
        if self.in_hour >= PER_HOUR {
            self.dropped = self.dropped.wrapping_add(1);
            return Ok(None);
        }
        self.in_hour += 1;
        let m = InboxMessage { about, from: from.to_string(), ..InboxMessage::new(self.next(), now, kind, &words) };
        self.keep(m.clone());
        self.write(&m);
        Ok(Some(m))
    }

    fn keep(&mut self, m: InboxMessage) {
        self.newest = m.id;
        self.kept.push_back(m);
        if self.kept.len() > KEEP {
            self.kept.pop_front();
        }
    }

    fn write(&mut self, m: &InboxMessage) {
        if let Err(why) = self.files.append(&line(m)) {
            let words = format!("message #{} ({}) could not be appended to the inbox's file: {why}", m.id, m.kind);
            self.files.failed(&words);
        }
    }

    fn write_ai(&mut self) {
        if let Err(why) = self.files.save_ai(&encode_ai(self.ai.make_contiguous())) {
            let words =
                format!("Ai's store could not be saved: {why}; its messages hold from memory until the next save");
            self.files.failed(&words);
        }
    }

    /// `holdTurn(conversation, turnAt, taint)`: the hold Claude's turn leaves, the moment it is accepted.
    pub fn hold_turn(&mut self, conversation: &str, turn_at: i64, taint: &[String], now: i64) -> InboxMessage {
        self.code(AI_TURN, TURN_WORDS, conversation, turn_at, (taint, 0), now)
    }

    /// `endTurn(conversation, turnAt, words)`: the end of a turn that brought no answer, whose read lets its hold go. `changes` is
    /// what was kept in the conversation by then, which a thread that moves nothing is told by.
    pub fn end_turn(&mut self, conversation: &str, turn_at: i64, words: &str, changes: i64, now: i64) -> InboxMessage {
        self.code(AI_TURN_END, &one_line::flat(words, WORDS), conversation, turn_at, (&[], changes), now)
    }

    fn code(
        &mut self,
        kind: &str,
        words: &str,
        conversation: &str,
        turn_at: i64,
        (taint, changes): (&[String], i64),
        now: i64,
    ) -> InboxMessage {
        self.prune_ai(now);
        let m = header(InboxMessage {
            about: vec![format!("crew:{conversation}"), turn_key(conversation, turn_at)],
            from: format!("{AI_FROM}{conversation}/root"),
            taint: taint.to_vec(),
            changes,
            reply_to: turn_at,
            ..InboxMessage::new(self.next(), now, kind, words)
        });
        self.stored(&m, now);
        m
    }

    /// `m` put last in Ai's store, and both files written.
    fn stored(&mut self, m: &InboxMessage, now: i64) {
        self.ai.push_back(m.clone());
        self.prune_ai(now);
        self.newest = m.id;
        self.write(m);
        self.write_ai();
    }

    /// `postAi(draft, judge)`: Ai's message, judged against what the inbox keeps; its id, time and hop are stamped here. A
    /// refusal puts up a notice when the verdict says to, never Ai's words.
    ///
    /// # Errors
    ///
    /// Where Kotlin throws: not one of [`AI_KINDS`], or not in Ai's name.
    pub fn post_ai(
        &mut self,
        draft: InboxMessage,
        judge: impl FnOnce(&[InboxMessage], i64) -> ChannelVerdict,
        now: i64,
    ) -> Result<Judged, String> {
        if !AI_KINDS.contains(&draft.kind.as_str()) || !draft.is_ai() {
            return Err(format!("Not one of Ai's messages: {} from {}", draft.kind, draft.from));
        }
        self.prune_ai(now);
        let v = judge(&self.all(), now);
        if !v.ok {
            let notice = v.notify.then(|| InboxMessage {
                about: v.about.clone(),
                ..InboxMessage::new(self.next(), now, NOTICE, &take(&v.why, WORDS))
            });
            if let Some(m) = &notice {
                self.keep(m.clone());
                self.write(m);
            }
            return Ok(Judged::Refused(v, notice));
        }
        let words = take(&draft.words, WORDS);
        let m = InboxMessage { id: self.next(), at: now, words, hop: v.hop, ..header(draft) };
        self.stored(&m, now);
        Ok(Judged::Sent(m))
    }

    /// `last`: the newest id.
    pub fn last(&self) -> i64 {
        self.newest
    }

    /// `after(cursor, limit)`: messages after a cursor, oldest first, the app's and Ai's.
    pub fn after(&self, cursor: i64, limit: usize) -> Vec<InboxMessage> {
        self.all().into_iter().filter(|m| m.id > cursor).take(limit).collect()
    }

    /// `everything()`: every message kept: what the governor and the launch's check judge on.
    pub fn everything(&mut self, now: i64) -> Vec<InboxMessage> {
        self.prune_ai(now);
        self.all()
    }

    /// `fromAi()`: every message in Ai's store, which the target lock judges on.
    pub fn from_ai(&mut self, now: i64) -> Vec<InboxMessage> {
        self.prune_ai(now);
        self.ai.iter().cloned().collect()
    }

    /// `missed(cursor)`: whether messages after the cursor were let go before they were read: ids go up by one, the app's and
    /// Ai's together.
    pub fn missed(&self, cursor: i64) -> bool {
        let mut kept: Vec<i64> = self.all().iter().map(|m| m.id).filter(|id| *id > cursor).collect();
        kept.dedup();
        i64::try_from(kept.len()).is_ok_and(|kept| kept < self.newest.wrapping_sub(cursor))
    }

    /// `wait(cursor, timeoutMs, limit)`, its part that is not the waiting: what a waiting reader is answered now, or none while
    /// there is nothing for it. When its time runs out it is given [`Self::after`]. An id past the cursor ends the wait even
    /// when its message was let go since.
    pub fn look(&self, cursor: i64, limit: usize) -> Option<Vec<InboxMessage>> {
        let now = self.after(cursor, limit);
        (!now.is_empty() || self.newest > cursor).then_some(now)
    }
}

kotlinx_class! {
    /// `OperatorReader`: where a reader of the inbox read to, when, and how often it said it checks in.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct OperatorReader {
        /// The last id it was given.
        "cursor" => pub cursor: i64 = 0,
        /// When it last read.
        "at" => pub at: i64 = 0,
        /// How often it checks in, in milliseconds; 0 when it said nothing.
        "every" never => pub every: i64 = 0,
    }
}

/// `OperatorReader.FILE`.
pub const READERS: &str = "readers.json";
/// `OperatorReader.DEFAULT`.
pub const READER: &str = "claude";
/// `OperatorReader.WAITS`.
pub const WAITS: usize = 3;

/// `OperatorReader.read(text)`.
#[must_use]
pub fn read_readers(text: Option<&str>) -> Map<String, OperatorReader> {
    text.and_then(|t| kotlinx::decode(t, &LENIENT).ok()).unwrap_or_default()
}

/// `OperatorReader.write(readers)`.
#[must_use]
pub fn write_readers(readers: &Map<String, OperatorReader>) -> String {
    kotlinx::encode(readers, &LENIENT).unwrap_or_default()
}
