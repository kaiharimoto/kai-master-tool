//! `card-sets`: the printed sets of `YGOPRODeck`, and the newest one out on a day. `file-names`: a person's words made a
//! file's name. Both are what a picture of the deck asks.

use neue_core::remote::card_dto::DecodeError;
use neue_core::remote::card_set_release::{self, CardSetRelease};
use neue_core::ydk::file_names;
use serde_json::{Value, json};

use crate::input::{field, text};

/// `card-sets`: the sets read, and the newest one out on each day.
pub fn card_sets(input: &Value) -> Value {
    let sets = match card_set_release::decode(text(input, "text")) {
        Ok(sets) => sets,
        Err(DecodeError::MissingField(_)) => return json!({ "throws": "MissingFieldException" }),
        Err(DecodeError::Json(_)) => return json!({ "throws": "JsonDecodingException" }),
    };
    let said =
        |s: &CardSetRelease| format!("{}|{}|{}|{}", s.name, s.code, s.cards, s.tcg_date.as_deref().unwrap_or("null"));
    let days = field(input, "days").as_array().expect("days");
    let latest = days.iter().map(|day| {
        let newest = card_set_release::latest(&sets, day.as_str().expect("a day"));
        newest.map(|s| format!("{}|{}", s.name, s.cards))
    });
    json!({ "ok": { "sets": sets.iter().map(said).collect::<Vec<_>>(), "latest": latest.collect::<Vec<_>>() } })
}

/// `file-names`: the words as a file's name.
pub fn file_names(input: &Value) -> Value {
    json!(file_names::safe(text(input, "name")))
}
