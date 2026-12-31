//! What a field holds and what the input method believes it holds, kept as one. They change apart: a keyboard's own letters are written
//! here, the soft keyboard's there, and each hears of the other later, by a second or more on a slow phone.
//!
//! `GameTextInput`'s own road between them cannot keep them so. It says what the input method holds with no word of what that was made
//! from; both ways go through one place that holds the last state alone, so two are read as one; it says the same again each time the
//! input method begins anew, which every telling makes it do; and a telling may give no word at all. So neither its order nor the clock
//! says whether a state is the person's or an old one (B1431). `NeueActivity.wrote` says it instead: each telling has a number, the
//! activity's thread takes one after the other, and every word that comes back has the number of the telling it was made from, in a row
//! that drops none. The first word after a telling is what the input method then holds; what differs after it, the person did.
//!
//! None of it helps a letter the input method never got to write. Android hands it a keyboard's keys before the app, Android 16's keeps
//! them once it has begun, and what it writes to a connection a telling has just replaced is dropped. So where a letter is a key they go
//! past it (`NeueActivity.goesStraight`).
//!
//! What stays open: that same loss in a language made of several keys to a letter, whose keys the input method has to have (B1437); a
//! letter of a keyboard's and one of the soft keyboard's in the same moment may stand in either order; and what the input method puts in
//! another word's place, as it corrects one, is let go of where the person has gone to another field meanwhile.

use std::collections::VecDeque;
use std::sync::{Mutex, PoisonError};

use crate::text::{self, Held};

/// What the input method says it holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    /// The telling it was made from.
    pub telling: i64,
    /// Its words, and what of them is chosen.
    pub held: Held,
    /// What of them it is still making.
    pub composing: Option<(usize, usize)>,
    /// When the last finger came that the activity had heard of by then, in milliseconds: what is said is the later.
    pub after: i64,
}

/// What the input method said since the app's thread last looked, in its order.
static SAID: Mutex<VecDeque<Said>> = Mutex::new(VecDeque::new());

/// `Rust.wrote(telling, text, from, to, making, made, after)`: the places as Java counts them.
pub fn wrote(telling: i64, text: String, (from, to): (i32, i32), (making, made): (i32, i32), after: i64) {
    let unit = |unit: i32| usize::try_from(unit).ok();
    let chosen = |unit_of: i32| unit(unit_of).map_or(text.len(), |unit| text::byte(&text, unit));
    let (from, to) = (chosen(from), chosen(to));
    let composing = unit(making).zip(unit(made)).filter(|(making, made)| making != made);
    let composing = composing.and_then(|span| text::byte_span(&text, span));
    let said = Said { telling, held: (text, (from.min(to), from.max(to))), composing, after };
    SAID.lock().unwrap_or_else(PoisonError::into_inner).push_back(said);
}

/// What [`wrote`] kept.
pub fn take_said() -> VecDeque<Said> {
    std::mem::take(&mut *SAID.lock().unwrap_or_else(PoisonError::into_inner))
}

/// Whether [`wrote`] kept anything.
pub fn has_said() -> bool {
    !SAID.lock().unwrap_or_else(PoisonError::into_inner).is_empty()
}

/// What became of a word of the input method's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Became {
    /// It holds what it was told.
    Heard,
    /// It said the same again.
    Nothing,
    /// The person wrote with it, and the field is to hold this, some of it still being made.
    Written(Held, Option<(usize, usize)>),
    /// It is of a telling of long ago, or of a field that is gone, and says nothing of this one.
    Gone,
}

/// One telling, and what the input method has held since it took it.
struct Told<F> {
    number: i64,
    field: F,
    words: Held,
    /// Whether it holds something else by now than what stands here.
    apart: bool,
    holds: Option<(Held, Option<(usize, usize)>)>,
}

/// The tellings of which more may be heard. `F` is which field was meant.
pub struct Typing<F> {
    last: i64,
    all: VecDeque<Told<F>>,
}

impl<F: Clone + PartialEq> Typing<F> {
    /// None told yet; the first has the number after `last`, so that nothing said to an activity before this one is taken for this one's.
    pub fn after(last: i64) -> Self {
        Typing { last, all: VecDeque::new() }
    }

    /// The number of the last telling.
    pub fn last(&self) -> i64 {
        self.last
    }

    /// The field the telling `number` was of; none for one of long ago.
    pub fn field_of(&self, number: i64) -> Option<&F> {
        self.all.iter().find(|told| told.number == number).map(|told| &told.field)
    }

    /// The field of the last telling.
    pub fn field(&self) -> Option<&F> {
        self.all.back().map(|told| &told.field)
    }

    /// Whether the input method is to be told: `stands` is what `field` holds.
    pub fn owes(&self, field: &F, stands: &Held) -> bool {
        self.all.back().is_none_or(|last| last.apart || last.field != *field || last.words != *stands)
    }

