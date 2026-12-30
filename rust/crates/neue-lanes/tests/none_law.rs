//! What could not be read is not written over: whether there is a file at a place of the data folder is asked of `DataRoot::is_none`
//! alone (`docs/rust/BUGS.md`, B1422). `file_path(..)` and then `exists()` says no of a file whose path is refused for a moment, as
//! Windows refuses it while another takes its place, and whoever took that for none wrote a new file over what a person had. So do
//! `size(..)` and `stamp(..)`, asked whether they are an error or none.

use std::fs;
use std::path::{Path, PathBuf};

/// Where the question is another: what is written is named by the sum of what is in it, or nothing is written or let go of by the answer.
const OTHERS: &[&str] = &[
    "neue-ai/src/remote/mail_desk.rs",
    "neue-ai/src/remote/mod.rs",
    "neue-ai/src/talks.rs",
    "neue-pages/src/art_library.rs",
    "neue-pages/src/study/pictures.rs",
    "neue-pages/src/sync/memory.rs",
    "neue-pages/src/sync/shelf.rs",
    "neue-pages/src/tools/effects.rs",
    "neue-pages/src/world/mod.rs",
    "neue-store/src/diagnostics.rs",
    "neue-takes/src/store.rs",
];

/// How far behind `file_path(` the question is looked for, in letters that are no spaces.
const NEAR: usize = 160;

fn sources(folder: &Path, out: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).expect("a folder of sources").map(|e| e.expect("an entry").path()) {
        if entry.is_dir() {
            if !entry.ends_with("tests") {
                sources(&entry, out);
            }
        } else if entry.extension().is_some_and(|e| e == "rs") && !entry.ends_with("tests.rs") {
            out.push(entry);
        }
    }
}

/// Whether `code`, without its spaces and its tests, asks a path of the data folder whether it exists.
fn asks(code: &str) -> bool {
    let shipped = code.split("#[cfg(test)]").next().unwrap_or_default();
    let code: String = shipped
        .lines()
        .filter(|line| !line.trim_start_matches(' ').starts_with("//"))
        .flat_map(str::split_whitespace)
        .collect();
    code.match_indices("file_path(").any(|(at, _)| {
        let near: String = code[at..].chars().take(NEAR).collect();
        // Not what the next words ask.
        let near = near.split(';').next().unwrap_or_default();
        near.contains(".exists()") || near.contains(".try_exists()")
    }) || [".size(", ".stamp("].iter().any(|of| {
        code.match_indices(of).any(|(at, _)| {
            let rest = after(&code[at + of.len()..]);
            [".is_ok()", ".is_err()", ".is_some()", ".is_none()"].iter().any(|asks| rest.starts_with(asks))
        })
    })
}

/// What stands behind the bracket that ends what `code` begins in.
fn after(code: &str) -> &str {
    let mut deep = 1;
    let end = code.char_indices().find(|(_, c)| {
        deep += match c {
            '(' => 1,
            ')' => -1,
            _ => 0,
        };
        deep == 0
    });
    end.map_or("", |(at, _)| &code[at + 1..])
}

#[test]
fn whether_a_file_is_there_is_asked_of_the_folder() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("the crates");
    let mut all = Vec::new();
    for entry in fs::read_dir(crates).expect("the crates").map(|e| e.expect("an entry").path().join("src")) {
        if entry.is_dir() && !entry.starts_with(crates.join("neue-profile")) {
            sources(&entry, &mut all);
        }
    }
    let name = |path: &Path| path.strip_prefix(crates).expect("inside").to_string_lossy().replace('\\', "/");
    let mut found: Vec<String> =
        all.iter().filter(|path| asks(&fs::read_to_string(path).expect("a source"))).map(|path| name(path)).collect();
    found.sort();
    assert!(all.len() > 400, "the sources were not found: {}", all.len());
    assert_eq!(found, OTHERS, "ask DataRoot::is_none, which never takes a refused path for none");
}

#[test]
fn the_law_finds_what_it_is_for() {
    for code in [
        "if !root.file_path(&name).is_ok_and(|path| path.exists()) { return None; }",
        "let there = root\n    .file_path(&file)\n    .is_ok_and(|path| matches!(path.try_exists(), Ok(false)));",
        "if root.file_path(&place).map_err(|why| why.to_string())?.exists() {",
        "let there = files.size(&format!(\"{a}/{}\", of(b))).is_some();",
        "Err(_) if root.stamp(FOLDER)\n    .is_err() => none,",
    ] {
        assert!(asks(code), "{code}");
    }
    for code in [
        "if root.is_none(&name) {",
        "let at = root.file_path(&file)?; if other.exists() {",
        "// root.file_path(a)?.exists()",
        "if root.size(FILE).is_ok_and(|size| size > LIMIT) {",
    ] {
        assert!(!asks(code), "{code}");
    }
}
