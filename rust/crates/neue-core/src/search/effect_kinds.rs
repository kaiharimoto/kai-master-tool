//! `core/search/EffectKinds.kt`: what a card does, read off its printed text by phrasing.
//!
//! Kotlin reads each kind with a `java.util.regex` pattern over the text lowered whole (`String.lowercase()`,
//! [`kotlin::lowercase`]). The patterns are short, and are written out here by hand rather than handed to an engine,
//! because the JDK's rules are the answer and they are no engine's defaults (as `cards/wikitext.rs` does for the
//! banlist pages):
//!
//! - `\b` is ASCII since JDK 19 (`[a-zA-Z0-9_]` on either side), yet looks through a non-spacing mark to the letter it
//!   sits on, a letter of any script; a mark after a character past U+FFFF finds half a pair there, and no letter.
//! - `\d` and `\s` are ASCII.
//! - `[^.]{0,n}` counts code points, not UTF-16 units, and crosses a line's end.
//!
//! Only whether a pattern is found anywhere is asked, so a lazy quantifier is read as any length in its range; and
//! the three patterns Kotlin removes before it looks for a word (`replace(Regex, "")`) are removed leftmost first,
//! each at most one way at a place.

use crate::kotlin;
use crate::model::card::{Card, CardCategory};

search_enum! {
    /// `EffectKind`: what a card does, as the deck builders people already use file it.
    pub enum EffectKind {
        /// It adds a card from the Deck to the hand.
        Search = "SEARCH",
        /// It Special Summons.
        SpecialSummon = "SPECIAL_SUMMON",
        /// It draws.
        Draw = "DRAW",
        /// It negates.
        Negate = "NEGATE",
        /// It destroys.
        Destroy = "DESTROY",
        /// It banishes.
        Banish = "BANISH",
        /// It sends a card to the GY.
        SendToGy = "SEND_TO_GY",
        /// It returns a card to the hand.
        Bounce = "BOUNCE",
        /// It Sets a Spell or Trap from somewhere.
        Set = "SET",
        /// It gains Life Points.
        Recover = "RECOVER",
        /// It inflicts damage.
        Burn = "BURN",
        /// It makes a Token.
        Token = "TOKEN",
        /// It is protected.
        Protection = "PROTECTION",
        /// It works from the hand on the opponent's turn.
        HandTrap = "HAND_TRAP",
        /// It locks what players may do.
        Floodgate = "FLOODGATE",
    }
}

impl EffectKind {
    /// `label`: the filter's word for the kind.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Search => "Search",
            Self::SpecialSummon => "Special Summon",
            Self::Draw => "Draw",
            Self::Negate => "Negate",
            Self::Destroy => "Destroy",
            Self::Banish => "Banish",
            Self::SendToGy => "Send to GY",
            Self::Bounce => "Return to hand",
            Self::Set => "Set",
            Self::Recover => "Gain LP",
            Self::Burn => "Burn",
            Self::Token => "Token",
            Self::Protection => "Protection",
            Self::HandTrap => "Hand trap",
            Self::Floodgate => "Floodgate",
        }
    }
}

/// `EffectKinds.of`: every kind `card` does, in [`EffectKind::ENTRIES`]' order.
#[must_use]
pub fn of(card: &Card) -> Vec<EffectKind> {
    let text = Lowered::of(card);
    EffectKind::ENTRIES.iter().copied().filter(|kind| matches(card, *kind, &text)).collect()
}

/// `EffectKinds.hasAll`: whether `card` does every one of `kinds`; never for a card with no text, even of no kinds.
#[must_use]
pub fn has_all(card: &Card, kinds: &[EffectKind]) -> bool {
    if card.description.is_empty() {
        return false;
    }
    let text = Lowered::of(card);
    kinds.iter().all(|kind| matches(card, *kind, &text))
}

/// A card's text lowered whole, as text and as code points.
struct Lowered {
    text: String,
    points: Vec<char>,
}

