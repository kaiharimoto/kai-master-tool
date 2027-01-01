//! R6.1a's lanes, the core of Ai's harness, in the shapes `ParityAi*.kt` wrote Kotlin's answers: `ai-calc`, `ai-tiers`,
//! `ai-session`, `ai-compaction`, `ai-loop`, `ai-wire`, `ai-trace` and `ai-windows`.

use std::cell::{Cell, RefCell};
use std::ops::ControlFlow;
use std::rc::Rc;

use crate::sums::hex_text;
use neue_core::ai::agent_loop::{
    self, AgentEvent, AgentLoop, BackendEvent, ModelBackend, Thrown, ToolRunner, TurnRequest,
};
use neue_core::ai::calc::calc;
use neue_core::ai::chat::{self, AiSession, ChatTurn, Image, Part, Role, StopReason, ToolResult, ToolUse, Usage};
use neue_core::ai::check::fact_check;
use neue_core::ai::memory::memory_budget;
use neue_core::ai::providers::prices;
use neue_core::ai::queued::{self, Queued};
use neue_core::ai::tool_spec::{self, SchemaBuilder, ToolGroup, ToolSpec};
use neue_core::ai::trace::run_trace::{self, Ending, RunTrace, RunTracer, Traced};
use neue_core::ai::wire::open_ai_chat::{self, OpenAiEndpoint, OpenAiStream, ThinkSplitter};
use neue_core::ai::wire::unreachable::{self, NoList};
use neue_core::ai::wire::{anthropic_models, provider_trouble, wire_dialect};
use neue_core::ai::{ai_modes, ai_tools, claude_tools, crew_tools, tool_tiers, withheld};
use neue_core::ai::{compaction, context_windows, operator_words, unanswered};
use neue_core::json::{self, Element, Object};
use neue_core::kotlinx::{self, Config};
use neue_core::stored::generated::{AiConnection, AiPrefs};
use neue_core::sync::sync::SyncState;
use neue_parity::{Within, double_bits, near};
use serde_json::{Map, Value, json};

/// How a conversation is kept: `AiFiles`' `Json`.
const SESSION_JSON: Config = chat::SESSION_JSON;

/// The tolerance a value through `pow`, `ln` or `log10` is held to: the ceiling, set before the lane first ran.
const NEAR: Within = Within { relative: 1e-9, absolute: 1e-12 };

fn field<'a>(input: &'a Value, key: &str) -> &'a Value {
    input.get(key).unwrap_or_else(|| panic!("the input has no {key:?}: {input}"))
}

fn text<'a>(input: &'a Value, key: &str) -> &'a str {
    field(input, key).as_str().unwrap_or_else(|| panic!("{key:?} is not text: {input}"))
}

fn flag(input: &Value, key: &str) -> bool {
    field(input, key).as_bool().unwrap_or_else(|| panic!("{key:?} is not true or false: {input}"))
}

/// A double the fixture holds as its bits.
fn double(v: &Value) -> f64 {
    let hex = field(v, "bits").as_str().unwrap_or_else(|| panic!("no bits: {v}"));
    f64::from_bits(u64::from_str_radix(hex, 16).expect("a double's bits"))
}

// ---- ai-calc -----------------------------------------------------------------------------------------------------

/// `ai-calc`: an expression evaluated, a number formatted, a deck function called directly.
pub fn ai_calc(input: &Value) -> Value {
    match text(input, "op") {
        "eval" => {
            let held_near = flag(input, "near");
            match calc::eval(text(input, "expr")) {
                Ok(v) if held_near => json!({ "ok": near(v, NEAR) }),
                Ok(v) => json!({ "ok": double_bits(v), "format": calc::format(v) }),
                Err(e) => json!({ "error": e }),
            }
        }
        "format" => json!({ "text": calc::format(double(field(input, "x"))) }),
        op => {
            let a: Vec<f64> = field(input, "args").as_array().expect("args").iter().map(double).collect();
            let out = match op {
                "choose" => calc::choose(a[0], a[1]),
                "hypergeo" => calc::hypergeo(a[0], a[1], a[2], a[3]),
                "atLeast" => calc::at_least(a[0], a[1], a[2], a[3]),
                "atMost" => calc::at_most(a[0], a[1], a[2], a[3]),
                other => panic!("no op {other:?}"),
            };
            match out {
                Ok(v) => json!({ "ok": double_bits(v) }),
                Err(e) => json!({ "error": e }),
            }
        }
    }
}

// ---- ai-tiers ----------------------------------------------------------------------------------------------------

/// How the lane's settings and connections are read: what Kotlin wrote with `encodeDefaults` off.
const PREFS: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

fn prefs(v: &Value) -> AiPrefs {
    kotlinx::decode(v.as_str().expect("settings as text"), &PREFS).expect("the settings read")
}

fn connection(v: &Value) -> Option<AiConnection> {
    v.as_str().map(|t| kotlinx::decode(t, &PREFS).expect("the connection reads"))
}

fn object_of(text: &str) -> Object {
    match json::parse_strict(text).expect("JSON") {
        Element::Object(o) => o,
        other => panic!("not an object: {other:?}"),
    }
}

fn spec_of(v: &Value) -> ToolSpec {
    let mut spec = ToolSpec::new(text(v, "name"), "", tool_spec::schema(|_| {}), ToolGroup::App);
    spec.destructive = flag(v, "destructive");
    spec
}

fn tiers_json(ts: &[tool_tiers::ToolTier]) -> Value {
    Value::Array(ts.iter().map(|t| json!(t.name())).collect())
}

fn strs(xs: &[&str]) -> Value {
    Value::Array(xs.iter().map(|x| json!(x)).collect())
}

fn owned_strs(xs: &[String]) -> Value {
    Value::Array(xs.iter().map(|x| json!(x)).collect())
}

fn opt_str<T: AsRef<str>>(x: Option<T>) -> Value {
    x.map_or(Value::Null, |s| json!(s.as_ref()))
}

/// The builder's calls a list of ops asks for.
fn build(b: &mut SchemaBuilder, ops: &Value) {
    for op in ops.as_array().expect("ops") {
        let s = |k: &str| text(op, k).to_string();
        let req = op.get("required").and_then(Value::as_bool).unwrap_or(false);
        let int = |k: &str| op.get(k).and_then(Value::as_i64).map(|n| i32::try_from(n).expect("an Int"));
        let list = |k: &str| -> Option<Vec<String>> {
            op.get(k)
                .and_then(Value::as_array)
                .map(|a| a.iter().map(|v| v.as_str().expect("text").to_string()).collect())
        };
        let (name, desc) = (s("name"), s("desc"));
        match text(op, "kind") {
            "string" => b.string(&name, &desc, req),
            "integer" => b.integer(&name, &desc, req, int("min"), int("max")),
            "boolean" => b.boolean(&name, &desc, req),
            "number" => b.number(&name, &desc, req),
            "enum" => {
                let values = list("values").expect("values");
                let refs: Vec<&str> = values.iter().map(String::as_str).collect();
                b.enumeration(&name, &desc, &refs, req);
            }
            "strings" => {
                let values = list("values");
                let refs: Option<Vec<&str>> = values.as_ref().map(|v| v.iter().map(String::as_str).collect());
                b.strings(&name, &desc, req, refs.as_deref());
            }
            "integers" => b.integers(&name, &desc, req),
            "objects" => b.objects(&name, &desc, req, |inner| build(inner, field(op, "item"))),
            "obj" => b.obj(&name, &desc, req, |inner| build(inner, field(op, "body"))),
            "any" => b.any(&name, &desc, req),
            other => panic!("no kind {other:?}"),
        }
    }
}

