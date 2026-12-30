//! How a question comes into the tray and how the person answers it.

use crate::ai::questions::tray::{self, Asker, Deed, Event, Point, Question, State, Tray};
use crate::ai::web::one_line;
use crate::ai::{distinct, long_to_double, take};
use crate::kotlin;

/// How many may wait for the person in one deck's tray. Nobody answers more than that over breakfast.
pub const MOST_OPEN: usize = 30;
/// How much may stand for a claim, and against it.
pub const MOST_POINTS: usize = 8;
/// The longest line of Ai's, in characters.
pub const LINE: usize = 400;
/// The longest answer of the person's.
pub const ANSWER: usize = 2_000;
/// The longest change as data.
pub const DATA: usize = 40_000;

/// Two claims with so much of their words in common are taken for the same until Ai says how they are not.
const ALIKE: f64 = 0.6;

/// What Ai, or a check of the app's, asks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ask {
    /// What the person says yes or no to.
    pub claim: String,
    /// Why it is thought so.
    pub why: String,
    /// What speaks for it.
    pub pro: Vec<Point>,
    /// What speaks against it.
    pub con: Vec<Point>,
    /// What a yes would change.
    pub changes: String,
    /// The same as data.
    pub does: Option<Deed>,
    /// Who asks, by the app's own knowledge.
    pub by: Asker,
    /// What the asker read outside the app.
    pub outside: Vec<String>,
    /// How it is another question than those [`Held::Alike`] named.
    pub unlike: String,
}

/// What became of asking.
#[derive(Debug, Clone, PartialEq)]
pub enum Held {
    /// It waits now, under this id.
    New(Tray, String),
    /// It waited already. What was new of the evidence is added to it.
    Waits(Tray, String),
    /// The person has answered it: here is their word.
    Answered(State, Event),
    /// It reads like one or more there: their ids. It is held only when Ai says how it is another.
    Alike(Vec<String>),
    /// It was not taken, and why.
    Refused(String),
}

/// `ask` put in `tray` at `now`. **Never a second time what the person has answered**: not in other capitals, not on another device,
/// not with other words for the same change.
#[must_use]
pub fn hold(tray: &Tray, ask: &Ask, now: i64) -> Held {
    let line = |text: &str| one_line::flat(text, LINE);
    let (claim, why, changes) = (line(&ask.claim), line(&ask.why), line(&ask.changes));
    let missing = [
        (tray::words(&claim).is_empty(), "the claim: one sentence the person can say yes or no to"),
        (kotlin::is_blank(&why), "why you think so"),
        (kotlin::is_blank(&changes), "what a yes would change"),
    ];
    if let Some((_, what)) = missing.iter().find(|(is, _)| *is) {
        return Held::Refused(format!("Nothing was held. A question needs {what}."));
    }
    if ask.does.as_ref().is_some_and(|d| kotlin::length(&d.data) > DATA || kotlin::length(&d.was) > DATA) {
        return Held::Refused("Nothing was held. The change is too long to be shown.".to_string());
    }
    let id = tray::id(&claim, ask.does.as_ref());
    let same = tray.all().find(|q| q.id == id).or_else(|| tray.all().find(|q| is_same(q, &claim, ask.does.as_ref())));
    if let Some(q) = same {
        return again(tray, q, ask, now);
    }
    let unlike = line(&ask.unlike);
    let alike: Vec<String> =
        tray.all().filter(|q| is_alike(q, &claim, ask.does.as_ref())).map(|q| q.id.clone()).collect();
    if !alike.is_empty() && kotlin::is_blank(&unlike) {
        return Held::Alike(alike);
    }
    if tray.open().len() >= MOST_OPEN {
        return Held::Refused(format!(
            "Nothing was held. {MOST_OPEN} questions wait for the person already. Go on without this one, and leave what it is about as it is."
        ));
    }
    let question = Question {
        id: id.clone(),
        at: now,
        claim,
        why,
        pro: points(&[], &ask.pro, now),
        con: points(&[], &ask.con, now),
        changes,
        does: ask.does.clone(),
        by: ask.by.clone(),
        outside: tray::places(ask.outside.iter().map(|o| line(o))),
        unlike: if alike.is_empty() { String::new() } else { unlike },
        events: Vec::new(),
    };
    Held::New(tray.put(question), id)
}

/// It is there already.
fn again(tray: &Tray, q: &Question, ask: &Ask, now: i64) -> Held {
    if let Some(answer) = q.answer() {
        return Held::Answered(q.state(), answer.clone());
    }
    let mut outside = q.outside.clone();
    outside.extend(ask.outside.iter().map(|o| one_line::flat(o, LINE)));
    let next = Question {
        pro: points(&q.pro, &ask.pro, now),
        con: points(&q.con, &ask.con, now),
        outside: tray::places(outside),
        ..q.clone()
    };
    let next = if q.state() == State::Dropped { next.with(event(tray::ASKED, "", now)) } else { next };
    Held::Waits(tray.put(next), q.id.clone())
}

