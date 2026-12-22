//! `core/ai/report/book/BookGlossary.kt`, its words: the guide's sixteen terms, what each means, how a name finds one,
//! and which names a guide's own words are marked by. Each term's symbol is drawn, and is the layout's slice.
//!
//! Parity lane: `guide-style`.

use std::sync::LazyLock;

use crate::kotlin::{self, regex::Regex};

/// `BookGlossary.Kind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A phase of the turn.
    Phase,
    /// A zone.
    Zone,
    /// Something a player does.
    Action,
    /// What a card is for.
    Role,
}

/// `BookGlossary.Term`, its symbol left out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlossaryTerm {
    /// Its id.
    pub id: &'static str,
    /// Its kind.
    pub kind: Kind,
    /// The names it is written by, the first its own.
    pub names: &'static [&'static str],
    /// `BookGlossary.definitions[id]`: what it means, in the guide's own words.
    pub definition: &'static str,
}

const fn term(id: &'static str, kind: Kind, names: &'static [&'static str], definition: &'static str) -> GlossaryTerm {
    GlossaryTerm { id, kind, names, definition }
}

/// `BookGlossary.terms`, in their order.
pub const TERMS: &[GlossaryTerm] = &[
    term(
        "main-phase",
        Kind::Phase,
        &["Main Phase", "Main Phase 1", "Main Phase 2", "MP1", "MP2"],
        "The part of a turn in which its player summons, Sets and activates most of their cards. A turn has two, one each side of the Battle Phase.",
    ),
    term(
        "battle-phase",
        Kind::Phase,
        &["Battle Phase"],
        "The part of a turn in which its player's monsters may attack.",
    ),
    term(
        "end-phase",
        Kind::Phase,
        &["End Phase"],
        "The last part of a turn. What lasts until the end of the turn ends here, and some cards act in it.",
    ),
    term("hand", Kind::Zone, &["hand"], "The cards a player holds, hidden from the other player."),
    term(
        "deck",
        Kind::Zone,
        &["Deck", "Main Deck"],
        "The Main Deck: the 40 to 60 cards a player draws from, face-down.",
    ),
    term(
        "graveyard",
        Kind::Zone,
        &["Graveyard", "GY"],
        "Where used, destroyed and discarded cards go, face-up and open to both players. Written GY.",
    ),
    term(
        "normal-summon",
        Kind::Action,
        &["Normal Summon", "Normal Summoned", "Normal Summons"],
        "The one summon a turn a player may make from the hand by the rules alone, without a card's effect.",
    ),
    term(
        "special-summon",
        Kind::Action,
        &["Special Summon", "Special Summoned", "Special Summons"],
        "A summon made by a card's effect or by a monster's own condition, as many a turn as the cards allow.",
    ),
    term(
        "set",
        Kind::Action,
        &["Set"],
        "To place a card face-down: a Spell or Trap in its zone for later, or a monster in Defense Position.",
    ),
    term(
        "search",
        Kind::Action,
        &["search", "searches", "searched"],
        "To add a card from the Deck to the hand by a card's effect.",
    ),
    term(
        "activate",
        Kind::Action,
        &["activate", "activates", "activated", "activation"],
        "To use a card or an effect. It waits on the chain while the other player may answer it.",
    ),
    term(
        "negate",
        Kind::Action,
        &["negate", "negates", "negated", "negation"],
        "To stop a card's activation or its effect from doing what it says.",
    ),
    term(
        "starter",
        Kind::Role,
        &["starter", "starters"],
        "A card that begins the deck's plays on its own from the opening hand.",
    ),
    term(
        "extender",
        Kind::Role,
        &["extender", "extenders"],
        "A card that carries the plays on once they have begun, or begins them again after they were stopped.",
    ),
    term(
        "hand-trap",
        Kind::Role,
        &["hand trap", "hand traps", "handtrap", "handtraps"],
        "A card used from the hand on the other player's turn to stop their plays.",
    ),
    term(
        "brick",
        Kind::Role,
        &["brick", "bricks", "bricked"],
        "A card that does nothing in the opening hand, or a hand that cannot begin the deck's plays.",
    ),
];

static SPACE: LazyLock<Regex> = LazyLock::new(|| Regex::new("\\s+", false));
static NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[[^\]]*]]", false));

/// `BookGlossary.bareRun`: a phase's or an action's name with the glossary's own capitals, the longest first, no letter,
/// digit or bracket beside it.
static BARE: LazyLock<Regex> = LazyLock::new(|| {
    let mut names: Vec<&str> = TERMS
        .iter()
        .filter(|t| matches!(t.kind, Kind::Phase | Kind::Action))
        .flat_map(|t| t.names)
        .copied()
        .filter(|n| n.starts_with(|c: char| c.is_ascii_uppercase()))
        .collect();
    names.sort_by_key(|n| std::cmp::Reverse(n.len()));
    let any = names.iter().map(|n| format!("\\Q{n}\\E")).collect::<Vec<_>>().join("|");
    Regex::new(&format!(r"(?<![\p{{L}}\p{{N}}\[])({any})(?![\p{{L}}\p{{N}}\]])"), false)
});

fn key(name: &str) -> String {
    SPACE.replace(&kotlin::lowercase(kotlin::trim(name)), " ")
}

/// `BookGlossary.marked(text)`: each phase's or action's name outside `[[…]]` bracketed as a term.
#[must_use]
pub fn marked(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let bracketed = |from: usize, to: usize| {
        let run: String = chars[from..to].iter().collect();
        BARE.replace_with(&run, |m| format!("[[{}]]", m.value()))
    };
    let mut out = String::new();
    let mut at = 0;
    for m in NAME.find_all(text) {
        out.push_str(&bracketed(at, m.start));
        out.push_str(m.value());
        at = m.end;
    }
    out.push_str(&bracketed(at, chars.len()));
    out
}

/// `BookGlossary.find(name)`: the term written `name`, case and a plural's "s" or "es" aside.
#[must_use]
pub fn find(name: &str) -> Option<&'static GlossaryTerm> {
    let k = key(name);
    let by = |k: &str| TERMS.iter().find(|t| t.names.iter().any(|n| key(n) == k));
    by(&k).or_else(|| by(k.strip_suffix('s').unwrap_or(&k))).or_else(|| by(k.strip_suffix("es").unwrap_or(&k)))
}
