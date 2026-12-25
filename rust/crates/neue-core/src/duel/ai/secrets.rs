//! `core/duel/ai/Secrets.kt`: what Ai may never say aloud at the table. Its words go into the log its opponent reads, so
//! before a word of Ai's is written every name of a card of its own that the opponent cannot see becomes "a card".
//!
//! Parity lane: `duel-secrets`.

use std::cell::RefCell;
use std::collections::HashMap;

use crate::ai;
use crate::duel::state::DuelState;
use crate::duel::verbs::{DuelCatalog, name_of};
use crate::duel::view::DuelSight;
use crate::kotlin;

/// `Secrets.Redacted`: words with the hidden names taken out, and which.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Redacted {
    /// `text`.
    pub text: String,
    /// `hidden`.
    pub hidden: Vec<String>,
}

impl Redacted {
    /// `changed`.
    #[must_use]
    pub fn changed(&self) -> bool {
        !self.hidden.is_empty()
    }
}

/// `redact(text, s, opponent, aiSeat, catalog)`.
#[must_use]
pub fn redact(text: &str, s: &DuelState, opponent: i32, ai_seat: i32, catalog: &dyn DuelCatalog) -> Redacted {
    redactor(s, opponent, ai_seat, catalog).once(text)
}

fn longest_first<S: AsRef<str>>(names: &mut [S]) {
    names.sort_by_key(|n| std::cmp::Reverse(kotlin::length(n.as_ref())));
}

/// `names(s, opponent, aiSeat, catalog)`: the names that may not be said, the longest first, then their short forms. A
/// name that lies open to both seats is not secret; one the opponent alone sees, in their own hand, would tell them of Ai's
/// and Ai of theirs.
#[must_use]
pub fn names(s: &DuelState, opponent: i32, ai_seat: i32, catalog: &dyn DuelCatalog) -> Vec<String> {
    if s.solo || opponent == ai_seat {
        return Vec::new();
    }
    let visible = |uid: i32| DuelSight::sees(s, uid, Some(opponent));
    let known = |uid: i32| DuelSight::sees(s, uid, Some(ai_seat));
    let open = s.cards.values().filter(|c| known(c.uid) && visible(c.uid));
    let seen: Vec<String> = open.map(|c| kotlin::lowercase(&name_of(catalog, c))).collect();
    let mut secret = ai::distinct(
        s.cards
            .values()
            .filter(|c| (c.owner == ai_seat || c.controller == ai_seat) && !c.token && !visible(c.uid))
            .map(|c| name_of(catalog, c))
            .filter(|n| kotlin::length(n) >= 3 && !n.starts_with('#') && !seen.contains(&kotlin::lowercase(n))),
    );
    longest_first(&mut secret);
    // Of the cards Ai's seat knows: what it says is cut the same whatever the other seat hides.
    let its = s.cards.values().filter(|c| !c.token && (c.owner == ai_seat || known(c.uid)));
    let every = ai::distinct(its.map(|c| name_of(catalog, c)));
    let mut short = short_names(&secret, &seen, &every);
    short.retain(|n| !secret.contains(n));
    longest_first(&mut short);
    secret.extend(short);
    secret
}

/// `redactor(s, opponent, aiSeat, catalog)`.
#[must_use]
pub fn redactor(s: &DuelState, opponent: i32, ai_seat: i32, catalog: &dyn DuelCatalog) -> Redactor {
    let names = names(s, opponent, ai_seat, catalog);
    let over = if names.is_empty() { Vec::new() } else { over(&names, &seen(s, opponent, catalog)) };
    Redactor::new(names, over)
}

/// `seen(s, opponent, catalog)`: the names of the cards the opponent sees.
#[must_use]
pub fn seen(s: &DuelState, opponent: i32, catalog: &dyn DuelCatalog) -> Vec<String> {
    let visible = s.cards.values().filter(|c| DuelSight::sees(s, c.uid, Some(opponent)));
    ai::distinct(visible.map(|c| name_of(catalog, c)))
}

/// `over(names, seen)`: those of `seen` that hold one of the hidden `names`. They are passed over whole, for with a hidden name
/// cut out of it a card everyone reads would say which card that is. A hidden name itself, seen by the other seat alone, is no
/// such one.
#[must_use]
pub fn over(names: &[String], seen: &[String]) -> Vec<String> {
    let hidden: Vec<Vec<u32>> = names.iter().map(|name| folding(name)).collect();
    let itself = |name: &str| hidden.contains(&folding(name));
    seen.iter().filter(|name| !itself(name) && hidden.iter().any(|hidden| holds(name, hidden))).cloned().collect()
}