fn object_text(o: &Object) -> String {
    json::to_text(&Element::Object(o.clone()))
}

/// `ai-tiers`: the catalogue's tools by tier, every tier under every setting and connection, a call's own input, a
/// switch, the modes, a tool's input read leniently and a schema built.
#[allow(clippy::too_many_lines)]
pub fn ai_tiers(input: &Value) -> Value {
    match text(input, "op") {
        "lists" => json!({
            "readOnly": owned_strs(ai_tools::read_only()),
            "crew": owned_strs(&crew_tools::names()),
            "claude": owned_strs(&claude_tools::names()),
            "outward": strs(tool_tiers::OUTWARD),
            "conversation": owned_strs(&tool_tiers::conversation()),
            "outwardChanges": strs(tool_tiers::OUTWARD_CHANGES),
            "runsPython": strs(tool_tiers::RUNS_PYTHON),
            "readingActions": tool_tiers::READING_ACTIONS.iter().map(|(k, v)| ((*k).to_string(), strs(v))).collect::<Map<_, _>>(),
            "words": tool_tiers::ToolTier::ENTRIES.iter().map(|t| (t.name().to_string(), json!(t.words()))).collect::<Map<_, _>>(),
            "denied": tool_tiers::DENIED,
            "policies": strs(&[tool_tiers::ALLOW, tool_tiers::ASK, tool_tiers::OFF]),
        }),
        "tool" => {
            let spec = spec_of(field(input, "spec"));
            let judged: Vec<String> = field(input, "judges")
                .as_array()
                .expect("judges")
                .iter()
                .map(|j| {
                    let (p, c) = (prefs(field(j, "prefs")), connection(field(j, "connection")));
                    tool_tiers::policy_for(&spec, None, &p, c.as_ref())
                })
                .collect();
            json!({
                "of": tool_tiers::of(&spec).name(),
                "tiers": tiers_json(&tool_tiers::tiers_of(&spec, None)),
                "readsOnly": tool_tiers::reads_only(&spec, None),
                "runsPython": tool_tiers::runs_python(&spec, None),
                "deletes": tool_tiers::deletes(&spec, None),
                "policyFor": judged,
            })
        }
        "grid" => {
            let p = prefs(field(input, "prefs"));
            let c = connection(field(input, "connection"));
            let specs: Vec<ToolSpec> = field(input, "specs").as_array().expect("specs").iter().map(spec_of).collect();
            let mut out = Map::new();
            for t in tool_tiers::ToolTier::ENTRIES {
                out.insert(
                    t.name().to_string(),
                    json!({
                        "policy": tool_tiers::policy(t, &p, c.as_ref()),
                        "chosen": tool_tiers::chosen(t, &p),
                        "capped": tool_tiers::capped(t, &p, c.as_ref()),
                    }),
                );
            }
            let offered: Vec<&str> =
                tool_tiers::offered(&specs, &p, c.as_ref()).iter().map(|s| s.name.as_str()).collect();
            out.insert("offered".to_string(), strs(&offered));
            out.insert("serverWeb".to_string(), json!(tool_tiers::server_web(&p, c.as_ref())));
            out.insert(
                "specPolicies".to_string(),
                specs
                    .iter()
                    .map(|s| (s.name.clone(), json!(tool_tiers::spec_policy(s, &p, c.as_ref()))))
                    .collect::<Map<_, _>>()
                    .into(),
            );
            Value::Object(out)
        }
        "call" => {
            let spec = spec_of(field(input, "spec"));
            let inp = field(input, "input").as_str().map(object_of);
            let all_prefs: Vec<AiPrefs> = field(input, "prefs").as_array().expect("prefs").iter().map(prefs).collect();
            let conns: Vec<Option<AiConnection>> =
                field(input, "connections").as_array().expect("connections").iter().map(connection).collect();
            let mut judged = Vec::new();
            for p in &all_prefs {
                for c in &conns {
                    judged.push(json!({
                        "policyFor": tool_tiers::policy_for(&spec, inp.as_ref(), p, c.as_ref()),
                        "asking": tiers_json(&tool_tiers::asking(&spec, inp.as_ref(), p, c.as_ref())),
                        "offWords": tool_tiers::off_words(&spec, Some(p), c.as_ref(), inp.as_ref()),
                    }));
                }
            }
            json!({
                "readsOnly": tool_tiers::reads_only(&spec, inp.as_ref()),
                "tiers": tiers_json(&tool_tiers::tiers_of(&spec, inp.as_ref())),
                "runsPython": tool_tiers::runs_python(&spec, inp.as_ref()),
                "deletes": tool_tiers::deletes(&spec, inp.as_ref()),
                "offWordsAlone": tool_tiers::off_words(&spec, None, None, inp.as_ref()),
                "judged": judged,
            })
        }
        "switch" => {
            let from = connection(field(input, "from"));
            let to = connection(field(input, "to")).expect("a connection to switch to");
            json!({ "refusal": opt_str(tool_tiers::switch_refusal(from.as_ref(), &to)) })
        }
        "stricter" => {
            let (a, b) = (text(input, "a"), text(input, "b"));
            json!({ "stricter": tool_tiers::stricter(a, b), "strict": tool_tiers::strict(a) })
        }
        "refused" => json!({ "refused": tool_tiers::refused(text(input, "content")) }),
        "connection" => {
            let p = prefs(field(input, "prefs"));
            json!({
                "id": opt_str(p.connection().map(|c| c.id.as_str())),
                "outward": tool_tiers::policy(tool_tiers::ToolTier::Outward, &p, p.connection()),
                "serverWeb": tool_tiers::server_web(&p, p.connection()),
            })
        }
        "mode" => {
            let id = text(input, "id");
            let m = ai_modes::of(id);
            json!({
                "id": m.id,
                "heading": opt_str(m.heading),
                "changesDecks": m.changes_decks,
                "opensOtherDecks": m.opens_other_decks,
                "textAlone": m.text_alone,
                "takesAdvice": m.takes_advice,
                "blind": m.blind,
                "tellsClaude": m.tells_claude,
                "tellsClaudeById": ai_modes::tells_claude(id),
            })
        }
        "modes" => {
            let ids: Vec<&str> = ai_modes::ALL.iter().map(|m| m.id).collect();
            json!({ "ids": strs(&ids), "world": strs(neue_core::ai::chat::WORLD_MODES), "deck": strs(neue_core::ai::chat::DECK_MODES) })
        }
        "args" => {
            let o = object_of(text(input, "input"));
            json!({
                "string": opt_str(tool_spec::string(&o, "k")),
                "int": tool_spec::int(&o, "k").map_or(Value::Null, |n| json!(n)),
                "double": tool_spec::double(&o, "k").map_or(Value::Null, double_bits),
                "bool": tool_spec::bool(&o, "k").map_or(Value::Null, |b| json!(b)),
                "strings": tool_spec::strings(&o, "k"),
                "ints": tool_spec::ints(&o, "k"),
                "objects": tool_spec::objects(&o, "k").into_iter().map(object_text).collect::<Vec<_>>(),
                "obj": opt_str(tool_spec::obj(&o, "k").map(object_text)),
                "element": opt_str(tool_spec::element(&o, "k").map(json::to_text)),
            })
        }
        "schema" => {
            let built = tool_spec::schema(|b| build(b, field(input, "ops")));
            let spec = ToolSpec::new(text(input, "name"), "", built, ToolGroup::App);
            let problems: Vec<Value> = field(input, "inputs")
                .as_array()
                .expect("inputs")
                .iter()
                .map(|i| opt_str(tool_spec::problem(&spec, &object_of(i.as_str().expect("text")))))
                .collect();
            json!({ "schema": tool_spec::schema_text(&spec.schema), "problems": problems })
        }
        "rawProblem" => {
            let spec = ToolSpec::new("made_up_raw", "", object_of(text(input, "schema")), ToolGroup::App);
            json!({ "problem": opt_str(tool_spec::problem(&spec, &object_of(text(input, "input")))) })
        }
        other => panic!("no op {other:?}"),
    }
}

