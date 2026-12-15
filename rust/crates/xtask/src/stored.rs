//! `cargo xtask stored [--check] [--from <folder>]`: the stored documents' types, written into the port from Kotlin's
//! own serializers.
//!
//! `neue-core/src/stored/generated.rs` declares every class and enum the documents in the preferences table reach
//! (`neue.ui`, `neue.webs`, `neue.prep`, `card.pool`), as the `stored-schema` lane recorded them in
//! `fixtures/parity/stored-schema.json`: each property's key, type, and default as Kotlin encodes it. A property added
//! to Kotlin moves the fixture, and `--check` (run in CI by the parity job's tests) then says the file is behind.
//!
//! A default that reads another property is not in a serializer: those few are written in [`COMPUTED`], and the
//! `stored-docs` lane finds one that is missing, as it moves when the property it reads is set.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;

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
    let args = Args::read("stored", args, &[("--check", Takes::Nothing), ("--from", Takes::One)])?;
    let root = repository();
    let folder = args.one("--from").map_or_else(|| root.join("fixtures/parity"), PathBuf::from);
    let fixture = folder.join(FIXTURE);
    let text = fs::read_to_string(&fixture).map_err(|e| format!("{}: {e}", fixture.display()))?;
    let lane: Value = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", fixture.display()))?;
    let written = generate(&lane)?;
    let target = root.join(GENERATED);
    if args.has("--check") {
        let found = fs::read_to_string(&target).map_err(|e| format!("{GENERATED}: {e}"))?;
        if found != written {
            return Err(format!("{GENERATED} is not what {FIXTURE} makes: run `cargo xtask stored` and commit it"));
        }
        println!("stored: {GENERATED} is what the fixture makes");
    } else {
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        fs::write(&target, &written).map_err(|e| format!("{GENERATED}: {e}"))?;
        println!("stored: wrote {GENERATED}");
    }
    Ok(())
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
