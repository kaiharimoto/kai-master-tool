//! `cargo xtask stored [--check] [--from <folder>]`: the stored documents' types, written into the port from Kotlin's
//! own serializers.
//!
//! `neue-core/src/stored/generated.rs` declares every class and enum the documents in the preferences table reach
//! (`neue.ui`, `neue.webs`, `neue.prep`, `card.pool`), as the `stored-schema` lane recorded them in
//! `fixtures/parity/stored-schema.json`: each property's key, type, and default as Kotlin encodes it. A property added
//! to Kotlin moves the fixture, and `--check` (run in CI by the parity job's tests) then says the file is behind.
//!
//! `cargo xtask stored --against <tag or file>…` holds a Kotlin release to the port: what its own serializers write, as that
//! release's fixture records it, is read by the port's types, key by key. The Rust app never saves over a row that holds a key
//! it does not know, so a key it lacks is a person's every later change to that row lost (`docs/rust/R8.md`, "The last Kotlin
//! release"). A tag must be here (`git fetch origin tag <tag>`).
//!
//! A default that reads another property is not in a serializer: those few are written in [`COMPUTED`], and the
//! `stored-docs` lane finds one that is missing, as it moves when the property it reads is set.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

use crate::args::{Args, Takes};
use crate::repository;

/// The generated file, below the repository.
const GENERATED: &str = "rust/crates/neue-core/src/stored/generated.rs";

/// The lane's fixture, below its folder.
const FIXTURE: &str = "stored-schema.json";

/// Defaults that read the properties before them, by class and key: the Rust expression, in the property's own type,
/// over the fields already settled.
const COMPUTED: &[(&str, &str, &str)] =
    &[("com.kaiharimoto.mastertool.core.prefs.NeuePreferences", "phoneOverview", "phone_card_size == \"STANDARD\"")];

/// Defaults changed on purpose since a release that stored nothing for them, by class and key: what [`lacking`] passes over.
const CHANGED: &[(&str, &str)] = &[];

/// Kotlin types the port already declares by hand, by serial name: the generator names them rather than declaring
/// them again. Each must read and write as kotlinx does (`kotlinx_enum!`).
const KNOWN: &[(&str, &str)] = &[
    ("com.kaiharimoto.mastertool.core.model.Format", "crate::model::card::Format"),
    ("com.kaiharimoto.mastertool.core.model.BanStatus", "crate::model::card::BanStatus"),
];

/// Rust's keywords, which a field takes with a trailing underscore.
const KEYWORDS: &[&str] = &[
    "as", "async", "await", "box", "break", "const", "continue", "crate", "do", "dyn", "else", "enum", "extern",
    "false", "final", "fn", "for", "if", "impl", "in", "let", "loop", "macro", "match", "mod", "move", "mut",
    "override", "priv", "pub", "ref", "return", "self", "static", "struct", "super", "trait", "true", "try", "type",
    "typeof", "unsafe", "unsized", "use", "virtual", "where", "while", "yield",
];

