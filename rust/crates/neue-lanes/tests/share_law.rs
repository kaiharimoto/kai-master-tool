//! B1601: who writes in the data folder by a path, and through no door of `DataRoot`'s, asks the line to a folder on a share first
//! (`file_to_write`), or writes on this computer's own side of it (`of_this_computer`). Read off the sources: a file that is handed a path of
//! the folder's and writes files is named here, with why that is no such write.

use std::fs;
use std::path::{Path, PathBuf};

/// What writes, moves or removes by a path, or hands one to a program that does.
const WRITES: [&str; 19] = [
    "File::create",
    "File::options",
    "OpenOptions",
    "fs::write(",
    "fs::rename(",
    "fs::copy(",
    "fs::create_dir(",
    "fs::create_dir_all(",
    "fs::remove_file(",
    "fs::remove_dir(",
    "fs::remove_dir_all(",
    ".set_len(",
    ".record(&",
    "Command::new(",
    "browser::launch(",
    "prepare_cli_run(",
    "secrets_file(",
    "CliBackend::new(",
    "connect::backend(",
];

/// The files that ask `file_path` for a place and write somewhere, with how many times they ask and why none of it is a write past the line.
const NAMED: &[(&str, usize, &str)] = &[
    ("neue-ai/src/remote/ai_files.rs", 2, "whether a file's folder is the folder's own, and whether there is one"),
    ("neue-app/src/launch.rs", 3, "the scripts and the installers, which lie on this computer"),
    ("neue-app/src/study.rs", 1, "the browser's profile, on this computer"),
    ("neue-app/src/system.rs", 1, "a file of the person's is shown in the system's own window"),
    ("neue-pages/src/installers.rs", 3, "the installers, on this computer"),
    ("neue-runs/src/apart.rs", 1, "the command-line apps' folder on this computer, and Ai's, which they read"),
    ("neue-runs/src/model.rs", 1, "the same"),
    ("neue-sound/src/models.rs", 1, "the models, whose folder is this computer's (`sounding`)"),
    (
        "neue-store/src/adopt.rs",
        2,
        "the first start's own copy mended; and what a way back puts in place asks the line as it begins (`start`)",
    ),
    ("neue-store/src/share.rs", 2, "a library copied from the share to this computer"),
    ("neue-store/src/trial.rs", 1, "a scratch folder, never a person's"),
    (
        "neue-takes/src/store.rs",
        3,
        "where a take is, for who plays it or shows its folder; and how much room the disk has",
    ),
];

fn sources(folder: &Path, out: &mut Vec<PathBuf>) {
    for one in fs::read_dir(folder).expect("the sources").map(|one| one.expect("one").path()) {
        if one.is_dir() {
            sources(&one, out);
        } else if one.extension().is_some_and(|end| end == "rs") {
            out.push(one);
        }
    }
}

/// What ships of a file, without its comments.
fn shipped(file: &Path) -> String {
    let text = fs::read_to_string(file).expect("a source");
    let own = ["#[cfg(test)]\nmod ", "#[cfg(all(test, "]
        .iter()
        .filter_map(|begins| text.find(begins))
        .min()
        .map_or(text.as_str(), |at| &text[..at]);
    own.lines().filter(|line| !neue_core::kotlin::trim_start(line).starts_with("//")).collect::<Vec<_>>().join("\n")
}

#[test]
fn who_writes_by_a_path_asks_the_line() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("the crates").to_path_buf();
    let mut files = Vec::new();
    for of in fs::read_dir(&crates).expect("the crates").map(|one| one.expect("one")) {
        let name = of.file_name().to_string_lossy().into_owned();
        // The wall itself, whose own law is its `tests/line.rs`; and what never ships, or has no share.
        let none = ["neue-profile", "neue-lanes", "neue-parity", "neue-specimen", "xtask", "neue-android"];
        if !none.contains(&name.as_str()) && of.path().join("src").is_dir() {
            sources(&of.path().join("src"), &mut files);
        }
    }
    let mut found = Vec::new();
    for file in files {
        let at = file.strip_prefix(&crates).expect("below").to_string_lossy().replace('\\', "/");
        let text = shipped(&file);
        let asks = text.matches(".file_path(").count();
        if asks > 0 && !at.contains("test") && WRITES.iter().any(|writes| text.contains(writes)) {
            found.push((at, asks));
        }
    }
    found.sort();
    let named: Vec<(String, usize)> = NAMED.iter().map(|(at, asks, _)| ((*at).to_string(), *asks)).collect();
    assert_eq!(
        found, named,
        "a write by a path: `file_to_write`, or `of_this_computer`, or named with why it is neither"
    );
}
