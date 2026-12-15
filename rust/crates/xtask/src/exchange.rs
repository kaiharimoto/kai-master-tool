//! `cargo xtask exchange --write <folder> | --read <folder>`: the database files Rust and the Kotlin app hand each
//! other (`docs/rust/R2.md`), §3's second condition: each reads what the other wrote.
//!
//! Both write the made-up cards and decks of `fixtures/exchange/store.json`. `--write` makes `rust-wrote.db` in the
//! folder as the preview makes its own file (made new and stamped, the pool through `cards::replace_all`, the decks
//! through `decks`), for `RustExchangeTest` to read with the Kotlin app's own driver. `--read` finds every
//! `kotlin-wrote.db` below the folder, reads each through `read_copy` (never writing a byte of it), checks it whole,
//! and holds what it reads to the fixture's `expect`.

use std::fs;
use std::path::{Path, PathBuf};

use neue_core::json::{self, Element, Object};
use neue_core::kotlin;
use neue_core::model::card::Format;
use neue_core::model::card::{Attribute, BanStatus, Card, CardId};
use neue_core::model::deck::Deck;
use neue_core::stored::documents;
use neue_store::{cards, decks, prefs, schema};
use rusqlite::Connection;
use serde_json::{Value, json};
use std::collections::BTreeMap;

use crate::args::{Args, Takes};
use crate::repository;

/// The fixture, below the repository.
const FIXTURE: &str = "fixtures/exchange/store.json";

/// The file Rust writes, and the file Kotlin writes.
const RUST_WROTE: &str = "rust-wrote.db";
const KOTLIN_WROTE: &str = "kotlin-wrote.db";

