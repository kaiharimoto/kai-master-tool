//! `core/world/desk/DeskTidy.kt`: what is put away at the end of Ai's turn, and where the answer is.
//!
//! Parity lane: `world-desk`.

use super::super::world::AI;
use super::app_ref::{AppRef, BuiltInApp};
use super::browser_tabs::{BrowserTabs, Tab};
use super::desk_model::{Desk, DeskWindow, TurnFacts};
use super::desk_reducer::close;

/// `DeskTidy.KEEP_OLD_AI_TABS`.
pub const KEEP_OLD_AI_TABS: usize = 5;

/// `answer(d)`: the windows where the answer is, for the desk's turn: the Browser and the apps Ai made, or the last
/// window it worked in.
#[must_use]
pub fn answer(d: &Desk) -> Vec<String> {
    let f = &d.facts;
    let browser = BuiltInApp::Browser.id().to_string();
    let mut found: Vec<String> = Some(browser).filter(|b| f.pages && d.is_open(b)).into_iter().collect();
    found.extend(f.apps.iter().map(|slug| AppRef::Made(slug.clone()).key()).filter(|k| d.is_open(k)));
    if found.is_empty() { f.last.clone().filter(|l| d.is_open(l)).into_iter().collect() } else { found }
}

/// `endTurn(d)`: every window Ai opened in the turn that the person never pressed in closes, but the answer's, which
/// stays in front.
#[must_use]
pub fn end_turn(d: &Desk) -> Desk {
    let keep = answer(d);
    let goes = |w: &&DeskWindow| w.by == AI && w.turn == d.turn && !w.touched && !w.kept && !keep.contains(&w.app);
    let mut next = d.windows.iter().filter(goes).fold(d.clone(), |acc, w| close(acc, &w.app, false));
    // The answer in front: the newest of it Ai was in, else the first.
    let front = keep.iter().find(|k| Some(*k) == d.facts.last.as_ref()).or_else(|| keep.first());
    if let Some(front) = front
        && let Some(i) = next.windows.iter().position(|w| w.app == *front && !w.minimised)
    {
        let w = next.windows.remove(i);
        next.windows.push(w);
        next.front = Some(front.clone());
    }
    let tabs = tidy_tabs(&next.tabs, d.turn);
    Desk { tabs, working: false, ai: None, facts: TurnFacts::default(), ..next }
}

/// `tidyTabs(tabs, turn)`: Ai's unkept, unselected tabs from earlier turns, beyond the newest [`KEEP_OLD_AI_TABS`],
/// closed.
#[must_use]
pub fn tidy_tabs(tabs: &BrowserTabs, turn: i32) -> BrowserTabs {
    let goes = |t: &&Tab| t.by_ai() && !t.kept && t.turn < turn && Some(&t.id) != tabs.selected.as_ref();
    let mut old: Vec<&Tab> = tabs.tabs.iter().filter(goes).collect();
    old.sort_by_key(|t| std::cmp::Reverse(t.opened));
    old.into_iter().skip(KEEP_OLD_AI_TABS).fold(tabs.clone(), |acc, t| acc.close(&t.id))
}
