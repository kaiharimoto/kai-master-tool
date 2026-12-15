//! `cargo xtask tables [--check]`: the JVM's character tables, written into the port from Kotlin's own answers.
//!
//! `neue-core/src/kotlin/tables.rs` holds what Kotlin says of every UTF-16 unit (whether it is a letter or a digit,
//! its lower case, its upper case) and of every code point (whether it is a non-spacing mark), as the
//! `kotlin-chars` lane recorded it in `fixtures/parity/kotlin-chars.json`. Rust's own tables are a newer Unicode
//! than JDK 21's 15.0, and they answer differently on every letter added since; these are the JDK's.
//!
//! The lane holds the file to Kotlin, whoever wrote it. This command is how it is written, and `--check` says
//! whether it is still what the fixture makes.
//!
//! This command is built with the crate it writes into, so a new table is first added to the file by hand, empty
//! (`[(u32, u32); 0] = []`), for the crate to build; the command then writes it whole.

use std::fmt::Write as _;
use std::fs;

use serde_json::Value;

use crate::args::Args;
use crate::repository;

/// The generated file, below the repository.
const TABLES: &str = "rust/crates/neue-core/src/kotlin/tables.rs";

/// The lane's fixture, below the repository.
const FIXTURE: &str = "fixtures/parity/kotlin-chars.json";

/// Entries on one line of the file.
const PER_LINE: usize = 6;

/// Writes the tables from the fixture, or with `--check` says whether the file is what the fixture makes.
///
/// # Errors
///
/// An argument it does not take, a fixture it cannot read or that lacks a table, or with `--check`, a file that is
/// not what the fixture makes.
pub fn run(args: &[String]) -> Result<(), String> {
    let args = Args::read("tables", args, &[("--check", crate::args::Takes::Nothing)])?;
    let root = repository();
    let text = fs::read_to_string(root.join(FIXTURE)).map_err(|e| format!("{FIXTURE}: {e}"))?;
    let fixture: Value = serde_json::from_str(&text).map_err(|e| format!("{FIXTURE} is not JSON: {e}"))?;
    let written = source(&fixture)?;
    let path = root.join(TABLES);
    if args.has("--check") {
        let now = fs::read_to_string(&path).map_err(|e| format!("{TABLES}: {e}"))?;
        if now != written {
            return Err(format!("{TABLES} is not what {FIXTURE} makes: run cargo xtask tables"));
        }
        println!("{TABLES} is what {FIXTURE} makes");
    } else {
        fs::write(&path, written).map_err(|e| format!("{TABLES}: {e}"))?;
        println!("wrote {TABLES} from {FIXTURE}");
    }
    Ok(())
}

/// The case named `name`'s answer under `key`: a list of pairs of numbers.
fn pairs(fixture: &Value, name: &str, key: &str) -> Result<Vec<(u64, u64)>, String> {
    let cases = fixture.get("cases").and_then(Value::as_array).ok_or(format!("{FIXTURE} has no cases"))?;
    let case = cases
        .iter()
        .find(|case| case.get("name").and_then(Value::as_str) == Some(name))
        .ok_or(format!("{FIXTURE} has no case {name}"))?;
    let list =
        case.pointer(&format!("/expect/{key}")).and_then(Value::as_array).ok_or(format!("{name} has no {key}"))?;
    list.iter()
        .map(|pair| match pair.as_array().map(Vec::as_slice) {
            Some([a, b]) => a.as_u64().zip(b.as_u64()).ok_or(format!("{name}: {pair} is not two numbers")),
            _ => Err(format!("{name}: {pair} is not a pair")),
        })
        .collect()
}

/// One table as Rust: `name`, its type, what it is, and its pairs in hexadecimal of `digits` digits.
fn table(out: &mut String, name: &str, kind: &str, doc: &str, pairs: &[(u64, u64)], digits: usize) {
    let _ = writeln!(
        out,
        "\n/// {doc}\n#[rustfmt::skip]\npub(super) static {name}: [({kind}, {kind}); {}] = [",
        pairs.len()
    );
    for line in pairs.chunks(PER_LINE) {
        let entries: Vec<String> = line.iter().map(|(a, b)| format!("(0x{a:0digits$x}, 0x{b:0digits$x})")).collect();
        let _ = writeln!(out, "    {},", entries.join(", "));
    }
    out.push_str("];\n");
}

/// The file the fixture makes.
fn source(fixture: &Value) -> Result<String, String> {
    let mut out = String::from(
        "//! The JVM's character tables, as Kotlin answers them on JDK 21 (Unicode 15.0).\n//!\n//! Written by `cargo \
         xtask tables` from `fixtures/parity/kotlin-chars.json`, which the `kotlin-chars`\n//! lane holds this file \
         to. Not edited by hand.\n",
    );
    table(
        &mut out,
        "LETTER_OR_DIGIT",
        "u16",
        "`Char.isLetterOrDigit()`: every UTF-16 unit it holds for, as inclusive ranges in order.",
        &pairs(fixture, "isLetterOrDigit", "ranges")?,
        4,
    );
    table(
        &mut out,
        "LOWER",
        "u16",
        "`Char.lowercaseChar()`: every UTF-16 unit it changes, in order, and what to.",
        &pairs(fixture, "lowercaseChar", "changes")?,
        4,
    );
    table(
        &mut out,
        "UPPER",
        "u16",
        "`Char.uppercaseChar()`: every UTF-16 unit it changes, in order, and what to.",
        &pairs(fixture, "uppercaseChar", "changes")?,
        4,
    );
    table(
        &mut out,
        "LOWER_WIDE",
        "u32",
        "`Character.toLowerCase(codePoint)` past U+FFFF: every code point it changes, in order, and what to.",
        &pairs(fixture, "toLowerCase(codePoint)", "changes")?,
        5,
    );
    table(
        &mut out,
        "UPPER_WIDE",
        "u32",
        "`Character.toUpperCase(codePoint)` past U+FFFF: every code point it changes, in order, and what to.",
        &pairs(fixture, "toUpperCase(codePoint)", "changes")?,
        5,
    );
    table(
        &mut out,
        "NON_SPACING_MARK",
        "u32",
        "`Character.getType(codePoint) == NON_SPACING_MARK`: every code point it holds for, as inclusive ranges in order.",
        &pairs(fixture, "NON_SPACING_MARK", "ranges")?,
        5,
    );
    Ok(out)
}
