//! `core/remote/YgoProDeckDecks.kt`: tournament decklists off YGOPRODeck's curated meta decks. Reading an answer
//! ([`parse`]) is apart from asking for it (`neue_pages::tournaments`), as Kotlin's is. The players' pages and one deck by its number are
//! [`player_pages`](super::player_pages)'s.
//!
//! Kotlin's date patterns ignore case the Unicode way, so a long s stands for an s there and not here; no page writes one.
//!
//! Parity lane: `field-lists`.

use crate::everywhere::ln;
use crate::json::{self, Element, Object};
use crate::kotlin;
use crate::model::card::CardId;
use crate::model::deck::Deck;
use crate::prep::dates;

/// `DeckFormat`: which game a tournament list is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeckFormat {
    /// The TCG.
    Tcg,
    /// The OCG.
    Ocg,
    /// Genesys, a points format.
    Genesys,
}

impl DeckFormat {
    /// `DeckFormat.entries`.
    pub const ENTRIES: [Self; 3] = [Self::Tcg, Self::Ocg, Self::Genesys];

    /// Its Kotlin name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Tcg => "TCG",
            Self::Ocg => "OCG",
            Self::Genesys => "GENESYS",
        }
    }
}

/// `TournamentDeck`: one list, what was played, where, how it placed and when.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TournamentDeck {
    /// `number`.
    pub number: i32,
    /// `name`.
    pub name: String,
    /// `event`.
    pub event: String,
    /// `placement`.
    pub placement: String,
    /// `players`.
    pub players: Option<i32>,
    /// `pilot`.
    pub pilot: Option<String>,
    /// `format`.
    pub format: DeckFormat,
    /// `daysAgo`.
    pub days_ago: i32,
    /// `tier`.
    pub tier: i32,
    /// `deck`.
    pub deck: Deck,
    /// `url`.
    pub url: String,
    /// `date`: the event's, as the site writes it.
    pub date: Option<String>,
    /// `day`: the same as `yyyy-MM-dd`, when it reads.
    pub day: Option<String>,
}

impl TournamentDeck {
    /// `weight`: how much the result says, a win at a big event more than a top 8 at a small one.
    #[must_use]
    pub fn weight(&self) -> f64 {
        placement_weight(&self.placement) * size_weight(self.players)
    }
}

/// `YgoProDeckDecks.DAY_MS`.
pub const DAY_MS: i64 = 24 * 60 * 60 * 1000;

/// `TournamentDecks.parse`: a page of lists. Anything but a JSON list is an error in words, never "no lists".
///
/// # Errors
///
/// The answer is no list, with the start of what came instead.
pub fn parse(body: &str, tier: i32) -> Result<Vec<TournamentDeck>, String> {
    let Ok(Element::Array(root)) = json::parse(body) else { return Err(unknown_shape(body)) };
    Ok(root.iter().filter_map(Element::as_object).filter_map(|o| read(o, tier)).collect())
}

fn space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r')
}

/// Every run of `\s` one space.
fn spaced(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut run = false;
    for c in text.chars() {
        if !space(c) {
            out.push(c);
        } else if !run {
            out.push(' ');
        }
        run = space(c);
    }
    out
}

/// `TournamentDecks.unknownShape`.
fn unknown_shape(body: &str) -> String {
    let words = spaced(kotlin::trim(body));
    let units: Vec<u16> = words.encode_utf16().take(200).collect();
    let start = String::from_utf16_lossy(&units);
    let start = if start.is_empty() { "(an empty answer)" } else { &start };
    format!("YGOPRODeck answered in a shape the app doesn't know: {start}")
}

/// `contentOrNull`: none for null.
fn content(element: &Element) -> Option<&str> {
    match element {
        Element::Null => None,
        other => other.content(),
    }
}

fn text<'a>(o: &'a Object, key: &str) -> Option<&'a str> {
    content(o.get(key)?).filter(|t| !kotlin::is_blank(t) && *t != "null")
}

fn whole(o: &Object, key: &str) -> Option<i32> {
    let element = o.get(key)?;
    element.int_or_null().or_else(|| kotlin::to_int_or_null(kotlin::trim(content(element)?)))
}

fn ids(raw: Option<&str>) -> Vec<CardId> {
    let Some(Ok(Element::Array(list))) = raw.map(json::parse) else { return Vec::new() };
    list.iter().filter_map(content).filter_map(|t| kotlin::to_int_or_null(kotlin::trim(t))).map(CardId).collect()
}

