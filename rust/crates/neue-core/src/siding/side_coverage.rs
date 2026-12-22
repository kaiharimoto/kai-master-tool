//! `core/siding/SideCoverage.kt`: what a Side Deck covers across the field, from every saved plan and each opponent's
//! share of it.
//!
//! Parity lane: `prep-day`.

use crate::kotlin::java_hash_map::JavaHashMap;
use crate::model::card::CardId;
use crate::model::deck::Deck;
use crate::prep::pct;
use crate::shootout::{double, double_of};
use crate::siding::deck_siding::{Matchup, SidePlan, Turn, balance_words, counted};
use crate::siding::legal_after::legal_after;

/// `MOST`: more than this share of the field is most of it.
pub const MOST: f64 = 0.5;

impl Turn {
    /// `Turn.entries`.
    pub const ENTRIES: [Self; 2] = [Self::First, Self::Second];

    /// `title`.
    #[must_use]
    pub fn title(self) -> &'static str {
        match self {
            Self::First => "Going first",
            Self::Second => "Going second",
        }
    }

    /// `theirs`: the other player's turn in the same game.
    #[must_use]
    pub fn theirs(self) -> Self {
        match self {
            Self::First => Self::Second,
            Self::Second => Self::First,
        }
    }
}

impl Matchup {
    /// `plan(turn)`.
    #[must_use]
    pub fn plan(&self, turn: Turn) -> &SidePlan {
        match turn {
            Turn::First => &self.first,
            Turn::Second => &self.second,
        }
    }
}

/// `SideCard`: a side card's copies, the most any plan asks for, and the share of the field it meets.
#[derive(Debug, Clone, PartialEq)]
pub struct SideCard {
    /// The card.
    pub card: CardId,
    /// Copies in the Side Deck.
    pub held: usize,
    /// The most any plan brings in.
    pub needed: usize,
    /// The share of the field it comes in against, going first.
    pub first: f64,
    /// Going second.
    pub second: f64,
    /// Those opponents, by name.
    pub against: Vec<String>,
}

impl SideCard {
    /// `dead`: copies no plan brings in.
    #[must_use]
    pub fn dead(&self) -> usize {
        self.held.saturating_sub(self.needed)
    }

    /// `short`: copies a plan asks for past those held.
    #[must_use]
    pub fn short(&self) -> usize {
        self.needed.saturating_sub(self.held)
    }
}

/// `Moved`: a card moved against a share of the field, going first or second.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Moved {
    /// The card.
    pub card: CardId,
    /// Your turn.
    pub turn: Turn,
    /// The share, 0 to 1.
    pub share: f64,
}

/// `Problem`: a plan that leaves no legal deck.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// The opponent's name.
    pub opponent: String,
    /// Your turn.
    pub turn: Turn,
    /// What is wrong.
    pub words: String,
}

/// `Opponent`: a name, a share of the field in percent (0 for none) and the matchup if one is saved.
#[derive(Debug, Clone, Copy)]
pub struct Opponent<'a> {
    /// Its name.
    pub name: &'a str,
    /// Its share.
    pub share: i32,
    /// Its matchup.
    pub matchup: Option<&'a Matchup>,
}

/// `SideCoverage`.
#[derive(Debug, Clone, PartialEq)]
pub struct SideCoverage {
    /// Each side card, the most met first.
    pub cards: Vec<SideCard>,
    /// Copies held that no plan brings in.
    pub dead_copies: usize,
    /// Main and Extra Deck cards sided out against most of the field. Cards at one share stand in the order the plans
    /// first name them; Kotlin's stand in no order of its own (a hash of an enum's address).
    pub out_against_most: Vec<Moved>,
    /// Cards brought in against most of it, likewise.
    pub in_against_most: Vec<Moved>,
    /// The share of the field with no plan, going first.
    pub unplanned_first: f64,
    /// Going second.
    pub unplanned_second: f64,
    /// The opponents with neither.
    pub unplanned: Vec<String>,
    /// The plans that leave no legal deck.
    pub illegal: Vec<Problem>,
    /// No opponent had a share, so every matchup weighed alike.
    pub equal_weights: bool,
    /// The Side Deck's cards.
    pub side_size: usize,
}

/// A share added to its card's.
fn grow<K: PartialEq>(shares: &mut Vec<(K, f64)>, key: K, by: f64) {
    match shares.iter_mut().find(|(k, _)| *k == key) {
        Some((_, share)) => *share += by,
        None => shares.push((key, by)),
    }
}

