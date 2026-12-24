//! `core/remote/YgoProDeckPlayers.kt`: YGOPRODeck's tournament pages by player, and a deck's own page, read off their HTML:
//! leniently, but never by guessing that there is nobody. A page that says there is nothing is an answer; a real page with none
//! of what the app reads on it is [`Unread::Layout`], or a new design of the site's would read as "no such player" for ever.
//!
//! Parity lane: `player-pages`.

use std::sync::LazyLock;

use super::tournament_decks::{DeckFormat, TournamentDeck, entities, event_day, plain};
use crate::kotlin;
use crate::kotlin::regex::{Found, Regex};
use crate::model::card::CardId;
use crate::model::deck::Deck;

/// `TournamentPlayer`: a player the site has results for, as its player search lists them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TournamentPlayer {
    /// `name`.
    pub name: String,
    /// `country`.
    pub country: Option<String>,
    /// `lastSeen`: when they last placed, as the site writes it.
    pub last_seen: String,
    /// `path`: their page's.
    pub path: String,
}

/// `PlayerResult`: when, how it placed, where, what they played, and the list's number when it was published.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerResult {
    /// `date`.
    pub date: String,
    /// `placement`.
    pub placement: String,
    /// `event`.
    pub event: String,
    /// `archetypes`.
    pub archetypes: Vec<String>,
    /// `deckNumber`.
    pub deck_number: Option<i32>,
    /// `url`.
    pub url: String,
}

/// `PlayerCareer`: a player's page, every result newest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerCareer {
    /// `name`.
    pub name: String,
    /// `country`.
    pub country: Option<String>,
    /// `tally`: the site's own count of their tops.
    pub tally: Vec<String>,
    /// `results`.
    pub results: Vec<PlayerResult>,
}

/// Why a page was not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Unread {
    /// `LayoutChanged`: a page the app reached and can no longer read, by its name.
    Layout(&'static str),
    /// A card's code past an `Int`, where Kotlin's `toInt` throws.
    Number(String),
}

impl Unread {
    /// The exception's message.
    #[must_use]
    pub fn message(&self) -> String {
        match self {
            Self::Layout(page) => format!(
                "YGOPRODeck's {page} page has changed its layout, so the app could not read what is on it. That is not the same as finding nothing; the app needs an update to read the new page."
            ),
            Self::Number(digits) => format!("For input string: \"{digits}\""),
        }
    }
}

macro_rules! pattern {
    ($name:ident, $pattern:expr) => {
        static $name: LazyLock<Regex> = LazyLock::new(|| Regex::new($pattern, false));
    };
}

