//! A lane's answers written anew from the Rust code, for when the Kotlin app is gone and what the app does is meant to change
//! (`docs/rust/start/CLAUDE.md`, "The kept answers"). Only what differs is written, so a diff of the file is what changed.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde_json::Value;

use crate::{FixtureError, Lane, MANIFEST, diff, parse, private_looking, read, read_manifest, sha256_hex};

/// `kept` where `new` agrees with it, part by part, so that what is held within a tolerance stays held so; else `new`.
fn joined(kept: &Value, new: Value) -> Value {
    if diff(kept, &new).is_empty() {
        return kept.clone();
    }
    match (kept, new) {
        (Value::Object(kept), Value::Object(new)) => {
            let part = |(key, value): (String, Value)| {
                let value = kept.get(&key).map_or(value.clone(), |was| joined(was, value));
                (key, value)
            };
            Value::Object(new.into_iter().map(part).collect())
        }
        (Value::Array(kept), Value::Array(new)) if kept.len() == new.len() => {
            Value::Array(kept.iter().zip(new).map(|(was, value)| joined(was, value)).collect())
        }
        (_, new) => new,
    }
}

/// What was written of a lane.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Written {
    /// The cases whose answer is another now.
    pub cases: Vec<String>,
    /// Each kind of change there is, in how many of them, the commonest first: hundreds of answers may hold one new word.
    pub kinds: Vec<(String, usize)>,
}

/// What a value is called in a kind of change.
fn called(value: &Value) -> String {
    let text = value.to_string();
    let sum = value.as_str().is_some_and(|s| s.len() == 64 && s.chars().all(|c| c.is_ascii_hexdigit()));
    match text.char_indices().nth(120) {
        _ if sum => "a sum".to_string(),
        Some((at, _)) => format!("{}\u{2026}", &text[..at]),
        None => text,
    }
}

/// Every kind of change from `was` to `new`, into `found`: where, without the places in lists, and what.
fn kinds(at: &str, was: &Value, new: &Value, found: &mut Vec<String>) {
    if diff(was, new).is_empty() {
        return;
    }
    match (was, new) {
        (Value::Object(was), Value::Object(new)) => {
            for (key, value) in was.iter().filter(|(key, _)| !new.contains_key(*key)) {
                found.push(format!("{at}.{key} gone: {}", called(value)));
            }
            for (key, value) in new {
                match was.get(key) {
                    Some(was) => kinds(&format!("{at}.{key}"), was, value, found),
                    None => found.push(format!("{at}.{key} new: {}", called(value))),
                }
            }
        }
        (Value::Array(was), Value::Array(new)) if was.len() == new.len() => {
            for (was, new) in was.iter().zip(new) {
                kinds(&format!("{at}[]"), was, new, found);
            }
        }
        // A list with one more in the middle: what came and what went, and not everything after it.
        (Value::Array(was), Value::Array(new)) => {
            let mut left: Vec<&Value> = was.iter().collect();
            for value in new {
                match left.iter().position(|was| diff(was, value).is_empty()) {
                    Some(place) => _ = left.remove(place),
                    None => found.push(format!("{at}[] new: {}", called(value))),
                }
            }
            found.extend(left.into_iter().map(|value| format!("{at}[] gone: {}", called(value))));
        }
        _ => found.push(format!("{at}: {} \u{2192} {}", called(was), called(new))),
    }
}

