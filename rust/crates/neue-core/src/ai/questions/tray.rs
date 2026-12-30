//! A question as it is kept, `ai/questions/<deck>.json`: what was asked, and under it, line by line, what became of it.
//!
//! Its own file, deleted with the deck. Two devices' are joined by [`join`], in any order and as often as one likes.

use crate::ai::memory::ai_memory;
use crate::ai::{distinct, distinct_by};
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure, Map};
use crate::kotlinx_class;
use crate::sync::sha256;

/// The folder under `<data>/ai/`.
pub const FOLDER: &str = "questions";
/// The file of what belongs to no deck.
const GENERAL: &str = "_general";

/// The person said yes.
pub const YES: &str = "yes";
/// The person said no.
pub const NO: &str = "no";
/// The person took their answer back.
pub const BACK: &str = "back";
/// The person wants it last of all.
pub const LATER: &str = "later";
/// It settled itself, by a proof for one, and needs no answer.
pub const DROPPED: &str = "dropped";
/// It was asked again after it had been dropped.
pub const ASKED: &str = "asked";
/// What a yes was for has been done.
pub const DONE: &str = "done";
/// It could not be: the words say why.
pub const FAILED: &str = "failed";
/// What had been done was undone, the answer having been taken back.
pub const UNDONE: &str = "undone";

kotlinx_class! {
    /// One thing that speaks for a claim, or against it.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Point {
        /// It, in a line.
        "text" => pub text: String,
        /// Where it is from: a tool, a page's address, a seminar's moment. Empty for what Ai only thinks.
        "from" => pub from: String = String::new(),
        /// It was read outside the app.
        "outside" => pub outside: bool = false,
        /// When it was brought.
        "at" => pub at: i64 = 0,
    }
}

kotlinx_class! {
    /// What a yes does, for whoever does it: the tray only keeps it. Two questions with the same of it are one question.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Deed {
        /// What kind of thing: a siding plan, a playbook's entry. Its owner names it.
        "kind" => pub kind: String,
        /// Which one it changes, by its own id.
        "of" => pub of: String = String::new(),
        /// The change, in its owner's own form.
        "data" => pub data: String = String::new(),
        /// What stands there now, in the same form, so that both are shown side by side.
        "was" => pub was: String = String::new(),
        /// The deck's print as it was asked.
        "deck" => pub deck: String = String::new(),
    }
}

kotlinx_class! {
    /// Who asks. Code writes it, and never reads it out of what a model said.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Asker {
        /// "ai", "crew", "swarm" or "app".
        "who" => pub who: String = "ai".to_string(),
        /// The conversation, crew or campaign.
        "run" => pub run: String = String::new(),
        /// The task of it.
        "task" => pub task: String = String::new(),
    }
}

kotlinx_class! {
    /// Something that became of a question.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Event {
        /// Always later than the one before it, whatever the clock says.
        "at" => pub at: i64,
        /// [`YES`] and the others. One of a newer version's is kept and passed over.
        "kind" => pub kind: String,
        /// The person's own words, or why it was dropped, or failed.
        "words" => pub words: String = String::new(),
        /// The device it was said on.
        "on" => pub on: String = String::new(),
        /// "desk" or "phone".
        "via" => pub via: String = String::new(),
        /// What was made or changed by it, each as its store names it.
        "made" => pub made: Vec<String> = Vec::new(),
    }
}

kotlinx_class! {
    /// A question.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Question {
        /// Made of what it asks ([`id`]).
        "id" => pub id: String,
        /// When it was first asked.
        "at" => pub at: i64,
        /// What the person says yes or no to, in a line.
        "claim" => pub claim: String,
        /// Why Ai thinks so.
        "why" => pub why: String = String::new(),
        /// What speaks for it.
        "for" => pub pro: Vec<Point> = Vec::new(),
        /// What speaks against it.
        "against" => pub con: Vec<Point> = Vec::new(),
        /// What a yes would change, in a line.
        "changes" => pub changes: String = String::new(),
        /// The same as data, where a yes does something by itself.
        "does" => pub does: Option<Deed> = None,
        /// Who asks.
        "by" => pub by: Asker = Asker { who: "ai".to_string(), run: String::new(), task: String::new() },
        /// What was read outside the app before it was asked.
        "outside" => pub outside: Vec<String> = Vec::new(),
        /// The questions it is like, and Ai's word on how it is another.
        "unlike" => pub unlike: String = String::new(),
        /// What became of it, oldest first.
        "events" => pub events: Vec<Event> = Vec::new(),
    }
}

kotlinx_class! {
    /// A deck's questions, by id.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Tray {
        /// The deck; empty for what belongs to none.
        "deckId" => pub deck_id: String = String::new(),
        /// Each by its id.
        "questions" => pub questions: Map<String, Question> = Map(Vec::new()),
    }
}