// ---- ai-session --------------------------------------------------------------------------------------------------

fn session_written(text: &str) -> Value {
    match kotlinx::decode::<AiSession>(text, &SESSION_JSON) {
        Err(_) => Value::Null,
        Ok(s) => kotlinx::encode(&s, &SESSION_JSON).map_or_else(|_| json!({ "writeFails": true }), Value::String),
    }
}

fn turn_written(t: &ChatTurn) -> String {
    kotlinx::encode(t, &SESSION_JSON).expect("a turn writes")
}

fn turns_written(ts: &[ChatTurn]) -> String {
    kotlinx::encode(&ts.to_vec(), &SESSION_JSON).expect("turns write")
}

pub(crate) fn turns_read(text: &str) -> Vec<ChatTurn> {
    kotlinx::decode(text, &SESSION_JSON).expect("turns read")
}

fn strings(xs: &[String]) -> Value {
    Value::Array(xs.iter().map(|x| json!(x)).collect())
}

fn turn_views(t: &ChatTurn) -> Value {
    json!({
        "text": t.text(),
        "personWords": strings(&t.person_words()),
        "personText": t.person_text(),
        "hasQueued": t.has_queued(),
        "isToolResults": t.is_tool_results(),
        "images": t.images().len(),
        "toolUses": t.tool_uses().iter().map(|u| json!(u.id)).collect::<Vec<_>>(),
        "sent": t.tool_results().iter().map(|r| json!(r.sent())).collect::<Vec<_>>(),
    })
}

fn usage_read(v: &Value) -> Usage {
    kotlinx::decode(v.as_str().expect("usage as text"), &SESSION_JSON).expect("usage reads")
}

/// `ai-session`: a conversation read and written back, its sweep hashed, and what its turns say.
#[allow(clippy::too_many_lines)]
pub fn ai_session(input: &Value) -> Value {
    match text(input, "op") {
        "read" => json!({ "written": session_written(text(input, "text")) }),
        "hash" => match kotlinx::decode::<AiSession>(text(input, "text"), &SESSION_JSON) {
            Err(_) => json!({ "reads": false }),
            Ok(s) => {
                let written = kotlinx::encode(&s, &SESSION_JSON).ok();
                json!({ "reads": true, "sha256": written.map_or(Value::Null, |w| json!(hex_text(&w))) })
            }
        },
        "views" => {
            let source = text(input, "text");
            let s: AiSession = kotlinx::decode(source, &SESSION_JSON).expect("the conversation reads");
            json!({
                "pinsGuide": s.pins_guide(),
                "unreflected": s.unreflected(),
                "title": s.titled().title,
                "readableByAi": chat::readable_by_ai(&s),
                "isSeatText": chat::is_seat_text(source),
                "sent": turns_written(&s.sent()),
                "turns": s.turns.iter().map(turn_views).collect::<Vec<_>>(),
            })
        }
        "turn" => {
            let t: ChatTurn = kotlinx::decode(text(input, "turn"), &SESSION_JSON).expect("the turn reads");
            json!({
                "text": t.text(),
                "personWords": strings(&t.person_words()),
                "personText": t.person_text(),
                "hasQueued": t.has_queued(),
                "isToolResults": t.is_tool_results(),
                "queuedOf": t.parts.iter().map(|p| opt_str(queued::of(p))).collect::<Vec<_>>(),
                "written": turn_written(&t),
            })
        }
        "unanswered" => {
            let opened = field(input, "opened").as_i64().expect("a time");
            json!(unanswered::words(&turns_read(text(input, "turns")), text(input, "mode"), opened))
        }
        "elsewhere" => {
            let agreed: SyncState = neue_core::sync::sync::decode(text(input, "agreed")).expect("what sync agreed");
            let changed = field(input, "changed").as_i64().expect("a time");
            json!(unanswered::elsewhere(&agreed, text(input, "path"), changed))
        }
        "queued" => {
            let words: Vec<String> = field(input, "words")
                .as_array()
                .expect("words")
                .iter()
                .map(|w| w.as_str().expect("text").to_string())
                .collect();
            let q: Vec<Queued> = words.iter().map(|w| Queued { text: w.clone() }).collect();
            let mut two = ToolResult::new("b", "t", "two");
            two.queued = vec!["old".to_string()];
            let results = vec![ToolResult::new("a", "t", "one"), two];
            let on = queued::on_results(results, &q);
            json!({
                "appended": queued::appended("content", &words),
                "onResults": turn_written(&ChatTurn::new(Role::User, on.into_iter().map(Part::ToolResult).collect(), 0)),
                "onNoResults": queued::on_results(Vec::new(), &q).len(),
                "turn": turn_written(&queued::turn(&q, 9)),
                "line": queued::line(&q),
            })
        }
        "operator" => {
            let w = text(input, "words");
            json!({ "led": operator_words::led(w), "isLed": operator_words::is_led(w) })
        }
        "made" => {
            let images: Vec<Image> = field(input, "images")
                .as_array()
                .expect("images")
                .iter()
                .map(|i| Image {
                    file: text(i, "file").to_string(),
                    mime: text(i, "mime").to_string(),
                    width: i32::try_from(field(i, "width").as_i64().expect("width")).expect("an Int"),
                    height: i32::try_from(field(i, "height").as_i64().expect("height")).expect("an Int"),
                    data: None,
                })
                .collect();
            let at = field(input, "at").as_i64().expect("at");
            let words = text(input, "text");
            json!({
                "written": turn_written(&ChatTurn::user(words, field(input, "context").as_str(), at, images)),
                "assistant": turn_written(&ChatTurn::assistant(words, at)),
            })
        }
        "constants" => {
            let modes = [
                chat::MODE_CHAT,
                chat::MODE_TUNE,
                chat::MODE_STUDY,
                chat::MODE_PRINCIPLES,
                chat::MODE_PROFILE,
                chat::MODE_REFACTOR,
                chat::MODE_WRITE,
                chat::MODE_PRESENT,
                chat::MODE_RESTYLE,
                chat::MODE_DUEL,
                chat::MODE_WORLD,
                chat::MODE_SHOOTOUT,
                chat::MODE_RUBRIC,
                chat::MODE_EFFECTS,
                chat::MODE_COURSE,
                chat::MODE_SLEEP,
                chat::MODE_MATCH,
                chat::MODE_AGENT,
                chat::MODE_SWARM,
                chat::MODE_KEEPER,
                chat::MODE_PLANNER,
                chat::MODE_SEMINAR,
            ];
            let image = Image { file: "f".to_string(), mime: "m".to_string(), width: 0, height: 0, data: None };
            json!({
                "modes": strs(&modes),
                "seatPrefix": chat::SEAT_PREFIX,
                "cleared": chat::CLEARED,
                "imageWeight": Image::WEIGHT,
                "imageMissing": image.missing(),
                "fact": fact_check::FACT,
                "opinion": fact_check::OPINION,
                "operatorBy": operator_words::BY,
                "operatorLead": operator_words::LEAD,
                "queuedLead": queued::LEAD,
            })
        }
        "usage" => {
            let sum = usage_read(field(input, "a")).plus(&usage_read(field(input, "b")));
            json!({
                "sum": kotlinx::encode(&sum, &SESSION_JSON).expect("usage writes"),
                "read": sum.read(),
                "window": sum.window(),
            })
        }
        other => panic!("no op {other:?}"),
    }
}

