//! `stored-schema` and `stored-docs`' runners: the stored documents' generated types and their reading, as
//! `ParityStored.kt` asks them of Kotlin.

use std::collections::BTreeMap;

use neue_core::json::{self, Element};
use neue_core::kotlin;
use neue_core::stored::{documents, generated};
use neue_core::sync::sha256;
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
