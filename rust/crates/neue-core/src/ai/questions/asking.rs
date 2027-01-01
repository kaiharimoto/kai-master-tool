//! How a question comes into the tray and how the person answers it.

use crate::ai::questions::tray::{self, Asker, Deed, Event, Point, Question, State, Tray};
use crate::ai::web::one_line;
use crate::ai::{distinct, long_to_double, take};
use crate::kotlin;

/// How many of Ai's may wait for the person in one deck's tray. Nobody answers more than that over breakfast.
pub const MOST_OPEN: usize = 30;
/// How many of the app's own ([`tray::WROTE`]) may. They are counted apart, so that a night of writing leaves Ai room to ask; and the person is asked of
/// one run's at once.
pub const MOST_WROTE: usize = 100;
/// How much may stand for a claim, and against it.
pub const MOST_POINTS: usize = 8;
/// The longest line of Ai's, in characters.
pub const LINE: usize = 400;
/// The longest answer of the person's.
pub const ANSWER: usize = 2_000;
/// The longest change as data.
pub const DATA: usize = 40_000;

/// How many times the person says no on one matter, for one list of the deck, before no more is asked of it.
pub const MOST_NOES: usize = 2;

/// Two claims with so much of their words in common are taken for one matter.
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
    /// Ai's word on how it is another question than those [`Held::Alike`] named. The person is shown it.
    pub unlike: String,
}

/// What became of asking.
#[derive(Debug, Clone, PartialEq)]
pub enum Held {
    /// It waits now, under this id.
    New(Tray, String),
    /// It waited already. What was new of the evidence is added to it, as far as there was room: whether all of it is.
    Waits(Tray, String, bool),
    /// The person has answered it, by this question of theirs.
    Answered(State, String),
    /// Something is asked or answered already that reads like it: their ids. It is held only with a word on how it is another.
    Alike(Vec<String>),
    /// It was not taken, and why.
    Refused(String),
}

/// `ask` put in `tray` at `now`. **Never a second time what the person said no to**: not in other capitals, not on another device, not with other
/// words for the same change, and not with words put to it or left out. What is like it in another way, a card for a card, is held with the no
/// shown beside it, until there are [`MOST_NOES`] of them.
///
/// `tray` is the one of the deck the run is about, **which its caller takes from the run and never from what a model said**. What is about a deck is
/// never held in the tray of what belongs to none.
#[must_use]
pub fn hold(tray: &Tray, ask: &Ask, now: i64) -> Held {
    hold_beside(tray, ask, &[], now)
}

/// [`hold`], with the ids of the person's noes that are about a card it is about too ([`super::cards::noes`]). They stand beside it, and that is
/// all: nothing is refused for them, and they count for nothing in [`MOST_NOES`], or a card could never be asked about again.
#[must_use]
pub fn hold_beside(tray: &Tray, ask: &Ask, beside: &[String], now: i64) -> Held {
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
    let long = |d: &Deed| [&d.data, &d.was, &d.key].iter().any(|text| kotlin::length(text) > DATA);
    if ask.does.as_ref().is_some_and(long) {
        return Held::Refused("Nothing was held. The change is too long to be shown.".to_string());
    }
    let matter = Matter { tray, claim: &claim, does: ask.does.as_ref() };
    if let Some(q) = matter.answered() {
        return Held::Answered(tray.state(q), q.id.clone());
    }
    let id = tray::id(&claim, ask.does.as_ref());
    let unlike = line(&ask.unlike);
    if let Some(q) = matter.waits() {
        return again(tray, q, ask, (&unlike, beside), now);
    }
    let noes = matter.noes();
    let alike = matter.alike();
    let of_this_list = |q: &&&Question| q.does.as_ref().map(|d| &d.deck) == ask.does.as_ref().map(|d| &d.deck);
    let refused = alike.iter().filter(|q| tray.state(q) == State::No).count();
    if noes.iter().filter(of_this_list).count() + refused >= MOST_NOES {
        return Held::Refused(format!(
            "Nothing was held. The person has said no {MOST_NOES} times to questions like it. Leave it as it is until they bring it up."
        ));
    }
    if !alike.is_empty() && kotlin::is_blank(&unlike) {
        return Held::Alike(alike.iter().map(|q| q.id.clone()).collect());
    }
    // The same words, waiting without the change this has: one question, and the one with the change.
    let bare = tray
        .all()
        .find(|q| q.does.is_none() && tray.state(q) == State::Open && tray::words(&q.claim) == tray::words(&claim));
    let own = wrote(ask.does.as_ref());
    if bare.is_none() && !room(tray, own) {
        let most = if own { MOST_WROTE } else { MOST_OPEN };
        return Held::Refused(format!(
            "Nothing was held. {most} questions wait for the person already. Go on without this one, and leave what it is about as it is."
        ));
    }
    let brought = |of: fn(&Question) -> &Vec<Point>, more: &[Point]| points(bare.map_or(&[], |q| of(q)), more, now).0;
    let question = Question {
        id: id.clone(),
        at: now,
        why,
        pro: brought(|q| &q.pro, &ask.pro),
        con: brought(|q| &q.con, &ask.con),
        changes,
        does: ask.does.clone(),
        by: ask.by.clone(),
        outside: tray::places(ask.outside.iter().map(|o| line(o)).chain(bare.iter().flat_map(|q| q.outside.clone()))),
        unlike: if alike.is_empty() && beside.is_empty() { String::new() } else { unlike },
        like: tray::places(noes.iter().chain(&alike).map(|q| q.id.clone()).chain(beside.iter().cloned())),
        events: Vec::new(),
        claim,
    };
    let next = bare
        .map_or_else(|| tray.clone(), |q| drop(tray, &q.id, "It was asked again with the change it would make.", now));
    Held::New(next.put(question), id)
}

