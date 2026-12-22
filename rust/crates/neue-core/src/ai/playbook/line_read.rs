//! `core/ai/playbook/LineRead.kt`: a playbook line read as the cards the engine knows: its needs and steps by passcode,
//! each step's verb where its words say one plainly, and its end board as cards and where each ends. What cannot be read
//! is said and never guessed.
//!
//! Parity lane: `ai-line-read`.

use std::collections::HashMap;
use std::sync::LazyLock;

use crate::ai::course::course_reading;
use crate::ai::vision::name_match;
use crate::ai::{distinct, text_of, units};
use crate::kotlin::{self, regex::Regex};

use super::playbook::Play;

/// `Verb`: what a step's words say is done with its card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verb {
    /// `NORMAL_SUMMON`.
    NormalSummon,
    /// `SET`.
    Set,
    /// `LINK`.
    Link,
    /// `SYNCHRO`.
    Synchro,
    /// `XYZ`.
    Xyz,
    /// `RITUAL`.
    Ritual,
    /// `FUSION`.
    Fusion,
    /// `ACTIVATE`: an effect of the card activated, never the card only arriving somewhere.
    Activate,
}

impl Verb {
    /// `words`.
    #[must_use]
    pub fn words(self) -> &'static str {
        match self {
            Self::NormalSummon => "Normal Summon",
            Self::Set => "Set",
            Self::Link => "Link Summon",
            Self::Synchro => "Synchro Summon",
            Self::Xyz => "Xyz Summon",
            Self::Ritual => "Ritual Summon",
            Self::Fusion => "Fusion Summon",
            Self::Activate => "activation",
        }
    }
}

/// `Where`: where a card of the end board is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Where {
    /// `FIELD`.
    Field,
    /// `SET`.
    Set,
    /// `GY`.
    Gy,
    /// `HAND`.
    Hand,
    /// `BANISHED`.
    Banished,
}

impl Where {
    /// `words`.
    #[must_use]
    pub fn words(self) -> &'static str {
        match self {
            Self::Field => "on the field",
            Self::Set => "set",
            Self::Gy => "in the GY",
            Self::Hand => "in hand",
            Self::Banished => "banished",
        }
    }
}

/// `StepRead`: a step's card, and its verb where its words name exactly one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StepRead {
    /// The card's canonical passcode.
    pub card: i32,
    /// Its verb.
    pub verb: Option<Verb>,
}

/// `BoardCard`: at least `n` of a card somewhere at the turn's end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BoardCard {
    /// The card.
    pub card: i32,
    /// Where.
    pub place: Where,
    /// How many.
    pub n: i32,
}

/// `Read`: the line read, the words it could not read, and the cards this deck does not hold with where each is named.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Read {
    /// `needs`.
    pub needs: Vec<i32>,
    /// `steps`.
    pub steps: Vec<StepRead>,
    /// `board`.
    pub board: Vec<BoardCard>,
    /// `unread`.
    pub unread: Vec<String>,
    /// `outside`.
    pub outside: Vec<(String, String)>,
    /// `setAtEnd`: Spell and Trap steps that only Set the card at the line's end, read as part of the board.
    pub set_at_end: usize,
}

/// The cards a line is read against.
pub struct Cards<'a> {
    /// The deck's, Main and Extra: canonical passcode and printed name.
    pub deck: &'a [(i32, String)],
    /// Any card's canonical passcode by its exact name.
    pub by_name: &'a dyn Fn(&str) -> Option<i32>,
    /// Whether a card is a monster.
    pub monster: &'a dyn Fn(i32) -> bool,
}

