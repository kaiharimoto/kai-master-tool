//! `core/ai/web/SearchResults.kt`: web search results read out of `DuckDuckGo`'s plain HTML page.
//!
//! Parity lane: `web-search`.

use std::sync::LazyLock;

use super::html_text;
use crate::kotlin;
use crate::kotlin::regex::Regex;

/// `SearchResults.Hit`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hit {
    /// `title`.
    pub title: String,
    /// `url`.
    pub url: String,
    /// `snippet`, as plain text.
    pub snippet: String,
}

/// An `<a …>…</a>`: where it stands, its tag and what it holds.
struct Anchor<'a> {
    start: usize,
    end: usize,
    tag: &'a str,
    inner: &'a str,
}

/// `SearchResults.duckDuckGo(html, limit)`: the page's results in order, each address once, its advertisements left out.
#[must_use]
pub fn duck_duck_go(html: &str, limit: usize) -> Vec<Hit> {
    let anchors = results(html);
    let mut hits: Vec<Hit> = Vec::new();
    let mut from = 0;
    for (n, anchor) in anchors.iter().enumerate() {
        if hits.len() >= limit {
            break;
        }
        let before = &html[from..anchor.start];
        from = anchor.end;
        let Some(href) = attribute(&HREF, anchor.tag) else { continue };
        if before.contains("result--ad") || href.contains("/y.js?") || href.contains("ad_domain=") {
            continue;
        }
        let Some(url) = resolve(&href) else { continue };
        let title = inline(anchor.inner);
        if title.is_empty() || hits.iter().any(|h| h.url == url) {
            continue;
        }
        let end = anchors.get(n + 1).map_or(html.len(), |a| a.start);
        hits.push(Hit { title, url, snippet: snippet(&html[anchor.end..end]) });
    }
    hits
}

/// `SearchResults.blocked(html)`: whether the page is `DuckDuckGo`'s challenge to a bot, not its results.
#[must_use]
pub fn blocked(html: &str) -> bool {
    html.contains("anomaly-modal") || html.contains("anomaly.js")
}

/// `SearchResults.resolve(href)`: the address a result's link stands for; none for one that is no web address.
#[must_use]
pub fn resolve(href: &str) -> Option<String> {
    let decoded = html_text::decode(href);
    let h = kotlin::trim(&decoded);
    if h.contains("duckduckgo.com/l/") || h.starts_with("/l/") {
        let query = h.split_once('?').map_or("", |(_, q)| q);
        if let Some(at) = query.split('&').find_map(|p| p.strip_prefix("uddg=")) {
            return Some(percent_decode(at));
        }
    }
    if h.starts_with("//") {
        return Some(format!("https:{h}"));
    }
    (h.starts_with("http://") || h.starts_with("https://")).then(|| h.to_string())
}

/// `SearchResults.percentDecode(s)`: `%XX` as UTF-8's bytes, `+` left alone and a broken escape kept as written. Kotlin goes
/// a character at a time once there is an escape, so each half of a pair becomes `?`.
#[must_use]
pub fn percent_decode(s: &str) -> String {
    if !s.contains('%') {
        return s.to_string();
    }
    let hex =
        |at: usize| s.as_bytes().get(at).and_then(|b| char::from(*b).to_digit(16)).and_then(|d| u8::try_from(d).ok());
    let mut bytes = Vec::with_capacity(s.len());
    let mut skip = 0;
    for (i, c) in s.char_indices() {
        if skip > 0 {
            skip -= 1;
            continue;
        }
        if c == '%'
            && let (Some(high), Some(low)) = (hex(i + 1), hex(i + 2))
        {
            bytes.push(high << 4 | low);
            skip = 2;
        } else if u16::try_from(u32::from(c)).is_err() {
            bytes.extend_from_slice(b"??");
        } else {
            bytes.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes());
        }
    }
    kotlin::decode_to_string(&bytes)
}

/// Every link with the results' class, in the page's order.
fn results(html: &str) -> Vec<Anchor<'_>> {
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(a) = html[i..].find("<a").map(|n| i + n) {
        let Some(gt) = html[a..].find('>').map(|n| a + n) else { break };
        let tag = &html[a..=gt];
        if html[a + 2..].chars().next().is_some_and(kotlin::is_whitespace_char) && has_class(tag, "result__a") {
            let close = html[gt..].find("</a>").map_or(html.len(), |n| gt + n);
            out.push(Anchor { start: a, end: (close + 4).min(html.len()), tag, inner: &html[gt + 1..close] });
            i = close;
        } else {
            i = gt + 1;
        }
    }
    out
}

/// The first element with the snippets' class, as text; empty when there is none.
fn snippet(segment: &str) -> String {
    let mut i = 0;
    while let Some(lt) = segment[i..].find('<').map(|n| i + n) {
        let Some(gt) = segment[lt..].find('>').map(|n| lt + n) else { break };
        let tag = &segment[lt..=gt];
        if has_class(tag, "result__snippet") {
            let letter = |c: &char| u16::try_from(u32::from(*c)).is_ok_and(kotlin::is_letter_or_digit);
            let name: String = tag[1..].chars().take_while(letter).collect();
            let end = format!("</{}", kotlin::lowercase(&name));
            let close = segment[gt..].find(&end).map_or(segment.len(), |n| gt + n);
            return inline(&segment[gt + 1..close]);
        }
        i = gt + 1;
    }
    String::new()
}

fn has_class(tag: &str, class: &str) -> bool {
    attribute(&CLASS, tag).is_some_and(|all| all.split([' ', '\t', '\n']).any(|c| c == class))
}

fn attribute_of(name: &str) -> Regex {
    Regex::new(&format!("\\s{name}\\s*=\\s*(\"([^\"]*)\"|'([^']*)'|([^\\s>]+))"), true)
}

static HREF: LazyLock<Regex> = LazyLock::new(|| attribute_of("href"));
static CLASS: LazyLock<Regex> = LazyLock::new(|| attribute_of("class"));
static TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new("<[^>]*>", false));
static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new("\\s+", false));

/// An attribute's value, however it is quoted.
fn attribute(pattern: &Regex, tag: &str) -> Option<String> {
    let m = pattern.find(tag)?;
    let said = [2, 3].map(|n| m.group(n)).into_iter().find(|v| !v.is_empty()).unwrap_or(m.group(4));
    Some(said.to_string())
}

/// What a piece of the page says in one line, its marks dropped.
fn inline(html: &str) -> String {
    let said = html_text::decode(&TAG.replace(html, ""));
    kotlin::trim(&SPACES.replace(&said, " ")).to_string()
}