/// Writes the file from the fixture, or with `--check` says whether the file is what the fixture makes.
///
/// # Errors
///
/// An argument it does not take, a fixture it cannot read or holds what the generator does not take, or with
/// `--check`, a file that is not what the fixture makes.
pub fn run(args: &[String]) -> Result<(), String> {
    let args = Args::read(
        "stored",
        args,
        &[("--check", Takes::Nothing), ("--from", Takes::One), ("--against", Takes::Several)],
    )?;
    let root = repository();
    let folder = args.one("--from").map_or_else(|| root.join("fixtures/parity"), PathBuf::from);
    let fixture = folder.join(FIXTURE);
    let text = fs::read_to_string(&fixture).map_err(|e| format!("{}: {e}", fixture.display()))?;
    let lane: Value = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", fixture.display()))?;
    let written = generate(&lane)?;
    let target = root.join(GENERATED);
    let releases = args.several("--against").unwrap_or_default();
    if args.has("--check") || !releases.is_empty() {
        let found = fs::read_to_string(&target).map_err(|e| format!("{GENERATED}: {e}"))?;
        if found != written {
            return Err(format!("{GENERATED} is not what {FIXTURE} makes: run `cargo xtask stored` and commit it"));
        }
        println!("stored: {GENERATED} is what the fixture makes");
        for release in releases {
            let theirs = of_release(&root, release)?;
            let lacks = lacking(&theirs, &lane).map_err(|e| format!("{release}: {e}"))?;
            if !lacks.is_empty() {
                return Err(format!(
                    "{release} stores what the port does not read as it does. Join Kotlin's change and its fixture, and run \
                     `cargo xtask stored`:\n  {}",
                    lacks.join("\n  ")
                ));
            }
            println!("stored: the port knows every key {release} stores");
        }
    } else {
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        fs::write(&target, &written).map_err(|e| format!("{GENERATED}: {e}"))?;
        println!("stored: wrote {GENERATED}");
    }
    Ok(())
}

/// The lane's fixture as a release holds it: at its tag, or a file of it.
fn of_release(root: &Path, release: &str) -> Result<Value, String> {
    let bytes = if Path::new(release).is_file() {
        fs::read(release).map_err(|e| format!("{release}: {e}"))?
    } else {
        let at = format!("refs/tags/{release}:fixtures/parity/{FIXTURE}");
        let shown =
            Command::new("git").arg("-C").arg(root).args(["show", &at]).output().map_err(|e| format!("git: {e}"))?;
        if !shown.status.success() {
            return Err(format!("{release}: no {FIXTURE} at that tag: {}", String::from_utf8_lossy(&shown.stderr)));
        }
        shown.stdout
    };
    serde_json::from_slice(&bytes).map_err(|e| format!("{release}: {e}"))
}

/// A fixture's classes and enums, each once with what is asked of it.
type Declared<'a> = BTreeMap<&'a str, &'a Value>;

/// The documents, classes, defaults and enums a fixture declares, by name.
fn declared(lane: &Value) -> Result<(Declared<'_>, Declared<'_>, Declared<'_>, Declared<'_>), String> {
    let (mut docs, mut classes, mut defaults, mut enums) =
        (Declared::new(), Declared::new(), Declared::new(), Declared::new());
    for case in lane["cases"].as_array().filter(|cases| !cases.is_empty()).ok_or("the fixture has no cases")? {
        let input = &case["input"];
        let doc = input["doc"].as_str().ok_or("a case without a document")?;
        let of = input["classes"].as_array().ok_or("a case without classes")?;
        // The first class is the document's own.
        docs.insert(doc, &of.first().ok_or("a document without a class")?["name"]);
        for class in of {
            let name = class["name"].as_str().ok_or("a class without a name")?;
            classes.insert(name, &class["elements"]);
            defaults.insert(name, &case["expect"]["defaults"][name]);
        }
        for e in input["enums"].as_array().ok_or("a case without enums")? {
            enums.insert(e["name"].as_str().ok_or("an enum without a name")?, &e["entries"]);
        }
    }
    Ok((docs, classes, defaults, enums))
}