/// `LineRead.read(p, deck, byName, monster)`.
#[must_use]
pub fn read(p: &Play, cards: &Cards<'_>) -> Read {
    let mut unread: Vec<String> = Vec::new();
    let mut outside: Vec<(String, String)> = Vec::new();
    // The deck's own card first: the same name is the deck's printing, whatever the pool lists first.
    let mut by_norm: HashMap<String, i32> = HashMap::new();
    for (code, name) in cards.deck {
        by_norm.entry(name_match::normal(name)).or_insert(*code);
    }
    let mut card = |name: &str, at: String| {
        let n = kotlin::trim(name);
        if n.is_empty() {
            return None;
        }
        let of_deck = by_norm.get(&name_match::normal(n)).copied();
        if of_deck.is_none() {
            match (cards.by_name)(n) {
                None => unread.push(format!("“{n}” is no card's name")),
                Some(_) => outside.push((n.to_string(), at)),
            }
        }
        of_deck
    };
    let needs = p.needs.iter().filter_map(|n| card(n, "needs".to_string())).collect();
    let made: Vec<(i32, &str)> = p
        .steps
        .iter()
        .enumerate()
        .filter_map(|(i, s)| card(&s.card, format!("step {}", i + 1)).map(|c| (c, s.action.as_str())))
        .collect();
    // A Spell or Trap only Set at the line's end is a rule at the turn's end, not a move: read as the board.
    let only_set = |(c, action): &&(i32, &str)| !(cards.monster)(*c) && verb(action) == Some(Verb::Set);
    let set_at_end = made.iter().rev().take_while(only_set).count();
    let (moves, sets) = made.split_at(made.len() - set_at_end);
    let mut steps = Vec::new();
    for (i, (c, action)) in moves.iter().enumerate() {
        let v = verb(action);
        if v == Some(Verb::Set) && !(cards.monster)(*c) {
            unread.push(format!("step {}: a Spell or Trap is Set only at the turn's end — say it in end_board", i + 1));
        }
        steps.push(StepRead { card: *c, verb: v });
    }
    let mut board = merge(&end_board(&p.end_board, cards, &mut unread));
    // A Set step and the board's own "set" are one card said twice, never two copies: the larger count stands.
    for c in distinct(sets.iter().map(|(c, _)| *c)) {
        let n = i32::try_from(sets.iter().filter(|(x, _)| *x == c).count()).unwrap_or(i32::MAX);
        match board.iter_mut().find(|b| b.card == c && b.place == Where::Set) {
            Some(b) => b.n = b.n.max(n),
            None => board.push(BoardCard { card: c, place: Where::Set, n }),
        }
    }
    Read { needs, steps, board, unread, outside, set_at_end }
}

/// `LineRead.verb(action)`: the verb `action` names plainly; none for none or more than one.
#[must_use]
pub fn verb(action: &str) -> Option<Verb> {
    let a = format!(" {} ", name_match::normal(action));
    let says = |words: &[&str]| words.iter().any(|w| a.contains(w));
    // "Set" only where it is the step's whole doing.
    let set = a.starts_with(" set ") || says(&[" normal set ", " set it ", " set face down "]);
    let found = [
        (says(&[" normal summon", " tribute summon"]), Verb::NormalSummon),
        (says(&[" link summon"]), Verb::Link),
        (says(&[" synchro summon"]), Verb::Synchro),
        (says(&[" xyz summon"]), Verb::Xyz),
        (says(&[" ritual summon"]), Verb::Ritual),
        (says(&[" fusion summon"]), Verb::Fusion),
        (says(&[" activat"]), Verb::Activate),
        (set, Verb::Set),
    ];
    let mut named = found.into_iter().filter(|(said, _)| *said).map(|(_, v)| v);
    named.next().filter(|_| named.next().is_none())
}

/// The same card in the same place, said twice, is that many copies.
fn merge(cards: &[BoardCard]) -> Vec<BoardCard> {
    let mut out: Vec<BoardCard> = Vec::new();
    for c in cards {
        match out.iter_mut().find(|b| b.card == c.card && b.place == c.place) {
            Some(b) => b.n = b.n.wrapping_add(c.n),
            None => out.push(*c),
        }
    }
    out
}

