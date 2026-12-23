//! `core/duel/coach/Review.kt`'s `PriorPrint` and `ReviewBook.under`: what a review guessed the other seat's hidden cards
//! from, so two reviews are compared only where they guessed alike.
//!
//! Parity lane: `misplay-review`.

use crate::duel::search::worlds::Prior;
use crate::kotlin;
use crate::sync::sha256;

use super::review::ReviewBook;

/// `BLANK`.
pub const BLANK: &str = "blank";
/// `INTERACTION`.
pub const INTERACTION: &str = "interaction";
/// `FIELD`.
pub const FIELD: &str = "field";
/// `DECKLIST`.
pub const DECKLIST: &str = "decklist";
const LENGTH: usize = 12;

/// `kind(p)`.
#[must_use]
pub fn kind(p: &Prior) -> &'static str {
    match p {
        Prior::Decklist { .. } => DECKLIST,
        Prior::Field(_) => FIELD,
        Prior::Interaction(_) => INTERACTION,
        Prior::Blank => BLANK,
    }
}

/// `fromField(p)`.
#[must_use]
pub fn from_field(p: &Prior) -> bool {
    matches!(p, Prior::Field(_) | Prior::Interaction(_))
}

fn micro(x: f64) -> String {
    kotlin::round_to_long(x * 1_000_000.0).to_string()
}

fn codes(list: &[i32]) -> String {
    let mut list = list.to_vec();
    list.sort_unstable();
    list.iter().map(ToString::to_string).collect::<Vec<_>>().join(",")
}

fn sorted(mut parts: Vec<String>, by: &str) -> String {
    parts.sort();
    parts.join(by)
}

/// `of(p)`: the same guess, the same print, however its lists were ordered.
#[must_use]
pub fn of(p: &Prior) -> String {
    let text = match p {
        Prior::Blank => return String::new(),
        Prior::Decklist { main, extra } => format!("decklist|m:{}|e:{}", codes(main), codes(extra)),
        Prior::Field(strategies) => {
            let lists = |lists: &[Vec<i32>]| sorted(lists.iter().map(|l| codes(l)).collect(), ";");
            let each = strategies.iter().map(|s| format!("{}:{}", micro(s.share), lists(&s.lists))).collect();
            format!("field|{}", sorted(each, "|"))
        }
        Prior::Interaction(chance) => {
            let mut chance = chance.clone();
            chance.sort_by_key(|(card, _)| *card);
            let each: Vec<String> = chance.iter().map(|(card, x)| format!("{card}={}", micro(*x))).collect();
            format!("interaction|{}", each.join(","))
        }
    };
    sha256::hex_text(&text)[..LENGTH].to_string()
}

/// `ReviewBook.under(p, day)`: the review with what it guessed from; a day only for what was read of the field.
#[must_use]
pub fn under(book: &ReviewBook, p: &Prior, day: Option<&str>) -> ReviewBook {
    ReviewBook {
        prior: kind(p).to_string(),
        prior_print: of(p),
        prior_day: day.filter(|_| from_field(p)).map(str::to_string),
        ..book.clone()
    }
}

/// `words(b)`: none for a review older than the print.
#[must_use]
pub fn words(b: &ReviewBook) -> Option<String> {
    let print = &b.prior_print;
    let read = || b.prior_day.as_ref().map(|day| format!(" read {day}")).unwrap_or_default();
    match b.prior.as_str() {
        "" => None,
        BLANK => Some("nothing about the other seat's hidden cards (blanks)".to_string()),
        INTERACTION => Some(format!("the field's interaction{} (print {print})", read())),
        FIELD => Some(format!("the field's lists{} (print {print})", read())),
        DECKLIST => Some(format!("their decklist (print {print})")),
        other => Some(format!("{other} (print {print})")),
    }
}
