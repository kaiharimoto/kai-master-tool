//! A question as it is kept, `ai/questions/<deck>.json`: what was asked, and under it, line by line, what became of it.
//!
//! Its own file, deleted with the deck. Two devices' are joined by [`join`], in any order and as often as one likes.
//!
//! **The file shows, and sets nothing going.** Anything that can write where a person's devices sync can write one. What a yes does is done where
//! it was pressed, by that device's own record ([`super::doing`]); a yes counts for the words and the change it was given to and no others.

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
/// The app asks again what the person said no to, for their no could not be carried out. Their word is a no until they say another.
pub const REOPENED: &str = "reopened";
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
        /// What it comes to: the same for every way of writing the same change (cards, counts, plan, scope), as its owner works it out. By
        /// this two changes are one.
        "key" => pub key: String,
        /// What stands there now, in the form of `data`, so that both are shown side by side.
        "was" => pub was: String = String::new(),
        /// The deck's print as it was asked.
        "deck" => pub deck: String = String::new(),
    }
}

/// The kind of a question the app asks by itself: whether what a crew wrote after reading outside the app stays.
pub const WROTE: &str = "crew-write";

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
        /// The print of the question as the person was shown it, with a yes or a no.
        "to" => pub to: String = String::new(),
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
        /// The earlier questions it is like, by their ids, as the app found them.
        "like" => pub like: Vec<String> = Vec::new(),
        /// Ai's word on how it is another. It is shown, and opens nothing.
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

/// The person's word.
fn is_theirs(e: &Event) -> bool {
    [YES, NO, BACK].contains(&e.kind.as_str())
}

/// What an answer is given on top of: their word, or that it is asked again.
fn is_answer(e: &Event) -> bool {
    is_theirs(e) || e.kind == REOPENED
}

impl Question {
    /// Where it stands by itself ([`Tray::state`] asks the others too). A no stands whatever was found since. A yes stands for what the
    /// person was shown, and is none for anything else.
    #[must_use]
    pub fn state(&self) -> State {
        let step = |state, (at, e): (usize, &Event)| match (e.kind.as_str(), state) {
            (YES, _) if e.to == self.print_before(at) => State::Yes,
            (NO, _) => State::No,
            (BACK, _) | (ASKED, State::Dropped) | (REOPENED, State::No) => State::Open,
            (DROPPED, State::Open) => State::Dropped,
            _ => state,
        };
        self.events.iter().enumerate().fold(State::Open, step)
    }

    /// The person's answer, where one stands.
    #[must_use]
    pub fn answer(&self) -> Option<&Event> {
        let word = match self.state() {
            State::Yes => YES,
            State::No => NO,
            State::Open | State::Dropped => return None,
        };
        self.events.iter().rev().find(|e| e.kind == word)
    }

    /// The yes that no longer counts, more having been found or its words being others now: it is asked again, and this is said.
    #[must_use]
    pub fn lapsed(&self) -> Option<&Event> {
        let last = self.events.iter().rev().find(|e| is_answer(e))?;
        (last.kind == YES && self.state() == State::Open).then_some(last)
    }

    /// What was brought since `event`, for and against.
    #[must_use]
    pub fn since(&self, event: &Event) -> Vec<&Point> {
        self.pro.iter().chain(&self.con).filter(|p| p.at > event.at).collect()
    }

    /// The last thing that was done for it, undone or failed, on whatever device: to be shown.
    #[must_use]
    pub fn became(&self) -> Option<&Event> {
        self.events.iter().rev().find(|e| [DONE, UNDONE, FAILED].contains(&e.kind.as_str()))
    }

    /// Whether a yes to it makes the very change `deed` is, whatever is said of either.
    #[must_use]
    pub fn changes_as(&self, deed: &Deed) -> bool {
        self.does.as_ref().is_some_and(|d| (&d.kind, &d.of, &d.key) == (&deed.kind, &deed.of, &deed.key))
    }

    /// When the person last put it off, since which nothing has become of it.
    #[must_use]
    pub fn put_off(&self) -> Option<i64> {
        self.events.last().filter(|e| e.kind == LATER).map(|e| e.at)
    }

    /// It with no more of what became of it than a phone shows and signs: the person's last word, and the last thing that was done for it.
    #[must_use]
    pub fn told(&self) -> Self {
        let last = self.events.iter().rev().find(|e| is_answer(e));
        let events = self.events.iter().filter(|e| Some(*e) == last || Some(*e) == self.became()).cloned().collect();
        Self { events, ..self.clone() }
    }

    /// The print of what the person is shown of it now. An answer names it, and a phone signs it. The person's last word is in it, so that a
    /// letter that comes twice is no answer the second time, though they took the first back between.
    #[must_use]
    pub fn print(&self) -> String {
        self.print_before(self.events.len())
    }

