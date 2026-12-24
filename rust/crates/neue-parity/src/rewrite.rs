//! A lane's answers written anew from the Rust code, for when the Kotlin app is gone and what the app does is meant to change
//! (`docs/rust/start/CLAUDE.md`, "The kept answers"). Only what differs is written, so a diff of the file is what changed.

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

/// The lane `name` of the folder `dir`, each case that `answer` answers otherwise given that answer; the names of those cases.
/// A case written into the file by hand is taken as it stands: its `expect` may be `null`.
///
/// # Errors
///
/// When the file is no lane, or holds what looks like a person's own.
pub fn rewrite(dir: &Path, name: &str, answer: &dyn Fn(&Value) -> Value) -> Result<Vec<String>, FixtureError> {
    let manifest = read_manifest(dir)?;
    let entry = manifest.lanes.get(name).ok_or_else(|| FixtureError::UnknownLane { lane: name.to_string() })?;
    let path = dir.join(&entry.file);
    let bytes = read(&path)?;
    let mut lane: Lane = parse(&path, &bytes)?;
    let mut changed = Vec::new();
    for case in &mut lane.cases {
        let new = answer(&case.input);
        if diff(&case.expect, &new).is_empty() {
            continue;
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
    Ok(changed)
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
        assert_eq!(rewrite(dir, "base45", &answer).expect("written"), [case]);
        let now = fs::read_to_string(dir.join("base45.json")).expect("read");
        assert_eq!(was.lines().zip(now.lines()).filter(|(a, b)| a != b).count(), 1);
        let manifest = read_manifest(dir).expect("whole");
        assert!(run_lane(dir, &manifest, "base45", &answer).expect("read").agrees());
        assert_eq!(rewrite(dir, "base45", &answer).expect("read"), Vec::<String>::new(), "and nothing more");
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
        assert_eq!(rewrite(dir, "base45", &answer).expect("written"), ["one more"]);
        let lane = load_lane(dir, &read_manifest(dir).expect("whole"), "base45").expect("whole");
        assert_eq!((lane.cases.len(), &lane.cases[kept.len()].expect), (kept.len() + 1, &json!("mine")));
    }
}