/// Whether a name holds a hidden one, or several of it.
fn holds(name: &str, hidden: &[u32]) -> bool {
    let name: Vec<char> = name.chars().collect();
    (0..name.len()).any(|at| ends(&name, hidden, at).is_some())
}

fn folding(name: &str) -> Vec<u32> {
    name.chars().map(folded).collect()
}

/// A code point as Java's `CASE_INSENSITIVE | UNICODE_CASE` compares it.
fn folded(c: char) -> u32 {
    kotlin::lowercase_code_point(kotlin::uppercase_code_point(u32::from(c)))
}

/// A letter or a number, which a name never stands against.
fn wordy(c: Option<&char>) -> bool {
    c.is_some_and(|c| kotlin::is_letter_code_point(u32::from(*c)) || kotlin::is_number_code_point(u32::from(*c)))
}

/// Where these folded letters end when they start at `at`, with no letter before them.
fn spelt(text: &[char], name: &[u32], at: usize) -> Option<usize> {
    if at > 0 && wordy(text.get(at - 1)) {
        return None;
    }
    let end = at + name.len();
    text.get(at..end)?.iter().zip(name).all(|(c, n)| folded(*c) == *n).then_some(end)
}

/// Where a name of these folded letters, standing as words, one of it or more, ends when it starts at `at`.
fn ends(text: &[char], name: &[u32], at: usize) -> Option<usize> {
    let end = spelt(text, name, at)?;
    // "Herons", "Foxes": more than one of a card names it as well as one does.
    let more = |letters: &[char]| {
        let there = text.get(end..end + letters.len())?;
        there.iter().zip(letters).all(|(c, n)| folded(*c) == folded(*n)).then_some(end + letters.len())
    };
    [more(&['e', 's']), more(&['s']), Some(end)].into_iter().flatten().find(|end| !wordy(text.get(*end)))
}

const OPEN: [char; 2] = ['[', '['];
const CLOSE: [char; 2] = [']', ']'];

/// `Redactor`: the names of one table made ready once, for the many lines of its log.
#[derive(Debug, Clone, Default)]
pub struct Redactor {
    /// `names`.
    pub names: Vec<String>,
    /// `over`: the names that stand as they are written ([`over`]).
    pub over: Vec<String>,
    kept: RefCell<HashMap<String, Redacted>>,
}

impl Redactor {
    /// `KEEP`: the texts whose answers are kept.
    const KEEP: usize = 512;

    /// `Redactor(names, over)`.
    #[must_use]
    pub fn new(names: Vec<String>, over: Vec<String>) -> Self {
        Self { names, over, kept: RefCell::default() }
    }

    /// `redact(text)`: [`Self::once`], its answer kept.
    #[must_use]
    pub fn redact(&self, text: &str) -> Redacted {
        if let Some(said) = self.kept.borrow().get(text) {
            return said.clone();
        }
        let said = self.once(text);
        let mut kept = self.kept.borrow_mut();
        if kept.len() >= Self::KEEP {
            kept.clear();
        }
        kept.insert(text.to_string(), said.clone());
        said
    }

    /// `once(text)`: `text` with every hidden name "a card", and the names that stood in it.
    #[must_use]
    pub fn once(&self, text: &str) -> Redacted {
        let mut parts = vec![Part { text: text.chars().collect(), passed: false }];
        let mut hidden = Vec::new();
        let mut left: Vec<&String> = self.over.iter().collect();
        longest_first(&mut left);
        for name in &self.names {
            let folded = folding(name);
            // A name to pass over comes just before the first hidden one it holds.
            let (here, later): (Vec<_>, Vec<_>) = left.into_iter().partition(|over| holds(over, &folded));
            left = later;
            for over in here {
                let over = folding(over);
                parts = parts.into_iter().flat_map(|part| part.around(&over)).collect();
            }
            let mut found = false;
            for part in parts.iter_mut().filter(|part| !part.passed) {
                if let Some(next) = without(&part.text, &folded) {
                    (part.text, found) = (next, true);
                }
            }
            if found {
                hidden.push(name.clone());
            }
        }
        Redacted { text: parts.into_iter().flat_map(|part| part.text).collect(), hidden }
    }

