//! `core/ai/course/Chapters.kt`: a guide's chapters read off its contents page without asking a model ([`from_links`]),
//! and a chapter's kept text read a part at a time ([`part`], [`words`], `CourseText`).
//!
//! Parity lane: `course-guard`.

use std::sync::LazyLock;

use super::browse_guard;
use super::course::Chapter;
use super::{after, after_last, after_or_empty, before, no_www, starts_ignoring_case};
use crate::ai::{take, text_of, units};
use crate::kotlin::{self, regex::Regex};

/// `Chapters.MIN`: fewer such links are no contents page.
pub const MIN: usize = 2;
/// `Chapters.TITLE`: the longest a link's words may be and still be a title whole.
pub const TITLE: usize = 160;
/// `Chapters.TITLE_CUT`.
pub const TITLE_CUT: usize = 120;

struct Seen {
    at: usize,
    title: String,
    url: String,
}

/// `Chapters.fromLinks(links, start)`: the chapters the links (text and address, in page order) point to.
#[must_use]
pub fn from_links(links: &[(String, String)], start: &str) -> Vec<Chapter> {
    let base = normal(start);
    let start_host = browse_guard::host(start);
    let host = no_www(&start_host);
    let mut by_place: Vec<(String, Vec<Seen>)> = Vec::new();
    for (i, (text, href)) in links.iter().enumerate() {
        let Some(url) = absolute(href, start) else { continue };
        let n = normal(&url);
        let title = title(text);
        if kotlin::is_blank(host) || no_www(&browse_guard::host(&url)) != host {
            continue;
        }
        if n == base || !n.starts_with(&format!("{base}/")) {
            continue;
        }
        if NOT_CHAPTERS.contains(&kotlin::lowercase(after_last(&n, "/")).as_str()) || kotlin::is_blank(&title) {
            continue;
        }
        let seen = Seen { at: i, title, url: before(&url, "#").to_string() };
        match by_place.iter_mut().find(|(place, _)| *place == n) {
            Some((_, list)) => list.push(seen),
            None => by_place.push((n, vec![seen])),
        }
    }
    let mut found: Vec<Seen> = by_place
        .into_iter()
        .map(|(_, mut seen)| {
            let at = seen.iter().position(|s| !navigation(&s.title)).unwrap_or(0);
            seen.swap_remove(at)
        })
        .collect();
    found.sort_by_key(|s| s.at);
    if found.len() < MIN {
        return Vec::new();
    }
    (1..).zip(found).map(|(n, s)| Chapter::new(n, &s.title, &s.url)).collect()
}

/// `Chapters.title(text)`: a link's words as a title: whole when short, else its first line, cut at a word.
#[must_use]
pub fn title(text: &str) -> String {
    let lines = kotlin::lines(text);
    let joined = lines.iter().map(|l| kotlin::trim(l)).collect::<Vec<_>>().join(" ");
    let whole = kotlin::trim(&joined);
    if kotlin::length(whole) <= TITLE {
        return whole.to_string();
    }
    let first = lines.iter().map(|l| kotlin::trim(l)).find(|l| !l.is_empty()).unwrap_or("");
    if kotlin::length(first) <= TITLE_CUT {
        return first.to_string();
    }
    let space = units(first)[..=TITLE_CUT].iter().rposition(|u| *u == 0x20).filter(|at| *at > TITLE_CUT / 2);
    let cut = take(first, space.unwrap_or(TITLE_CUT));
    format!("{}\u{2026}", cut.trim_end_matches([' ', ',', ';', ':', '-', '\u{2014}', '\u{b7}']))
}

/// A guide's pages that are never chapters, by their last path segment.
const NOT_CHAPTERS: [&str; 13] = [
    "comments",
    "reviews",
    "discussion",
    "discussions",
    "community",
    "checkout",
    "purchase",
    "buy",
    "cart",
    "settings",
    "account",
    "logout",
    "login",
];

static NAVIGATION: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(?:continue|resume|start|begin|next|previous|prev|back|go\s+to|read\s+more|read|view|open|watch|up\s+next)\b",
        true,
    )
});

/// Whether a link's title is a way to move through the guide rather than a chapter's name.
fn navigation(title: &str) -> bool {
    let t = kotlin::trim(title).trim_start_matches(['\u{2190}', '\u{2039}', '\u{ab}', '<', ' ']);
    !units(t).into_iter().any(kotlin::is_letter_or_digit) || NAVIGATION.contains_match_in(t)
}

/// `Chapters.absolute(href, page)`: `href` made whole against the page; none for anything else.
#[must_use]
pub fn absolute(href: &str, page: &str) -> Option<String> {
    let h = kotlin::trim(href);
    if starts_ignoring_case(h, "https://") || starts_ignoring_case(h, "http://") {
        Some(h.to_string())
    } else if h.starts_with("//") {
        Some(format!("https:{h}"))
    } else if h.starts_with('/') {
        Some(format!("{}://{}{h}", before(page, "://"), before(after(page, "://"), "/")))
    } else if h.is_empty() || h.starts_with('#') || h.contains(':') {
        None
    } else {
        let bare = before(before(page, "?"), "#");
        let folder = bare.rfind('/').map_or(bare, |at| &bare[..at]);
        Some(format!("{folder}/{h}"))
    }
}

