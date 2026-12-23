//! `core/ai/web/HtmlText.kt`, `decode`: the character references in text read off a page.
//!
//! The rest of `HtmlText` (a page's words, links and tables) is Ai's web reading and comes with it (R6); the banlists
//! need only this, for the names and dates on Yugipedia's list pages.

use crate::kotlin;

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
        // No farther than a reference is long: a letter is one unit or two.
        let semi = after.char_indices().take(REACH).find(|(_, c)| *c == ';');
        let decoded = semi.and_then(|(semi, _)| {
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
