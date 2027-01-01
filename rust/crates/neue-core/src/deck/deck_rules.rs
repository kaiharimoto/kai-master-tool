//! `core/deck/DeckRules.kt`: what the builder checks a deck against: the region, the day, the list in force that day,
//! or Genesys. One place decides, so every reader gets the same answer.

use super::ban_source::{BanSource, Current, NoList};
use super::deck_validator::{self, DeckIssue, DeckValidation, IssueSeverity};
use super::genesys_rules::{self, GenesysResult};
use super::legality::{self, Release};
use super::looked::Looked;
use crate::model::card::{BanStatus, Card, CardId, Format};
use crate::model::deck::{Deck, DeckSection};

/// `DeckRules`.
pub struct DeckRules {
    /// The region.
    pub format: Format,
    /// The day, `yyyy-MM-dd`; none is today.
    pub as_of: Option<String>,
    /// A dated list; none is the pool's own.
    pub limits: Option<Box<dyn BanSource>>,
    /// The dated list's name.
    pub list_name: Option<String>,
    /// The points cap, in Genesys.
    pub genesys_cap: Option<i32>,
    /// Why the check is not quite what was asked.
    pub note: Option<String>,
    /// Today's list, where nobody has looked at it for a while.
    pub looked: Option<Looked>,
}

impl Default for DeckRules {
    fn default() -> Self {
        Self {
            format: Format::Tcg,
            as_of: None,
            limits: None,
            list_name: None,
            genesys_cap: None,
            note: None,
            looked: None,
        }
    }
}

/// `statusWord`: the list's own words.
#[must_use]
pub fn status_word(status: BanStatus) -> &'static str {
    match status {
        BanStatus::Forbidden => "Forbidden",
        BanStatus::Limited => "Limited",
        BanStatus::SemiLimited => "Semi-Limited",
        BanStatus::Unlimited => "Unlimited",
    }
}

/// `Standing`: where one card stands, and whether it keeps the card out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Standing {
    /// In words.
    pub words: String,
    /// Whether it keeps the card out.
    pub blocked: bool,
}

impl DeckRules {
    /// `isDefault`: the region's list today.
    #[must_use]
    pub fn is_default(&self) -> bool {
        self.genesys_cap.is_none() && self.as_of.is_none()
    }

