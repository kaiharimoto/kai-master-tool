//! `stored-schema` and `stored-docs`' runners: the stored documents' generated types and their reading, as
//! `ParityStored.kt` asks them of Kotlin.

use std::collections::BTreeMap;

use crate::sums as sha256;
use neue_core::json::{self, Element};
use neue_core::kotlin;
use neue_core::stored::{documents, generated};
use serde_json::{Value, json};

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or_else(|| panic!("{key:?} is not text: {v}"))
}

/// `stored-schema`: each class's least document, read and written again with every default by its generated type.
pub fn stored_schema(input: &Value) -> Value {
    let mut defaults = serde_json::Map::new();
    for class in input["classes"].as_array().expect("classes") {
        let name = text(class, "name");
        let written = generated::defaults_of(name, text(class, "minimal"))
            .unwrap_or_else(|| panic!("no generated type for {name}"))
            .unwrap_or_else(|failure| format!("fails: {failure}"));
        defaults.insert(name.to_string(), Value::String(written));
    }
    json!({ "defaults": defaults })
}

/// What the app writes back for a stored text: whether it read (none for Prep, which does not say), and the text.
fn written(doc: &str, stored: &str) -> (Value, Option<String>) {
    let failure = |e: neue_core::kotlinx::Failure| panic!("a document did not write: {e}");
    match doc {
        documents::NEUE_UI => {
            let read = documents::neue_ui(Some(stored));
            (Value::Bool(!read.readable), Some(documents::neue_ui_text(&read.value).unwrap_or_else(failure)))
        }
        documents::WEBS => {
            let read = documents::webs(Some(stored));
            (Value::Bool(!read.readable), Some(documents::webs_text(&read.value).unwrap_or_else(failure)))
        }
        documents::PREP => {
            (Value::Null, Some(documents::prep_text(&documents::prep(Some(stored)).value).unwrap_or_else(failure)))
        }
        documents::CLASSIC_UI => {
            let read = documents::classic_ui(Some(stored));
            let used = json!({ "format": read.value.format.serial_name(), "searchEffects": read.value.search_effects });
            (
                Value::Bool(!read.readable),
                Some(
                    json::write(&json::parse_strict(&used.to_string()).expect("JSON"))
                        .unwrap_or_else(|e| panic!("{e:?}")),
                ),
            )
        }
        "banlists" => {
            let read = neue_core::cards::banlist_store::decode(stored);
            let text = read.as_ref().map(|doc| neue_core::cards::banlist_store::encode(doc).unwrap_or_else(failure));
            (Value::Bool(read.is_none()), text)
        }
        neue_core::cards::region_check::FILE => {
            let read = neue_core::cards::region_check::decode(stored);
            let text = read.as_ref().map(|doc| neue_core::cards::region_check::encode(doc).unwrap_or_else(failure));
            (Value::Bool(read.is_none()), text)
        }
        documents::POOL => {
            let read = documents::pool_record(Some(stored));
            let text = read.as_ref().map(|record| documents::pool_record_text(record).unwrap_or_else(failure));
            (Value::Bool(read.is_none()), text)
        }
        other => panic!("no document {other:?}"),
    }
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

fn names(input: &Value, of: &str) -> Vec<String> {
    let all = input[of].as_array().expect("names").iter();
    all.map(|n| n.as_str().expect("a name").to_string()).collect()
}

fn leaves_of(text: &str) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    leaves(&json::parse_strict(text).expect("a written document is JSON"), "", &mut out);
    out
}

/// `stored-docs`: a document read through the app's path and written back.
pub fn stored_docs(input: &Value) -> Value {
    let doc = text(input, "doc");
    let base = written(doc, "{}").1.map(|text| leaves_of(&text)).unwrap_or_default();
    let (failed, text) = written(doc, self::text(input, "text"));
    let Some(text) = text else {
        return json!({ "failed": failed, "written": null });
    };
    let mine = leaves_of(&text);
    let mut keys: Vec<&String> = mine.keys().chain(base.keys()).collect();
    keys.sort_by(|a, b| kotlin::compare(a, b));
    keys.dedup();
    let changed: serde_json::Map<String, Value> = keys
        .into_iter()
        .filter(|k| mine.get(*k) != base.get(*k))
        .map(|k| (k.clone(), Value::String(mine.get(k).cloned().unwrap_or_else(|| "absent".to_string()))))
        .collect();
    json!({ "failed": failed, "sha256": sha256::hex_text(&text), "changed": changed })
}

/// Kotlin's own `InboundPath.aiPrivate`, by the letters alone.
fn kotlins_private(rel: &str) -> bool {
    let own = ["credentials.", "run/", "cache/", "traces/", "crews/", "remote/", "swarm/", "sessions/seat-"];
    own.iter().any(|own| rel.starts_with(own))
        || (rel.starts_with("brain/") && !neue_core::backup::paths::brain_synced(rel))
}

