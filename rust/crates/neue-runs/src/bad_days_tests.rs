//! A provider's bad days (`fixtures/ai/bad-days.json`, written by `tools/rewrite/bad-days.py`), a message sent on each and another
//! after it, over a real connection. What came of each is what came of it in Kotlin (`BadDaysTest`, `bad-days-told.json`).
#![allow(clippy::disallowed_types, clippy::disallowed_methods)] // The server is the test's own.

use std::collections::BTreeSet;
use std::io::{Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use neue_core::ai::chat::{ChatTurn, Part, Role};
use neue_core::ai::tool_tiers::ALLOW;
use neue_core::json;
use neue_core::kotlinx;
use neue_core::stored::generated::AiConnection;
use neue_pages::ai::{AiState, hands};
use neue_pages::desk::Input;
use serde_json::{Value, json};

use crate::crews::tests::{KEY, Room, Says};

const HEAD: &str = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n";

/// The days whose answer was cut off with nothing told of its cost, by either wire: Kotlin counts nothing of it, and Rust what it can have
/// cost at the most (LATER 39).
const RECKONED: [&str; 8] = [
    "busy after its first words",
    "cut while it thinks",
    "busy while it thinks",
    "busy in the middle of a call",
    "silent for ever after its first words",
    "silent for ever",
    "silent for ever after its first words",
    "silent for ever",
];

/// What Rust says more of one day than Kotlin does, by either wire's words: Anthropic's account is empty, and it says what to do (LATER 46).
const EMPTY: (&str, &str) = (
    "nothing left to pay with",
    ". There is no credit left with the provider: add some there, or choose another model.",
);

/// What is asked once the bad day is over.
fn well(anthropic: bool) -> Value {
    let said = if anthropic {
        [
            r#"{"type":"message_start","message":{"id":"m","type":"message","role":"assistant","model":"lamp","content":[],"stop_reason":null,"stop_sequence":null,"usage":{"input_tokens":100,"output_tokens":1}}}"#,
            r#"{"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}"#,
            r#"{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Good."}}"#,
            r#"{"type":"content_block_stop","index":0}"#,
            r#"{"type":"message_delta","delta":{"stop_reason":"end_turn","stop_sequence":null},"usage":{"output_tokens":10}}"#,
            r#"{"type":"message_stop"}"#,
        ]
        .map(|data| {
            let kind = data.split('"').nth(3).unwrap_or_default();
            format!("event: {kind}\ndata: {data}\n\n")
        })
        .concat()
    } else {
        "data: {\"choices\":[{\"delta\":{\"content\":\"Good.\"},\"finish_reason\":\"stop\"}],\"usage\":{\"prompt_tokens\":100,\"completion_tokens\":10}}\n\ndata: [DONE]\n\n".to_string()
    };
    json!({ "says": format!("{HEAD}{said}"), "short": 0, "hangs": false })
}

/// When it was asked, and what.
type Asked = Arc<Mutex<Vec<(Instant, String)>>>;

/// Answers each request with the next of `replies`, and every one after them well.
fn provider(anthropic: bool, replies: Vec<Value>) -> (String, Asked) {
    let door = TcpListener::bind("127.0.0.1:0").expect("a port");
    let at = format!("http://{}{}", door.local_addr().expect("its address"), if anthropic { "" } else { "/v1" });
    let asked = Asked::default();
    let heard = asked.clone();
    let serves = move || {
        let mut open = Vec::new();
        for mut who in door.incoming().flatten() {
            let Some(body) = body(&mut who) else { continue };
            let nth = {
                let mut heard = heard.lock().expect("held");
                heard.push((Instant::now(), body));
                heard.len() - 1
            };
            let reply = replies.get(nth).cloned().unwrap_or_else(|| well(anthropic));
            let says = reply["says"].as_str().expect("bytes").as_bytes();
            let short = usize::try_from(reply["short"].as_u64().expect("a number")).expect("few");
            let _ = who.write_all(&says[..says.len() - short]);
            if reply["hangs"] == true {
                open.push(who);
            } else {
                let _ = who.shutdown(Shutdown::Write);
            }
        }
    };
    thread::Builder::new().name("a test's".into()).spawn(serves).expect("a thread");
    (at, asked)
}

fn body(who: &mut TcpStream) -> Option<String> {
    let (mut said, mut some) = (Vec::new(), [0; 4096]);
    loop {
        let text = String::from_utf8_lossy(&said).into_owned();
        if let Some((head, body)) = text.split_once("\r\n\r\n") {
            let long = head.to_ascii_lowercase();
            let long = long.split("content-length:").nth(1).and_then(|l| l.lines().next()?.trim().parse().ok());
            if body.len() >= long.unwrap_or(0usize) {
                return Some(body.to_string());
            }
        }
        match who.read(&mut some) {
            Ok(n) if n > 0 => said.extend_from_slice(&some[..n]),
            _ => return None,
        }
    }
}

/// An id the app made is another each time.
fn made(line: &str) -> String {
    let Some((before, id)) = line.split_once("call_") else { return line.to_string() };
    let after = id.trim_start_matches(|c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    format!("{before}call_made{after}")
}

fn shown(t: &ChatTurn) -> Vec<String> {
    let role = if t.role == Role::User { "user" } else { "assistant" };
    let cut = |text: &str| text.chars().take(120).collect::<String>();
    let of = |p: &Part| match p {
        Part::Text(t) => Some(format!("{role}: {}", t.text)),
        Part::ToolUse(c) => {
            Some(format!("calls {} {} {}", c.name, c.id, json::to_text(&json::Element::Object(c.input.clone()))))
        }
        Part::ToolResult(r) => {
            Some(format!("answers {}{}: {}", r.id, if r.is_error { " with an error" } else { "" }, cut(&r.content)))
        }
        _ => None,
    };
    let all: Vec<String> = t.parts.iter().filter_map(of).map(|line| made(&line)).collect();
    if all.is_empty() { vec![format!("{role} says nothing")] } else { all }
}

/// Why a provider as strict as each is would not take `asked`.
fn unsound(asked: &Value, anthropic: bool) -> Option<String> {
    let (mut open, mut ever) = (BTreeSet::new(), BTreeSet::new());
    let word = |of: &Value, key: &str| of[key].as_str().unwrap_or_default().to_string();
    let list = |of: &Value| of.as_array().cloned().unwrap_or_default();
    for (n, m) in list(&asked["messages"]).iter().enumerate() {
        let blocks = list(&m["content"]);
        if m["role"] == "tool" {
            if !open.remove(&word(m, "tool_call_id")) {
                return Some(format!("message {n} answers a call nobody made"));
            }
            continue;
        }
        if blocks.iter().any(|b| b["type"] == "tool_result" && !open.remove(&word(b, "tool_use_id"))) {
            return Some(format!("message {n} answers a call nobody just made"));
        }
        if !open.is_empty() {
            return Some(format!("message {n} does not answer {open:?}"));
        }
        let mut calls = list(&m["tool_calls"]);
        calls.extend(blocks.iter().filter(|b| b["type"] == "tool_use").cloned());
        for id in calls.iter().map(|c| word(c, "id")) {
            if !open.insert(id.clone()) || (anthropic && !ever.insert(id.clone())) {
                return Some(format!("message {n} uses the id {id} twice"));
            }
        }
        if calls.is_empty() && blocks.is_empty() && word(m, "content").trim().is_empty() {
            return Some(format!("message {n}, the {}'s, is empty", word(m, "role")));
        }
        if blocks.iter().any(|b| b["type"] == "text" && word(b, "text").trim().is_empty()) {
            return Some(format!("message {n} has a text of nothing"));
        }
    }
    (!open.is_empty()).then(|| format!("nobody answered {open:?}"))
}

fn says(room: &mut Room, words: &str, stop: bool) {
    hands::say(&mut room.host.app, words);
    if stop {
        let until = Instant::now() + Duration::from_millis(1_500);
        while Instant::now() < until {
            room.host.dispatch(Input::Tick);
            thread::sleep(Duration::from_millis(5));
        }
        hands::stops(&mut room.host.app);
    }
    room.until("its end", |room| room.host.app.held::<AiState>().is_some_and(|ai| !ai.running()).then_some(()));
}

/// The day lived: what `bad-days-told.json` says of it.
fn lives(day: &Value) -> Value {
    let anthropic = day["wire"] == "anthropic";
    let (at, asked) = provider(anthropic, day["replies"].as_array().expect("its replies").clone());
    let (mut room, _) = Room::new(|_| Says::Words("Nobody is asked here."));
    let connection: AiConnection = kotlinx::constant(&format!(
        r#"{{"id":"c","provider":"{}","label":"Paper Lamp","model":"lamp","baseUrl":"{at}"}}"#,
        if anthropic { "anthropic" } else { "custom" }
    ));
    room.host.app.update_settings(|s| {
        s.ai.connections = vec![connection];
        s.ai.tiers.write = ALLOW.into();
    });
    says(&mut room, "Open the lanterns.", day["stop"] == true);
    let times: Vec<Instant> = asked.lock().expect("held").iter().map(|(at, _)| *at).collect();
    #[allow(clippy::cast_possible_truncation)]
    let waits: Vec<i64> = times.windows(2).map(|t| (t[1] - t[0]).as_secs_f64().round() as i64).collect();
    let ai = room.host.app.held::<AiState>().expect("Ai");
    let session = ai.session().expect("a conversation").clone();
    let mut told = json!({
        "day": day["name"], "requests": times.len(), "waits": waits,
        "problem": ai.wrong(), "auth": ai.wrong_key(),
        "notice": ai.notice(), "box": ai.in_the_box(),
        "turns": session.turns.iter().flat_map(shown).collect::<Vec<_>>(),
        "used": format!("{} {}", session.usage.input, session.usage.output),
    });
    says(&mut room, "And then?", false);
    let last = asked.lock().expect("held").last().expect("asked").1.clone();
    let ai = room.host.app.held::<AiState>().expect("Ai");
    let after = ai.session().expect("a conversation").turns[session.turns.len() + 1..]
        .iter()
        .map(ChatTurn::text)
        .collect::<Vec<_>>()
        .join(" | ");
    told["refused"] = json!(unsound(&serde_json::from_str(&last).expect("JSON"), anthropic));
    told["next"] = json!(ai.wrong().map_or(after, String::from));
    let notes = room.root.read("ai/MEMORY.md").map(|b| String::from_utf8(b).expect("words")).unwrap_or_default();
    told["notes"] = json!(notes.lines().filter(|l| l.contains("lantern")).collect::<Vec<_>>());
    told
}

#[test]
fn a_providers_bad_days() {
    let read = |name: &str| -> Vec<Value> {
        let at = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../fixtures/ai").join(name);
        serde_json::from_str(&std::fs::read_to_string(at).expect("kept")).expect("JSON")
    };
    let (days, then) = (read("bad-days.json"), read("bad-days-told.json"));
    let (mut wrong, mut reckoned, mut more) = (Vec::new(), Vec::new(), 0);
    // Eight at a time, for most of it is waiting; each in a window of its own.
    for (days, then) in days.chunks(8).zip(then.chunks(8)) {
        let now: Vec<Value> = thread::scope(|scope| {
            let lived: Vec<_> = days
                .iter()
                .map(|day| {
                    thread::Builder::new().name("a test's".into()).spawn_scoped(scope, || lives(day)).expect("a thread")
                })
                .collect();
            lived.into_iter().map(|day| day.join().expect("lived")).collect()
        });
        for ((day, mut now), then) in days.iter().zip(now).zip(then) {
            // How long it waited is measured, and a busy computer makes it longer: taken again, five times at most, by itself.
            for _ in 1..5 {
                if now["waits"] == then["waits"] {
                    break;
                }
                now = lives(day);
            }
            assert!(!now.to_string().contains(KEY), "a key is shown");
            for (key, kotlin) in then.as_object().expect("a day") {
                // Only where Kotlin counts nothing and there is something to count, and nothing else of that day.
                if key == "used" && kotlin == "0 0" && now[key].as_str().is_some_and(|used| !used.starts_with("0 ")) {
                    reckoned.push(then["day"].as_str().expect("its name").to_string());
                } else if then["day"] == EMPTY.0
                    && kotlin
                        .as_str()
                        .is_some_and(|said| now[key] == format!("{}{}", said.trim_end_matches('.'), EMPTY.1).as_str())
                {
                    more += 1;
                } else if now[key] != *kotlin {
                    wrong.push(format!("{}: {key}\n   Kotlin {kotlin}\n   Rust   {}", then["day"], now[key]));
                }
            }
        }
    }
    assert_eq!(reckoned, RECKONED, "whose cost is reckoned");
    assert_eq!(more, 2, "its problem, and the answer after it");
    assert!(wrong.is_empty(), "{} differ:\n{}", wrong.len(), wrong.join("\n"));
}
