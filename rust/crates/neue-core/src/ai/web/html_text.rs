//! `core/ai/web/HtmlText.kt`: a web page as the words a person would read on it, with enough of its shape kept to follow it.
//! Kotlin counts in UTF-16 units, and finds a tag in the page's small letters by its place there: a letter that grows as it is
//! made small moves every place after it, which is kept.
//!
//! Parity lanes: `html-text` for the references, `web-text` for the page.

use std::sync::LazyLock;

use crate::ai::{text_of, units};
use crate::kotlin;
use crate::kotlin::regex::Regex;

/// The named references read, and what each is. `nbsp` is a plain space, as Kotlin writes it.
const NAMED: [(&str, &str); 24] = [
    ("amp", "&"),
    ("lt", "<"),
    ("gt", ">"),
    ("quot", "\""),
    ("apos", "'"),
    ("nbsp", " "),
    ("mdash", "\u{2014}"),
    ("ndash", "\u{2013}"),
    ("hellip", "\u{2026}"),
    ("rsquo", "\u{2019}"),
    ("lsquo", "\u{2018}"),
    ("rdquo", "\u{201d}"),
    ("ldquo", "\u{201c}"),
    ("copy", "\u{a9}"),
    ("reg", "\u{ae}"),
    ("trade", "\u{2122}"),
    ("bull", "\u{2022}"),
    ("middot", "\u{b7}"),
    ("times", "\u{d7}"),
    ("laquo", "\u{ab}"),
    ("raquo", "\u{bb}"),
    ("shy", ""),
    ("zwj", ""),
    ("zwnj", ""),
];

/// The farthest a reference's `;` may be from its `&`, in UTF-16 units.
const REACH: usize = 12;

fn named(reference: &str) -> Option<&'static str> {
    NAMED.iter().find(|(name, _)| *name == reference).map(|(_, text)| *text)
}

/// `HtmlText.decode`: the common named references and every numeric one, decimal or hexadecimal, decoded; an unknown
/// or broken reference left as written.
#[must_use]
pub fn decode(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(c) = rest.chars().next() {
        if c != '&' {
            out.push(c);
            rest = &rest[c.len_utf8()..];
            continue;
        }
        let after = &rest[1..];
        // No further than a reference reaches: looked for to the page's end at every `&`, a page of them never ends.
        let decoded = after.char_indices().take(REACH).find(|(_, c)| *c == ';').and_then(|(semi, _)| {
            let reference = &after[..semi];
            // Kotlin counts the distance in units, the `&` included.
            if 1 + kotlin::length(reference) > REACH {
                return None;
            }
            let text = match reference.strip_prefix('#') {
                Some(number) => numeric(number)?,
                // Lower case, Kotlin's full one, can only reach a name here from ASCII: the one other letter it
                // lowers to ASCII is the Kelvin sign, and no name has a k.
                None => named(reference).or_else(|| named(&reference.to_ascii_lowercase()))?.to_string(),
            };
            Some((text, semi))
        });
        if let Some((text, semi)) = decoded {
            out.push_str(&text);
            rest = &after[semi + 1..];
        } else {
            out.push('&');
            rest = after;
        }
    }
    out
}

/// A numeric reference's character, from what follows its `#`: decimal, or hexadecimal after an `x` or an `X`.
fn numeric(reference: &str) -> Option<String> {
    let code = match reference.strip_prefix('x').or_else(|| reference.strip_prefix('X')) {
        Some(hex) => kotlin::to_int_or_null_radix(hex, 16),
        None => kotlin::to_int_or_null(reference),
    }?;
    // Nothing at or below zero, past U+10FFFF or half of a pair: `char::from_u32` refuses the last two.
    let code = u32::try_from(code).ok().filter(|code| *code > 0)?;
    char::from_u32(code).map(String::from)
}

/// Elements whose content is never text.
const DROPPED: [&str; 8] = ["script", "style", "noscript", "svg", "template", "iframe", "object", "title"];
/// Elements that start and end a line.
const LINE: [&str; 19] = [
    "div",
    "section",
    "article",
    "header",
    "footer",
    "nav",
    "aside",
    "main",
    "figure",
    "figcaption",
    "form",
    "fieldset",
    "address",
    "dt",
    "dd",
    "caption",
    "center",
    "details",
    "summary",
];
/// Elements that stand apart with a blank line either side.
const BLOCK: [&str; 11] = ["p", "ul", "ol", "dl", "table", "blockquote", "pre", "hr", "h4", "h5", "h6"];
const BREAK: char = '\n';
const PARAGRAPH: char = '\u{1}';