/// Why the Rust app keeps a name of Ai's folder at home that Kotlin's lets travel (B1452), told here without asking the port: the folder is spelt
/// as the app spells none, or it is a file by the name of one of the app's own folders, or one of a device's own files spelt otherwise.
/// Or it is one of the two things Kotlin has no word for: what a chapter was before Ai wrote over it, whose list on another device would bring back
/// what a review took back here, and whether *What is weak* is on.
/// **No other reason counts**: one of the app's own folders kept at home by a mistake is a difference from Kotlin and nothing else.
fn at_home_here(rel: &str) -> bool {
    const FOLDERS: [&str; 10] =
        ["run", "cache", "traces", "crews", "brain", "remote", "swarm", "courses", "better", "chapters"];
    let letters = |name: &str| -> String {
        let name = kotlin::lowercase(&kotlin::uppercase(name));
        name.chars().filter(char::is_ascii).collect::<String>().trim_end_matches(' ').to_string()
    };
    match rel.split_once('/') {
        Some((folder, file)) => {
            let ours = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == ' ';
            folder.ends_with(' ') && FOLDERS.contains(&letters(folder).as_str())
                || !folder.chars().all(ours)
                || letters(folder) == "sessions" && letters(file).starts_with("seat-")
                || folder == "chapters"
                || folder == "better" && letters(file.split('/').next().unwrap_or(file)) == "device.json"
        }
        None => FOLDERS.contains(&letters(rel).as_str()) || letters(rel).starts_with("credentials."),
    }
}

/// What is asked for `name`. The Rust app keeps more of Ai's folder at home than Kotlin's does ([`at_home_here`], held by `neue_core::backup`'s
/// own tests). A name kept back by that alone is asked for with as many plain letters where the folder's name was, so that every other
/// rule is still held to Kotlin's answer for it.
fn asked_for(name: &str) -> String {
    let Some(rel) = name.strip_prefix("ai/") else { return name.to_string() };
    if !neue_core::backup::paths::ai_private(rel) || kotlins_private(rel) || !at_home_here(rel) {
        return name.to_string();
    }
    let first = rel.split('/').next().unwrap_or(rel);
    // What no path may hold is refused by both, whichever folder it names.
    if first.is_empty() || first.starts_with('.') || first.chars().any(|c| c == '\\' || c == ':' || c < ' ') {
        return name.to_string();
    }
    format!("ai/{}{}", "x".repeat(first.encode_utf16().count()), &rel[first.len()..])
}

/// `backup-paths`: an entry's path checks and route, and a backup's manifest and deck read and written again.
pub fn backup_paths(input: &Value) -> Value {
    use neue_core::backup::{self, paths};
    match text(input, "op") {
        "entry" => {
            let name = text(input, "name");
            let asked = asked_for(name);
            let own = |taken: Option<&str>| taken.map(|taken| if taken == asked { name } else { taken }.to_string());
            json!({
                "safe": own(paths::safe(&asked)),
                "restorable": own(paths::restorable(&asked)),
                "named": paths::named(name, true),
                "route": paths::route(&asked).word(),
            })
        }
        "manifest" => {
            let written = backup::manifest(text(input, "text"))
                .map(|m| backup::manifest_text(&m).unwrap_or_else(|e| panic!("a manifest did not write: {e}")));
            json!({ "written": written })
        }
        "deck" => {
            let written = backup::deck(text(input, "text"))
                .map(|d| backup::deck_text(&d).unwrap_or_else(|e| panic!("a deck did not write: {e}")));
            json!({ "written": written })
        }
        "fileName" => json!({ "name": backup::file_name(text(input, "stamp"), text(input, "reason")) }),
        "freeName" => json!({ "name": backup::free_name(text(input, "name"), &names(input, "taken")) }),
        "toDelete" => {
            let names = names(input, "names");
            let keep = usize::try_from(input["keep"].as_u64().expect("keep")).expect("small");
            json!({ "delete": backup::to_delete(&names, keep) })
        }
        "due" => json!({
            "reason": backup::due(
                input["lastVersion"].as_str(),
                text(input, "current"),
                input["lastAt"].as_i64(),
                input["now"].as_i64().expect("now"),
                input["hasData"].as_bool().expect("has data"),
            )
        }),
        "websRestore" => {
            use neue_core::kotlinx;
            use neue_core::stored::generated::WebLibrary;
            let config =
                kotlinx::Config { ignore_unknown_keys: true, encode_defaults: true, ..kotlinx::Config::DEFAULT };
            let here: WebLibrary = kotlinx::decode(text(input, "here"), &config).expect("a library");
            let from: WebLibrary = kotlinx::decode(text(input, "from"), &config).expect("a library");
            json!({ "written": kotlinx::encode(&neue_store::backup::webs_restored(here, from), &config).expect("written") })
        }
        other => panic!("no op {other:?}"),
    }
}
