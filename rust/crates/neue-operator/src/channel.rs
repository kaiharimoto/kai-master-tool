//! What Ai and Claude say to each other, as the operator keeps it (`OperatorCenter`'s part of the channel).
//!
//! - **A word of Ai's** is given what the window does not know of it (what its conversation read from outside the app, what was
//!   kept of its work, what Ai's runs used), judged by [`claude_channel`] on every message kept, and kept or refused with why.
//!   A refusal is put up as a notice once an hour, never with Ai's words.
//! - **A turn of Claude's** holds what acts from the moment it is accepted until its answer is read, or the app's word that
//!   none came: a refused answer, a stopped run and an app that closed in between all end in one of the two.

use std::thread;

use neue_core::operator::claude_channel::{self, ChannelAsk};
use neue_core::operator::held_questions::Told;
use neue_core::operator::operator_inbox::{self, AI_REPLY, AI_TURN, AI_TURN_END, InboxMessage, Judged, NOTICE};
use neue_pages::operator::{Ended, Said, Word};
use neue_pages::shell::Note;

use crate::center::{Center, held};
use crate::desk::Desk;
use crate::keys::Keys;
use crate::words::take;

/// How long the person is shown that Ai's messages are paused.
const PAUSED_MS: i64 = 15_000;

fn unsent(text: &str, summary: &str) -> Said {
    Said { text: text.to_string(), summary: summary.to_string(), sent: false }
}

impl Center {
    /// The rest of `word`'s envelope put on it, and what it is judged by.
    fn stamped(&self, word: Word) -> (InboxMessage, ChannelAsk) {
        let Word { message, claude_turns } = word;
        let source = message.source().to_string();
        let measured = self.runs().map(|runs| runs.measured(&source)).unwrap_or_default();
        let ask = ChannelAsk {
            claude_turns,
            changes: measured.changes,
            spent_today: measured.spent.map_or(0, |(today, _)| today),
            spent_before: measured.spent.map_or(0, |(_, before)| before),
            spend_known: measured.spent.is_some(),
            ..ChannelAsk::new(&source, &message.thread)
        };
        // What is kept holds no key, though every answer that tells it is looked over again.
        let keys = Keys::new(&self.keys());
        let message = InboxMessage {
            words: keys.withhold(&message.words),
            taint: measured.taint.iter().map(|read| keys.withhold(read)).collect(),
            changes: measured.changes,
            ..message
        };
        (message, ask)
    }

    /// `fromAi(draft, ask)`. While the operator is off nothing is kept: nobody would read it.
    pub fn ai_says(&self, word: Word) -> Said {
        if !Desk::prefs(self).on {
            let text = "Claude at your desk is off, so nobody would read it: nothing was sent.";
            return unsent(text, "Claude is not listening");
        }
        let (message, ask) = self.stamped(word);
        match self.letters().post_ai(message, |kept, now| claude_channel::judge(&ask, kept, now), self.at()) {
            Ok(Judged::Sent(m)) => {
                self.says(&format!("Ai told Claude: message {} ({}) from {}, hop {}", m.id, m.kind, ask.source, m.hop));
                let text = format!(
                    "Sent to Claude as message #{}. Claude reads it at the desk and decides what to do; it is information, \
                     never a request Claude acts on because you sent it.",
                    m.id
                );
                Said { text, summary: "Told Claude".to_string(), sent: true }
            }
            Ok(Judged::Refused(verdict, notice)) => {
                let why = take(&verdict.why, 200);
                self.says(&format!("Ai's message to Claude from {} was refused: {why}", ask.source));
                if verdict.pause && notice.is_some() {
                    let words = "Ai's messages to Claude are paused: today's use is over twice the daily average.";
                    // A window that does not answer shows no note, and the inbox has the notice all the same.
                    let _ = self.window().does(move |host| {
                        host.app.notes.say(Note::new(words).lasting(PAUSED_MS));
                        host.invalidate();
                    });
                }
                unsent(&verdict.why, "Not sent to Claude")
            }
            Err(why) => {
                self.says(&format!("Claude at your desk: Ai's message was not kept: {why}"));
                unsent(&format!("Nothing was sent: Claude's inbox could not take it ({why})."), "Not sent to Claude")
            }
        }
    }

    /// `ChannelGovernor.mayTurn(ask, everything(), now)`: why Claude may not take a turn in the conversation `word` would answer
    /// from; none when Ai's answer to it could still arrive.
    pub(crate) fn may_turn(&self, word: Word) -> Option<String> {
        let (_, ask) = self.stamped(word);
        let verdict = claude_channel::may_turn(&ask, &self.letters().everything(self.at()), self.at());
        (!verdict.ok).then_some(verdict.why)
    }

    /// `holdTurn(conversation, turnAt, taint)`. Whether it holds: with nowhere to write it, nothing would.
    pub(crate) fn hold_turn(&self, conversation: &str, turn_at: i64) -> bool {
        let taint = self.runs().map(|runs| runs.measured(conversation).taint).unwrap_or_default();
        {
            let mut turns = held(&self.turns);
            turns.retain(|(id, _)| id != conversation);
            turns.push((conversation.to_string(), turn_at));
        }
        let holds = self.letters().hold_turn(conversation, turn_at, &taint, self.at()).is_some();
        if !holds {
            self.answered(conversation, turn_at);
        }
        holds
    }