/// What a release (`theirs`) stores that the port (`ours`) would not read as the release does, a line each: a document, class,
/// key or enum entry the port lacks, a type that is another, a key the release may leave out and the port asks for, and a
/// default that is another (Kotlin writes no value that is the default, so the port would read its own instead).
///
/// # Errors
///
/// Either is not the lane's fixture.
pub fn lacking(theirs: &Value, ours: &Value) -> Result<Vec<String>, String> {
    let (their_docs, their_classes, their_defaults, their_enums) = declared(theirs)?;
    let (docs, classes, defaults, enums) = declared(ours)?;
    let mut lacks = Vec::new();
    for (doc, root) in their_docs {
        match docs.get(doc) {
            None => lacks.push(format!("the document {doc}")),
            Some(own) if *own != root => lacks.push(format!("the document {doc} is a {root}, here a {own}")),
            Some(_) => {}
        }
    }
    let parsed = |of: &Declared<'_>, name: &str| -> Result<Value, String> {
        let text = of.get(name).and_then(|text| text.as_str()).ok_or_else(|| format!("{name} without defaults"))?;
        serde_json::from_str(text).map_err(|e| format!("{name}'s defaults: {e}"))
    };
    for (name, elements) in their_classes {
        let Some(own) = classes.get(name) else {
            lacks.push(format!("the class {name}"));
            continue;
        };
        let own = own.as_array().ok_or("a class without elements")?;
        let (theirs, ours) = (parsed(&their_defaults, name)?, parsed(&defaults, name)?);
        for element in elements.as_array().ok_or("a class without elements")? {
            let key = element["name"].as_str().ok_or("a property without a name")?;
            let Some(here) = own.iter().find(|here| here["name"] == element["name"]) else {
                lacks.push(format!("{name}: the key {key}"));
                continue;
            };
            if here["type"] != element["type"] {
                lacks.push(format!("{name}.{key} is {}, here {}", element["type"], here["type"]));
            } else if element["optional"] == true && here["optional"] != true {
                lacks.push(format!("{name}.{key} may be left out there, and not here"));
            } else if element["optional"] == true && theirs[key] != ours[key] && !CHANGED.contains(&(name, key)) {
                lacks.push(format!("{name}.{key} left out is {}, here {}", theirs[key], ours[key]));
            }
        }
    }
    for (name, entries) in their_enums {
        let Some(own) = enums.get(name).and_then(|own| own.as_array()) else {
            lacks.push(format!("the enum {name}"));
            continue;
        };
        for entry in entries.as_array().ok_or("an enum without entries")?.iter().filter(|entry| !own.contains(entry)) {
            lacks.push(format!("{name}: the entry {entry}"));
        }
    }
    Ok(lacks)
}

/// The Rust name of a Kotlin class or enum: the port's own where it has one, else the parts of its serial name that
/// are types, joined.
fn type_name(serial: &str) -> String {
    if let Some((_, path)) = KNOWN.iter().find(|(known, _)| *known == serial) {
        return (*path).to_string();
    }
    serial.split('.').filter(|part| part.starts_with(|c: char| c.is_ascii_uppercase())).collect()
}

/// A property's field: its key in snake case, a keyword with an underscore after it.
fn field_name(key: &str) -> String {
    let mut out = String::new();
    for (i, c) in key.chars().enumerate() {
        if c.is_ascii_uppercase() {
            if i > 0 && !out.ends_with('_') {
                out.push('_');
            }
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    if KEYWORDS.contains(&out.as_str()) {
        out.push('_');
    }
    out
}

/// An enum entry's variant: its name in upper camel case.
fn variant_name(entry: &str) -> String {
    entry
        .split('_')
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            chars.next().map_or_else(String::new, |first| {
                first.to_ascii_uppercase().to_string() + &chars.as_str().to_ascii_lowercase()
            })
        })
        .collect()
}

fn kind(ty: &Value) -> Result<&str, String> {
    ty["kind"].as_str().ok_or_else(|| format!("a type without a kind: {ty}"))
}

/// The Rust type of a property.
fn rust_type(ty: &Value) -> Result<String, String> {
    let inner = match kind(ty)? {
        "STRING" => "String".to_string(),
        "INT" => "i32".to_string(),
        "LONG" => "i64".to_string(),
        "FLOAT" => "f32".to_string(),
        "DOUBLE" => "f64".to_string(),
        "BOOLEAN" => "bool".to_string(),
        "ENUM" | "CLASS" => type_name(ty["name"].as_str().ok_or("a class without a name")?),
        "LIST" => {
            let of = rust_type(&ty["of"])?;
            let serial = ty["serial"].as_str().unwrap_or_default();
            if serial.ends_with("HashSet") || serial.ends_with(".Set") {
                format!("Set<{of}>")
            } else {
                format!("Vec<{of}>")
            }
        }
        "MAP" => format!("Map<{}, {}>", rust_type(&ty["key"])?, rust_type(&ty["value"])?),
        other => return Err(format!("a kind the generator does not take: {other}")),
    };
    Ok(if ty["nullable"].as_bool() == Some(true) { format!("Option<{inner}>") } else { inner })
}

