//! Every sentence that sends somebody to a place in Settings names one that is there, as Settings draws it: its family, its
//! topic and, where it says one, its row (B950). A place renamed or moved fails here with the sentences to change.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use neue_core::kotlin;
use neue_core::settings::settings_catalog::{self as catalog, SettingsFamily, SettingsTopic};

const ARROW: &str = " \u{203a} ";

/// The words Kotlin says as well, held to it by a lane or a fixture: they change in both at the switch, and are listed in
/// `docs/rust/bugs/B950.md`. How many there are in a file.
const AFTER_THE_SWITCH: &[(&str, usize)] = &[
    ("neue-ai/src/crews/schedule_runs.rs", 1),
    ("neue-core/src/ai/brain/sleep/sleep_profile.rs", 1),
    ("neue-core/src/ai/crew/schedules.rs", 2),
    ("neue-core/src/ai/lab/lab_budget.rs", 1),
    ("neue-core/src/ai/swarm/keep/keeper_verdict.rs", 1),
    ("neue-core/src/ai/tool_tiers.rs", 2),
    ("neue-core/src/duel/lounge/lounge_probe.rs", 1),
    ("neue-core/src/operator/operator_door.rs", 1),
    ("neue-core/src/operator/operator_probe.rs", 1),
    ("neue-core/src/operator/unattended.rs", 2),
    ("neue-core/src/site/site_publish.rs", 1),
    ("neue-core/src/sync/cloud_sign_in.rs", 1),
    ("neue-core/src/sync/cloud_stores.rs", 3),
    ("neue-pages/src/lab/desk.rs", 1),
    ("neue-pages/src/tools/brains.rs", 1),
    ("neue-pages/src/tools/policy.rs", 1),
    ("neue-pages/src/world/runs.rs", 1),
];

/// The system's own settings, not the app's.
const SYSTEMS: &[&str] = &["Privacy & Security", "Apps \u{203a} Neue Master Tool"];

fn sources(folder: &Path, into: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).expect("a folder") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            sources(&path, into);
        } else if path.extension().is_some_and(|e| e == "rs") {
            into.push(path);
        }
    }
}

/// A file's words as they are said: its comments and its tests left out, a string that goes on to a second line joined.
fn said(source: &str) -> String {
    let source = source.split("\n#[cfg(test)]\nmod ").next().unwrap_or(source);
    let source = source.split("\n#[cfg(all(test, ").next().unwrap_or(source);
    let code: Vec<&str> = source.lines().filter(|line| !kotlin::trim_start(line).starts_with("//")).collect();
    let mut out = String::new();
    for line in code {
        match line.strip_suffix('\\') {
            Some(open) => out += if out.ends_with('\n') { open } else { kotlin::trim_start(open) },
            None if out.ends_with('\n') || out.is_empty() => out += &format!("{line}\n"),
            None => out += &format!("{}\n", kotlin::trim_start(line)),
        }
    }
    out.replace("\\u{203a}", "\u{203a}").replace("Settings > ", "Settings \u{203a} ")
}

/// What is wrong with a place, `rest` the words after "Settings ›"; none when it is there.
fn wrong(rest: &str) -> Option<&'static str> {
    let Some(family) = SettingsFamily::ENTRIES.into_iter().find(|f| rest.starts_with(f.title())) else {
        return Some("no family");
    };
    let Some(rest) = rest[family.title().len()..].strip_prefix(ARROW) else { return Some("no topic") };
    let mut topics = SettingsTopic::ENTRIES.into_iter().filter(|t| t.family() == family);
    let Some(topic) = topics.find(|t| rest.starts_with(t.title())) else { return Some("no such topic there") };
    let rest = rest[topic.title().len()..].strip_prefix(ARROW)?;
    (!catalog::rows(topic).any(|row| rest.starts_with(row))).then_some("no such row there")
}

/// The rows given to `places::to` that are not in the topic beside them.
fn astray(source: &str) -> Vec<String> {
    let calls = source.split("places::to(").skip(1).filter_map(|call| {
        let (topic, rest) = kotlin::trim_start(call).strip_prefix("SettingsTopic::")?.split_once(',')?;
        let row = kotlin::trim_start(rest).strip_prefix("Some(\"").and_then(|row| row.split('"').next());
        let of = SettingsTopic::ENTRIES.into_iter().find(|t| format!("{t:?}") == topic).expect("a topic");
        row.filter(|row| !catalog::rows(of).any(|r| r == *row)).map(|row| format!("{topic} has no row {row:?}"))
    });
    calls.collect()
}

#[test]
fn every_place_in_settings_a_sentence_sends_to_is_there() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("the crates");
    let mut files = Vec::new();
    for entry in fs::read_dir(crates).expect("the crates") {
        let src = entry.expect("a crate").path().join("src");
        if src.is_dir() && !src.starts_with(crates.join("neue-lanes")) {
            sources(&src, &mut files);
        }
    }
    files.sort();
    let (mut found, mut lost) = (0, BTreeMap::<String, Vec<String>>::new());
    for file in files {
        let name = file.strip_prefix(crates).expect("in the crates").to_string_lossy().replace('\\', "/");
        // What makes them.
        if name == "neue-pages/src/places.rs" {
            continue;
        }
        let source = fs::read_to_string(&file).expect("a source");
        found += source.matches("places::to(SettingsTopic").count();
        for row in astray(&source) {
            lost.entry(name.clone()).or_default().push(row);
        }
        let words = said(&source);
        let from = format!("Settings{ARROW}");
        for (at, _) in words.match_indices(&from) {
            let rest = &words[at + from.len()..];
            if SYSTEMS.iter().any(|s| rest.starts_with(s)) {
                continue;
            }
            found += 1;
            if let Some(why) = wrong(rest) {
                let shown: String = rest.chars().take_while(|c| *c != '\n').take(70).collect();
                lost.entry(name.clone()).or_default().push(format!("{why}: Settings{ARROW}{shown}"));
            }
        }
    }
    assert!(found > 20, "{found} sentences: they are said another way now");
    let kept: BTreeMap<&str, usize> = AFTER_THE_SWITCH.iter().copied().collect();
    let new: Vec<String> = lost
        .iter()
        .filter(|(file, said)| kept.get(file.as_str()) != Some(&said.len()))
        .map(|(file, said)| format!("{file} ({}):\n  {}", said.len(), said.join("\n  ")))
        .collect();
    assert!(new.is_empty(), "say the family, the topic and the row as Settings draws them:\n{}", new.join("\n"));
    let done: Vec<&&str> = kept.keys().filter(|file| !lost.contains_key(**file)).collect();
    assert!(done.is_empty(), "right by now, so take them off the list: {done:?}");
}

/// Kotlin's words for a place are for the tests that hold a window to its picture: the app never asks for them.
#[test]
fn no_code_of_the_app_says_places_as_the_studio_does() {
    let mut files = Vec::new();
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    for entry in fs::read_dir(crates).expect("the crates") {
        let src = entry.expect("a crate").path().join("src");
        if src.is_dir() {
            sources(&src, &mut files);
        }
    }
    assert!(files.len() > 500, "{} files", files.len());
    let asks = |path: &PathBuf| {
        let source = fs::read_to_string(path).expect("a file");
        source.lines().any(|line| line.contains("as_the_studio(") && !line.contains("pub fn as_the_studio("))
    };
    let asked: Vec<&PathBuf> = files.iter().filter(|path| asks(path)).collect();
    assert!(asked.is_empty(), "{asked:?}");
}