impl Lowered {
    fn of(card: &Card) -> Self {
        let text = kotlin::lowercase(&card.description);
        let points = text.chars().collect();
        Self { text, points }
    }
}

/// `cannot be (destroyed|targeted)|unaffected by|cannot be tributed|cannot be banished`: words, found anywhere.
const PROTECTED: [&str; 5] =
    ["cannot be destroyed", "cannot be targeted", "unaffected by", "cannot be tributed", "cannot be banished"];

/// `EffectKinds.matches`: whether `card`, its text lowered, does `kind`.
fn matches(card: &Card, kind: EffectKind, lowered: &Lowered) -> bool {
    let (text, s) = (lowered.text.as_str(), lowered.points.as_slice());
    match kind {
        EffectKind::Search => search(s),
        EffectKind::SpecialSummon => removed(s, no_summon).contains("special summon"),
        EffectKind::Draw => draw(s),
        // "This card's Normal Summon cannot be negated" is not a negation.
        EffectKind::Negate => removed(s, cannot_be_negated).contains("negate"),
        EffectKind::Destroy => text.replace("cannot be destroyed", "").contains("destroy"),
        EffectKind::Banish => text.replace("cannot be banished", "").contains("banish"),
        EffectKind::SendToGy => send_to_gy(s),
        EffectKind::Bounce => bounce(s),
        EffectKind::Set => set(s),
        EffectKind::Recover => recover(s),
        EffectKind::Burn => burn(s),
        EffectKind::Token => text.contains("token"),
        EffectKind::Protection => PROTECTED.iter().any(|words| text.contains(words)),
        // A monster's Quick Effect paid for from the hand, or one that summons itself from it; or a Trap that may be
        // activated from the hand.
        EffectKind::HandTrap => match card.category() {
            CardCategory::Monster => {
                text.contains("quick effect")
                    && [
                        "discard this card",
                        "send this card from your hand",
                        "banish this card from your hand",
                        "reveal this card in your hand",
                        "special summon this card from your hand",
                    ]
                    .iter()
                    .any(|words| text.contains(words))
            }
            CardCategory::Trap => text.contains("activate this card from your hand"),
            _ => false,
        },
        EffectKind::Floodgate => floodgate(s),
    }
}

// -------------------------------------------------------------------------------------------------------------
// The JDK's pattern rules over code points.
// -------------------------------------------------------------------------------------------------------------

/// `\w` without `UNICODE_CHARACTER_CLASS`: what `\b` reads as a word since JDK 19.
fn ascii_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// `Character.getType(c) == NON_SPACING_MARK`.
fn mark(c: char) -> bool {
    kotlin::is_non_spacing_mark(u32::from(c))
}

/// `Pattern.hasBaseCharacter` from the code point before `at` backwards, the mark at `at` passed: a letter or digit
/// of any script under the marks. A character past U+FFFF is met by its low surrogate first, which is neither.
fn based(s: &[char], at: usize) -> bool {
    for c in s[..at].iter().rev() {
        let Ok(unit) = u16::try_from(u32::from(*c)) else { return false };
        if kotlin::is_letter_or_digit(unit) {
            return true;
        }
        if !mark(*c) {
            return false;
        }
    }
    false
}

/// `\b` before the code point at `at`: a word on one side and not the other, a mark counting as the word it sits on.
fn boundary(s: &[char], at: usize) -> bool {
    // A mark before `at` that is past U+FFFF is a mark, but the JDK looks for its letter from the mark's low surrogate,
    // which is neither a letter nor a mark: it sits on no word.
    let left = at
        .checked_sub(1)
        .and_then(|before| s.get(before))
        .is_some_and(|c| ascii_word(*c) || (mark(*c) && u16::try_from(u32::from(*c)).is_ok() && based(s, at - 1)));
    let right = s.get(at).is_some_and(|c| ascii_word(*c) || (mark(*c) && based(s, at)));
    left != right
}