/// A word of the end board: where it stands, in UTF-16 units, and what parts it from the one before.
struct Word {
    text: String,
    from: usize,
    to: usize,
    hard: bool,
    soft: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Tok {
    Card(i32),
    Place(Where),
    /// How many, and whether it stands after its card ("x2").
    Count(i32, bool),
    Sep,
    Other(String),
}

/// What ends a clause; the Mapper's "·" between places among them.
const HARD: &str = ";+.\n!?·•|";
const SOFT: &str = ",&";

/// Words that say nothing a check could miss.
const FILLER: &[&str] =
    &["on", "in", "the", "your", "my", "own", "its", "to", "a", "an", "also", "both", "still", "of", "copy", "copies"];

fn place(word: &str) -> Option<Where> {
    match word {
        "field" | "board" | "emz" | "faceup" => Some(Where::Field),
        "gy" | "graveyard" | "grave" => Some(Where::Gy),
        "hand" => Some(Where::Hand),
        "banished" => Some(Where::Banished),
        "set" | "facedown" => Some(Where::Set),
        _ => None,
    }
}

fn number(word: &str) -> Option<i32> {
    match word {
        "one" => Some(1),
        "two" => Some(2),
        "three" => Some(3),
        "four" => Some(4),
        "five" => Some(5),
        _ => None,
    }
}

/// `x2` or `2x`: a count after its card.
fn times(word: &str) -> Option<i32> {
    static TIMES: LazyLock<Regex> = LazyLock::new(|| Regex::new("x[1-9]|[1-9]x", false));
    TIMES.matches(word).then(|| kotlin::to_int_or_null(&word.replace('x', "")))?
}

/// `text` read as cards and places; every clause it cannot read whole goes to `unread`.
fn end_board(text: &str, cards: &Cards<'_>, unread: &mut Vec<String>) -> Vec<BoardCard> {
    let all = units(text);
    let words = words(&all);
    if words.is_empty() {
        return Vec::new();
    }
    // Which cards it names, as `CardMentions` reads names; then where each stands, longest first.
    let of_deck: Vec<String> = cards.deck.iter().map(|(_, name)| name.clone()).collect();
    let mut named: Vec<(i32, Vec<String>)> = Vec::new();
    for name in course_reading::mentions(text, &of_deck) {
        let tokens: Vec<String> = self::words(&units(&name)).into_iter().map(|w| w.text).collect();
        if let Some((code, _)) = cards.deck.iter().find(|(_, n)| *n == name).filter(|_| !tokens.is_empty()) {
            named.push((*code, tokens));
        }
    }
    named.sort_by_key(|(_, tokens)| std::cmp::Reverse(tokens.len()));
    let mut out = Vec::new();
    let mut clause: Vec<Tok> = Vec::new();
    let (mut from, mut to) = (words[0].from, words[0].to);
    let mut i = 0;
    while i < words.len() {
        let w = &words[i];
        if w.hard && i > 0 {
            out.extend(read_clause(&clause, cards.monster, &text_of(&all[from..to]), unread));
            clause.clear();
            from = w.from;
        }
        if w.soft && i > 0 {
            clause.push(Tok::Sep);
        }
        let stands =
            |t: &Vec<String>| words[i..].len() >= t.len() && words[i..].iter().zip(t).all(|(w, t)| w.text == *t);
        if let Some((code, tokens)) = named.iter().find(|(_, t)| stands(t)) {
            clause.push(Tok::Card(*code));
            to = words[i + tokens.len() - 1].to;
            i += tokens.len();
            continue;
        }
        to = w.to;
        let after = |n: usize| words.get(i + n).filter(|w| !w.hard && !w.soft).map_or("", |w| w.text.as_str());
        let (tok, taken) = match (w.text.as_str(), after(1), after(2)) {
            ("face", "down", _) => (Some(Tok::Place(Where::Set)), 2),
            ("face", "up", _) | ("monster", "zone" | "zones", _) => (Some(Tok::Place(Where::Field)), 2),
            ("extra", "monster", "zone" | "zones") => (Some(Tok::Place(Where::Field)), 3),
            (word, ..) => (one_word(word), 1),
        };
        clause.extend(tok);
        i += taken;
    }
    out.extend(read_clause(&clause, cards.monster, &text_of(&all[from..to]), unread));
    out
}

/// A word that is no card's: a place, a count, nothing, or a word the board may not hold.
fn one_word(word: &str) -> Option<Tok> {
    if let Some(at) = place(word) {
        return Some(Tok::Place(at));
    }
    if word == "and" || word == "plus" {
        return Some(Tok::Sep);
    }
    if FILLER.contains(&word) {
        return None;
    }
    let digits = units(word);
    let count = number(word).or_else(|| {
        (digits.len() <= 2 && digits.iter().all(|u| kotlin::is_digit(*u))).then(|| kotlin::to_int_or_null(word))?
    });
    if let Some(n) = count {
        return Some(Tok::Count(n, false));
    }
    Some(times(word).map_or_else(|| Tok::Other(word.to_string()), |n| Tok::Count(n, true)))
}

/// One clause's cards with where each is, or none and the clause in `unread`.
fn read_clause(toks: &[Tok], monster: &dyn Fn(i32) -> bool, words: &str, unread: &mut Vec<String>) -> Vec<BoardCard> {
    placed(toks, monster).unwrap_or_else(|why| {
        unread.push(format!("“{}”: {why}", kotlin::trim(words)));
        Vec::new()
    })
}

fn placed(toks: &[Tok], monster: &dyn Fn(i32) -> bool) -> Result<Vec<BoardCard>, String> {
    if toks.iter().all(|t| *t == Tok::Sep) {
        return Ok(Vec::new());
    }
    let other: Vec<&str> =
        toks.iter().filter_map(|t| if let Tok::Other(w) = t { Some(w.as_str()) } else { None }).collect();
    if !other.is_empty() {
        return Err(format!("not read: {}", other.join(" ")));
    }
    let is_card = |i: usize| matches!(toks.get(i), Some(Tok::Card(_)));
    // A count belongs to the card right after it ("2 Pond Sage"), or right before it when it is "x2".
    let mut counts: HashMap<usize, i32> = HashMap::new();
    for (k, t) in toks.iter().enumerate() {
        if let Tok::Count(n, after) = t {
            let of = if *after { k.checked_sub(1) } else { Some(k + 1) };
            match of.filter(|i| is_card(*i) && !counts.contains_key(i)) {
                Some(i) => counts.insert(i, *n),
                None => return Err("a number that counts no card".to_string()),
            };
        }
    }
    if !(0..toks.len()).any(is_card) {
        return Err("it names no card of the deck".to_string());
    }
    // Each place is about the cards right before it (back to the last place), or, when none stands right before it, the
    // cards right after it (up to the next place). A card given two places is not read.
    let mut places: HashMap<usize, Vec<Where>> = HashMap::new();
    let is_place = |i: &usize| matches!(toks[*i], Tok::Place(_));
    for (k, t) in toks.iter().enumerate() {
        let Tok::Place(at) = t else { continue };
        let before = k.checked_sub(1).map(|i| &toks[i]);
        let run: Vec<usize> = if matches!(before, Some(Tok::Card(_) | Tok::Count(_, true))) {
            (0..k).rev().take_while(|i| !is_place(i)).collect()
        } else if matches!(toks.get(k + 1), Some(Tok::Card(_) | Tok::Count(_, false))) {
            (k + 1..toks.len()).take_while(|i| !is_place(i)).collect()
        } else {
            return Err(format!("“{}” is about no card", at.words()));
        };
        for i in run.into_iter().filter(|i| is_card(*i)) {
            let of = places.entry(i).or_default();
            if !of.contains(at) {
                of.push(*at);
            }
        }
    }
    let mut out = Vec::new();
    for (i, t) in toks.iter().enumerate() {
        let Tok::Card(card) = t else { continue };
        let place = match places.get(&i).map_or(&[][..], Vec::as_slice) {
            [one] => *one,
            [] if monster(*card) => Where::Field,
            [] => {
                return Err(
                    "a Spell or Trap with no place: say on the field, set, in GY, in hand or banished".to_string()
                );
            }
            many => {
                let at: Vec<&str> = many.iter().map(|w| w.words()).collect();
                return Err(format!("a card with two places ({}): give each card its own", at.join(" and ")));
            }
        };
        out.push(BoardCard { card: *card, place, n: counts.get(&i).copied().unwrap_or(1) });
    }
    Ok(out)
}

/// A text's words, lowercase letters and digits, each with what parts it from the one before.
fn words(s: &[u16]) -> Vec<Word> {
    let parts = |of: &str, unit: u16| of.encode_utf16().any(|c| c == unit);
    let mut out = Vec::new();
    let (mut hard, mut soft) = (false, false);
    let mut i = 0;
    while i < s.len() {
        if kotlin::is_letter_or_digit(s[i]) {
            let from = i;
            while i < s.len() && kotlin::is_letter_or_digit(s[i]) {
                i += 1;
            }
            let text = kotlin::lowercase(&text_of(&s[from..i]));
            out.push(Word { text, from, to: i, hard, soft });
            (hard, soft) = (false, false);
            continue;
        }
        hard |= parts(HARD, s[i]);
        soft |= parts(SOFT, s[i]);
        i += 1;
    }
    out
}
