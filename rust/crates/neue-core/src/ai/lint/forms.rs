//! The five forms a rule may have ([`super::rule::FORMS`]): how a draft of one is held to what is real, what it refuses, and what
//! it says as one plain sentence.
//!
//! Each reads words, not meaning. In doubt it refuses nothing: a rule that misses a mistake put another way is a nuisance, and one that
//! refuses what is right costs the deck something true.

use crate::ai::playbook::matchup_words::words;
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
const CARDS: usize = 6;
/// How near before a phrase a "never" takes it back.
const NEAR: usize = 4;

/// Its words in small letters, without what stands between them.
#[must_use]
pub(super) fn plain(text: &str) -> Vec<String> {
    words(&kotlin::lowercase(text))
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
    format!("a rule of this deck refuses it: {}{why}", sentence(says))
}

/// Whether what a rule says refuses `c`. Its words alone are read, and in doubt it does not.
#[must_use]
pub fn refuses(s: &Says, c: &Claim) -> bool {
    match &*s.form {
        MOVE => c.plans.iter().any(|p| within(s, c, &p.going) && moves(s, &p.out, &p.into)) || told(s, c),
        _ if !within(s, c, &c.going) => false,
        UNTRUE => s.cards.first().is_some_and(|card| {
            let about = c.cards.iter().all(|n| same_name(n, card)) && !c.cards.is_empty();
            sentences(c).iter().any(|w| (about || has(w, &plain(card))) && says(w, &plain(&s.words)))
        }),
        PROOF => {
            let proven = match &*s.proof {
                RULING => c.ruled,
                ENGINE => c.ran,
                _ => c.ruled || c.ran,
            };
            let all = |of: &dyn Fn(&String) -> bool| !s.cards.is_empty() && s.cards.iter().all(of);
            // About these cards and no other, or a sentence that names them all.
            let alone = c.cards.iter().all(|n| s.cards.iter().any(|m| same_name(n, m)))
                && all(&|card| c.cards.iter().any(|n| same_name(n, card)));
            let topic = plain(&s.words);
            let on = |w: &Vec<String>| topic.is_empty() || topic.iter().any(|t| w.contains(t));
            !proven && sentences(c).iter().any(|w| on(w) && (alone || all(&|card| has(w, &plain(card)))))
        }
        SOURCE => {
            let none = plain(&s.words);
            let bad = |r: &String| has(&plain(r), &none);
            !c.ran && (!s.theirs || c.theirs) && !c.sources.is_empty() && c.sources.iter().all(bad)
        }
        WORDS => {
            let never = plain(&s.words);
            c.texts.iter().any(|t| has(&plain(t), &never))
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

/// Whether a sentence tells its reader to make the rule's one move: "side out 2 Card", "side Card out".
fn told(s: &Says, c: &Claim) -> bool {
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
        && sentences(c).iter().any(|w| {
            !w.iter().any(|w| matches!(w.as_str(), "they" | "them" | "their" | "opponent" | "opponents"))
                && (0..w.len()).filter(|&i| matches!(w[i].as_str(), "side" | "siding") && !taken_back(w, i)).any(|i| {
                    let after = |at: usize| w.get(at..).is_some_and(|w| w.starts_with(&card));
                    if w.get(i + 1).is_some_and(|w| w == way) {
                        after(next(w, i + 2))
                    } else {
                        let at = next(w, i + 1);
                        after(at) && w.get(at + card.len()).is_some_and(|w| w == way)
                    }
                })
        })
}

fn sentences(c: &Claim) -> Vec<Vec<String>> {
    c.texts.iter().flat_map(|t| t.split(['.', ';', '!', '?', '\n'])).map(plain).filter(|w| !w.is_empty()).collect()
}

fn has(w: &[String], phrase: &[String]) -> bool {
    !phrase.is_empty() && w.windows(phrase.len()).any(|there| there == phrase)
}

/// Whether words say a phrase, and do not take it back.
fn says(w: &[String], phrase: &[String]) -> bool {
    !phrase.is_empty()
        && (0..w.len()).any(|i| w.get(i..i + phrase.len()).is_some_and(|there| there == phrase) && !taken_back(w, i))
}

fn taken_back(w: &[String], at: usize) -> bool {
    const NEVER: [&str; 11] = ["never", "not", "don", "dont", "doesn", "isn", "can", "cannot", "no", "wrong", "untrue"];
    let before = &w[at.saturating_sub(NEAR)..at];
    // "can't" is read as "can" and "t".
    before
        .iter()
        .enumerate()
        .any(|(i, b)| NEVER.contains(&b.as_str()) && (b != "can" || before.get(i + 1).is_some_and(|t| t == "t")))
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