/// `literal` at `at`; where it ends.
fn lit(s: &[char], at: usize, literal: &str) -> Option<usize> {
    let mut end = at;
    for want in literal.chars() {
        if s.get(end) != Some(&want) {
            return None;
        }
        end += 1;
    }
    Some(end)
}

/// `[^.]{0,most}` from `from`, then `then` from where it stopped, at any length it may take.
fn within(s: &[char], from: usize, most: usize, then: impl Fn(usize) -> bool) -> bool {
    let mut at = from;
    loop {
        if then(at) {
            return true;
        }
        if at - from == most {
            return false;
        }
        match s.get(at) {
            Some(c) if *c != '.' => at += 1,
            _ => return false,
        }
    }
}

/// `find()`: the pattern at some place, from the first.
fn found(s: &[char], at: impl Fn(usize) -> bool) -> bool {
    (0..=s.len()).any(at)
}

/// `\bword` at `at`; where it ends.
fn word_at(s: &[char], at: usize, word: &str) -> Option<usize> {
    if boundary(s, at) { lit(s, at, word) } else { None }
}

/// Any of `choices` at `at`; where it ends, for each that is there.
fn any_of<'a>(s: &'a [char], at: usize, choices: &'a [&str]) -> impl Iterator<Item = usize> + 'a {
    choices.iter().filter_map(move |choice| lit(s, at, choice))
}

// -------------------------------------------------------------------------------------------------------------
// Each kind's pattern.
// -------------------------------------------------------------------------------------------------------------

/// `\badd\b[^.]{0,140}?\bfrom your (deck|deck or gy|deck or banishment|deck and/or gy)\b[^.]{0,40}?\bto your hand`
fn search(s: &[char]) -> bool {
    const FROM: [&str; 4] = ["deck", "deck or gy", "deck or banishment", "deck and/or gy"];
    found(s, |i| {
        word_at(s, i, "add").is_some_and(|end| {
            boundary(s, end)
                && within(s, end, 140, |k| {
                    word_at(s, k, "from your ").is_some_and(|f| {
                        any_of(s, f, &FROM)
                            .any(|g| boundary(s, g) && within(s, g, 40, |m| word_at(s, m, "to your hand").is_some()))
                    })
                })
        })
    })
}

/// `\bdraws? (\d|a card|cards|one|two|three|1 card|2 cards)`
fn draw(s: &[char]) -> bool {
    const WHAT: [&str; 7] = ["a card", "cards", "one", "two", "three", "1 card", "2 cards"];
    let then = |at: usize| {
        lit(s, at, " ")
            .is_some_and(|w| s.get(w).is_some_and(char::is_ascii_digit) || any_of(s, w, &WHAT).next().is_some())
    };
    found(s, |i| word_at(s, i, "draw").is_some_and(|end| (s.get(end) == Some(&'s') && then(end + 1)) || then(end)))
}

/// `\bsend[^.]{0,120}?\bto the gy\b`
fn send_to_gy(s: &[char]) -> bool {
    found(s, |i| {
        word_at(s, i, "send")
            .is_some_and(|end| within(s, end, 120, |k| word_at(s, k, "to the gy").is_some_and(|g| boundary(s, g))))
    })
}

/// `\breturn[^.]{0,100}?\bto the (hand|owner's hand|owners' hands|hands?)\b`
fn bounce(s: &[char]) -> bool {
    const WHERE: [&str; 5] = ["hand", "owner's hand", "owners' hands", "hands", "hand"];
    found(s, |i| {
        word_at(s, i, "return").is_some_and(|end| {
            within(s, end, 100, |k| {
                word_at(s, k, "to the ").is_some_and(|t| any_of(s, t, &WHERE).any(|w| boundary(s, w)))
            })
        })
    })
}

