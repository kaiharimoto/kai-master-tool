//! `core/world/desk/WorldAddress.kt`: what the Browser's address line, a link in a page, the Terminal's `open` and Ai's
//! `world_open` name.
//!
//! Parity lane: `world-address`.

use crate::ai::units;
use crate::kotlin;

use super::super::world_codec::safe;
use super::app_ref::is_slug;

/// `WorldAddress.SCHEME`.
pub const SCHEME: &str = "world://";
/// `WorldAddress.HOME`.
pub const HOME: &str = "world://home";

/// `WorldAddress`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorldAddress {
    /// Every page of the world, filtered by what is asked.
    Home(Option<String>),
    /// A board, by its id.
    Board(String),
    /// A file under `files/`, by its path.
    File(String),
    /// A run, by its event's time.
    Run(i64),
    /// What an instrument answers.
    Instrument(String),
    /// An app's own window, by its slug.
    App(String),
    /// No such page: as it was written, and why.
    Unknown(String, &'static str),
}

/// `Long.toString(36)`.
pub(crate) fn base_36(n: i64) -> String {
    let mut left = n.unsigned_abs();
    let mut out = Vec::new();
    loop {
        out.push(char::from_digit(u32::try_from(left % 36).unwrap_or(0), 36).unwrap_or('0'));
        left /= 36;
        if left == 0 {
            break;
        }
    }
    if n < 0 {
        out.push('-');
    }
    out.iter().rev().collect()
}

impl WorldAddress {
    /// `format()`.
    #[must_use]
    pub fn format(&self) -> String {
        match self {
            Self::Home(q) => match q.as_deref().map(kotlin::trim).filter(|q| !q.is_empty()) {
                Some(q) => format!("{HOME}?q={}", encode(q)),
                None => HOME.to_string(),
            },
            Self::Board(id) => format!("{SCHEME}boards/{id}"),
            Self::File(path) => format!("{SCHEME}files/{path}"),
            Self::Run(t) => format!("{SCHEME}runs/{}", base_36(*t)),
            Self::Instrument(name) => format!("{SCHEME}instruments/{name}"),
            Self::App(slug) => format!("{SCHEME}apps/{slug}"),
            Self::Unknown(raw, _) => raw.clone(),
        }
    }
}

/// `substringBefore(c)` and `substringAfter(c, "")`.
fn halves(s: &str, c: char) -> (&str, &str) {
    s.split_once(c).unwrap_or((s, ""))
}

/// `WorldAddress.parse(raw)`: the scheme may be left off, as a person types it.
#[must_use]
pub fn parse(raw: &str) -> WorldAddress {
    let s = kotlin::trim(raw);
    let unknown = |why| WorldAddress::Unknown(s.to_string(), why);
    let head: String = s.chars().take(SCHEME.len()).collect();
    let rest = if kotlin::equals_ignore_case(&head, SCHEME) {
        &s[head.len()..]
    } else if s.contains("://") || s.starts_with("//") {
        return unknown("only world:// addresses open here");
    } else {
        s
    };
    let (path, query) = halves(rest, '?');
    let (kind, tail) = halves(path, '/');
    let tail = tail.trim_end_matches('/');
    let is_id = |b: u8| b.is_ascii_alphanumeric() || b == b'_' || b == b'-';
    let named = (1..=40).contains(&tail.len()) && tail.bytes().all(is_id);
    match kotlin::lowercase(kind).as_str() {
        "" | "home" if tail.is_empty() => WorldAddress::Home(param(query, "q")),
        "" | "home" => unknown("home has no pages under it"),
        "boards" if named => WorldAddress::Board(tail.to_string()),
        "boards" => unknown("a board's id is letters, digits, - and _"),
        "files" => safe(&decode(tail)).map_or_else(|| unknown("not a path inside the world"), WorldAddress::File),
        "runs" => kotlin::to_long_or_null_radix(tail, 36)
            .filter(|t| *t >= 0)
            .map_or_else(|| unknown("a run is named by its time in base 36"), WorldAddress::Run),
        "instruments" => {
            let name = kotlin::lowercase(tail);
            let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_';
            if (1..=40).contains(&name.len()) && name.bytes().all(plain) {
                WorldAddress::Instrument(name)
            } else {
                unknown("no such instrument")
            }
        }
        "apps" if is_slug(tail) => WorldAddress::App(tail.to_string()),
        "apps" => unknown("an app's name is a-z, 0-9 and -"),
        _ => unknown("there is no page here"),
    }
}

fn param(query: &str, key: &str) -> Option<String> {
    let found = query.split('&').find(|p| halves(p, '=').0 == key)?;
    Some(decode(halves(found, '=').1)).filter(|v| !kotlin::is_blank(v))
}

/// `encode(s)`: spaces as `+`, and every byte outside a plain set as `%XX`.
#[must_use]
pub fn encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        if b == b' ' {
            out.push('+');
        } else if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            out.push(char::from(b));
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// `decode(s)`. Kotlin reads it a `Char` at a time, so a character past U+FFFF written as itself comes back as two
/// question marks; one written as `%XX` comes back whole.
#[must_use]
pub fn decode(s: &str) -> String {
    let all = units(s);
    let mut out: Vec<u8> = Vec::new();
    let mut i = 0;
    while let Some(c) = all.get(i).copied() {
        if c == u16::from(b'%') && i + 2 < all.len() {
            let pair = String::from_utf16_lossy(&all[i + 1..i + 3]);
            if let Some(v) = kotlin::to_int_or_null_radix(&pair, 16) {
                out.push(v.to_le_bytes()[0]);
                i += 3;
                continue;
            }
        }
        if c == u16::from(b'+') {
            out.push(b' ');
        } else {
            // A character of two halves is written whole (B139).
            let two = all
                .get(i + 1)
                .and_then(|low| char::decode_utf16([c, *low]).next()?.ok())
                .filter(|c| c.len_utf16() == 2);
            let one = two.or_else(|| char::from_u32(u32::from(c))).unwrap_or('?');
            out.extend(one.encode_utf8(&mut [0; 4]).bytes());
            i += one.len_utf16() - 1;
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}
