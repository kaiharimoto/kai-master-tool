//! The five forms a rule may have ([`super::rule::FORMS`]): how a draft of one is held to what is real, what it refuses, and what
//! it says as one plain sentence.
//!
//! Each reads words, not meaning. In doubt it refuses nothing: a rule that misses a mistake put another way is a nuisance, and one that
//! refuses what is right costs the deck something true.

use crate::ai::playbook::line_read::Verb;
use crate::ai::playbook::matchup_words::words;
use crate::ai::web::one_line;
use crate::ai::{distinct, take};
use crate::json::{Element, Object};
use crate::kotlin;
use crate::search::card_index::CardIndex;

use super::claim::{Claim, FIRST, SECOND};
use super::rule::{EVERY, FORMS, MOVE, PROOF, SOURCE, Says, UNTRUE, WORDS};

/// A ruling that was looked up.
pub const RULING: &str = "ruling";
/// A run of the engine.
pub const ENGINE: &str = "engine";

/// The most words of a phrase.
const PHRASE: usize = 12;
/// The most cards a rule names.
pub(super) const CARDS: usize = 6;
/// How near before "side out" an opponent stands who does it: "they often side out".
const SUBJECT: usize = 2;
/// What may stand before an instruction, and what may follow it.
const BEGINS: &[&str] = &["please", "always", "now", "then", "ok", "okay", "yes"];
const GOES_ON: &[&str] = &["now", "please", "always", "against", "when", "if", "going", "for"];
/// What a message with an order in it does not say: then it may be a complaint, or the order somebody else's.
const COMPLAINS: &[&str] = &["wrong", "never", "why", "told"];
/// How near before a phrase a "never" takes it back, and after it an "is wrong"; a card's name between them counts for nothing.
const NEAR: usize = 4;
/// The most words of a card's name.
const NAME: usize = 16;

/// Its words in small letters, without what stands between them.
#[must_use]
pub(super) fn plain(text: &str) -> Vec<String> {
    words(&kotlin::lowercase(text))
}

/// A sentence as it is read: its words in small letters, and the cards named in it.
struct Sentence {
    words: Vec<String>,
    /// Each by where its name begins and ends, and whether it is written as a name, with a capital or a digit first.
    names: Vec<(usize, usize, bool)>,
}

impl Sentence {
    /// The card named at `at`: its words.
    fn named(&self, at: usize) -> Option<&[String]> {
        self.names.iter().find(|(from, ..)| *from == at).map(|(from, to, _)| &self.words[*from..*to])
    }

    /// The card named last before `at`, written as a name or one of `cards`: whose what is said there most likely is.
    fn nearest(&self, at: usize, cards: &[Vec<String>]) -> Option<&[String]> {
        let named = |(from, to, name): &&(usize, usize, bool)| {
            *to <= at && (*name || cards.iter().any(|c| self.words[*from..*to] == **c))
        };
        self.names.iter().filter(named).max_by_key(|(from, ..)| *from).map(|(from, to, _)| &self.words[*from..*to])
    }

    fn names(&self, card: &[String]) -> bool {
        self.names.iter().any(|(from, to, _)| self.words[*from..*to] == *card)
    }

    /// Whether it names a card that is none of `cards`, and not by the way: then whose claim it is is in doubt.
    fn names_another(&self, cards: &[Vec<String>], phrase: &[String]) -> bool {
        self.names.iter().any(|(from, to, name)| {
            let card = &self.words[*from..*to];
            *name && !cards.iter().any(|c| c == card) && !has(phrase, card)
        })
    }
}