/// The lane `name` of the folder `dir`, each case that `answer` answers otherwise given that answer; which those are, and what changed.
/// A case written into the file by hand is taken as it stands: its `expect` may be `null`.
///
/// # Errors
///
/// When the file is no lane, or holds what looks like a person's own.
pub fn rewrite(dir: &Path, name: &str, answer: &dyn Fn(&Value) -> Value) -> Result<Written, FixtureError> {
    let manifest = read_manifest(dir)?;
    let entry = manifest.lanes.get(name).ok_or_else(|| FixtureError::UnknownLane { lane: name.to_string() })?;
    let path = dir.join(&entry.file);
    let bytes = read(&path)?;
    let mut lane: Lane = parse(&path, &bytes)?;
    let (mut changed, mut counts) = (Vec::new(), BTreeMap::<String, usize>::new());
    for case in &mut lane.cases {
        let new = answer(&case.input);
        if diff(&case.expect, &new).is_empty() {
            continue;
        }
        let mut found = Vec::new();
        kinds("$", &case.expect, &new, &mut found);
        found.sort_unstable();
        found.dedup();
        for kind in found {
            *counts.entry(kind).or_default() += 1;
        }
        case.expect = joined(&case.expect, new);
        for value in [&case.input, &case.expect] {
            if let Some(what) = private_looking(value) {
                return Err(FixtureError::Private { file: entry.file.clone(), what });
            }
        }
        changed.push(case.name.clone());
    }
    let io = |error: std::io::Error| FixtureError::Io { path: path.clone(), error: error.to_string() };
    let text = |value: &Value| serde_json::to_string(value).map_err(|error| io(error.into()));
    let mut written = bytes.clone();
    if !changed.is_empty() {
        // A case a line, as the file has them: one that agrees keeps its very bytes.
        let words = String::from_utf8_lossy(&bytes);
        let mut lines: Vec<String> = words.split('\n').map(str::to_string).collect();
        for case in lane.cases.iter().filter(|case| changed.contains(&case.name)) {
            let head = format!("{{\"name\":{},", text(&Value::String(case.name.clone()))?);
            let at = lines.iter().position(|line| line.starts_with(&head));
            let place = at.map(|at| &mut lines[at]).ok_or_else(|| FixtureError::LaneHeader {
                lane: name.to_string(),
                what: format!("the case {:?} does not begin a line of its own with its name", case.name),
            })?;
            let end = if place.ends_with(',') { "," } else { "" };
            let note = case.note.as_ref().map(|note| text(&Value::String(note.clone()))).transpose()?;
            let note = note.map(|note| format!(",\"note\":{note}")).unwrap_or_default();
            *place = format!("{head}\"input\":{},\"expect\":{}{note}}}{end}", text(&case.input)?, text(&case.expect)?);
        }
        written = lines.join("\n").into_bytes();
        fs::write(&path, &written).map_err(io)?;
    }
    let at = dir.join(MANIFEST);
    let list = String::from_utf8_lossy(&read(&at)?).into_owned();
    let count = |cases: usize, sha: &str| format!("\"cases\":{cases},\"sha256\":\"{sha}\"");
    let new = list.replace(&count(entry.cases, &entry.sha256), &count(lane.cases.len(), &sha256_hex(&written)));
    if new != list {
        fs::write(&at, new).map_err(io)?;
    }
    let mut all: Vec<(String, usize)> = counts.into_iter().collect();
    all.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    Ok(Written { cases: changed, kinds: all })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{committed_dir, load_lane, run_lane};
    use serde_json::json;

    /// A folder with one of the committed lanes, and the whole manifest.
    fn one_lane(dir: &Path) {
        for file in ["base45.json", MANIFEST] {
            fs::copy(committed_dir().join(file), dir.join(file)).expect("copied");
        }
    }

    /// The answers of a made-up port: what the lane holds, but for one case.
    fn otherwise(dir: &Path, name: &str, case: usize) -> (String, impl Fn(&Value) -> Value + use<>) {
        let lane = load_lane(dir, &read_manifest(dir).expect("a manifest"), name).expect("a lane");
        let other = lane.cases[case].clone();
        let answers: Vec<(Value, Value)> = lane.cases.into_iter().map(|c| (c.input, c.expect)).collect();
        let input = other.input;
        (other.name, move |asked: &Value| {
            let kept = answers.iter().find(|(input, _)| input == asked).expect("asked").1.clone();
            if *asked == input { json!({ "another": "answer" }) } else { kept }
        })
    }

    #[test]
    fn only_the_case_that_differs_is_written_and_the_folder_is_whole_again() {
        let scratch = tempfile::tempdir().expect("a folder");
        let dir = scratch.path();
        one_lane(dir);
        let was = fs::read_to_string(dir.join("base45.json")).expect("read");
        let (case, answer) = otherwise(dir, "base45", 1);
        let written = rewrite(dir, "base45", &answer).expect("written");
        assert_eq!(written.cases, [case]);
        assert!(written.kinds.contains(&("$.another new: \"answer\"".to_string(), 1)), "{written:?}");
        let now = fs::read_to_string(dir.join("base45.json")).expect("read");
        assert_eq!(was.lines().zip(now.lines()).filter(|(a, b)| a != b).count(), 1);
        let manifest = read_manifest(dir).expect("whole");
        assert!(run_lane(dir, &manifest, "base45", &answer).expect("read").agrees());
        assert_eq!(rewrite(dir, "base45", &answer).expect("read"), Written::default(), "and nothing more");
    }

    #[test]
    fn one_more_in_the_middle_of_a_list_is_one_change() {
        let mut found = Vec::new();
        let (was, new) =
            (json!({ "names": ["a", "b", "c"], "n": 1 }), json!({ "names": ["a", "x", "b", "c"], "n": 2 }));
        kinds("$", &was, &new, &mut found);
        assert_eq!(found, ["$.n: 1 \u{2192} 2", "$.names[] new: \"x\""]);
    }

    #[test]
    fn a_case_written_by_hand_is_answered_and_counted() {
        let scratch = tempfile::tempdir().expect("a folder");
        let dir = scratch.path();
        one_lane(dir);
        let was = fs::read_to_string(dir.join("base45.json")).expect("read");
        let more = "},\n{\"name\":\"one more\",\"input\":{\"op\":\"mine\"},\"expect\":null}\n]}";
        let at = was.rfind("}\n]}").expect("the last case");
        fs::write(dir.join("base45.json"), format!("{}{more}\n", &was[..at])).expect("written");
        let kept = serde_json::from_str::<Lane>(&was).expect("a lane").cases;
        let answer =
            |asked: &Value| kept.iter().find(|c| c.input == *asked).map_or(json!("mine"), |c| c.expect.clone());
        assert_eq!(rewrite(dir, "base45", &answer).expect("written").cases, ["one more"]);
        let lane = load_lane(dir, &read_manifest(dir).expect("whole"), "base45").expect("whole");
        assert_eq!((lane.cases.len(), &lane.cases[kept.len()].expect), (kept.len() + 1, &json!("mine")));
    }
}
