//! `core/siding/SideCoverage.kt`: what a Side Deck covers across the field: each side card's share of it going first and
//! second, the copies no plan brings in, the cards moved against most of it, the share with no plan, and every plan whose
//! deck is not legal.
//!
//! Kotlin's moved cards stand by share, and those of one share in the order of a map keyed by an enum, whose hash is another
//! at every start; here, and in the lane, ties are by turn and then passcode.
//!
//! Parity lane: `side-coverage`.

use crate::kotlin;
use crate::kotlin::java_hash_map::JavaHashMap;
use crate::model::card::CardId;
use crate::model::deck::Deck;

use super::deck_siding::{Matchup, SidePlan, Turn, balance_words, counted, legal_after};

/// `MOST`: more than this share of the field is most of it.
pub const MOST: f64 = 0.5;

/// `SideCoverage.SideCard`: a side card, its copies held and asked for, and the share of the field it meets.
#[derive(Debug, Clone, PartialEq)]
pub struct SideCard {
    /// The card.
    pub card: CardId,
    /// The Side Deck's copies.
    pub held: usize,
    /// The most any plan brings in.
    pub needed: usize,
    /// The share of the field it comes in against going first.
    pub first: f64,
    /// And going second.
    pub second: f64,
    /// Those opponents by name.
    pub against: Vec<String>,
}

impl SideCard {
    /// `dead`: copies no plan brings in.
    #[must_use]
    pub fn dead(&self) -> usize {
        self.held.saturating_sub(self.needed)
    }

    /// `short`: copies asked for past those held.
    #[must_use]
    pub fn short(&self) -> usize {
        self.needed.saturating_sub(self.held)
    }
}

/// `SideCoverage.Moved`: a card moved against a share of the field.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Moved {
    /// The card.
    pub card: CardId,
    /// The turn.
    pub turn: Turn,
    /// The share, 0 to 1.
    pub share: f64,
}

/// `SideCoverage.Problem`: a plan whose deck is not legal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    /// The opponent.
    pub opponent: String,
    /// The turn.
    pub turn: Turn,
    /// What is wrong.
    pub words: String,
}

/// `SideCoverage.Opponent`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opponent {
    /// Its name.
    pub name: String,
    /// Its share of the field in percent, 0 when none is set.
    pub share: i32,
    /// The matchup saved against it.
    pub matchup: Option<Matchup>,
}

/// `SideCoverage`.
#[derive(Debug, Clone, PartialEq)]
pub struct SideCoverage {
    /// Every side card and every card a plan brings in, the most met first.
    pub cards: Vec<SideCard>,
    /// Copies held that no plan brings in.
    pub dead_copies: usize,
    /// Main and Extra Deck cards sided out against more than half the field.
    pub out_against_most: Vec<Moved>,
    /// Side cards brought in against more than half.
    pub in_against_most: Vec<Moved>,
    /// The share of the field with no plan going first.
    pub unplanned_first: f64,
    /// And going second.
    pub unplanned_second: f64,
    /// The opponents with no plan at all.
    pub unplanned: Vec<String>,
    /// The plans whose deck is not legal.
    pub illegal: Vec<Problem>,
    /// No opponent had a share, so each weighed alike.
    pub equal_weights: bool,
    /// The Side Deck's cards.
    pub side_size: usize,
    /// The opponents a second plan is kept against, which counts nowhere: whoever has the deck's plans says so.
    pub second: Vec<String>,
}

/// Shares added up by card and turn.
#[derive(Default)]
struct Shares(Vec<Moved>);

impl Shares {
    fn add(&mut self, card: CardId, turn: Turn, share: f64) {
        match self.0.iter_mut().find(|m| m.card == card && m.turn == turn) {
            Some(m) => m.share += share,
            None => self.0.push(Moved { card, turn, share: 0.0 + share }),
        }
    }

    fn of(&self, card: CardId, turn: Turn) -> f64 {
        self.0.iter().find(|m| m.card == card && m.turn == turn).map_or(0.0, |m| m.share)
    }

    fn most(self, keep: impl Fn(CardId) -> bool) -> Vec<Moved> {
        let mut out: Vec<Moved> = self.0.into_iter().filter(|m| m.share > MOST && keep(m.card)).collect();
        out.sort_by(|a, b| {
            let second = |m: &Moved| m.turn == Turn::Second;
            b.share.total_cmp(&a.share).then(second(a).cmp(&second(b))).then(a.card.0.cmp(&b.card.0))
        });
        out
    }
}

