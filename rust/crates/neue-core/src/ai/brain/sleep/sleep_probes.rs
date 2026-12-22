//! `core/ai/brain/sleep/SleepProbes.kt`: "compact but not degraded", the probes: what the brain recalls at the table and in
//! chat, drawn and scored before anything changes and frozen in the sleep's record.
//!
//! Parity lane: `ai-sleep`.

use crate::ai::brain::brain_items::{self, BrainItem, BrainState, Of};
use crate::ai::playbook::playbook::{Going, Kind, Play};
use crate::ai::playbook::playbook_search::{self, Position};
use crate::duel::ai::duel_guide;
use crate::kotlin;

use super::sleep::{BrainView, ChatProbe, Probes, SleepScores, TableProbe};
use super::sleep_find::item;
use super::sleep_ops::raw;

/// `SleepProbes.TOP`.
pub const TOP: usize = 5;

/// `SleepProbes.draw(view, items)`: only probes that pass now: a sleep may not lose what the brain could do.
#[must_use]
pub fn draw(view: &BrainView, items: &[BrainItem]) -> Probes {
    let states = view.by_id();
    let shown = |p: &&Play| {
        let state = states.get(item(p).as_str());
        matches!(state, Some(BrainState::Checked | BrainState::Measured | BrainState::Shown))
            && !p.all_cards().is_empty()
    };
    Probes {
        table: view.book.entries.iter().filter(shown).map(position).filter(|p| table(view, p)).collect(),
        chat: items
            .iter()
            .filter(|i| !i.cards.is_empty() || !kotlin::is_blank(&i.title))
            .map(|i| ChatProbe { id: i.id.clone(), query: query(i) })
            .filter(|p| chat(view, items, p))
            .collect(),
    }
}

/// `SleepProbes.position(p)`: an entry's own position: its needs, else its cards.
#[must_use]
pub fn position(p: &Play) -> TableProbe {
    let hand = if p.kind == Kind::Line && !p.needs.is_empty() { p.needs.clone() } else { p.all_cards() };
    TableProbe {
        id: item(p),
        hand: hand.into_iter().take(6).collect(),
        against: Some(p.against_id.clone()).filter(|a| !kotlin::is_blank(a)),
        first: match p.going {
            Going::First => Some(true),
            Going::Second => Some(false),
            Going::Either => None,
        },
    }
}

fn query(it: &BrainItem) -> String {
    let words: Vec<&str> =
        std::iter::once(it.kind.as_str()).chain(it.cards.iter().take(4).map(String::as_str)).collect();
    let said = words.join(" ");
    if kotlin::is_blank(&said) { it.title.clone() } else { said }
}

/// `SleepProbes.table(view, probe)`: the probe's entry, or the one holding it now, is in the cue's playbook block.
#[must_use]
pub fn table(view: &BrainView, probe: &TableProbe) -> bool {
    let id = view.book.forward(raw(&probe.id));
    let Some(p) = view.book.entry(&id) else { return false };
    let at = Position {
        hand: probe.hand.clone(),
        against: probe.against.clone(),
        first: probe.first,
        ..Position::default()
    };
    duel_guide::playbook(&view.book, &at, duel_guide::PLAYBOOK_BUDGET, None).contains(&playbook_search::render(p, true))
}

/// `SleepProbes.chat(view, items, probe)`: the probe's item, or its successor, is in the top five.
#[must_use]
pub fn chat(view: &BrainView, items: &[BrainItem], probe: &ChatProbe) -> bool {
    let want = forward_item(view, &probe.id);
    brain_items::search(items, &probe.query, Of::default()).iter().take(TOP).any(|i| i.id == want)
}

/// `SleepProbes.forwardItem(view, id)`: an item's id after forwards: a playbook entry's successor, or a guide entry's.
#[must_use]
pub fn forward_item(view: &BrainView, id: &str) -> String {
    if id.starts_with("p:") {
        return format!("p:{}", view.book.forward(raw(id)));
    }
    let mut at = id.to_string();
    let mut seen: Vec<String> = Vec::new();
    while let Some((_, next)) = view.marks.guide_forwards.0.iter().find(|(k, _)| *k == at) {
        if seen.contains(&at) {
            break;
        }
        seen.push(std::mem::replace(&mut at, next.clone()));
    }
    at
}

fn count(n: usize) -> i32 {
    i32::try_from(n).unwrap_or(i32::MAX)
}

/// `SleepProbes.score(view, items, probes)`: the frozen probes that pass, and the brain's size.
#[must_use]
pub fn score(view: &BrainView, items: &[BrainItem], probes: &Probes) -> SleepScores {
    let entries = &view.book.entries;
    SleepScores {
        table: count(probes.table.iter().filter(|p| table(view, p)).count()),
        chat: count(probes.chat.iter().filter(|p| chat(view, items, p)).count()),
        entries: count(entries.len()),
        warm: count(entries.iter().filter(|p| !view.marks.cold.0.contains(&item(p))).count()),
        playbook_chars: count(entries.iter().map(|p| kotlin::length(&p.title) + kotlin::length(&p.body)).sum()),
        guide_chars: count(view.guide.iter().map(|e| kotlin::length(e)).sum()),
    }
}