/// Where a question stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// It waits for the person.
    Open,
    /// The person said yes.
    Yes,
    /// The person said no.
    No,
    /// It needs no answer any more.
    Dropped,
}

/// What is still to be done about an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Owed {
    /// What the yes was for.
    Do,
    /// The undoing of it, the yes having been taken back.
    Undo,
}

impl Question {
    /// Where it stands. The person's word is over everything else.
    #[must_use]
    pub fn state(&self) -> State {
        self.events.iter().fold(State::Open, |state, e| match (e.kind.as_str(), state) {
            (YES, _) => State::Yes,
            (NO, _) => State::No,
            (BACK, _) | (ASKED, State::Dropped) => State::Open,
            (DROPPED, State::Open) => State::Dropped,
            _ => state,
        })
    }

    /// The person's answer, where it stands.
    #[must_use]
    pub fn answer(&self) -> Option<&Event> {
        let last = self.events.iter().rev().find(|e| [YES, NO, BACK].contains(&e.kind.as_str()))?;
        (last.kind != BACK).then_some(last)
    }

    /// What is still to be done: a yes from the phone, or one given as the app closed, is not lost. What failed is not tried again by
    /// itself.
    #[must_use]
    pub fn owed(&self) -> Option<Owed> {
        self.does.as_ref()?;
        let done = self.done().is_some();
        let tried = self.events.iter().rposition(|e| [DONE, FAILED].contains(&e.kind.as_str()));
        let said = self.events.iter().rposition(|e| e.kind == YES);
        match self.state() {
            State::Yes if !done && tried < said => Some(Owed::Do),
            State::Yes => None,
            _ if done => Some(Owed::Undo),
            _ => None,
        }
    }

    /// Whether a yes to it makes the very change `deed` is, whatever is said of either.
    #[must_use]
    pub fn changes_as(&self, deed: &Deed) -> bool {
        self.does.as_ref().is_some_and(|d| (&d.kind, &d.of, &d.data) == (&deed.kind, &deed.of, &deed.data))
    }

    /// What was done for it and stands.
    #[must_use]
    pub fn done(&self) -> Option<&Event> {
        self.events.iter().rev().find(|e| [DONE, UNDONE].contains(&e.kind.as_str())).filter(|e| e.kind == DONE)
    }

    /// When the person last put it off, since which nothing has become of it.
    #[must_use]
    pub fn put_off(&self) -> Option<i64> {
        self.events.last().filter(|e| e.kind == LATER).map(|e| e.at)
    }

    /// The print of what the person is shown of it. An answer names it, and a phone signs it: one that was given to other words, or
    /// before more was found, is no answer to this.
    #[must_use]
    pub fn print(&self) -> String {
        let shown =
            Self { at: 0, by: Asker { who: self.by.who.clone(), ..none() }, events: Vec::new(), ..self.clone() };
        // It writes: there is no number in it but the times.
        sha256::hex_text(&kotlinx::encode(&shown, &JSON).unwrap_or_default())
    }

    /// `event` under it, later than what is there.
    #[must_use]
    pub(super) fn with(&self, event: Event) -> Self {
        let after = self.events.last().map_or(i64::MIN, |e| e.at.saturating_add(1));
        let mut next = self.clone();
        next.events.push(Event { at: event.at.max(after), ..event });
        next
    }
}

fn none() -> Asker {
    Asker { who: String::new(), run: String::new(), task: String::new() }
}

impl Tray {
    /// An empty one of `deck_id`.
    #[must_use]
    pub fn of(deck_id: &str) -> Self {
        Self { deck_id: deck_id.to_string(), questions: Map(Vec::new()) }
    }

    /// The question `id`.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&Question> {
        self.questions.0.iter().find(|(key, _)| key == id).map(|(_, q)| q)
    }

    /// Every question, in the order they were first asked.
    pub fn all(&self) -> impl DoubleEndedIterator<Item = &Question> {
        self.questions.0.iter().map(|(_, q)| q)
    }

    /// `question` in place of the one with its id, or after the others.
    #[must_use]
    pub(super) fn put(&self, question: Question) -> Self {
        let mut next = self.clone();
        match next.questions.0.iter_mut().find(|(key, _)| *key == question.id) {
            Some((_, held)) => *held = question,
            None => next.questions.0.push((question.id.clone(), question)),
        }
        next
    }

    /// Those that wait, as the person gets them: the oldest first, and what was put off after all that was not. One that would make the
    /// very change of another that was answered, asked in other words on another device, is not one of them.
    #[must_use]
    pub fn open(&self) -> Vec<&Question> {
        let mut open: Vec<&Question> = self.all().filter(|q| q.state() == State::Open).collect();
        open.retain(|q| !q.does.as_ref().is_some_and(|d| self.all().any(|o| o.answer().is_some() && o.changes_as(d))));
        open.sort_by(|a, b| {
            let (a, b) = ((a.put_off(), a.at, &a.id), (b.put_off(), b.at, &b.id));
            a.0.cmp(&b.0).then(a.1.cmp(&b.1)).then_with(|| kotlin::compare(a.2, b.2))
        });
        open
    }
}

