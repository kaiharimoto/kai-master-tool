//! Every sentence that sends somebody to a place in Settings names one that is there, as Settings draws it: its family, its
//! topic and, where it says one, its row (B950). A place renamed or moved fails here with the sentences to change.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use neue_core::kotlin;
use neue_core::settings::settings_catalog::{self as catalog, SettingsFamily, SettingsTopic};

#[path = "../../../shipped.rs"]
mod shipped;

const ARROW: &str = " \u{203a} ";

/// Sentences that name Settings and no place in it, how many there are in a file, and why none is owed.
const NO_PLACE: &[(&str, usize, &str)] = &[
    ("neue-core/src/ai/ai_settings.rs", 1, "of any setting that guards Ai, told to Ai"),
    ("neue-core/src/ai/lab/lab_desk.rs", 2, "told to Claude, who cannot press there"),
    ("neue-core/src/ai/providers/setup_guide.rs", 1, "of all that the setup asks"),
    ("neue-core/src/operator/operator_reach.rs", 2, "told to Claude, who cannot press there"),
    ("neue-pages/src/showcase.rs", 1, "a label with no room for more, of a sensor that is most often not there"),
    ("neue-pages/src/start.rs", 1, "of all that the setup asks"),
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
    let source = shipped::own(source);
    let code: Vec<&str> = source.lines().filter(|line| !kotlin::trim_start(line).starts_with("//")).collect();
    let mut out = String::new();
    for line in code {
        match line.strip_suffix('\\') {
            Some(open) => out += if out.ends_with('\n') { open } else { kotlin::trim_start(open) },
            None if out.ends_with('\n') || out.is_empty() => out += &format!("{line}\n"),
            None => out += &format!("{}\n", kotlin::trim_start(line)),
        }
    }
    out.replace("\\u{203a}", "\u{203a}").replace(" > ", ARROW)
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

/// Every file of the app's by its name, and its words.
fn every(crates: &Path) -> Vec<(String, String)> {
    let mut files = Vec::new();
    for entry in fs::read_dir(crates).expect("the crates") {
        let src = entry.expect("a crate").path().join("src");
        if src.is_dir() && !src.starts_with(crates.join("neue-lanes")) {
            sources(&src, &mut files);
        }
    }
    files.sort();
    let of = |file: PathBuf| {
        let name = file.strip_prefix(crates).expect("in the crates").to_string_lossy().replace('\\', "/");
        // What makes the places.
        (name != "neue-pages/src/places.rs").then(|| (name, said(&fs::read_to_string(&file).expect("a source"))))
    };
    files.into_iter().filter_map(of).collect()
}

#[test]
fn every_place_in_settings_a_sentence_sends_to_is_there() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("the crates");
    let (mut found, mut lost) = (0, BTreeMap::<String, Vec<String>>::new());
    for (name, words) in every(crates) {
        let source = fs::read_to_string(crates.join(&name)).expect("a source");
        found += source.matches("places::to(SettingsTopic").count();
        for row in astray(&source) {
            lost.entry(name.clone()).or_default().push(row);
        }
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
    let lost: Vec<String> = lost.iter().map(|(file, said)| format!("{file}:\n  {}", said.join("\n  "))).collect();
    assert!(lost.is_empty(), "say the family, the topic and the row as Settings draws them:\n{}", lost.join("\n"));
}

/// Where a sentence tells somebody to go to Settings, or that a thing is there, it says where in Settings.
#[test]
fn a_sentence_that_sends_to_settings_says_where_in_it() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().expect("the crates");
    let mut bare = BTreeMap::<String, Vec<String>>::new();
    for (name, words) in every(crates) {
        for way in ["in Settings", "to Settings", "open Settings", "Open Settings"] {
            for (at, _) in words.match_indices(way) {
                let rest = &words[at + way.len()..];
                if rest.starts_with(ARROW) || rest.starts_with(|c: char| c.is_alphanumeric()) {
                    continue;
                }
                let line = words[..at].rfind('\n').map_or(0, |n| n + 1);
                let shown: String = words[line..].chars().take_while(|c| *c != '\n').take(200).collect();
                bare.entry(name.clone()).or_default().push(shown);
            }
        }
    }
    let kept: BTreeMap<&str, usize> = NO_PLACE.iter().map(|(file, many, _)| (*file, *many)).collect();
    let new: Vec<String> = bare
        .iter()
        .filter(|(file, said)| kept.get(file.as_str()) != Some(&said.len()))
        .map(|(file, said)| format!("{file} ({}):\n  {}", said.len(), said.join("\n  ")))
        .collect();
    assert!(new.is_empty(), "say where in Settings:\n{}", new.join("\n"));
    let gone: Vec<&&str> = kept.keys().filter(|file| !bare.contains_key(**file)).collect();
    assert!(gone.is_empty(), "take them off the list: {gone:?}");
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

/// Whoever presses something that leads to Settings is sent to the place it speaks of, and not to the first there is (B1722): the
/// rail's own row and its key alone open Settings as such.
#[test]
fn what_leads_to_settings_leads_to_a_place_in_it() {
    let mut files = Vec::new();
    sources(&Path::new(env!("CARGO_MANIFEST_DIR")).join("../neue-pages/src"), &mut files);
    let bare = |path: &PathBuf| fs::read_to_string(path).expect("a source").matches("PageId::Settings, None").count();
    let found: BTreeMap<String, usize> = files
        .iter()
        .map(|path| (path.file_name().expect("a name").to_string_lossy().into_owned(), bare(path)))
        .filter(|(_, many)| *many > 0)
        .collect();
    assert_eq!(found, BTreeMap::from([("rail.rs".to_string(), 1)]), "say where: App::go_to_settings");
}