    /// The input method is told that `field` holds `stands`: the telling's number.
    pub fn tells(&mut self, field: &F, stands: &Held) -> i64 {
        self.last += 1;
        self.all.push_back(Told {
            number: self.last,
            field: field.clone(),
            words: stands.clone(),
            apart: false,
            holds: None,
        });
        self.last
    }

    /// The input method said `said` while there was no field or no page to write it in: kept as what it holds, or the next word would be
    /// taken for the first and be written nowhere either.
    pub fn passes(&mut self, said: &Said) {
        while self.all.front().is_some_and(|told| told.number < said.telling) {
            self.all.pop_front();
        }
        if let Some(told) = self.all.front_mut().filter(|told| told.number == said.telling) {
            let was = told.holds.replace((said.held.clone(), said.composing));
            told.apart |= was.is_some_and(|was| was.0.0 != said.held.0);
        }
    }

    /// The input method said `said`, while `field` holds `stands`.
    pub fn hears(&mut self, said: &Said, field: &F, stands: &Held) -> Became {
        // They come in the order of the tellings: of one before this, nothing more is heard.
        while self.all.front().is_some_and(|told| told.number < said.telling) {
            self.all.pop_front();
        }
        let last = self.all.len() == 1;
        let Some(told) = self.all.front_mut().filter(|told| told.number == said.telling) else { return Became::Gone };
        let now = (said.held.clone(), said.composing);
        let Some(was) = told.holds.replace(now.clone()) else { return Became::Heard };
        if was == now {
            return Became::Nothing;
        }
        let (was, now) = (was.0, now.0);
        let along = told.field == *field && last && told.words == *stands && was.0 == stands.0;
        if along {
            told.words = now.clone();
            return Became::Written(now, said.composing);
        }
        told.apart |= was.0 != now.0;
        if told.field != *field {
            return elsewhere(&was, &now, stands).map_or(Became::Gone, |held| Became::Written(held, None));
        }
        if was.0 == now.0 {
            return Became::Nothing;
        }
        Became::Written(both(&was, &now, stands), None)
    }
}

/// What of `was` became what of `now`: from, to and the words put there. Where letters stand twice, the ones by the caret of `now` are
/// the new ones.
fn change<'a>(was: &str, now: &'a Held) -> (usize, usize, &'a str) {
    let (words, (_, caret)) = (now.0.as_str(), now.1);
    let same = |a: &mut dyn Iterator<Item = char>, b: &mut dyn Iterator<Item = char>, most: usize| {
        let mut length = 0;
        for (a, b) in a.zip(b) {
            if a != b || length + a.len_utf8() > most {
                break;
            }
            length += a.len_utf8();
        }
        length
    };
    let end = same(&mut was.chars().rev(), &mut words.chars().rev(), words.len() - caret);
    let start = same(&mut was.chars(), &mut words.chars(), was.len().min(words.len()) - end);
    (start, was.len() - end, &words[start..words.len() - end])
}

/// `was` changed by two at once, to `now` by the input method and to `stands` here: both changes, whichever came first.
fn both(was: &Held, now: &Held, stands: &Held) -> Held {
    let (text, caret) = (was.0.as_str(), stands.1.1);
    let (from, to, put) = change(text, now);
    let (start, end, here) = change(text, stands);
    let (words, at, gone) = if from < start {
        let kept = to.min(start);
        let words = [&text[..from], put, &text[kept..start], here, &text[to.max(end)..]].concat();
        (words, from, kept - from)
    } else {
        let (from, to) = (from.max(end), to.max(end));
        let words = [&text[..start], here, &text[end..from], put, &text[to..]].concat();
        (words, start + here.len() + (from - end), to - from)
    };
    // A letter taken back there that was gone here already: a telling on its way had brought it back. The person took back another.
    if gone == 0 && put.is_empty() && text[from..to].chars().count() == 1 {
        let start = words[..at].char_indices().next_back().map_or(0, |(start, _)| start);
        let caret = if caret >= at { caret - (at - start) } else { caret.min(start) };
        return ([&words[..start], &words[at..]].concat(), (caret, caret));
    }
    // The caret stays by what it stood by here.
    let caret = if caret >= at { caret.saturating_sub(gone).max(at) + put.len() } else { caret };
    let caret = caret.min(words.len());
    (words, (caret, caret))
}

/// The person has gone to another field, which holds `stands`, and wrote on before the input method had heard of it: what they put in, or
/// a letter they took back, is this field's. Anything else was for the field before.
fn elsewhere(was: &Held, now: &Held, stands: &Held) -> Option<Held> {
    let (from, to, put) = change(&was.0, now);
    if from == to && !put.is_empty() {
        let (text, (from, to)) = stands;
        let at = from + put.len();
        return Some(([&text[..*from], put, &text[*to..]].concat(), (at, at)));
    }
    let one = put.is_empty() && was.0[from..to].chars().count() == 1;
    one.then(|| text::after_key(stands, Some("backspace"), None)).flatten()
}

#[cfg(test)]
mod tests;