const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

/// The file of a deck's, under `<data>/ai/`; of what belongs to none, for an empty `deck_id`.
#[must_use]
pub fn path(deck_id: &str) -> String {
    let safe = ai_memory::safe_id(deck_id);
    format!("{FOLDER}/{}.json", if kotlin::is_blank(&safe) { GENERAL } else { &safe })
}

/// As it is written.
///
/// # Errors
///
/// Never, for what these classes hold.
pub fn encode(tray: &Tray) -> Result<String, Failure> {
    kotlinx::encode(tray, &JSON)
}

/// None where it says nothing this version can read: whoever writes must not take that for an empty one.
#[must_use]
pub fn read(text: &str) -> Option<Tray> {
    kotlinx::decode(text, &JSON).ok()
}

/// The words of a claim, by which two are the same: without capitals, signs, spaces or articles. "not" is a word like any other.
#[must_use]
pub fn words(claim: &str) -> Vec<String> {
    let lower = kotlin::lowercase(claim);
    let words = lower.split(|c: char| !c.is_alphanumeric()).filter(|w| !["", "a", "an", "the"].contains(w));
    words.map(str::to_string).collect()
}

/// The id of what asks `claim` and would do `does`: the same on every device.
#[must_use]
pub fn id(claim: &str, does: Option<&Deed>) -> String {
    let deed = does.map(|d| [d.kind.as_str(), &d.of, &d.data].map(|part| format!("{}:{part}", part.len())).concat());
    let print = sha256::hex_text(&format!("{}\n{}", words(claim).join(" "), deed.unwrap_or_default()));
    format!("q-{}", &print[..20])
}

/// Two devices' trays as one: every question of either, and everything that became of it on either.
#[must_use]
pub fn join(mine: &Tray, theirs: &Tray) -> Tray {
    let mut out = theirs.questions.0.iter().fold(mine.clone(), |out, (id, q)| match out.get(id) {
        Some(held) => out.put(one(held, q)),
        None => out.put(q.clone()),
    });
    out.questions.0.sort_by(|(a, qa), (b, qb)| qa.at.cmp(&qb.at).then_with(|| kotlin::compare(a, b)));
    out
}

/// The same question asked on two devices: as it was asked first, with what either found and all that became of it.
fn one(a: &Question, b: &Question) -> Question {
    let asked = |q: &Question| {
        kotlinx::encode(
            &Question { pro: Vec::new(), con: Vec::new(), events: Vec::new(), outside: Vec::new(), ..q.clone() },
            &JSON,
        )
        .unwrap_or_default()
    };
    let first = if a.at.cmp(&b.at).then_with(|| kotlin::compare(&asked(a), &asked(b))).is_le() { a } else { b };
    let points = |of: fn(&Question) -> &Vec<Point>| laid(of(a).iter().chain(of(b)).cloned().collect());
    let mut events: Vec<Event> = Vec::new();
    for e in a.events.iter().chain(&b.events) {
        if !events.contains(e) {
            events.push(e.clone());
        }
    }
    let by = |x: &Event, y: &Event| {
        x.at.cmp(&y.at)
            .then_with(|| kotlin::compare(&x.on, &y.on))
            .then_with(|| kotlin::compare(&x.kind, &y.kind))
            .then_with(|| kotlin::compare(&x.words, &y.words))
    };
    events.sort_by(by);
    let outside = places(a.outside.iter().chain(&b.outside).cloned());
    Question { pro: points(|q| &q.pro), con: points(|q| &q.con), outside, events, ..first.clone() }
}

/// Points as they are kept, wherever they were brought together: by when each was brought, the same one once.
pub(super) fn laid(mut all: Vec<Point>) -> Vec<Point> {
    all.sort_by(|x, y| {
        x.at.cmp(&y.at)
            .then_with(|| kotlin::compare(&x.text, &y.text))
            .then_with(|| kotlin::compare(&x.from, &y.from))
            .then(x.outside.cmp(&y.outside))
    });
    distinct_by(all, |p| p.text.clone())
}

/// The places outside the app, in an order of their own.
pub(super) fn places(of: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut all = distinct(of);
    all.sort_by(|x, y| kotlin::compare(x, y));
    all
}