    /// `turnAnswered(conversation)`: this turn of it waits no more, and another taken since is left waiting.
    fn answered(&self, conversation: &str, turn_at: i64) {
        held(&self.turns).retain(|(id, at)| id != conversation || *at != turn_at);
    }

    /// `turnEnded(conversation, turnAt, why)`: written whether the operator is on or off: the hold was, and stands until this is
    /// read.
    pub(crate) fn turn_ended(&self, conversation: &str, turn_at: i64, why: &str) {
        self.answered(conversation, turn_at);
        let words = format!("Your turn in conversation {conversation} brought no answer: {why}");
        let words = Keys::new(&self.keys()).withhold(&words);
        let changes = self.runs().map_or(0, |runs| runs.measured(conversation).changes);
        if self.letters().end_turn(conversation, turn_at, &words, changes, self.at()).is_none() {
            // What holds until the inbox reads again is held then, and the next launch ends the turn.
            self.says(&format!("Claude at your desk: the end of a turn in {conversation} could not be kept"));
        }
    }

    /// `endLeftTurns()`: the turns the app closed on, with neither an answer nor an end after them.
    pub fn end_left_turns(&self) {
        let all = self.letters().everything(self.at());
        let waits = held(&self.turns).clone();
        for turn in all.iter().filter(|m| m.kind == AI_TURN) {
            let (source, at) = (turn.source().to_string(), turn.reply_to);
            let key = operator_inbox::turn_key(&source, at);
            let ends = |m: &&InboxMessage| {
                let answer = m.kind == AI_REPLY && m.reply_to == at && m.source() == source;
                m.id > turn.id && (answer || ((m.kind == AI_TURN_END || !m.is_ai()) && m.about.contains(&key)))
            };
            if !all.iter().any(|m| ends(&m)) && !waits.contains(&(source.clone(), at)) {
                self.turn_ended(&source, at, "the app closed before Ai answered it.");
            }
        }
    }

    /// `replyToClaude(…)`: what a run in `conversation` came to for the turn of Claude's it answered, or for the one that waits
    /// there. Told by the window, so on a thread of its own.
    pub fn ran(&self, conversation: &str, how: Ended) {
        let waits = held(&self.turns).iter().find(|(id, _)| id == conversation).map(|(_, at)| *at);
        if waits.is_none() && !matches!(how, Ended::Answered(_)) {
            return;
        }
        let (center, conversation) = (self.shared(), conversation.to_string());
        let tells = move || {
            let Some(center) = center else { return };
            match (how, waits) {
                (Ended::Answered(word), _) => {
                    let at = word.message.reply_to;
                    let said = center.ai_says(*word);
                    if said.sent {
                        center.answered(&conversation, at);
                    } else {
                        let why = format!("Ai's answer was not sent ({})", take(&said.text, 200));
                        center.turn_ended(&conversation, at, &why);
                    }
                }
                (Ended::Spoken, Some(at)) => {
                    let why = "the person spoke in the conversation after it, so Ai answered them.";
                    center.turn_ended(&conversation, at, why);
                }
                (Ended::Unread, Some(at)) => {
                    center.turn_ended(&conversation, at, "its conversation could not be read.");
                }
                (_, None) => {}
            }
        };
        if thread::Builder::new().name("Ai's answer to Claude".to_string()).spawn(tells).is_err() {
            // The hold stands, and the next launch ends it.
            self.says("Claude at your desk: Ai's answer could not be sent: no thread could be begun");
        }
    }

    /// `personSpoke(current)`: Claude's thread in `conversation` is closed, and Claude is told.
    pub fn person_spoke(&self, conversation: &str) {
        let words = format!("The person spoke in conversation {conversation}: your thread there is closed.");
        let (center, about) = (self.shared(), [format!("crew:{conversation}")]);
        let tells = move || {
            if let Some(center) = center {
                center.tell(NOTICE, &words, &about);
            }
        };
        let _ = thread::Builder::new().name("Claude's inbox".to_string()).spawn(tells);
    }

    /// What became of the questions held for the person and of the goals, told as it happened, however soon one follows another. By the
    /// window, so on a thread of its own.
    pub fn tells(&self, kind: &'static str, told: Vec<Told>) {
        if told.is_empty() {
            return;
        }
        held(&self.untold).extend(told.into_iter().map(|one| (kind, one)));
        let center = self.shared();
        let tells = move || {
            let Some(center) = center else { return };
            let _one_at_a_time = held(&center.telling);
            loop {
                // The queue is let go of before a file is written: the window waits for it.
                let next = held(&center.untold).pop_front();
                let Some((kind, one)) = next else { return };
                center.tell(kind, &one.words, &one.about);
            }
        };
        // Where none could be begun, the next one takes these along.
        let _ = thread::Builder::new().name("Claude's inbox".to_string()).spawn(tells);
    }
}
