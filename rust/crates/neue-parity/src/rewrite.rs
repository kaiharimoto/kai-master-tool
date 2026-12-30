//! A lane's answers written anew from the Rust code, for when the Kotlin app is gone and what the app does is meant to change
//! (`docs/rust/start/CLAUDE.md`, "The kept answers"). Only what differs is written, so a diff of the file is what changed.

use std::collections::BTreeMap;
use std::fs;
use std::panic::{self, AssertUnwindSafe};
use std::path::Path;

use serde_json::Value;

use crate::words::{Words, apart, listen, sums};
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
fn kinds(at: &str, was: &Value, new: &Value, words: &Words, found: &mut Vec<String>) {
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
                    Some(was) => kinds(&format!("{at}.{key}"), was, value, words, found),
                    None => found.push(format!("{at}.{key} new: {}", called(value))),
                }
            }
        }
        (Value::Array(was), Value::Array(new)) if was.len() == new.len() => {
            for (was, new) in was.iter().zip(new) {
                kinds(&format!("{at}[]"), was, new, words, found);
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
        (Value::String(was), Value::String(new)) => told(at, was, new, words, found),
        _ => found.push(format!("{at}: {} \u{2192} {}", called(was), called(new))),
    }
}

/// The change from the text `was` to `new`: where they hold sums, of the words behind those, as far as the words are kept.
fn told(at: &str, was: &str, new: &str, words: &Words, found: &mut Vec<String>) {
    let (before, after) = (sums(was), sums(new));
    let text = |text: &str| called(&Value::String(text.to_string()));
    let sum = |word: &&str| word.len() == 64 || words.find(word).is_some();
    if before.is_empty() || before.len() != after.len() || !before.iter().chain(&after).all(sum) {
        found.push(format!("{at}: {} \u{2192} {}", text(was), text(new)));
        return;
    }
    for (was, new) in before.iter().zip(&after).filter(|(was, new)| was != new) {
        let (Some(was), Some(new)) = (words.find(was), words.find(new)) else {
            found.push(format!(
                "{at}: a sum \u{2192} a sum, and the words before are not kept (--words, before a change)"
            ));
            continue;
        };
        let at = format!("{at} (its words)");
        let whole = |text: &str| serde_json::from_str::<Value>(text).ok().filter(|v| v.is_object() || v.is_array());
        if let (Some(was), Some(new)) = (whole(&was), whole(&new))
            && !diff(&was, &new).is_empty()
        {
            kinds(&at, &was, &new, words, found);
        } else if was.contains('\n') && new.contains('\n') {
            let lines = |text: &str| Value::from(text.split('\n').collect::<Vec<_>>());
            kinds(&at, &lines(&was), &lines(&new), words, found);
        } else {
            let (was, new) = apart(&was, &new);
            found.push(format!("{at}: {} \u{2192} {}", text(&was), text(&new)));
        }
    }
}

/// Every kind of change `answer` makes to the lane `name` of the folder `dir`, as [`rewrite`] would say it, and nothing written. A
/// case it panics on is one kind more: the lane's own report has the words, and is never lost to it.
///
/// # Errors
///
/// When the file is no lane.
pub fn changes(
    dir: &Path,
    name: &str,
    answer: &dyn Fn(&Value) -> Value,
    words: &Words,
) -> Result<Written, FixtureError> {
    let lane = crate::load_lane(dir, &read_manifest(dir)?, name)?;
    let mut counts = BTreeMap::new();
    let mut changed = Vec::new();
    for case in &lane.cases {
        listen();
        let Ok(new) = panic::catch_unwind(AssertUnwindSafe(|| answer(&case.input))) else {
            *counts.entry("a panic".to_string()).or_default() += 1;
            changed.push(case.name.clone());
            continue;
        };
        if !diff(&case.expect, &new).is_empty() {
            count(&case.expect, &new, words, &mut counts);
            changed.push(case.name.clone());
        }
    }
    Ok(Written { cases: changed, kinds: commonest(counts) })
}

