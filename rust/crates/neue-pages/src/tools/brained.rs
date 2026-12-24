//! A deck's brain read by Ai (`ai/AiBrainTools.kt`): its playbook's and its guide's entries counted, searched and read, each
//! with how it is known. Reading only. Measuring an entry (`brain_check`, `brain_measure`) and the insights come with what
//! they run on: the effects, the Mapper's page and the duels' records.

use neue_core::ai::brain::brain_items::{self as items, BrainItem, BrainState, Of};
use neue_core::ai::tool_spec::{int, string, strings};
use neue_core::json::Object;
use neue_core::kotlin;

use super::{Answer, Desk, Group, Reply, brain};

/// The tools a deck's brain is read with.
pub(super) struct BrainTools;

/// `AiBrainTools.PAGE`: how many entries a page of a search holds.
const PAGE: usize = 30;

/// How many entries are read at once.
const AT_ONCE: usize = 20;

impl Group for BrainTools {
    fn answer(&mut self, desk: &mut Desk<'_>, name: &str, i: &Object) -> Option<Reply> {
        if !matches!(name, "brain_state" | "brain_search" | "brain_read") {
            return None;
        }
        let named = string(i, "deck_id").filter(|id| *id != "open").map(String::from);
        let Some(id) = named.or_else(|| desk.app.builder.deck_id.clone()) else {
            return Some(Answer::fail("The builder's deck is not saved yet: a brain belongs to a saved deck.").into());
        };
        let Some(read) = brain::read(desk.app, &id) else {
            let why = "The deck's playbook could not be read; nothing is shown rather than half of it.";
            return Some(Answer::fail(why).into());
        };
        let all = read.items(desk.app);
        Some(match name {
            "brain_state" => state(&id, &all).into(),
            "brain_search" => search(&all, i).into(),
            _ => whole(&all, &strings(i, "ids")).into(),
        })
    }
}

fn state(deck: &str, all: &[BrainItem]) -> Answer {
    let counted = items::count(all);
    let mut lines = vec![format!("Deck {deck}: {} entries.", counted.total())];
    for layer in [items::PLAYBOOK, items::GUIDE] {
        let by = counted.by_layer.iter().find(|(name, _)| *name == layer).map_or(&[][..], |(_, states)| states);
        let of = |state: BrainState| by.iter().find(|(s, n)| *s == state && *n > 0).map(|(_, n)| *n);
        let states = BrainState::ENTRIES.into_iter().filter_map(|s| Some(format!("{} {}", of(s)?, s.word())));
        let said = states.collect::<Vec<_>>().join(", ");
        lines.push(format!("{layer}: {}", if by.is_empty() { "none" } else { &said }));
    }
    lines.push(
        "Only checked is proven. brain_search state 'said' lists what still needs a run; 'uncheckable' what needs cards \
         written."
            .into(),
    );
    let checked = counted.of(BrainState::Checked);
    Answer::ok(lines.join("\n"), format!("Brain: {checked} of {} checked", counted.total()))
}

fn search(all: &[BrainItem], i: &Object) -> Answer {
    let state = string(i, "state").and_then(|word| BrainState::ENTRIES.into_iter().find(|s| s.word() == word));
    let of = Of { layer: string(i, "layer"), state, card: string(i, "card") };
    let found = items::search(all, string(i, "query").unwrap_or_default(), of);
    let from = usize::try_from(int(i, "from").unwrap_or(1).saturating_sub(1)).unwrap_or(0);
    let page: Vec<String> = found.iter().skip(from).take(PAGE).map(line).collect();
    if page.is_empty() {
        return Answer::ok("No entries match.", "No entries match");
    }
    let end = from + page.len();
    let more = if end < found.len() { format!("\n(More: from {}.)", end + 1) } else { String::new() };
    let lines = page.join("\n");
    Answer::ok(
        format!("Matches {}\u{2013}{end} of {}:\n{lines}{more}", from + 1, found.len()),
        format!("Found {} entries", found.len()),
    )
}

fn whole(all: &[BrainItem], ids: &[String]) -> Answer {
    let one = |id: &String| {
        // `associateBy`: of two called the same, the last.
        let Some(item) = all.iter().rfind(|item| item.id == kotlin::trim(id)) else {
            return format!("{id}: no such entry");
        };
        let cards = if item.cards.is_empty() { String::new() } else { format!("\nCards: {}", item.cards.join(", ")) };
        format!("{}{cards}", line(item))
    };
    let read: Vec<String> = ids.iter().take(AT_ONCE).map(one).collect();
    Answer::ok(read.join("\n\n"), format!("Read {} entries", read.len()))
}

fn line(item: &BrainItem) -> String {
    let why = if kotlin::is_blank(&item.why) { String::new() } else { format!(" ({})", item.why) };
    let whose = if kotlin::is_blank(item.source) { String::new() } else { format!(" \u{b7} {}'s word", item.source) };
    let state = item.state.word();
    format!("{} \u{b7} {} {} \u{b7} {state}{why}{whose} \u{b7} {}", item.id, item.layer, item.kind, item.title)
}
