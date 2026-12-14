//! `core/deck/GenesysRules.kt`: Konami's points format. No list, no Link or Pendulum monsters, and the whole deck's
//! points, every copy counted, at most the cap.

use crate::kotlin;
use crate::model::card::{Card, CardId};
use crate::model::deck::Deck;

/// `GenesysRules.Cost`: one card's share of the points.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cost {
    /// A printing of it the deck holds.
    pub id: CardId,
    /// Its name.
    pub name: String,
    /// Copies.
    pub copies: i32,
    /// Points each.
    pub each: i32,
}

impl Cost {
    /// `total`.
    #[must_use]
    pub fn total(&self) -> i32 {
        self.copies * self.each
    }
}

/// `GenesysRules.Result`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GenesysResult {
    /// The deck's points.
    pub points: i32,
    /// The cap.
    pub cap: i32,
    /// What breaks the format, in words.
    pub problems: Vec<String>,
    /// Passcodes whose points the pool does not know, counted as 0.
    pub unknown: Vec<CardId>,
    /// The Link and Pendulum monsters in it, each once.
    pub barred: Vec<(CardId, String)>,
    /// Each card's points, the dearest first.
    pub costs: Vec<Cost>,
}

impl GenesysResult {
    /// `legal`.
    #[must_use]
    pub fn legal(&self) -> bool {
        self.problems.is_empty()
    }

    /// `over`: points past the cap.
    #[must_use]
    pub fn over(&self) -> i32 {
        (self.points - self.cap).max(0)
    }
}

/// `barredKind`: `Link` or `Pendulum` for a monster Genesys bars.
#[must_use]
pub fn barred_kind(card: &Card) -> Option<&'static str> {
    if kotlin::contains_ignore_case(&card.frame_type, "link") {
        Some("Link")
    } else if kotlin::contains_ignore_case(&card.frame_type, "pendulum") {
        Some("Pendulum")
    } else {
        None
    }
}

/// `barredWords`.
#[must_use]
pub fn barred_words(name: &str, kind: Option<&str>) -> String {
    format!("{name} is a {} monster, which Genesys does not allow.", kind.unwrap_or("Link or Pendulum"))
}

/// `GenesysRules.check`.
pub fn check<'a>(deck: &Deck, cards: impl Fn(CardId) -> Option<&'a Card>, cap: i32) -> GenesysResult {
    let mut points = 0;
    let mut unknown: Vec<CardId> = Vec::new();
    let mut barred: Vec<(CardId, CardId, String, Option<&'static str>)> = Vec::new();
    let mut costs: Vec<(CardId, Cost)> = Vec::new();
    for id in deck.main.iter().chain(&deck.extra).chain(&deck.side) {
        let Some(card) = cards(*id) else {
            unknown.push(*id);
            continue;
        };
        match card.genesys_points {
            None => unknown.push(*id),
            Some(p) => points += p,
        }
        if let Some(p) = card.genesys_points.filter(|p| *p > 0) {
            match costs.iter_mut().find(|(c, _)| *c == card.id) {
                Some((_, cost)) => cost.copies += 1,
                None => costs.push((card.id, Cost { id: *id, name: card.name.clone(), copies: 1, each: p })),
            }
        }
        if let Some(kind) = barred_kind(card)
            && !barred.iter().any(|(c, ..)| *c == card.id)
        {
            barred.push((card.id, *id, card.name.clone(), Some(kind)));
        }
    }
    let mut problems = Vec::new();
    if points > cap {
        problems.push(format!("The deck costs {points} points; the cap is {cap}."));
    }
    for (_, _, name, kind) in &barred {
        problems.push(barred_words(name, *kind));
    }
    let mut dearest: Vec<Cost> = costs.into_iter().map(|(_, c)| c).collect();
    dearest.sort_by(|a, b| {
        b.total().cmp(&a.total()).then(b.each.cmp(&a.each)).then_with(|| kotlin::compare(&a.name, &b.name))
    });
    let mut distinct_unknown: Vec<CardId> = Vec::new();
    for id in unknown {
        if !distinct_unknown.contains(&id) {
            distinct_unknown.push(id);
        }
    }
    GenesysResult {
        points,
        cap,
        problems,
        unknown: distinct_unknown,
        barred: barred.into_iter().map(|(_, id, name, _)| (id, name)).collect(),
        costs: dearest,
    }
}