fn read(o: &Object, tier: i32) -> Option<TournamentDeck> {
    let number = whole(o, "deckNum")?;
    let main = ids(text(o, "main_deck"));
    if main.is_empty() {
        return None;
    }
    let format = text(o, "format").unwrap_or_default();
    let format = if kotlin::contains_ignore_case(format, "genesys") {
        DeckFormat::Genesys
    } else if kotlin::contains_ignore_case(format, "ocg") {
        DeckFormat::Ocg
    } else {
        DeckFormat::Tcg
    };
    let trimmed = |key: &str| text(o, key).map(|t| kotlin::trim(t).to_string());
    let excerpt = || text(o, "deck_excerpt").map(|t| kotlin::trim(t.split_once('/').map_or(t, |(_, a)| a)).to_string());
    let date = event_date(text(o, "deck_description"));
    Some(TournamentDeck {
        number,
        name: trimmed("deck_name").unwrap_or_else(|| format!("Deck {number}")),
        event: trimmed("tournamentName").or_else(excerpt).unwrap_or_else(|| "an event".to_string()),
        placement: text(o, "tournamentPlacement").unwrap_or("Top").to_string(),
        players: whole(o, "tournamentPlayerCount"),
        pilot: trimmed("tournamentPlayerName"),
        format,
        days_ago: days_ago(text(o, "submit_date")),
        tier,
        deck: Deck { main, extra: ids(text(o, "extra_deck")), side: ids(text(o, "side_deck")) },
        url: format!(
            "https://ygoprodeck.com/deck/{}",
            text(o, "pretty_url").map_or_else(|| number.to_string(), str::to_string)
        ),
        day: event_day(date.as_deref()),
        date,
    })
}

/// Where `word` stands in `text` from `from` on, ASCII's case ignored.
fn found(text: &str, word: &str, from: usize) -> Option<usize> {
    let (text, word) = (text.as_bytes(), word.as_bytes());
    (from..=text.len().checked_sub(word.len())?).find(|at| text[*at..*at + word.len()].eq_ignore_ascii_case(word))
}

