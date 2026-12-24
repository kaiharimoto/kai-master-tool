//! `core/remote/CardDto.kt`: one card of YGOPRODeck's v7 `cardinfo.php`, read as `YgoProDeckApi.json` reads it.
//!
//! kotlinx's typed reader with `ignoreUnknownKeys`, `isLenient`, `coerceInputValues` and `explicitNulls = false`:
//!
//! - **A key it does not know is skipped**; a key given twice is read twice and the last stands, though a bad first one
//!   still fails.
//! - **A number may be quoted** (`"2500"`), and is read by kotlinx's own reader ([`json::decode_int`]).
//! - **Text may be a number or a word** (`123`, `true`), which reads as its text.
//! - **A null where a default stands is the default**; a null where none does is an error, and so is an `id` or a
//!   `name` that is missing, which is kotlinx's other error.

use std::fmt;

use crate::json::{self, Element, Object};
use crate::kotlin;
use crate::model::card::{Attribute, BanStatus, Card, CardId};

/// Why a card could not be read: kotlinx's two exceptions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecodeError {
    /// `MissingFieldException`: a field with no default is not there.
    MissingField(&'static str),
    /// `JsonDecodingException`: the text is not JSON, or a value is not of its field's kind.
    Json(String),
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingField(field) => write!(f, "the card has no {field}"),
            Self::Json(what) => write!(f, "the card is not one: {what}"),
        }
    }
}

impl std::error::Error for DecodeError {}

pub(super) fn wrong(what: &str) -> DecodeError {
    DecodeError::Json(what.to_string())
}

/// A required or nullable whole number.
pub(super) fn int(value: &Element, field: &str) -> Result<i32, DecodeError> {
    json::decode_int(value).map_err(|e| wrong(&format!("{field}: {e}")))
}

/// A field's text: a string, a number or a word as its text; anything else is wrong.
pub(super) fn text(value: &Element, field: &str) -> Result<String, DecodeError> {
    match value {
        Element::Primitive { content, .. } => Ok(content.clone()),
        _ => Err(wrong(&format!("{field} is not text"))),
    }
}

/// `Int?`: null is none.
fn int_or_none(value: &Element, field: &str) -> Result<Option<i32>, DecodeError> {
    if matches!(value, Element::Null) { Ok(None) } else { int(value, field).map(Some) }
}

/// `String?`: null is none.
pub(super) fn text_or_none(value: &Element, field: &str) -> Result<Option<String>, DecodeError> {
    if matches!(value, Element::Null) { Ok(None) } else { text(value, field).map(Some) }
}

/// A list of objects, each read by `read`.
fn objects<T>(
    value: &Element,
    field: &str,
    read: fn(&Object) -> Result<T, DecodeError>,
) -> Result<Vec<T>, DecodeError> {
    let Element::Array(items) = value else { return Err(wrong(&format!("{field} is not a list"))) };
    items
        .iter()
        .map(|item| match item {
            Element::Object(object) => read(object),
            _ => Err(wrong(&format!("{field} holds what is not an object"))),
        })
        .collect()
}

/// `List<String>`: each item text, none null.
fn texts(value: &Element, field: &str) -> Result<Vec<String>, DecodeError> {
    let Element::Array(items) = value else { return Err(wrong(&format!("{field} is not a list"))) };
    items.iter().map(|item| if matches!(item, Element::Null) { Err(wrong(field)) } else { text(item, field) }).collect()
}

struct Image {
    id: i32,
    url: Option<String>,
    small: Option<String>,
}

fn image(object: &Object) -> Result<Image, DecodeError> {
    let mut out = Image { id: 0, url: None, small: None };
    let mut has_id = false;
    for (key, value) in object.entries() {
        match key {
            "id" => {
                out.id = int(value, "id")?;
                has_id = true;
            }
            "image_url" => out.url = text_or_none(value, key)?,
            "image_url_small" => out.small = text_or_none(value, key)?,
            _ => {}
        }
    }
    if !has_id {
        return Err(DecodeError::MissingField("id"));
    }
    Ok(out)
}

#[derive(Default)]
struct Bans {
    tcg: Option<String>,
    ocg: Option<String>,
}

fn bans(object: &Object) -> Result<Bans, DecodeError> {
    let mut out = Bans::default();
    for (key, value) in object.entries() {
        match key {
            "ban_tcg" => out.tcg = text_or_none(value, key)?,
            "ban_ocg" => out.ocg = text_or_none(value, key)?,
            _ => {}
        }
    }
    Ok(out)
}

