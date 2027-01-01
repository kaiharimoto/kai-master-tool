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

#[cfg(test)]
mod tests {
    use super::*;

    fn full() -> Card {
        let words = |all: &[&str]| all.iter().map(ToString::to_string).collect::<Vec<_>>();
        Card {
            id: CardId(900_000_001),
            name: "Made-up Lantern".into(),
            type_name: "Link Monster".into(),
            frame_type: "link".into(),
            description: "It gives light.".into(),
            race: Some("Spellcaster".into()),
            attribute: Attribute::Dark,
            atk: Some(1_800),
            def: Some(900),
            level: Some(4),
            link_value: Some(2),
            link_markers: words(&["Top", "Bottom"]),
            pendulum_scale: Some(7),
            archetype: Some("Lantern".into()),
            image_url: Some("/art/f/900000001.jpg".into()),
            image_url_small: Some("/art/s/900000001.jpg".into()),
            tcg_ban_status: BanStatus::Limited,
            ocg_ban_status: BanStatus::Forbidden,
            alternate_ids: vec![CardId(900_000_002), CardId(900_000_003)],
            konami_id: Some(77),
            tcg_date: Some("2020-01-02".into()),
            ocg_date: Some("2019-03-04".into()),
            formats: words(&["TCG", "OCG"]),
            genesys_points: Some(33),
            ..Card::default()
        }
    }

    /// A friend's tab may be of an older version, Kotlin's too: what a card is called to it never changes.
    #[test]
    fn a_card_is_written_by_the_names_every_page_reads() {
        let wire = json!([{
            "id": 900_000_001, "name": "Made-up Lantern", "type": "Link Monster", "frameType": "link", "description": "It gives light.",
            "race": "Spellcaster", "attribute": "DARK", "atk": 1_800, "def": 900, "level": 4, "linkValue": 2, "linkMarkers": ["Top", "Bottom"],
            "pendulumScale": 7, "archetype": "Lantern", "imageUrl": "/art/f/900000001.jpg", "imageUrlSmall": "/art/s/900000001.jpg",
            "tcgBanStatus": "LIMITED", "ocgBanStatus": "FORBIDDEN", "alternateIds": [900_000_002, 900_000_003], "konamiId": 77,
            "tcgDate": "2020-01-02", "ocgDate": "2019-03-04", "formats": ["TCG", "OCG"], "genesysPoints": 33,
        }]);
        assert_eq!(serde_json::from_slice::<Value>(&written(&[full()])).unwrap(), wire);
        assert_eq!(read(wire.to_string().as_bytes()), Some(vec![full()]));
    }

    /// What is at its default is left out, and read as that again: the whole pool is a megabyte less for it.
    #[test]
    fn what_is_at_its_default_is_left_out() {
        let (id, small) = (900_000_004, "/art/s/900000004.jpg");
        let bare = Card { id: CardId(id), name: "Made-up Loom".into(), ..Card::default() };
        let wire = json!([{
            "id": id, "name": "Made-up Loom", "type": "", "frameType": "", "imageUrl": "/art/f/900000004.jpg", "imageUrlSmall": small,
        }]);
        assert_eq!(serde_json::from_slice::<Value>(&written(std::slice::from_ref(&bare))).unwrap(), wire);
        let pictures = (Some("/art/f/900000004.jpg".to_string()), Some(small.to_string()));
        let back = Card { image_url: pictures.0, image_url_small: pictures.1, ..bare };
        assert_eq!(read(wire.to_string().as_bytes()), Some(vec![back]));
    }

    #[test]
    fn a_card_that_will_not_read_is_passed_over() {
        let good = json!({ "id": 1, "name": "A", "type": "B", "frameType": "c" });
        for lost in ["id", "name", "type", "frameType"] {
            let mut bad = good.clone();
            bad.as_object_mut().unwrap().remove(lost);
            let all = json!([bad, good]).to_string();
            assert_eq!(read(all.as_bytes()).map(|all| all.len()), Some(1), "without its {lost}");
        }
        assert!(read(b"{}").is_none() && read(b"<html>").is_none());
    }
}
