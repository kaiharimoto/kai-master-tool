//! What a person counts on of the sync, asked of every script `sync-engine` drew (R7.10a): whatever was edited, cut off,
//! forgotten or said by a clock that is wrong, a few quiet rounds later every device holds the same files and nobody has
//! anything more to say.

use std::collections::BTreeMap;
use std::path::PathBuf;

use neue_core::sync::sha256;
use neue_lanes::LANES;
use serde_json::{Value, json};

/// Rounds in which nobody edits anything and nothing goes wrong.
const QUIET: usize = 6;

/// A device's files by what they hold, as an answer says it: the first letters of its hash.
type Held = BTreeMap<String, BTreeMap<String, String>>;

fn hash(text: &str) -> String {
    let bytes = text.strip_prefix("hex:").map_or_else(
        || text.as_bytes().to_vec(),
        |hex| (0..hex.len()).step_by(2).map(|i| u8::from_str_radix(&hex[i..i + 2], 16).expect("hex")).collect(),
    );
    sha256::hex(&bytes)[..12].to_string()
}

fn text(v: &Value) -> &str {
    v.as_str().expect("a text")
}

/// The script with its quiet rounds after it, and how many syncs one round is.
fn quieted(input: &Value) -> (Value, usize) {
    let mut steps = input["steps"].as_array().expect("steps").clone();
    let mut devices: Vec<(String, String)> = Vec::new();
    for s in steps.iter().filter(|s| s[0] == "sync") {
        let pair = (text(&s[1]).to_string(), text(&s[2]).to_string());
        if !devices.contains(&pair) {
            devices.push(pair);
        }
    }
    let apart = steps.iter().any(|s| s[0] == "copy");
    for _ in 0..QUIET {
        // Each store hears of the other before its own devices look. Two that always look at one moment, each before it
        // hears, swap their two versions of a guide for ever (Kotlin's fault, kept): one look out of step ends it.
        for (store, other, own) in [("s", "t", "devices/desk.json"), ("t", "s", "devices/phone.json")] {
            if apart {
                steps.push(json!(["copy", other, store, own]));
            }
            steps.extend(devices.iter().filter(|(_, s)| s == store).map(|(d, s)| json!(["sync", d, s, {}])));
        }
    }
    (json!({ "op": "script", "brief": true, "steps": steps }), devices.len())
}

/// Why a script does not settle, if it does not.
fn unsettled(input: &Value) -> Option<String> {
    let (input, round) = quieted(input);
    let lane = LANES.iter().find(|l| l.name == "sync-engine").expect("the lane");
    let answers = (lane.answer)(&input);
    let (steps, answers) = (input["steps"].as_array().expect("steps"), answers.as_array().expect("answers"));
    let mut held = Held::new();
    for (step, answer) in steps.iter().zip(answers) {
        let files = held.entry(text(&step[1]).to_string());
        match text(&step[0]) {
            "put" => {
                files.or_default().insert(text(&step[2]).to_string(), hash(text(&step[3])));
            }
            "del" => {
                files.or_default().remove(text(&step[2]));
            }
            "sync" => {
                let files = files.or_default();
                for (path, now) in answer["here"].as_object().expect("files") {
                    match now {
                        Value::Null => files.remove(path),
                        now => files.insert(path.clone(), text(&now[0]).to_string()),
                    };
                }
            }
            _ => {}
        }
    }
    let last: Vec<&Value> = answers.iter().filter(|a| a.get("end").is_some()).rev().take(round).collect();
    // A guide whose file does not read stops its device until the person mends it: said, and nothing is written over.
    let stopped = |a: &&Value| a["end"]["said"].as_str().is_some_and(|s| s.contains("Cannot read"));
    if last.iter().any(stopped) {
        return None;
    }
    if let Some(end) = last.iter().find(|a| a["end"].get("ok").is_none()) {
        return Some(format!("it still ends in {}", end["end"]));
    }
    let mut devices = held.iter();
    let (first, files) = devices.next()?;
    for (device, other) in devices {
        let differs: Vec<&String> =
            files.keys().chain(other.keys()).filter(|p| files.get(*p) != other.get(*p)).collect();
        if !differs.is_empty() {
            return Some(format!("{first} and {device} hold other {differs:?}"));
        }
    }
    let busy = last.iter().find(|a| a["end"]["ok"][1][0] != 0 || a["end"]["ok"][1][1] != 0)?;
    Some(format!("a quiet round still moves files: {}", busy["asked"]))
}

#[test]
fn every_device_comes_to_hold_the_same() {
    let folder = std::env::var_os("SYNC_SETTLES").map_or_else(neue_parity::committed_dir, PathBuf::from);
    let lane = std::fs::read_to_string(folder.join("sync-engine.json")).expect("the lane's file");
    let lane: Value = serde_json::from_str(&lane).expect("JSON");
    let drawn = |c: &&Value| c["input"]["op"] == "script" && text(&c["name"]).contains(" drawn ");
    let cases: Vec<&Value> = lane["cases"].as_array().expect("cases").iter().filter(drawn).collect();
    assert!(cases.len() >= 60, "{} scripts", cases.len());
    let found: Vec<String> =
        cases.iter().filter_map(|c| unsettled(&c["input"]).map(|why| format!("{}: {why}", text(&c["name"])))).collect();
    assert!(found.is_empty(), "{} of {} never settle:\n{}", found.len(), cases.len(), found.join("\n"));
}