/// A text by its sentences. At each place the longest card's name is read, over a full stop that is a part of it too: "Fox Den" is one
/// card, and nothing in it is said of "Fox".
fn sentences<'a>(texts: impl Iterator<Item = &'a String>, index: &CardIndex) -> Vec<Sentence> {
    let mut out = Vec::new();
    for text in texts {
        // Each word as it is written, with whether a sentence ends before it.
        let mut read: Vec<(String, bool)> = Vec::new();
        for part in text.split(['.', ';', '!', '?', '\n']) {
            let from = read.len();
            read.extend(words(part).into_iter().map(|w| (w, false)));
            if let Some(first) = read.get_mut(from) {
                first.1 = true;
            }
        }
        let mut one = Sentence { words: Vec::new(), names: Vec::new() };
        let mut at = 0;
        while at < read.len() {
            if read[at].1 && !one.words.is_empty() {
                out.push(std::mem::replace(&mut one, Sentence { words: Vec::new(), names: Vec::new() }));
            }
            let most = NAME.min(read.len() - at);
            let joined = |n: usize| read[at..at + n].iter().map(|(w, _)| w.as_str()).collect::<Vec<_>>().join(" ");
            let name = (1..=most).rev().find(|n| index.by_name(&joined(*n)).is_some());
            let next = at + name.unwrap_or(1);
            if name.is_some() {
                let written = read[at].0.chars().next().is_some_and(|c| !c.is_lowercase());
                one.names.push((one.words.len(), one.words.len() + next - at, written));
            }
            one.words.extend(read[at..next].iter().map(|(w, _)| kotlin::lowercase(w)));
            at = next;
        }
        if !one.words.is_empty() {
            out.push(one);
        }
    }
    out
}

/// What the end board of a line is written with where it only says which cards are where.
pub(super) const BOARD: &[&str] = &[
    "on",
    "in",
    "the",
    "your",
    "my",
    "own",
    "and",
    "of",
    "a",
    "field",
    "board",
    "gy",
    "graveyard",
    "hand",
    "banished",
    "set",
    "face",
    "up",
    "down",
    "facedown",
    "faceup",
    "one",
    "two",
    "three",
    "copy",
    "copies",
    "1x",
    "2x",
    "3x",
    "x1",
    "x2",
    "x3",
];

/// The words a step says its verb with and nothing more.
pub(super) fn words_of(verb: Verb) -> &'static [&'static str] {
    match verb {
        Verb::NormalSummon => &["normal", "tribute", "summon", "it", "this", "card", "from", "your", "the", "hand"],
        Verb::Set => {
            &["normal", "set", "it", "this", "card", "face", "down", "facedown", "from", "your", "the", "hand"]
        }
        Verb::Link => &["link", "summon", "it", "this", "card"],
        Verb::Synchro => &["synchro", "summon", "it", "this", "card"],
        Verb::Xyz => &["xyz", "summon", "it", "this", "card"],
        Verb::Ritual => &["ritual", "summon", "it", "this", "card"],
        Verb::Fusion => &["fusion", "summon", "it", "this", "card"],
        Verb::Activate => &["activate", "it", "its", "this", "card", "the", "effect"],
    }
}

/// Whether `words` say nothing beside `cards` and what is of `list`, a count among it.
pub(super) fn says_only(words: &[String], cards: &[Vec<String>], list: &[&str]) -> bool {
    let count = |w: &String| list.contains(&"copies") && w.encode_utf16().all(kotlin::is_digit);
    let mut at = 0;
    while at < words.len() {
        let name = cards.iter().filter(|n| !n.is_empty() && words[at..].starts_with(n)).map(Vec::len).max();
        if name.is_none() && !list.contains(&words[at].as_str()) && !count(&words[at]) {
            return false;
        }
        at += name.unwrap_or(1);
    }
    true
}

/// Whether two names are one, however they are written.
#[must_use]
pub fn same_name(a: &str, b: &str) -> bool {
    let (a, b) = (plain(a), plain(b));
    !a.is_empty() && a == b
}

/// What a rule is filled in with: the deck across as the library knows it, by what was written of it: its id and its name.
pub type Across<'a> = &'a dyn Fn(&str) -> Option<(String, String)>;