static TITLE: LazyLock<Regex> = LazyLock::new(|| Regex::new("<title(\\s[^>]*)?>", false));
static SPACES: LazyLock<Regex> = LazyLock::new(|| Regex::new(" {2,}", false));

/// `HtmlText.text(html, maxChars)`: the page's words, its title first unless it says that itself near the top. Kotlin asks for
/// 12,000 characters where it says nothing else.
#[must_use]
pub fn text(html: &str, most: usize) -> String {
    let body = render(&clean(&units(html)));
    let full = match title(html) {
        Some(t) if !text_of(&units(&body)[..kotlin::length(&body).min(kotlin::length(&t) + 300)]).contains(&t) => {
            kotlin::trim(&format!("{t}\n\n{body}")).to_string()
        }
        _ => body,
    };
    truncate(&full, most)
}

/// `HtmlText.title(html)`: the page's title on one line; none when it has none.
#[must_use]
pub fn title(html: &str) -> Option<String> {
    let lower = kotlin::lowercase(html);
    let open = TITLE.find(&lower)?.end;
    let open = lower.char_indices().nth(open).map_or(lower.len(), |(at, _)| at);
    let close = lower[open..].find("</title")? + open;
    let place = |at: usize| kotlin::length(&lower[..at]);
    let said = collapse(&decode(&text_of(between(&units(html), place(open), place(close)))));
    let said = kotlin::trim(&said);
    (!said.is_empty()).then(|| said.to_string())
}

/// `HtmlText.truncate(text, maxChars)`: its head and a tail of about 15 %, and between them how much was cut.
#[must_use]
pub fn truncate(text: &str, most: usize) -> String {
    let u = units(text);
    if u.len() <= most {
        return text.to_string();
    }
    let tail = most * 15 / 100;
    let head = most.saturating_sub(48).saturating_sub(tail);
    let space = |i: &usize| kotlin::is_whitespace(u[*i]);
    let head = (head.saturating_sub(200).max(1)..=head).rev().find(|i| space(&(i - 1))).unwrap_or(head);
    let from = u.len() - tail;
    let from = (from..(from + 200).min(u.len())).find(space).unwrap_or(from);
    let (head, tail) = (text_of(&u[..head]), text_of(&u[from..]));
    let (head, tail) = (kotlin::trim_end(&head), kotlin::trim_start(&tail));
    let cut = u.len() - kotlin::length(head) - kotlin::length(tail);
    format!("{head}\n\n[\u{2026} {cut} characters cut \u{2026}]\n\n{tail}")
}

/// What stands from one place to another; as much of it as there is where the page's small letters are longer than it.
fn between(of: &[u16], from: usize, to: usize) -> &[u16] {
    let to = to.min(of.len());
    &of[from.min(to)..to]
}

fn find(of: &[u16], what: &[u16], from: usize) -> Option<usize> {
    of.get(from..)?.windows(what.len()).position(|w| w == what).map(|n| from + n)
}

fn small(of: &[u16]) -> Vec<u16> {
    units(&kotlin::lowercase(&text_of(of)))
}

/// Comments, the head, and what is never text, gone.
fn clean(html: &[u16]) -> Vec<u16> {
    let (open, close) = (units("<!--"), units("-->"));
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(a) = find(html, &open, i) {
        out.extend_from_slice(&html[i..a]);
        i = find(html, &close, a + open.len()).map_or(html.len(), |b| b + close.len());
    }
    out.extend_from_slice(&html[i..]);
    ["head"].iter().chain(&DROPPED).fold(out, |page, name| without(&page, name))
}

/// `dropElement(s, name)`: every element of that name gone; one never closed runs to the end.
fn without(page: &[u16], name: &str) -> Vec<u16> {
    let lower = small(page);
    let close = units(&format!("</{name}"));
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(a) = open_tag(&lower, name, i) {
        out.extend_from_slice(between(page, i, a));
        let Some(closed) = find(&lower, &close, a) else { return out };
        i = find(&lower, &[GREATER], closed).map_or(page.len(), |end| end + 1);
    }
    out.extend_from_slice(between(page, i, page.len()));
    out
}

const LESS: u16 = 0x3c;
const GREATER: u16 = 0x3e;
const SLASH: u16 = 0x2f;