/// The kinds of change of one case, each counted once.
fn count(was: &Value, new: &Value, words: &Words, counts: &mut BTreeMap<String, usize>) {
    let mut found = Vec::new();
    kinds("$", was, new, words, &mut found);
    found.sort_unstable();
    found.dedup();
    for kind in found {
        *counts.entry(kind).or_default() += 1;
    }
}

fn commonest(counts: BTreeMap<String, usize>) -> Vec<(String, usize)> {
    let mut all: Vec<(String, usize)> = counts.into_iter().collect();
    all.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    all
}

/// The lane `name` of the folder `dir`, each case that `answer` answers otherwise given that answer; which those are, and what changed.
/// A case written into the file by hand is taken as it stands: its `expect` may be `null`.
///
/// # Errors
///
/// When the file is no lane, or holds what looks like a person's own.
pub fn rewrite(
    dir: &Path,
    name: &str,
    answer: &dyn Fn(&Value) -> Value,
    words: &Words,
) -> Result<Written, FixtureError> {
    let manifest = read_manifest(dir)?;
    let entry = manifest.lanes.get(name).ok_or_else(|| FixtureError::UnknownLane { lane: name.to_string() })?;
    let path = dir.join(&entry.file);
    let bytes = read(&path)?;
    let mut lane: Lane = parse(&path, &bytes)?;
    let (mut changed, mut counts) = (Vec::new(), BTreeMap::<String, usize>::new());
    for case in &mut lane.cases {
        listen();
        let new = answer(&case.input);
        if diff(&case.expect, &new).is_empty() {
            continue;
        }
        count(&case.expect, &new, words, &mut counts);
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
            let at = lines.iter().position(|line| begins(line, &case.name));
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
    let entry_of = |cases: usize, sha: &str| format!("\"cases\":{cases},\"sha256\":\"{sha}\"");
    let new = list.replace(&entry_of(entry.cases, &entry.sha256), &entry_of(lane.cases.len(), &sha256_hex(&written)));
    if new != list {
        fs::write(&at, new).map_err(io)?;
    }
    Ok(Written { cases: changed, kinds: commonest(counts) })
}

/// Whether a line is the case called `name`: by what its name says and not by its bytes, for Kotlin wrote "\u{b7}" as `\u00b7`.
fn begins(line: &str, name: &str) -> bool {
    let first = |rest: &str| serde_json::Deserializer::from_str(rest).into_iter::<String>().next()?.ok();
    line.strip_prefix("{\"name\":").and_then(first).is_some_and(|it| it == name)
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

    fn none() -> Words {
        Words::of("/no/such/folder")
    }

    /// What was meant is told in its words once they were kept, and that they were not when they were not.
    #[test]
    fn a_sum_is_told_in_the_words_kept_of_it() {
        let scratch = tempfile::tempdir().expect("a folder");
        let dir = scratch.path();
        one_lane(dir);
        let answer = |said: &'static str| {
            move |asked: &Value| {
                let text = format!("{{\"asked\":{},{said}}}", Value::String(asked.to_string()));
                json!({ "sha256": crate::sha256_hex(text.as_bytes()) })
            }
        };
        let (before, after) = (answer("\"n\":1"), answer("\"n\":1,\"deckAges\":false"));
        rewrite(dir, "base45", &before, &none()).expect("written");
        let untold = changes(dir, "base45", &after, &none()).expect("told");
        assert!(untold.kinds.len() == 1 && untold.kinds[0].0.contains("not kept"), "{untold:?}");
        let words = Words::of(dir.join("words"));
        let kept = words.keep(dir, "base45", &before).expect("kept");
        assert!(kept.sums > 10 && kept.words == kept.sums && kept.differ == 0, "{kept:?}");
        let told = changes(dir, "base45", &after, &words).expect("told");
        assert_eq!(told.kinds, [("$.sha256 (its words).deckAges new: false".to_string(), told.cases.len())]);
        let differ = words.keep(dir, "base45", &after).expect("kept");
        assert_eq!((differ.sums, differ.differ), (0, told.cases.len()), "what differs is not the kept words");
        assert_eq!(rewrite(dir, "base45", &after, &words).expect("written").kinds, told.kinds);
    }

    /// Seventeen lanes have names Kotlin wrote with an escape, and none of those cases could be written again.
    #[test]
    fn a_case_whose_name_was_written_with_an_escape_is_written_again() {
        assert!(begins(r#"{"name":"decks \u00b7 1","input":1}"#, "decks \u{b7} 1"));
        assert!(begins("{\"name\":\"decks \u{b7} 1\",\"input\":1}", "decks \u{b7} 1"));
        assert!(!begins(r#"{"name":"decks \u00b7 10","input":1}"#, "decks \u{b7} 1"));
        assert!(!begins(r#"{"lane":"decks"}"#, "decks"));
        let scratch = tempfile::tempdir().expect("a folder");
        let dir = scratch.path();
        for file in ["ai-words.json", MANIFEST] {
            fs::copy(committed_dir().join(file), dir.join(file)).expect("copied");
        }
        let lane = load_lane(dir, &read_manifest(dir).expect("a manifest"), "ai-words").expect("a lane");
        let of = lane.cases.iter().position(|c| c.name.contains('\u{b7}')).expect("one written so");
        let (name, answers) = otherwise(dir, "ai-words", of);
        assert_eq!(rewrite(dir, "ai-words", &answers, &none()).expect("written").cases, [name]);
        assert!(rewrite(dir, "ai-words", &answers, &none()).expect("read again").cases.is_empty());
    }

    /// A panic is told beside the rest: one that got out took the lane's whole report with it, and a planted mistake looked missed.
    #[test]
    fn a_case_that_panics_is_a_kind_of_change() {
        let scratch = tempfile::tempdir().expect("a folder");
        let dir = scratch.path();
        one_lane(dir);
        let lane = load_lane(dir, &read_manifest(dir).expect("a manifest"), "base45").expect("a lane");
        let first = lane.cases[0].input.clone();
        let answer = move |asked: &Value| {
            assert_ne!(*asked, first, "a planted mistake");
            json!({ "another": "answer" })
        };
        let told = changes(dir, "base45", &answer, &none()).expect("told");
        assert_eq!(told.cases.len(), lane.cases.len());
        assert!(told.kinds.contains(&("a panic".to_string(), 1)), "{told:?}");
    }

    #[test]
    fn only_the_case_that_differs_is_written_and_the_folder_is_whole_again() {
        let scratch = tempfile::tempdir().expect("a folder");
        let dir = scratch.path();
        one_lane(dir);
        let was = fs::read_to_string(dir.join("base45.json")).expect("read");
        let (case, answer) = otherwise(dir, "base45", 1);
        let written = rewrite(dir, "base45", &answer, &none()).expect("written");
        assert_eq!(written.cases, [case]);
        assert!(written.kinds.contains(&("$.another new: \"answer\"".to_string(), 1)), "{written:?}");
        let now = fs::read_to_string(dir.join("base45.json")).expect("read");
        assert_eq!(was.lines().zip(now.lines()).filter(|(a, b)| a != b).count(), 1);
        let manifest = read_manifest(dir).expect("whole");
        assert!(run_lane(dir, &manifest, "base45", &answer).expect("read").agrees());
        assert_eq!(rewrite(dir, "base45", &answer, &none()).expect("read"), Written::default(), "and nothing more");
    }

    #[test]
    fn one_more_in_the_middle_of_a_list_is_one_change() {
        let mut found = Vec::new();
        let (was, new) =
            (json!({ "names": ["a", "b", "c"], "n": 1 }), json!({ "names": ["a", "x", "b", "c"], "n": 2 }));
        kinds("$", &was, &new, &none(), &mut found);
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
        assert_eq!(rewrite(dir, "base45", &answer, &none()).expect("written").cases, ["one more"]);
        let lane = load_lane(dir, &read_manifest(dir).expect("whole"), "base45").expect("whole");
        assert_eq!((lane.cases.len(), &lane.cases[kept.len()].expect), (kept.len() + 1, &json!("mine")));
    }
}
