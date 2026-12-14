//! `core/deck/Legality.kt`: whether a card has been released where, and by when, a deck is played.
//!
//! Read off the pool's release data. A pool without it is unknown, never illegal: a missing fact must not fail a
//! deck. A region missing from the card's formats counts only when a second source agrees (`absent_from`).

use crate::kotlin;
use crate::model::card::{Card, Format};

/// `Legality.Release`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Release {
    /// Released here by the date asked.
    Legal,
    /// Never printed in this region.
    NotReleased(Format),
    /// Printed here, but after the date asked: out on the date given.
    NotYet(Format, String),
    /// The pool does not say.
    Unknown,
}

const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// `word`: YGOPRODeck's word for the region.
#[must_use]
pub fn word(format: Format) -> &'static str {
    match format {
        Format::Tcg => "TCG",
        Format::Ocg => "OCG",
    }
}

/// `release`: where `card` stands in `format` on `as_of` (`yyyy-MM-dd`, compared as text); with none, the region alone.
#[must_use]
pub fn release(card: &Card, format: Format, as_of: Option<&str>) -> Release {
    if card.formats.is_empty() {
        return Release::Unknown;
    }
    let region = word(format);
    if !card.formats.iter().any(|f| f == region) {
        return if card.absent_from.contains(region) { Release::NotReleased(format) } else { Release::Unknown };
    }
    let date = match format {
        Format::Tcg => card.tcg_date.as_deref(),
        Format::Ocg => card.ocg_date.as_deref(),
    };
    if let (Some(as_of), Some(date)) = (as_of, date)
        && is_date(date)
        && kotlin::compare(date, as_of).is_gt()
    {
        return Release::NotYet(format, date.to_string());
    }
    Release::Legal
}

/// `playable`: true unless the data says otherwise.
#[must_use]
pub fn playable(card: &Card, format: Format, as_of: Option<&str>) -> bool {
    matches!(release(card, format, as_of), Release::Legal | Release::Unknown)
}

/// `problem`: the words for a card that is not playable.
#[must_use]
pub fn problem(card: &Card, format: Format, as_of: Option<&str>) -> Option<String> {
    match release(card, format, as_of) {
        Release::NotReleased(_) => {
            let only = if format == Format::Tcg && card.ocg_date.is_some() { " (OCG only)" } else { "" };
            Some(format!("{} is not released in the {}{only}.", card.name, word(format)))
        }
        Release::NotYet(_, date) => {
            Some(format!("{} is not out in the {} until {}.", card.name, word(format), readable(&date)))
        }
        _ => None,
    }
}

/// `readable`: `2026-11-14` as `14 Nov 2026`; anything else as it is.
#[must_use]
pub fn readable(date: &str) -> String {
    if !is_date(date) {
        return date.to_string();
    }
    let parts: Vec<&str> = kotlin::split(date, '-').collect();
    let (Some(year), Some(month), Some(day)) = (parts.first(), parts.get(1), parts.get(2)) else {
        return date.to_string();
    };
    let month =
        kotlin::to_int_or_null(month).and_then(|m| usize::try_from(m.checked_sub(1)?).ok()).and_then(|m| MONTHS.get(m));
    match (month, kotlin::to_int_or_null(day)) {
        (Some(month), Some(day)) => format!("{day} {month} {year}"),
        _ => date.to_string(),
    }
}

/// `isDate`: four, two and two ASCII digits joined by dashes.
#[must_use]
pub fn is_date(text: &str) -> bool {
    let b = text.as_bytes();
    b.len() == 10 && b.iter().enumerate().all(|(i, c)| if i == 4 || i == 7 { *c == b'-' } else { c.is_ascii_digit() })
}
