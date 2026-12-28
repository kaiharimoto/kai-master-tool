//! `core/ai/KeptNumbers.kt`: what a model writes as a number and no document can hold. JSON's rules let it say `1e400`, which is read
//! and cannot be written again, so a conversation that kept it as it came could not be saved any more (B1097).

use crate::json::{Element, Object};
use crate::kotlin;

/// How much of such a number is said back.
const SAID: usize = 40;

/// Whether `content`, written with no marks round it, is a number past the largest there is, or `NaN`.
fn unwritable(content: &str) -> bool {
    kotlin::to_long_or_null(content).is_none()
        && kotlin::to_ulong_or_null(content).is_none()
        && kotlin::to_double_or_null(content).is_some_and(|n| !n.is_finite())
}

fn first(e: &Element) -> Option<&str> {
    match e {
        Element::Primitive { content, is_string: false } => unwritable(content).then_some(content),
        Element::Array(all) => all.iter().find_map(first),
        Element::Object(all) => all.entries().find_map(|(_, v)| first(v)),
        _ => None,
    }
}

/// `KeptNumbers.refusal(input)`: what the model is told of a call that holds such a number; none for any other.
#[must_use]
pub fn refusal(input: &Object) -> Option<String> {
    let number = input.entries().find_map(|(_, v)| first(v))?;
    Some(format!(
        "Not run: {} is past the largest number there is, or no number at all. Call it again with one this app can keep.",
        number.chars().take(SAID).collect::<String>()
    ))
}

fn worded(e: &Element) -> Element {
    match e {
        Element::Primitive { content, is_string: false } if unwritable(content) => Element::string(content),
        Element::Array(all) => Element::Array(all.iter().map(worded).collect()),
        Element::Object(all) => Element::Object(as_text(all)),
        other => other.clone(),
    }
}

/// `KeptNumbers.asText(input)`: `input` with each such number as the text it was written as.
#[must_use]
pub fn as_text(input: &Object) -> Object {
    let mut out = Object::default();
    for (key, value) in input.entries() {
        out.put(key, worded(value));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::json;

    fn object(text: &str) -> Object {
        json::parse(text).expect("JSON").as_object().expect("an object").clone()
    }

    #[test]
    fn a_number_no_document_can_hold_is_refused_and_kept_as_text() {
        let odd = object(r#"{"n":1,"of":[{"at":-1e400,"b":true}],"c":NaN,"d":"1e400","e":18446744073709551615}"#);
        assert!(json::write(&Element::Object(odd.clone())).is_err());
        assert!(refusal(&odd).expect("refused").starts_with("Not run: -1e400 is past"));
        let kept = as_text(&odd);
        let text = r#"{"n":1,"of":[{"at":"-1e400","b":true}],"c":"NaN","d":"1e400","e":18446744073709551615}"#;
        assert_eq!(json::write(&Element::Object(kept.clone())).expect("written"), text);
        assert_eq!(refusal(&kept), None);
        let long = object(&format!("{{\"n\":1{}}}", "0".repeat(400)));
        assert!(refusal(&long).expect("refused").len() < 160);
    }
}