/// A rule as Ai filled it in, held to what is real: its form, its cards, its matchup, its turn, and a quote to the card's own text.
///
/// # Errors
///
/// What of it is not, in words to act on.
pub fn fill(i: &Object, index: &CardIndex, across: Across<'_>) -> Result<Says, String> {
    if index.cards().is_empty() {
        return Err("the app is still reading its cards, so no rule can be made: try again in a moment".into());
    }
    let text = |key: &str| i.get(key).and_then(Element::content).map(kotlin::trim).unwrap_or_default().to_string();
    let cards = |key: &str| -> Result<Vec<String>, String> {
        let held = match i.get(key) {
            None | Some(Element::Null) => return Ok(Vec::new()),
            Some(Element::Array(all)) => all.iter().filter_map(Element::content).collect::<Vec<_>>(),
            Some(one) => one.content().into_iter().collect(),
        };
        let names = held.into_iter().map(kotlin::trim).filter(|n| !n.is_empty()).map(|n| {
            let found = index.by_name(n).map(|c| c.name.clone());
            found.ok_or_else(|| format!("no card is called \u{201c}{}\u{201d}: give its printed name", take(n, 60)))
        });
        let names = distinct(names.collect::<Result<Vec<_>, _>>()?);
        if names.len() > CARDS { Err(format!("a rule names {CARDS} cards at most")) } else { Ok(names) }
    };
    let mut says = Says { form: text("form"), words: text("words"), ..Says::default() };
    if !FORMS.contains(&says.form.as_str()) {
        return Err(format!("a rule has one of these forms: {}. What fits none is a reminder", FORMS.join(", ")));
    }
    says.going = match &*kotlin::lowercase(&text("going")) {
        "" | "either" => String::new(),
        turn if turn == FIRST || turn == SECOND => turn.to_string(),
        turn => {
            return Err(format!("\u{201c}{}\u{201d} is no turn: first, second, or left out for both", take(turn, 20)));
        }
    };
    let against = text("against");
    if !against.is_empty() {
        let found = across(&against);
        (says.against_id, says.against) = found.ok_or_else(|| {
            format!("no deck is called \u{201c}{}\u{201d} in this deck's web or on Siding", take(&against, 60))
        })?;
    }
    match &*says.form {
        MOVE => {
            (says.out, says.into, says.words) = (cards("out")?, cards("in")?, String::new());
            if says.out.is_empty() && says.into.is_empty() {
                return Err("which card must never go out, or never come in?".into());
            }
        }
        UNTRUE => {
            says.cards = cards("cards")?;
            let [card] = says.cards.as_slice() else { return Err("it is about one card: name it in cards".into()) };
            phrase(&says.words, 2)?;
            says.quote = text("quote");
            if !says.quote.is_empty() && !quoted(card, &says.quote, index) {
                return Err(format!("{card}'s text does not have these words: quote it letter for letter (card_info)"));
            }
        }
        PROOF => {
            says.cards = cards("cards")?;
            if says.cards.is_empty() {
                return Err("name the card or cards the claim is about".into());
            }
            says.proof = match &*kotlin::lowercase(&text("proof")) {
                "" | "either" => String::new(),
                proof if proof == RULING || proof == ENGINE => proof.to_string(),
                _ => return Err(format!("the proof it needs is {RULING}, {ENGINE}, or either")),
            };
        }
        SOURCE => {
            phrase(&says.words, 1)?;
            says.theirs = text("theirs") == "true";
        }
        _ => phrase(&says.words, 1)?,
    }
    Ok(says)
}

/// Whether a phrase is one that can be looked for.
fn phrase(text: &str, least: usize) -> Result<(), String> {
    let w = plain(text);
    if w.len() < least || w.iter().all(|w| kotlin::length(w) < 3) {
        Err("give the words themselves, as they were written: too few of them would be found everywhere".into())
    } else if w.len() > PHRASE {
        Err(format!("{PHRASE} words at most: the part that is wrong, and not the sentence round it"))
    } else {
        Ok(())
    }
}

/// The same, for what is no draft of anyone's.
#[must_use]
pub fn is_phrase(text: &str) -> bool {
    phrase(text, 2).is_ok()
}

/// Whether a card's text has these words, letter for letter; how the lines are broken is no part of it.
#[must_use]
pub(super) fn quoted(card: &str, quote: &str, index: &CardIndex) -> bool {
    let one = |s: &str| crate::ai::spaced(s).collect::<Vec<_>>().join(" ");
    let quote = one(quote);
    !quote.is_empty() && index.by_name(card).is_some_and(|c| one(&c.description).contains(&quote))
}

