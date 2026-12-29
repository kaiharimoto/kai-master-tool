//! `core/ai/playbook/MatchupWords.kt`: what a playbook entry says of a matchup, read by code (B1391, B1393). A matchup has no
//! fields for siding, only words, so its plan stands in lines of a fixed form ([`FORM`]) which are judged as any plan is; one
//! that tells the person to side a card and gives no such line cannot be judged, and is refused. And what an opponent plays
//! rests on something that was read: real cards, and a source that is not Ai's own general knowledge.
//!
//! Parity lane: `swarm-keep`.

use super::playbook::{Kind, Play};
use super::playbook_names;
use crate::ai::siding_judge::{self, Sided};
use crate::ai::take;
use crate::kotlin;
use crate::model::deck::Deck;
use crate::search::card_index::CardIndex;
use crate::siding::deck_siding::Turn;

/// `MatchupWords.Written`: a plan as the entry's lines have it; no turn where they do not say which.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Written {
    /// Going first or second.
    pub turn: Option<Turn>,
    /// Out, a card with its count.
    pub out: Vec<String>,
    /// In, the same.
    pub into: Vec<String>,
}

/// `MatchupWords.FORM`.
pub const FORM: &str = "\u{201c}Going first, out: 2 Card Name, 1 Card Name\u{201d} and on the next line \u{201c}Going first, in: 3 Card Name\u{201d} (or Going second)";

/// `MatchupWords.Held`: what an entry is held to.
#[derive(Clone, Copy)]
pub struct Held<'a> {
    /// What is wrong with a plan on the playbook's own deck, out then in.
    pub sided: Sided<'a>,
    /// The cards of that deck and of the one across, printed.
    pub names: &'a [String],
    /// Whether a name is a card's; none while there are no cards to know it by.
    pub is_card: Option<&'a dyn Fn(&str) -> bool>,
}

