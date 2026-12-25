//! Each lane's answer from the ported code, in the shape `ParityLanes.kt` wrote Kotlin's.
//!
//! A runner panics on an input it does not understand. `neue_parity::run_lane` turns a panic into a mismatch for
//! that case, so a lane whose inputs changed shape fails by name.

use std::cmp::Ordering;
use std::collections::{BTreeMap, HashMap};

use neue_core::ai::rules::yugipedia;
use neue_core::ai::web::html_text;
use neue_core::cards::banlist_store::{self, BanlistDoc, Members};
use neue_core::cards::banlist_words;
use neue_core::cards::banlists::{self, BanSpell, BanlistHistory, LimitationList, ListChanges, Lookup, Reached};
use neue_core::cards::region_check::{self, RegionDoc, RegionNames};
use neue_core::deck::ban_source::BanSource;
use neue_core::deck::deck_groups::DeckGroups;
use neue_core::deck::deck_groups_codec::{self, StoredGroups};
use neue_core::deck::deck_rules::DeckRules;
use neue_core::deck::deck_validator::{DeckValidation, IssueSeverity};
use neue_core::deck::legality::{self, Release};
use neue_core::hand::{self, HandConstraint, HandQuery};
use neue_core::json;
use neue_core::kotlin::{self, NumberFormatError};
use neue_core::model::card::{BanStatus, Card, CardId, Format};
use neue_core::model::card_identity;
use neue_core::model::deck::{Deck, DeckSection};
use neue_core::remote::card_dto::{self, DecodeError};
use neue_core::search::text_matching;
use neue_core::siding::deck_siding::{self, DeckSiding, SidePlan, Turn};
use neue_core::sync::sha256 as hashing;
use neue_core::update::AppVersion;
use neue_core::web::web_codec::{self, WebFile, WebFileDeck};
use neue_core::ydk::base45 as b45;
use neue_core::ydk::deck_exports;
use neue_core::ydk::deck_file;
use neue_core::ydk::deck_qr::{self, DeckQrParts, DeckRead, Miniz, Offer, Zlib};
use neue_core::ydk::ydk_codec::{self, YdkDocument};
use neue_parity::{double_bits, from_hex, to_hex};
use serde_json::{Value, json};

fn field<'a>(input: &'a Value, key: &str) -> &'a Value {
    input.get(key).unwrap_or_else(|| panic!("the input has no {key:?}: {input}"))
}

fn text<'a>(input: &'a Value, key: &str) -> &'a str {
    field(input, key).as_str().unwrap_or_else(|| panic!("{key:?} is not text: {input}"))
}

fn int(input: &Value, key: &str) -> i32 {
    let wide = field(input, key).as_i64().unwrap_or_else(|| panic!("{key:?} is not a whole number: {input}"));
    i32::try_from(wide).unwrap_or_else(|_| panic!("{key:?} is not an Int: {input}"))
}

fn texts<'a>(input: &'a Value, key: &str) -> Vec<&'a str> {
    let items = field(input, key).as_array().unwrap_or_else(|| panic!("{key:?} is not a list: {input}"));
    items
        .iter()
        .map(|item| item.as_str().unwrap_or_else(|| panic!("{key:?} holds what is not text: {input}")))
        .collect()
}

fn sign(order: Ordering) -> i32 {
    match order {
        Ordering::Less => -1,
        Ordering::Equal => 0,
        Ordering::Greater => 1,
    }
}

/// `ParityJson.outcome`: what Kotlin answered, or the exception it threw.
fn outcome(result: Result<Value, NumberFormatError>) -> Value {
    match result {
        Ok(value) => json!({ "ok": value }),
        Err(NumberFormatError) => json!({ "throws": "NumberFormatException" }),
    }
}

/// `kotlin-chars`: the character tables over every UTF-16 unit.
pub fn kotlin_chars(input: &Value) -> Value {
    if let Some(predicate) = input.get("predicate").and_then(Value::as_str) {
        let holds: fn(u16) -> bool = match predicate {
            "isWhitespace" => kotlin::is_whitespace,
            "isDigit" => kotlin::is_digit,
            "isLetterOrDigit" => kotlin::is_letter_or_digit,
            other => panic!("no predicate {other:?}"),
        };
        // Every unit for which it holds, as inclusive ranges.
        let mut ranges = Vec::new();
        let mut start: Option<u16> = None;
        for unit in 0..=u16::MAX {
            match (holds(unit), start) {
                (true, None) => start = Some(unit),
                (false, Some(first)) => {
                    ranges.push(json!([first, unit - 1]));
                    start = None;
                }
                _ => {}
            }
        }
        if let Some(first) = start {
            ranges.push(json!([first, u16::MAX]));
        }
        return json!({ "ranges": ranges });
    }
    if let Some(mapping) = input.get("mapping").and_then(Value::as_str) {
        let wide: Option<fn(u32) -> u32> = match mapping {
            "toLowerCase(codePoint)" => Some(kotlin::lowercase_code_point),
            "toUpperCase(codePoint)" => Some(kotlin::uppercase_code_point),
            _ => None,
        };
        if let Some(map) = wide {
            let changes: Vec<Value> = (0x1_0000..=0x10_ffff_u32)
                .filter(|code| map(*code) != *code)
                .map(|code| json!([code, map(code)]))
                .collect();
            return json!({ "changes": changes });
        }
        let map: fn(u16) -> u16 = match mapping {
            "lowercaseChar" => kotlin::lowercase_char,
            "uppercaseChar" => kotlin::uppercase_char,
            other => panic!("no mapping {other:?}"),
        };
        let changes: Vec<Value> =
            (0..=u16::MAX).filter(|unit| map(*unit) != *unit).map(|unit| json!([unit, map(unit)])).collect();
        return json!({ "changes": changes });
    }
    if input.get("codePoints").is_some() {
        assert_eq!(text(input, "codePoints"), "NON_SPACING_MARK", "no code point test {input}");
        let mut ranges = Vec::new();
        let mut start: Option<u32> = None;
        for code in 0..=0x11_0000_u32 {
            match (code <= 0x10_ffff && kotlin::is_non_spacing_mark(code), start) {
                (true, None) => start = Some(code),
                (false, Some(first)) => {
                    ranges.push(json!([first, code - 1]));
                    start = None;
                }
                _ => {}
            }
        }
        return json!({ "ranges": ranges });
    }
    match text(input, "value") {
        // Kotlin's own `digitToIntOrNull` and the JDK's `Character.digit` are one table on the JVM: one function.
        "digitToIntOrNull" | "Character.digit" => {}
        other => panic!("no value {other:?}"),
    }
    // Every unit with a digit's value, as runs `[first unit, last unit, the first unit's value]`.
    let mut runs = Vec::new();
    let mut run: Option<(u32, u32)> = None;
    for code in 0..=0x1_0000_u32 {
        let value = u16::try_from(code).ok().and_then(kotlin::digit);
        if let Some((start, first)) = run
            && value != Some(first + (code - start))
        {
            runs.push(json!([start, code - 1, first]));
            run = None;
        }
        if run.is_none()
            && let Some(value) = value
        {
            run = Some((code, value));
        }
    }
    json!({ "runs": runs })
}

/// `kotlin-strings`: length, trimming, blankness, order and splitting.
pub fn kotlin_strings(input: &Value) -> Value {
    match text(input, "op") {
        "text" => {
            let text = text(input, "text");
            json!({
                "length": kotlin::length(text),
                "trim": kotlin::trim(text),
                "trimStart": kotlin::trim_start(text),
                "trimEnd": kotlin::trim_end(text),
                "isBlank": kotlin::is_blank(text),
            })
        }
        "compare" => {
            let left = text(input, "left");
            let signs: Vec<i32> =
                texts(input, "rights").into_iter().map(|right| sign(kotlin::compare(left, right))).collect();
            json!({ "signs": signs })
        }
        "split" => json!({ "parts": kotlin::split(text(input, "text"), '.').collect::<Vec<_>>() }),
        "lowercase" => json!({ "lowercase": kotlin::lowercase(text(input, "text")) }),
        other => panic!("no op {other:?}"),
    }
}