/// An address compared as a place: scheme, query and fragment aside, no trailing slash, lowercase host.
fn normal(url: &str) -> String {
    let rest = after(url, "://");
    let lower = kotlin::lowercase(before(rest, "/"));
    let host = no_www(&lower);
    let path = before(before(after_or_empty(rest, "/"), "?"), "#").trim_end_matches('/');
    if path.is_empty() { host.to_string() } else { format!("{host}/{path}") }
}

/// `CourseText.PART`.
pub const PART: i32 = 12_000;

/// `CourseText.part(text, from, count)`: `text` from UTF-16 unit `from`, at most `count` of them, with where it stands
/// and where the next part starts.
#[must_use]
pub fn part(text: &str, from: i32, count: i32) -> String {
    if text.is_empty() {
        return "(Nothing kept.)".to_string();
    }
    let all = units(text);
    let start = usize::try_from(from).unwrap_or(0).min(all.len());
    // It ends on a line break where one is near, so a part never splits a sentence it could keep whole.
    let mut end = (start + usize::try_from(count.clamp(500, 40_000)).unwrap_or(500)).min(all.len());
    if end < all.len() {
        let near = i64::try_from(start).unwrap_or(i64::MAX).saturating_add(i64::from(count / 2));
        if let Some(at) = all[..=end].iter().rposition(|u| *u == 0x0a)
            && i64::try_from(at).is_ok_and(|at| at > near)
        {
            end = at + 1;
        }
    }
    let tail =
        if end < all.len() { format!("\n\n(More: read again from {end}.)") } else { "\n\n(The end.)".to_string() };
    format!("Characters {start}\u{2013}{end} of {}.\n\n{}{tail}", all.len(), text_of(&all[start..end]))
}

/// `CourseText.words(text)`: the words in `text`: pieces between ASCII white space that hold a letter or a digit, and the words of a writing
/// that puts no space between them ([`word_ends`]).
#[must_use]
pub fn words(text: &str) -> usize {
    let mut count = 0;
    word_ends(
        &units(text),
        |u| matches!(u, 0x09..=0x0d | 0x20),
        |_| {
            count += 1;
            true
        },
    );
    count
}

/// How many letters make a word, about, in a writing that puts no space between words; none in one that does. Kotlin takes a page of
/// Japanese for a handful of words: too few to be a chapter, to be captions, or to be noted.
fn unspaced(unit: u16) -> Option<usize> {
    match unit {
        // Kana, the Chinese characters and the half-wide kana.
        0x3041..=0x309f | 0x30a1..=0x30fa | 0x30fc..=0x30ff | 0x31f0..=0x31ff | 0x3400..=0x4dbf | 0x4e00..=0x9fff => {
            Some(2)
        }
        0xf900..=0xfaff | 0xff66..=0xff9d => Some(2),
        // Thai, Lao, Burmese and Khmer.
        0x0e01..=0x0e4e | 0x0e81..=0x0ece | 0x1000..=0x109f | 0x1780..=0x17d3 => Some(4),
        _ => None,
    }
}

/// Whether `text` holds a letter of a writing that puts no space between words, where one letter may be a word.
pub(super) fn is_unspaced(text: &str) -> bool {
    text.encode_utf16().any(|unit| unspaced(unit).is_some())
}

/// Where each word of `text` ends, told to `each` until it says no: a piece between `white` space that holds a letter or a digit is one, and of
/// a writing without spaces every few letters are.
pub(super) fn word_ends(text: &[u16], white: impl Fn(u16) -> bool, mut each: impl FnMut(usize) -> bool) {
    // How many letters of a word have been seen, of one of so many.
    let (mut seen, mut of) = (0, 0);
    // A piece as it always was: whether it holds a letter, and none of it was told of.
    let mut plain = false;
    for (at, unit) in text.iter().copied().enumerate() {
        let of_these = unspaced(unit);
        // What came before is another writing's, or is over.
        if (white(unit) || of_these.is_some()) && std::mem::take(&mut plain) && !each(at) {
            return;
        }
        if seen > 0 && of_these != Some(of) {
            seen = 0;
            if !each(at) {
                return;
            }
        }
        if let Some(most) = of_these {
            (seen, of) = (seen + 1, most);
            if seen == most {
                seen = 0;
                if !each(at + 1) {
                    return;
                }
            }
        } else if !white(unit) && kotlin::is_letter_or_digit(unit) {
            plain = true;
        }
    }
    if plain || seen > 0 {
        each(text.len());
    }
}
