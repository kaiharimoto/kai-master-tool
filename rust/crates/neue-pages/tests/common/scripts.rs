//! The answers of scripts of steps (`fixtures/pages/`, `fixtures/builder/`) written anew where the app answers otherwise: such a line
//! and no other, so that the change of the file is the change of the app. A file is written once all of its scripts were played to
//! their ends, or not at all.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde_json::{Map, Value, json};

use super::answers;
use super::said;

/// A file being written: its lines, and the scripts that have been played.
struct Open {
    lines: Vec<String>,
    played: BTreeSet<String>,
}

static OPEN: Mutex<BTreeMap<PathBuf, Open>> = Mutex::new(BTreeMap::new());

/// What stands in a line's place: each part of it as JSON, and the fields of its last by name.
enum Line {
    State(Map<String, Value>),
    Step([Value; 3], Map<String, Value>),
}

/// A script that is played to be written.
pub struct Written {
    file: PathBuf,
    kotlin: PathBuf,
    script: String,
    /// The fields that are lists, of which a step has only where they are another.
    lists: &'static [&'static str],
    now: Map<String, Value>,
    lines: Vec<(usize, Line)>,
}

/// Where `is` is another list than `was`: from which place, how many are gone, and what is new.
fn change(was: &[Value], is: &[Value]) -> Value {
    let front = was.iter().zip(is).take_while(|(a, b)| a == b).count();
    let back = was[front..].iter().rev().zip(is[front..].iter().rev()).take_while(|(a, b)| a == b).count();
    json!([front, was.len() - front - back, is[front..is.len() - back]])
}

/// `was` with `change` made to it; nothing where it has no such place.
fn changed(was: &Value, change: &Value) -> Option<Value> {
    let was = was.as_array()?;
    let at = usize::try_from(change[0].as_u64()?).ok()?;
    let gone = usize::try_from(change[1].as_u64()?).ok()?;
    let after = was.get(at + gone..)?;
    Some(was[..at].iter().chain(change[2].as_array()?).chain(after).cloned().collect())
}

/// `all` with its fields in the order they have in `kept`, the line it takes the place of.
fn fields(all: &Map<String, Value>, kept: &str) -> String {
    let mut order: Vec<&String> = all.keys().collect();
    order.sort_by_key(|key| kept.find(&format!("\"{key}\":")).unwrap_or(usize::MAX));
    let said = order.into_iter().map(|key| format!("{}:{}", Value::from(key.as_str()), all[key]));
    format!("{{{}}}", said.collect::<Vec<_>>().join(","))
}

