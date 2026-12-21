//! R5.2's lanes, the crash journal, in the shapes `ParityCrash.kt` wrote Kotlin's answers: `crash-journal` and
//! `crash-status`.

use neue_core::crash::CrashEntry;
use neue_core::crash::crash_entry::{self, crash_fingerprint, crash_journal};
use neue_core::crash::crash_status::{self, release_notes_book};
use neue_core::json;
use neue_core::kotlinx::{Config, Typed};
use serde_json::{Value, json};

fn field<'a>(input: &'a Value, key: &str) -> &'a Value {
    input.get(key).unwrap_or_else(|| panic!("the input has no {key:?}: {input}"))
}

fn text<'a>(input: &'a Value, key: &str) -> &'a str {
    field(input, key).as_str().unwrap_or_else(|| panic!("{key:?} is not text: {input}"))
}

fn texts(input: &Value, key: &str) -> Vec<String> {
    field(input, key)
        .as_array()
        .unwrap_or_else(|| panic!("{key:?} is not a list: {input}"))
        .iter()
        .map(|v| v.as_str().unwrap_or_else(|| panic!("not text: {v}")).to_string())
        .collect()
}

fn pairs(input: &Value, key: &str) -> Vec<(String, String)> {
    field(input, key)
        .as_array()
        .unwrap_or_else(|| panic!("{key:?} is not a list: {input}"))
        .iter()
        .map(|pair| {
            let both = pair.as_array().unwrap_or_else(|| panic!("not a pair: {pair}"));
            let at = |i: usize| both[i].as_str().unwrap_or_else(|| panic!("not text: {pair}")).to_string();
            (at(0), at(1))
        })
        .collect()
}

fn pairs_out(pairs: &[(String, String)]) -> Value {
    Value::Array(pairs.iter().map(|(k, v)| json!([k, v])).collect())
}

fn print(p: &crash_fingerprint::Print) -> Value {
    json!({ "key": p.key, "id": p.id })
}

// ---- crash-journal -----------------------------------------------------------------------------------------------

/// `crash-journal`: fingerprints, the journal's names, cap and last run, and an entry as it is kept.
pub fn crash_journal(input: &Value) -> Value {
    match text(input, "op") {
        "constants" => json!({
            "FOLDER": crash_journal::FOLDER,
            "KEEP": crash_journal::KEEP,
            "KEEP_REPORTS": crash_journal::KEEP_REPORTS,
            "LOG_LINES": crash_journal::LOG_LINES,
            "CAUGHT": crash_entry::CAUGHT,
            "UNCLEAN": crash_entry::UNCLEAN,
            "NATIVE": crash_entry::NATIVE,
            "GUARD": crash_entry::GUARD,
            "FRAMES": crash_fingerprint::FRAMES,
            "OURS": crash_fingerprint::OURS,
        }),
        "ofTrace" => match crash_fingerprint::of_trace(text(input, "trace")) {
            Ok(p) => json!({ "ok": print(&p) }),
            Err(crash_fingerprint::NoClass) => json!({ "throws": "NoSuchElementException" }),
        },
        "ofNative" => print(&crash_fingerprint::of_native(text(input, "report"))),
        "unclean" => print(&crash_fingerprint::unclean()),
        "of" => print(&crash_fingerprint::of(text(input, "key"))),
        "lastRun" => crash_journal::last_run(text(input, "log"))
            .map_or(Value::Null, |last| json!({ "session": last.session, "closed": last.closed, "lines": last.lines })),
        "owesUnclean" => {
            let last = field(input, "log").as_str().and_then(crash_journal::last_run);
            Value::Bool(crash_journal::owes_unclean(last.as_ref(), &texts(input, "sessions")))
        }
        "name" => {
            let taken = texts(input, "taken");
            Value::String(crash_journal::name(text(input, "stamp"), |n| taken.iter().any(|t| t == n)))
        }
        "isEntry" => {
            Value::Array(texts(input, "names").iter().map(|n| Value::Bool(crash_journal::is_entry(n))).collect())
        }
        "overflow" => json!(crash_journal::overflow(&texts(input, "names"))),
        "crashes" => {
            let entries = texts(input, "kinds")
                .into_iter()
                .enumerate()
                .map(|(i, kind)| CrashEntry {
                    kind,
                    at: i64::try_from(i).expect("a small index"),
                    version: "1".into(),
                    ..CrashEntry::default()
                })
                .collect();
            Value::Array(crash_journal::crashes(entries).into_iter().map(|e| json!(e.at)).collect())
        }
        "properties" => properties(),
        "entry" => {
            let written = crash_journal::decode(text(input, "text")).map(|e| crash_journal::encode(&e));
            json!({ "written": written })
        }
        other => panic!("no op {other:?}"),
    }
}

/// The properties an entry has, each with whether it may be left out: an entry with every default written, read for
/// its keys, and read again without each in turn.
fn properties() -> Value {
    let everything = Config { encode_defaults: true, ..crash_journal::JSON };
    let written = CrashEntry::default().write(&everything).expect("an entry writes");
    let Value::Object(all) = serde_json::from_str::<Value>(&json::to_text(&written)).expect("JSON") else {
        panic!("an entry is an object")
    };
    let without = |key: &str| {
        let mut rest = all.clone();
        rest.remove(key);
        crash_journal::decode(&Value::Object(rest).to_string()).is_some()
    };
    // In the order the class declares them, as the entry writes them.
    let json::Element::Object(declared) = &written else { panic!("an entry is an object") };
    Value::Array(declared.keys().map(|k| json!([k, without(k)])).collect())
}

// ---- crash-status ------------------------------------------------------------------------------------------------

/// `crash-status`: a fingerprint's standing, and the release notes kept.
pub fn crash_status(input: &Value) -> Value {
    match text(input, "op") {
        "constants" => json!({ "PHRASE": crash_status::PHRASE, "PATH": release_notes_book::PATH }),
        "of" => {
            match crash_status::of(text(input, "id"), text(input, "key"), &texts(input, "seen"), &pairs(input, "notes"))
            {
                Ok(status) => json!({ "ok": status }),
                Err(_) => json!({ "throws": "NumberFormatException" }),
            }
        }
        "notesDecode" => pairs_out(&release_notes_book::decode(field(input, "text").as_str())),
        "notesEncode" => Value::String(release_notes_book::encode(&pairs(input, "notes"))),
        "notesMerge" => pairs_out(&release_notes_book::merge(&pairs(input, "old"), &pairs(input, "fresh"))),
        other => panic!("no op {other:?}"),
    }
}