// ---- ai-compaction -----------------------------------------------------------------------------------------------

fn count(input: &Value, key: &str) -> usize {
    usize::try_from(field(input, key).as_u64().unwrap_or_else(|| panic!("{key:?} is no count: {input}")))
        .expect("a count")
}

/// `ai-compaction`: sizes, pruning, where to cut, transcripts in pieces, cutting a text and an overflow said.
pub fn ai_compaction(input: &Value) -> Value {
    match text(input, "op") {
        "sizes" => {
            let history = turns_read(text(input, "turns"));
            let tools: Vec<ToolSpec> = field(input, "tools")
                .as_array()
                .expect("tools")
                .iter()
                .map(|t| {
                    ToolSpec::new(text(t, "name"), text(t, "description"), object_of(text(t, "schema")), ToolGroup::App)
                })
                .collect();
            json!({
                "turnSize": history.iter().map(compaction::turn_size).collect::<Vec<_>>(),
                "sizeOf": history.iter().map(|t| t.parts.iter().map(compaction::size_of).collect::<Vec<_>>()).collect::<Vec<_>>(),
                "toolChars": compaction::tool_chars(&tools),
                "noTools": compaction::tool_chars(&[]),
                "estimate": compaction::estimate("Made-up system \u{2026}", &history, &tools),
                "estimateBare": compaction::estimate("", &history, &[]),
                "transcript": compaction::transcript(&history, compaction::TRANSCRIPT_MAX),
                "transcriptShort": compaction::transcript(&history, 900),
            })
        }
        "prune" => {
            let history = turns_read(text(input, "turns"));
            let pruned = compaction::prune(&history, count(input, "keep"), count(input, "max"));
            json!({ "turns": turns_written(&pruned), "same": pruned == history })
        }
        "cutAt" => {
            let history = turns_read(text(input, "turns"));
            let keep = i32::try_from(field(input, "keepTokens").as_i64().expect("tokens")).expect("an Int");
            json!({ "at": compaction::cut_at(&history, keep, count(input, "from")).map_or(Value::Null, |i| json!(i)) })
        }
        "chunks" => {
            let history = turns_read(text(input, "turns"));
            json!({ "sizes": compaction::chunks(&history, count(input, "max")).iter().map(Vec::len).collect::<Vec<_>>() })
        }
        "cut" => json!({ "cut": compaction::cut(text(input, "text"), count(input, "max")) }),
        "overflowed" => json!({ "overflowed": compaction::overflowed(text(input, "message")) }),
        "constants" => json!({
            "ask": compaction::SUMMARY_ASK,
            "charsPerToken": compaction::CHARS_PER_TOKEN,
            "summarizeAt": double_bits(compaction::SUMMARIZE_AT),
            "pruned": compaction::PRUNED,
            "resultCap": compaction::RESULT_CAP,
            "transcriptMax": compaction::TRANSCRIPT_MAX,
            "transcriptResult": compaction::TRANSCRIPT_RESULT,
        }),
        other => panic!("no op {other:?}"),
    }
}

// ---- ai-loop -----------------------------------------------------------------------------------------------------

fn part_written(p: &Part) -> String {
    kotlinx::encode(p, &SESSION_JSON).expect("a part writes")
}

fn usage_written(u: &Usage) -> String {
    kotlinx::encode(u, &SESSION_JSON).expect("usage writes")
}

fn stop_of(name: &str) -> StopReason {
    match name {
        "END" => StopReason::End,
        "TOOL_USE" => StopReason::ToolUse,
        "MAX_TOKENS" => StopReason::MaxTokens,
        "REFUSAL" => StopReason::Refusal,
        "CANCELLED" => StopReason::Cancelled,
        "ERROR" => StopReason::Error,
        "PAUSED" => StopReason::Paused,
        other => panic!("no stop {other:?}"),
    }
}

fn event_json(e: &AgentEvent) -> Value {
    match e {
        AgentEvent::Text(t) => json!({ "k": "Text", "text": t }),
        AgentEvent::Reasoning(t) => json!({ "k": "Reasoning", "text": t }),
        AgentEvent::Status(t) => json!({ "k": "Status", "text": t }),
        AgentEvent::Notice(t) => json!({ "k": "Notice", "text": t }),
        AgentEvent::Session(id) => json!({ "k": "Session", "id": id }),
        AgentEvent::Appended(t) => json!({ "k": "Appended", "turn": turn_written(t) }),
        AgentEvent::Retrying => json!({ "k": "Retrying" }),
        AgentEvent::ToolRunning(c) => json!({ "k": "ToolRunning", "call": part_written(&Part::ToolUse(c.clone())) }),
        AgentEvent::ToolDone(r) => {
            json!({ "k": "ToolDone", "result": part_written(&Part::ToolResult(r.clone())), "pictures": r.pictures.len() })
        }
        AgentEvent::Taken(left) => json!({ "k": "Taken", "left": left }),
        AgentEvent::ToolSeen { name, summary } => json!({ "k": "ToolSeen", "name": name, "summary": summary }),
        AgentEvent::Round { usage, measured, served } => {
            json!({ "k": "Round", "usage": usage_written(usage), "measured": measured, "served": served })
        }
        AgentEvent::Done { stop, usage, out_of_steps, served } => json!({
            "k": "Done", "stop": stop.name(), "usage": usage_written(usage), "outOfSteps": out_of_steps, "served": served,
        }),
        AgentEvent::Failed { message, auth, retryable } => {
            json!({ "k": "Failed", "message": message, "auth": auth, "retryable": retryable })
        }
    }
}

fn opt_text<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str)
}

