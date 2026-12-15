//! `store-rows`' runner: rows read as `CardMapper` reads them, and decks saved and read through `neue-store` over an
//! in-memory SQLite, as `ParityStore.kt` does through the real `DeckRepository`.

use neue_core::data::card_mapper::{self, CardRow};
use neue_core::json::{self, Element};
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::Deck;
use neue_store::{decks, schema};
use rusqlite::{Connection, params};
use serde_json::{Value, json};

fn text(v: &Value, key: &str) -> String {
    v.get(key).and_then(Value::as_str).unwrap_or_else(|| panic!("{key:?} is not text: {v}")).to_string()
}

fn card_json(card: &Card) -> Value {
    json!({
        "id": card.id.0, "name": card.name, "type": card.type_name, "frameType": card.frame_type,
        "description": card.description, "race": card.race, "attribute": card.attribute.name(), "atk": card.atk,
        "def": card.def, "level": card.level, "linkValue": card.link_value, "linkMarkers": card.link_markers,
        "pendulumScale": card.pendulum_scale, "archetype": card.archetype, "imageUrl": card.image_url,
        "imageUrlSmall": card.image_url_small, "tcgBanStatus": card.tcg_ban_status.name(),
        "ocgBanStatus": card.ocg_ban_status.name(),
        "alternateIds": card.alternate_ids.iter().map(|id| id.0).collect::<Vec<_>>(),
        "konamiId": card.konami_id, "tcgDate": card.tcg_date, "ocgDate": card.ocg_date, "formats": card.formats,
        "genesysPoints": card.genesys_points,
    })
}

/// The lane's row: what `ParityStore.row` leaves at its defaults, with the fields the case gives.
fn row_of(v: &Value) -> CardRow {
    let optional_text = |key: &str| v.get(key).and_then(Value::as_str).map(str::to_string);
    CardRow {
        id: v["id"].as_i64().expect("an id"),
        name: text(v, "name"),
        type_name: "Effect Monster".to_string(),
        frame_type: "effect".to_string(),
        description: "Words.".to_string(),
        race: optional_text("race"),
        attribute: text(v, "attribute"),
        atk: v["atk"].as_i64(),
        level: Some(4),
        link_markers: text(v, "linkMarkers"),
        tcg_ban_status: text(v, "tcgBanStatus"),
        ocg_ban_status: text(v, "ocgBanStatus"),
        alternate_ids: text(v, "alternateIds"),
        konami_id: v["konamiId"].as_i64(),
        tcg_date: optional_text("tcgDate"),
        formats: text(v, "formats"),
        ..CardRow::default()
    }
}

fn ids(n: &[i32]) -> Vec<CardId> {
    n.iter().map(|id| CardId(*id)).collect()
}

fn database() -> Connection {
    let mut connection = Connection::open_in_memory().expect("an in-memory database");
    schema::bring_up(&mut connection).expect("the schema");
    connection
}

