//! `core/duel/text/PileWords.kt`: the piles' words, one table: each pile's code, its names, its `o`-forms and its prose,
//! and what the line, the questions, the random line, the shuffle and the log read of it. The tables never all agreed,
//! and each difference is a field of its own.
//!
//! Parity lane: `duel-vocabulary`.

use super::command::QueryKind;
use crate::duel::state::PileKind;

/// `PileWords.Entry`: one pile's words.
#[derive(Debug, Clone, Copy)]
pub struct Entry {
    /// `kind`.
    pub kind: PileKind,
    /// `code`: its table notation.
    pub code: &'static str,
    /// `names`: the words that name it beside the code.
    pub names: &'static [&'static str],
    /// `phrases`: what a question may also say.
    pub phrases: &'static [&'static str],
    /// `theirs`: the random line's words for the other seat's.
    pub theirs: &'static [&'static str],
    /// `line`: what a move's "from" or "to" names it by.
    pub line: &'static [&'static str],
    /// `prose`: the log's words for it as a destination.
    pub prose: &'static str,
}

impl Entry {
    /// `bare`: the pile's bare word as a question: its code, but the hand's is its name.
    #[must_use]
    pub fn bare(&self) -> &'static str {
        if self.code.len() > 1 { self.code } else { self.names[0] }
    }
}

/// `ENTRIES`.
pub const ENTRIES: &[Entry] = &[
    Entry {
        kind: PileKind::Hand,
        code: "h",
        names: &["hand"],
        phrases: &["cards in hand"],
        theirs: &["oh", "ohand"],
        line: &["hand"],
        prose: "the hand",
    },
    Entry {
        kind: PileKind::Gy,
        code: "gy",
        names: &["grave", "graveyard"],
        phrases: &["grave yard"],
        theirs: &["ogy"],
        line: &["gy", "grave", "graveyard"],
        prose: "the GY",
    },
    Entry {
        kind: PileKind::Banished,
        code: "ban",
        names: &["banished", "banishment"],
        phrases: &["banished cards"],
        theirs: &["oban"],
        line: &["banish", "banished", "removed", "exile"],
        prose: "banishment",
    },
    Entry {
        kind: PileKind::Extra,
        code: "ex",
        names: &["extra", "ed"],
        phrases: &["extra deck"],
        theirs: &["oex", "oed"],
        line: &["extra", "ed"],
        prose: "the Extra Deck",
    },
    Entry {
        kind: PileKind::Deck,
        code: "dk",
        names: &["deck"],
        phrases: &[],
        theirs: &["odk", "odeck"],
        line: &["deck"],
        prose: "the Deck",
    },
];

/// `of(kind)`.
#[must_use]
pub fn of(kind: PileKind) -> &'static Entry {
    let at = match kind {
        PileKind::Hand => 0,
        PileKind::Gy => 1,
        PileKind::Banished => 2,
        PileKind::Extra => 3,
        PileKind::Deck => 4,
    };
    &ENTRIES[at]
}

/// `LINE[word]`: a pile after a move's "from" or "to".
#[must_use]
pub fn line(word: &str) -> Option<PileKind> {
    ENTRIES.iter().find(|e| e.line.contains(&word)).map(|e| e.kind)
}

/// `RANDOM[word]`: the random line's pile, and whether it is the other seat's.
#[must_use]
pub fn random(word: &str) -> Option<(bool, PileKind)> {
    ENTRIES.iter().find_map(|e| {
        if e.code == word || e.names.contains(&word) {
            Some((false, e.kind))
        } else {
            e.theirs.contains(&word).then_some((true, e.kind))
        }
    })
}

/// `QUERY[words]`: the pile a question asks about, by its bare word, its names or its phrases.
#[must_use]
pub fn query(words: &str) -> Option<QueryKind> {
    let asked = |e: &&Entry| e.bare() == words || e.names.contains(&words) || e.phrases.contains(&words);
    ENTRIES.iter().find(asked).map(|e| match e.kind {
        PileKind::Hand => QueryKind::Hand,
        PileKind::Gy => QueryKind::Gy,
        PileKind::Banished => QueryKind::Banished,
        PileKind::Extra => QueryKind::Extra,
        PileKind::Deck => QueryKind::Deck,
    })
}

/// `word in QUERY_THEIRS`: the words a question takes with an `o` in front: each pile's bare word, and "field".
#[must_use]
pub fn query_theirs(word: &str) -> bool {
    word == "field" || ENTRIES.iter().any(|e| e.bare() == word)
}

/// `SHUFFLE[word]`: the piles a shuffle takes.
#[must_use]
pub fn shuffle(word: &str) -> Option<PileKind> {
    let kinds = [PileKind::Hand, PileKind::Extra, PileKind::Deck];
    kinds.into_iter().find(|k| of(*k).bare() == word || of(*k).names.contains(&word))
}

/// `prose(kind)`.
#[must_use]
pub fn prose(kind: PileKind) -> &'static str {
    of(kind).prose
}

/// `randomProse(kind, bottom, down)`: the random line's destination, with the Deck's end and a face-down banishment.
#[must_use]
pub fn random_prose(kind: PileKind, bottom: bool, down: bool) -> String {
    let words = prose(kind);
    match kind {
        PileKind::Deck => format!("the {} of {words}", if bottom { "bottom" } else { "top" }),
        PileKind::Banished if down => format!("{words}, face-down"),
        _ => words.to_string(),
    }
}