/// `heldTo(deck, across, index)`: `does` with what a matchup's words are held to on `deck` against `across`: one way for a
/// playbook's write and for the gates.
pub fn on<T>(deck: Option<&Deck>, across: &[Deck], index: &CardIndex, does: impl FnOnce(&Held<'_>) -> T) -> T {
    let sided = |out: &[String], into: &[String]| match deck {
        Some(deck) => siding_judge::judge(deck, out, into, index).err().unwrap_or_default(),
        None => vec!["the deck it is for is not in the library".to_string()],
    };
    let mut names: Vec<String> = Vec::new();
    for id in deck.into_iter().chain(across).flat_map(|d| [&d.main, &d.extra, &d.side]).flatten() {
        if let Some(card) = index.by_id(*id)
            && !names.contains(&card.name)
        {
            names.push(card.name.clone());
        }
    }
    let is_card = |name: &str| index.by_name(name).is_some();
    let known = !index.cards().is_empty();
    does(&Held { sided: &sided, names: &names, is_card: known.then_some(&is_card) })
}

/// `MatchupWords.aboutThem(p)`: whether it is about what an opponent plays: a matchup, or a card of theirs.
fn about_them(p: &Play) -> bool {
    p.kind == Kind::Matchup
        || p.kind == Kind::Card && !(kotlin::is_blank(&p.against) && kotlin::is_blank(&p.against_id))
}

/// `MatchupWords.changed(was, now)`: whether it says more than it did: one that only gained a source keeps what it was kept with.
#[must_use]
pub fn changed(was: Option<&Play>, now: &Play) -> bool {
    was.is_none_or(|was| {
        let was = Play {
            sources: now.sources.clone(),
            confidence: now.confidence,
            check: now.check.clone(),
            updated_at: now.updated_at,
            ..was.clone()
        };
        was != *now
    })
}

/// `MatchupWords.unnamed(p, held)`: why it names what is no card.
#[must_use]
pub fn unnamed(p: &Play, held: &Held<'_>) -> Option<String> {
    let is_card = held.is_card.filter(|_| about_them(p))?;
    let none = playbook_names::unknown(p, is_card);
    let shown: Vec<String> = none.iter().take(3).map(|n| format!("\u{201c}{}\u{201d}", take(n, 60))).collect();
    (!none.is_empty()).then(|| {
        format!(
            "it names {}, which no card is called: cards holds printed card names (card_info, search_cards)",
            shown.join(", ")
        )
    })
}

/// `MatchupWords.unsourced(p)`: why it rests on nothing that was read.
#[must_use]
pub fn unsourced(p: &Play) -> Option<String> {
    let first = p.sources.first().filter(|_| about_them(p) && p.sources.iter().all(|s| general(&s.ref_)))?;
    Some(format!(
        "its only source is \u{201c}{}\u{201d}: what an opponent plays is read somewhere first (their deck in the web, a list, \
         a replay), and that is named as the source",
        take(&first.ref_, 60)
    ))
}

/// `MatchupWords.missided(p, held)`: why the siding it tells of cannot be kept.
#[must_use]
pub fn missided(p: &Play, held: &Held<'_>) -> Option<String> {
    if p.kind != Kind::Matchup {
        return None;
    }
    let words = [p.title.as_str(), &p.body, &p.situation, &p.choice, &p.why].join("\n");
    let plans = plans(&words);
    if plans.is_empty() {
        let names: Vec<String> = held.names.iter().chain(&p.cards).cloned().collect();
        return tells_to_side(&words, &names).then(|| {
            format!(
                "it says to side and gives no plan that can be checked. Write it in lines, each card with its count: {FORM}. Of \
                 another list's plan, say whose it is (\u{201c}the author sides out \u{2026}\u{201d})"
            )
        });
    }
    plans.iter().find_map(|w| {
        let wrong = (held.sided)(&w.out, &w.into);
        let going = match w.turn {
            Some(Turn::First) => " going first",
            Some(Turn::Second) => " going second",
            None => "",
        };
        (!wrong.is_empty()).then(|| format!("its plan{going} cannot be played: {}", wrong.join("; ")))
    })
}

/// `MatchupWords.plans(text)`: the plans its lines hold, a turn each, in the order they come.
#[must_use]
pub fn plans(text: &str) -> Vec<Written> {
    let mut found: Vec<Written> = Vec::new();
    for raw in kotlin::lines(text) {
        let line: String = raw.chars().filter(|c| !matches!(c, '*' | '`')).collect();
        let line = kotlin::trim(&line).trim_start_matches(['-', '\u{2022}', ' ']);
        let Some((head, cards)) = line.split_once(':') else { continue };
        let said: Vec<String> = words(&kotlin::lowercase(head)).into_iter().filter(|w| w != "going").collect();
        let (turn, way) = match said.first().map(String::as_str) {
            Some("first") => (Some(Turn::First), &said[1..]),
            Some("second") => (Some(Turn::Second), &said[1..]),
            _ => (None, &said[..]),
        };
        let [way] = way else { continue };
        if !matches!(way.as_str(), "out" | "in") {
            continue;
        }
        let at = found.iter().position(|w| w.turn == turn).unwrap_or_else(|| {
            found.push(Written { turn, out: Vec::new(), into: Vec::new() });
            found.len() - 1
        });
        let list = if way == "out" { &mut found[at].out } else { &mut found[at].into };
        list.extend(listed(cards));
    }
    found
}

/// "2 Card, 1 Other, the Second": apart at a semicolon, and at a comma a count comes after, since a name may hold a comma.
fn listed(list: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    for (at, c) in list.char_indices() {
        let counted = || kotlin::trim_start(&list[at + 1..]).encode_utf16().next().is_some_and(kotlin::is_digit);
        if c == ';' || c == ',' && counted() {
            out.push(String::new());
        } else if let Some(last) = out.last_mut() {
            last.push(c);
        }
    }
    let nothing = |s: &str| {
        ["nothing", "none", "no cards", "\u{2013}", "-"].contains(&&*kotlin::lowercase(s.trim_end_matches('.')))
    };
    out.iter().map(|s| kotlin::trim(s)).filter(|s| !s.is_empty() && !nothing(s)).map(String::from).collect()
}

/// `MatchupWords.tellsToSide(text, names)`: whether a sentence tells its reader to side one of those cards, and not that the
/// opponent does or that it never should be. A card is there by its name, or by its first two words where it has more; in doubt
/// it is no such sentence, and is left to whoever judges the entry, who has the deck's list.
#[must_use]
pub fn tells_to_side(text: &str, names: &[String]) -> bool {
    let cards: Vec<Vec<String>> = names
        .iter()
        .map(|n| words(&kotlin::lowercase(n)).into_iter().take(2).collect::<Vec<_>>())
        .filter(|c| !c.is_empty())
        .collect();
    kotlin::lowercase(text).split(['.', ';', '!', '?', '\n']).any(|sentence| {
        let w = words(sentence);
        sides(&w) && cards.iter().any(|c| w.windows(c.len()).any(|there| there == c))
    })
}

fn sides(w: &[String]) -> bool {
    const BEFORE: usize = 4;
    const OTHERS: [&str; 8] = ["they", "them", "their", "opponent", "opponents", "never", "not", "don"];
    let at = |i: Option<usize>| i.and_then(|i| w.get(i)).map_or("", String::as_str);
    (0..w.len()).any(|i| {
        let side = w[i] == "side";
        let moves = (side || w[i] == "siding") && matches!(at(Some(i + 1)), "out" | "in")
            || side && matches!(at(i.checked_sub(1)), "the" | "your") && at(i.checked_sub(2)) == "from";
        moves && !w[i.saturating_sub(BEFORE)..i].iter().any(|b| OTHERS.contains(&&**b) || b == "dont")
    })
}

/// `MatchupWords.general(ref)`: whether a source is nothing that was read: "general knowledge" and its like. An address or a
/// citation never is.
#[must_use]
pub fn general(reference: &str) -> bool {
    const GENERAL: [&str; 27] = [
        "general",
        "common",
        "own",
        "my",
        "model",
        "training",
        "data",
        "memory",
        "experience",
        "understanding",
        "theory",
        "reasoning",
        "inference",
        "analysis",
        "assumption",
        "assumed",
        "known",
        "well",
        "the",
        "of",
        "and",
        "a",
        "game",
        "format",
        "meta",
        "yugioh",
        "unknown",
    ];
    if reference.contains([':', '/']) || reference.encode_utf16().any(kotlin::is_digit) {
        return false;
    }
    let w = words(&kotlin::lowercase(reference));
    w.iter().any(|w| w == "knowledge") || w.iter().all(|w| GENERAL.contains(&&**w) || matches!(&**w, "none" | "n"))
}

/// The runs of letters and digits, a UTF-16 unit at a time.
fn words(s: &str) -> Vec<String> {
    let units: Vec<u16> = s.encode_utf16().collect();
    let runs = units.split(|u| !kotlin::is_letter_or_digit(*u));
    runs.filter(|r| !r.is_empty()).map(String::from_utf16_lossy).collect()
}