/// `\bset (\d |1 |one |a )?[^.]{0,60}?(spell|trap|card)[^.]{0,60}?\bfrom your (deck|gy|hand)`
fn set(s: &[char]) -> bool {
    const COUNT: [&str; 3] = ["1 ", "one ", "a "];
    const WHAT: [&str; 3] = ["spell", "trap", "card"];
    const FROM: [&str; 3] = ["deck", "gy", "hand"];
    let rest = |at: usize| {
        within(s, at, 60, |k| {
            any_of(s, k, &WHAT).any(|w| {
                within(s, w, 60, |m| word_at(s, m, "from your ").is_some_and(|f| any_of(s, f, &FROM).next().is_some()))
            })
        })
    };
    found(s, |i| {
        word_at(s, i, "set ").is_some_and(|p| {
            let digit = s.get(p).is_some_and(char::is_ascii_digit) && s.get(p + 1) == Some(&' ');
            (digit && rest(p + 2)) || any_of(s, p, &COUNT).any(rest) || rest(p)
        })
    })
}

/// `\bgains? [^.]{0,30}?\blp\b`
fn recover(s: &[char]) -> bool {
    let then = |at: usize| {
        lit(s, at, " ").is_some_and(|p| within(s, p, 30, |k| word_at(s, k, "lp").is_some_and(|e| boundary(s, e))))
    };
    found(s, |i| word_at(s, i, "gain").is_some_and(|end| (s.get(end) == Some(&'s') && then(end + 1)) || then(end)))
}

/// `\binflict[^.]{0,60}?\bdamage to (your opponent|each player|both players)`
fn burn(s: &[char]) -> bool {
    const WHOM: [&str; 3] = ["your opponent", "each player", "both players"];
    found(s, |i| {
        word_at(s, i, "inflict").is_some_and(|end| {
            within(s, end, 60, |k| word_at(s, k, "damage to ").is_some_and(|d| any_of(s, d, &WHOM).next().is_some()))
        })
    })
}

/// `\s`: ASCII white space.
fn space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r')
}

/// `\b(neither player can|your opponent cannot|players cannot)\b(?!\s+(?:target\b|activate[^.]{0,80}?\bin response\b))`
///
/// A lock on what players may do, but not "neither player can target this card" (protection) or "your opponent
/// cannot activate cards or effects in response" (a lock on one activation).
fn floodgate(s: &[char]) -> bool {
    const WHO: [&str; 3] = ["neither player can", "your opponent cannot", "players cannot"];
    // What the lookahead refuses: white space, then a target or an activation in response. Neither starts with a
    // space, so only the whole run of white space can be followed by one.
    let excepted = |at: usize| {
        let mut after = at;
        while s.get(after).copied().is_some_and(space) {
            after += 1;
        }
        after > at
            && (lit(s, after, "target").is_some_and(|t| boundary(s, t))
                || lit(s, after, "activate").is_some_and(|a| {
                    within(s, a, 80, |k| word_at(s, k, "in response").is_some_and(|r| boundary(s, r)))
                }))
    };
    found(s, |i| boundary(s, i) && any_of(s, i, &WHO).any(|end| boundary(s, end) && !excepted(end)))
}

/// `text.replace(pattern, "")`: each match removed, leftmost first, the search going on after it.
fn removed(s: &[char], pattern: fn(&[char], usize) -> Option<usize>) -> String {
    let mut out = String::with_capacity(s.len());
    let mut at = 0;
    while let Some(c) = s.get(at) {
        if let Some(end) = pattern(s, at) {
            at = end;
        } else {
            out.push(*c);
            at += 1;
        }
    }
    out
}

/// `(must (first )?be|can only be|must be|can be) special summoned` at `at`: where it ends; Kotlin's `cannot be` is [`no_summon`]'s. Each alternative is
/// tried in its order, the optional `first ` taken first, and each with the rest of the pattern.
fn summon_condition(s: &[char], at: usize) -> Option<usize> {
    let rest = |from: usize| lit(s, from, " special summoned");
    lit(s, at, "must first be")
        .and_then(rest)
        .or_else(|| lit(s, at, "must be").and_then(rest))
        .or_else(|| lit(s, at, "can only be").and_then(rest))
        .or_else(|| lit(s, at, "can be").and_then(rest))
}

