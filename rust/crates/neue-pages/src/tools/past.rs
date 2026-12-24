//! `core/ai/meta/FieldLegality.kt`, what the core's port leaves: a past day's lists, those that could not have been played then set
//! aside, and what was left out in words. Its Kotlin file is pinned, and the field's tools in `fixtures/tools/` hold it.

use neue_core::ai::meta::field_legality::{self, Dropped};
use neue_core::cards::banlists::BanlistMatch;
use neue_core::deck::ban_source::BanSource;
use neue_core::deck::legality::{self, Release};
use neue_core::model::card::{Card, CardId, Format};
use neue_core::model::card_identity;
use neue_core::remote::tournament_decks::TournamentDeck;
use neue_core::search::card_index::CardIndex;

use crate::field::codes;

/// `Unreleased`: a list set aside for a card that was not out by the day, or never was in the region.
struct Unreleased<'a> {
    card: &'a Card,
    release: Release,
}

/// `asOf(…)`: the lists of a past day kept, and why the others were not, in words, a line a reason.
pub(super) fn as_of(
    decks: &[TournamentDeck],
    cards: &CardIndex,
    format: Format,
    day: &str,
    list: &BanlistMatch,
) -> (Vec<TournamentDeck>, Vec<String>) {
    let (mut kept, mut early, mut over) = (Vec::new(), Vec::new(), Vec::new());
    for d in decks {
        let mut seen: Vec<CardId> = Vec::new();
        let first = codes(&d.deck).find_map(|id| {
            if seen.contains(id) {
                return None;
            }
            seen.push(*id);
            let card = cards.by_id(*id)?;
            let release = legality::release(card, format, Some(day));
            matches!(release, Release::NotYet(..) | Release::NotReleased(_)).then_some(Unreleased { card, release })
        });
        if let Some(first) = first {
            early.push(first);
            continue;
        }
        let all: Vec<CardId> = codes(&d.deck).copied().collect();
        let too_many = card_identity::counts(&all, |id| cards.by_id(id)).into_iter().find_map(|(id, copies)| {
            let card = cards.by_id(id)?;
            let limit = list.status_of(card).max_copies().min(3);
            (copies > limit).then_some(Dropped { at: 0, card: card.id, copies, limit })
        });
        match too_many {
            None => kept.push(d.clone()),
            Some(dropped) => over.push(dropped),
        }
    }
    let reasons = [unreleased_words(&early, format, day), words(&over, cards, &format!("the {}", list.list.title))];
    (kept, reasons.into_iter().filter(|w| !w.is_empty()).collect())
}

/// `check(…)` against today's list, and what it left out in words.
pub(super) fn today(decks: &[TournamentDeck], cards: &CardIndex, format: Format) -> (Vec<TournamentDeck>, String) {
    let (kept, dropped) = field_legality::check(decks, &|id| cards.by_id(id), format);
    (kept, words(&dropped, cards, &format!("today's {} Forbidden & Limited list", format.name())))
}

/// What are alike put together, in the order first met; then the most first.
fn grouped<'a, T, K: PartialEq>(all: &'a [T], key: impl Fn(&T) -> K) -> Vec<Vec<&'a T>> {
    let mut groups: Vec<(K, Vec<&'a T>)> = Vec::new();
    for one in all {
        let of = key(one);
        match groups.iter_mut().find(|(have, _)| *have == of) {
            Some((_, group)) => group.push(one),
            None => groups.push((of, vec![one])),
        }
    }
    groups.sort_by_key(|(_, group)| std::cmp::Reverse(group.len()));
    groups.into_iter().map(|(_, group)| group).collect()
}

fn more(groups: usize) -> String {
    if groups > 5 { format!("; and {} other cards", groups - 5) } else { String::new() }
}

fn lists(n: usize) -> (&'static str, &'static str) {
    if n == 1 { ("list", "was") } else { ("lists", "were") }
}

fn plays(n: usize) -> &'static str {
    if n == 1 { "plays" } else { "play" }
}

/// `unreleasedWords(…)`.
fn unreleased_words(all: &[Unreleased<'_>], format: Format, day: &str) -> String {
    if all.is_empty() {
        return String::new();
    }
    let word = legality::word(format);
    let groups = grouped(all, |u| u.card.id);
    let why = groups.iter().take(5).map(|group| {
        let note = match &group[0].release {
            Release::NotYet(_, date) => format!("out {}", legality::readable(date)),
            _ => format!("never released in the {word}"),
        };
        format!("{} {} {} ({note})", group.len(), plays(group.len()), group[0].card.name)
    });
    let (why, (list, was)) = (why.collect::<Vec<_>>().join("; "), lists(all.len()));
    format!(
        "{} {list} held cards not out in the {word} on {} and {was} left out: {why}{}.",
        all.len(),
        legality::readable(day),
        more(groups.len())
    )
}

/// `words(dropped, list)`.
fn words(all: &[Dropped], cards: &CardIndex, list: &str) -> String {
    if all.is_empty() {
        return String::new();
    }
    let groups = grouped(all, |d| (d.card, d.limit));
    let why = groups.iter().take(5).map(|group| {
        let (n, limit) = (group.len(), group[0].limit);
        let name = cards.by_id(group[0].card).map_or("", |c| &c.name);
        let status = match limit {
            0 => "Forbidden".to_string(),
            1 => "Limited".to_string(),
            2 => "Semi-Limited".to_string(),
            _ => format!("at most {limit}"),
        };
        let what = if limit == 0 { name.to_string() } else { format!("more than {limit} {name}") };
        format!("{n} {} {what} ({status})", plays(n))
    });
    let (why, (lists, was)) = (why.collect::<Vec<_>>().join("; "), lists(all.len()));
    format!("{} {lists} illegal under {list} {was} left out: {why}{}.", all.len(), more(groups.len()))
}