fn backend_event(o: &Value) -> BackendEvent {
    match text(o, "k") {
        "text" => BackendEvent::TextDelta(text(o, "text").to_string()),
        "reasoning" => BackendEvent::ReasoningDelta(text(o, "text").to_string()),
        "status" => BackendEvent::Status(text(o, "text").to_string()),
        "seen" => BackendEvent::ToolSeen { name: text(o, "name").to_string(), summary: text(o, "summary").to_string() },
        "session" => BackendEvent::Session(text(o, "id").to_string()),
        "finished" => BackendEvent::Finished {
            stop: stop_of(text(o, "stop")),
            turn: opt_text(o, "turn").map(|t| kotlinx::decode(t, &SESSION_JSON).expect("a turn reads")),
            usage: opt_text(o, "usage").map(|u| kotlinx::decode(u, &SESSION_JSON).expect("usage reads")),
            text: opt_text(o, "text").unwrap_or_default().to_string(),
            served: opt_text(o, "served").unwrap_or_default().to_string(),
        },
        "asks" => BackendEvent::AsksToWait(o["seconds"].as_i64().expect("seconds")),
        "failed" => BackendEvent::Failed {
            message: text(o, "message").to_string(),
            auth: flag(o, "auth"),
            retryable: flag(o, "retryable"),
        },
        "taken" => {
            BackendEvent::Taken(o.get("left").and_then(Value::as_u64).map_or(0, |n| usize::try_from(n).unwrap_or(0)))
        }
        "spent" => BackendEvent::Spent(kotlinx::decode(text(o, "usage"), &SESSION_JSON).expect("usage reads")),
        "lost" => BackendEvent::Lost {
            usage: opt_text(o, "usage").map(|u| kotlinx::decode(u, &SESSION_JSON).expect("usage reads")),
            whole: flag(o, "whole"),
        },
        "delivered" => BackendEvent::Delivered(kotlinx::decode(text(o, "turn"), &SESSION_JSON).expect("a turn reads")),
        other => panic!("no backend event {other:?}"),
    }
}

/// The script's backend: a round a call, its events in order.
struct ScriptBackend {
    own_loop: bool,
    mid_run: Option<bool>,
    rounds: Vec<Value>,
    round: usize,
    requests: Rc<RefCell<Vec<Value>>>,
}

impl ModelBackend for ScriptBackend {
    fn runs_own_loop(&self) -> bool {
        self.own_loop
    }

    fn takes_queue_mid_run(&self) -> bool {
        self.mid_run.unwrap_or(!self.own_loop)
    }

    fn turn(
        &mut self,
        request: &TurnRequest,
        mut inbox: Option<&mut dyn FnMut() -> Vec<Queued>>,
        emit: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        self.requests.borrow_mut().push(json!({
            "history": turns_written(&request.history),
            "resume": opt_str(request.resume.as_deref()),
            "handed": inbox.is_some(),
        }));
        let round = self.rounds.get(self.round).cloned().unwrap_or_else(|| json!([]));
        self.round += 1;
        for e in round.as_array().expect("a round") {
            if text(e, "k") == "deliver" {
                let q = inbox.as_mut().map(|f| f()).unwrap_or_default();
                if !q.is_empty() {
                    emit(BackendEvent::Delivered(queued::turn(&q, 50)))?;
                }
            } else {
                emit(backend_event(e))?;
            }
        }
        ControlFlow::Continue(())
    }
}

/// The script's host: each call's answer, or what it throws; `ok:<name>` for a call it does not know.
struct ScriptHost {
    answers: Map<String, Value>,
    calls: Rc<RefCell<Vec<String>>>,
}

impl ToolRunner for ScriptHost {
    fn run(&mut self, call: &ToolUse) -> Result<ToolResult, Thrown> {
        self.calls.borrow_mut().push(call.id.clone());
        let Some(a) = self.answers.get(&call.id) else {
            return Ok(ToolResult::new(&call.id, &call.name, &format!("ok:{}", call.name)));
        };
        if let Some(t) = a.get("throws") {
            return Err(Thrown { message: t.as_str().map(str::to_string), kind: "MadeUpFailure".to_string() });
        }
        let mut r = ToolResult::new(&call.id, &call.name, text(a, "content"));
        r.is_error = a.get("isError").and_then(Value::as_bool).unwrap_or(false);
        r.summary = opt_text(a, "summary").unwrap_or_default().to_string();
        r.pictures = a
            .get("pictures")
            .and_then(Value::as_array)
            .map(|ps| {
                ps.iter()
                    .map(|p| Image {
                        file: p.as_str().expect("a file").to_string(),
                        mime: "image/png".to_string(),
                        width: 0,
                        height: 0,
                        data: None,
                    })
                    .collect()
            })
            .unwrap_or_default();
        Ok(r)
    }
}

fn whole(v: &Value, key: &str) -> i64 {
    field(v, key).as_i64().unwrap_or_else(|| panic!("{key:?} is no number: {v}"))
}

fn run_script(script: &Value) -> Value {
    let requests = Rc::new(RefCell::new(Vec::new()));
    let calls = Rc::new(RefCell::new(Vec::new()));
    let inbox_calls = Rc::new(Cell::new(0usize));
    let clock = Rc::new(Cell::new(100i64));
    let time = Rc::new(Cell::new(0i64));
    let mut backend = ScriptBackend {
        own_loop: flag(script, "runsOwnLoop"),
        mid_run: field(script, "takesQueueMidRun").as_bool(),
        rounds: field(script, "rounds").as_array().expect("rounds").clone(),
        round: 0,
        requests: Rc::clone(&requests),
    };
    let mut host = ScriptHost {
        answers: field(script, "answers").as_object().expect("answers").clone(),
        calls: Rc::clone(&calls),
    };
    let together: Vec<String> = field(script, "together")
        .as_array()
        .expect("together")
        .iter()
        .map(|t| t.as_str().expect("a name").to_string())
        .collect();
    let mut agent = AgentLoop {
        max_steps: usize::try_from(whole(script, "maxSteps")).expect("steps"),
        now: {
            let clock = Rc::clone(&clock);
            Box::new(move || {
                let at = clock.get();
                clock.set(at + 1);
                at
            })
        },
        retry_delays: field(script, "retryDelays")
            .as_array()
            .expect("delays")
            .iter()
            .map(|d| d.as_i64().expect("a delay"))
            .collect(),
        sleep: {
            let time = Rc::clone(&time);
            Box::new(move |ms| time.set(time.get() + ms))
        },
        budget: i32::try_from(whole(script, "budget")).expect("an Int"),
        together: Box::new(move |call| together.contains(&call.name)),
        inbox: field(script, "inbox").as_array().map(|lists| {
            let lists: Vec<Vec<Queued>> = lists
                .iter()
                .map(|l| {
                    l.as_array()
                        .expect("a list")
                        .iter()
                        .map(|w| Queued { text: w.as_str().expect("words").to_string() })
                        .collect()
                })
                .collect();
            let inbox_calls = Rc::clone(&inbox_calls);
            Box::new(move || {
                let at = inbox_calls.get();
                inbox_calls.set(at + 1);
                lists.get(at).cloned().unwrap_or_default()
            }) as Box<dyn FnMut() -> Vec<Queued>>
        }),
        result_cap: usize::try_from(whole(script, "resultCap")).expect("a cap"),
        prune_keep: usize::try_from(whole(script, "pruneKeep")).expect("a count"),
        prune_to: usize::try_from(whole(script, "pruneTo")).expect("a count"),
        shorten: (field(script, "shorten").as_str() == Some("dropFirst")).then(|| {
            Box::new(|h: Vec<ChatTurn>| h.into_iter().skip(1).collect())
                as Box<dyn FnMut(Vec<ChatTurn>) -> Vec<ChatTurn>>
        }),
        ..AgentLoop::default()
    };
    let r = field(script, "request");
    let tools: Vec<ToolSpec> = field(r, "tools")
        .as_array()
        .expect("tools")
        .iter()
        .map(|t| ToolSpec::new(text(t, "name"), text(t, "description"), object_of(text(t, "schema")), ToolGroup::App))
        .collect();
    let mut request = TurnRequest::new(text(r, "system"), turns_read(text(r, "history")), tools);
    request.resume = opt_text(r, "resume").map(str::to_string);
    let stop_after = field(script, "stopAfter").as_u64().map(|k| usize::try_from(k).expect("a count"));
    let mut events = Vec::new();
    let _ = agent.run(&mut backend, &mut host, &request, &mut |e| {
        events.push(json!({ "at": time.get(), "event": event_json(&e) }));
        if stop_after.is_some_and(|k| events.len() >= k) { ControlFlow::Break(()) } else { ControlFlow::Continue(()) }
    });
    json!({
        "events": events,
        "requests": requests.borrow().clone(),
        "toolCalls": calls.borrow().clone(),
        "inboxCalls": inbox_calls.get(),
    })
}