/// The rule as one plain sentence.
#[must_use]
pub fn sentence(s: &Says) -> String {
    let list = |c: &[String]| c.join(" and ");
    let what = match &*s.form {
        MOVE => match (s.out.is_empty(), s.into.is_empty()) {
            (false, true) => format!("Never side out {}", together(&s.out)),
            (true, _) => format!("Never side in {}", together(&s.into)),
            (false, false) => format!("Never side out {} for {}", list(&s.out), list(&s.into)),
        },
        UNTRUE => format!("Not true of {}: \u{201c}{}\u{201d}", list(&s.cards), s.words),
        PROOF => {
            let proof = match &*s.proof {
                RULING => "a ruling",
                ENGINE => "a run of the engine",
                _ => "a ruling or a run of the engine",
            };
            let of = if s.words.is_empty() { String::new() } else { format!(" ({})", s.words) };
            format!("What is said of {}{of} needs {proof} behind it", together(&s.cards))
        }
        SOURCE => {
            let of = if s.theirs { " for what an opponent plays" } else { "" };
            format!("\u{201c}{}\u{201d} is no source{of}", s.words)
        }
        WORDS => format!("Never write \u{201c}{}\u{201d}", s.words),
        _ => "A rule of a later version of the app".to_string(),
    };
    let against = if kotlin::is_blank(&s.against) { String::new() } else { format!(" against {}", s.against) };
    let going = if s.going.is_empty() { String::new() } else { format!(", going {}", s.going) };
    let quote =
        if s.quote.is_empty() { String::new() } else { format!(" Its text says: \u{201c}{}\u{201d}.", s.quote) };
    format!("{what}{against}{going}.{quote}")
}

fn together(cards: &[String]) -> String {
    if cards.len() > 1 { format!("{} together", cards.join(" and ")) } else { cards.concat() }
}

/// The rule's own sentence for whoever was refused, with why it was made.
#[must_use]
pub(super) fn refusal(says: &Says, why: &str) -> String {
    let why = if kotlin::is_blank(why) { String::new() } else { format!(" ({})", take(kotlin::trim(why), 200)) };
    // A rule may have come from another device: whoever is told it is told one line.
    one_line::joined(&format!("a rule of this deck refuses it: {}{why}", sentence(says)))
}

/// The cards named in words, as they are printed, each once.
#[must_use]
pub fn named(text: &str, index: &CardIndex) -> Vec<String> {
    let all = sentences(std::iter::once(&text.to_string()), index);
    let each =
        all.iter().flat_map(|s| s.names.iter().filter(|n| n.2).map(|(from, to, _)| s.words[*from..*to].join(" ")));
    distinct(each.filter_map(|name| index.by_name(&name)).map(|card| card.name.clone()))
}

