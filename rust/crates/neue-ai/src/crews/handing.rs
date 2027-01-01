//! What was handed over to one that started agents: each report once, whole, and nothing left out without a word (B1627).
//!
//! An answer of a tool holds so many letters, and what is longer loses its middle. So the reports of a wait are handed over whole, in their
//! order, for as long as there is room, and the rest is named and comes with the next. One that is longer than an answer comes in parts.
//!
//! Kept for as long as the app runs, as which messages were read is: opened again, each is handed over once more.

use std::collections::{BTreeMap, VecDeque};

use neue_core::ai::crew::crew_fold::TaskView;
use neue_core::ai::crew::crew_log::{self, CrewEntry};
use neue_core::ai::questions::reading;
use neue_core::ai::web::untrusted;
use neue_core::ai::{compaction, operator_words};
use neue_core::kotlin;

/// The letters of one answer: less than one may hold, for what is said beside the reports, by whoever calls too.
pub const ROOM: usize = compaction::RESULT_CAP - 1_500;

/// No part of a report is shorter, but its last.
const PART: usize = 2_000;

/// How much of an agent's report was handed over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Given {
    /// Of the end it came to then: one that is taken up again comes to another.
    ended_at: Option<i64>,
    /// Up to here, in bytes of it; none for the whole of it.
    part: Option<usize>,
}

/// What one of a crew was handed.
#[derive(Debug, Default)]
pub struct Handing {
    given: BTreeMap<String, Given>,
    /// Messages taken from its inbox for which there was no room yet.
    left: VecDeque<CrewEntry>,
}

/// The most of why one ended: its provider's words or its program's, as a rule.
pub(super) const WHY: usize = 400;

/// One agent's end as its starter reads it: its words in an envelope, a report and never a checked fact.
fn report(t: &TaskView, words: &str) -> String {
    let mut out = format!("{} ({}): {}", t.id, t.role, t.state.word());
    if !kotlin::is_blank(&t.why) {
        out += &format!(" \u{2014} {}", reading::quote(&t.why, WHY));
    }
    if !kotlin::is_blank(words) {
        out += &format!("\n{}", untrusted::wrap(&format!("agent:{}", t.id), words));
    }
    if !t.state.ended() && !kotlin::is_blank(&t.progress) {
        out += &format!("\nLatest: {}", t.progress);
    }
    out
}

/// One message as it is read, its sender's words in an envelope.
fn message(e: &CrewEntry) -> String {
    if e.from == operator_words::BY {
        return untrusted::wrap("Claude, at the person's desk", kotlin::trim(&e.text));
    }
    let words = format!("{} from {}: {}", e.kind, e.from, e.text);
    untrusted::wrap(&format!("agent:{}", e.from), kotlin::trim(&words))
}

/// Where `text` is to be cut for `shown` to make it no longer than `room`, in bytes; its end where all of it goes. No less than about half of
/// [`PART`] goes, and it is cut after a line, or a word, where there is one in the second half of what goes.
fn cut(text: &str, room: usize, shown: &dyn Fn(&str) -> String) -> usize {
    let over = |at: usize| kotlin::length(&shown(&text[..at])).saturating_sub(room);
    let mut most = kotlin::length(text);
    loop {
        let mut units = 0;
        let end = |(at, c): (usize, char)| {
            units += c.len_utf16();
            (units > most).then_some(at)
        };
        let at = text.char_indices().find_map(end).unwrap_or(text.len());
        // Its envelope may write a few of its letters longer: asked again with as many less as it was too long by.
        match over(at) {
            over if over > 0 && most > PART => most = most.saturating_sub(over).max(PART),
            _ if at == text.len() => return at,
            _ => {
                let after = |c: char| text[..at].rfind(c).map(|end| end + 1).filter(|end| *end > at / 2);
                return after('\n').or_else(|| after(' ')).unwrap_or(at);
            }
        }
    }
}

/// How long `said` is with what parts it from the next.
fn long(said: &str) -> usize {
    kotlin::length(said) + 2
}

impl Handing {
    /// Whether the whole of its report, of the end it came to, was handed over.
    #[must_use]
    pub fn has(&self, t: &TaskView) -> bool {
        self.given.get(&t.id).is_some_and(|given| given.ended_at == t.ended_at && given.part.is_none())
    }

    /// How many messages wait for room.
    #[must_use]
    pub fn left(&self) -> usize {
        self.left.len()
    }

    /// How many notes of `sender`'s are among them: nobody has read those whole.
    #[must_use]
    pub fn left_from(&self, sender: &str) -> usize {
        self.left.iter().filter(|e| e.kind == crew_log::NOTE && e.from == sender).count()
    }