/// `ai-loop`: a scripted run of the loop, every event, request and call in order; and what an unanswered call is told.
pub fn ai_loop(input: &Value) -> Value {
    match text(input, "op") {
        "run" => run_script(input),
        "constants" => json!({
            "maxSteps": agent_loop::MAX_STEPS,
            "pruneAt": double_bits(agent_loop::PRUNE_AT),
            "pruneKeep": agent_loop::PRUNE_KEEP,
            "together": agent_loop::TOGETHER,
            "cutAnswer": agent_loop::CUT_ANSWER,
            "cutCalls": agent_loop::CUT_CALLS,
        }),
        "unanswered" => {
            let Part::ToolUse(call) = kotlinx::decode::<Part>(text(input, "call"), &SESSION_JSON).expect("a call")
            else {
                panic!("not a call")
            };
            let ran =
                opt_text(input, "ran").map(|t| match kotlinx::decode::<Part>(t, &SESSION_JSON).expect("a result") {
                    Part::ToolResult(r) => r,
                    other => panic!("not a result: {other:?}"),
                });
            let result = agent_loop::unanswered(&call, ran.as_ref(), flag(input, "running"), flag(input, "stopped"));
            json!({ "result": part_written(&Part::ToolResult(result)) })
        }
        other => panic!("no op {other:?}"),
    }
}

// ---- ai-wire -----------------------------------------------------------------------------------------------------

pub(crate) fn backend_json(e: &BackendEvent) -> Value {
    match e {
        BackendEvent::TextDelta(t) => json!({ "k": "TextDelta", "text": t }),
        BackendEvent::ReasoningDelta(t) => json!({ "k": "ReasoningDelta", "text": t }),
        BackendEvent::ToolSeen { name, summary } => json!({ "k": "ToolSeen", "name": name, "summary": summary }),
        BackendEvent::Status(t) => json!({ "k": "Status", "text": t }),
        BackendEvent::Session(id) => json!({ "k": "Session", "id": id }),
        BackendEvent::Finished { stop, turn, usage, text, served } => json!({
            "k": "Finished",
            "stop": stop.name(),
            "turn": turn.as_ref().map_or(Value::Null, |t| json!(turn_written(t))),
            "usage": usage.as_ref().map_or(Value::Null, |u| json!(usage_written(u))),
            "text": text,
            "served": served,
        }),
        BackendEvent::Spent(u) => json!({ "k": "Spent", "usage": usage_written(u) }),
        BackendEvent::Lost { usage, whole } => {
            let usage = usage.as_ref().map_or(Value::Null, |u| json!(usage_written(u)));
            json!({ "k": "Lost", "usage": usage, "whole": whole })
        }
        BackendEvent::AsksToWait(_) | BackendEvent::Taken(_) | BackendEvent::Begun(_) | BackendEvent::PaidByKey(_) => {
            panic!("no provider's stream says it")
        }
        BackendEvent::Delivered(t) => json!({ "k": "Delivered", "turn": turn_written(t) }),
        BackendEvent::Failed { message, auth, retryable } => {
            json!({ "k": "Failed", "message": message, "auth": auth, "retryable": retryable })
        }
    }
}

pub(crate) fn tools_of(v: &Value) -> Vec<ToolSpec> {
    v.as_array()
        .expect("tools")
        .iter()
        .map(|t| ToolSpec::new(text(t, "name"), text(t, "description"), object_of(text(t, "schema")), ToolGroup::App))
        .collect()
}

fn opt_json<T: ToString>(x: Option<T>) -> Value {
    x.map_or(Value::Null, |v| json!(v.to_string()))
}

fn fault_of(chain: &Value) -> unreachable::Fault {
    let mut cause: Option<Box<unreachable::Fault>> = None;
    for link in chain.as_array().expect("a chain").iter().rev() {
        let kind = opt_text(link, "kind").map(str::to_string);
        cause = Some(Box::new(unreachable::Fault {
            illegal_state: kind.as_deref() == Some("IllegalStateException"),
            kind,
            message: opt_text(link, "message").map(str::to_string),
            cause,
        }));
    }
    *cause.expect("a fault")
}

fn throws_or<T>(r: Result<T, anthropic_models::TooLarge>, f: impl FnOnce(T) -> Value) -> Value {
    r.map_or_else(|_| json!({ "throws": true }), f)
}

