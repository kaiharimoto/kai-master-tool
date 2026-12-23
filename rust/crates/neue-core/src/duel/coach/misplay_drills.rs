//! `core/duel/coach/MisplayDrills.kt`: every mistake and blunder a review found in a person's decisions, as a position to find
//! the better way in: the choices are the ways the search weighed there, and one within an inaccuracy of the best is right.
//!
//! Parity lane: `misplay-drills`.

use crate::duel::coach::review::{Mark, ReviewBook};
use crate::kotlin;
use crate::kotlin::java_hash_map::JavaHash;
use crate::prep::drill;

/// `MisplayDrills.Choice`: a way in the search's words, and the win chance it gives up.
#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    /// The way.
    pub words: String,
    /// What it gives up, in points.
    pub drop: f64,
}

impl Choice {
    /// `right`: within an inaccuracy of the best.
    #[must_use]
    pub fn right(&self) -> bool {
        self.drop < Mark::NEAR
    }
}

/// `MisplayDrills.Item`: one drill.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    /// Its key in the boxes.
    pub key: String,
    /// The replay.
    pub replay: String,
    /// The step in it.
    pub at: i32,
    /// The seat that decided.
    pub seat: i32,
    /// How it was marked.
    pub mark: Mark,
    /// The turn; 0 when the review did not say.
    pub turn: i32,
    /// The phase.
    pub phase: String,
    /// What was played.
    pub played: String,
    /// The best way found.
    pub best: String,
    /// The choices, in their fixed order.
    pub choices: Vec<Choice>,
    /// The search's line.
    pub line: Vec<String>,
}

/// `items(books, who)`: the drills of `who`, from the oldest duel on.
#[must_use]
pub fn items(books: &[ReviewBook], who: &str) -> Vec<Item> {
    let mut books: Vec<&ReviewBook> = books.iter().collect();
    books.sort_by_key(|b| if b.played > 0 { b.played } else { b.at });
    let mut out = Vec::new();
    for b in books {
        for j in &b.decisions {
            let mark = j.mark.as_deref().and_then(Mark::named);
            let Some(mark) = mark.filter(|m| *m != Mark::Inaccuracy) else { continue };
            if j.why.is_some() || j.by.as_deref() != Some(who) {
                continue;
            }
            let mut choices: Vec<Choice> = Vec::new();
            let mut offer = |words: &str, drop: f64| {
                if !choices.iter().any(|c| c.words == words) {
                    choices.push(Choice { words: words.to_string(), drop });
                }
            };
            if j.ways.is_empty() {
                offer(&j.best, 0.0);
                offer(&j.played, j.drop);
            } else {
                j.ways.iter().for_each(|w| offer(&w.words, w.drop));
            }
            let right = choices.iter().filter(|c| c.right()).count();
            if choices.len() < 2 || right == 0 || right == choices.len() {
                continue;
            }
            let key = drill::misplay_key(&b.replay, j.at);
            out.push(Item {
                choices: order(&key, choices),
                key,
                replay: b.replay.clone(),
                at: j.at,
                seat: j.seat,
                mark,
                turn: j.turn,
                phase: j.phase.clone(),
                played: j.played.clone(),
                best: j.best.clone(),
                line: j.line.clone(),
            });
        }
    }
    out
}

/// `order(key, choices)`: an order of its own for each drill, the same at every asking.
fn order(key: &str, mut choices: Vec<Choice>) -> Vec<Choice> {
    choices.sort_by_key(|c| format!("{key}|{}", c.words).as_str().java_hash());
    choices
}

/// `question(item, replayName)`: where it was, never what was played.
#[must_use]
pub fn question(item: &Item, replay_name: &str) -> String {
    let at = if item.turn > 0 { format!("Turn {}", item.turn) } else { "A position".to_string() };
    let phase = if kotlin::is_blank(&item.phase) { String::new() } else { format!(", {}", item.phase) };
    format!("{at}{phase}, in \u{201c}{replay_name}\u{201d}: which way is better?")
}

/// `verdict(item, chosen)`: what an answer comes to.
#[must_use]
pub fn verdict(item: &Item, chosen: &Choice) -> String {
    let right = if chosen.right() { "Right" } else { "Not this one" };
    let line = if item.line.is_empty() {
        String::new()
    } else {
        format!(" (the search's line: {})", item.line.join(" \u{b7} "))
    };
    format!(
        "{right}: {} gives up {} points of win chance. The best way here: {}{line}. In the duel, {} was played ({} {}).",
        chosen.words,
        pts(chosen.drop),
        item.best,
        item.played,
        item.mark.sign(),
        item.mark.words()
    )
}

/// `pts(x)`: a whole number of points without its `.0`.
#[must_use]
pub fn pts(x: f64) -> String {
    let whole = crate::layout::double_to_int(x);
    if x - f64::from(whole) == 0.0 { whole.to_string() } else { kotlin::double_to_string(x) }
}