/// What says "special summon" and summons nothing: how the card itself comes out ([`summon_condition`]), and what players may not do, or may
/// do alone: "you cannot Special Summon monsters, except", "cannot be Normal or Special Summoned"; and what only [`waits`] for one. Kotlin reads those as
/// summoning.
fn no_summon(s: &[char], at: usize) -> Option<usize> {
    summon_condition(s, at)
        .or_else(|| lit(s, at, "cannot be ").and_then(|from| past(s, from, "special summoned")))
        .or_else(|| {
            any_of(s, at, &["cannot ", "neither player can ", "can only "])
                .find_map(|from| past(s, from, "special summon"))
        })
        .or_else(|| waits(s, at))
        .or_else(|| told(s, at))
}

/// `end` past the other summons that may stand before it: "cannot Normal Summon/Set or Special Summon".
fn past(s: &[char], from: usize, end: &str) -> Option<usize> {
    let mut at = from;
    loop {
        if let Some(end) = lit(s, at, end) {
            return Some(end);
        }
        at = any_of(s, at, &OTHER_SUMMONS).next()?;
    }
}

/// A monster only told of by how it came, which summons nothing (B1469): "1 Special Summoned monster your opponent controls", "a monster that was
/// Special Summoned", "during the turn this card was Special Summoned".
fn told(s: &[char], at: usize) -> Option<usize> {
    const TELLS: [&str; 4] = ["was ", "were ", "that is ", "that are "];
    let came = || any_of(s, at, &TELLS).find_map(|then| past(s, then, "special summoned"));
    lit(s, at, "special summoned monster").or_else(|| came().filter(|_| boundary(s, at)))
}

/// What waits for a Special Summon and makes none (B1469): "If this card is Normal or Special Summoned", "When your opponent Special Summons
/// a monster". It is found within the words from its "if" to the first comma, colon or stop, so that an older card's "When it is
/// destroyed, 1 monster is Special Summoned" still summons.
fn waits(s: &[char], at: usize) -> Option<usize> {
    const OPENS: [&str; 5] = ["if ", "when ", "each time ", "while ", "after "];
    const IS: [&str; 5] = ["is ", "are ", "was ", "were ", "would be "];
    const WHOSE: [&str; 2] = ["opponent ", "player "];
    let from = OPENS.iter().find_map(|word| word_at(s, at, word))?;
    let clause = (from..s.len()).take_while(|k| !matches!(s[*k], '.' | ',' | ':' | ';'));
    clause.filter(|k| boundary(s, *k)).find_map(|k| {
        let is = any_of(s, k, &IS).find_map(|then| past(s, then, "special summoned"));
        is.or_else(|| any_of(s, k, &WHOSE).find_map(|then| past(s, then, "special summons")))
            .or_else(|| lit(s, k, "you ").and_then(|then| past(s, then, "special summon ")))
    })
}

/// What may stand between a "cannot" or an "is" and the Special Summon it is of. The longer before what it begins with.
const OTHER_SUMMONS: [&str; 13] = [
    "normal ",
    "flip ",
    "tribute ",
    "pendulum ",
    "summoned/set, ",
    "summoned/set ",
    "summoned, ",
    "summoned ",
    "summon/set, ",
    "summon/set ",
    "summon, ",
    "summon ",
    "or ",
];

/// `(cannot|can't|can not) be negated` at `at`: where it ends.
fn cannot_be_negated(s: &[char], at: usize) -> Option<usize> {
    ["cannot", "can't", "can not"].iter().find_map(|head| lit(s, at, head).and_then(|end| lit(s, end, " be negated")))
}