fn share_of<K: PartialEq>(shares: &[(K, f64)], key: &K) -> f64 {
    shares.iter().find(|(k, _)| k == key).map_or(0.0, |(_, share)| *share)
}

/// A larger share first; equal ones as they stood.
fn most_first(mut moved: Vec<Moved>) -> Vec<Moved> {
    moved.sort_by(|a, b| b.share.total_cmp(&a.share));
    moved
}

impl SideCoverage {
    /// `of(deck, opponents, isExtra)`: `is_extra` answers none for a card not known, which is not judged.
    pub fn of(deck: &Deck, opponents: &[Opponent<'_>], is_extra: impl Fn(CardId) -> Option<bool>) -> Self {
        let total = opponents.iter().fold(0_i32, |sum, o| sum.wrapping_add(o.share));
        let equal = total == 0;
        let weight =
            |o: &Opponent<'_>| if equal { 1.0 / double_of(opponents.len()) } else { double(o.share) / double(total) };
        let held = counted(&deck.side);
        let mut needed: JavaHashMap<i32, usize> = JavaHashMap::new();
        let mut meets: [Vec<(CardId, f64)>; 2] = [Vec::new(), Vec::new()];
        let mut against: Vec<(CardId, Vec<String>)> = Vec::new();
        let mut out_share: Vec<((CardId, Turn), f64)> = Vec::new();
        let mut in_share: Vec<((CardId, Turn), f64)> = Vec::new();
        let mut without = [0.0, 0.0];
        let mut unplanned = Vec::new();
        let mut illegal = Vec::new();
        for o in opponents {
            let w = weight(o);
            let mut any = false;
            for (at, turn) in Turn::ENTRIES.into_iter().enumerate() {
                let Some(plan) = o.matchup.map(|m| m.plan(turn)).filter(|p| p.sided()) else {
                    without[at] += w;
                    continue;
                };
                any = true;
                for (card, n) in counted(&plan.into) {
                    let most = needed.get(card.0).copied().unwrap_or(0).max(n);
                    needed.put(card.0, most);
                    grow(&mut meets[at], card, w);
                    match against.iter_mut().find(|(c, _)| *c == card) {
                        Some((_, names)) if names.iter().any(|n| n == o.name) => {}
                        Some((_, names)) => names.push(o.name.to_string()),
                        None => against.push((card, vec![o.name.to_string()])),
                    }
                    grow(&mut in_share, (card, turn), w);
                }
                for (card, _) in counted(&plan.out) {
                    grow(&mut out_share, (card, turn), w);
                }
                let problem = if plan.out.len() == plan.into.len() {
                    legal_after(deck, plan, &is_extra)
                } else {
                    Some(format!("not card for card ({})", balance_words(plan)))
                };
                if let Some(words) = problem {
                    illegal.push(Problem { opponent: o.name.to_string(), turn, words });
                }
            }
            if !any {
                unplanned.push(o.name.to_string());
            }
        }
        let copies = |card: CardId| held.iter().find(|(c, _)| *c == card).map_or(0, |(_, n)| *n);
        let asked = needed.iter().map(|(card, _)| CardId(*card)).filter(|card| copies(*card) == 0);
        let mut cards: Vec<SideCard> = held
            .iter()
            .map(|(card, _)| *card)
            .chain(asked)
            .map(|card| SideCard {
                card,
                held: copies(card),
                needed: needed.get(card.0).copied().unwrap_or(0),
                first: share_of(&meets[0], &card),
                second: share_of(&meets[1], &card),
                against: against.iter().find(|(c, _)| *c == card).map(|(_, names)| names.clone()).unwrap_or_default(),
            })
            .collect();
        cards.sort_by(|a, b| (b.first + b.second).total_cmp(&(a.first + a.second)).then(b.held.cmp(&a.held)));
        let most = |shares: &[((CardId, Turn), f64)], sided: bool| {
            let moved = shares
                .iter()
                .filter(|((card, _), share)| *share > MOST && (sided || !deck.side.contains(card)))
                .map(|((card, turn), share)| Moved { card: *card, turn: *turn, share: *share })
                .collect();
            most_first(moved)
        };
        Self {
            dead_copies: cards.iter().map(SideCard::dead).sum(),
            cards,
            out_against_most: most(&out_share, false),
            in_against_most: most(&in_share, true),
            unplanned_first: without[0],
            unplanned_second: without[1],
            unplanned,
            illegal,
            equal_weights: equal && !opponents.is_empty(),
            side_size: deck.side.len(),
        }
    }

    /// `deadWords()`: "8 of 15 Side Deck copies come in against nothing".
    #[must_use]
    pub fn dead_words(&self) -> Option<String> {
        (self.dead_copies > 0).then(|| {
            let copies = if self.side_size == 1 { "copy" } else { "copies" };
            format!("{} of {} Side Deck {copies} come in against nothing", self.dead_copies, self.side_size)
        })
    }

    /// The dead copies by name, as the check and the guide both say them.
    pub(crate) fn dead_line(&self, name: &impl Fn(CardId) -> String) -> Option<String> {
        let dead: Vec<String> =
            self.cards.iter().filter(|c| c.dead() > 0).map(|c| format!("{} {}", c.dead(), name(c.card))).collect();
        self.dead_words().map(|w| format!("{w}: {}.", dead.join(", ")))
    }

    /// The opponents with no plan, as the check and the guide both say them.
    pub(crate) fn unplanned_line(&self) -> Option<String> {
        (!self.unplanned.is_empty()).then(|| {
            format!(
                "No plan against {}: {} of the field going first, {} going second.",
                self.unplanned.join(", "),
                pct(self.unplanned_first),
                pct(self.unplanned_second)
            )
        })
    }

    /// `guideLines(c, name)`: the guide's first-page lines.
    pub fn guide_lines(&self, name: impl Fn(CardId) -> String) -> Vec<String> {
        let illegal: Vec<String> = self.illegal.iter().map(|p| format!("{} {}", p.opponent, title(p.turn))).collect();
        [
            self.dead_line(&name),
            self.unplanned_line(),
            (!self.out_against_most.is_empty()).then(|| {
                format!("Sided out against most of the field: {}.", moved_words(&self.out_against_most, &name))
            }),
            (!self.in_against_most.is_empty()).then(|| {
                format!("Brought in against most of the field: {}.", moved_words(&self.in_against_most, &name))
            }),
            (!illegal.is_empty()).then(|| format!("Not a legal deck after siding: {}.", illegal.join("; "))),
        ]
        .into_iter()
        .flatten()
        .collect()
    }

    /// `words(c, name)`: the coverage in words, for Ai and the guide.
    pub fn words(&self, name: impl Fn(CardId) -> String) -> String {
        let mut out = vec![format!(
            "Side Deck coverage across the field{}",
            if self.equal_weights {
                " (no shares in the web, so every matchup weighs alike):"
            } else {
                ", by each opponent's share:"
            }
        )];
        for s in &self.cards {
            let mut line = format!(
                "- {}: {} held, {} asked for at most; in against {} of the field going first, {} going second",
                name(s.card),
                s.held,
                s.needed,
                pct(s.first),
                pct(s.second)
            );
            if !s.against.is_empty() {
                line += &format!(" ({})", s.against.join(", "));
            }
            if s.dead() > 0 {
                line += &format!("; {} never come in", s.dead());
            }
            if s.short() > 0 {
                line += &format!("; {} more than the Side Deck holds", s.short());
            }
            out.push(line);
        }
        out.extend(self.dead_words().map(|w| format!("{w}.")));
        if !self.out_against_most.is_empty() {
            out.push(format!(
                "Sided out against most of the field (candidates for the Side Deck): {}.",
                moved_words(&self.out_against_most, &name)
            ));
        }
        if !self.in_against_most.is_empty() {
            out.push(format!(
                "Brought in against most of the field (candidates for the Main Deck): {}.",
                moved_words(&self.in_against_most, &name)
            ));
        }
        if !self.unplanned.is_empty() {
            out.push(format!(
                "No plan yet against: {} — {} of the field going first, {} going second.",
                self.unplanned.join(", "),
                pct(self.unplanned_first),
                pct(self.unplanned_second)
            ));
        }
        out.push(if self.illegal.is_empty() {
            "Every saved plan leaves a legal deck (card for card, §VII.C).".to_string()
        } else {
            let plans: Vec<String> =
                self.illegal.iter().map(|p| format!("{}, {}: {}", p.opponent, title(p.turn), p.words)).collect();
            format!("Plans that do not leave a legal deck: {}.", plans.join("; "))
        });
        crate::kotlin::trim_end(&out.join("\n")).to_string()
    }
}

/// A turn's title inside a sentence.
fn title(turn: Turn) -> String {
    turn.title().to_ascii_lowercase()
}

fn moved_words(moved: &[Moved], name: &impl Fn(CardId) -> String) -> String {
    let each: Vec<String> =
        moved.iter().map(|m| format!("{} {} ({})", name(m.card), title(m.turn), pct(m.share))).collect();
    each.join(", ")
}