#[derive(Default)]
struct Misc {
    formats: Vec<String>,
    tcg_date: Option<String>,
    ocg_date: Option<String>,
    konami_id: Option<i32>,
    genesys_points: Option<i32>,
}

fn misc(object: &Object) -> Result<Misc, DecodeError> {
    let mut out = Misc::default();
    for (key, value) in object.entries() {
        match key {
            "formats" if !matches!(value, Element::Null) => out.formats = texts(value, key)?,
            "tcg_date" => out.tcg_date = text_or_none(value, key)?,
            "ocg_date" => out.ocg_date = text_or_none(value, key)?,
            "konami_id" => out.konami_id = int_or_none(value, key)?,
            "genesys_points" => out.genesys_points = int_or_none(value, key)?,
            _ => {}
        }
    }
    Ok(out)
}

/// `json.decodeFromString(CardDto.serializer(), text).toDomain()`.
pub fn decode(text_in: &str) -> Result<Card, DecodeError> {
    let read = json::parse_stream(text_in).map_err(|e| DecodeError::Json(e.to_string()))?;
    let Element::Object(object) = read else { return Err(wrong("not an object")) };
    let mut card = Card::default();
    let (mut id, mut name) = (None, None);
    let mut images: Vec<Image> = Vec::new();
    let mut banlist: Option<Bans> = None;
    let mut miscs: Vec<Misc> = Vec::new();
    let mut attribute: Option<String> = None;
    for (key, value) in object.entries() {
        // A null where a default stands is the default (`coerceInputValues`).
        let null = matches!(value, Element::Null);
        match key {
            "id" => id = Some(int(value, key)?),
            "name" => name = Some(text(value, key)?),
            "type" if !null => card.type_name = text(value, key)?,
            "frameType" if !null => card.frame_type = text(value, key)?,
            "desc" if !null => card.description = text(value, key)?,
            "race" => card.race = text_or_none(value, key)?,
            "attribute" => attribute = text_or_none(value, key)?,
            "atk" => card.atk = int_or_none(value, key)?,
            "def" => card.def = int_or_none(value, key)?,
            "level" => card.level = int_or_none(value, key)?,
            "linkval" => card.link_value = int_or_none(value, key)?,
            "linkmarkers" if !null => card.link_markers = texts(value, key)?,
            "scale" => card.pendulum_scale = int_or_none(value, key)?,
            "archetype" => card.archetype = text_or_none(value, key)?,
            "card_images" if !null => images = objects(value, key, image)?,
            "banlist_info" if null => banlist = None,
            "banlist_info" => match value {
                Element::Object(o) => banlist = Some(bans(o)?),
                _ => return Err(wrong("banlist_info is not an object")),
            },
            "misc_info" if !null => miscs = objects(value, key, misc)?,
            _ => {}
        }
    }
    card.id = CardId(id.ok_or(DecodeError::MissingField("id"))?);
    card.name = name.ok_or(DecodeError::MissingField("name"))?;
    // Some Xyz rows have an empty frame; the type still says what the card is.
    if kotlin::is_blank(&card.frame_type) {
        card.frame_type.clone_from(&card.type_name);
    }
    card.attribute = Attribute::from_api(attribute.as_deref());
    for image in &images {
        if !card.alternate_ids.contains(&CardId(image.id)) {
            card.alternate_ids.push(CardId(image.id));
        }
    }
    card.image_url = images.first().and_then(|i| i.url.clone());
    card.image_url_small = images.first().and_then(|i| i.small.clone());
    let bans = banlist.unwrap_or_default();
    card.tcg_ban_status = BanStatus::from_api(bans.tcg.as_deref());
    card.ocg_ban_status = BanStatus::from_api(bans.ocg.as_deref());
    card.konami_id = miscs.iter().find_map(|m| m.konami_id);
    let dated = |date: &Option<String>| date.as_ref().filter(|d| !kotlin::is_blank(d)).cloned();
    card.tcg_date = miscs.iter().find_map(|m| dated(&m.tcg_date));
    card.ocg_date = miscs.iter().find_map(|m| dated(&m.ocg_date));
    for format in miscs.iter().flat_map(|m| &m.formats) {
        let format = kotlin::trim(format);
        if !format.is_empty() && !card.formats.iter().any(|f| f == format) {
            card.formats.push(format.to_string());
        }
    }
    card.genesys_points = miscs.iter().find_map(|m| m.genesys_points);
    Ok(card)
}