/// A default as a Rust expression of the property's type, from Kotlin's encoding of it.
fn default_expression(ty: &Value, value: &Value, enums: &[(String, Vec<String>)]) -> Result<String, String> {
    if ty["nullable"].as_bool() == Some(true) {
        if value.is_null() {
            return Ok("None".to_string());
        }
        let mut inner = ty.clone();
        inner["nullable"] = Value::Bool(false);
        return Ok(format!("Some({})", default_expression(&inner, value, enums)?));
    }
    let wrong = || format!("{value} is not a default of {ty}");
    Ok(match kind(ty)? {
        "STRING" => match value.as_str().ok_or_else(wrong)? {
            "" => "String::new()".to_string(),
            text => format!("String::from({text:?})"),
        },
        "INT" | "LONG" => value.as_i64().ok_or_else(wrong)?.to_string(),
        "FLOAT" | "DOUBLE" => {
            let text = value.as_number().ok_or_else(wrong)?.to_string();
            let suffix = if kind(ty)? == "FLOAT" { "_f32" } else { "_f64" };
            if text.contains(['.', 'e', 'E']) { format!("{text}{suffix}") } else { format!("{text}.0{suffix}") }
        }
        "BOOLEAN" => value.as_bool().ok_or_else(wrong)?.to_string(),
        "ENUM" => {
            let name = ty["name"].as_str().ok_or_else(wrong)?;
            let entry = value.as_str().ok_or_else(wrong)?;
            if !enums.iter().any(|(n, entries)| n == name && entries.iter().any(|e| e == entry)) {
                return Err(wrong());
            }
            format!("{}::{}", type_name(name), variant_name(entry))
        }
        "LIST" if value.as_array().is_some_and(Vec::is_empty) => {
            if rust_type(ty)?.starts_with("Set<") {
                "Set(Vec::new())".to_string()
            } else {
                "Vec::new()".to_string()
            }
        }
        "MAP" if value.as_object().is_some_and(serde_json::Map::is_empty) => "Map(Vec::new())".to_string(),
        "LIST" | "MAP" | "CLASS" => format!("kotlinx::constant(r#\"{value}\"#)"),
        _ => return Err(wrong()),
    })
}

