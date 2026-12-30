//! `core/ai/swarm/keep/UnitJob.kt`: what a draft is, as its advisor is told (B1392): the job its unit was given, by the unit's
//! kind and the deck it was about, what the draft holds, and the deck's list. Every draft was said to be a study of the deck's
//! lines, whatever it was, so a matchup was weighed as a line the engine had run.
//!
//! Parity lane: `swarm-keep`.

use super::draft::Draft;
use super::seminar_cite::SEMINAR_READ;
use crate::ai::playbook::playbook::Kind;
use crate::kotlin;
use crate::model::card::CardId;
use crate::model::deck::Deck;

/// The kind of a unit that studies the game plan.
pub const STUDY_PLAN: &str = "study-plan";
/// The kind of a unit that studies a decision.
pub const STUDY_DECISION: &str = "study-decision";
/// The kind of a unit that writes a chapter of the guide.
pub const CHAPTER: &str = "chapter";

/// `UnitJob.words(kind, against)`: the job of a unit of `kind`, "" for one begun by hand, about the deck called `against`.
#[must_use]
pub fn words(kind: &str, against: &str) -> String {
    let them = if kotlin::is_blank(against) { "a deck of the field" } else { against };
    match kind {
        "" | "study-line" => "Study the deck's lines for its playbook (a study-line unit).".to_string(),
        "opponent-read" => format!("Read how {them} plays, for this deck's playbook (an opponent-read unit)."),
        "matchup-study" => format!(
            "Study the matchup against {them}: how to win it going first and second, and what to side (a matchup-study unit)."
        ),
        STUDY_PLAN => "Study the deck's game plan: how it wins, each principle resting on entries that are proven (a study-plan \
                       unit)."
            .to_string(),
        STUDY_DECISION => "Study a decision the deck comes to in its own games, and what to choose there (a study-decision unit)."
            .to_string(),
        CHAPTER => "Write a chapter of the deck's guide on what is proven (a chapter unit).".to_string(),
        SEMINAR_READ => {
            "Read a part of the owner's seminar and write down what it teaches, each entry quoting it (a seminar-read unit)."
                .to_string()
        }
        _ => format!("Study the deck for its playbook (a {kind} unit)."),
    }
}

/// `UnitJob.holds(draft)`: "1 line, 2 matchups": its entries by kind, in the kinds' own order.
#[must_use]
pub fn holds(draft: &Draft) -> String {
    let plays = draft.after();
    let of = |kind: &Kind| {
        let n = plays.iter().filter(|p| p.kind == *kind).count();
        (n > 0).then(|| format!("{n} {}{}", kind.word(), if n == 1 { "" } else { "s" }))
    };
    let all: Vec<String> = Kind::ENTRIES.iter().filter_map(of).collect();
    if all.is_empty() { "nothing that can be read".to_string() } else { all.join(", ") }
}

/// `UnitJob.list(deck, name)`: the deck for the brief, a line a section, each card once with its copies; one `name` does not
/// know stands by its number.
#[must_use]
pub fn list(deck: &Deck, name: &dyn Fn(CardId) -> Option<String>) -> Vec<String> {
    let line = |(section, ids): (&str, &Vec<CardId>)| {
        let mut cards: Vec<(String, usize)> = Vec::new();
        for id in ids {
            let card = name(*id).unwrap_or_else(|| format!("#{}", id.0));
            match cards.iter_mut().find(|(c, _)| *c == card) {
                Some((_, n)) => *n += 1,
                None => cards.push((card, 1)),
            }
        }
        let cards: Vec<String> = cards.iter().map(|(card, n)| format!("{n} {card}")).collect();
        let cards = if cards.is_empty() { "none".to_string() } else { cards.join(", ") };
        format!("- {section} ({}): {cards}", ids.len())
    };
    [("Main", &deck.main), ("Extra", &deck.extra), ("Side", &deck.side)].map(line).to_vec()
}