/// What is wrong with one plan: not card for card, or a deck that is not legal.
fn problem(deck: &Deck, plan: &SidePlan, is_extra: &impl Fn(CardId) -> Option<bool>) -> Option<String> {
    if plan.balance() != 0 {
        return Some(format!("not card for card ({})", balance_words(plan)));
    }
    legal_after(deck, plan, is_extra)
}

/// `SideCoverage.of`: `deck`'s Side Deck read across the opponents' plans.
pub fn of(deck: &Deck, opponents: &[Opponent], is_extra: impl Fn(CardId) -> Option<bool>) -> SideCoverage {
    let total = opponents.iter().fold(0_i32, |sum, o| sum.wrapping_add(o.share));
    let equal = total == 0;
    let size = f64::from(u32::try_from(opponents.len()).unwrap_or(u32::MAX));
    let mut needed: JavaHashMap<i32, usize> = JavaHashMap::new();
    let mut against: Vec<(CardId, Vec<String>)> = Vec::new();
    let (mut outs, mut ins) = (Shares::default(), Shares::default());
    let (mut unplanned_first, mut unplanned_second) = (0.0, 0.0);
    let (mut unplanned, mut illegal) = (Vec::new(), Vec::new());
    for o in opponents {
        let weight = if equal { 1.0 / size } else { f64::from(o.share) / f64::from(total) };
        let mut any = false;
        for turn in Turn::ENTRIES {
            let Some(plan) = o.matchup.as_ref().map(|m| m.plan(turn)).filter(|p| p.sided()) else {
                *(if turn == Turn::First { &mut unplanned_first } else { &mut unplanned_second }) += weight;
                continue;
            };
            any = true;
            for (card, n) in counted(&plan.into) {
                needed.put(card.0, needed.get(card.0).copied().unwrap_or(0).max(n));
                ins.add(card, turn, weight);
                let at = against.iter().position(|(c, _)| *c == card).unwrap_or_else(|| {
                    against.push((card, Vec::new()));
                    against.len() - 1
                });
                if !against[at].1.contains(&o.name) {
                    against[at].1.push(o.name.clone());
                }
            }
            for (card, _) in counted(&plan.out) {
                outs.add(card, turn, weight);
            }
            if let Some(words) = problem(deck, plan, &is_extra) {
                illegal.push(Problem { opponent: o.name.clone(), turn, words });
            }
        }
        if !any {
            unplanned.push(o.name.clone());
        }
    }
    let held = counted(&deck.side);
    let has = |card: CardId| held.iter().any(|(c, _)| *c == card);
    let brought = needed.iter().map(|(c, _)| (CardId(*c), 0)).filter(|(c, _)| !has(*c));
    let mut cards: Vec<SideCard> = held
        .iter()
        .copied()
        .chain(brought)
        .map(|(card, n)| SideCard {
            card,
            held: n,
            needed: needed.get(card.0).copied().unwrap_or(0),
            first: ins.of(card, Turn::First),
            second: ins.of(card, Turn::Second),
            against: against.iter().find(|(c, _)| *c == card).map(|(_, names)| names.clone()).unwrap_or_default(),
        })
        .collect();
    cards.sort_by(|a, b| (b.first + b.second).total_cmp(&(a.first + a.second)).then(b.held.cmp(&a.held)));
    SideCoverage {
        dead_copies: cards.iter().map(SideCard::dead).sum(),
        cards,
        out_against_most: outs.most(|card| !has(card)),
        in_against_most: ins.most(|_| true),
        unplanned_first,
        unplanned_second,
        unplanned,
        illegal,
        equal_weights: equal && !opponents.is_empty(),
        side_size: deck.side.len(),
        second: Vec::new(),
    }
}

/// That a second plan is kept against these, and which one counts.
#[must_use]
pub fn second_words(opponents: &[String]) -> Option<String> {
    let plans = if opponents.len() == 1 { "A second plan is" } else { "Second plans are" };
    (!opponents.is_empty()).then(|| {
        format!(
            "{plans} kept against {}, and not counted: every page sides by the one made last.",
            opponents.join(", ")
        )
    })
}