/// `kotlin-int-parse`: `toInt` and `toIntOrNull`.
pub fn kotlin_int_parse(input: &Value) -> Value {
    let text = text(input, "text");
    json!({
        "toInt": outcome(kotlin::to_int(text).map(Value::from)),
        "toIntOrNull": kotlin::to_int_or_null(text),
    })
}

/// `kotlin-numbers`: `toLongOrNull`, `toULongOrNull`, `toDoubleOrNull`, `toFloatOrNull`, and `Double.toString` and
/// `Float.toString` on the JVM.
pub fn kotlin_numbers(input: &Value) -> Value {
    match text(input, "op") {
        "parse" => {
            let text = text(input, "text");
            json!({
                "toLongOrNull": kotlin::to_long_or_null(text),
                "toULongOrNull": kotlin::to_ulong_or_null(text).map(|n| n.to_string()),
                "toDoubleOrNull": kotlin::to_double_or_null(text).map(double_bits),
                "toFloatOrNull": kotlin::to_float_or_null(text).map(|value| format!("{:08x}", value.to_bits())),
            })
        }
        "toString" => {
            let bits = field(field(input, "double"), "bits").as_str().expect("bits as hex");
            let value = f64::from_bits(u64::from_str_radix(bits, 16).expect("hex"));
            json!({ "text": kotlin::double_to_string(value) })
        }
        "floatToString" => {
            let value = f32::from_bits(u32::from_str_radix(text(input, "bits"), 16).expect("hex"));
            json!({ "text": kotlin::float_to_string(value) })
        }
        other => panic!("no op {other:?}"),
    }
}

/// `kotlinx-json`: a text read by kotlinx's lenient reader and written back.
pub fn kotlinx_json(input: &Value) -> Value {
    let Ok(read) = json::parse(text(input, "text")) else {
        return json!({ "throws": "JsonDecodingException" });
    };
    match json::write(&read) {
        Ok(written) => json!({ "ok": { "written": written, "object": read.as_object().is_some() } }),
        Err(_) => json!({ "throws": "JsonEncodingException" }),
    }
}

fn deck_json(deck: &Deck) -> Value {
    let ids = |ids: &[CardId]| ids.iter().map(|id| id.0).collect::<Vec<_>>();
    json!({ "main": ids(&deck.main), "extra": ids(&deck.extra), "side": ids(&deck.side) })
}

fn deck_of(value: &Value) -> Deck {
    let ids = |key: &str| -> Vec<CardId> {
        let items = field(value, key).as_array().unwrap_or_else(|| panic!("{key:?} is not a list"));
        items.iter().map(|id| CardId(i32::try_from(id.as_i64().expect("a passcode")).expect("an Int"))).collect()
    };
    Deck { main: ids("main"), extra: ids("extra"), side: ids("side") }
}

/// `ydk`: `YdkCodec.parse` and `YdkCodec.write`.
pub fn ydk(input: &Value) -> Value {
    match text(input, "op") {
        "parse" => {
            let read = ydk_codec::parse(text(input, "text"));
            let written = match ydk_codec::write_document(&read.document) {
                Ok(text) => json!({ "ok": text }),
                Err(_) => json!({ "throws": "JsonEncodingException" }),
            };
            json!({
                "deck": deck_json(&read.document.deck),
                "createdBy": read.document.created_by,
                "isYdkx": read.document.is_ydkx(),
                "warnings": read.warnings,
                "written": written,
            })
        }
        "write" => {
            let maker = field(input, "createdBy").as_str();
            let written = ydk_codec::write(&deck_of(field(input, "deck")), maker, None).expect("no payload to fail");
            json!({ "written": written })
        }
        other => panic!("no op {other:?}"),
    }
}

/// `deck-file`: `DeckFile.text` and `DeckFile.refusal`.
pub fn deck_file(input: &Value) -> Value {
    let words = deck_file::text(&from_hex(text(input, "bytes")).expect("hexadecimal"));
    json!({ "refusal": deck_file::refusal(text(input, "file"), &ydk_codec::parse(&words)), "text": words })
}

/// `ydke`: `YdkeCodec.encode` and `YdkeCodec.decode`.
pub fn ydke(input: &Value) -> Value {
    match text(input, "op") {
        "encode" => json!({ "code": deck_exports::ydke_encode(&deck_of(field(input, "deck"))) }),
        "decode" => json!({ "deck": deck_exports::ydke_decode(text(input, "code")).as_ref().map(deck_json) }),
        other => panic!("no op {other:?}"),
    }
}

/// `deck-text`: `DeckText.write` with a made-up table of names.
pub fn deck_text(input: &Value) -> Value {
    let names = field(input, "names").as_object().expect("names is an object");
    let names: HashMap<CardId, String> = names
        .iter()
        .map(|(id, name)| (CardId(id.parse().expect("a passcode")), name.as_str().expect("a name").to_string()))
        .collect();
    json!({ "text": deck_exports::deck_text(&deck_of(field(input, "deck")), |id| names.get(&id).cloned()) })
}

fn card_json(card: &Card) -> Value {
    let ids = |ids: &[CardId]| ids.iter().map(|id| id.0).collect::<Vec<_>>();
    json!({
        "id": card.id.0, "name": card.name, "type": card.type_name, "frameType": card.frame_type,
        "description": card.description, "race": card.race, "attribute": card.attribute.name(), "atk": card.atk,
        "def": card.def, "level": card.level, "linkValue": card.link_value, "linkMarkers": card.link_markers,
        "pendulumScale": card.pendulum_scale, "archetype": card.archetype, "imageUrl": card.image_url,
        "imageUrlSmall": card.image_url_small, "tcgBanStatus": card.tcg_ban_status.name(),
        "ocgBanStatus": card.ocg_ban_status.name(), "alternateIds": ids(&card.alternate_ids), "konamiId": card.konami_id,
        "tcgDate": card.tcg_date, "ocgDate": card.ocg_date, "formats": card.formats, "genesysPoints": card.genesys_points,
        "passcodes": ids(&card.passcodes()), "category": card.category().name(), "isExtraDeck": card.is_extra_deck(),
        "isPlayable": card.is_playable(), "requiredSection": card.required_section().name(),
    })
}

/// `cards`: one card of YGOPRODeck's API, read as the pool is.
pub fn cards(input: &Value) -> Value {
    match card_dto::decode(text(input, "text")) {
        Ok(card) => json!({ "ok": card_json(&card) }),
        Err(DecodeError::MissingField(_)) => json!({ "throws": "MissingFieldException" }),
        Err(DecodeError::Json(_)) => json!({ "throws": "JsonDecodingException" }),
    }
}

fn groups_json(groups: &DeckGroups) -> Value {
    json!({
        "defs": groups.groups.iter().map(|g| json!({ "id": g.id, "name": g.name, "color": g.color, "order": g.order })).collect::<Vec<_>>(),
        "cards": groups.assignments.iter().map(|(card, group)| json!([card.0, group])).collect::<Vec<_>>(),
        "fitted": groups.fitted.iter().map(|id| id.0).collect::<Vec<_>>(),
        "ordered": groups.ordered().iter().map(|g| g.id.clone()).collect::<Vec<_>>(),
    })
}

