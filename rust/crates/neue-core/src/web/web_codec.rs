//! `core/web/WebCodec.kt`: a web of decks as one `.ydkw` text file.
//!
//! A `#ydkw 1` line, a `#web` line of JSON (the name, the notes, and each deck's id, star and share), then a `#deck
//! <id> <name>` block a deck, each a whole `.ydkx`. The header is read field by field, so one odd value never costs
//! the rest; a deck the header does not list is kept, at the end.

use crate::json::{self, Element, Object};
use crate::kotlin;
use crate::ydk::ydk_codec::{self, YdkDocument};

/// `WebCodec.MAGIC`.
pub const MAGIC: &str = "#ydkw";
const WEB: &str = "#web ";
const DECK: &str = "#deck ";

/// `WebFileDeck`: a deck as the file carries it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WebFileDeck {
    /// Its id in the file.
    pub id: String,
    /// Its name.
    pub name: String,
    /// The whole `.ydkx`.
    pub document: YdkDocument,
    /// Whether it is the person's own.
    pub mine: bool,
    /// Its share of the field, a whole percent.
    pub share: Option<i32>,
}

/// `WebFile`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct WebFile {
    /// Its name.
    pub name: String,
    /// Its notes.
    pub notes: String,
    /// Its decks, in order.
    pub decks: Vec<WebFileDeck>,
}

impl WebFile {
    /// `WebFile.MOST`: the most decks of anything opened as a web, many times those of any field.
    pub const MOST: usize = 500;

    /// `tooMany()`: why this is not opened as a web, when it holds more decks than [`Self::MOST`], or one of them too many
    /// cards; none for one that is.
    #[must_use]
    pub fn too_many(&self) -> Option<String> {
        let held = self.decks.len();
        if held > Self::MOST {
            return Some(format!("That holds {held} decks, far more than a web can. It was not opened."));
        }
        self.decks.iter().find_map(|deck| deck.document.deck.too_many())
    }
}

struct HeaderDeck {
    id: String,
    mine: bool,
    share: Option<i32>,
}

#[derive(Default)]
struct Header {
    name: String,
    notes: String,
    decks: Vec<HeaderDeck>,
}

/// A primitive's text, not null's.
fn str_of<'a>(object: &'a Object, key: &str) -> Option<&'a str> {
    match object.get(key) {
        Some(Element::Primitive { content, .. }) => Some(content),
        _ => None,
    }
}

fn header(text: &str) -> Header {
    let Ok(Element::Object(obj)) = json::parse_strict(text) else { return Header::default() };
    let decks = match obj.get("decks") {
        Some(Element::Array(items)) => items
            .iter()
            .filter_map(|e| {
                let d = e.as_object()?;
                let id = str_of(d, "id").filter(|id| !kotlin::is_blank(id))?;
                let mine = str_of(d, "mine").is_some_and(|m| m.to_lowercase() == "true");
                Some(HeaderDeck { id: id.to_string(), mine, share: share(str_of(d, "share")) })
            })
            .collect(),
        _ => Vec::new(),
    };
    Header {
        name: str_of(&obj, "name").unwrap_or_default().to_string(),
        notes: str_of(&obj, "notes").unwrap_or_default().to_string(),
        decks,
    }
}

/// `share`: a whole percent 0 to 100 from whatever number was written: a fraction is that much of the field, a
/// trailing `%` is allowed, a half rounds to even; none for no number, not a number, or a negative one.
#[must_use]
pub fn share(raw: Option<&str>) -> Option<i32> {
    let text = kotlin::trim(raw?);
    let value = kotlin::to_double_or_null(text.strip_suffix('%').unwrap_or(text))?;
    if value.is_nan() || value < 0.0 {
        return None;
    }
    let percent = if value > 0.0 && value < 1.0 { value * 100.0 } else { value };
    let rounded = percent.round_ties_even();
    // Kotlin's toInt then coerceIn(0, 100): every value here is a whole number, so it is one of these.
    Some((0..=100).rev().find(|n| f64::from(*n) <= rounded).unwrap_or(0))
}