/// `SideCoverage.pct`.
#[must_use]
pub fn pct(x: f64) -> String {
    format!("{}%", kotlin::round_to_long((x * 100.0).round_ties_even()))
}

/// The moved cards in words: each card, its turn and its share.
fn moved_words(moved: &[Moved], name: &impl Fn(CardId) -> String) -> String {
    let one = |m: &Moved| format!("{} {} ({})", name(m.card), m.turn.words(), pct(m.share));
    moved.iter().map(one).collect::<Vec<_>>().join(", ")
}

impl SideCoverage {
    /// `deadWords`: "8 of 15 Side Deck copies come in against nothing".
    #[must_use]
    pub fn dead_words(&self) -> Option<String> {
        let copies = if self.side_size == 1 { "copy" } else { "copies" };
        (self.dead_copies > 0)
            .then(|| format!("{} of {} Side Deck {copies} come in against nothing", self.dead_copies, self.side_size))
    }

    /// `guideLines`' first: the copies no plan brings in, each card with how many.
    pub(crate) fn dead_line(&self, name: &impl Fn(CardId) -> String) -> Option<String> {
        let words = self.dead_words()?;
        let dead = self.cards.iter().filter(|c| c.dead() > 0).map(|c| format!("{} {}", c.dead(), name(c.card)));
        Some(format!("{words}: {}.", dead.collect::<Vec<_>>().join(", ")))
    }

    /// `guideLines`' second: the opponents with no plan and the share of the field they are.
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

    /// `guideLines`: the guide's first-page lines.
    pub fn guide_lines(&self, name: impl Fn(CardId) -> String) -> Vec<String> {
        let mut out: Vec<String> = [self.dead_line(&name), self.unplanned_line()].into_iter().flatten().collect();
        if !self.out_against_most.is_empty() {
            let moved = moved_words(&self.out_against_most, &name);
            out.push(format!("Sided out against most of the field: {moved}."));
        }
        if !self.in_against_most.is_empty() {
            let moved = moved_words(&self.in_against_most, &name);
            out.push(format!("Brought in against most of the field: {moved}."));
        }
        if !self.illegal.is_empty() {
            let plans = self.illegal.iter().map(|p| format!("{} {}", p.opponent, p.turn.words()));
            out.push(format!("Not a legal deck after siding: {}.", plans.collect::<Vec<_>>().join("; ")));
        }
        out
    }

    /// `words`: the coverage in words, for Ai and the guide.
    pub fn words(&self, name: impl Fn(CardId) -> String) -> String {
        let by = if self.equal_weights {
            " (no shares in the web, so every matchup weighs alike):"
        } else {
            ", by each opponent's share:"
        };
        let mut out = vec![format!("Side Deck coverage across the field{by}")];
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
                line = format!("{line} ({})", s.against.join(", "));
            }
            if s.dead() > 0 {
                line = format!("{line}; {} never come in", s.dead());
            }
            if s.short() > 0 {
                line = format!("{line}; {} more than the Side Deck holds", s.short());
            }
            out.push(line);
        }
        out.extend(self.dead_words().map(|w| format!("{w}.")));
        if !self.out_against_most.is_empty() {
            let moved = moved_words(&self.out_against_most, &name);
            out.push(format!("Sided out against most of the field (candidates for the Side Deck): {moved}."));
        }
        if !self.in_against_most.is_empty() {
            let moved = moved_words(&self.in_against_most, &name);
            out.push(format!("Brought in against most of the field (candidates for the Main Deck): {moved}."));
        }
        if !self.unplanned.is_empty() {
            out.push(format!(
                "No plan yet against: {} — {} of the field going first, {} going second.",
                self.unplanned.join(", "),
                pct(self.unplanned_first),
                pct(self.unplanned_second)
            ));
        }
        if self.illegal.is_empty() {
            out.push("Every saved plan leaves a legal deck (card for card, §VII.C).".to_string());
        } else {
            let plans = self.illegal.iter().map(|p| format!("{}, {}: {}", p.opponent, p.turn.words(), p.words));
            out.push(format!("Plans that do not leave a legal deck: {}.", plans.collect::<Vec<_>>().join("; ")));
        }
        if let Some(second) = second_words(&self.second) {
            out.push(format!("{second} get_siding shows both. Tell the person, who can remove one on Siding."));
        }
        out.join("\n")
    }
}