fn wrote(does: Option<&Deed>) -> bool {
    does.is_some_and(|d| d.kind == tray::WROTE)
}

/// Whether one question more may wait in `tray`: one of the app's `own`, about what a swarm wrote, or one of Ai's.
#[must_use]
pub fn room(tray: &Tray, own: bool) -> bool {
    let waits = tray.open().into_iter().filter(|q| wrote(q.does.as_ref()) == own).count();
    waits < if own { MOST_WROTE } else { MOST_OPEN }
}

/// It waits already, or was dropped.
fn again(tray: &Tray, q: &Question, ask: &Ask, (unlike, beside): (&str, &[String]), now: i64) -> Held {
    let outside = q.outside.iter().cloned().chain(ask.outside.iter().map(|o| one_line::flat(o, LINE)));
    let ((pro, all_for), (con, all_against)) = (points(&q.pro, &ask.pro, now), points(&q.con, &ask.con, now));
    let like = tray::places(q.like.iter().chain(beside).cloned());
    // Its word on how it is another is asked for once, and may come now. One that is there stands.
    let unlike = if kotlin::is_blank(&q.unlike) && !like.is_empty() { unlike.to_string() } else { q.unlike.clone() };
    let next = Question { pro, con, outside: tray::places(outside), like, unlike, ..q.clone() };
    let next = if q.state() == State::Dropped { next.with(event(tray::ASKED, "", now)) } else { next };
    Held::Waits(tray.put(next), q.id.clone(), all_for && all_against)
}

/// What is asked, held against what the tray has.
struct Matter<'a> {
    tray: &'a Tray,
    claim: &'a str,
    does: Option<&'a Deed>,
}

impl<'a> Matter<'a> {
    fn same_change(&self, q: &Question) -> bool {
        self.does.is_some_and(|deed| q.changes_as(deed))
    }

    fn same_words(&self, q: &Question) -> bool {
        tray::words(&q.claim) == tray::words(self.claim)
    }

    /// The question that answers this one. The same change does; and the same words, unless each would make a change of its own. A no holds for
    /// them with words put to them or left out too. A yes to words is none to a change the person was not shown.
    fn answered(&self) -> Option<&'a Question> {
        let words_alone = |q: &Question| q.does.is_none() || self.does.is_none();
        let of = |q: &&Question| match self.tray.state(q) {
            State::No => self.same_change(q) || words_alone(q) && (self.same_words(q) || within(&q.claim, self.claim)),
            State::Yes => self.same_change(q) || self.same_words(q) && self.does.is_none(),
            State::Open | State::Dropped => false,
        };
        self.tray.all().find(of)
    }

    /// The question that waits, or was dropped, and is this one.
    fn waits(&self) -> Option<&'a Question> {
        let of = |q: &&Question| self.same_change(q) || self.same_words(q) && self.does.is_none();
        let mut all: Vec<&Question> = self.tray.all().filter(of).collect();
        all.sort_by_key(|q| self.tray.state(q) != State::Open);
        all.first().copied()
    }

    /// What the person said no to on the same matter: another change of the same thing.
    fn noes(&self) -> Vec<&'a Question> {
        let of = |q: &&Question| {
            let matter = |a: &Deed, b: &Deed| (&a.kind, &a.of) == (&b.kind, &b.of);
            q.does.as_ref().zip(self.does).is_some_and(|(a, b)| matter(a, b)) && self.tray.state(q) == State::No
        };
        self.tray.all().filter(of).collect()
    }

    /// What is asked or answered in much the same words, where the two are not told apart by the change each would make.
    fn alike(&self) -> Vec<&'a Question> {
        let of = |q: &&Question| {
            !(q.does.is_some() && self.does.is_some())
                && self.tray.state(q) != State::Dropped
                && !self.same_words(q)
                && alike(&q.claim, self.claim)
        };
        self.tray.all().filter(of).collect()
    }
}

/// What was there, and what of `more` says something else, as far as there is room; and whether there was for all of it.
fn points(there: &[Point], more: &[Point], now: i64) -> (Vec<Point>, bool) {
    let mut all = there.to_vec();
    let mut whole = true;
    for p in more {
        let (text, from) = (one_line::flat(&p.text, LINE), one_line::flat(&p.from, LINE));
        if kotlin::is_blank(&text) {
            continue;
        }
        let known = all.iter().any(|held| held.text == text);
        // One already there may be known now to have been read outside.
        if known || all.len() < MOST_POINTS {
            all.push(Point { text, from, outside: p.outside, at: now });
        } else {
            whole = false;
        }
        all = tray::laid(all);
    }
    (all, whole)
}

