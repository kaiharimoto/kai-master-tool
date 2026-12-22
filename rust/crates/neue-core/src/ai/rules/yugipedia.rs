//! `core/ai/rules/Yugipedia.kt`: Yugipedia's `MediaWiki` API, for rulings and archetype pages: the addresses to ask and the
//! JSON they answer with, read. Rulings live on their own pages, `Card Rulings:<card name>`; an archetype's playing style
//! is one section of its page, asked for alone by its index. The text read is CC BY-SA 4.0: anything that quotes it
//! carries [`ATTRIBUTION`].
//!
//! Parity lanes: `ai-rules`, `banlist-store`.

use std::sync::LazyLock;

use crate::ai::web::html_text;
use crate::ai::web::search_results::Hit;
use crate::json::{self, Element, Object};
use crate::kotlin::{self, regex::Regex};

/// The API's address.
pub const API: &str = "https://yugipedia.com/api.php";

/// What goes beside anything quoted from Yugipedia.
pub const ATTRIBUTION: &str = "Source: Yugipedia (yugipedia.com), CC BY-SA 4.0.";

/// What a title keeps unescaped besides ASCII letters and digits.
const SAFE: &[u8] = b"-_.~:/()!,'*;@";

const HEX: &[u8; 16] = b"0123456789ABCDEF";

/// `title`: a page name as it goes in an address. Trimmed the JVM's way, spaces as underscores, and anything that
/// would end or bend the query, or is not ASCII, percent-encoded as UTF-8.
#[must_use]
pub fn title(page: &str) -> String {
    let mut out = String::new();
    for byte in crate::kotlin::trim(page).replace(' ', "_").bytes() {
        if byte.is_ascii_alphanumeric() || SAFE.contains(&byte) {
            out.push(char::from(byte));
        } else {
            out.push('%');
            out.push(char::from(HEX[usize::from(byte >> 4)]));
            out.push(char::from(HEX[usize::from(byte & 0xf)]));
        }
    }
    out
}

static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new("<[^>]+>", false));
static TAG_OR_NONE: LazyLock<Regex> = LazyLock::new(|| Regex::new("<[^>]*>", false));

/// `rulingsUrl(cardName)`.
#[must_use]
pub fn rulings_url(card_name: &str) -> String {
    parse_url(&format!("Card Rulings:{card_name}"), None)
}

/// `parseUrl(page, section)`: a page's wikitext, or one section of it.
#[must_use]
pub fn parse_url(page: &str, section: Option<i32>) -> String {
    let section = section.map(|s| format!("&section={s}")).unwrap_or_default();
    format!("{API}?action=parse&page={}&prop=wikitext{section}&format=json&formatversion=2&redirects=1", title(page))
}

/// `sectionsUrl(page)`: a page's headings.
#[must_use]
pub fn sections_url(page: &str) -> String {
    format!("{API}?action=parse&page={}&prop=sections&format=json&formatversion=2&redirects=1", title(page))
}

/// `searchUrl(query, limit)`: the wiki's own search.
#[must_use]
pub fn search_url(query: &str, limit: i32) -> String {
    let query = title(query).replace('_', "%20");
    format!("{API}?action=query&list=search&srsearch={query}&srlimit={limit}&format=json&formatversion=2")
}

/// `searchHits(json)`: a search answer's hits, the snippet as plain text.
#[must_use]
pub fn search_hits(json: &str) -> Vec<Hit> {
    let root = root(json);
    let query = root.as_ref().and_then(|r| r.get("query")).and_then(Element::as_object);
    let Some(Element::Array(hits)) = query.and_then(|q| q.get("search")) else { return Vec::new() };
    let hit = |e: &Element| {
        let o = e.as_object()?;
        let t = words(o.get("title"))?;
        let snippet = TAG.replace(words(o.get("snippet")).unwrap_or_default(), "");
        Some(Hit {
            title: t.to_string(),
            url: format!("https://yugipedia.com/wiki/{}", title(t)),
            snippet: html_text::decode(&snippet),
        })
    };
    hits.iter().filter_map(hit).collect()
}

/// `isError(json)`: whether an answer is the API's error, not a page. Anything that is not JSON is not a page either.
#[must_use]
pub fn is_error(json: &str) -> bool {
    root(json).is_none_or(|r| r.get("error").is_some())
}

/// `wikitextOf(json)`: the wikitext in a `parse` answer; none for an error or anything else.
#[must_use]
pub fn wikitext_of(json: &str) -> Option<String> {
    let root = root(json)?;
    match page(&root)?.get("wikitext")? {
        Element::Object(o) => words(o.get("*")),
        other => words(Some(other)),
    }
    .map(str::to_string)
}

/// `hasSections(json)`: whether `json` is a sections answer at all, its list empty or not.
#[must_use]
pub fn has_sections(json: &str) -> bool {
    let root = root(json);
    matches!(root.as_ref().and_then(page).and_then(|p| p.get("sections")), Some(Element::Array(_)))
}

/// `sectionIndex(json, wanted)`: the sections whose headings hold any of `wanted`, as the number [`parse_url`] takes and
/// their heading, in page order; with nothing wanted, every section.
#[must_use]
pub fn section_index(json: &str, wanted: &[String]) -> Vec<(i32, String)> {
    let root = root(json);
    let Some(Element::Array(sections)) = root.as_ref().and_then(page).and_then(|p| p.get("sections")) else {
        return Vec::new();
    };
    let one = |e: &Element| {
        let s = e.as_object()?;
        // A transcluded section's index is "T-1": not one this page can fetch.
        let index = kotlin::to_int_or_null(words(s.get("index"))?)?;
        let line = html_text::decode(&TAG_OR_NONE.replace(words(s.get("line"))?, ""));
        let line = kotlin::trim(&line);
        let held = wanted.is_empty() || wanted.iter().any(|w| kotlin::contains_ignore_case(line, kotlin::trim(w)));
        held.then(|| (index, line.to_string()))
    };
    sections.iter().filter_map(one).collect()
}

fn root(json: &str) -> Option<Object> {
    match json::parse_strict(json) {
        Ok(Element::Object(o)) => Some(o),
        _ => None,
    }
}

/// The `parse` object of an answer that is no error.
fn page(root: &Object) -> Option<&Object> {
    if root.get("error").is_some() { None } else { root.get("parse").and_then(Element::as_object) }
}

/// `(e as? JsonPrimitive)?.contentOrNull`.
fn words(e: Option<&Element>) -> Option<&str> {
    e.filter(|e| **e != Element::Null).and_then(Element::content)
}
