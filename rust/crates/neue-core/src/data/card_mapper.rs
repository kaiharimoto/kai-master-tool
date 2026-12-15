//! `core/data/CardMapper.kt`, and the row `CardRepository.replaceAll` writes: a card as its row of `cardEntity`.
//!
//! A list is kept in one column as comma-separated text, which is enough for link markers, formats and alternate
//! passcodes, none of which is queried on. A row is read forgivingly: an attribute or a status that is not exactly a
//! name of the enum reads as unknown or unlimited, a part of a list that is not a whole number is dropped, and a
//! 64-bit number is cut to its low 32 bits, as Kotlin's `Long.toInt()` cuts it.

use crate::kotlin;
use crate::model::card::{Attribute, BanStatus, Card, CardId};

/// The separator of a list kept in one column.
const SEPARATOR: char = ',';

/// One row of `cardEntity`, its columns in the table's order.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CardRow {
    /// `id`.
    pub id: i64,
    /// `name`.
    pub name: String,
    /// `type`.
    pub type_name: String,
    /// `frameType`.
    pub frame_type: String,
    /// `description`.
    pub description: String,
    /// `race`.
    pub race: Option<String>,
    /// `attribute`, by its name.
    pub attribute: String,
    /// `atk`.
    pub atk: Option<i64>,
    /// `def`.
    pub def: Option<i64>,
    /// `level`.
    pub level: Option<i64>,
    /// `linkValue`.
    pub link_value: Option<i64>,
    /// `linkMarkers`, comma-separated.
    pub link_markers: String,
    /// `pendulumScale`.
    pub pendulum_scale: Option<i64>,
    /// `archetype`.
    pub archetype: Option<String>,
    /// `imageUrl`.
    pub image_url: Option<String>,
    /// `imageUrlSmall`.
    pub image_url_small: Option<String>,
    /// `tcgBanStatus`, by its name.
    pub tcg_ban_status: String,
    /// `ocgBanStatus`, by its name.
    pub ocg_ban_status: String,
    /// `alternateIds`, comma-separated.
    pub alternate_ids: String,
    /// `konamiId`.
    pub konami_id: Option<i64>,
    /// `tcgDate`.
    pub tcg_date: Option<String>,
    /// `ocgDate`.
    pub ocg_date: Option<String>,
    /// `formats`, comma-separated.
    pub formats: String,
    /// `genesysPoints`.
    pub genesys_points: Option<i64>,
}

/// `Long.toInt()`: the low 32 bits.
fn low_bits(value: i64) -> i32 {
    let bytes = value.to_le_bytes();
    i32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]])
}

/// `String.splitList()`: nothing for blank text, else each part between commas trimmed the JVM's way, empty ones
/// dropped.
fn split_list(raw: &str) -> Vec<String> {
    if kotlin::is_blank(raw) {
        return Vec::new();
    }
    kotlin::split(raw, SEPARATOR).map(kotlin::trim).filter(|part| !part.is_empty()).map(str::to_string).collect()
}

/// `CardMapper.toDomain`: the card a row holds.
#[must_use]
pub fn to_domain(row: &CardRow) -> Card {
    Card {
        id: CardId(low_bits(row.id)),
        name: row.name.clone(),
        type_name: row.type_name.clone(),
        frame_type: row.frame_type.clone(),
        description: row.description.clone(),
        race: row.race.clone(),
        attribute: Attribute::value_of(&row.attribute).unwrap_or(Attribute::Unknown),
        atk: row.atk.map(low_bits),
        def: row.def.map(low_bits),
        level: row.level.map(low_bits),
        link_value: row.link_value.map(low_bits),
        link_markers: split_list(&row.link_markers),
        pendulum_scale: row.pendulum_scale.map(low_bits),
        archetype: row.archetype.clone(),
        image_url: row.image_url.clone(),
        image_url_small: row.image_url_small.clone(),
        tcg_ban_status: BanStatus::value_of(&row.tcg_ban_status).unwrap_or(BanStatus::Unlimited),
        ocg_ban_status: BanStatus::value_of(&row.ocg_ban_status).unwrap_or(BanStatus::Unlimited),
        alternate_ids: split_ids(&row.alternate_ids),
        konami_id: row.konami_id.map(low_bits),
        tcg_date: row.tcg_date.clone(),
        ocg_date: row.ocg_date.clone(),
        formats: split_list(&row.formats),
        genesys_points: row.genesys_points.map(low_bits),
        ..Card::default()
    }
}

/// The row `CardRepository.replaceAll` writes for a card.
#[must_use]
pub fn to_row(card: &Card) -> CardRow {
    CardRow {
        id: i64::from(card.id.0),
        name: card.name.clone(),
        type_name: card.type_name.clone(),
        frame_type: card.frame_type.clone(),
        description: card.description.clone(),
        race: card.race.clone(),
        attribute: card.attribute.name().to_string(),
        atk: card.atk.map(i64::from),
        def: card.def.map(i64::from),
        level: card.level.map(i64::from),
        link_value: card.link_value.map(i64::from),
        link_markers: join_strings(&card.link_markers),
        pendulum_scale: card.pendulum_scale.map(i64::from),
        archetype: card.archetype.clone(),
        image_url: card.image_url.clone(),
        image_url_small: card.image_url_small.clone(),
        tcg_ban_status: card.tcg_ban_status.name().to_string(),
        ocg_ban_status: card.ocg_ban_status.name().to_string(),
        alternate_ids: join_ids(&card.alternate_ids),
        konami_id: card.konami_id.map(i64::from),
        tcg_date: card.tcg_date.clone(),
        ocg_date: card.ocg_date.clone(),
        formats: join_strings(&card.formats),
        genesys_points: card.genesys_points.map(i64::from),
    }
}

/// `CardMapper.joinIds`: passcodes joined by commas.
#[must_use]
pub fn join_ids(ids: &[CardId]) -> String {
    ids.iter().map(|id| id.0.to_string()).collect::<Vec<_>>().join(",")
}

/// `CardMapper.joinStrings`: values joined by commas, a comma inside one written as a space.
#[must_use]
pub fn join_strings(values: &[String]) -> String {
    values.iter().map(|value| value.replace(SEPARATOR, " ")).collect::<Vec<_>>().join(",")
}

/// `CardMapper.splitIds`: each part that reads as a whole number, as a passcode.
#[must_use]
pub fn split_ids(raw: &str) -> Vec<CardId> {
    split_list(raw).iter().filter_map(|part| kotlin::to_int_or_null(part)).map(CardId).collect()
}
