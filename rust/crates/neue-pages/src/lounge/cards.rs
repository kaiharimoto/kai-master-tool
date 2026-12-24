//! The cards as the Lounge's page is given them (`LoungeServer.cardsBody`): Kotlin's own names for what a card is, what is
//! at its default left out, and every picture asked of the door it came from. A friend's page reads no other server.

use neue_core::model::card::{Attribute, BanStatus, Card, CardId};
use serde_json::{Map, Value, json};

/// Every card, as one text.
pub fn written(cards: &[Card]) -> Vec<u8> {
    Value::Array(cards.iter().map(one).collect()).to_string().into_bytes()
}

fn one(c: &Card) -> Value {
    let id = c.id.0;
    let ids: Vec<i32> = c.alternate_ids.iter().map(|id| id.0).collect();
    let all = [
        ("id", json!(id)),
        ("name", json!(c.name)),
        ("type", json!(c.type_name)),
        ("frameType", json!(c.frame_type)),
        ("description", json!(c.description)),
        ("race", json!(c.race)),
        ("attribute", json!(c.attribute.name())),
        ("atk", json!(c.atk)),
        ("def", json!(c.def)),
        ("level", json!(c.level)),
        ("linkValue", json!(c.link_value)),
        ("linkMarkers", json!(c.link_markers)),
        ("pendulumScale", json!(c.pendulum_scale)),
        ("archetype", json!(c.archetype)),
        ("imageUrl", json!(format!("/art/f/{id}.jpg"))),
        ("imageUrlSmall", json!(format!("/art/s/{id}.jpg"))),
        ("tcgBanStatus", json!(c.tcg_ban_status.name())),
        ("ocgBanStatus", json!(c.ocg_ban_status.name())),
        ("alternateIds", json!(ids)),
        ("konamiId", json!(c.konami_id)),
        ("tcgDate", json!(c.tcg_date)),
        ("ocgDate", json!(c.ocg_date)),
        ("formats", json!(c.formats)),
        ("genesysPoints", json!(c.genesys_points)),
    ];
    let said = |(key, value): &(&str, Value)| match (*key, value) {
        ("id" | "name" | "type" | "frameType", _) => true,
        (_, Value::Null) => false,
        (_, Value::Array(all)) => !all.is_empty(),
        ("description", Value::String(text)) => !text.is_empty(),
        ("attribute", Value::String(name)) => name != Attribute::Unknown.name(),
        ("tcgBanStatus" | "ocgBanStatus", Value::String(name)) => name != BanStatus::Unlimited.name(),
        _ => true,
    };
    Value::Object(all.into_iter().filter(said).map(|(k, v)| (k.to_string(), v)).collect::<Map<_, _>>())
}

/// What the page reads of it; none when it is no such text. A card that will not read is passed over.
pub fn read(text: &[u8]) -> Option<Vec<Card>> {
    let all: Value = serde_json::from_slice(text).ok()?;
    Some(all.as_array()?.iter().filter_map(card).collect())
}

fn card(v: &Value) -> Option<Card> {
    let word = |key: &str| v.get(key).and_then(Value::as_str).map(str::to_string);
    let number = |key: &str| v.get(key).and_then(Value::as_i64).and_then(|n| i32::try_from(n).ok());
    let words = |key: &str| -> Vec<String> {
        let all = v.get(key).and_then(Value::as_array);
        all.into_iter().flatten().filter_map(Value::as_str).map(str::to_string).collect()
    };
    let status = |key: &str| word(key).and_then(|name| BanStatus::value_of(&name)).unwrap_or(BanStatus::Unlimited);
    let attribute = word("attribute").and_then(|name| Attribute::value_of(&name));
    let ids = v.get("alternateIds").and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_i64);
    Some(Card {
        id: CardId(number("id")?),
        name: word("name")?,
        type_name: word("type")?,
        frame_type: word("frameType")?,
        description: word("description").unwrap_or_default(),
        race: word("race"),
        attribute: attribute.unwrap_or(Attribute::Unknown),
        atk: number("atk"),
        def: number("def"),
        level: number("level"),
        link_value: number("linkValue"),
        link_markers: words("linkMarkers"),
        pendulum_scale: number("pendulumScale"),
        archetype: word("archetype"),
        image_url: word("imageUrl"),
        image_url_small: word("imageUrlSmall"),
        tcg_ban_status: status("tcgBanStatus"),
        ocg_ban_status: status("ocgBanStatus"),
        alternate_ids: ids.filter_map(|n| i32::try_from(n).ok()).map(CardId).collect(),
        konami_id: number("konamiId"),
        tcg_date: word("tcgDate"),
        ocg_date: word("ocgDate"),
        formats: words("formats"),
        genesys_points: number("genesysPoints"),
        ..Card::default()
    })
}