// `DOT_MATCHES_ALL` is written `[\s\S]`.
pattern!(ROW, r#"<a\s+class="tournament_table_row[^"]*"[^>]*?href="([^"]*)"[^>]*>([\s\S]*?)</a>"#);
pattern!(HEADING, r"<h1[^>]*>([\s\S]*?)</h1>");
pattern!(NO_MATCHES, r"players matching\b[\s\S]*?</p>\s*No results");
pattern!(CELL, r#"<span class="as-tablecell"[^>]*role="gridcell"[^>]*>"#);
pattern!(FLAG, r#"<span class="country-flag[^"]*"\s+title="([^"]*)""#);
pattern!(BADGE, r#"<span class="badge[^"]*">(?:<img[^>]*>)?([^<]*)</span>"#);
pattern!(ALSO, r#"<img class="archetype-tournament-img"[^>]*title="([^"]*)""#);
pattern!(DECK_NUMBER, r"/deck/(?:[^/?#]*-)?(\d+)/?$");
pattern!(TALLY, r"<abbr[^>]*>([\s\S]*?)</abbr>\s*events:</b>\s*([^<]*)");
pattern!(DECK_NAME, r#"var deckname\s*=\s*"((?:[^"\\]|\\.)*)""#);
pattern!(PAGE, r#"<meta property="og:url" content="([^"]*)""#);
pattern!(DIGITS, r"\d+");
pattern!(ESCAPE, r"\\(u[0-9a-fA-F]{4}|.)");
pattern!(SPACES, r"\s+");

/// `noMatches(html)`: the player search's own words for nobody.
#[must_use]
pub fn no_matches(html: &str) -> bool {
    html.contains("players matching") && NO_MATCHES.contains_match_in(html)
}

/// `notFound(html, final)`: the site's page for an address with nothing behind it, where the request landed or by its heading.
#[must_use]
pub fn not_found(html: &str, landed: &str) -> bool {
    landed.contains("/not-found")
        || HEADING.find(html).is_some_and(|h| kotlin::equals_ignore_case(&plain(h.group(1)), "Not Found"))
}

/// `readCareer(html, final)`: none only when the site says that there is no such player.
///
/// # Errors
///
/// A page that is no longer read.
pub fn read_career(html: &str, landed: &str) -> Result<Option<PlayerCareer>, Unread> {
    if not_found(html, landed) {
        return Ok(None);
    }
    let career = career(html).ok_or(Unread::Layout("player"))?;
    let rows = html.contains(r#"class="tournament_table_row""#);
    if career.results.is_empty() && (rows || !html.contains("tournament_table_header")) {
        return Err(Unread::Layout("player"));
    }
    Ok(Some(career))
}

/// `readDeck(html, final, number)`: none only when the site has no such deck, or one with nothing in it.
///
/// # Errors
///
/// A page that is no longer read, or a code that is no card's.
pub fn read_deck(html: &str, landed: &str, number: i32) -> Result<Option<TournamentDeck>, Unread> {
    if not_found(html, landed) {
        return Ok(None);
    }
    match deck_page(html, number)? {
        None if !html.contains("var maindeckjs") => Err(Unread::Layout("deck")),
        read => Ok(read),
    }
}

/// The cells of one row, as they are written.
fn cells(body: &str) -> Vec<String> {
    let letters: Vec<char> = body.chars().collect();
    let starts = CELL.find_all(body);
    let end = |i: usize| starts.get(i + 1).map_or(letters.len(), |next| next.start);
    starts.iter().enumerate().map(|(i, cell)| letters[cell.end..end(i)].iter().collect()).collect()
}

fn country(flag: Option<&Found>) -> Option<String> {
    let named = flag.map(|f| f.group(1).to_string());
    named.filter(|c| !kotlin::contains_ignore_case(c, "unknown"))
}

/// `dropFlag(s)`: the flag is an emoji before the name; the name is what follows it.
fn drop_flag(s: &str) -> String {
    let units: Vec<u16> = s.encode_utf16().collect();
    let from = units.iter().position(|u| kotlin::is_letter_or_digit(*u)).unwrap_or(units.len());
    kotlin::trim(&String::from_utf16_lossy(&units[from..])).to_string()
}

/// `search(html)`: the player search's answer, each player once a nationality.
#[must_use]
pub fn search(html: &str) -> Vec<TournamentPlayer> {
    let one = |m: &Found| {
        let (path, body) = (m.group(1), m.group(2));
        if !path.contains("/by-player/") {
            return None;
        }
        let cells = cells(body);
        Some(TournamentPlayer {
            name: drop_flag(&plain(cells.first()?)),
            country: country(FLAG.find(body).as_ref()),
            last_seen: cells.get(1).map(|c| plain(c)).unwrap_or_default(),
            path: path.to_string(),
        })
    };
    ROW.find_all(html).iter().filter_map(one).collect()
}

/// `career(html)`: a player's page; none when it has no heading at all.
#[must_use]
pub fn career(html: &str) -> Option<PlayerCareer> {
    let title = plain(HEADING.find(html)?.group(1));
    let without = |text: &str, end: &str| text.strip_suffix(end).unwrap_or(text).to_string();
    let name = without(kotlin::trim(&without(&title, "Tournament Results")), "'s");
    let name = kotlin::trim(&without(&name, "\u{2019}s")).to_string();
    let from = html.find("Nationality:");
    let flag = from.and_then(|at| FLAG.find(&html[at..]));
    let tally = TALLY.find_all(html);
    let tally = tally.iter().map(|t| format!("{} events: {}", plain(t.group(1)), plain(t.group(2)))).collect();
    let results = ROW.find_all(html);
    let results = results.iter().filter_map(|m| result(m.group(1), m.group(2))).collect();
    Some(PlayerCareer { name, country: country(flag.as_ref()), tally, results })
}

fn result(href: &str, body: &str) -> Option<PlayerResult> {
    let cells: Vec<String> = cells(body).iter().map(|c| plain(c)).collect();
    let [date, placement, event, ..] = cells.as_slice() else { return None };
    let badges = BADGE.find_all(body).iter().map(|m| plain(m.group(1))).collect::<Vec<_>>();
    let also = ALSO.find_all(body).iter().map(|m| entities(m.group(1))).collect::<Vec<_>>();
    let mut archetypes: Vec<String> = Vec::new();
    for name in badges.into_iter().chain(also) {
        if !kotlin::is_blank(&name) && !archetypes.contains(&name) {
            archetypes.push(name);
        }
    }
    Some(PlayerResult {
        date: date.clone(),
        placement: placement.clone(),
        event: event.clone(),
        archetypes,
        deck_number: DECK_NUMBER.find(href).and_then(|m| kotlin::to_int_or_null(m.group(1))),
        url: absolute(href),
    })
}

/// The codes under a name in the page's script.
fn codes(html: &str, name: &str) -> Result<Vec<CardId>, Unread> {
    let found = Regex::new(&format!(r"var {name}\s*=\s*'([^']*)'"), false).find(html);
    let digits = found.map(|m| DIGITS.find_all(m.group(1))).unwrap_or_default();
    let code =
        |m: &Found| kotlin::to_int_or_null(m.value()).map(CardId).ok_or_else(|| Unread::Number(m.value().to_string()));
    digits.iter().map(code).collect()
}

/// `deckPage(html, number)`: a deck's own page, its list in the page's script and its event in the description; none when
/// there is no list.
fn deck_page(html: &str, number: i32) -> Result<Option<TournamentDeck>, Unread> {
    let main = codes(html, "maindeckjs")?;
    if main.is_empty() {
        return Ok(None);
    }
    let name = DECK_NAME.find(html).map(|m| kotlin::trim(&entities(&unescape(m.group(1)))).to_string());
    let name = name.filter(|n| !kotlin::is_blank(n)).unwrap_or_else(|| format!("Deck {number}"));
    let para = |label: &str| {
        let found = Regex::new(&format!(r"<p>{label}:\s*([\s\S]*?)</p>"), false).find(html);
        found.map(|m| plain(m.group(1)))
    };
    let tournament = para("Tournament");
    let split = tournament.as_deref().map(|t| t.split_once(" \u{2013} ").unwrap_or((t, "")));
    let date = split.map(|(_, date)| kotlin::trim(date).to_string()).filter(|d| !kotlin::is_blank(d));
    let category = para("Category").unwrap_or_default();
    let page = PAGE.find(html).map(|m| m.group(1).to_string());
    Ok(Some(TournamentDeck {
        number,
        name,
        event: split.map_or_else(|| "an event".to_string(), |(event, _)| kotlin::trim(event).to_string()),
        placement: para("Placement").unwrap_or_else(|| "Top".to_string()),
        players: None,
        pilot: para("Creator"),
        format: if kotlin::contains_ignore_case(&category, "genesys") {
            DeckFormat::Genesys
        } else if kotlin::contains_ignore_case(&category, "ocg") {
            DeckFormat::Ocg
        } else {
            DeckFormat::Tcg
        },
        days_ago: 999,
        tier: 0,
        deck: Deck { main, extra: codes(html, "extradeckjs")?, side: codes(html, "sidedeckjs")? },
        url: page.unwrap_or_else(|| format!("https://ygoprodeck.com/deck/{number}")),
        day: event_day(date.as_deref()),
        date,
    }))
}

/// `unescapeJs(s)`. A letter past U+FFFF is written as two escapes, so they are put together as units.
fn unescape(s: &str) -> String {
    let letters: Vec<char> = s.chars().collect();
    let mut out: Vec<u16> = Vec::new();
    let mut at = 0;
    let put = |out: &mut Vec<u16>, text: &[char]| {
        let text: String = text.iter().collect();
        out.extend(text.encode_utf16());
    };
    for m in ESCAPE.find_all(s) {
        put(&mut out, &letters[at..m.start]);
        at = m.end;
        match m.group(1) {
            "n" => out.push(u16::from(b'\n')),
            "t" => out.push(u16::from(b'\t')),
            e => match e.strip_prefix('u').filter(|hex| !hex.is_empty()) {
                Some(hex) => out.extend(u16::from_str_radix(hex, 16).ok()),
                None => out.extend(e.encode_utf16()),
            },
        }
    }
    put(&mut out, &letters[at..]);
    String::from_utf16_lossy(&out)
}

/// `absolute(path)`.
#[must_use]
pub fn absolute(path: &str) -> String {
    if path.starts_with("http") { path.to_string() } else { format!("https://ygoprodeck.com{path}") }
}

/// `playerPath(name)`: a player's page, as the site writes it, spaces as `+` and everything else escaped.
#[must_use]
pub fn player_path(name: &str) -> String {
    let words: Vec<String> = SPACES.split(kotlin::trim(name)).iter().map(|w| encode_word(w)).collect();
    format!("/tournaments/by-player/{}", words.join("+"))
}

/// `encodeWord(s)`.
#[must_use]
pub fn encode_word(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Letters with a mark, and each without it.
const ACCENTS: [(&str, char); 25] = [
    ("àáâãäåāăą", 'a'),
    ("çćĉċč", 'c'),
    ("ďđ", 'd'),
    ("èéêëēĕėęěẹ", 'e'),
    ("ĝğġģ", 'g'),
    ("ìíîïĩīĭįı", 'i'),
    ("ñńņňŉ", 'n'),
    ("òóôõöøōŏőơọồ", 'o'),
    ("ùúûüũūŭůűųưụ", 'u'),
    ("ýÿŷỳ", 'y'),
    ("śŝşšș", 's'),
    ("ţťțŧ", 't'),
    ("źżž", 'z'),
    ("ĥħ", 'h'),
    ("ĵ", 'j'),
    ("ķ", 'k'),
    ("ĺļľŀł", 'l'),
    ("ŕŗř", 'r'),
    ("ŵ", 'w'),
    ("ạảấầẩẫậắằẳẵặ", 'a'),
    ("ẻẽếềểễệ", 'e'),
    ("ỉị", 'i'),
    ("ỏốổỗộớờởỡợ", 'o'),
    ("ủứừửữự", 'u'),
    ("ỵỷỹ", 'y'),
];

/// `fold(s)`: a name as a person types it, case, accents and spacing aside.
#[must_use]
pub fn fold(s: &str) -> String {
    let bare = |c: char| ACCENTS.iter().find(|(with, _)| with.contains(c)).map_or(c, |(_, without)| *without);
    let folded: String = kotlin::lowercase(s).chars().map(bare).collect();
    kotlin::trim(&SPACES.replace(&folded, " ")).to_string()
}

/// `names(query, name)`: whether every word of `query` is in `name`.
#[must_use]
pub fn names(query: &str, name: Option<&str>) -> bool {
    let Some(name) = name.map(fold) else { return false };
    fold(query).split(' ').filter(|w| !kotlin::is_blank(w)).all(|w| name.contains(w))
}