/// `ai-wire`: a request's body, a stream read, the splitter, merging, model lists and errors, dialects, Claude models
/// and unreachable services.
#[allow(clippy::too_many_lines)]
pub fn ai_wire(input: &Value) -> Value {
    match text(input, "op") {
        "body" => {
            let pictures = field(input, "pictures").as_object().expect("pictures");
            let mut history = turns_read(text(input, "history"));
            for t in &mut history {
                for p in &mut t.parts {
                    if let Part::Image(i) = p
                        && let Some(data) = pictures.get(&i.file)
                    {
                        i.data = Some(data.as_str().expect("data").to_string());
                    }
                }
            }
            let mut request = TurnRequest::new(text(input, "system"), history, tools_of(field(input, "tools")));
            request.model = "model-a".to_string();
            request.effort = text(input, "effort").to_string();
            let mut endpoint = OpenAiEndpoint::new(text(input, "baseUrl"));
            endpoint.sends_effort = flag(input, "sendsEffort");
            endpoint.stream_usage = flag(input, "streamUsage");
            json!({ "dialect": endpoint.dialect, "body": object_text(&open_ai_chat::body(&request, &endpoint)) })
        }
        "stream" => {
            let ids = Rc::new(Cell::new(0));
            let counter = Rc::clone(&ids);
            let mut stream = OpenAiStream::new(
                Box::new(move || {
                    counter.set(counter.get() + 1);
                    format!("made-up-id-{}", counter.get())
                }),
                text(input, "dialect"),
            );
            let lines: Vec<Value> = field(input, "lines")
                .as_array()
                .expect("lines")
                .iter()
                .map(|l| match stream.line(l.as_str().expect("a line")) {
                    Ok(events) => Value::Array(events.iter().map(backend_json).collect()),
                    Err(_) => json!({ "throws": true }),
                })
                .collect();
            let finish = backend_json(&stream.finish(whole(input, "at")));
            let lost = stream.so_far().lost().map_or(Value::Null, |lost| backend_json(&lost));
            json!({ "lines": lines, "finish": finish, "done": stream.done(), "lost": lost })
        }
        "think" => {
            let mut t = ThinkSplitter::default();
            let fed: Vec<Value> = field(input, "deltas")
                .as_array()
                .expect("deltas")
                .iter()
                .map(|d| {
                    let (w, r) = t.feed(d.as_str().expect("a delta"));
                    json!([w, r])
                })
                .collect();
            let (w, r) = t.flush();
            json!({ "fed": fed, "flush": [w, r] })
        }
        "merge" => {
            let a = field(input, "a").as_str().map(object_of);
            json!({ "merged": object_text(&open_ai_chat::merge(a.as_ref(), &object_of(text(input, "b")))) })
        }
        "models" => json!({ "ids": open_ai_chat::model_ids(text(input, "body")) }),
        "error" => {
            let status = i32::try_from(whole(input, "status")).expect("a status");
            let body = text(input, "body");
            let again = provider_trouble::passes(status) && !provider_trouble::no_credit_in(status, body);
            json!({ "message": open_ai_chat::error_message(status, body), "again": again })
        }
        "ofTheKey" => {
            let status = i32::try_from(whole(input, "status")).expect("a status");
            let said = opt_text(input, "said");
            json!({
                "is": provider_trouble::of_the_key(status, said),
                "worded": provider_trouble::worded(&format!("It answered {status}"), status, said),
            })
        }
        "program" => {
            let (said, passes) = provider_trouble::of_a_program(text(input, "message"));
            json!({ "said": said, "passes": passes })
        }
        "after" => json!(provider_trouble::after(opt_text(input, "header"))),
        "constants" => json!({
            "context": open_ai_chat::context_block("Made-up \u{2026} page."),
            "call": strs(open_ai_chat::STANDARD_CALL),
            "message": strs(open_ai_chat::STANDARD_MESSAGE),
            "broken": open_ai_chat::BROKEN_ARGS,
            "dialects": strs(&[wire_dialect::DEEPSEEK, wire_dialect::GEMINI, wire_dialect::XAI]),
        }),
        "dialect" => json!({ "dialect": wire_dialect::of(text(input, "url")) }),
        "claude" => {
            let id = text(input, "id");
            json!({
                "parse": throws_or(anthropic_models::parse(id), |p| {
                    p.map_or(Value::Null, |p| json!({ "family": p.family, "major": p.major, "minor": p.minor }))
                }),
                "adaptive": throws_or(anthropic_models::adaptive(id), |a| json!(a.to_string())),
                "effortHigh": throws_or(anthropic_models::effort(id, "high"), opt_json),
                "effortXhigh": throws_or(anthropic_models::effort(id, "xhigh"), opt_json),
                "effortBlank": throws_or(anthropic_models::effort(id, " "), opt_json),
                "fallbacks": anthropic_models::fallbacks(id),
                "maxTokens": throws_or(anthropic_models::max_tokens(id), |n| json!(n.to_string())),
            })
        }
        "claudeConstants" => json!({ "default": anthropic_models::DEFAULT, "beta": anthropic_models::FALLBACK_BETA }),
        "fault" => {
            let t = fault_of(field(input, "chain"));
            let urls = field(input, "urls").as_array().expect("urls");
            json!({
                "isNetwork": unreachable::is_network(&t),
                "unreadable": unreachable::unreadable("made-up.example", &t),
                "of": urls.iter().map(|u| json!(unreachable::of(u.as_str().expect("a url"), &t))).collect::<Vec<_>>(),
            })
        }
        "say" => {
            let url = text(input, "url");
            json!({
                "said": unreachable::say(url, opt_text(input, "message"), opt_text(input, "kind")),
                "host": unreachable::host(url),
            })
        }
        "keyTried" => {
            let none = NoList {
                status: input["status"].as_u64().map(|n| u16::try_from(n).expect("a status")),
                message: text(input, "message").to_string(),
                kind: opt_text(input, "kind").map(str::to_string),
            };
            json!(unreachable::key_tried("https://api.made-up.example/v1", &none))
        }
        "withheld" => {
            let said = text(input, "text");
            let secrets: Vec<String> = field(input, "secrets")
                .as_array()
                .expect("secrets")
                .iter()
                .filter_map(|s| s.as_str().map(str::to_string))
                .collect();
            json!([withheld::from(said, &secrets), withheld::keys(said, &secrets), withheld::from(said, &[])])
        }
        other => panic!("no op {other:?}"),
    }
}

// ---- ai-trace ----------------------------------------------------------------------------------------------------

fn agent_event(e: &Value) -> AgentEvent {
    match text(e, "k") {
        "Round" => AgentEvent::Round {
            usage: usage_read(field(e, "usage")),
            measured: flag(e, "measured"),
            served: text(e, "served").to_string(),
        },
        "Retrying" => AgentEvent::Retrying,
        "ToolRunning" => AgentEvent::ToolRunning(ToolUse {
            id: text(e, "id").to_string(),
            name: text(e, "name").to_string(),
            input: Object::default(),
            extra: None,
            extra_from: String::new(),
        }),
        "ToolDone" => {
            let mut r = ToolResult::new(text(e, "id"), text(e, "name"), text(e, "content"));
            r.is_error = flag(e, "isError");
            AgentEvent::ToolDone(r)
        }
        "Done" => AgentEvent::Done {
            stop: stop_of(text(e, "stop")),
            usage: usage_read(field(e, "usage")),
            out_of_steps: flag(e, "outOfSteps"),
            served: text(e, "served").to_string(),
        },
        "Failed" => AgentEvent::Failed { message: text(e, "message").to_string(), auth: false, retryable: false },
        "Text" => AgentEvent::Text(text(e, "text").to_string()),
        other => panic!("no event {other:?}"),
    }
}

fn turn_backend_event(e: &Value) -> BackendEvent {
    match text(e, "k") {
        "Finished" => BackendEvent::Finished {
            stop: StopReason::End,
            turn: None,
            usage: e.get("usage").filter(|u| !u.is_null()).map(usage_read),
            text: String::new(),
            served: text(e, "served").to_string(),
        },
        "Failed" => BackendEvent::Failed { message: text(e, "message").to_string(), auth: false, retryable: false },
        "TextDelta" => BackendEvent::TextDelta(text(e, "text").to_string()),
        other => panic!("no event {other:?}"),
    }
}

fn trace_line(t: &RunTrace) -> String {
    run_trace::line(t).expect("a trace writes")
}

