//! `core/remote/CardSetRelease.kt`: the printed sets of `YGOPRODeck`'s `cardsets.php`, and the newest one out on a day.
//!
//! Parity lane: `card-sets`.

use super::card_dto::{DecodeError, int, text, text_or_none, wrong};
use crate::json::{self, Element, Object};

/// `CardSetRelease`: a printed set, and when it reached the TCG.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CardSetRelease {
    /// `name`.
    pub name: String,
    /// `code`.
    pub code: String,
    /// `cards`: how many are in it.
    pub cards: i32,
    /// `tcgDate`: `yyyy-MM-dd`, none for a promotion that never had a release.
    pub tcg_date: Option<String>,
}

fn set(object: &Object) -> Result<CardSetRelease, DecodeError> {
    let mut name = None;
    let mut out = CardSetRelease { name: String::new(), code: String::new(), cards: 0, tcg_date: None };
    for (key, value) in object.entries() {
        // A null where a default stands is the default (`coerceInputValues`).
        let null = matches!(value, Element::Null);
        match key {
            "set_name" => name = Some(text(value, key)?),
            "set_code" if !null => out.code = text(value, key)?,
            "num_of_cards" if !null => out.cards = int(value, key)?,
            "tcg_date" => out.tcg_date = text_or_none(value, key)?,
            _ => {}
        }
    }
    out.name = name.ok_or(DecodeError::MissingField("set_name"))?;
    Ok(out)
}

/// `YgoProDeckApi.json.decodeFromString<List<CardSetRelease>>(text)`.
pub fn decode(answer: &str) -> Result<Vec<CardSetRelease>, DecodeError> {
    let read = json::parse_stream(answer).map_err(|e| DecodeError::Json(e.to_string()))?;
    let Element::Array(items) = read else { return Err(wrong("not a list")) };
    items
        .iter()
        .map(|item| match item {
            Element::Object(object) => set(object),
            _ => Err(wrong("the list holds what is not an object")),
        })
        .collect()
}

/// `\d{4}-\d{2}-\d{2}`, the whole of it.
fn is_day(date: &str) -> bool {
    date.len() == 10
        && date.bytes().enumerate().all(|(i, b)| if i == 4 || i == 7 { b == b'-' } else { b.is_ascii_digit() })
}

/// `CardSetReleases.latest`: the newest set already out on `today`, the larger of two out the same day, and the first of two
/// as large.
#[must_use]
pub fn latest<'a>(sets: &'a [CardSetRelease], today: &str) -> Option<&'a CardSetRelease> {
    let mut newest: Option<(&str, &CardSetRelease)> = None;
    for set in sets {
        let Some(date) = set.tcg_date.as_deref().filter(|date| is_day(date) && *date <= today) else { continue };
        if newest.is_none_or(|(day, held)| (date, set.cards) > (day, held.cards)) {
            newest = Some((date, set));
        }
    }
    newest.map(|(_, set)| set)
}
