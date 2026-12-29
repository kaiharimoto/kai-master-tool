//! `core/ai/SidingJudge.kt`: a siding plan Ai writes, judged whole before it is kept (B1391): every card out is in the Main or
//! Extra Deck, every card in is in the Side Deck, as many come in as go out, and what is left is legal
//! ([`deck_siding::legal_after`], the one rule there is). One function for every door a plan comes in by. One that fails is
//! refused with every reason, and never kept in part.
//!
//! Parity lane: `swarm-keep`.

use super::card_words::{self, Resolved};
use crate::kotlin;
use crate::model::card::{Card, CardId};
use crate::model::card_identity::same;
use crate::model::deck::Deck;
use crate::search::card_index::CardIndex;
use crate::siding::deck_siding::{self, SidePlan};

/// What is wrong with a plan, out then in, on the deck of whoever hands it on.
pub type Sided<'a> = &'a dyn Fn(&[String], &[String]) -> Vec<String>;

/// `SidingJudge.UNREAD`: what a plan hears while the app has not read its cards: it is not judged, and no card of it is called
/// unknown.
pub const UNREAD: &str = "the app is still reading its cards, so no siding can be judged: try again in a moment";

/// Whether a plan was not judged at all ([`UNREAD`]).
#[must_use]
pub fn unread(problems: &[String]) -> bool {
    problems.iter().any(|p| p == UNREAD)
}

/// `SidingJudge.judge(deck, out, into, index)`: the plan as the deck's own copies, from a card an entry, with or without its
/// count.
///
/// # Errors
///
/// It cannot be played: all that is wrong with it, each in words to act on.
pub fn judge(deck: &Deck, out: &[String], into: &[String], index: &CardIndex) -> Result<SidePlan, Vec<String>> {
    if index.cards().is_empty() && out.iter().chain(into).any(|w| !kotlin::is_blank(w)) {
        return Err(vec![UNREAD.to_string()]);
    }
    let mut problems = Vec::new();
    let of = [deck.main.as_slice(), &deck.extra].concat();
    let out = copies(out, &of, ("the Main or Extra Deck", "go out"), index, &mut problems);
    let into = copies(into, &deck.side, ("the Side Deck", "come in"), index, &mut problems);
    if problems.is_empty() && out.len() != into.len() {
        problems.push(format!("{} go out and {} come in: as many come in as go out", out.len(), into.len()));
    }
    let plan = SidePlan { out, into, ..SidePlan::default() };
    if problems.is_empty() {
        problems.extend(deck_siding::legal_after(deck, &plan, |id| index.by_id(id).map(Card::is_extra_deck)));
    }
    if problems.is_empty() { Ok(plan) } else { Err(problems) }
}

/// The copies in `held` that `words` name, each card's by any of its printings; what is not there goes into `problems`.
fn copies(
    words: &[String],
    held: &[CardId],
    (place, verb): (&str, &str),
    index: &CardIndex,
    problems: &mut Vec<String>,
) -> Vec<CardId> {
    let mut asked: Vec<(&Card, usize)> = Vec::new();
    for word in words.iter().filter(|w| !kotlin::is_blank(w)) {
        match card_words::resolve(word, index) {
            Resolved::Found { card, count, .. } => {
                let count = usize::try_from(count).unwrap_or(0);
                match asked.iter_mut().find(|(c, _)| c.id == card.id) {
                    Some((_, n)) => *n += count,
                    None => asked.push((card, count)),
                }
            }
            Resolved::Unknown { text, suggestions } => {
                let near: Vec<&str> = suggestions.iter().take(3).map(String::as_str).collect();
                let near =
                    if near.is_empty() { String::new() } else { format!(" (did you mean {}?)", near.join(" / ")) };
                problems.push(format!("no card is called \u{201c}{text}\u{201d}{near}"));
            }
        }
    }
    let mut out = Vec::new();
    for (card, count) in asked {
        let there = held.iter().filter(|id| same(**id, card.id, |id| index.by_id(id)));
        let there: Vec<CardId> = there.copied().collect();
        let name = &card.name;
        if there.is_empty() {
            problems.push(format!("{name} is not in {place}, so it cannot {verb}"));
        } else if count > there.len() {
            let place = place.replacen('t', "T", 1);
            problems.push(format!("{place} holds {} {name}: {count} cannot {verb}", there.len()));
        }
        out.extend(there.into_iter().take(count));
    }
    out
}

/// `SidingJudge.refusal(problems)`: nothing was kept, and what to do.
#[must_use]
pub fn refusal(problems: &[String]) -> String {
    let next = if unread(problems) { "" } else { " Read the deck (get_deck), then send the whole plan again." };
    format!("Not saved, and the plan that was there stays: {}.{next}", problems.join("; "))
}
