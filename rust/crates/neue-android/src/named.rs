//! What stands on the page by the names a walk calls it, and where: what `walk.sh` and `day.py` press on an emulator, and what the
//! stand-in for one (`examples/stand_in.rs`) says on the computer the day is tried on first.

use std::collections::BTreeSet;

use neue_core::model::deck::DeckSection;
use neue_host::Host;

use crate::spoken;

/// What a press's or a place's name begins with, of those a walk has a use for.
const NAMED: [&str; 21] = [
    "chessy:takeover:",
    "field:",
    "dock:",
    "action:",
    "ai:",
    "menu:",
    "pool",
    "wheel:",
    "pane:",
    "card:",
    "c:",
    "s:",
    "shell:",
    "prep:",
    "place:",
    "present:",
    "presentnew:",
    "decks:",
    "reader:",
    "duel:",
    "scroll:",
];

/// Each thing of the page last laid out that has such a name, in pixels of the page: its left, top, right and bottom. None before a
/// page is laid out.
pub fn on(host: &Host) -> Vec<(String, [i32; 4])> {
    let Some(laid) = host.laid() else { return Vec::new() };
    let page = &laid.placed;
    let mut names: BTreeSet<String> = BTreeSet::new();
    let mut out = Vec::new();
    for prefix in NAMED {
        let pressed = page.presses().into_iter().filter(|(press, _)| press.name.starts_with(prefix));
        let pressed = pressed.map(|(press, r)| (press.name.clone(), r));
        for (name, r) in page.targets(prefix).into_iter().chain(pressed) {
            // A space ends a name in what the walks read.
            if !name.contains(' ') && names.insert(name.clone()) {
                out.push((name, r));
            }
        }
    }
    let answer = neue_pages::ai::notice::last_answer(&host.app).and_then(|line| spoken::answer(page, &line));
    out.extend(spoken::on(page).into_iter().chain(answer).chain(spoken::exported(page)));
    out.into_iter().map(|(name, r)| (name, r.map(|at| at as i32))).collect()
}

/// The rows of the pool in view that a finger can still add to the Main Deck: copies left, and the Main Deck theirs.
pub fn addable(host: &Host) -> Vec<usize> {
    let Some(laid) = host.laid() else { return Vec::new() };
    let state = &host.app.builder;
    let (results, _) = state.results();
    let rows = laid.placed.targets("card:pool:").into_iter();
    let mut rows: Vec<usize> = rows
        .filter_map(|(name, _)| name.strip_prefix("card:pool:")?.parse().ok())
        .filter(|row: &usize| {
            let card = results.get(*row);
            card.is_some_and(|card| card.required_section() == DeckSection::Main && state.remaining(card) > 0)
        })
        .collect();
    rows.sort_unstable();
    rows
}