    /// `arriving(text)`: `text` as it stands while more of it comes, redacted: a name begun at its end waits until it is told
    /// whether it is one, so the first words of a card's name are not read before the last ones make it a secret.
    #[must_use]
    pub fn arriving(&self, text: &str) -> String {
        let chars: Vec<char> = text.chars().collect();
        let names: Vec<Vec<u32>> = self.names.iter().map(|name| folding(name)).collect();
        let over: Vec<Vec<u32>> = self.over.iter().map(|name| folding(name)).collect();
        let longest = names.iter().chain(&over).map(Vec::len).max().unwrap_or(0);
        let begun = |at: &usize| {
            let end = &chars[*at..];
            let begins =
                |name: &Vec<u32>| name.len() > end.len() && end.iter().zip(name).all(|(c, n)| folded(*c) == *n);
            let first = !wordy(at.checked_sub(1).and_then(|before| chars.get(before)));
            first && names.iter().chain(&over).any(begins)
        };
        if let Some(from) = (chars.len().saturating_sub(longest)..chars.len()).find(begun) {
            let told: String = chars[..from].iter().collect();
            return self.once(told.strip_suffix("[[").unwrap_or(&told)).text;
        }
        // "Foxe" is "Foxes" but for a letter: more than one of a card, one of them whole.
        let Some((last, before)) = chars.split_last().filter(|(last, _)| folded(**last) == folded('e')) else {
            return self.once(text).text;
        };
        let ends =
            |name: &Vec<u32>| before.len().checked_sub(name.len()).is_some_and(|at| spelt(before, name, at).is_some());
        let several = names.iter().any(ends);
        let told: String = before.iter().chain((!several).then_some(last)).collect();
        self.once(&told).text
    }
}

/// Words still to be read, or a name passed over, which stands as it is.
struct Part {
    text: Vec<char>,
    passed: bool,
}

impl Part {
    /// These words with every whole `name` in them a part of its own, passed over.
    fn around(self, name: &[u32]) -> Vec<Part> {
        if self.passed {
            return vec![self];
        }
        let (mut out, mut open) = (Vec::new(), Vec::new());
        let mut at = 0;
        while at < self.text.len() {
            if let Some(end) = spelt(&self.text, name, at).filter(|end| !wordy(self.text.get(*end))) {
                out.push(Part { text: std::mem::take(&mut open), passed: false });
                out.push(Part { text: self.text[at..end].to_vec(), passed: true });
                at = end;
            } else {
                open.push(self.text[at]);
                at += 1;
            }
        }
        out.push(Part { text: open, passed: false });
        out
    }
}

/// Every place a name stands, "a card" instead, the brackets of a link round it with it; none where it stands nowhere.
fn without(text: &[char], name: &[u32]) -> Option<Vec<char>> {
    let mut out = Vec::new();
    let mut found = false;
    let mut at = 0;
    while at < text.len() {
        let linked = text[at..].starts_with(&OPEN).then(|| ends(text, name, at + OPEN.len())).flatten();
        if let Some(end) = linked.or_else(|| ends(text, name, at)) {
            found = true;
            out.extend("a card".chars());
            at = if text[end..].starts_with(&CLOSE) { end + CLOSE.len() } else { end };
        } else {
            out.push(text[at]);
            at += 1;
        }
    }
    found.then_some(out)
}

/// `shortNames(secret, seen, everyName)`: how players shorten a secret name, where the short form says it is that card
/// and no other: distinctive, no head of another card on the table, and not the opponent's to see already.
#[must_use]
pub fn short_names(secret: &[String], seen: &[String], every: &[String]) -> Vec<String> {
    let heads: Vec<String> = every.iter().filter_map(|n| head(n)).map(|h| kotlin::lowercase(&h)).collect();
    ai::distinct(secret.iter().filter_map(|name| {
        let h = head(name)?;
        let lower = kotlin::lowercase(&h);
        let words = h.split(' ').filter(|w| !kotlin::is_blank(w)).count();
        let letters = h.encode_utf16().filter(|u| kotlin::is_letter_code_point(u32::from(*u))).count();
        let distinctive = words >= 2 || (letters >= 5 && !COMMON.contains(&lower.as_str()));
        let alone = heads.iter().filter(|x| **x == lower).count() <= 1;
        let known = seen.iter().any(|s| *s == lower || word_run(s, &lower));
        (distinctive && alone && !known).then_some(h)
    }))
}