    /// The answer to a wait for `views`, `inbox` the messages that came meanwhile.
    pub fn waited(&mut self, views: &[TaskView], inbox: Vec<CrewEntry>) -> String {
        self.left.extend(inbox);
        // Those at work are a line or two each, and none is left out.
        let working: Vec<String> = views.iter().filter(|t| !t.state.ended()).map(|t| report(t, "")).collect();
        let mut room = ROOM.saturating_sub(working.iter().map(|one| long(one)).sum());
        // A note is in no report, so it is handed over beside them (B442), in half of the room at the most.
        let (notes, _) = self.messages(room / 2, |e| e.kind == crew_log::NOTE);
        room = room.saturating_sub(notes.iter().map(|one| long(one)).sum());
        let (mut said, mut waits): (Vec<String>, Vec<&str>) = (Vec::new(), Vec::new());
        for t in views.iter().filter(|t| t.state.ended()) {
            let from = self.given.get(&t.id).filter(|g| g.ended_at == t.ended_at).and_then(|g| g.part).unwrap_or(0);
            let words = t.report.get(from..).unwrap_or(&t.report);
            // Whole ones in their order. The first goes in parts, where it is longer than the room there is.
            let whole = report(t, words);
            if !waits.is_empty() || !said.is_empty() && long(&whole) > room {
                waits.push(&t.id);
                continue;
            }
            let at = cut(words, room, &|part| report(t, part));
            let one = if at == words.len() { whole } else { report(t, &words[..at]) };
            room = room.saturating_sub(long(&one));
            said.push(one);
            let left = kotlin::length(&words[at..]);
            if left > 0 {
                // Outside its envelope: this is the app's word.
                said.push(format!(
                    "[{left} more letters of {}'s report: agent_wait with its id hands over the next of it]",
                    t.id
                ));
                room = 0;
            }
            let part = (left > 0).then_some(from + at);
            self.given.insert(t.id.clone(), Given { ended_at: t.ended_at, part });
        }
        // What an inbox says of an end is read with its report.
        let whole: Vec<String> = views.iter().filter(|t| self.has(t)).map(|t| t.id.clone()).collect();
        self.left.retain(|e| e.kind == crew_log::NOTE || !whole.contains(&e.from));
        said.extend(working);
        said.extend(notes);
        if !waits.is_empty() {
            let waits = waits.join(", ");
            said.push(format!("[No room here for {waits}, ended too: agent_wait with ids {waits} hands them over]"));
        }
        let more = self.left.iter().filter(|e| e.kind == crew_log::NOTE).count();
        if more > 0 {
            said.push(format!("[{more} more notes: agent_inbox]"));
        }
        said.join("\n\n")
    }

    /// The new messages, `inbox` the latest of them, and how many; none when there are none. An end that is read here with its report is
    /// not handed over again by a wait for all of `views`.
    pub fn read(&mut self, views: &[TaskView], inbox: Vec<CrewEntry>) -> Option<(String, usize)> {
        self.left.extend(inbox);
        let (mut said, ends) = self.messages(ROOM, |_| true);
        for t in views.iter().filter(|t| ends.contains(&t.id)) {
            self.given.insert(t.id.clone(), Given { ended_at: t.ended_at, part: None });
        }
        let many = said.len();
        if !self.left.is_empty() {
            said.push(format!("[{} more: agent_inbox again]", self.left.len()));
        }
        (many > 0).then(|| (said.join("\n\n"), many))
    }

    /// The messages that `these` are, in their order, for as long as there is `room`, and whose ends are among them. The first goes in parts,
    /// where it is longer than that.
    fn messages(&mut self, mut room: usize, these: impl Fn(&CrewEntry) -> bool) -> (Vec<String>, Vec<String>) {
        let (mut said, mut ends, mut kept) = (Vec::new(), Vec::new(), VecDeque::new());
        for mut e in std::mem::take(&mut self.left) {
            let one = message(&e);
            if !these(&e) || !kept.iter().all(|e| !these(e)) || !said.is_empty() && long(&one) > room {
                kept.push_back(e);
                continue;
            }
            let part = |part: &str| message(&CrewEntry { text: part.to_string(), ..e.clone() });
            let at = cut(&e.text, room, &part);
            let one = part(&e.text[..at]);
            room = room.saturating_sub(long(&one));
            said.push(one);
            if at < e.text.len() {
                e.text = e.text.split_off(at);
                kept.push_back(e);
            } else if e.kind == crew_log::ENDED {
                ends.push(e.from);
            }
        }
        self.left = kept;
        (said, ends)
    }
}
