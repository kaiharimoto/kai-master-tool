//! `core/deck/PlayChoice.kt`: what the person plays, as the builder's bar offers it: TCG, OCG or Genesys. It is stored as the
//! region and whether Genesys is on; Genesys keeps the region TCG.
//!
//! Parity lane: `deck-web`.

use crate::kotlin;
use crate::model::card::Format;

/// `PlayChoice`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayChoice {
    /// The TCG and its list.
    Tcg,
    /// The OCG and its list.
    Ocg,
    /// TCG cards by points.
    Genesys,
}

impl PlayChoice {
    /// `entries`.
    pub const ENTRIES: [PlayChoice; 3] = [PlayChoice::Tcg, PlayChoice::Ocg, PlayChoice::Genesys];

    /// `label`.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            PlayChoice::Tcg => "TCG",
            PlayChoice::Ocg => "OCG",
            PlayChoice::Genesys => "Genesys",
        }
    }

    /// `format`: the region stored for it.
    #[must_use]
    pub fn format(self) -> Format {
        if self == PlayChoice::Ocg { Format::Ocg } else { Format::Tcg }
    }

    /// `genesys`: whether it turns Genesys on.
    #[must_use]
    pub fn genesys(self) -> bool {
        self == PlayChoice::Genesys
    }

    /// `next`.
    #[must_use]
    pub fn next(self) -> Self {
        match self {
            PlayChoice::Tcg => PlayChoice::Ocg,
            PlayChoice::Ocg => PlayChoice::Genesys,
            PlayChoice::Genesys => PlayChoice::Tcg,
        }
    }

    /// `of`: what the stored values are; Genesys wins, whatever region stands beside it.
    #[must_use]
    pub fn of(format: Format, genesys: bool) -> Self {
        match (genesys, format) {
            (true, _) => PlayChoice::Genesys,
            (false, Format::Ocg) => PlayChoice::Ocg,
            (false, Format::Tcg) => PlayChoice::Tcg,
        }
    }

    /// `parse`: the choice a word names.
    #[must_use]
    pub fn parse(word: &str) -> Option<Self> {
        Self::ENTRIES.into_iter().find(|c| kotlin::equals_ignore_case(c.label(), kotlin::trim(word)))
    }
}

/// `PlayChoice.settledFormat`: the region to keep beside Genesys, where it is another; none when it is already right.
#[must_use]
pub fn settled_format(format: Format, genesys: bool) -> Option<Format> {
    (genesys && format != Format::Tcg).then_some(Format::Tcg)
}
