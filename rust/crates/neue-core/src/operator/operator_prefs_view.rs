//! `core/operator/OperatorPrefsView.kt`: the settings as `desk_prefs` shows them: a connection's address left out, and any
//! address that carries a login withheld.
//!
//! Parity lane: `operator-reach`.

use crate::json::{self, Element, Object};
use crate::kotlin;
use crate::kotlin::regex::Regex;

/// `WITHHELD`.
pub const WITHHELD: &str = "[an address with a login, withheld]";
const LOGIN: &str = r"^[A-Za-z][A-Za-z0-9+.-]*://[^/?#\s]*@";
const DROPPED: &[&str] = &["baseUrl"];

/// `redact(json)`: pretty; an empty object for a text that is no JSON.
#[must_use]
pub fn redact(text: &str) -> String {
    let shown = json::parse_strict(text).ok().and_then(|e| json::write_pretty(&redacted(&e)).ok());
    shown.unwrap_or_else(|| "{}".to_string())
}

/// `redact(e)`.
#[must_use]
pub fn redacted(e: &Element) -> Element {
    element(e, &Regex::new(LOGIN, false))
}

fn element(e: &Element, login: &Regex) -> Element {
    match e {
        Element::Object(o) => {
            let mut out = Object::default();
            for (k, v) in o.entries().filter(|(k, _)| !DROPPED.contains(k)) {
                out.put(k, element(v, login));
            }
            Element::Object(out)
        }
        Element::Array(items) => Element::Array(items.iter().map(|i| element(i, login)).collect()),
        Element::Primitive { content, is_string: true } if login.contains_match_in(kotlin::trim(content)) => {
            Element::string(WITHHELD)
        }
        other => other.clone(),
    }
}
