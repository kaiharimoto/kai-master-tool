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
    Redactor::new(names(s, opponent, ai_seat, catalog)).once(text)
}

fn longest_first(names: &mut [String]) {
    names.sort_by_key(|n| std::cmp::Reverse(kotlin::length(n)));
}

/// `names(s, opponent, aiSeat, catalog)`: the names that may not be said, the longest first, then their short forms. A
/// name the opponent sees anywhere is not secret.
#[must_use]
pub fn names(s: &DuelState, opponent: i32, ai_seat: i32, catalog: &dyn DuelCatalog) -> Vec<String> {
    if s.solo || opponent == ai_seat {
        return Vec::new();
    }
    let visible = |uid: i32| DuelSight::sees(s, uid, Some(opponent));
    let seen: Vec<String> =
        s.cards.values().filter(|c| visible(c.uid)).map(|c| kotlin::lowercase(&name_of(catalog, c))).collect();
    let mut secret = ai::distinct(
        s.cards
            .values()
            .filter(|c| (c.owner == ai_seat || c.controller == ai_seat) && !c.token && !visible(c.uid))
            .map(|c| name_of(catalog, c))
            .filter(|n| kotlin::length(n) >= 3 && !n.starts_with('#') && !seen.contains(&kotlin::lowercase(n))),
    );
    longest_first(&mut secret);
    let every = ai::distinct(s.cards.values().filter(|c| !c.token).map(|c| name_of(catalog, c)));
    let mut short = short_names(&secret, &seen, &every);
    short.retain(|n| !secret.contains(n));
    longest_first(&mut short);
    secret.extend(short);
    secret
}

/// `redactor(s, opponent, aiSeat, catalog)`.
#[must_use]
pub fn redactor(s: &DuelState, opponent: i32, ai_seat: i32, catalog: &dyn DuelCatalog) -> Redactor {
    Redactor::new(names(s, opponent, ai_seat, catalog))
}

/// A code point as Java's `CASE_INSENSITIVE | UNICODE_CASE` compares it.
fn folded(c: char) -> u32 {
    kotlin::lowercase_code_point(kotlin::uppercase_code_point(u32::from(c)))
}

/// A letter or a number, which a name never stands against.
fn wordy(c: Option<&char>) -> bool {
    c.is_some_and(|c| kotlin::is_letter_code_point(u32::from(*c)) || kotlin::is_number_code_point(u32::from(*c)))
}

/// Where a name of these folded letters, standing as words, one of it or more, ends when it starts at `at`.
fn ends(text: &[char], name: &[u32], at: usize) -> Option<usize> {
    if at > 0 && wordy(text.get(at - 1)) {
        return None;
    }
    let end = at + name.len();
    let there = text.get(at..end)?;
    if !there.iter().zip(name).all(|(c, n)| folded(*c) == *n) {
        return None;
    }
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
    kept: RefCell<HashMap<String, Redacted>>,
}

impl Redactor {
    /// `KEEP`: the texts whose answers are kept.
    const KEEP: usize = 512;

    /// `Redactor(names)`.
    #[must_use]
    pub fn new(names: Vec<String>) -> Self {
        Self { names, kept: RefCell::default() }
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
        let mut out: Vec<char> = text.chars().collect();
        let mut hidden = Vec::new();
        for name in &self.names {
            let folded: Vec<u32> = name.chars().map(folded).collect();
            if let Some(next) = without(&out, &folded) {
                hidden.push(name.clone());
                out = next;
            }
        }
        Redacted { text: out.into_iter().collect(), hidden }
    }

    /// `arriving(text)`: `text` as it stands while more of it comes, redacted: a name begun at its end waits until it is told
    /// whether it is one, so the first words of a card's name are not read before the last ones make it a secret.
    #[must_use]
    pub fn arriving(&self, text: &str) -> String {
        let chars: Vec<char> = text.chars().collect();
        let names: Vec<Vec<u32>> = self.names.iter().map(|name| name.chars().map(folded).collect()).collect();
        let longest = names.first().map_or(0, Vec::len);
        let begun = |at: &usize| {
            let end = &chars[*at..];
            let begins =
                |name: &Vec<u32>| name.len() > end.len() && end.iter().zip(name).all(|(c, n)| folded(*c) == *n);
            !wordy(at.checked_sub(1).and_then(|before| chars.get(before))) && names.iter().any(begins)
        };
        let Some(from) = (chars.len().saturating_sub(longest)..chars.len()).find(begun) else {
            return self.once(text).text;
        };
        let told: String = chars[..from].iter().collect();
        self.once(told.strip_suffix("[[").unwrap_or(&told)).text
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