/// `PlayerPages.text`: words out of a bit of HTML, tags gone, references decoded, runs of space one.
pub(super) fn plain(html: &str) -> String {
    let mut bare = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(c) = rest.chars().next() {
        // `<[^>]+>`: a tag with something in it.
        let tag = rest.strip_prefix('<').and_then(|inside| inside.find('>')).filter(|end| *end > 0);
        if let Some(end) = tag {
            bare.push(' ');
            rest = &rest[end + 2..];
        } else {
            bare.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    kotlin::trim(&spaced(&entities(&bare))).to_string()
}

/// The named references these pages use, and what each is.
const NAMED: [(&str, &str); 13] = [
    ("amp", "&"),
    ("lt", "<"),
    ("gt", ">"),
    ("quot", "\""),
    ("apos", "'"),
    ("nbsp", " "),
    ("ndash", "\u{2013}"),
    ("mdash", "\u{2014}"),
    ("rsquo", "\u{2019}"),
    ("lsquo", "\u{2018}"),
    ("ldquo", "\u{201c}"),
    ("rdquo", "\u{201d}"),
    ("hellip", "\u{2026}"),
];

/// `PlayerPages.entities`: those, and any numeric one; anything else as it was written.
pub(super) fn entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(c) = rest.chars().next() {
        let reference = rest.strip_prefix('&').and_then(|after| after.find(';').map(|end| &after[..end]));
        let decoded = reference.and_then(|r| {
            let point = |digits: &str, radix: u32| {
                let fits = !digits.is_empty() && digits.chars().all(|c| c.is_digit(radix));
                let code = fits.then(|| i32::from_str_radix(digits, radix).ok()).flatten()?;
                char::from_u32(u32::try_from(code).ok()?)
            };
            match r.strip_prefix('#') {
                // Kotlin's pattern takes a small x alone.
                Some(n) => match n.strip_prefix('x') {
                    Some(hex) => point(hex, 16),
                    None => point(n, 10),
                }
                .map(String::from),
                None => NAMED.iter().find(|(name, _)| *name == r).map(|(_, words)| (*words).to_string()),
            }
        });
        if let (Some(words), Some(r)) = (decoded, reference) {
            out.push_str(&words);
            rest = &rest[r.len() + 2..];
        } else {
            out.push(c);
            rest = &rest[c.len_utf8()..];
        }
    }
    out
}

/// `TournamentDecks.eventDate`: the event's date as the list's description writes it, "…Regional – September 27th 2026" in
/// its paragraph; none when it has none.
#[must_use]
pub fn event_date(description: Option<&str>) -> Option<String> {
    let html = description?;
    let mut from = 0;
    let line = loop {
        let open = found(html, "<p>", from)?;
        let inside = &html[open + 3..];
        let inside = inside.trim_start_matches(space);
        if inside.get(..11).is_some_and(|w| w.eq_ignore_ascii_case("Tournament:")) {
            let rest = inside[11..].trim_start_matches(space);
            break &rest[..found(rest, "</p>", 0)?];
        }
        from = open + 1;
    };
    let words = plain(line);
    let (_, date) = words.rsplit_once(" \u{2013} ")?;
    let date = kotlin::trim(date);
    (!kotlin::is_blank(date) && event_day(Some(date)).is_some()).then(|| date.to_string())
}

const MONTHS: [&str; 12] = ["jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec"];

fn word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// A month's name at the start of `s`, whole or cut short, and its dot: its number, and the rest.
fn month(s: &str) -> Option<(usize, &str)> {
    let head = s.get(..3)?;
    let at = MONTHS.iter().position(|m| m.eq_ignore_ascii_case(head))?;
    let rest = s[3..].trim_start_matches(|c: char| c.is_ascii_alphabetic());
    Some((at + 1, rest.strip_prefix('.').unwrap_or(rest)))
}

/// `(\d{1,2})(?:st|nd|rd|th)?` at the start of `s`.
fn day(s: &str) -> Option<(&str, &str)> {
    let digits = s.bytes().take(2).take_while(u8::is_ascii_digit).count();
    let (day, rest) = s.split_at_checked(digits).filter(|(day, _)| !day.is_empty())?;
    let suffix = rest.get(..2).is_some_and(|e| ["st", "nd", "rd", "th"].iter().any(|w| w.eq_ignore_ascii_case(e)));
    Some((day, if suffix { &rest[2..] } else { rest }))
}

/// `\s+` at the start of `s`.
fn gap(s: &str) -> Option<&str> {
    let rest = s.trim_start_matches(space);
    (rest.len() < s.len()).then_some(rest)
}

/// `,?\s+(\d{4})\b` at the start of `s`.
fn year(s: &str) -> Option<&str> {
    let rest = gap(s.strip_prefix(',').unwrap_or(s))?;
    let year = rest.get(..4).filter(|y| y.bytes().all(|b| b.is_ascii_digit()))?;
    (!rest[4..].starts_with(word_char)).then_some(year)
}

/// `TournamentDecks.eventDay`: "September 27th 2026", "Sept. 27, 2026" or "27 September 2026" as `2026-09-27`; none for
/// anything else, or a day that does not exist.
#[must_use]
pub fn event_day(text: Option<&str>) -> Option<String> {
    let text = text.filter(|t| !kotlin::is_blank(t))?;
    let starts = || {
        let mut before = None;
        text.char_indices().filter_map(move |(i, c)| {
            let bound = !before.replace(c).is_some_and(word_char);
            (bound && word_char(c)).then(|| &text[i..])
        })
    };
    let month_first = |s| {
        let (m, rest) = month(s)?;
        let (d, rest) = day(gap(rest)?)?;
        Some((year(rest)?, m, d))
    };
    let day_first = |s| {
        let (d, rest) = day(s)?;
        let (m, rest) = month(gap(rest)?)?;
        Some((year(rest)?, m, d))
    };
    let (y, m, d) = starts().find_map(month_first).or_else(|| starts().find_map(day_first))?;
    dates::parse_day(&format!("{y}-{m}-{d}"))
}

/// `TournamentDecks.daysAgo`: "3 days ago", "1 week ago", "2 months ago" as whole days; unknown is old.
#[must_use]
pub fn days_ago(text: Option<&str>) -> i32 {
    const OLD: i32 = 999;
    let Some(text) = text else { return OLD };
    let lower = kotlin::lowercase(text);
    let t = kotlin::trim(&lower);
    let says = |word: &str| t.contains(word);
    if ["today", "hour", "minute", "second", "just now"].into_iter().any(says) {
        return 0;
    }
    if says("yesterday") {
        return 1;
    }
    let from = t.find(|c: char| c.is_ascii_digit());
    let digits = from.map(|at| {
        let rest = &t[at..];
        &rest[..rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len())]
    });
    let n = match digits.and_then(kotlin::to_int_or_null) {
        Some(n) => n,
        None if t.starts_with("a ") || t.starts_with("an ") => 1,
        None => return OLD,
    };
    [("day", 1), ("week", 7), ("month", 30), ("year", 365)]
        .into_iter()
        .find(|(word, _)| says(word))
        .map_or(OLD, |(_, days)| n.wrapping_mul(days))
}

/// `TournamentDecks.placementWeight`: how much a placement says, from a win down.
#[must_use]
pub fn placement_weight(placement: &str) -> f64 {
    let p = kotlin::lowercase(placement);
    // Whole words: "21st" is no win and "Top 48" no Top 4.
    let has = |word: &str| {
        p.match_indices(word)
            .any(|(at, _)| !p[..at].ends_with(word_char) && !p[at + word.len()..].starts_with(word_char))
    };
    if has("winner") || has("1st") || p == "first" {
        1.0
    } else if has("runner") || p.contains("runner-up") || has("2nd") || has("finalist") {
        0.85
    } else if has("top 4") || has("3rd") || has("4th") {
        0.7
    } else if has("top 8") {
        0.55
    } else if has("top 16") {
        0.45
    } else if has("top 32") {
        0.38
    } else {
        0.3
    }
}

/// `TournamentDecks.sizeWeight`: how much an event's size says; 64 players is 1.
#[must_use]
pub fn size_weight(players: Option<i32>) -> f64 {
    let n = players.unwrap_or(32).max(4);
    (ln(f64::from(n)) / ln(64.0)).clamp(0.4, 1.8)
}