/// What was there, and what of `more` says something else, as far as there is room.
fn points(there: &[Point], more: &[Point], now: i64) -> Vec<Point> {
    let mut all = there.to_vec();
    for p in more {
        let (text, from) = (one_line::flat(&p.text, LINE), one_line::flat(&p.from, LINE));
        if all.len() < MOST_POINTS && !kotlin::is_blank(&text) && !all.iter().any(|held| held.text == text) {
            all.push(Point { text, from, outside: p.outside, at: now });
        }
    }
    tray::laid(all)
}

/// The very change it would make, whatever is said of it; or the very words, unless each would make a change of its own.
fn is_same(q: &Question, claim: &str, does: Option<&Deed>) -> bool {
    match (&q.does, does) {
        (Some(_), Some(deed)) => q.changes_as(deed),
        _ => tray::words(&q.claim) == tray::words(claim),
    }
}

/// Most of their words are the same. Two that would each make a change of their own are told apart by that.
fn is_alike(q: &Question, claim: &str, does: Option<&Deed>) -> bool {
    if (q.does.is_some() && does.is_some()) || q.state() == State::Dropped {
        return false;
    }
    let (a, b) = (distinct(tray::words(&q.claim)), distinct(tray::words(claim)));
    let both = a.iter().filter(|w| b.contains(w)).count();
    let number = |n: usize| i64::try_from(n).map_or(0.0, long_to_double);
    number(both) >= ALIKE * number(a.len() + b.len() - both)
}

/// Where and when the person says something.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Here<'a> {
    /// When.
    pub now: i64,
    /// This device, or the phone that signed.
    pub on: &'a str,
    /// "desk" or "phone".
    pub via: &'a str,
}

fn event(kind: &str, words: &str, now: i64) -> Event {
    Event {
        at: now,
        kind: kind.to_string(),
        words: words.to_string(),
        on: String::new(),
        via: String::new(),
        made: Vec::new(),
    }
}

fn said(kind: &str, words: &str, here: &Here) -> Event {
    let words = take(kotlin::trim(words), ANSWER);
    Event { on: here.on.to_string(), via: here.via.to_string(), ..event(kind, &words, here.now) }
}

/// There is no such question.
const GONE: &str = "That question is not here any more.";

/// **The person's yes or no** to the question `id` as they were shown it (`print`), with their own words, which may be none.
///
/// # Errors
///
/// Why it was not taken: it is not there, was answered already, needs no answer, or says something else by now.
pub fn answer(tray: &Tray, id: &str, print: &str, yes: bool, why: &str, here: &Here) -> Result<Tray, String> {
    let q = tray.get(id).ok_or(GONE)?;
    match q.state() {
        State::Yes => return Err("You said yes to that already.".to_string()),
        State::No => return Err("You said no to that already.".to_string()),
        State::Dropped => return Err("That needs no answer any more.".to_string()),
        State::Open => {}
    }
    if q.print() != print {
        return Err("More was found on that question since you were shown it. Read it once more.".to_string());
    }
    Ok(tray.put(q.with(said(if yes { tray::YES } else { tray::NO }, why, here))))
}

/// **The person takes their answer back**: it waits again, and what a yes had done is owed its undoing.
///
/// # Errors
///
/// It is not there, or has no answer.
pub fn take_back(tray: &Tray, id: &str, here: &Here) -> Result<Tray, String> {
    let q = tray.get(id).ok_or(GONE)?;
    q.answer().ok_or("That question has no answer to take back.")?;
    Ok(tray.put(q.with(said(tray::BACK, "", here))))
}

/// **The person puts it off**: after all the others.
///
/// # Errors
///
/// It is not there, or does not wait.
pub fn later(tray: &Tray, id: &str, here: &Here) -> Result<Tray, String> {
    let q = tray.get(id).filter(|q| q.state() == State::Open).ok_or(GONE)?;
    Ok(tray.put(q.with(said(tray::LATER, "", here))))
}

/// It needs no answer any more, for `why`. The same tray where it does not wait: the person's word is never dropped.
#[must_use]
pub fn drop(tray: &Tray, id: &str, why: &str, now: i64) -> Tray {
    match tray.get(id).filter(|q| q.state() == State::Open) {
        Some(q) => tray.put(q.with(event(tray::DROPPED, &one_line::flat(why, LINE), now))),
        None => tray.clone(),
    }
}

/// What came of what was owed ([`Question::owed`]): done and what was made, failed and why, or undone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Became {
    /// Done: what was made or changed.
    Done(Vec<String>),
    /// It could not be.
    Failed(String),
    /// Undone.
    Undone,
}

/// `became` written under `id`; the same tray where nothing was owed.
#[must_use]
pub fn became(tray: &Tray, id: &str, became: &Became, now: i64) -> Tray {
    use tray::Owed;
    let Some(q) = tray.get(id) else { return tray.clone() };
    let next = match (q.owed(), became) {
        (Some(Owed::Do), Became::Done(made)) => Event { made: made.clone(), ..event(tray::DONE, "", now) },
        (Some(Owed::Do), Became::Failed(why)) => event(tray::FAILED, &one_line::flat(why, LINE), now),
        (Some(Owed::Undo), Became::Undone) => event(tray::UNDONE, "", now),
        _ => return tray.clone(),
    };
    tray.put(q.with(next))
}