/// The file the fixture makes.
///
/// # Errors
///
/// The fixture holds a kind, a type or a default the generator does not take.
pub fn generate(lane: &Value) -> Result<String, String> {
    let cases = lane["cases"].as_array().ok_or("the fixture has no cases")?;
    let mut classes: Vec<(String, Value)> = Vec::new();
    let mut enums: Vec<(String, Vec<String>)> = Vec::new();
    for case in cases {
        let (input, expect) = (&case["input"], &case["expect"]);
        for e in input["enums"].as_array().ok_or("a case without enums")? {
            let name = e["name"].as_str().ok_or("an enum without a name")?.to_string();
            if !enums.iter().any(|(n, _)| *n == name) {
                let entries = e["entries"]
                    .as_array()
                    .ok_or("an enum without entries")?
                    .iter()
                    .map(|v| v.as_str().map(str::to_string).ok_or("an entry is not text"))
                    .collect::<Result<_, _>>()?;
                enums.push((name, entries));
            }
        }
        for c in input["classes"].as_array().ok_or("a case without classes")? {
            let name = c["name"].as_str().ok_or("a class without a name")?.to_string();
            if !classes.iter().any(|(n, _)| *n == name) {
                let mut class = c.clone();
                class["defaults"] = expect["defaults"][&name].clone();
                classes.push((name, class));
            }
        }
    }
    let names: BTreeSet<String> =
        classes.iter().map(|(n, _)| type_name(n)).chain(enums.iter().map(|(n, _)| type_name(n))).collect();
    if names.len() != classes.len() + enums.len() {
        return Err("two classes or enums take one Rust name".to_string());
    }

    let mut out = String::new();
    for (name, entries) in enums.iter().filter(|(name, _)| !KNOWN.iter().any(|(known, _)| known == name)) {
        let _ = write!(out, "\nkotlinx_enum! {{\n    /// `{name}`.\n    pub enum {} {{\n", type_name(name));
        for entry in entries {
            let _ = writeln!(out, "        /// `{entry}`.\n        {} = {entry:?},", variant_name(entry));
        }
        out.push_str("    }\n}\n");
    }
    for (name, class) in &classes {
        let defaults: Value = serde_json::from_str(class["defaults"].as_str().ok_or("a class without defaults")?)
            .map_err(|e| format!("{name}'s defaults: {e}"))?;
        let _ = write!(
            out,
            "\nkotlinx_class! {{\n    /// `{name}`.\n    #[derive(Debug, Clone, PartialEq)]\n    pub struct {} {{\n",
            type_name(name)
        );
        for element in class["elements"].as_array().ok_or("a class without elements")? {
            let key = element["name"].as_str().ok_or("a property without a name")?;
            let ty = &element["type"];
            let field = field_name(key);
            let rust = rust_type(ty)?;
            let default = if element["optional"].as_bool() == Some(true) {
                let expression = match COMPUTED.iter().find(|(class, k, _)| class == name && *k == key) {
                    Some((_, _, computed)) => (*computed).to_string(),
                    None => default_expression(ty, &defaults[key], &enums).map_err(|e| format!("{name}.{key}: {e}"))?,
                };
                format!(" = {expression}")
            } else {
                String::new()
            };
            let _ = writeln!(out, "        /// `{key}`.\n        {key:?} => pub {field}: {rust}{default},");
        }
        out.push_str("    }\n}\n");
    }
    out.push_str(
        "\n/// A class's defaults by its Kotlin name: `minimal`, the least it decodes, read and written again with every\n\
         /// default, as the `stored-schema` lane asks. None for a name no class here has.\n\
         #[must_use]\n\
         #[rustfmt::skip]\n\
         pub fn defaults_of(serial: &str, minimal: &str) -> Option<Result<String, kotlinx::Failure>> {\n    \
         let config = kotlinx::Config { encode_defaults: true, ..kotlinx::Config::DEFAULT };\n    \
         Some(match serial {\n",
    );
    for (name, _) in &classes {
        let _ = writeln!(
            out,
            "        {name:?} => kotlinx::decode::<{}>(minimal, &config).and_then(|v| kotlinx::encode(&v, &config)),",
            type_name(name)
        );
    }
    out.push_str("        _ => return None,\n    })\n}\n");
    // Only what the declarations use, or the lints refuse the file.
    let mut uses: Vec<&str> = vec!["self"];
    if out.contains("Map<") || out.contains("Map(") {
        uses.push("Map");
    }
    if out.contains("Set<") || out.contains("Set(") {
        uses.push("Set");
    }
    let mut head = String::from(
        "//! The stored documents' classes, generated by `cargo xtask stored` from `fixtures/parity/stored-schema.json`,\n\
         //! which the `stored-schema` lane writes from Kotlin's serializers. Never edit it by hand: change Kotlin, write\n\
         //! the fixtures again and run the command.\n\n\
         #![allow(clippy::unreadable_literal, clippy::struct_excessive_bools, clippy::doc_markdown)]\n\n",
    );
    if !uses.is_empty() {
        let _ = writeln!(head, "use crate::kotlinx::{{{}}};", uses.join(", "));
    }
    head.push_str("use crate::{kotlinx_class, kotlinx_enum};\n");
    Ok(head + &out)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// A made-up document with one class of one key and an enum.
    fn schema(elements: &Value, defaults: &Value, entries: &Value) -> Value {
        json!({ "cases": [{
            "input": {
                "doc": "made.up",
                "classes": [{ "name": "a.Made", "elements": elements }],
                "enums": [{ "name": "a.Kind", "entries": entries }],
            },
            "expect": { "defaults": { "a.Made": defaults.to_string() } },
        }] })
    }

    fn element(name: &str, kind: &str, optional: bool) -> Value {
        json!({ "name": name, "optional": optional, "type": { "kind": kind, "nullable": false } })
    }

    #[test]
    fn a_release_is_read_when_the_port_knows_all_of_it_and_more() {
        let theirs = schema(&json!([element("one", "INT", true)]), &json!({ "one": 1 }), &json!(["A"]));
        let more = json!([element("two", "INT", true), element("one", "INT", true)]);
        let ours = schema(&more, &json!({ "two": 2, "one": 1 }), &json!(["B", "A"]));
        assert_eq!(lacking(&theirs, &ours), Ok(vec![]));
        assert_eq!(lacking(&ours, &theirs), Ok(vec!["a.Made: the key two".into(), "a.Kind: the entry \"B\"".into()]));
    }

    #[test]
    fn a_type_a_default_and_a_key_asked_for_are_told_apart() {
        let theirs = schema(&json!([element("one", "INT", true)]), &json!({ "one": 1 }), &json!([]));
        let first = |elements: Value, defaults: Value| {
            lacking(&theirs, &schema(&elements, &defaults, &json!([]))).expect("read").join("; ")
        };
        assert!(first(json!([element("one", "LONG", true)]), json!({ "one": 1 })).contains("LONG"));
        assert_eq!(
            first(json!([element("one", "INT", true)]), json!({ "one": 5 })),
            "a.Made.one left out is 1, here 5"
        );
        assert!(first(json!([element("one", "INT", false)]), json!({ "one": 1 })).contains("may be left out"));
    }

    #[test]
    fn a_document_or_class_that_is_not_here_is_said_and_an_empty_fixture_is_no_pass() {
        let theirs = schema(&json!([]), &json!({}), &json!([]));
        let mut ours = theirs.clone();
        ours["cases"][0]["input"]["doc"] = json!("another");
        ours["cases"][0]["input"]["classes"][0]["name"] = json!("a.Other");
        ours["cases"][0]["input"]["enums"] = json!([]);
        assert_eq!(
            lacking(&theirs, &ours),
            Ok(vec!["the document made.up".into(), "the class a.Made".into(), "the enum a.Kind".into()])
        );
        assert!(lacking(&json!({ "cases": [] }), &theirs).is_err());
        assert!(lacking(&json!({}), &theirs).is_err());
    }

    /// The port's own fixture is read by itself, and each of its keys is missed when it is taken away.
    #[test]
    fn every_key_of_the_settings_is_missed_when_it_is_taken_away() {
        let text = fs::read_to_string(repository().join("fixtures/parity").join(FIXTURE)).expect("the fixture");
        let theirs: Value = serde_json::from_str(&text).expect("read");
        assert_eq!(lacking(&theirs, &theirs), Ok(vec![]));
        let keys = theirs["cases"][0]["input"]["classes"][0]["elements"].as_array().expect("keys").len();
        assert!(keys > 50, "{keys}");
        for at in 0..keys {
            let mut ours = theirs.clone();
            ours["cases"][0]["input"]["classes"][0]["elements"].as_array_mut().expect("keys").remove(at);
            assert_eq!(lacking(&theirs, &ours).expect("read").len(), 1);
        }
    }
}