    /// The print it had with no more than its first `events`.
    fn print_before(&self, events: usize) -> String {
        let last = self.events[..events].iter().rev().find(|e| is_answer(e));
        // In the order of their words, and without when each came: a join may lay them otherwise.
        let bare = |points: &[Point]| {
            let mut all: Vec<Point> = points.iter().map(|p| Point { at: 0, ..p.clone() }).collect();
            all.sort_by(|a, b| kotlin::compare(&a.text, &b.text));
            all
        };
        let shown = Self {
            at: 0,
            pro: bare(&self.pro),
            con: bare(&self.con),
            by: Asker { who: self.by.who.clone(), run: String::new(), task: String::new() },
            events: last.cloned().into_iter().collect(),
            ..self.clone()
        };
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

/// Whether an entry's id is its own.
fn is_sound((key, q): &(String, Question)) -> bool {
    *key == q.id && q.id == id(&q.claim, q.does.as_ref())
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
        self.all().find(|q| q.id == id)
    }

    /// Every question, in the order they were first asked. One whose id is not made of what it asks was written by nobody who asks: it is left in
    /// the file, and is none.
    pub fn all(&self) -> impl DoubleEndedIterator<Item = &Question> {
        self.questions.0.iter().filter(|entry| is_sound(entry)).map(|(_, q)| q)
    }

    /// The others that would make the very change `q` would.
    pub fn twins<'a>(&'a self, q: &'a Question) -> impl Iterator<Item = &'a Question> {
        let same = |o: &Question| o.id != q.id && q.does.as_ref().is_some_and(|deed| o.changes_as(deed));
        // Its id is worked out last: of a few, and not of all.
        self.questions.0.iter().filter(move |entry| same(&entry.1) && is_sound(entry)).map(|(_, q)| q)
    }

    /// Where `q` stands among those that would make the same change, asked in other words on a device that had not heard of it: a no to any
    /// of them is a no to the change, and a yes to one answers all.
    #[must_use]
    pub fn state(&self, q: &Question) -> State {
        let states: Vec<State> = std::iter::once(q).chain(self.twins(q)).map(Question::state).collect();
        let any = |state| states.contains(&state);
        if any(State::No) {
            State::No
        } else if any(State::Yes) {
            State::Yes
        } else {
            q.state()
        }
    }

    /// Whether the person's last word on `q`, or on the same change in other words, is a no: also while the app asks it again ([`REOPENED`]).
    #[must_use]
    pub fn refused(&self, q: &Question) -> bool {
        let no = |q: &Question| q.events.iter().rev().find(|e| is_theirs(e)).is_some_and(|e| e.kind == NO);
        // A yes to any of them is their newer word: one that stands beside a no would be none.
        match self.state(q) {
            State::No => true,
            State::Yes => false,
            State::Open | State::Dropped => std::iter::once(q).chain(self.twins(q)).any(no),
        }
    }

    /// The person's word on `q`, or on the same change in other words.
    #[must_use]
    pub fn answer<'a>(&'a self, q: &'a Question) -> Option<&'a Event> {
        let state = self.state(q);
        let same = std::iter::once(q).chain(self.twins(q));
        same.filter(|o| o.state() == state).find_map(Question::answer)
    }

    /// `question` in place of the one with its id, or after the others.
    #[must_use]
    pub(super) fn put(&self, question: Question) -> Self {
        let mut next = self.clone();
        match next.questions.0.iter_mut().find(|(key, _)| *key == question.id) {
            Some(held) => held.1 = question,
            None => next.questions.0.push((question.id.clone(), question)),
        }
        next
    }

    /// Those that wait, as the person gets them: the oldest first, and what was put off after all that was not. Of two that would make the
    /// same change the first.
    #[must_use]
    pub fn open(&self) -> Vec<&Question> {
        let mut open: Vec<&Question> = self.all().filter(|q| self.state(q) == State::Open).collect();
        open.sort_by(|a, b| {
            let (a, b) = ((a.put_off(), a.at, &a.id), (b.put_off(), b.at, &b.id));
            a.0.cmp(&b.0).then(a.1.cmp(&b.1)).then_with(|| kotlin::compare(a.2, b.2))
        });
        let mut first: Vec<&Question> = Vec::new();
        for q in open {
            if !first.iter().any(|f| q.does.as_ref().is_some_and(|deed| f.changes_as(deed))) {
                first.push(q);
            }
        }
        first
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

/// The signs that say something between or beside words.
const SIGNS: &str = "<>=+%\u{d7}\u{2264}\u{2265}\u{2260}\u{2192}\u{2190}";

/// Whether a word of [`words`] is a sign.
pub(super) fn is_sign(word: &str) -> bool {
    word == "-" || word == "/" || word.chars().all(|c| SIGNS.contains(c))
}

/// **Never changed**: every question's id is made of these, and with other words each that is kept would be nobody's, its no forgotten with it.
///
/// The words of a claim, by which two are the same: without capitals, articles, spaces and the marks of a sentence. A number keeps its point
/// and its minus, and a sign that says something is a word: "3 > 2" is not "3 < 2". So is "not".
#[must_use]
pub fn words(claim: &str) -> Vec<String> {
    let text: Vec<char> = kotlin::lowercase(claim).chars().collect();
    let digit = |at: Option<usize>| at.and_then(|at| text.get(at)).is_some_and(char::is_ascii_digit);
    let letter = |at: Option<usize>| at.and_then(|at| text.get(at)).is_some_and(|c| c.is_alphabetic());
    let mut words: Vec<String> = Vec::new();
    let mut word = String::new();
    for (at, c) in text.iter().copied().enumerate() {
        let (before, after) = (at.checked_sub(1), Some(at + 1));
        let within = digit(before) && digit(after);
        if c.is_alphanumeric() || c == '.' && within {
            word.push(c);
            continue;
        }
        // A thousand's comma is none of the number.
        if c == ',' && within {
            continue;
        }
        words.push(std::mem::take(&mut word));
        let minus = ['-', '\u{2212}'].contains(&c) && digit(after) && !letter(before);
        if minus {
            words.push("-".to_string());
        } else if SIGNS.contains(c) || c == '/' && within {
            words.push(c.to_string());
        }
    }
    words.push(word);
    words.retain(|w| !["", "a", "an", "the"].contains(&w.as_str()));
    words
}

/// The id of what asks `claim` and would do `does`: the same on every device.
#[must_use]
pub fn id(claim: &str, does: Option<&Deed>) -> String {
    let deed = does.map(|d| [d.kind.as_str(), &d.of, &d.key].map(|part| format!("{}:{part}", part.len())).concat());
    let print = sha256::hex_text(&format!("{}\n{}", words(claim).join(" "), deed.unwrap_or_default()));
    format!("q-{}", &print[..20])
}

/// Two devices' trays as one: every question of either, and everything that became of it on either.
#[must_use]
pub fn join(mine: &Tray, theirs: &Tray) -> Tray {
    let mut out = mine.clone();
    for (id, q) in &theirs.questions.0 {
        match out.questions.0.iter_mut().find(|(key, _)| key == id) {
            Some(held) => held.1 = one(id, &held.1, q),
            None => out.questions.0.push((id.clone(), q.clone())),
        }
    }
    out.questions.0.sort_by(|(a, qa), (b, qb)| qa.at.cmp(&qb.at).then_with(|| kotlin::compare(a, b)));
    out
}

/// The same question asked on two devices: as it was asked first, with what either found and all that became of it.
fn one(key: &str, a: &Question, b: &Question) -> Question {
    let asked = |q: &Question| {
        kotlinx::encode(
            &Question {
                pro: Vec::new(),
                con: Vec::new(),
                events: Vec::new(),
                outside: Vec::new(),
                like: Vec::new(),
                unlike: String::new(),
                ..q.clone()
            },
            &JSON,
        )
        .unwrap_or_default()
    };
    // One whose words are not those its key is made of, or that stands under another's, is none, whenever it says it was asked: it never stands
    // over one that is.
    let own = |q: &Question| q.id == key && key == id(&q.claim, q.does.as_ref());
    let by = own(b).cmp(&own(a)).then(a.at.cmp(&b.at)).then_with(|| kotlin::compare(&asked(a), &asked(b)));
    let first = if by.is_le() { a } else { b };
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
            .then_with(|| kotlin::compare(&x.via, &y.via))
            .then_with(|| kotlin::compare(&x.to, &y.to))
            .then_with(|| kotlin::compare(&x.made.join("\n"), &y.made.join("\n")))
    };
    events.sort_by(by);
    let outside = places(a.outside.iter().chain(&b.outside).cloned());
    let like = places(a.like.iter().chain(&b.like).cloned());
    // Ai's word on how it is another may have come on one of them alone.
    let mut said: Vec<&String> = [&a.unlike, &b.unlike].into_iter().filter(|w| !kotlin::is_blank(w)).collect();
    said.sort_by(|x, y| kotlin::compare(x, y));
    let unlike = said.first().map(|w| (*w).clone()).unwrap_or_default();
    Question { pro: points(|q| &q.pro), con: points(|q| &q.con), outside, events, like, unlike, ..first.clone() }
}

/// Points as they are kept, wherever they were brought together: the same words once, as read outside the app where they were anywhere, then as
/// they were first brought; and all of them by when each was.
pub(super) fn laid(mut all: Vec<Point>) -> Vec<Point> {
    all.sort_by(|x, y| y.outside.cmp(&x.outside).then(x.at.cmp(&y.at)).then_with(|| kotlin::compare(&x.from, &y.from)));
    let mut once = distinct_by(all, |p| p.text.clone());
    once.sort_by(|x, y| x.at.cmp(&y.at).then_with(|| kotlin::compare(&x.text, &y.text)));
    once
}

/// The places outside the app, or the ids a question stands beside, in an order of their own: joined in any order they come to the same.
pub(super) fn places(of: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut all = distinct(of);
    all.sort_by(|x, y| kotlin::compare(x, y));
    all
}