fn deck_saves() -> Value {
    let connection = database();
    let saves: [(&str, Deck, Option<&str>); 4] = [
        ("a", Deck { main: ids(&[1, 2, 2]), extra: ids(&[3]), side: ids(&[4]) }, None),
        ("b", Deck::default(), Some(r#"{"groups":{"x":1},"notes":"hi","n":1.50}"#)),
        ("a", Deck { main: ids(&[5]), ..Deck::default() }, Some(r#"{"siding":[]}"#)),
        ("c", Deck { main: ids(&[-1, 0, i32::MAX]), ..Deck::default() }, Some("{}")),
    ];
    let mut now = 1000;
    for (id, deck, extended) in &saves {
        now += 10;
        let payload = extended.map(|text| match json::parse_strict(text).expect("JSON") {
            Element::Object(object) => object,
            _ => panic!("an object"),
        });
        decks::save(&connection, id, &format!("Deck {id}"), deck, payload.as_ref(), &format!("n{id}"), now)
            .unwrap_or_else(|_| panic!("saved"));
    }
    now += 10;
    decks::rename(&connection, "b", "Renamed", now).expect("renamed");
    decks::delete(&connection, "c").expect("deleted");
    let mut statement = connection.prepare("SELECT * FROM deckEntity ORDER BY updatedAtEpochMs DESC").expect("a query");
    let rows: Vec<Value> = statement
        .query_map([], |r| {
            Ok(json!({
                "id": r.get::<_, String>("id")?, "name": r.get::<_, String>("name")?, "main": r.get::<_, String>("main")?,
                "extra": r.get::<_, String>("extra")?, "side": r.get::<_, String>("side")?,
                "notes": r.get::<_, String>("notes")?, "extendedJson": r.get::<_, Option<String>>("extendedJson")?,
                "created": r.get::<_, i64>("createdAtEpochMs")?, "updated": r.get::<_, i64>("updatedAtEpochMs")?,
            }))
        })
        .expect("rows")
        .map(|row| row.expect("a row"))
        .collect();
    let count: i64 = connection.query_row("SELECT COUNT(*) FROM deckEntity", [], |r| r.get(0)).expect("a count");
    json!({ "rows": rows, "count": count })
}

/// A deck row as written by hand: id, name, the three sections, notes and the payload.
type Written<'a> = (&'a str, &'a str, &'a str, &'a str, &'a str, &'a str, Option<&'a str>);

fn deck_reads() -> Value {
    let connection = database();
    let written: [Written; 8] = [
        ("d1", "One", "1,2", "", "", "", None),
        ("d2", "Two", " 3 , x ,4", "5", "6,", "note", Some(r#"{"a":1}"#)),
        ("d3", "Three", "", "", "", "", Some("[1,2]")),
        ("d4", "Four", "", "", "", "", Some("not json")),
        ("d5", "Five", "", "", "", "", Some("{unquoted:1}")),
        ("d6", "Six", "", "", "", "", Some(r#"{"a":bare}"#)),
        ("d7", "Seven", "", "", "", "", Some(r#"{"a":1,"a":2}"#)),
        ("d8", "Eight", "", "", "", "", Some("")),
    ];
    for (i, (id, name, main, extra, side, notes, extended)) in written.iter().enumerate() {
        let i = i64::try_from(i).expect("small");
        connection
            .execute(
                "INSERT OR REPLACE INTO deckEntity VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
                params![id, name, main, extra, side, notes, extended, 100 + i, 200 + i],
            )
            .expect("a row");
    }
    let deck_json = |d: &Deck| {
        let n = |ids: &[CardId]| ids.iter().map(|id| id.0).collect::<Vec<_>>();
        json!({ "main": n(&d.main), "extra": n(&d.extra), "side": n(&d.side) })
    };
    let all: Vec<Value> = decks::all(&connection)
        .expect("all")
        .iter()
        .map(|s| {
            json!({
                "id": s.entry.id, "name": s.entry.name, "deck": deck_json(&s.entry.deck), "notes": s.entry.notes,
                "created": s.entry.created_at, "updated": s.entry.updated_at,
                "extended": s.extended.as_ref().map(|object| json::to_text(&Element::Object(object.clone()))),
            })
        })
        .collect();
    json!({
        "all": all,
        "missing": decks::by_id(&connection, "nope").expect("asked").is_none(),
        "hasAny": decks::has_any(&connection).expect("asked"),
    })
}

/// `store-rows`: card rows, packed lists, and decks through the database.
pub fn store_rows(input: &Value) -> Value {
    match input.get("op").and_then(Value::as_str).expect("an op") {
        "cardFromRow" => card_json(&card_mapper::to_domain(&row_of(&input["row"]))),
        "ids" => {
            let split = card_mapper::split_ids(&text(input, "raw"));
            json!({ "split": split.iter().map(|id| id.0).collect::<Vec<_>>(), "joined": card_mapper::join_ids(&split) })
        }
        "strings" => {
            let list: Vec<String> = input["list"]
                .as_array()
                .expect("a list")
                .iter()
                .map(|v| v.as_str().expect("text").to_string())
                .collect();
            json!({ "joined": card_mapper::join_strings(&list) })
        }
        "deckSaves" => deck_saves(),
        "deckReads" => deck_reads(),
        other => panic!("no op {other:?}"),
    }
}