/// Where `<name` begins as a whole tag's name, from `from`.
fn open_tag(lower: &[u16], name: &str, from: usize) -> Option<usize> {
    let open = units(&format!("<{name}"));
    let mut i = from;
    loop {
        let a = find(lower, &open, i)?;
        match lower.get(a + open.len()) {
            Some(u) if *u != GREATER && *u != SLASH && !kotlin::is_whitespace(*u) => i = a + 1,
            _ => return Some(a),
        }
    }
}

/// The scan: the words, and what the tags between them stand for.
fn render(html: &[u16]) -> String {
    let mut out = String::new();
    let mut i = 0;
    let mut cell = 0;
    while i < html.len() {
        let lt = find(html, &[LESS], i).unwrap_or(html.len());
        out += &collapse(&decode(&text_of(&html[i..lt])));
        if lt == html.len() {
            break;
        }
        let begins = |u: &u16| kotlin::is_letter_code_point(u32::from(*u)) || [SLASH, 0x21, 0x3f].contains(u);
        if !html.get(lt + 1).is_some_and(begins) {
            out.push('<');
            i = lt + 1;
            continue;
        }
        let gt = tag_end(html, lt);
        let tag = text_of(&html[lt + 1..gt]);
        let tag = kotlin::trim(&tag);
        i = (gt + 1).min(html.len());
        if tag.starts_with(['!', '?']) {
            continue;
        }
        let (closing, tag) = tag.strip_prefix('/').map_or((false, tag), |t| (true, t));
        let letters: Vec<u16> = units(tag).into_iter().take_while(|u| kotlin::is_letter_or_digit(*u)).collect();
        let name = kotlin::lowercase(&text_of(&letters));
        match name.as_str() {
            "br" => out.push(BREAK),
            "li" => out += if closing { "\n" } else { "\n- " },
            "h1" | "h2" | "h3" => {
                out.push(PARAGRAPH);
                if !closing {
                    out += ["# ", "## ", "### "][usize::from(name.as_bytes()[1] - b'1')];
                }
            }
            "tr" => {
                out.push(BREAK);
                cell = 0;
            }
            "td" | "th" => {
                if !closing {
                    if cell > 0 {
                        out += " | ";
                    }
                    cell += 1;
                }
            }
            name if BLOCK.contains(&name) => out.push(PARAGRAPH),
            name if LINE.contains(&name) => out.push(BREAK),
            _ => {}
        }
    }
    tidy(&out)
}

/// The `>` that closes the tag opened at `lt`, its quotes respected; the page's end when there is none.
fn tag_end(html: &[u16], lt: usize) -> usize {
    let mut quote = None;
    for (i, u) in html.iter().enumerate().skip(lt + 1) {
        if quote == Some(*u) {
            quote = None;
        } else if quote.is_none() && [0x22, 0x27].contains(u) {
            quote = Some(*u);
        } else if quote.is_none() && *u == GREATER {
            return i;
        }
    }
    html.len()
}

/// Whitespace in a page's source is one space: only its tags make lines.
fn collapse(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut spaced = false;
    for c in s.chars() {
        let space = kotlin::is_whitespace_char(c);
        if !space {
            out.push(c);
        } else if !spaced {
            out.push(' ');
        }
        spaced = space;
    }
    out
}

/// The scan as lines, the empty ones dropped, and a blank one only where a paragraph asked for it.
fn tidy(s: &str) -> String {
    let mut out = String::new();
    let mut apart = false;
    for piece in s.split_inclusive([BREAK, PARAGRAPH]) {
        let line = piece.trim_end_matches([BREAK, PARAGRAPH]);
        let line = SPACES.replace(kotlin::trim(line), " ");
        // A cell's mark left by an empty cell says nothing, nor does an empty item or heading.
        let line = line.strip_prefix("| ").unwrap_or(&line);
        let line = kotlin::trim(line.strip_suffix(" |").unwrap_or(line));
        if !line.is_empty() && line != "-" && !line.chars().all(|c| c == '#') {
            if !out.is_empty() {
                out += if apart { "\n\n" } else { "\n" };
            }
            out += line;
            apart = false;
        }
        apart |= piece.ends_with(PARAGRAPH);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `aPageOfSignsWithNoEndIsReadAtOnce`.
    #[test]
    fn a_page_of_signs_with_no_end_is_read_at_once() {
        let page = "&".repeat(1_000_000);
        let begun = std::time::Instant::now();
        assert_eq!(decode(&page), page);
        assert!(begun.elapsed().as_secs() < 10, "{:?}", begun.elapsed());
        assert_eq!(decode("&12345678901; &#000008212;"), "&12345678901; \u{2014}");
        assert_eq!(decode("&#00000008212;"), "&#00000008212;");
    }
}
