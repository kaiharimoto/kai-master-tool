//! `core/deck/DeckDependents.kt`: what a cut breaks. A deck's lines live in three places, the Duel page's combos, the
//! playbook's lines and the Mapper's starter table; when an edit takes a card's last copy out of the Main and Extra
//! Decks, [`of`] names what used it: "− Engraver: used by 3 combos, 5 mapped boards, 2 playbook lines".
//!
//! Combos and the playbook name cards in words, so a card is found by its exact name (in a combo's steps, as a run of
//! its words); the starter table by its passcodes. None of the three is ported yet, so [`Combo`], [`Play`] and
//! [`StarterRow`] hold the fields of Kotlin's `Combo`, `Play` and `StarterTable.Row` this reads, and no more.

use crate::kotlin;
use crate::model::card::{Card, CardId};
use crate::model::card_identity;
use crate::model::deck::Deck;

/// What `DeckDependents` reads of a Duel page's `Combo`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Combo {
    /// Its name.
    pub name: String,
    /// The cards it needs, by name.
    pub needs: Vec<String>,
    /// Its steps, in words.
    pub steps: Vec<String>,
}

/// What `DeckDependents` reads of a playbook's `Play`: its title, and what its `allCards` is made of.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Play {
    /// Its title.
    pub title: String,
    /// The cards it is about.
    pub cards: Vec<String>,
    /// The cards a line needs to start.
    pub needs: Vec<String>,
    /// The card each of its steps acts with.
    pub step_cards: Vec<String>,
}

impl Play {
    /// `allCards`: every card the entry touches, blank ones left out, each trimmed, once.
    fn all_cards(&self) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        for name in self.cards.iter().chain(&self.needs).chain(&self.step_cards) {
            let name = kotlin::trim(name);
            if !name.is_empty() && !out.contains(&name) {
                out.push(name);
            }
        }
        out
    }
}

/// What `DeckDependents` reads of a Mapper `StarterTable.Row`: the passcodes it starts from and the boards it ends on.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StarterRow {
    /// The starters' passcodes.
    pub cards: Vec<i32>,
    /// The boards it reached.
    pub ends: Vec<String>,
}

/// `Of`: one card gone, and what used it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Of {
    /// The card.
    pub card: Card,
    /// The combos that need it or name it in a step, by name.
    pub combos: Vec<String>,
    /// The playbook lines that touch it, by title.
    pub plays: Vec<String>,
    /// The distinct boards its starters reached.
    pub boards: usize,
}

impl Of {
    /// `any`: used by anything at all.
    #[must_use]
    pub fn any(&self) -> bool {
        !self.combos.is_empty() || !self.plays.is_empty() || self.boards > 0
    }
}

/// `lastCopiesGone`: the cards whose last copy left the Main and Extra Decks between `before` and `after`, by card, in
/// the order they stood. A passcode the pool does not know is left out.
pub fn last_copies_gone<'a>(before: &Deck, after: &Deck, cards: impl Fn(CardId) -> Option<&'a Card>) -> Vec<Card> {
    let had = card_identity::distinct(&[before.main.as_slice(), before.extra.as_slice()].concat(), &cards);
    let has = card_identity::distinct(&[after.main.as_slice(), after.extra.as_slice()].concat(), &cards);
    had.into_iter().filter(|id| !has.contains(id)).filter_map(|id| cards(id).cloned()).collect()
}

/// Where `name` stands in `step` as a run of whole words: "reed" is not in "agreed" (B20).
fn places<'a>(step: &'a str, name: &'a str) -> impl Iterator<Item = usize> + 'a {
    let part = |unit: Option<u16>| unit.is_some_and(kotlin::is_letter_or_digit);
    step.char_indices().map(|(at, _)| at).filter(move |at| {
        let (before, rest) = step.split_at(*at);
        let after = rest.strip_prefix(name).filter(|_| !name.is_empty());
        after.is_some_and(|after| !part(before.encode_utf16().last()) && !part(after.encode_utf16().next()))
    })
}