    /// `banSource`: none in Genesys, else the dated list, else the pool's.
    #[must_use]
    pub fn ban_source(&self) -> Box<dyn BanSource + '_> {
        if self.genesys_cap.is_some() {
            return Box::new(NoList);
        }
        match &self.limits {
            Some(limits) => Box::new(Borrowed(limits.as_ref())),
            None => Box::new(Current(self.format)),
        }
    }

    /// `statusOf`.
    #[must_use]
    pub fn status_of(&self, card: &Card) -> BanStatus {
        self.ban_source().status_of(card)
    }

    /// `copyLimit`.
    #[must_use]
    pub fn copy_limit(&self, card: &Card) -> usize {
        deck_validator::copy_limit(card, self.format, Some(self.ban_source().as_ref()))
    }

    /// `validate`: the deck checked on `today` unless these rules name another day.
    pub fn validate<'a>(
        &self,
        deck: &Deck,
        cards: impl Fn(CardId) -> Option<&'a Card> + Copy,
        today: &str,
    ) -> DeckValidation {
        let day = self.as_of.as_deref().unwrap_or(today);
        let noted = self.note.iter().map(|n| DeckIssue {
            severity: IssueSeverity::Warning,
            message: n.clone(),
            section: None,
            card: None,
        });
        let Some(cap) = self.genesys_cap else {
            let mut v = deck_validator::validate(deck, cards, self.format, Some(day), self.limits.as_deref());
            v.issues.extend(noted);
            return v;
        };
        let mut v = deck_validator::validate(deck, cards, Format::Tcg, Some(day), Some(&NoList));
        let points = genesys_rules::check(deck, cards, cap);
        if points.points > cap {
            v.issues.push(DeckIssue {
                severity: IssueSeverity::Error,
                message: format!("The deck costs {} Genesys points; the cap is {cap}.", points.points),
                section: None,
                card: None,
            });
        }
        for (id, name) in &points.barred {
            let kind = cards(*id).and_then(genesys_rules::barred_kind);
            let section = DeckSection::ENTRIES.into_iter().find(|s| deck.section(*s).contains(id));
            v.issues.push(DeckIssue {
                severity: IssueSeverity::Error,
                message: genesys_rules::barred_words(name, kind),
                section,
                card: Some(*id),
            });
        }
        v.issues.extend(noted);
        v
    }

    /// `points`: the deck's Genesys points, in Genesys.
    pub fn points<'a>(&self, deck: &Deck, cards: impl Fn(CardId) -> Option<&'a Card>) -> Option<GenesysResult> {
        self.genesys_cap.map(|cap| genesys_rules::check(deck, cards, cap))
    }

    /// `words`.
    #[must_use]
    pub fn words(&self) -> String {
        if let Some(cap) = self.genesys_cap {
            return format!(
                "Genesys, {cap} points{}",
                self.as_of.as_deref().map(|d| format!(" on {}", legality::readable(d))).unwrap_or_default()
            );
        }
        match &self.as_of {
            None => self.format.name().to_string(),
            Some(day) => format!(
                "{} on {}{}",
                self.format.name(),
                legality::readable(day),
                self.list_name.as_deref().map(|l| format!(", by the {l}")).unwrap_or_default()
            ),
        }
    }

    /// `short`.
    #[must_use]
    pub fn short(&self, points: Option<i32>) -> String {
        let day = self.as_of.as_deref().map(|d| format!(" · {}", legality::readable(d))).unwrap_or_default();
        match self.genesys_cap {
            Some(cap) => format!("Genesys {}{cap}{day}", points.map(|p| format!("{p}/")).unwrap_or_default()),
            None => format!("{}{day}", self.format.name()),
        }
    }

    /// `tag`.
    #[must_use]
    pub fn tag(&self, points: Option<i32>) -> Option<String> {
        if let Some(cap) = self.genesys_cap {
            let day = self.as_of.as_deref().map(|d| format!(" · {}", legality::readable(d))).unwrap_or_default();
            return Some(format!("Genesys {}{cap}{day}", points.map(|p| format!("{p}/")).unwrap_or_default()));
        }
        self.as_of.as_deref().map(legality::readable)
    }

    /// `listWord`.
    #[must_use]
    pub fn list_word(&self) -> String {
        match &self.list_name {
            Some(name) => format!(
                "{} list",
                crate::kotlin::trim(name.split_once(" Lists").map_or(name.as_str(), |(before, _)| before))
            ),
            None => self.format.name().to_string(),
        }
    }

    /// `standing`: whether it is out yet first, then Genesys or the list.
    #[must_use]
    pub fn standing(&self, card: &Card, today: &str) -> Standing {
        let region = if self.genesys_cap.is_some() { Format::Tcg } else { self.format };
        match legality::release(card, region, Some(self.as_of.as_deref().unwrap_or(today))) {
            Release::NotReleased(_) => {
                return Standing { words: format!("Not in the {}", legality::word(region)), blocked: true };
            }
            Release::NotYet(_, date) => {
                return Standing {
                    words: format!("Not in the {} until {}", legality::word(region), legality::readable(&date)),
                    blocked: true,
                };
            }
            _ => {}
        }
        if self.genesys_cap.is_some() {
            if let Some(kind) = genesys_rules::barred_kind(card) {
                return Standing { words: format!("Not in Genesys · {kind} monster"), blocked: true };
            }
            let words = match card.genesys_points {
                Some(p) => format!("Genesys · {p} point{}", if p == 1 { "" } else { "s" }),
                None => "Genesys · points unknown".to_string(),
            };
            return Standing { words, blocked: false };
        }
        let status = self.status_of(card);
        Standing {
            words: format!("{} · {}", status_word(status), self.list_word()),
            blocked: status == BanStatus::Forbidden,
        }
    }
}

/// A dated list lent to [`DeckRules::ban_source`].
struct Borrowed<'a>(&'a dyn BanSource);

impl BanSource for Borrowed<'_> {
    fn status_of(&self, card: &Card) -> BanStatus {
        self.0.status_of(card)
    }

    fn label(&self) -> Option<&str> {
        self.0.label()
    }
}
