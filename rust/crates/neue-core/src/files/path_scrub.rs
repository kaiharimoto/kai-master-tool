//! `core/files/PathScrub.kt`: this computer's folders and the web's addresses taken out of text that is sent. Each folder gives
//! its placeholder in its place, the longest first, in any letter case and either way round of its separators; an address keeps
//! its site alone.
//!
//! Parity lane: `operator-files`.

use crate::ai::{distinct, distinct_by, text_of, units};
use crate::kotlin;
use crate::kotlin::regex::Regex;

/// `SEGMENTS`: a path of fewer parts says nothing of anyone, and is left.
pub const SEGMENTS: usize = 2;
const ADDRESS: &str = r#"(https?://[^/\s"'<>]+)/[^\s"'<>)\]]+"#;

/// `PathScrub`.
#[derive(Debug, Clone)]
pub struct PathScrub {
    forms: Vec<(String, String)>,
}

/// `forms(path)`: the ways a path is written: as given, with `/`, with `\`, and with `\` doubled as JSON writes it.
#[must_use]
pub fn forms(path: &str) -> Vec<String> {
    let p = kotlin::trim(path).trim_end_matches(['/', '\\']);
    if p.split(['/', '\\']).filter(|s| !s.is_empty()).count() < SEGMENTS {
        return Vec::new();
    }
    let back = p.replace('/', "\\");
    let doubled = back.replace('\\', "\\\\");
    distinct([p.to_string(), p.replace('\\', "/"), back, doubled])
}

/// `addresses(text)`: each web address cut to its site.
#[must_use]
pub fn addresses(text: &str) -> String {
    Regex::new(ADDRESS, false).replace_with(text, |m| format!("{}/…", m.group(1)))
}

impl PathScrub {
    /// `PathScrub(folders)`: each a path and its placeholder.
    #[must_use]
    pub fn new(folders: &[(String, String)]) -> Self {
        let all = folders.iter().flat_map(|(path, put)| forms(path).into_iter().map(move |f| (f, put.clone())));
        let mut forms = distinct_by(all, |(f, _)| kotlin::lowercase(f));
        forms.sort_by_key(|(f, _)| std::cmp::Reverse(kotlin::length(f)));
        Self { forms }
    }

    /// `scrub(text)`.
    #[must_use]
    pub fn scrub(&self, text: &str) -> String {
        let scrubbed = self.forms.iter().fold(text.to_string(), |t, (path, put)| replaced(&t, path, put));
        addresses(&scrubbed)
    }
}

/// `text.replace(old, new, ignoreCase = true)`: unit by unit, the first of two that overlap.
fn replaced(text: &str, old: &str, new: &str) -> String {
    let (all, old, new) = (units(text), units(old), units(new));
    let mut out: Vec<u16> = Vec::with_capacity(all.len());
    let mut i = 0;
    while i < all.len() {
        let here = all.get(i..i + old.len());
        if here.is_some_and(|run| run.iter().zip(&old).all(|(a, b)| kotlin::unit_equals_ignore_case(*a, *b))) {
            out.extend(&new);
            i += old.len();
        } else {
            out.push(all[i]);
            i += 1;
        }
    }
    text_of(&out)
}