impl Written {
    /// `script` of `file`, where answers are written; `kotlin`, a test of `:neue`'s, wrote it while that was there.
    pub fn of(file: &Path, kotlin: &str, script: &Value, lists: &'static [&'static str]) -> Option<Self> {
        answers::writing().then(|| Written {
            file: answers::tidy(file),
            kotlin: answers::kotlin_s(kotlin),
            script: script["script"].to_string(),
            lists,
            now: Map::new(),
            lines: Vec::new(),
        })
    }

    /// How the app stands before the first step, which `kept` says of it.
    pub fn begins(&mut self, kept: &Value, ours: Map<String, Value>) {
        if kept.as_object() != Some(&ours) {
            self.lines.push((0, Line::State(ours.clone())));
        }
        self.now = ours;
    }

    /// What step `n`, kept as `kept` and taken now as `does`, answers, says and leaves.
    pub fn step(
        &mut self,
        n: usize,
        kept: &Value,
        (does, answer): (Value, Value),
        said: Value,
        ours: Map<String, Value>,
    ) {
        let mut left = Map::new();
        for (key, is) in &ours {
            let was = self.now.get(key).unwrap_or(&Value::Null);
            let list = self.lists.contains(&key.as_str());
            // As it is kept, where that comes to the same.
            let same = kept[3]
                .get(key)
                .filter(|kept| if list { changed(was, kept).as_ref() == Some(is) } else { *kept == is });
            if let Some(same) = same {
                left.insert(key.clone(), same.clone());
            } else if was != is {
                let fresh = match (was.as_array(), is.as_array()) {
                    (Some(was), Some(is)) if list => change(was, is),
                    _ => is.clone(),
                };
                left.insert(key.clone(), fresh);
            }
        }
        if does != kept[0] || answer != kept[1] || said != kept[2] || kept[3].as_object() != Some(&left) {
            self.lines.push((n, Line::Step([does, answer, said], left)));
        }
        self.now = ours;
    }

    /// The script was played to its end; its file is written with the last of them, where a line of it is another.
    pub fn ends(self) {
        let mut open = OPEN.lock().expect("no hand let go of it");
        let of = open.entry(self.file.clone()).or_insert_with(|| {
            let text = std::fs::read_to_string(answers::kept(&self.file)).expect("the scripts");
            Open { lines: text.split('\n').map(String::from).collect(), played: BTreeSet::new() }
        });
        let head = |line: &String| line.starts_with("{\"script\":");
        let own = format!("{{\"script\":{},", self.script);
        let at = of.lines.iter().position(|line| line.starts_with(&own)).expect("the script's own line") + 1;
        let near = of.lines.iter().any(|line| line.contains("<today"));
        for (n, line) in &self.lines {
            let kept = of.lines[at + n].clone();
            let mut now = match line {
                Line::State(state) => fields(state, &kept),
                Line::Step([step, answer, said], left) => format!("[{step},{answer},{said},{}]", fields(left, &kept)),
            };
            if near {
                now = said::any_day(&now);
            }
            of.lines[at + n] = now + if kept.ends_with(',') { "," } else { "" };
        }
        of.played.insert(self.script);
        if of.played.len() == of.lines.iter().filter(|line| head(line)).count() {
            let now = of.lines.join("\n");
            let was = std::fs::read_to_string(answers::kept(&self.file)).expect("the scripts");
            if now != was {
                answers::write(&self.file, &self.kotlin, now.as_bytes());
            }
            open.remove(&self.file);
        }
    }
}

#[test]
fn a_list_that_is_another_is_said_by_where() {
    let list = |words: &str| words.split_whitespace().map(Value::from).collect::<Vec<_>>();
    for (was, is) in [("a b c", "a x c"), ("a b", "a b"), ("a a a", "a a"), ("", "a"), ("a b", ""), ("a b", "b a b")] {
        let (was, is) = (list(was), list(is));
        assert_eq!(changed(&was.clone().into(), &change(&was, &is)), Some(is.into()));
    }
    assert_eq!(change(&list("a b c d"), &list("a x y d")), json!([1, 2, ["x", "y"]]));
    assert_eq!(changed(&json!(["a"]), &json!([1, 1, []])), None, "a place it has not");
}

#[test]
fn only_what_is_another_is_written_of_a_step() {
    let state = |words: &[&str], view: &str| {
        let Value::Object(all) = json!({ "words": words, "view": view }) else { unreachable!() };
        all
    };
    let mut own = Written {
        file: PathBuf::new(),
        kotlin: PathBuf::new(),
        script: "0".into(),
        lists: &["words"],
        now: Map::new(),
        lines: Vec::new(),
    };
    own.begins(&json!({ "view": "a", "words": ["one", "two"] }), state(&["one", "more", "two"], "a"));
    // The same word goes, from another place; then nothing is another.
    own.step(
        1,
        &json!([["x"], null, null, { "words": [1, 1, []] }]),
        (json!(["x"]), Value::Null),
        Value::Null,
        state(&["one", "more"], "a"),
    );
    own.step(
        2,
        &json!([["y"], null, null, { "view": "b" }]),
        (json!(["y"]), Value::Null),
        Value::Null,
        state(&["one", "more"], "b"),
    );
    let said: Vec<(usize, String)> = own
        .lines
        .iter()
        .map(|(n, line)| match line {
            Line::State(all) => (*n, fields(all, r#"{"words":[],"view":"a"}"#)),
            Line::Step(_, left) => (*n, fields(left, "")),
        })
        .collect();
    let one = |n: usize, said: &str| (n, said.to_string());
    assert_eq!(said, [one(0, r#"{"words":["one","more","two"],"view":"a"}"#), one(1, r#"{"words":[2,1,[]]}"#)]);
}