fn stored_json(stored: &StoredGroups) -> Value {
    json!({
        "groups": groups_json(&stored.groups),
        "lens": stored.lens.name(),
        "goals": stored.goals.iter().map(|goal| json!({
            "id": goal.id, "name": goal.name, "hand": goal.hand_size, "condition": goal.condition,
            "asks": goal.asks.iter().map(|(g, ask)| json!([g, ask.name()])).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "sets": {
            "sets": stored.sets.sets.iter().map(|s| json!({ "id": s.id, "name": s.name, "groups": groups_json(&s.groups) })).collect::<Vec<_>>(),
            "active": stored.sets.active, "current": stored.sets.current().id, "isPlain": stored.sets.is_plain(),
        },
    })
}

fn written_payload(extended: &json::Object, stored: &StoredGroups) -> Value {
    match deck_groups_codec::write(Some(extended), stored) {
        None => json!({ "ok": null }),
        Some(out) => match json::write(&json::Element::Object(out)) {
            Ok(text) => json!({ "ok": text }),
            Err(_) => json!({ "throws": "JsonEncodingException" }),
        },
    }
}

/// `deck-groups`: `DeckGroupsCodec.read` and `write`, on a payload.
pub fn deck_groups(input: &Value) -> Value {
    let Ok(json::Element::Object(extended)) = json::parse(text(input, "text")) else {
        panic!("the lane's payloads are objects")
    };
    let stored = deck_groups_codec::read(Some(&extended));
    json!({
        "read": stored_json(&stored),
        "rewritten": written_payload(&extended, &stored),
        "cleared": written_payload(&extended, &StoredGroups::default()),
    })
}

fn ids_of(value: &Value) -> Vec<CardId> {
    let items = value.as_array().expect("a list of passcodes");
    items.iter().map(|id| CardId(i32::try_from(id.as_i64().expect("a passcode")).expect("an Int"))).collect()
}

/// The lane's made-up pool: one card in three printings, one with none listed, one under two, and 300 unknown.
fn pool() -> HashMap<i32, Card> {
    let card = |id: i32, alternates: &[i32]| Card {
        id: CardId(id),
        name: format!("Card {id}"),
        alternate_ids: alternates.iter().copied().map(CardId).collect(),
        ..Card::default()
    };
    let (a, b, c) = (card(100, &[100, 101, 102]), card(200, &[]), card(400, &[401]));
    HashMap::from([(100, a.clone()), (101, a.clone()), (102, a), (200, b), (400, c.clone()), (401, c)])
}

/// `card-identity`: `CardIdentity` over the made-up pool.
pub fn card_identity(input: &Value) -> Value {
    let pool = pool();
    let cards = |id: CardId| pool.get(&id.0);
    let raw = |ids: Vec<CardId>| ids.into_iter().map(|id| id.0).collect::<Vec<_>>();
    match text(input, "op") {
        "list" => {
            let ids = ids_of(field(input, "ids"));
            json!({
                "canonicalised": raw(card_identity::canonicalised(&ids, cards)),
                "distinct": raw(card_identity::distinct(&ids, cards)),
                "counts": card_identity::counts(&ids, cards).into_iter().map(|(id, n)| json!([id.0, n])).collect::<Vec<_>>(),
            })
        }
        "copies" => {
            let deck = deck_of(field(input, "deck"));
            let id = CardId(int(input, "id"));
            json!({
                "copies": card_identity::copies_of(&deck, id, cards),
                "canonical": card_identity::canonical(id, cards).0,
                "same": ([100, 101, 200, 300, 401].map(|other| card_identity::same(id, CardId(other), cards))),
            })
        }
        other => panic!("no op {other:?}"),
    }
}

/// `legality`: `Legality.release`, `playable`, `problem`, `readable` and `isDate`.
pub fn legality(input: &Value) -> Value {
    match text(input, "op") {
        "release" => {
            let c = field(input, "card");
            let strings = |key: &str| -> Vec<String> { texts(c, key).into_iter().map(str::to_string).collect() };
            let card = Card {
                name: text(c, "name").to_string(),
                formats: strings("formats"),
                tcg_date: field(c, "tcgDate").as_str().map(str::to_string),
                ocg_date: field(c, "ocgDate").as_str().map(str::to_string),
                absent_from: strings("absentFrom").into_iter().collect(),
                ..Card::default()
            };
            let format = if text(input, "format") == "TCG" { Format::Tcg } else { Format::Ocg };
            let as_of = field(input, "asOf").as_str();
            let release = match legality::release(&card, format, as_of) {
                Release::Legal => json!({ "kind": "Legal" }),
                Release::Unknown => json!({ "kind": "Unknown" }),
                Release::NotReleased(f) => json!({ "kind": "NotReleased", "format": f.name() }),
                Release::NotYet(f, date) => json!({ "kind": "NotYet", "format": f.name(), "date": date }),
            };
            json!({
                "release": release,
                "playable": legality::playable(&card, format, as_of),
                "problem": legality::problem(&card, format, as_of),
            })
        }
        "readable" => {
            let date = text(input, "date");
            json!({ "readable": legality::readable(date), "isDate": legality::is_date(date) })
        }
        other => panic!("no op {other:?}"),
    }
}

fn web_json(file: &WebFile) -> Value {
    json!({
        "name": file.name, "notes": file.notes,
        "decks": file.decks.iter().map(|d| {
            let extended = match &d.document.extended {
                None => json!({ "ok": null }),
                Some(object) => match json::write(&json::Element::Object(object.clone())) {
                    Ok(text) => json!({ "ok": text }),
                    Err(_) => json!({ "throws": "JsonEncodingException" }),
                },
            };
            json!({ "id": d.id, "name": d.name, "mine": d.mine, "share": d.share, "deck": deck_json(&d.document.deck), "extended": extended })
        }).collect::<Vec<_>>(),
    })
}

/// `webs`: `WebCodec.isWeb`, `read`, `write` and `share`.
pub fn webs(input: &Value) -> Value {
    match text(input, "op") {
        "read" => {
            let text = text(input, "text");
            let read = web_codec::read(text);
            let written = read.as_ref().map(|r| match web_codec::write(r) {
                Ok(text) => json!({ "ok": text }),
                Err(_) => json!({ "throws": "JsonEncodingException" }),
            });
            json!({ "isWeb": web_codec::is_web(text), "read": read.as_ref().map(web_json), "written": written })
        }
        "write" => {
            let web = field(input, "web");
            let decks = field(web, "decks")
                .as_array()
                .expect("decks")
                .iter()
                .map(|d| {
                    let extended = field(field(d, "extended"), "ok").as_str().map(|text| match json::parse(text) {
                        Ok(json::Element::Object(object)) => object,
                        _ => panic!("an extended payload is an object"),
                    });
                    WebFileDeck {
                        id: text(d, "id").to_string(),
                        name: text(d, "name").to_string(),
                        document: YdkDocument { deck: deck_of(field(d, "deck")), created_by: None, extended },
                        mine: field(d, "mine").as_bool().expect("mine"),
                        share: field(d, "share").as_i64().map(|n| i32::try_from(n).expect("a share")),
                    }
                })
                .collect();
            let file = WebFile { name: text(web, "name").to_string(), notes: text(web, "notes").to_string(), decks };
            json!({ "written": web_codec::write(&file).expect("the lane's webs write") })
        }
        "share" => json!({ "share": web_codec::share(Some(text(input, "raw"))) }),
        other => panic!("no op {other:?}"),
    }
}

fn picks_json(copies: &[(CardId, Vec<i32>)]) -> Value {
    copies.iter().map(|(c, picks)| json!([c.0, picks])).collect()
}

fn picks_of(value: &Value) -> Vec<(CardId, Vec<i32>)> {
    value
        .as_array()
        .expect("picks")
        .iter()
        .map(|pair| {
            let card = CardId(i32::try_from(pair[0].as_i64().expect("a card")).expect("an Int"));
            let picks = pair[1]
                .as_array()
                .expect("copies")
                .iter()
                .map(|n| i32::try_from(n.as_i64().expect("a copy")).expect("an Int"))
                .collect();
            (card, picks)
        })
        .collect()
}

fn plan_json(p: &SidePlan) -> Value {
    let raw = |ids: &[CardId]| ids.iter().map(|id| id.0).collect::<Vec<_>>();
    json!({
        "out": raw(&p.out), "in": raw(&p.into), "note": p.note, "outCopies": picks_json(&p.out_copies),
        "inCopies": picks_json(&p.in_copies), "balance": p.balance(), "isEmpty": p.is_empty(), "sided": p.sided(),
    })
}

fn siding_json(siding: &DeckSiding) -> Value {
    siding
        .matchups
        .iter()
        .map(|m| {
            json!({
                "id": m.id, "name": m.name, "deck": m.deck_id, "note": m.note, "first": plan_json(&m.first),
                "second": plan_json(&m.second), "covers": m.covers.iter().map(|c| c.0).collect::<Vec<_>>(),
                "marks": format!("{}{}", m.mark(Turn::First), m.mark(Turn::Second)),
            })
        })
        .collect()
}

fn payload_text(extended: Option<json::Object>) -> Value {
    match extended {
        None => json!({ "ok": null }),
        Some(object) => match json::write(&json::Element::Object(object)) {
            Ok(text) => json!({ "ok": text }),
            Err(_) => json!({ "throws": "JsonEncodingException" }),
        },
    }
}

/// `siding`: `SidingCodec`, `SidingMath` and `SidingMarks`.
pub fn siding(input: &Value) -> Value {
    match text(input, "op") {
        "payload" => {
            let Ok(json::Element::Object(extended)) = json::parse(text(input, "text")) else { panic!("an object") };
            let read = deck_siding::read(Some(&extended));
            json!({
                "read": siding_json(&read),
                "rewritten": payload_text(deck_siding::write(Some(&extended), &read)),
                "cleared": payload_text(deck_siding::write(Some(&extended), &DeckSiding::default())),
                "remapped": payload_text(deck_siding::remap(Some(&extended), &[("w1", "n1"), ("w2", "n2")])),
            })
        }
        "plan" => {
            let deck = deck_of(field(input, "deck"));
            let p = field(input, "plan");
            let plan = SidePlan {
                out: ids_of(field(p, "out")),
                into: ids_of(field(p, "in")),
                note: text(p, "note").to_string(),
                out_copies: picks_of(field(p, "outCopies")),
                in_copies: picks_of(field(p, "inCopies")),
            };
            let pairs = |list: Vec<(CardId, usize)>| list.into_iter().map(|(c, n)| json!([c.0, n])).collect::<Vec<_>>();
            let all: Vec<CardId> = plan.out.iter().chain(&plan.into).copied().collect();
            let whole: Vec<CardId> = deck.main.iter().chain(&deck.extra).copied().collect();
            json!({
                "postSide": deck_json(&deck_siding::post_side(&deck, &plan, |c| c.0 >= 40)),
                "stale": pairs(deck_siding::stale(&deck, &plan)),
                "balance": deck_siding::balance_words(&plan),
                "counted": pairs(deck_siding::counted(&all)),
                "outMarks": deck_siding::marks(&whole, &plan.out, &plan.out_copies),
                "inMarks": deck_siding::marks(&deck.side, &plan.into, &plan.in_copies),
                "canOut": ([1, 2, 40, 99].map(|c| deck_siding::can_out(&deck, &plan, CardId(c)))),
                "canIn": ([9, 4, 40, 98].map(|c| deck_siding::can_in(&deck, &plan, CardId(c)))),
            })
        }
        other => panic!("no op {other:?}"),
    }
}

/// A zlib that stores the bytes as they are: the lane's writes are held to every character with it.
struct Stored;

impl Zlib for Stored {
    fn deflate(&self, bytes: &[u8]) -> Vec<u8> {
        bytes.to_vec()
    }

    fn inflate(&self, bytes: &[u8], limit: usize) -> Option<Vec<u8>> {
        (bytes.len() <= limit).then(|| bytes.to_vec())
    }
}

fn read_json(read: Option<&DeckRead>) -> Value {
    let Some(r) = read else { return Value::Null };
    let extended = match &r.parsed.document.extended {
        None => json!({ "ok": null }),
        Some(object) => match json::write(&json::Element::Object(object.clone())) {
            Ok(text) => json!({ "ok": text }),
            Err(_) => json!({ "throws": "JsonEncodingException" }),
        },
    };
    json!({
        "deck": deck_json(&r.parsed.document.deck), "createdBy": r.parsed.document.created_by,
        "warnings": r.parsed.warnings, "extended": extended, "name": r.name, "covers": r.covers,
    })
}

fn offer_json(offer: Offer) -> Value {
    match offer {
        Offer::Whole(text) => json!({ "whole": text }),
        Offer::Part { have, of, new } => json!({ "have": have, "of": of, "new": new }),
    }
}

/// `deck-qr`: `DeckQr`, `DeckQrParts`, `DeckQrGrid` and `DeckCodes`.
pub fn deck_qr(input: &Value) -> Value {
    let zlib: &dyn Zlib = if input.get("zlib").and_then(Value::as_str) == Some("jdk") { &Miniz } else { &Stored };
    match text(input, "op") {
        "write" => {
            let extended = field(input, "extended").as_str().map(|text| match json::parse(text) {
                Ok(json::Element::Object(object)) => object,
                _ => panic!("the payload is an object"),
            });
            let document = YdkDocument { deck: deck_of(field(input, "deck")), created_by: None, extended };
            let covers: Vec<i32> = field(input, "covers")
                .as_array()
                .expect("covers")
                .iter()
                .map(|c| i32::try_from(c.as_i64().expect("a cover")).expect("an Int"))
                .collect();
            let count = |key: &str| usize::try_from(int(input, key)).expect("a count");
            let limits = (count("maxParts"), count("singleChars"), count("partChars"));
            // The app asks with the defaults; the lane's other cases say their own.
            let limits = (limits != (deck_qr::MAX_PARTS, deck_qr::SINGLE_CHARS, deck_qr::PART_CHARS)).then_some(limits);
            match deck_qr::write(text(input, "name"), &document, &covers, &Stored, limits)
                .expect("the lane's payloads write")
            {
                None => Value::Null,
                Some(code) => json!({ "parts": code.parts, "carries": code.carries, "leftOut": code.left_out }),
            }
        }
        "read" => {
            let text = text(input, "text");
            json!({
                "read": read_json(deck_qr::read(text, zlib).as_ref()),
                "codes": read_json(deck_exports::read_codes(text, zlib).as_ref()),
            })
        }
        "codes" => json!({ "codes": read_json(deck_exports::read_codes(text(input, "text"), &Stored).as_ref()) }),
        "parts" => {
            let mut parts = DeckQrParts::default();
            let offers = texts(input, "offers");
            json!({ "answers": offers.into_iter().map(|t| offer_json(parts.offer(t))).collect::<Vec<_>>() })
        }
        "tag" => json!({ "tag": deck_qr::tag(text(input, "payload")) }),
        "grid" => {
            let float = |key: &str| f32::from(i16::try_from(int(input, key)).expect("small"));
            let size = (float("width"), float("height"));
            let count = int(input, "count");
            let least = if input["least"].is_null() { 0.0 } else { float("least") };
            let cols = deck_qr::grid_columns(count, size, float("gap"), float("label"), least);
            json!({ "columns": cols, "side": format!("{:x}", deck_qr::grid_side(count, cols, size, float("gap"), float("label")).to_bits()) })
        }
        other => panic!("no op {other:?}"),
    }
}

/// The rules lane's made-up pool, as `ParityLanes.deckRules` builds it.
fn rules_pool() -> HashMap<i32, Card> {
    let ruled = |id: i32, type_name: &str, frame: &str| Card {
        id: CardId(id),
        name: format!("Card {id}"),
        type_name: type_name.to_string(),
        frame_type: frame.to_string(),
        formats: vec!["TCG".to_string(), "OCG".to_string()],
        tcg_date: Some("2002-03-08".to_string()),
        ocg_date: Some("1999-02-04".to_string()),
        genesys_points: Some(0),
        ..Card::default()
    };
    let cards = vec![
        Card { ocg_ban_status: BanStatus::Limited, ..ruled(1, "Normal Monster", "normal") },
        Card {
            tcg_ban_status: BanStatus::Limited,
            alternate_ids: vec![CardId(2), CardId(3)],
            genesys_points: Some(20),
            ..ruled(2, "Effect Monster", "effect")
        },
        ruled(4, "Link Monster", "link"),
        Card { genesys_points: Some(5), ..ruled(5, "Pendulum Effect Monster", "effect_pendulum") },
        Card { tcg_ban_status: BanStatus::Forbidden, ..ruled(6, "Fusion Monster", "fusion") },
        Card {
            formats: vec!["OCG".to_string()],
            tcg_date: None,
            ocg_date: Some("2019-01-01".to_string()),
            absent_from: ["TCG".to_string()].into_iter().collect(),
            ..ruled(7, "Effect Monster", "effect")
        },
        Card {
            tcg_date: Some("2025-05-01".to_string()),
            ocg_date: Some("2025-01-01".to_string()),
            ..ruled(8, "Effect Monster", "effect")
        },
        ruled(9, "Token", "token"),
        Card { tcg_ban_status: BanStatus::SemiLimited, genesys_points: None, ..ruled(10, "Effect Monster", "effect") },
        Card { genesys_points: Some(1), ..ruled(11, "XYZ Pendulum Effect Monster", "xyz_pendulum") },
        Card { genesys_points: Some(100), ..ruled(12, "Spell Card", "spell") },
        Card { formats: Vec::new(), ..ruled(13, "Synchro Monster", "synchro") },
    ];
    cards.into_iter().flat_map(|card| card.passcodes().into_iter().map(move |p| (p.0, card.clone()))).collect()
}

/// The lane's dated list: card 1 Forbidden, card 12 Limited.
struct Listed;

impl BanSource for Listed {
    fn status_of(&self, card: &Card) -> BanStatus {
        match card.id.0 {
            1 => BanStatus::Forbidden,
            12 => BanStatus::Limited,
            _ => BanStatus::Unlimited,
        }
    }

    fn label(&self) -> Option<&str> {
        Some("Test Lists (TCG)")
    }
}

fn rules_named(label: &str) -> DeckRules {
    let day = |d: &str| Some(d.to_string());
    match label {
        "TCG" => DeckRules::default(),
        "OCG" => DeckRules { format: Format::Ocg, ..DeckRules::default() },
        "TCG then" => DeckRules { as_of: day("2020-06-01"), ..DeckRules::default() },
        "listed" => DeckRules {
            as_of: day("2021-01-01"),
            limits: Some(Box::new(Listed)),
            list_name: day("Test Lists (TCG)"),
            ..DeckRules::default()
        },
        "Genesys" => DeckRules { genesys_cap: Some(100), ..DeckRules::default() },
        "Genesys small" => DeckRules { genesys_cap: Some(10), as_of: day("2024-01-01"), ..DeckRules::default() },
        "noted" => DeckRules { note: day("the lists could not be read"), ..DeckRules::default() },
        other => panic!("no rules {other:?}"),
    }
}

fn validation_json(v: &DeckValidation) -> Value {
    let issues: Vec<Value> = v
        .issues
        .iter()
        .map(|i| {
            json!({
                "severity": if i.severity == IssueSeverity::Error { "ERROR" } else { "WARNING" },
                "message": i.message, "section": i.section.map(neue_core::model::deck::DeckSection::name), "card": i.card.map(|c| c.0),
            })
        })
        .collect();
    json!({ "issues": issues, "isLegal": v.is_legal() })
}

/// `deck-rules`: `DeckRules`, `DeckValidator` and `GenesysRules` over the made-up pool.
pub fn deck_rules(input: &Value) -> Value {
    let pool = rules_pool();
    let cards = |id: CardId| pool.get(&id.0);
    let rules = rules_named(text(input, "rules"));
    let today = "2026-12-14";
    match text(input, "op") {
        "validate" => {
            let deck = deck_of(field(input, "deck"));
            let points = rules.points(&deck, cards).map(|r| {
                json!({
                    "points": r.points, "cap": r.cap, "over": r.over(), "legal": r.legal(), "problems": r.problems,
                    "unknown": r.unknown.iter().map(|c| c.0).collect::<Vec<_>>(),
                    "barred": r.barred.iter().map(|(id, name)| json!([id.0, name])).collect::<Vec<_>>(),
                    "costs": r.costs.iter().map(|c| json!([c.id.0, c.name, c.copies, c.each, c.total()])).collect::<Vec<_>>(),
                })
            });
            json!({ "validation": validation_json(&rules.validate(&deck, cards, today)), "points": points })
        }
        "words" => {
            let standing: Vec<Value> = [1, 2, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13]
                .into_iter()
                .map(|id| {
                    let card = &pool[&id];
                    let st = rules.standing(card, today);
                    json!([id, st.words, st.blocked, rules.copy_limit(card)])
                })
                .collect();
            json!({
                "words": rules.words(), "short": rules.short(None), "short92": rules.short(Some(92)), "tag": rules.tag(None),
                "tag92": rules.tag(Some(92)), "listWord": rules.list_word(), "isDefault": rules.is_default(), "standing": standing,
            })
        }
        other => panic!("no op {other:?}"),
    }
}

/// `base45`: `Base45.encode` and `Base45.decode`.
pub fn base45(input: &Value) -> Value {
    match text(input, "op") {
        "encode" => json!({ "text": b45::encode(&from_hex(text(input, "bytes")).expect("hex")) }),
        "decode" => json!({ "bytes": b45::decode(text(input, "text")).map(|bytes| to_hex(&bytes)) }),
        other => panic!("no op {other:?}"),
    }
}

/// `app-version`: `AppVersion.parse`, `compareTo` and `isNewer`.
pub fn app_version(input: &Value) -> Value {
    match text(input, "op") {
        "parse" => outcome(AppVersion::parse(text(input, "raw")).map(|version| {
            json!({
                "numbers": version.numbers,
                "preRelease": version.pre_release,
                "raw": version.raw,
                "isPreRelease": version.is_pre_release(),
                "isUnknown": version.is_unknown(),
            })
        })),
        "compare" => {
            let left = AppVersion::parse(text(input, "left")).expect("the lane compares versions that parse");
            let signs: Vec<i32> = texts(input, "rights")
                .into_iter()
                .map(|right| {
                    sign(left.compare(&AppVersion::parse(right).expect("the lane compares versions that parse")))
                })
                .collect();
            json!({ "signs": signs })
        }
        "isNewer" => outcome(AppVersion::is_newer(text(input, "current"), text(input, "candidate")).map(Value::from)),
        other => panic!("no op {other:?}"),
    }
}

/// `hand-odds`: `HandOdds.binomial` and `HandOdds.probability`, as bits.
pub fn hand_odds(input: &Value) -> Value {
    match text(input, "op") {
        "binomial" => {
            let n = int(input, "n");
            // `to` can be the largest Int, so the range is counted without stepping past it.
            let values: Vec<Value> =
                (int(input, "from")..=int(input, "to")).map(|k| double_bits(hand::binomial(n, k))).collect();
            json!({ "values": values })
        }
        "probability" => {
            let sizes = field(input, "groupSizes").as_object().expect("groupSizes is an object");
            let sizes: BTreeMap<String, i32> =
                sizes.keys().map(|key| (key.clone(), int(field(input, "groupSizes"), key))).collect();
            let constraints = field(input, "constraints").as_array().expect("constraints is a list");
            let constraints = constraints
                .iter()
                .map(|c| HandConstraint {
                    group_key: text(c, "groupKey").to_string(),
                    min: int(c, "min"),
                    max: int(c, "max"),
                })
                .collect();
            let p =
                hand::probability(&sizes, int(input, "deckSize"), int(input, "handSize"), &HandQuery { constraints });
            json!({ "ok": double_bits(p) })
        }
        other => panic!("no op {other:?}"),
    }
}

/// `sha256`: `Sha256.hex` of bytes and of text.
pub fn sha256(input: &Value) -> Value {
    let hex = if let Some(bytes) = input.get("bytes").and_then(Value::as_str) {
        hashing::hex(&from_hex(bytes).expect("hex"))
    } else if let Some(unit) = input.get("repeat").and_then(Value::as_str) {
        let times = usize::try_from(field(input, "times").as_u64().expect("times is a count"))
            .expect("a count this machine holds");
        hashing::hex(&from_hex(unit).expect("hex").repeat(times))
    } else {
        hashing::hex_text(text(input, "text"))
    };
    json!({ "hex": hex })
}

/// `text-matching`: a name as the pool and the banlists match it, and its words.
pub fn text_matching(input: &Value) -> Value {
    // The fuzzy half's cases (R3) name an op; R1's normalising cases name none.
    if input.get("op").is_some() {
        return crate::search::fuzzy(input);
    }
    let text = text(input, "text");
    json!({ "normalized": text_matching::normalize(text), "tokens": text_matching::tokenize(text) })
}

/// `html-text`: the character references in a page's text decoded.
pub fn html_text(input: &Value) -> Value {
    json!({ "decoded": html_text::decode(text(input, "text")) })
}

/// A status by its Kotlin name.
fn ban_status(name: &str) -> BanStatus {
    [BanStatus::Forbidden, BanStatus::Limited, BanStatus::SemiLimited, BanStatus::Unlimited]
        .into_iter()
        .find(|s| s.name() == name)
        .unwrap_or_else(|| panic!("no status {name:?}"))
}

fn region_named(name: &str) -> Format {
    [Format::Tcg, Format::Ocg].into_iter().find(|f| f.name() == name).unwrap_or_else(|| panic!("no region {name:?}"))
}

/// A list as the lane writes it.
fn limitation_json(l: &LimitationList) -> Value {
    let statuses: Vec<Value> = l.statuses().iter().map(|(n, s)| json!([n, s.name()])).collect();
    json!({
        "region": l.region.name(), "title": l.title, "start": l.start, "end": l.end, "statuses": statuses,
        "prev": l.prev, "next": l.next, "inferred": l.inferred,
    })
}

/// A list from what the lane wrote.
fn limitation_of(v: &Value) -> LimitationList {
    let statuses = field(v, "statuses")
        .as_array()
        .expect("statuses")
        .iter()
        .map(|pair| (pair[0].as_str().expect("a name").to_string(), ban_status(pair[1].as_str().expect("a status"))))
        .collect();
    let mut list = LimitationList::new(
        region_named(text(v, "region")),
        text(v, "title"),
        text(v, "start"),
        v["end"].as_str(),
        statuses,
    );
    list.prev = v["prev"].as_str().map(str::to_string);
    list.next = v["next"].as_str().map(str::to_string);
    list.inferred = texts(v, "inferred").into_iter().map(str::to_string).collect();
    list
}

fn ban_card(id: i32, name: &str, alternates: &[i32]) -> Card {
    Card {
        id: CardId(id),
        name: name.to_string(),
        type_name: "Effect Monster".to_string(),
        frame_type: "effect".to_string(),
        alternate_ids: alternates.iter().map(|a| CardId(*a)).collect(),
        ..Card::default()
    }
}

fn ban_pool() -> Vec<Card> {
    vec![
        ban_card(1001, "Made-up Dragon", &[1002]),
        ban_card(1003, "Fake Spellbook", &[]),
        ban_card(1004, "Mock Monster", &[]),
        ban_card(1005, "Sample Card", &[1006]),
        ban_card(1007, "Unlisted Card", &[]),
        ban_card(1008, "Another Sample", &[]),
        ban_card(1009, "Freed Card", &[]),
        ban_card(1010, "Pot of Fakes", &[]),
    ]
}

/// The pool's name lookup, as the lane's: a name normalised, with two spellings the pool knows another way.
fn ban_lookup<'p>(pool: &'p [Card], name: &str) -> Option<&'p Card> {
    let key = text_matching::normalize(name);
    let alias = match key.as_str() {
        "old dragon name" => Some(1001),
        "sample card alt" => Some(1005),
        _ => None,
    };
    match alias {
        Some(id) => pool.iter().find(|c| c.id == CardId(id)),
        None => pool.iter().find(|c| text_matching::normalize(&c.name) == key),
    }
}

fn spells_json(spells: &[BanSpell]) -> Value {
    spells
        .iter()
        .map(|s| json!({ "status": s.status.name(), "from": s.from, "until": s.until, "lists": s.lists }))
        .collect()
}

fn changes_json(c: Option<&ListChanges>) -> Value {
    c.map_or(Value::Null, |c| {
        let changes: Vec<Value> =
            c.changes.iter().map(|ch| json!([ch.name, ch.before.name(), ch.after.name()])).collect();
        json!({ "from": c.from.title, "to": c.to.title, "changes": changes, "words": banlist_words::changes(c) })
    })
}

const HISTORY_DATES: [&str; 10] = [
    "2018-12-31",
    "2019-01-01",
    "2020-01-19",
    "2020-01-20",
    "2020-04-20",
    "2020-07-19",
    "2020-07-20",
    "2020-10-01",
    "2099-01-01",
    "",
];
const HISTORY_NAMES: [&str; 10] = [
    "Made-up Dragon",
    "made up dragon!",
    "Mock Monster",
    "Pot of Fakes",
    "Never Listed",
    "Sample Card",
    "Freed Card",
    "Old Dragon Name",
    "Unlisted Card",
    "",
];

fn banlist_history(input: &Value) -> Value {
    let lists: Vec<LimitationList> =
        field(input, "lists").as_array().expect("lists").iter().map(limitation_of).collect();
    let h = BanlistHistory::new(region_named(text(input, "region")), &lists);
    let mut pool = ban_pool();
    pool.push(ban_card(2001, "Stranger", &[1002]));
    pool.push(ban_card(2002, "Freed Card", &[]));
    let lookup_pool = ban_pool();
    let lookup = |name: &str| ban_lookup(&lookup_pool, name);
    let named: Vec<Option<&str>> =
        ["july 2020 lists (tcg)", "  April 2020 Lists (TCG) ", "April 2020 Lists (OCG)", "Nothing", ""]
            .iter()
            .map(|t| h.named(t).map(|l| l.title.as_str()))
            .collect();
    let changes: Vec<Value> = [
        ("2020-01-20", "2020-07-20"),
        ("2018-01-01", "2020-05-01"),
        ("2020-04-20", "2020-04-21"),
        ("2020-10-01", "2020-01-20"),
        ("2019-06-01", "2099-01-01"),
    ]
    .iter()
    .map(|(a, b)| changes_json(h.changes(a, b).as_ref()))
    .collect();
    let status_of: Vec<Option<&str>> = HISTORY_NAMES
        .iter()
        .flat_map(|n| HISTORY_DATES.iter().map(|d| h.status_of(n, d).map(BanStatus::name)))
        .collect();
    let status_of_card: Vec<Option<&str>> = pool
        .iter()
        .flat_map(|c| {
            HISTORY_DATES.iter().flat_map(|d| {
                [
                    h.status_of_card(c, d, None).map(BanStatus::name),
                    h.status_of_card(c, d, Some(&lookup)).map(BanStatus::name),
                ]
            })
        })
        .collect();
    let history_of: Vec<Value> = HISTORY_NAMES.iter().map(|n| spells_json(&h.history_of(n))).collect();
    // One set of names resolved for every card, as one lookup keeps them in Kotlin.
    let reached = Reached::default();
    let history_of_card: Vec<Value> = pool
        .iter()
        .flat_map(|c| [None, Some((&lookup as &Lookup<'_>, &reached))].map(|l| spells_json(&h.history_of_card(c, l))))
        .collect();
    let lines: Vec<Option<String>> = HISTORY_NAMES.iter().map(|n| banlist_words::line(&h.history_of(n))).collect();
    let histories: Vec<String> = HISTORY_NAMES.iter().map(|n| banlist_words::history(n, &h.history_of(n))).collect();
    json!({
        "lists": h.lists().iter().map(limitation_json).collect::<Vec<_>>(),
        "isEmpty": h.is_empty(),
        "latest": h.latest().map(|l| l.title.as_str()),
        "asOf": HISTORY_DATES.iter().map(|d| h.as_of(d).map(|l| l.title.as_str())).collect::<Vec<_>>(),
        "named": named,
        "changes": changes,
        "statusOf": status_of,
        "statusOfCard": status_of_card,
        "historyOf": history_of,
        "historyOfCard": history_of_card,
        "lines": lines,
        "histories": histories,
    })
}

fn banlist_list(input: &Value) -> Value {
    let l = limitation_of(field(input, "list"));
    let pool = ban_pool();
    let lookup = |name: &str| ban_lookup(&pool, name);
    let m = l.matched(&lookup);
    let probes = [
        "Made-up Dragon",
        "made up dragon",
        "MADE-UP DRAGON!",
        "Freed Card",
        "Unknown",
        "",
        "Fake  Spellbook",
        "Sample Card Alt",
    ];
    let mut cards = ban_pool();
    cards.extend([
        ban_card(9999, "Stranger", &[1002]),
        ban_card(9998, "Freed Card", &[]),
        ban_card(9997, "sample card", &[]),
    ]);
    let statuses = [BanStatus::Forbidden, BanStatus::Limited, BanStatus::SemiLimited, BanStatus::Unlimited];
    let many: Vec<String> = (1..=35).map(|i| format!("Name {i}")).collect();
    json!({
        "statusOf": probes.iter().map(|p| l.status_of(p).name()).collect::<Vec<_>>(),
        "names": probes.iter().map(|p| l.names(p)).collect::<Vec<_>>(),
        "at": statuses.iter().map(|s| l.at(*s)).collect::<Vec<_>>(),
        "inForce": (["2025-04-06", "2025-04-07", "2025-05-01", "2025-07-06", "2025-07-07", "2030-01-01", ""]
            .iter()
            .map(|d| l.in_force(d))
            .collect::<Vec<_>>()),
        "byCard": m.by_card.iter().map(|(id, s)| json!([id.0, s.name()])).collect::<Vec<_>>(),
        "unmatched": m.unmatched,
        "cardStatus": cards.iter().flat_map(|c| [m.status_of(c).name(), l.status_of_card(c).name()]).collect::<Vec<_>>(),
        "label": m.label(),
        "header": banlist_words::header(&l),
        "body": banlist_words::body(&l, &[]),
        "bodyUnmatched": banlist_words::body(&l, &m.unmatched),
        "bodyMany": banlist_words::body(&l, &many),
        "bodyThirty": banlist_words::body(&l, &many[..30]),
    })
}

fn banlist_words_case() -> Value {
    let spell = |status, from: &str, until: Option<&str>, lists: &[&str]| BanSpell {
        status,
        from: from.to_string(),
        until: until.map(str::to_string),
        lists: lists.iter().map(|l| (*l).to_string()).collect(),
    };
    let spells = vec![
        spell(BanStatus::Limited, "2019-01-01", Some("2021-06-01"), &["A", "B", "C"]),
        spell(BanStatus::Unlimited, "2021-06-01", Some("2022-01-01"), &["D"]),
        spell(BanStatus::Forbidden, "2022-01-01", Some("2022-03-01"), &["E"]),
        spell(BanStatus::SemiLimited, "1999-04-01", Some("2001-04-01"), &["F", "G"]),
        spell(BanStatus::Limited, "2023-01-01", None, &["H"]),
        spell(BanStatus::SemiLimited, "??", Some("2024"), &["I"]),
    ];
    let unlimited: Vec<BanSpell> = spells.iter().filter(|s| s.status == BanStatus::Unlimited).cloned().collect();
    let sample = sample_list();
    let mut open = sample.clone();
    open.end = None;
    let mut odd = sample.clone();
    odd.start = "soon".to_string();
    odd.end = Some("2025-13-40".to_string());
    let mut inferred = sample.clone();
    inferred.inferred = vec!["Zeta Card".to_string(), "alpha Card".to_string(), "Beta Card".to_string()];
    let empty = LimitationList::new(Format::Ocg, "Empty Lists (OCG)", "2020-01-01", None, Vec::new());
    let mut other = sample.clone();
    other.title = "Other Lists (TCG)".to_string();
    json!({
        "status": ([BanStatus::Forbidden, BanStatus::Limited, BanStatus::SemiLimited, BanStatus::Unlimited].map(banlist_words::status)),
        "line": banlist_words::line(&spells),
        "lineNone": banlist_words::line(&unlimited),
        "lineEmpty": banlist_words::line(&[]),
        "history": banlist_words::history("Made-up Dragon", &spells),
        "historyEmpty": banlist_words::history("Made-up Dragon", &[]),
        "span": ([&sample, &open, &odd].map(banlist_words::span)),
        "bodyInferred": banlist_words::body(&inferred, &[]),
        "bodyEmpty": banlist_words::body(&empty, &[]),
        "sameList": banlist_words::changes(&banlists::changes(&sample, &sample)),
        "nothingMoved": banlist_words::changes(&banlists::changes(&sample, &other)),
    })
}

/// The lane's sample list, as `ParityLanes.kt` makes it.
fn sample_list() -> LimitationList {
    let statuses = [
        ("Made-up Dragon", BanStatus::Forbidden),
        ("Fake Spellbook", BanStatus::Limited),
        ("Mock Monster", BanStatus::SemiLimited),
        ("Freed Card", BanStatus::Unlimited),
        ("Old Dragon Name", BanStatus::Limited),
        ("Nobody Knows", BanStatus::Forbidden),
        ("SAMPLE CARD!", BanStatus::SemiLimited),
        ("made up dragon", BanStatus::Limited),
        ("Sample Card Alt", BanStatus::Forbidden),
    ];
    LimitationList::new(
        Format::Tcg,
        "April 2025 Lists (TCG)",
        "2025-04-07",
        Some("2025-07-06"),
        statuses.iter().map(|(n, s)| ((*n).to_string(), *s)).collect(),
    )
}

/// `banlists`: pages read, dates, lists matched to a pool, a region's history and the words.
pub fn banlists(input: &Value) -> Value {
    match text(input, "op") {
        "read" => {
            let (title, page) = (text(input, "title"), text(input, "wikitext"));
            let region = input["region"].as_str().map(region_named);
            let outcome = banlists::read(title, page, region);
            json!({
                "list": outcome.list.as_ref().map_or(Value::Null, limitation_json),
                "problem": outcome.problem,
                "parsed": banlists::parse(title, page, region).map(|l| l.title),
            })
        }
        "date" => json!({ "date": banlists::date(text(input, "value")) }),
        "fromTitle" => json!({ "date": banlists::from_title(text(input, "title")) }),
        "list" => banlist_list(input),
        "history" => banlist_history(input),
        "words" => banlist_words_case(),
        other => panic!("no op {other:?}"),
    }
}

fn doc_json(doc: Option<&BanlistDoc>) -> Value {
    doc.map_or(Value::Null, |d| {
        json!({
            "version": d.version, "region": d.region.name(),
            "lists": d.lists.iter().map(limitation_json).collect::<Vec<_>>(),
            "unreadable": d.unreadable.iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>(),
            "fetched": d.fetched.iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>(),
            "checked": d.checked,
        })
    })
}

fn doc_of(v: &Value) -> Option<BanlistDoc> {
    if v.is_null() {
        return None;
    }
    let pairs = |key: &str| field(v, key).as_array().expect("pairs").clone();
    Some(BanlistDoc {
        version: int(v, "version"),
        region: region_named(text(v, "region")),
        lists: field(v, "lists").as_array().expect("lists").iter().map(limitation_of).collect(),
        unreadable: pairs("unreadable")
            .iter()
            .map(|p| (p[0].as_str().expect("a title").to_string(), p[1].as_str().expect("why").to_string()))
            .collect(),
        fetched: pairs("fetched")
            .iter()
            .map(|p| (p[0].as_str().expect("a title").to_string(), p[1].as_i64().expect("a time")))
            .collect(),
        checked: field(v, "checked").as_i64().expect("checked"),
    })
}

fn owned_texts(v: &Value, key: &str) -> Vec<String> {
    texts(v, key).into_iter().map(str::to_string).collect()
}

fn members_json(m: Option<Members>) -> Value {
    m.map_or(Value::Null, |m| json!({ "titles": m.titles, "next": m.continue_from }))
}

fn region_cards() -> Vec<Card> {
    let card = |id: i32, name: &str, formats: &[&str], absent: &[&str]| Card {
        id: CardId(id),
        name: name.to_string(),
        type_name: "Trap Card".to_string(),
        frame_type: "trap".to_string(),
        formats: formats.iter().map(|f| (*f).to_string()).collect(),
        absent_from: absent.iter().map(|a| (*a).to_string()).collect(),
        ..Card::default()
    };
    vec![
        card(1, "Snare Lover", &["OCG", "Master Duel"], &[]),
        card(2, "Only OCG", &["OCG"], &[]),
        card(3, "Only TCG", &["TCG"], &[]),
        card(4, "Unknown Card", &["OCG"], &[]),
        card(5, "Only OCG", &[], &[]),
        card(6, "Only OCG", &["OCG"], &["TCG"]),
        card(7, "Only OCG", &["OCG"], &["Speed"]),
        card(8, "Only TCG", &["Master Duel"], &[]),
        card(9, "Both Card", &["Speed Duel"], &[]),
        card(10, "ONLY ocg!", &["tcg"], &[]),
        card(11, "Spaced Name (card)", &["Rush"], &[]),
    ]
}

/// The plan lane's addresses and constants.
fn plan_addresses() -> Value {
    let owned = |names: &[&str]| names.iter().map(|n| (*n).to_string()).collect::<Vec<String>>();
    let regions = [Format::Tcg, Format::Ocg];
    let batches: Vec<Vec<String>> = vec![
        Vec::new(),
        owned(&["April 2025 Lists (TCG)"]),
        owned(&["A & B", "C#D", "\u{dc}ber Lists"]),
        (1..=50).map(|i| format!("Page {i}")).collect(),
        (1..=51).map(|i| format!("Page {i}")).collect(),
    ];
    json!({
        "category": regions.map(banlist_store::category),
        "categoryUrl": regions
            .iter()
            .flat_map(|r| [banlist_store::category_url(*r, None), banlist_store::category_url(*r, Some("page|4f43 & more"))])
            .collect::<Vec<_>>(),
        "pagesUrl": batches.iter().map(|b| banlist_store::pages_url(b)).collect::<Vec<_>>(),
        "pageUrl": banlist_store::page_url("April 2025 Lists (TCG)"),
        "batch": banlist_store::BATCH,
        "regionCategoryUrl": [
            region_check::category_url(region_check::TCG_CATEGORY, None),
            region_check::category_url(region_check::OCG_CATEGORY, Some("page|abc")),
        ],
        "file": regions.map(banlist_store::file),
        "api": yugipedia::API,
        "attribution": yugipedia::ATTRIBUTION,
        "week": banlist_store::WEEK_MS,
        "version": banlist_store::VERSION,
        "regionFile": region_check::FILE,
        "maxPages": region_check::MAX_PAGES,
        "regionWeek": region_check::WEEK_MS,
    })
}

/// `banlist-plan`: what a refresh asks for and keeps, Yugipedia's addresses and answers, and the region check.
pub fn banlist_plan(input: &Value) -> Value {
    let owned = |names: &[&str]| names.iter().map(|n| (*n).to_string()).collect::<Vec<String>>();
    match text(input, "op") {
        "stale" => {
            let doc = doc_of(field(input, "doc"));
            let nows: Vec<i64> =
                field(input, "nows").as_array().expect("nows").iter().map(|n| n.as_i64().expect("a time")).collect();
            json!({ "stale": nows.iter().map(|now| banlist_store::stale(doc.as_ref(), *now)).collect::<Vec<_>>() })
        }
        "pages" => {
            let doc = doc_of(field(input, "doc"));
            let titles = owned_texts(input, "titles");
            let now = field(input, "now").as_i64().expect("now");
            json!({ "pages": banlist_store::pages(doc.as_ref(), &titles, text(input, "today"), now) })
        }
        "merge" => {
            let doc = doc_of(field(input, "doc"));
            let titles = (!field(input, "titles").is_null()).then(|| owned_texts(input, "titles"));
            let read: Vec<LimitationList> =
                field(input, "read").as_array().expect("read").iter().map(limitation_of).collect();
            let failed: Vec<(String, String)> = field(input, "failed")
                .as_array()
                .expect("failed")
                .iter()
                .map(|p| (p[0].as_str().expect("a title").to_string(), p[1].as_str().expect("why").to_string()))
                .collect();
            let now = field(input, "now").as_i64().expect("now");
            let region = region_named(text(input, "region"));
            json!({ "doc": doc_json(Some(&banlist_store::merge(doc.as_ref(), region, titles.as_deref(), &read, &failed, now))) })
        }
        "addresses" => plan_addresses(),
        "title" => json!({ "title": yugipedia::title(text(input, "page")) }),
        "members" => {
            let answer = text(input, "json");
            json!({
                "lists": members_json(banlist_store::members(answer)),
                "all": members_json(banlist_store::members_kept(answer, |_| true)),
            })
        }
        "pagesAnswer" => json!({ "pages": banlist_store::pages_answer(text(input, "json")) }),
        "confirm" => {
            let names = match int(input, "which") {
                0 => RegionNames::new(
                    &owned(&["Snare Lover", "Both Card (card)", "Only TCG", "  Spaced Name  "]),
                    &owned(&["Snare Lover", "Both Card", "Only OCG", "Spaced Name"]),
                ),
                1 => RegionNames::new(&[], &owned(&["Only OCG"])),
                _ => RegionDoc { tcg: owned(&["Only TCG"]), ocg: owned(&["Only OCG"]), ..RegionDoc::default() }.names(),
            };
            let cards: Vec<Value> = region_cards()
                .iter()
                .map(|card| {
                    let out = names.confirm(card);
                    let absent = out.as_ref().unwrap_or(card).absent_from.iter().collect::<Vec<_>>();
                    json!({ "changed": out.is_some(), "absentFrom": absent })
                })
                .collect();
            json!({ "isEmpty": names.is_empty(), "cards": cards })
        }
        "keys" => {
            let names = [
                "Pale Conjurer (card)",
                "  Pale Conjurer (card)  ",
                "Name (card) (card)",
                "(card)",
                " (card)",
                "Snare Lover",
                "SNARE LOVER!",
                "Name(card)",
                "Name (Card)",
                "",
            ];
            json!({ "keys": names.map(region_check::key) })
        }
        "regionDoc" => {
            let doc = RegionDoc {
                version: 1,
                checked: field(input, "checked").as_i64().expect("checked"),
                tcg: owned_texts(input, "tcg"),
                ocg: owned_texts(input, "ocg"),
            };
            let nows: Vec<i64> =
                field(input, "nows").as_array().expect("nows").iter().map(|n| n.as_i64().expect("a time")).collect();
            json!({ "stale": nows.iter().map(|now| doc.stale(*now)).collect::<Vec<_>>(), "isEmpty": doc.names().is_empty() })
        }
        other => panic!("no op {other:?}"),
    }
}

/// `decks`: a decklist's sections, its copies of a card, and one section replaced.
pub fn decks(input: &Value) -> Value {
    let d = deck_of(field(input, "deck"));
    let sections: Vec<Vec<i32>> =
        DeckSection::ENTRIES.iter().map(|s| d.section(*s).iter().map(|id| id.0).collect()).collect();
    let copies: Vec<usize> = [-1, 0, 1, 2, 3, 4, 5, 9, i32::MAX].iter().map(|id| d.copies_of(CardId(*id))).collect();
    let with: Vec<Value> = DeckSection::ENTRIES
        .iter()
        .flat_map(|s| [deck_json(&d.with(*s, vec![CardId(7), CardId(7)])), deck_json(&d.with(*s, Vec::new()))])
        .collect();
    json!({
        "sections": sections, "copies": copies, "total": d.total_cards(), "isEmpty": d.is_empty(), "with": with,
        "equalsEmpty": d == Deck::default(), "maxCopies": Deck::MAX_COPIES,
    })
}
