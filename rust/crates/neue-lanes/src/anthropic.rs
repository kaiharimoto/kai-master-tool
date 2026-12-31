//! R6.7b's lanes of Anthropic's wire, in the shapes `ParityAnthropic.kt` wrote Kotlin's answers: `anthropic-request` and
//! `anthropic-stream`.

use neue_core::ai::agent_loop::{BackendEvent, TurnRequest};
use neue_core::ai::chat::Part;
use neue_core::ai::wire::anthropic;
use neue_core::ai::wire::anthropic_stream::{self, AnthropicStream, Wrong};
use neue_core::ai::wire::unreachable::Fault;
use neue_core::json::{Element, Object};
use serde_json::{Value, json};

use crate::ai::{backend_json, tools_of, turns_read};
use crate::input::text;

/// What the library's own failure has under it.
fn io(words: &str) -> Fault {
    Fault { kind: Some("IOException".into()), message: Some(words.into()), illegal_state: false, cause: None }
}

fn flag(input: &Value, key: &str) -> bool {
    input[key].as_bool().expect("yes or no")
}

/// Keys in order, so that two texts are one when they are equal JSON.
fn sorted(e: &Element) -> Element {
    match e {
        Element::Object(o) => {
            let mut all: Vec<(&str, &Element)> = o.entries().collect();
            all.sort_by_key(|(k, _)| k.encode_utf16().collect::<Vec<_>>());
            let mut out = Object::default();
            for (k, v) in all {
                out.push(k, sorted(v));
            }
            Element::Object(out)
        }
        Element::Array(items) => Element::Array(items.iter().map(sorted).collect()),
        other => other.clone(),
    }
}

/// `anthropic-request`.
pub fn request(input: &Value) -> Value {
    let mut history = turns_read(text(input, "history"));
    for part in history.iter_mut().flat_map(|t| &mut t.parts) {
        if let Part::Image(i) = part
            && let Some(data) = input["pictures"][&i.file].as_str()
        {
            i.data = Some(data.to_string());
        }
    }
    let mut asked = TurnRequest::new(text(input, "system"), history, tools_of(&input["tools"]));
    asked.model = text(input, "model").to_string();
    asked.effort = text(input, "effort").to_string();
    asked.server_web = flag(input, "serverWeb");
    asked.advisor = input["advisor"].as_str().map(str::to_string);
    match anthropic::request(&asked, input["base"].as_str()) {
        Err(_) => json!({ "threw": "NumberFormatException" }),
        Ok(sent) => json!({
            "method": "POST",
            "url": sent.url,
            "key": "made-up-key",
            "accept": "text/event-stream",
            "betas": sent.betas,
            "body": neue_core::json::to_text(&sorted(&Element::Object(sent.body))),
        }),
    }
}

/// `anthropic-stream`.
pub fn stream(input: &Value) -> Value {
    match text(input, "op") {
        "turn" => json!(turn(input).iter().map(backend_json).collect::<Vec<_>>()),
        "models" => models(input),
        op => panic!("no such question {op}"),
    }
}

fn turn(input: &Value) -> Vec<BackendEvent> {
    let model = text(input, "model");
    let said = text(input, "text");
    let failed = |why: &Wrong| anthropic_stream::failed(why, model, input["base"].as_str());
    if flag(input, "refused") {
        return vec![failed(&anthropic_stream::broken_off_by("Request failed", io("made-up refusal")))];
    }
    let status = u16::try_from(input["status"].as_u64().expect("a status")).expect("a status");
    if status != 200 {
        return vec![failed(&anthropic_stream::refused(status, said))];
    }
    let mut stream = AnthropicStream::new(model, flag(input, "advised"));
    let mut out = Vec::new();
    let mut lines: Vec<&str> = said.split('\n').collect();
    let last = lines.pop().unwrap_or_default();
    let cut = flag(input, "cut");
    lines.extend(Some(last).filter(|l| !l.is_empty() && !cut));
    for line in lines {
        match stream.line(line) {
            // What it has cost so far is Rust's own to tell (LATER 39).
            Ok(events) => out.extend(events.into_iter().filter(|e| !matches!(e, BackendEvent::Begun(_)))),
            Err(why) => {
                out.extend(stream.lost(&why, failed(&why)));
                return out;
            }
        }
    }
    if cut {
        let why = anthropic_stream::broken_off_by("Stream failed", io("made-up end"));
        out.extend(stream.lost(&why, failed(&why)));
    } else {
        out.extend(stream.finish(77));
    }
    out
}

fn models(input: &Value) -> Value {
    let mut after = None;
    let mut all = Vec::new();
    let mut asked = Vec::new();
    for page in input["pages"].as_array().expect("pages") {
        asked.push(format!("GET {}", anthropic::models_address(None, after.as_deref())));
        let said = page[1].as_str().expect("a page");
        let read = match page[0].as_u64().and_then(|s| u16::try_from(s).ok()).expect("a status") {
            200 => anthropic_stream::models(said),
            status => Err(anthropic_stream::refused(status, said)),
        };
        match read {
            Ok((ids, next)) => {
                all.extend(ids);
                after = next;
            }
            Err(why) => return json!({ "asked": asked, "models": null, "why": anthropic_stream::said(&why) }),
        }
        if after.is_none() {
            break;
        }
    }
    // One more is asked for than there was.
    asked.extend(after.map(|after| format!("GET {}", anthropic::models_address(None, Some(&after)))));
    json!({ "asked": asked, "models": all, "why": null })
}