/// Whether what a rule says refuses `c`. Its words alone are read, and in doubt it does not.
#[must_use]
pub fn refuses(s: &Says, c: &Claim, index: &CardIndex) -> bool {
    // A phrase that is nowhere in it is looked for no further: to read the cards of a long text takes longer.
    let read = |phrases: &[Vec<String>], proved: bool| {
        let asked = c.texts.iter().filter(|t| proved || !c.ran.contains(t));
        let held = |t: &&String| {
            let t = plain(t);
            phrases.iter().all(|phrase| has(&t, phrase))
        };
        sentences(asked.filter(held), index)
    };
    let named: Vec<Vec<String>> = s.cards.iter().map(|card| plain(card)).collect();
    match &*s.form {
        MOVE => c.plans.iter().any(|p| within(s, c, &p.going) && moves(s, &p.out, &p.into)) || told(s, c, index),
        _ if !within(s, c, &c.going) => false,
        UNTRUE => s.cards.first().zip(named.first()).is_some_and(|(card, name)| {
            let about = c.cards.iter().all(|n| same_name(n, card)) && !c.cards.is_empty();
            let phrase = plain(&s.words);
            // Said of the card named last before it. Where none is, of the one card there is, else it is in doubt.
            let of = |w: &Sentence, at: usize| match w.nearest(at, &named) {
                Some(card) => card == name.as_slice(),
                None => (about || w.names(name)) && !w.names_another(&named, &phrase),
            };
            read(std::slice::from_ref(&phrase), true).iter().any(|w| {
                let mut said = found(&w.words, &phrase).filter(|at| !taken_back(w, *at, *at + phrase.len()));
                said.any(|at| of(w, at))
            })
        }),
        PROOF => {
            // A ruling is of the cards, and so of all that is said of them; a run proves what it ran and no word beside it.
            let all = |of: &dyn Fn(&String) -> bool| !s.cards.is_empty() && s.cards.iter().all(of);
            let ruled = s.proof != ENGINE && all(&|card| c.ruled.iter().any(|n| same_name(n, card)));
            // About these cards and no other, or a sentence that names them all.
            let alone = c.cards.iter().all(|n| s.cards.iter().any(|m| same_name(n, m)))
                && all(&|card| c.cards.iter().any(|n| same_name(n, card)));
            let topic = plain(&s.words);
            let on = |w: &Sentence| topic.is_empty() || topic.iter().any(|t| w.words.contains(t));
            let of = |w: &Sentence| (alone || all(&|card| w.names(&plain(card)))) && !w.names_another(&named, &[]);
            let texts: &[Vec<String>] = if alone { &[] } else { &named };
            let title = plain(&c.title);
            let name = |w: &Sentence| w.names.is_empty() && !title.is_empty() && title == w.words;
            !ruled && read(texts, s.proof == RULING).iter().any(|w| on(w) && of(w) && !name(w))
        }
        SOURCE => {
            let none = plain(&s.words);
            let bad = |r: &String| has(&plain(r), &none);
            (!s.theirs || c.theirs) && !c.sources.is_empty() && c.sources.iter().all(bad)
        }
        WORDS => {
            let never = plain(&s.words);
            // The words as they stand, and not a piece of a card's own name.
            let free = |w: &Sentence, at: usize| {
                let inside = |(from, to, _): &(usize, usize, bool)| {
                    *from <= at && at + never.len() <= *to && *to - *from > never.len()
                };
                !w.names.iter().any(inside)
            };
            read(std::slice::from_ref(&never), true).iter().any(|w| found(&w.words, &never).any(|at| free(w, at)))
        }
        _ => false,
    }
}

/// Whether what is claimed is of the rule's matchup and turn. A claim that does not say its matchup is of none, and one that does not
/// say its turn is of both.
fn within(s: &Says, c: &Claim, going: &str) -> bool {
    let named = !kotlin::is_blank(&s.against) || !kotlin::is_blank(&s.against_id);
    let id = !kotlin::is_blank(&s.against_id) && s.against_id == c.against_id;
    (!named || id || same_name(&s.against, &c.against)) && (s.going.is_empty() || going.is_empty() || s.going == going)
}

/// Whether a plan makes every move of the rule, however many copies of each.
fn moves(s: &Says, out: &[String], into: &[String]) -> bool {
    let card = |line: &String| plain(&crate::ai::card_words::split(line).text);
    let in_it = |never: &[String], plan: &[String]| {
        never.iter().all(|n| plan.iter().any(|line| card(line) == plain(n) || same_name(line, n)))
    };
    (!s.out.is_empty() || !s.into.is_empty()) && in_it(&s.out, out) && in_it(&s.into, into)
}

/// Whether the person plainly tells to make the rule's move: a sentence that begins with it and goes on to nothing but against whom and
/// when. All else they say of a card may be a complaint about Ai, and stops nothing.
#[must_use]
pub(super) fn instructs(s: &Says, c: &Claim, index: &CardIndex) -> bool {
    told_so(s, c, index, true)
}

/// Whether a message says a word no plain order has.
pub(super) fn complains(text: &str) -> bool {
    plain(text).iter().any(|w| COMPLAINS.contains(&w.as_str()))
}

/// Whether a sentence tells its reader to make the rule's one move: "side out 2 Card", "side Card out".
fn told(s: &Says, c: &Claim, index: &CardIndex) -> bool {
    told_so(s, c, index, false)
}