/// Words that turn a claim round. "t" is what is left of "isn't".
const TURNS: [&str; 10] = ["not", "no", "never", "nobody", "nothing", "none", "without", "t", "cannot", "neither"];

/// One is the other with words put to it: its own stand in the other in their order, each as often, and none that was put to it turns it round or
/// gives a number another worth. What wins over what, and how many of which, are said by the order alone.
#[must_use]
pub fn within(a: &str, b: &str) -> bool {
    let (words_a, words_b) = (tray::words(a), tray::words(b));
    let (short, long) = if words_a.len() <= words_b.len() { (&words_a, &words_b) } else { (&words_b, &words_a) };
    let mut left = short.iter().peekable();
    let more = long.iter().filter(|w| left.next_if_eq(w).is_none());
    let turned = more.filter(|w| TURNS.contains(&w.as_str()) || tray::is_sign(w)).count() > 0;
    alike(a, b) && !turned && left.next().is_none()
}

/// Most of their words are the same.
fn alike(a: &str, b: &str) -> bool {
    let (a, b) = (distinct(tray::words(a)), distinct(tray::words(b)));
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
        to: String::new(),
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
/// Why it was not taken: it is not there, was answered already, needs no answer, or says something else by now. A letter that comes a second time
/// is one of these.
pub fn answer(tray: &Tray, id: &str, print: &str, yes: bool, why: &str, here: &Here) -> Result<Tray, String> {
    let q = tray.get(id).ok_or(GONE)?;
    match tray.state(q) {
        State::Yes => return Err("You said yes to that already.".to_string()),
        State::No => return Err("You said no to that already.".to_string()),
        State::Dropped => return Err("That needs no answer any more.".to_string()),
        State::Open => {}
    }
    if q.print() != print {
        return Err("That question is not as you were shown it any more. Read it once more.".to_string());
    }
    let word = said(if yes { tray::YES } else { tray::NO }, why, here);
    Ok(tray.put(q.with(Event { to: print.to_string(), ..word })))
}

/// **The person takes their answer back**, to this and to whatever would make the same change: it waits again. What a yes did is undone by the device
/// that did it.
///
/// # Errors
///
/// It is not there, or has no answer.
pub fn take_back(tray: &Tray, id: &str, here: &Here) -> Result<Tray, String> {
    let q = tray.get(id).ok_or(GONE)?;
    let answered: Vec<&Question> = std::iter::once(q).chain(tray.twins(q)).filter(|q| q.answer().is_some()).collect();
    if answered.is_empty() {
        return Err("That question has no answer to take back.".to_string());
    }
    Ok(answered.iter().fold(tray.clone(), |tray, q| tray.put(q.with(said(tray::BACK, "", here)))))
}

/// The app asks the question `id` again, for the person's no to it could not be carried out: it waits, and their no stands beside it until they say
/// another word ([`Tray::refused`]). The same tray where they said none.
#[must_use]
pub fn reopen(tray: &Tray, id: &str, now: i64) -> Tray {
    let Some(q) = tray.get(id) else { return tray.clone() };
    let noes = std::iter::once(q).chain(tray.twins(q)).filter(|q| q.state() == State::No);
    noes.fold(tray.clone(), |tray, q| tray.put(q.with(event(tray::REOPENED, "", now))))
}

/// **The person puts it off**: after all the others.
///
/// # Errors
///
/// It is not there, or does not wait.
pub fn later(tray: &Tray, id: &str, here: &Here) -> Result<Tray, String> {
    let q = tray.get(id).filter(|q| tray.state(q) == State::Open).ok_or(GONE)?;
    Ok(tray.put(q.with(said(tray::LATER, "", here))))
}

/// It needs no answer any more, for `why`. The same tray where it does not wait: the person's word is never dropped.
#[must_use]
pub fn drop(tray: &Tray, id: &str, why: &str, now: i64) -> Tray {
    match tray.get(id).filter(|q| tray.state(q) == State::Open) {
        Some(q) => tray.put(q.with(event(tray::DROPPED, &one_line::flat(why, LINE), now))),
        None => tray.clone(),
    }
}

/// What came of carrying an answer out, on this device: done and what was made, failed and why, or undone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Became {
    /// Done: what was made or changed.
    Done(Vec<String>),
    /// It could not be done, or not undone.
    Failed(String),
    /// Undone.
    Undone,
}

/// `became` written under `id` with the device it was on, for every device to show.
#[must_use]
pub fn became(tray: &Tray, id: &str, became: &Became, here: &Here) -> Tray {
    let Some(q) = tray.get(id) else { return tray.clone() };
    let next = match became {
        Became::Done(made) => Event { made: made.clone(), ..said(tray::DONE, "", here) },
        Became::Failed(why) => said(tray::FAILED, &one_line::flat(why, LINE), here),
        Became::Undone => said(tray::UNDONE, "", here),
    };
    tray.put(q.with(next))
}
