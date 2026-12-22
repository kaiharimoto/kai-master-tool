//! `core/shootout/teach/HandKinds.kt`: a kind of hand, by its turn, whether it holds a starter and, in a matchup, whether
//! the opponent's hand holds interaction.

use crate::kotlin;
use crate::model::card::{Card, CardCategory};
use crate::search::effect_kinds::{self, EffectKind};
use crate::shootout::bench::trial_draws::OPENING;
use crate::shootout::model::trial::Stratum;

/// `HandKind`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HandKind {
    /// Going first.
    pub first: bool,
    /// Holds a starter.
    pub starter: bool,
    /// The opponent holds interaction; none for the deck alone.
    pub interaction: Option<bool>,
}

impl HandKind {
    /// `key`: `first·starter·interaction`, `second·none`.
    #[must_use]
    pub fn key(self) -> String {
        let mut out = format!(
            "{}·{}",
            if self.first { "first" } else { "second" },
            if self.starter { "starter" } else { "none" }
        );
        if let Some(interaction) = self.interaction {
            out.push_str(if interaction { "·interaction" } else { "·clear" });
        }
        out
    }

    /// `words`: "going first with a starter, interaction from them".
    #[must_use]
    pub fn words(self) -> String {
        format!(
            "{}{}{}",
            if self.first { "going first" } else { "going second" },
            if self.starter { " with a starter" } else { " without a starter" },
            match self.interaction {
                Some(true) => ", interaction from them",
                Some(false) => ", no interaction from them",
                None => "",
            }
        )
    }

    /// `parse(key)`: none when it is not one.
    #[must_use]
    pub fn parse(key: Option<&str>) -> Option<Self> {
        let parts: Vec<&str> = key?.split('·').collect();
        let (first, starter, interaction) = match parts[..] {
            [first, starter] => (first, starter, None),
            [first, starter, interaction] => (first, starter, Some(interaction)),
            _ => return None,
        };
        let either = |word: &str, yes: &str, no: &str| match word {
            w if w == yes => Some(true),
            w if w == no => Some(false),
            _ => None,
        };
        Some(Self {
            first: either(first, "first", "second")?,
            starter: either(starter, "starter", "none")?,
            interaction: match interaction {
                Some(word) => Some(either(word, "interaction", "clear")?),
                None => None,
            },
        })
    }

    /// `all(alone)`: in the trust panel's order.
    #[must_use]
    pub fn all(alone: bool) -> Vec<Self> {
        let last: &[Option<bool>] = if alone { &[None] } else { &[Some(true), Some(false)] };
        let mut out = Vec::new();
        for first in [true, false] {
            for starter in [true, false] {
                out.extend(last.iter().map(|interaction| Self { first, starter, interaction: *interaction }));
            }
        }
        out
    }
}

/// `HandKinds`: your cards that start a play by themselves, and the opponent's that stop one, as canonical passcodes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HandKinds {
    /// Your starters.
    pub starters: Vec<i32>,
    /// Their interaction.
    pub interaction: Vec<i32>,
}

impl HandKinds {
    /// `of(stratum, hand, opponent, theirDraw)`: going first, their sixth is drawn on their turn and stops nothing on
    /// yours.
    #[must_use]
    pub fn of(&self, stratum: Stratum, hand: &[i32], opponent: Option<&[i32]>, their_draw: Option<i32>) -> HandKind {
        let mut theirs = opponent.unwrap_or_default().to_vec();
        if stratum.going_first()
            && theirs.len() > OPENING
            && let Some(at) = their_draw.and_then(|d| theirs.iter().position(|c| *c == d))
        {
            theirs.remove(at);
        }
        HandKind {
            first: stratum.going_first(),
            starter: hand.iter().any(|c| self.starters.contains(c)),
            interaction: (!stratum.alone()).then(|| theirs.iter().any(|c| self.interaction.contains(c))),
        }
    }

    /// `starters(main, roleOf, cards)`: the cards of a group whose name says so, else those that search the deck.
    pub fn starters_of<'a>(
        main: &[i32],
        role_of: impl Fn(i32) -> Option<&'a str>,
        cards: impl Fn(i32) -> Option<&'a Card>,
    ) -> Vec<i32> {
        let named: Vec<i32> = main
            .iter()
            .copied()
            .filter(|id| role_of(*id).is_some_and(|r| kotlin::contains_ignore_case(r, "start")))
            .collect();
        if !named.is_empty() {
            return named;
        }
        main.iter()
            .copied()
            .filter(|id| cards(*id).is_some_and(|c| effect_kinds::of(c).contains(&EffectKind::Search)))
            .collect()
    }

    /// `interaction(main, cards)`: hand traps, and the Spells and Traps that negate, destroy or banish on your turn.
    pub fn interaction_of<'a>(main: &[i32], cards: impl Fn(i32) -> Option<&'a Card>) -> Vec<i32> {
        let stops = |card: &Card| {
            let kinds = effect_kinds::of(card);
            let any = |of: &[EffectKind]| of.iter().any(|k| kinds.contains(k));
            any(&[EffectKind::HandTrap])
                || (card.category() == CardCategory::Trap
                    && any(&[EffectKind::Negate, EffectKind::Destroy, EffectKind::Banish]))
                || (card.category() == CardCategory::Spell
                    && card.race.as_deref() == Some("Quick-Play")
                    && any(&[EffectKind::Negate]))
        };
        main.iter().copied().filter(|id| cards(*id).is_some_and(stops)).collect()
    }
}