/// `head(name)`: the part of a name before what a player drops when saying it; none for a name with no such part.
#[must_use]
pub fn head(name: &str) -> Option<String> {
    let low = name.to_ascii_lowercase();
    let cut = [" - ", " & ", ", ", " of the "].iter().filter_map(|sep| low.find(sep).filter(|i| *i > 0)).min()?;
    let head = kotlin::trim(&name[..cut]);
    (!head.is_empty()).then(|| head.to_string())
}

/// Whether `run` stands in `text` as whole words.
fn word_run(text: &str, run: &str) -> bool {
    let text: Vec<char> = text.chars().collect();
    let run: Vec<char> = run.chars().collect();
    (0..text.len()).any(|i| {
        text[i..].starts_with(&run)
            && !wordy(i.checked_sub(1).and_then(|k| text.get(k)))
            && !wordy(text.get(i + run.len()))
    })
}

/// `Options`: a choice as the opponent may read it, and what each shown answer stood for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Options {
    /// `shown`.
    pub shown: Vec<String>,
    /// `stoodFor`: each shown answer and Ai's own words behind it.
    pub stood_for: Vec<(String, String)>,
}

/// `options(options, s, opponent, aiSeat, catalog)`: a choice's answers with Ai's hidden cards taken out, and numbered
/// where two then read alike.
#[must_use]
pub fn options(options: &[String], s: &DuelState, opponent: i32, ai_seat: i32, catalog: &dyn DuelCatalog) -> Options {
    let redactor = redactor(s, opponent, ai_seat, catalog);
    let mut out = Options::default();
    for o in options {
        let said = redactor.once(o).text;
        let mut label = said.clone();
        let mut n = 2;
        while out.stood_for.iter().any(|(k, _)| *k == label) {
            label = format!("{said} ({n})");
            n += 1;
        }
        out.shown.push(label.clone());
        out.stood_for.push((label, o.clone()));
    }
    out
}

/// `answer(answer, options)`: what the person picked, in Ai's own words again.
#[must_use]
pub fn answer(answer: &str, options: &Options) -> String {
    let said: Vec<&str> = answer
        .split("; ")
        .map(|part| options.stood_for.iter().find(|(k, _)| k == part).map_or(part, |(_, own)| own.as_str()))
        .collect();
    said.join("; ")
}

/// `COMMON`: words a card's name may begin with that are words of their own, which a player says without naming a card.
pub const COMMON: &[&str] = &[
    "about",
    "above",
    "after",
    "again",
    "against",
    "ancient",
    "angel",
    "attack",
    "battle",
    "beast",
    "black",
    "blade",
    "blast",
    "blaze",
    "blood",
    "bonds",
    "brave",
    "break",
    "burst",
    "chain",
    "chaos",
    "charge",
    "circle",
    "cosmic",
    "crystal",
    "curse",
    "cyber",
    "damage",
    "darkness",
    "death",
    "defense",
    "demon",
    "destiny",
    "destroy",
    "destruction",
    "divine",
    "double",
    "dragon",
    "dream",
    "earth",
    "effect",
    "elemental",
    "emperor",
    "empress",
    "eternal",
    "evil",
    "extra",
    "fairy",
    "field",
    "fiend",
    "final",
    "first",
    "flame",
    "force",
    "fusion",
    "galaxy",
    "ghost",
    "giant",
    "golden",
    "grand",
    "grave",
    "great",
    "guardian",
    "heart",
    "heavy",
    "hero",
    "holy",
    "infinite",
    "knight",
    "light",
    "little",
    "lord",
    "machine",
    "magic",
    "magical",
    "master",
    "mirror",
    "monster",
    "mystic",
    "mystical",
    "night",
    "normal",
    "number",
    "phantom",
    "phase",
    "power",
    "queen",
    "rescue",
    "return",
    "ritual",
    "royal",
    "sacred",
    "second",
    "shadow",
    "silent",
    "silver",
    "solemn",
    "special",
    "spell",
    "spirit",
    "storm",
    "summon",
    "super",
    "sword",
    "their",
    "there",
    "these",
    "third",
    "those",
    "thunder",
    "token",
    "tribute",
    "triple",
    "twilight",
    "ultimate",
    "under",
    "water",
    "where",
    "which",
    "white",
    "while",
    "witch",
    "world",
    "would",
    "zombie",
];