/// Writes Rust's file into a folder, or reads every file Kotlin wrote below one.
///
/// # Errors
///
/// An argument it does not take, a fixture it cannot read, a file already there or not found, SQLite failing, or a
/// file that does not read as the fixture says.
pub fn run(args: &[String]) -> Result<(), String> {
    let args = Args::read("exchange", args, &[("--write", Takes::One), ("--read", Takes::One)])?;
    let text = fs::read_to_string(repository().join(FIXTURE)).map_err(|e| format!("{FIXTURE}: {e}"))?;
    let fixture: Value = serde_json::from_str(&text).map_err(|e| format!("{FIXTURE}: {e}"))?;
    match (args.one("--write"), args.one("--read")) {
        (Some(folder), None) => {
            let file = Path::new(folder).join(RUST_WROTE);
            write(&fixture, &file)?;
            let read = read(&mut Connection::open(&file).map_err(|e| e.to_string())?)?;
            same(&fixture["expect"], &read, &file)?;
            println!("exchange: Rust wrote {} and reads it as the fixture says", file.display());
            Ok(())
        }
        (None, Some(folder)) => {
            let files = found(Path::new(folder), KOTLIN_WROTE)?;
            if files.is_empty() {
                return Err(format!("no {KOTLIN_WROTE} below {folder}"));
            }
            for file in &files {
                let mut copy = neue_store::read_copy(file).map_err(|e| format!("{}: {e}", file.display()))?;
                let integrity: String = copy
                    .query_row("PRAGMA integrity_check", [], |row| row.get(0))
                    .map_err(|e| format!("{}: {e}", file.display()))?;
                if integrity != "ok" {
                    return Err(format!("{}: not whole: {integrity}", file.display()));
                }
                let found_version = Connection::open_with_flags(file, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
                    .and_then(|file| schema::version(&file))
                    .map_err(|e| format!("{}: {e}", file.display()))?;
                if found_version != schema::VERSION {
                    return Err(format!(
                        "{}: version {found_version}, and Kotlin writes {}",
                        file.display(),
                        schema::VERSION
                    ));
                }
                same(&fixture["expect"], &read(&mut copy)?, file)?;
                println!("exchange: Rust read {} as the fixture says", file.display());
            }
            Ok(())
        }
        _ => Err("usage: cargo xtask exchange --write <folder> | --read <folder>".to_string()),
    }
}

/// Every file named `name` below `folder`, in order.
fn found(folder: &Path, name: &str) -> Result<Vec<PathBuf>, String> {
    let mut out = Vec::new();
    let mut entries: Vec<PathBuf> = fs::read_dir(folder)
        .map_err(|e| format!("{}: {e}", folder.display()))?
        .map(|entry| entry.map(|entry| entry.path()).map_err(|e| e.to_string()))
        .collect::<Result<_, _>>()?;
    entries.sort();
    for path in entries {
        if path.is_dir() {
            out.extend(found(&path, name)?);
        } else if path.file_name().is_some_and(|file| file == name) {
            out.push(path);
        }
    }
    Ok(out)
}

fn text(v: &Value, key: &str) -> Result<String, String> {
    v.get(key).and_then(Value::as_str).map(str::to_string).ok_or_else(|| format!("{key:?} is not text in {v}"))
}

fn optional_text(v: &Value, key: &str) -> Option<String> {
    v.get(key).and_then(Value::as_str).map(str::to_string)
}

fn optional_int(v: &Value, key: &str) -> Result<Option<i32>, String> {
    v.get(key)
        .and_then(Value::as_i64)
        .map(|n| i32::try_from(n).map_err(|_| format!("{key:?} is past 32 bits in {v}")))
        .transpose()
}

fn ids(v: &Value) -> Result<Vec<CardId>, String> {
    v.as_array()
        .ok_or_else(|| format!("{v} is not a list"))?
        .iter()
        .map(|id| {
            id.as_i64().and_then(|n| i32::try_from(n).ok()).map(CardId).ok_or_else(|| format!("{id} is not a passcode"))
        })
        .collect()
}

fn strings(v: &Value) -> Result<Vec<String>, String> {
    v.as_array()
        .ok_or_else(|| format!("{v} is not a list"))?
        .iter()
        .map(|s| s.as_str().map(str::to_string).ok_or_else(|| format!("{s} is not text")))
        .collect()
}

fn card(c: &Value) -> Result<Card, String> {
    let attribute = text(c, "attribute")?;
    let status = |key: &str| -> Result<BanStatus, String> {
        let name = text(c, key)?;
        BanStatus::value_of(&name).ok_or_else(|| format!("{name:?} is not a status"))
    };
    Ok(Card {
        id: CardId(optional_int(c, "id")?.ok_or("a card has no id")?),
        name: text(c, "name")?,
        type_name: text(c, "type")?,
        frame_type: text(c, "frameType")?,
        description: text(c, "description")?,
        race: optional_text(c, "race"),
        attribute: Attribute::value_of(&attribute).ok_or_else(|| format!("{attribute:?} is not an attribute"))?,
        atk: optional_int(c, "atk")?,
        def: optional_int(c, "def")?,
        level: optional_int(c, "level")?,
        link_value: optional_int(c, "linkValue")?,
        link_markers: strings(&c["linkMarkers"])?,
        pendulum_scale: optional_int(c, "pendulumScale")?,
        archetype: optional_text(c, "archetype"),
        image_url: optional_text(c, "imageUrl"),
        image_url_small: optional_text(c, "imageUrlSmall"),
        tcg_ban_status: status("tcgBanStatus")?,
        ocg_ban_status: status("ocgBanStatus")?,
        alternate_ids: ids(&c["alternateIds"])?,
        konami_id: optional_int(c, "konamiId")?,
        tcg_date: optional_text(c, "tcgDate"),
        ocg_date: optional_text(c, "ocgDate"),
        formats: strings(&c["formats"])?,
        genesys_points: optional_int(c, "genesysPoints")?,
        ..Card::default()
    })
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

/// A payload as the fixture gives it, read as the app reads one.
fn payload(v: &Value) -> Result<Option<Object>, String> {
    if v.is_null() {
        return Ok(None);
    }
    match json::parse_strict(&v.to_string()).map_err(|e| format!("{v}: {e:?}"))? {
        Element::Object(object) => Ok(Some(object)),
        _ => Err(format!("{v} is not an object")),
    }
}

fn number(v: &Value, key: &str) -> Result<i64, String> {
    v.get(key).and_then(Value::as_i64).ok_or_else(|| format!("{key:?} is not a number in {v}"))
}

/// The fixture's writes, as the preview makes them, into a new database at `file`.
fn write(fixture: &Value, file: &Path) -> Result<(), String> {
    if file.exists() {
        return Err(format!("{} is already there", file.display()));
    }
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    }
    let sqlite = |e: rusqlite::Error| format!("{}: {e}", file.display());
    let mut connection = Connection::open(file).map_err(sqlite)?;
    schema::bring_up(&mut connection).map_err(|e| format!("{}: {e}", file.display()))?;
    let pool = &fixture["pool"];
    let pool_cards =
        pool["cards"].as_array().ok_or("the pool has no cards")?.iter().map(card).collect::<Result<Vec<_>, _>>()?;
    cards::replace_all(&mut connection, &pool_cards, number(pool, "now")?).map_err(sqlite)?;
    let writes = &fixture["decks"];
    for save in writes["saves"].as_array().ok_or("no saves")? {
        let deck = Deck { main: ids(&save["main"])?, extra: ids(&save["extra"])?, side: ids(&save["side"])? };
        let extended = payload(&save["extended"])?;
        decks::save(
            &connection,
            &text(save, "id")?,
            &text(save, "name")?,
            &deck,
            extended.as_ref(),
            &text(save, "notes")?,
            number(save, "now")?,
        )
        .map_err(|e| format!("{}: {e:?}", file.display()))?;
    }
    for rename in writes["renames"].as_array().ok_or("no renames")? {
        decks::rename(&connection, &text(rename, "id")?, &text(rename, "name")?, number(rename, "now")?)
            .map_err(sqlite)?;
    }
    for id in writes["deletes"].as_array().ok_or("no deletes")? {
        decks::delete(&connection, id.as_str().ok_or("a delete is not an id")?).map_err(sqlite)?;
    }
    write_prefs(&connection, &fixture["prefs"]).map_err(|e| format!("{}: {e}", file.display()))?;
    connection.close().map_err(|(_, e)| sqlite(e))
}

/// The settings: each typed document read as the preview reads it and saved as it saves it; a raw row as it is.
fn write_prefs(connection: &Connection, given: &Value) -> Result<(), String> {
    let typed = &given["typed"];
    let text = |key: &str| typed[key].to_string();
    let saved = |e: prefs::SaveError| format!("a settings document was not saved: {e:?}");
    let ui = documents::neue_ui(Some(&text(documents::NEUE_UI)));
    let webs = documents::webs(Some(&text(documents::WEBS)));
    let prep = documents::prep(Some(&text(documents::PREP)));
    if !(ui.readable && webs.readable && prep.readable) {
        return Err("a typed settings document in the fixture does not read".to_string());
    }
    prefs::save_neue_ui(connection, &ui.value).map_err(saved)?;
    prefs::save_webs(connection, &webs.value).map_err(saved)?;
    prefs::save_prep(connection, &prep.value).map_err(saved)?;
    let classic = &typed[documents::CLASSIC_UI];
    let format = match classic["format"].as_str() {
        Some("OCG") => Format::Ocg,
        Some("TCG") => Format::Tcg,
        other => return Err(format!("the fixture's format {other:?} is not one")),
    };
    let search = classic["searchEffects"].as_bool().ok_or("the fixture's effect search is not true or false")?;
    prefs::save_classic_choices(connection, format, search).map_err(saved)?;
    let record =
        documents::pool_record(Some(&text(documents::POOL))).ok_or("the fixture's pool record does not read")?;
    prefs::save_pool_record(connection, &record).map_err(saved)?;
    for (key, value) in given["raw"].as_object().ok_or("no raw rows")? {
        prefs::upsert(connection, key, value.as_str().ok_or("a raw row is not text")?).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Every leaf of a written document by its dotted place, an array whole, as `JsonElement.toString()` writes it.
fn leaves(element: &Element, prefix: &str, out: &mut BTreeMap<String, String>) {
    match element {
        Element::Object(object) => {
            for (key, value) in object.entries() {
                leaves(value, &if prefix.is_empty() { key.to_string() } else { format!("{prefix}.{key}") }, out);
            }
        }
        other => {
            out.insert(prefix.to_string(), json::to_text(other));
        }
    }
}

/// The leaves `written` holds that differ from `empty`'s.
fn changed(written: &str, empty: &str) -> Result<Value, String> {
    let of = |text: &str| -> Result<BTreeMap<String, String>, String> {
        let mut out = BTreeMap::new();
        leaves(&json::parse_strict(text).map_err(|e| format!("{e:?}"))?, "", &mut out);
        Ok(out)
    };
    let (mine, base) = (of(written)?, of(empty)?);
    let mut keys: Vec<&String> = mine.keys().chain(base.keys()).collect();
    keys.sort_by(|a, b| kotlin::compare(a, b));
    keys.dedup();
    Ok(Value::Object(
        keys.into_iter()
            .filter(|k| mine.get(*k) != base.get(*k))
            .map(|k| (k.clone(), Value::String(mine.get(k).cloned().unwrap_or_else(|| "absent".to_string()))))
            .collect(),
    ))
}

/// Every settings row: its keys, each typed document as the preview reads it, and each other row as it is.
fn read_prefs(connection: &Connection) -> Result<Value, String> {
    let sqlite = |e: rusqlite::Error| e.to_string();
    let written = |e: neue_core::kotlinx::Failure| e.to_string();
    let keys = prefs::keys(connection).map_err(sqlite)?;
    let ui = documents::neue_ui_text(&prefs::neue_ui(connection).map_err(sqlite)?.value).map_err(written)?;
    let ui_empty = documents::neue_ui_text(&documents::default_preferences()).map_err(written)?;
    let webs = documents::webs_text(&prefs::webs(connection).map_err(sqlite)?.value).map_err(written)?;
    let webs_empty = documents::webs_text(&documents::webs(None).value).map_err(written)?;
    let prep = documents::prep_text(&prefs::prep(connection).map_err(sqlite)?.value).map_err(written)?;
    let prep_empty = documents::prep_text(&documents::prep(None).value).map_err(written)?;
    let pool = match prefs::pool_record(connection).map_err(sqlite)? {
        Some(record) => changed(&documents::pool_record_text(&record).map_err(written)?, "{}")?,
        None => Value::Null,
    };
    let classic = prefs::classic_ui(connection).map_err(sqlite)?.value;
    let typed = [documents::NEUE_UI, documents::WEBS, documents::PREP, documents::POOL, documents::CLASSIC_UI];
    let mut raw = serde_json::Map::new();
    for key in keys.iter().filter(|k| !typed.contains(&k.as_str())) {
        raw.insert(key.clone(), Value::from(prefs::get(connection, key).map_err(sqlite)?));
    }
    Ok(json!({
        "keys": keys,
        "typed": {
            documents::NEUE_UI: changed(&ui, &ui_empty)?,
            documents::WEBS: changed(&webs, &webs_empty)?,
            documents::PREP: changed(&prep, &prep_empty)?,
            documents::POOL: pool,
            documents::CLASSIC_UI: { "format": classic.format.serial_name(), "searchEffects": classic.search_effects },
        },
        "raw": raw,
    }))
}

/// What the preview finds in a database: its version, the pool and the library.
fn read(connection: &mut Connection) -> Result<Value, String> {
    let sqlite = |e: rusqlite::Error| e.to_string();
    let (count, saved) = cards::status(connection).map_err(sqlite)?;
    let library = decks::all(connection)
        .map_err(sqlite)?
        .iter()
        .map(|s| {
            let n = |ids: &[CardId]| ids.iter().map(|id| id.0).collect::<Vec<_>>();
            let extended = match &s.extended {
                Some(object) => serde_json::from_str(&json::to_text(&Element::Object(object.clone())))
                    .map_err(|e| format!("a payload Rust wrote is not JSON: {e}"))?,
                None => Value::Null,
            };
            Ok(json!({
                "id": s.entry.id, "name": s.entry.name, "main": n(&s.entry.deck.main), "extra": n(&s.entry.deck.extra),
                "side": n(&s.entry.deck.side), "notes": s.entry.notes, "extended": extended,
                "created": s.entry.created_at, "updated": s.entry.updated_at,
            }))
        })
        .collect::<Result<Vec<Value>, String>>()?;
    Ok(json!({
        "userVersion": schema::version(connection).map_err(sqlite)?,
        "cards": cards::all(connection).map_err(sqlite)?.iter().map(card_json).collect::<Vec<_>>(),
        "count": count,
        "saved": saved,
        "decks": library,
        "prefs": read_prefs(connection)?,
    }))
}

fn same(expect: &Value, read: &Value, file: &Path) -> Result<(), String> {
    if expect == read {
        return Ok(());
    }
    let keys = ["userVersion", "cards", "count", "saved", "decks", "prefs"];
    let differ: Vec<&str> = keys.iter().copied().filter(|key| expect[key] != read[key]).collect();
    Err(format!(
        "{} does not read as the fixture says ({}):\n  expected {}\n  found    {}",
        file.display(),
        differ.join(", "),
        serde_json::to_string(expect).unwrap_or_default(),
        serde_json::to_string(read).unwrap_or_default()
    ))
}