/// Whether `step` names the card called `name`, and not only one of `longer`, whose names hold it.
fn says(step: &str, name: &str, longer: &[String]) -> bool {
    places(step, name).any(|at| {
        let holds = |of: &String| places(step, of).any(|from| from <= at && at + name.len() <= from + of.len());
        !longer.iter().any(holds)
    })
}

/// The names of `cards` that hold the name of one of `gone` in them: "Reed Otter Pup" is no "Reed Otter".
pub fn longer_names<'a>(gone: &[Card], cards: impl IntoIterator<Item = &'a Card>) -> Vec<String> {
    let names: Vec<String> = gone.iter().map(|card| kotlin::lowercase(kotlin::trim(&card.name))).collect();
    let holds = |of: &String| names.iter().any(|name| of != name && places(of, name).next().is_some());
    cards.into_iter().map(|card| kotlin::lowercase(kotlin::trim(&card.name))).filter(holds).collect()
}

/// `of`: what each of `gone` was used by, those used by nothing left out. A step that names one of `longer` ([`longer_names`]) names that card
/// alone; Kotlin does not look, and so its lane gives none.
#[must_use]
pub fn of(gone: &[Card], longer: &[String], combos: &[Combo], plays: &[Play], starters: &[StarterRow]) -> Vec<Of> {
    gone.iter()
        .map(|card| {
            let name = kotlin::lowercase(kotlin::trim(&card.name));
            let used_by = combos
                .iter()
                .filter(|c| {
                    c.needs.iter().any(|need| kotlin::lowercase(kotlin::trim(need)) == name)
                        || c.steps.iter().any(|step| says(&kotlin::lowercase(step), &name, longer))
                })
                .map(|c| c.name.clone())
                .collect();
            let in_plays = plays
                .iter()
                .filter(|p| p.all_cards().iter().any(|c| kotlin::lowercase(c) == name))
                .map(|p| p.title.clone())
                .collect();
            let passcodes: Vec<i32> =
                card.alternate_ids.iter().chain(std::iter::once(&card.id)).map(|id| id.0).collect();
            let mut boards: Vec<&str> = Vec::new();
            for row in starters.iter().filter(|r| r.cards.iter().any(|c| passcodes.contains(c))) {
                for end in &row.ends {
                    if !boards.contains(&end.as_str()) {
                        boards.push(end);
                    }
                }
            }
            Of { card: card.clone(), combos: used_by, plays: in_plays, boards: boards.len() }
        })
        .filter(Of::any)
        .collect()
}

/// `words`: "− Engraver: used by 3 combos, 5 mapped boards, 2 playbook lines".
#[must_use]
pub fn words(d: &Of) -> String {
    let n = |k: usize, one: &str, many: &str| if k == 1 { format!("1 {one}") } else { format!("{k} {many}") };
    let mut parts: Vec<String> = Vec::new();
    if !d.combos.is_empty() {
        parts.push(n(d.combos.len(), "combo", "combos"));
    }
    if d.boards > 0 {
        parts.push(n(d.boards, "mapped board", "mapped boards"));
    }
    if !d.plays.is_empty() {
        parts.push(n(d.plays.len(), "playbook line", "playbook lines"));
    }
    format!("\u{2212} {}: used by {}", d.card.name, parts.join(", "))
}

/// The first six names, a comma between, and an ellipsis when there are more.
fn first_six(names: &[String]) -> String {
    let shown: Vec<&str> = names.iter().take(6).map(String::as_str).collect();
    format!("{}{}", shown.join(", "), if names.len() > 6 { ", \u{2026}" } else { "" })
}

/// `report`: every card's line, with its combos and lines by name, for Ai: what to check before the cut is made.
#[must_use]
pub fn report(list: &[Of]) -> String {
    list.iter()
        .map(|d| {
            let mut line = words(d);
            if !d.combos.is_empty() {
                line.push_str(&format!(" (combos: {})", first_six(&d.combos)));
            }
            if !d.plays.is_empty() {
                line.push_str(&format!(" (playbook: {})", first_six(&d.plays)));
            }
            line
        })
        .collect::<Vec<_>>()
        .join("\n")
}
