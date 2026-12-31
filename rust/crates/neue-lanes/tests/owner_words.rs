//! The app is everybody's: what it says names nobody by a name they did not give, and its examples send nobody to an address that is
//! somebody's (IMPROVEMENTS 107). The host of a Lounge is called as they called themselves, else *the host*; whoever's app it is, in what
//! Claude is told, *the owner*.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use neue_core::kotlin;

const NAME: &str = "kai";
/// The site that was in the examples.
const SITE: &str = "labrynth.info";

/// Where the name stands and is not said to anybody of anybody, how often, and why.
const NOT_SAID: &[(&str, usize, &str)] = &[
    ("neue-android/src/asks.rs", 1, "the app's old name, which a deck's file says it was made by"),
    ("neue-core/src/ai/lab/lab_desk.rs", 1, "who a decision is by, as it is stored"),
    ("neue-core/src/ai/lab/lab_log.rs", 1, "who a decision is by, as it is stored"),
    ("neue-core/src/duel/lounge/hosts_name.rs", 1, "the default that is stored, read as no name given"),
    ("neue-core/src/duel/effects/fx_samples.rs", 1, "a sample duel's seat, by which its answers are kept"),
    ("neue-core/src/stored/generated.rs", 2, "the default that is stored"),
    ("neue-pages/src/deck_files.rs", 1, "the app's old name, which a deck's file says it was made by"),
];

fn sources(folder: &Path, into: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).expect("a folder") {
        let path = entry.expect("an entry").path();
        let kinds = ["rs", "js", "py", "md", "html", "css", "java", "xml", "txt", "json"];
        if path.is_dir() {
            sources(&path, into);
        } else if path.file_name().is_some_and(|n| n != "tests.rs")
            && path.extension().and_then(|e| e.to_str()).is_some_and(|e| kinds.contains(&e))
        {
            into.push(path);
        }
    }
}

/// How often `line` says the name as a word of its own: not in an address or a file's name, where it is a part of something longer.
fn names(line: &str) -> usize {
    let folded = line.to_ascii_lowercase();
    let part = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '/');
    let alone = |at: usize| {
        let (before, after) = (folded[..at].chars().next_back(), folded[at + NAME.len()..].chars().next());
        !before.is_some_and(part) && !after.is_some_and(part)
    };
    folded.match_indices(NAME).filter(|(at, _)| alone(*at)).count()
}

/// What of `source` is said: its comments and its tests left out, whatever language it is in.
fn said(source: &str, rust: bool) -> Vec<&str> {
    let source = if rust { source.split("\n#[cfg(test)]\nmod ").next().unwrap_or(source) } else { source };
    source.lines().filter(|line| !(rust && kotlin::trim_start(line).starts_with("//"))).collect()
}

#[test]
fn nothing_the_app_says_calls_its_owner_by_a_name_they_did_not_give() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("the crates");
    let mut files = Vec::new();
    for entry in fs::read_dir(crates).expect("the crates") {
        let at = entry.expect("a crate").path();
        // These two ship nothing.
        if at.ends_with("neue-lanes") || at.ends_with("xtask") {
            continue;
        }
        for folder in [at.join("src"), at.join("apk/src/main")].into_iter().filter(|f| f.is_dir()) {
            sources(&folder, &mut files);
        }
    }
    files.sort();
    assert!(files.len() > 900, "{} files", files.len());
    let mut found: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut sites = Vec::new();
    for file in &files {
        let name = file.strip_prefix(crates).expect("in the crates").to_string_lossy().replace('\\', "/");
        let source = fs::read_to_string(file).expect("a source");
        let rust = file.extension().is_some_and(|e| e == "rs");
        for line in said(&source, rust) {
            let many = names(line);
            found
                .entry(name.clone())
                .or_default()
                .extend((0..many).map(|_| kotlin::trim(line).chars().take(120).collect()));
            if line.contains(SITE) {
                sites.push(format!("{name}: {}", kotlin::trim(line)));
            }
        }
    }
    found.retain(|_, lines| !lines.is_empty());
    assert!(sites.is_empty(), "an example is an address nobody has, such as desk.example.com:\n{}", sites.join("\n"));
    let kept: BTreeMap<&str, usize> = NOT_SAID.iter().map(|(file, many, _)| (*file, *many)).collect();
    let new: Vec<String> = found
        .iter()
        .filter(|(file, lines)| kept.get(file.as_str()) != Some(&lines.len()))
        .map(|(file, lines)| format!("{file} ({}):\n  {}", lines.len(), lines.join("\n  ")))
        .collect();
    assert!(new.is_empty(), "say what the person is to whoever reads it:\n{}", new.join("\n"));
    let gone: Vec<&&str> = kept.keys().filter(|file| !found.contains_key(**file)).collect();
    assert!(gone.is_empty(), "take them off the list: {gone:?}");
}

#[test]
fn the_name_is_found_where_it_is_said() {
    assert_eq!(names("Ask kai, or kai's computer. Kai knows"), 3);
    assert_eq!(names("kai-master-tool, com.kaiharimoto, kai_words(), kai/my-site"), 0);
}