fn told_so(s: &Says, c: &Claim, index: &CardIndex, plainly: bool) -> bool {
    let (card, way) = match (s.out.as_slice(), s.into.as_slice()) {
        ([card], []) => (plain(card), "out"),
        ([], [card]) => (plain(card), "in"),
        _ => return false,
    };
    let filler = |w: &String| {
        matches!(w.as_str(), "the" | "your" | "all" | "both" | "of" | "copies" | "copy" | "a" | "one" | "two" | "three")
            || w.strip_suffix('x').unwrap_or(w).encode_utf16().all(kotlin::is_digit)
    };
    let next = |w: &[String], from: usize| (from..w.len()).find(|i| !filler(&w[*i])).unwrap_or(w.len());
    within(s, c, &c.going)
        && sentences(c.texts.iter().filter(|t| has(&plain(t), &card)), index).iter().any(|read| {
            let w = &read.words;
            let theirs = |i: usize| {
                let them = |w: &String| matches!(w.as_str(), "they" | "opponent" | "opponents");
                w[i.saturating_sub(SUBJECT)..i].iter().any(them)
            };
            let sides = |i: &usize| matches!(w[*i].as_str(), "side" | "siding");
            (0..w.len()).filter(sides).filter(|i| !theirs(*i)).any(|i| {
                let after = |at: usize| read.named(at) == Some(&card) && !taken_back(read, i, at + card.len());
                let (at, end) = if w.get(i + 1).is_some_and(|w| w == way) {
                    let at = next(w, i + 2);
                    (at, at + card.len())
                } else {
                    let at = next(w, i + 1);
                    if w.get(at + card.len()).is_none_or(|w| w != way) {
                        return false;
                    }
                    (at, at + card.len() + 1)
                };
                let begins = w[i] == "side" && w[..i].iter().all(|w| BEGINS.contains(&w.as_str()));
                let ends = w.get(end).is_none_or(|w| GOES_ON.contains(&w.as_str()));
                after(at) && (!plainly || begins && ends)
            })
        })
}

/// Where a phrase stands in words.
fn found(w: &[String], phrase: &[String]) -> impl Iterator<Item = usize> {
    (0..w.len()).filter(move |i| !phrase.is_empty() && w[*i..].starts_with(phrase))
}

fn has(w: &[String], phrase: &[String]) -> bool {
    found(w, phrase).next().is_some()
}

/// Whether what stands from `from` to `to` is said not to be: "it is a mistake to …", "… is wrong".
fn taken_back(w: &Sentence, from: usize, to: usize) -> bool {
    const NEVER: [&str; 20] = [
        "never", "not", "no", "nor", "cannot", "dont", "don", "doesn", "didn", "isn", "aren", "shouldn", "wouldn",
        "couldn", "avoid", "avoiding", "instead", "rather", "without", "nobody",
    ];
    const WRONG: [&str; 5] = ["wrong", "untrue", "false", "mistake", "myth"];
    let near = |all: &mut dyn Iterator<Item = usize>| -> Vec<&str> {
        let named = |i: &usize| w.names.iter().any(|(from, to, _)| from <= i && i < to);
        all.filter(|i| !named(i)).take(NEAR).map(|i| w.words[i].as_str()).collect()
    };
    let (before, after) = (near(&mut (0..from).rev()), near(&mut (to..w.words.len())));
    // "can't" is read as "can" and "t", and these are the other way about.
    let cut = before.windows(2).any(|two| matches!(two, ["t", "can" | "won"]));
    cut || before.iter().any(|b| NEVER.contains(b) || WRONG.contains(b)) || after.iter().any(|a| WRONG.contains(a))
}

/// A rule's cards that no card is called.
#[must_use]
pub(super) fn no_cards(s: &Says, index: &CardIndex) -> Vec<String> {
    let all = s.cards.iter().chain(&s.out).chain(&s.into);
    distinct(all.filter(|c| index.by_name(c).is_none()).cloned())
}

/// Whether what it says can be told of every deck by itself: what a card's own text says is so whoever plays it. Anything else is of
/// one deck until the person says otherwise.
#[must_use]
fn of_every_deck(s: &Says, index: &CardIndex) -> bool {
    let quoted = |c: &String| quoted(c, &s.quote, index);
    s.form == UNTRUE && s.against.is_empty() && s.going.is_empty() && s.cards.iter().all(quoted) && !s.cards.is_empty()
}

/// Where a rule is kept: with its deck, or with those of every deck.
#[must_use]
pub fn home<'a>(s: &Says, index: &CardIndex, deck: &'a str, person_says_every: bool) -> &'a str {
    if person_says_every || of_every_deck(s, index) { EVERY } else { deck }
}