/// `isWeb`: whether the first line, after a byte-order mark and the JVM's whitespace, begins `#ydkw`.
#[must_use]
pub fn is_web(text: &str) -> bool {
    kotlin::trim_start(text.strip_prefix('\u{feff}').unwrap_or(text)).starts_with(MAGIC)
}

/// A name or an id on one line: line ends as spaces, trimmed.
fn one_line(text: &str) -> String {
    kotlin::trim(&text.replace(['\n', '\r'], " ")).to_string()
}

/// `WebCodec.write`. Fails only where a deck's payload cannot be written.
pub fn write(file: &WebFile) -> Result<String, json::EncodingError> {
    let mut header = Object::default();
    if !file.name.is_empty() {
        header.put("name", Element::string(&file.name));
    }
    if !file.notes.is_empty() {
        header.put("notes", Element::string(&file.notes));
    }
    if !file.decks.is_empty() {
        let decks = file
            .decks
            .iter()
            .map(|d| {
                let mut o = Object::default();
                o.put("id", Element::string(&d.id));
                if d.mine {
                    o.put("mine", Element::literal("true"));
                }
                if let Some(share) = d.share {
                    o.put("share", Element::literal(share.to_string()));
                }
                Element::Object(o)
            })
            .collect();
        header.put("decks", Element::Array(decks));
    }
    let mut out = format!("{MAGIC} 1\n{WEB}{}\n", json::write(&Element::Object(header))?);
    for deck in &file.decks {
        out.push('\n');
        out.push_str(&format!("{DECK}{} {}\n", one_line(&deck.id).replace(' ', "-"), one_line(&deck.name)));
        out.push_str(&ydk_codec::write(&deck.document.deck, None, deck.document.extended.as_ref())?);
    }
    Ok(out)
}

/// `WebCodec.read`: the web in `text`, or none when it is not a `.ydkw`.
#[must_use]
pub fn read(text: &str) -> Option<WebFile> {
    if !is_web(text) {
        return None;
    }
    let mut head = Header::default();
    let mut blocks: Vec<(&str, Vec<&str>)> = Vec::new();
    for line in kotlin::lines(text.strip_prefix('\u{feff}').unwrap_or(text)) {
        if blocks.is_empty()
            && let Some(rest) = line.strip_prefix(WEB)
        {
            head = header(rest);
        } else if let Some(title) = line.strip_prefix(DECK) {
            blocks.push((title, Vec::new()));
        } else if let Some((_, body)) = blocks.last_mut() {
            body.push(line);
        }
    }
    let mut decks: Vec<WebFileDeck> = blocks
        .iter()
        .enumerate()
        .map(|(i, (title, body))| {
            let before = title.split_once(' ').map_or(*title, |(id, _)| id);
            let id = if kotlin::is_blank(before) { format!("deck{}", i + 1) } else { before.to_string() };
            let after = kotlin::trim(title.split_once(' ').map_or("", |(_, name)| name));
            let name = if kotlin::is_blank(after) { format!("Deck {}", i + 1) } else { after.to_string() };
            // As a map by id: the last entry for an id stands.
            let placed = head.decks.iter().rev().find(|d| d.id == id);
            WebFileDeck {
                document: ydk_codec::parse(&body.join("\n")).document,
                mine: placed.is_some_and(|d| d.mine),
                share: placed.and_then(|d| d.share),
                id,
                name,
            }
        })
        .collect();
    let place = |id: &str| head.decks.iter().position(|d| d.id == id).unwrap_or(usize::MAX);
    decks.sort_by_key(|d| place(&d.id));
    Some(WebFile {
        name: if kotlin::is_blank(&head.name) { "Imported web".to_string() } else { head.name.clone() },
        notes: head.notes.clone(),
        decks,
    })
}