fn traced_run(input: &Value, turn: bool) -> Value {
    let tracer = field(input, "tracer");
    let tracer = RunTracer::new(
        text(tracer, "id"),
        text(tracer, "session"),
        text(tracer, "mode"),
        text(tracer, "provider"),
        text(tracer, "model"),
        1000,
    );
    let events = field(input, "events").as_array().expect("events");
    let stop_after = field(input, "stopAfter").as_u64().map(|k| usize::try_from(k).expect("a count"));
    let throw_after = field(input, "throwAfter").as_u64().map(|k| usize::try_from(k).expect("a count"));
    let message = opt_text(input, "throwMessage").map_or_else(|| "MadeUpFailure".to_string(), str::to_string);
    let mut clock = 1000i64;
    let mut now = || {
        clock += 10;
        clock
    };
    let mut run = Traced::new(tracer, &mut now);
    let mut ending = Ending::Completed;
    for (i, e) in events.iter().enumerate() {
        if throw_after == Some(i) {
            ending = Ending::Threw(message.clone());
            break;
        }
        if turn {
            run.turn_event(&turn_backend_event(e));
        } else {
            run.event(&agent_event(e));
        }
        if stop_after == Some(i + 1) {
            ending = Ending::Stopped;
            break;
        }
    }
    if ending == Ending::Completed && throw_after == Some(events.len()) {
        ending = Ending::Threw(message);
    }
    let threw = matches!(ending, Ending::Threw(_));
    // What a reader sees while the run goes: what `finish` leaves as it was.
    let live = run.live();
    let kept = run.complete(&ending);
    json!({
        "line": trace_line(&kept),
        "ms": kept.ms(),
        "refusals": kept.refusals(),
        "toolErrors": kept.tool_errors(),
        "words": run_trace::run_words(&kept),
        "live": trace_line(&live),
        "threw": threw,
    })
}

fn traces_read(v: &Value) -> Vec<RunTrace> {
    v.as_array()
        .expect("runs")
        .iter()
        .map(|l| kotlinx::decode(l.as_str().expect("a line"), &run_trace::TRACE_JSON).expect("a run reads"))
        .collect()
}

/// `ai-trace`: runs traced, a day's file read, runs in words, sessions, days kept, and the list prices.
#[allow(clippy::too_many_lines)]
pub fn ai_trace(input: &Value) -> Value {
    match text(input, "op") {
        "traced" => traced_run(input, false),
        "tracedTurn" => traced_run(input, true),
        "day" => {
            let day = text(input, "text");
            let read = run_trace::read(day);
            json!({
                "read": read.iter().map(trace_line).collect::<Vec<_>>(),
                "strict": run_trace::read_strict(day).map_or_else(|_| json!({ "throws": true }), |ts| json!(ts.iter().map(trace_line).collect::<Vec<_>>())),
                "words": run_trace::total(&read),
                "slowest": run_trace::slowest(&read, 3),
            })
        }
        "together" => {
            let runs = traces_read(field(input, "runs"));
            let n = usize::try_from(whole(input, "n")).expect("a count");
            json!({
                "total": run_trace::total(&runs),
                "slowest": run_trace::slowest(&runs, n),
                "each": runs.iter().map(run_trace::run_words).collect::<Vec<_>>(),
            })
        }
        "seconds" => json!({ "words": run_trace::seconds(whole(input, "ms")) }),
        "tokens" => {
            let n = whole(input, "n");
            json!({ "words": run_trace::tokens(n), "window": context_windows::words(n) })
        }
        "session" => json!({ "session": run_trace::session(text(input, "kind"), text(input, "id")) }),
        "stale" => {
            let files: Vec<&str> =
                field(input, "files").as_array().expect("files").iter().map(|f| f.as_str().expect("a file")).collect();
            let today = text(input, "today");
            json!({ "stale": run_trace::stale(&files, today), "file": run_trace::file(today) })
        }
        "dayNumber" => json!({ "n": run_trace::day_number(text(input, "day")) }),
        "price" => {
            let usages: Vec<Usage> =
                field(input, "usages").as_array().expect("usages").iter().map(usage_read).collect();
            let costs = prices::of(text(input, "provider"), text(input, "model")).map_or(Value::Null, |p| {
                Value::Array(usages.iter().map(|u| double_bits(prices::cost(p, u))).collect())
            });
            json!({ "costs": costs })
        }
        "dollars" => json!({ "words": prices::dollars(double(field(input, "usd"))) }),
        "constants" => json!({
            "version": run_trace::VERSION,
            "done": run_trace::DONE,
            "stopped": run_trace::STOPPED,
            "failed": run_trace::FAILED,
            "outOfSteps": run_trace::OUT_OF_STEPS,
            "failureMax": run_trace::FAILURE_MAX,
            "folder": run_trace::FOLDER,
            "keepDays": run_trace::KEEP_DAYS,
            "asOf": prices::AS_OF,
        }),
        other => panic!("no op {other:?}"),
    }
}

// ---- ai-windows --------------------------------------------------------------------------------------------------

/// `ai-windows`: a model's window, what fills a conversation's, and memory's marks.
pub fn ai_windows(input: &Value) -> Value {
    match text(input, "op") {
        "windows" => {
            let provider = text(input, "provider");
            let local = flag(input, "local");
            let windows: Vec<i32> = field(input, "models")
                .as_array()
                .expect("models")
                .iter()
                .map(|m| context_windows::of(provider, m.as_str().expect("a model"), local))
                .collect();
            json!({ "windows": windows })
        }
        "words" => {
            let words: Vec<String> = field(input, "sizes")
                .as_array()
                .expect("sizes")
                .iter()
                .map(|n| context_windows::words(n.as_i64().expect("a size")))
                .collect();
            json!({ "words": words })
        }
        "breakdown" => {
            let s: AiSession = kotlinx::decode(text(input, "session"), &SESSION_JSON).expect("the conversation reads");
            let tools = tools_of(field(input, "tools"));
            let slices: Vec<Value> = context_windows::breakdown(&s, &tools, whole(input, "measured"))
                .iter()
                .map(|sl| json!({ "label": sl.label, "tokens": sl.tokens }))
                .collect();
            json!({
                "slices": slices,
                "total": context_windows::total(&s, &tools),
                "totalNoTools": context_windows::total(&s, &[]),
            })
        }
        "tagged" => {
            let tagged = memory_budget::tagged(text(input, "file"), text(input, "body"));
            json!({ "tagged": tagged, "chars": memory_budget::tagged_chars(&format!("before {tagged} after {tagged}")) })
        }
        "tooSmall" => {
            let told = whole(input, "told");
            let window = i32::try_from(whole(input, "window")).expect("a window");
            json!({ "words": context_windows::too_small(text(input, "name"), window, told) })
        }
        "overWindow" => {
            let (window, used) = (whole(input, "window"), whole(input, "used"));
            let measured = input["measured"].as_bool().expect("whether it was counted");
            json!({ "words": context_windows::over(text(input, "name"), window, used, measured) })
        }
        "taggedChars" => json!({ "chars": memory_budget::tagged_chars(text(input, "text")) }),
        other => panic!("no op {other:?}"),
    }
}
