//! R6.1b's lanes, the rest of Ai's harness, in the shapes `ParityAi*.kt` wrote Kotlin's answers: `ai-catalogue`,
//! `ai-settings`, `ai-evidence`, `ai-memory`, `ai-providers` and
//! `ai-text`.

use crate::sums::hex_text;
use neue_core::ai::ai_settings;
use neue_core::ai::blind_work;
use neue_core::ai::card_words::{self, Resolved};
use neue_core::ai::chat::AiSession;
use neue_core::ai::chat::Usage;
use neue_core::ai::chat::{self, ChatTurn};
use neue_core::ai::code::code_tools;
use neue_core::ai::context_windows;
use neue_core::ai::deck_learning;
use neue_core::ai::evidence::evidence::{self, Source, Verdict};
use neue_core::ai::evidence::ledger::{self, Proof, Proven, Status};
use neue_core::ai::evidence::numbers;
use neue_core::ai::memory::ai_memory::{self, MemoryDoc, MemoryKind, MemoryWrite};
use neue_core::ai::memory::memory_budget::{self, Focus};
use neue_core::ai::memory::memory_review::{self, MemoryChange};
use neue_core::ai::memory::memory_scope::MemoryScope;
use neue_core::ai::memory::profile_coverage::{self, Depth};
use neue_core::ai::memory::{guide_work, memory_query, memory_scope, persona};
use neue_core::ai::prompt::prompt_builder;
use neue_core::ai::providers::prices::{self, Price};
use neue_core::ai::providers::providers::{self, ConnectKind, Os, Provider};
use neue_core::ai::providers::setup_steps::{self, SetupStep};
use neue_core::ai::providers::{model_names, saved_connections, setup_guide};
use neue_core::ai::text::chat_chart::{self, Chart, Unread};
use neue_core::ai::text::chat_follow::ChatFollow;
use neue_core::ai::text::chat_markdown::{self, Align, Block, CardGroup, CardLine, ChatBoard, Inline, Slot};
use neue_core::ai::text::markdown_memo::MarkdownMemo;
use neue_core::ai::text::micro_caps;
use neue_core::ai::text::table_fit::{self, TableLayout};
use neue_core::ai::tool_spec::{self, ToolGroup, ToolSpec};
use neue_core::ai::tune_intensity::TuneIntensity;
use neue_core::ai::work_notice;
use neue_core::ai::{
    ai_tools, brain_tools, claude_tools, course_tools, crew_tools, fx_tools, learn_tools, mapper_tools, schedule_tools,
    seminar_tools, shootout_tools, train_tools, usage_tools,
};
use neue_core::duel::mapper::board_query::{BoardFilter, BoardPreset};
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::json::{self, Element, Object};
use neue_core::kotlin;
use neue_core::kotlinx::{self, Config};
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::Deck;
use neue_core::search::card_index::CardIndex;
use neue_core::stored::generated::{AiConnection, NeuePreferences, WebLibrary};
use neue_parity::{Within, double_bits, near};

/// A double the fixture holds as its bits.
fn double(v: &Value) -> f64 {
    let hex = field(v, "bits").as_str().unwrap_or_else(|| panic!("no bits: {v}"));
    f64::from_bits(u64::from_str_radix(hex, 16).expect("a double's bits"))
}
use serde_json::{Map, Value, json};

fn field<'a>(input: &'a Value, key: &str) -> &'a Value {
    input.get(key).unwrap_or_else(|| panic!("the input has no {key:?}: {input}"))
}

fn text<'a>(input: &'a Value, key: &str) -> &'a str {
    field(input, key).as_str().unwrap_or_else(|| panic!("{key:?} is not text: {input}"))
}

fn strings<S: AsRef<str>>(xs: &[S]) -> Value {
    Value::Array(xs.iter().map(|x| json!(x.as_ref())).collect())
}

fn object_of(text: &str) -> Object {
    match json::parse_strict(text).expect("JSON") {
        Element::Object(o) => o,
        other => panic!("not an object: {other:?}"),
    }
}

/// A primitive's text, null's `null` too.
fn content_of(e: &Element) -> Option<&str> {
    match e {
        Element::Null => Some("null"),
        Element::Primitive { content, .. } => Some(content),
        _ => None,
    }
}

// ---- ai-catalogue ------------------------------------------------------------------------------------------------

/// A text held by its digest: its SHA-256 as UTF-8 and its length in UTF-16 units.
fn digest(text: &str) -> Value {
    json!({ "sha256": hex_text(text), "units": kotlin::length(text) })
}

/// A schema with every description held by its digest, at any depth.
fn hidden(v: Value) -> Value {
    match v {
        Value::Object(o) => Value::Object(
            o.into_iter()
                .map(|(k, v)| match v {
                    Value::String(s) if k == "description" => (k, digest(&s)),
                    other => (k, hidden(other)),
                })
                .collect::<Map<_, _>>(),
        ),
        Value::Array(a) => Value::Array(a.into_iter().map(hidden).collect()),
        other => other,
    }
}

fn group_name(g: ToolGroup) -> &'static str {
    match g {
        ToolGroup::Look => "LOOK",
        ToolGroup::Cards => "CARDS",
        ToolGroup::Build => "BUILD",
        ToolGroup::Format => "FORMAT",
        ToolGroup::App => "APP",
        ToolGroup::Memory => "MEMORY",
        ToolGroup::Ask => "ASK",
        ToolGroup::Meta => "META",
    }
}

fn tool_json(t: &ToolSpec) -> Value {
    let schema: Value =
        serde_json::from_str(&json::to_text(&Element::Object(t.schema.clone()))).expect("a schema is JSON");
    json!({
        "name": t.name,
        "description": digest(&t.description),
        "group": group_name(t.group),
        "destructive": t.destructive,
        "phase": t.phase,
        "readOnly": t.read_only,
        "schema": hidden(schema),
    })
}

fn names_of(specs: &[ToolSpec]) -> Vec<String> {
    specs.iter().map(|t| t.name.clone()).collect()
}

fn list(name: &str) -> Vec<String> {
    let owned = |xs: &[&str]| xs.iter().map(ToString::to_string).collect::<Vec<_>>();
    match name {
        "readOnly" => ai_tools::read_only().to_vec(),
        "DUEL" => ai_tools::duel(),
        "DUEL_WORDS" => ai_tools::duel_words(),
        "FIRST_PRINCIPLES_BARRED" => ai_tools::first_principles_barred(),
        "DECK_CHANGING" => owned(ai_tools::DECK_CHANGING),
        "SWITCHING_DECKS" => owned(ai_tools::SWITCHING_DECKS),
        "PAGES" => owned(ai_tools::PAGES),
        "SECTIONS" => owned(ai_tools::SECTIONS),
        "EXPORTS" => owned(ai_tools::EXPORTS),
        "CourseTools.names" => course_tools::names(),
        "CrewTools.names" => crew_tools::names(),
        "ClaudeTools.names" => claude_tools::names(),
        "ClaudeTools.KINDS" => owned(claude_tools::KINDS),
        "SeminarTools.names" => seminar_tools::names(),
        "LearnTools.names" => learn_tools::names(),
        "LearnTools.reading" => owned(learn_tools::READING),
        "BrainTools.names" => brain_tools::names(),
        "BrainTools.reading" => brain_tools::reading(),
        "TrainTools.reading" => train_tools::reading(),
        "UsageTools.names" => usage_tools::names(),
        "ScheduleTools.names" => schedule_tools::names(),
        "CodeTools.reading" => code_tools::reading(),
        "ShootoutTools.JUDGING" => owned(shootout_tools::JUDGING),
        "ShootoutTools.READING" => owned(shootout_tools::READING),
        "FxTools.all" => names_of(&fx_tools::all()),
        "MapperTools.all" => names_of(&mapper_tools::all()),
        "ShootoutTools.all" => names_of(&shootout_tools::all()),
        "TrainTools.all" => names_of(&train_tools::all()),
        "CodeTools.all" => names_of(&code_tools::all()),
        other => panic!("no list {other:?}"),
    }
}

/// What `AiToolsTest` holds the catalogue to, as the port's catalogue answers it.
fn promises() -> Value {
    let all = ai_tools::all();
    let run_action = ai_tools::named("run_action").expect("run_action is a tool");
    let offered: Vec<String> = match run_action.schema.get("properties") {
        Some(Element::Object(p)) => match p.get("action") {
            Some(Element::Object(a)) => match a.get("enum") {
                Some(Element::Array(xs)) => xs.iter().filter_map(content_of).map(ToString::to_string).collect(),
                _ => Vec::new(),
            },
            _ => Vec::new(),
        },
        _ => Vec::new(),
    };
    let missing: Vec<&str> = DeskAction::ENTRIES
        .iter()
        .filter(|a| {
            !DeskAction::AI.contains(a)
                && !DeskAction::HELD.contains(a)
                && !DeskAction::person_only().contains(a)
                && !offered.iter().any(|o| o == a.name())
        })
        .map(|a| a.name())
        .collect();
    let person: Vec<&str> = DeskAction::person_only()
        .into_iter()
        .filter(|a| offered.iter().any(|o| o == a.name()))
        .map(DeskAction::name)
        .collect();
    let plain = |n: &str| (3..=64).contains(&n.len()) && n.chars().all(|c| c.is_ascii_lowercase() || c == '_');
    let required_missing = |t: &ToolSpec| {
        let Some(Element::Object(props)) = t.schema.get("properties") else { return true };
        match t.schema.get("required") {
            Some(Element::Array(xs)) => xs.iter().any(|r| content_of(r).is_none_or(|c| props.get(c).is_none())),
            _ => false,
        }
    };
    let names = |f: &dyn Fn(&ToolSpec) -> bool| -> Vec<String> {
        all.iter().filter(|t| f(t)).map(|t| t.name.clone()).collect()
    };
    json!({
        "runActionMissing": strings(&missing),
        "runActionPersonOnly": strings(&person),
        "destructive": strings(&names(&|t| t.destructive)),
        "badNames": strings(&names(&|t| !plain(&t.name))),
        "badLengths": strings(&names(&|t| !(20..=1200).contains(&kotlin::length(&t.description)))),
        "requiredMissing": strings(&names(&required_missing)),
        "deckChangingNotTools": strings(
            &ai_tools::DECK_CHANGING.iter().filter(|d| !all.iter().any(|t| t.name == **d)).collect::<Vec<_>>()
        ),
    })
}

fn double_json(x: f64) -> Value {
    double_bits(x)
}

fn opt_double(x: Option<f64>) -> Value {
    x.map_or(Value::Null, double_json)
}

/// The made-up preset `query`'s cases read over.
fn base_preset() -> BoardPreset {
    BoardPreset {
        id: "p".to_string(),
        name: "base".to_string(),
        filters: vec![BoardFilter { head: "negates".to_string(), min: Some(1.0), max: None }],
        weights: neue_core::kotlinx::Map(vec![("bodies".to_string(), 2.0)]),
        uses: vec![11],
        avoids: vec![12],
        stale: true,
        by: "ai".to_string(),
        why: "w".to_string(),
    }
}

/// `ai-catalogue`: every tool by its place, the lists, the modes, the phases, a tool by its name, the catalogue's
/// promises, a tool's input checked and two readers of an input.
pub fn ai_catalogue(input: &Value) -> Value {
    match text(input, "op") {
        "tool" => {
            let at = usize::try_from(field(input, "at").as_u64().expect("a place")).expect("a place");
            tool_json(&ai_tools::all()[at])
        }
        "names" => {
            let all = ai_tools::all();
            json!({ "count": all.len(), "names": strings(&names_of(all)) })
        }
        "list" => strings(&list(text(input, "list"))),
        "constants" => json!({
            "ClaudeTools.TELL": claude_tools::TELL,
            "ClaudeTools.WORDS": claude_tools::WORDS,
            "steps": strings(&[
                course_tools::STEP_LIST,
                course_tools::STEP_READ,
                course_tools::STEP_NOTES,
                course_tools::STEP_DISTIL,
                course_tools::STEP_REPLAY_NOTES,
                course_tools::STEP_CONSOLIDATE,
                course_tools::STEP_REPLAY_DISTIL,
            ]),
        }),
        "forStep" => strings(&course_tools::for_step(text(input, "step"))),
        "mode" => {
            let mode = text(input, "mode");
            let mut why = Map::new();
            for t in field(input, "asked").as_array().expect("asked") {
                let t = t.as_str().expect("a name");
                if let Some(w) = ai_tools::barred_why(mode, t) {
                    why.insert(t.to_string(), json!(w));
                }
            }
            json!({ "barred": strings(&ai_tools::barred_in(mode)), "why": Value::Object(why) })
        }
        "offered" => {
            let phase = i32::try_from(field(input, "phase").as_i64().expect("a phase")).expect("an Int");
            Value::Array(ai_tools::offered(phase).iter().map(|t| json!(t.name)).collect())
        }
        "named" => ai_tools::named(text(input, "name")).map_or(Value::Null, |t| json!(t.name)),
        "promises" => promises(),
        "problem" => {
            let spec = ai_tools::named(text(input, "name")).expect("a tool");
            tool_spec::problem(spec, &object_of(text(input, "input"))).map_or(Value::Null, |p| json!(p))
        }
        "sure" => opt_double(shootout_tools::sure(&object_of(text(input, "input")))),
        "query" => {
            let cards = |w: &str| match w {
                "Card A" => Some(101),
                "Card B" => Some(102),
                "301" => Some(301),
                _ => None,
            };
            let (p, problems) = mapper_tools::query(&object_of(text(input, "input")), &base_preset(), cards);
            json!({
                "filters": p.filters.iter().map(|f| json!({
                    "head": f.head, "min": opt_double(f.min), "max": opt_double(f.max),
                })).collect::<Vec<_>>(),
                "weights": p.weights.0.iter().map(|(h, x)| json!([h, double_json(*x)])).collect::<Vec<_>>(),
                "uses": p.uses,
                "avoids": p.avoids,
                "rest": [p.id, p.name, p.stale.to_string(), p.by, p.why],
                "problems": problems,
            })
        }
        other => panic!("no op {other:?}"),
    }
}

// ---- ai-settings -------------------------------------------------------------------------------------------------

/// A JSON value of the port's as the fixtures write it, a number with a fraction or an exponent as its text.
fn value_of(e: &Element) -> Value {
    match e {
        Element::Null => Value::Null,
        Element::Primitive { content, is_string: true } => json!(content),
        Element::Primitive { content, .. } => {
            let whole = content.strip_prefix('-').unwrap_or(content);
            if content == "true" || content == "false" {
                json!(content == "true")
            } else if !whole.is_empty() && whole.bytes().all(|b| b.is_ascii_digit()) {
                serde_json::from_str(content).expect("a whole number")
            } else {
                json!({ "number": content })
            }
        }
        Element::Array(items) => Value::Array(items.iter().map(value_of).collect()),
        Element::Object(o) => Value::Object(o.entries().map(|(k, v)| (k.to_string(), value_of(v))).collect()),
    }
}

fn element_of(text: &str) -> Element {
    json::parse_strict(text).expect("JSON")
}

/// The settings the cases name: the defaults, or made-up ones, read as Kotlin wrote them.
fn settings_of(name: &str) -> NeuePreferences {
    let text = match name {
        "defaults" => "{}",
        "made" => concat!(
            r#"{"scale":1.25,"theme":"INK","phoneCardSize":"LARGE","poolColumns":5,"legalAsOf":"2020-01-02","#,
            r#""ai":{"name":"Helper","effort":"high","connections":[{"id":"c-one","provider":"made-up","model":"model-a"},"#,
            r#"{"id":"c-two","provider":"other","model":"  "},{"id":"c-three","provider":"third","label":"Third"}],"#,
            r#""active":"c-two"}}"#
        ),
        other => panic!("no settings {other:?}"),
    };
    kotlinx::decode(text, &SETTINGS).expect("the settings read")
}

/// How the lane's settings are read.
const SETTINGS: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

fn flat_json(p: &NeuePreferences) -> Value {
    Value::Array(ai_settings::flatten(p).iter().map(|(k, v)| json!([k, value_of(v)])).collect())
}

/// The keys whose value moved, each with its new value, in the flattened order; keys gone, with null.
fn moved(before: &NeuePreferences, after: &NeuePreferences) -> Value {
    let a = ai_settings::flatten(before);
    let b = ai_settings::flatten(after);
    let mut out: Vec<Value> = b
        .iter()
        .filter(|(k, v)| a.iter().find(|(ka, _)| ka == k).is_none_or(|(_, va)| va != v))
        .map(|(k, v)| json!([k, value_of(v)]))
        .collect();
    out.extend(a.iter().filter(|(k, _)| !b.iter().any(|(kb, _)| kb == k)).map(|(k, _)| json!([k, Value::Null])));
    Value::Array(out)
}

/// `ai-settings`: what each setting says, the document flattened and described, and a setting set.
pub fn ai_settings(input: &Value) -> Value {
    match text(input, "op") {
        "lists" => json!({
            "described": ai_settings::DESCRIBED.iter().map(|(k, w)| json!([k, w])).collect::<Vec<_>>(),
            "internal": strings(ai_settings::INTERNAL),
            "guards": strings(ai_settings::GUARDS),
            "format": ai_settings::FORMAT,
            "searchEffects": ai_settings::SEARCH_EFFECTS,
        }),
        "flatten" => flat_json(&settings_of(text(input, "prefs"))),
        "loose" => {
            let keys = ai_settings::flatten(&settings_of("defaults"));
            let loose: Vec<&str> = keys
                .iter()
                .map(|(k, _)| k.as_str())
                .filter(|k| !ai_settings::DESCRIBED.iter().any(|(d, _)| d == k) && !ai_settings::INTERNAL.contains(k))
                .collect();
            strings(&loose)
        }
        "describe" => {
            let p = settings_of(text(input, "prefs"));
            let effects = field(input, "effects").as_bool().expect("a flag");
            value_of(&Element::Object(ai_settings::describe(&p, text(input, "format"), effects)))
        }
        "set" => {
            let base = settings_of(text(input, "prefs"));
            let key = text(input, "key");
            match ai_settings::set(&base, key, &element_of(text(input, "value"))) {
                Ok(next) => json!({ "moved": moved(&base, &next) }),
                Err(ai_settings::Refused::Said(words)) => json!({ "said": words }),
                Err(ai_settings::Refused::Value) => json!({ "refused": "value" }),
            }
        }
        other => panic!("no op {other:?}"),
    }
}

// ---- ai-evidence -------------------------------------------------------------------------------------------------

fn claim_json(c: &numbers::Claimed) -> Value {
    json!({ "written": c.written, "value": double_json(c.value), "decimals": c.decimals })
}

fn doubles_json(xs: &[f64]) -> Value {
    Value::Array(xs.iter().map(|x| double_json(*x)).collect())
}

fn proof_json(p: &Proof) -> Value {
    json!({
        "tool": p.tool, "input": p.input, "excerpt": p.excerpt, "at": p.at, "deck": p.deck, "library": p.library,
        "code": p.code,
    })
}

fn status_name(s: Status) -> &'static str {
    match s {
        Status::Checked => "CHECKED",
        Status::Stale => "STALE",
        Status::Contradicted => "CONTRADICTED",
        Status::Estimate => "ESTIMATE",
        Status::Quoted => "QUOTED",
    }
}

fn proven_json(p: &Proven) -> Value {
    json!({
        "entry": p.entry,
        "proofs": p.proofs.iter().map(proof_json).collect::<Vec<_>>(),
        "status": status_name(p.status),
        "checkedAt": p.checked_at,
        "note": p.note,
    })
}

fn provens_json(ps: &[Proven]) -> Value {
    Value::Array(ps.iter().map(proven_json).collect())
}

fn source_json(s: &Source) -> Value {
    json!({ "tool": s.tool, "input": s.input, "content": s.content })
}

fn source_of(v: &Value) -> Source {
    Source::new(text(v, "tool"), text(v, "input"), text(v, "content"))
}

fn proof(tool: &str, input: &str) -> Proof {
    Proof {
        tool: tool.to_string(),
        input: input.to_string(),
        excerpt: String::new(),
        at: 0,
        deck: String::new(),
        library: String::new(),
        code: String::new(),
    }
}

fn proven(entry: &str, proofs: Vec<Proof>, status: Status, note: &str) -> Proven {
    Proven { entry: entry.to_string(), proofs, status, checked_at: 0, note: note.to_string() }
}

fn with(p: Proof, f: impl FnOnce(&mut Proof)) -> Proof {
    let mut p = p;
    f(&mut p);
    p
}

/// The made-up sources `judge`'s cases draw their pools from, as the exporter wrote them.
fn judge_sources() -> Vec<(&'static str, Source)> {
    vec![
        ("odds", Source::new("hand_odds", "{\"deck\":\"open\"}", "head\nStarters >= 1: 74.2%\nBricks: 12.0%\ntail")),
        ("calc", Source::new("calculate", "{\"expression\":\"1/3\"}", "0.3333")),
        ("web", Source::new("web_fetch", "{\"url\":\"made-up\"}", "Their page: 61% and 1 in 5")),
        ("memory", Source::new("memory_read", "{}", "- It opens 74.2% (checked)\n- Bricks 9%")),
        ("guide", Source::new("the guide", "", "- Bricks 9%")),
        ("gold", Source::new("world_tool", "{\"name\":\"goldfish\"}", "library 1a2b3c4d5e6f\nreached 45.0% of hands")),
        ("mapper", Source::new("mapper_map", "{}", "boards 33%")),
        ("script", Source::new("world_run", "{}", "printed 96.0%\n0.5")),
        ("consult", Source::new("consult", "{}", "I think 74.2%")),
        ("agent", Source::new("agent_send", "{}", "74.2%")),
        ("code", Source::new("code_run", "{}", "code odds@1 #1a2b3c4d5e6f\nanswer 30%")),
        ("codeBare", Source::new("code_run", "{}", "answer 31%")),
        ("person", Source::new("the person", "", "I think it is 80%")),
        ("file", Source::new("world_read", "{\"path\":\"a.md\"}", "opens 96.4%")),
        ("chapter", Source::new("reader_guide", "{\"action\":\"read_chapter\"}", "It wins 57% (estimate)")),
        ("facts", Source::new("reader_guide", "{\"action\":\"facts\"}", "First hands: 58%")),
    ]
}

fn judge_pool(name: &str) -> Vec<Source> {
    let wanted: &[&str] = match name {
        "all" => &[
            "odds", "calc", "web", "memory", "guide", "gold", "mapper", "script", "consult", "agent", "code",
            "codeBare", "person", "file", "chapter", "facts",
        ],
        "ours" => &["odds", "calc", "person"],
        "outside" => &["web", "memory", "guide", "script", "consult", "agent", "code", "codeBare", "file", "chapter"],
        "none" => &[],
        other => panic!("no pool {other:?}"),
    };
    let all = judge_sources();
    wanted.iter().map(|w| all.iter().find(|(n, _)| n == w).expect("a source").1.clone()).collect()
}

fn judge_records() -> Vec<Proven> {
    vec![
        proven("- Bricks 9%", vec![with(proof("hand_odds", "{\"old\":1}"), |p| p.at = 5)], Status::Stale, ""),
        proven("- Bricks 9% again", vec![with(proof("calculate", "{\"old\":2}"), |p| p.at = 6)], Status::Checked, ""),
        proven("- Opens 74.2%", vec![proof("hand_odds", "{\"old\":3}")], Status::Contradicted, ""),
        proven("- Words 9%", Vec::new(), Status::Checked, ""),
        proven("- Quoted 9%", vec![proof("web_fetch", "{}")], Status::Quoted, ""),
    ]
}

/// The made-up ledger the marks, the staling and the pruning are asked of.
fn made_ledger() -> Vec<Proven> {
    let p = proof;
    let deck = |x: Proof, d: &str| with(x, |p| p.deck = d.to_string());
    let lib = |x: Proof, l: &str| with(x, |p| p.library = l.to_string());
    let code = |x: Proof, c: &str| with(x, |p| p.code = c.to_string());
    vec![
        proven("one 50%", vec![deck(p("hand_odds", "{}"), "print-1"), p("calculate", "x")], Status::Checked, ""),
        proven("two 50%", vec![lib(deck(p("world_tool", "{}"), "print-2"), "lib-1")], Status::Checked, "old"),
        proven("three 50%", vec![lib(deck(p("world_tool", "{}"), "print-1"), "lib-2")], Status::Checked, ""),
        proven("four", Vec::new(), Status::Estimate, ""),
        proven("five 50%", vec![deck(p("hand_odds", "{}"), "print-old")], Status::Quoted, ""),
        proven("six 50%", vec![deck(p("hand_odds", "{}"), "print-v1")], Status::Checked, ""),
        proven("seven 50%", vec![p("world_run", "{}"), p("world_run", "{}")], Status::Checked, ""),
        proven(
            "eight 50%",
            vec![p("world_run", "{}"), p("hand_odds", "{}"), p("calculate", "{}"), p("hand_odds", "{}")],
            Status::Checked,
            "",
        ),
        proven(
            "nine 50%",
            vec![code(p("code_run", "{}"), "a@1#x"), code(p("code_run", "{}"), "b@2"), p("hand_odds", "{}")],
            Status::Checked,
            "",
        ),
        proven("ten 50%", Vec::new(), Status::Checked, ""),
        proven("eleven", vec![p("world_run", "{}")], Status::Quoted, ""),
        proven("twelve", Vec::new(), Status::Quoted, ""),
        proven("thirteen", Vec::new(), Status::Contradicted, "  "),
        proven("fourteen", Vec::new(), Status::Contradicted, "now 40%"),
        proven("fifteen", Vec::new(), Status::Stale, ledger::LIBRARY_MOVED),
        proven("sixteen", Vec::new(), Status::Stale, ""),
        proven("one 50%", Vec::new(), Status::Estimate, ""),
    ]
}

fn opt_text_json(x: Option<String>) -> Value {
    x.map_or(Value::Null, |s| json!(s))
}

fn deck_of(main: &[i32], extra: &[i32], side: &[i32]) -> Deck {
    let ids = |xs: &[i32]| xs.iter().copied().map(CardId).collect();
    Deck { main: ids(main), extra: ids(extra), side: ids(side) }
}

/// `ai-evidence`: numbers, the evidence ledger's judge and sources, and the ledger itself.
#[allow(clippy::too_many_lines)]
pub fn ai_evidence(input: &Value) -> Value {
    match text(input, "op") {
        "claimed" => Value::Array(numbers::claimed(text(input, "text")).iter().map(claim_json).collect()),
        "estimate" => json!(numbers::is_estimate(text(input, "text"))),
        "attributed" => json!(evidence::attributed(text(input, "text"))),
        "values" => {
            doubles_json(&numbers::values(text(input, "text"), field(input, "bare").as_bool().expect("a flag")))
        }
        "found" => {
            let c = numbers::claimed(text(input, "text")).pop().expect("a claim");
            let vs: Vec<f64> = field(input, "sources").as_array().expect("sources").iter().map(double).collect();
            json!(numbers::found(&c, &vs))
        }
        "unsourced" => {
            let list = |k: &str| -> Vec<String> {
                field(input, k)
                    .as_array()
                    .expect("a list")
                    .iter()
                    .map(|v| v.as_str().expect("text").to_string())
                    .collect()
            };
            Value::Array(
                numbers::unsourced(text(input, "text"), &list("sources"), &list("bare"))
                    .iter()
                    .map(claim_json)
                    .collect(),
            )
        }
        "lineClaims" => json!(evidence::line_claims(text(input, "text"))),
        "kinds" => {
            let s = source_of(field(input, "source"));
            json!({
                "goldfish": evidence::goldfish(&s), "simulated": evidence::simulated(&s), "quoted": evidence::quoted(&s),
                "reread": evidence::reread(&s), "scripted": evidence::scripted(&s),
                "computed": evidence::computed(&s),
            })
        }
        "forBook" => {
            let list = |k: &str| field(input, k).as_array().expect("a list").clone();
            let sources: Vec<Source> = list("sources").iter().map(source_of).collect();
            let notes: Vec<String> = list("notes").iter().map(|n| n.as_str().expect("text").to_string()).collect();
            let admitted = field(input, "admitted").as_bool().expect("a flag");
            let book = evidence::for_book(&sources, &notes, &|_| admitted);
            json!([book.sources, book.calculated, book.heard])
        }
        "codeOf" => {
            let t = text(input, "text");
            json!({ "code": evidence::code_of(t), "library": evidence::library_of(t) })
        }
        "codeLine" => json!([evidence::code_line("odds", 2, "1a2b3c4d5e6f7a8b"), evidence::code_line("x", 0, "abc")]),
        "spoken" => json!(evidence::spoken(text(input, "text"))),
        "proofWords" => {
            let code = with(proof("code_run", "{}"), |p| p.code = "odds@1#1a2b3c4d5e6f".to_string());
            let proofs = [
                proof("hand_odds", "{\"deck\":\"open\"}"),
                proof("calculate", "ab"),
                proof("calculate", &"x".repeat(81)),
                proof("calculate", &"x".repeat(80)),
                code,
            ];
            Value::Array(proofs.iter().map(|p| json!(evidence::proof_words(p))).collect())
        }
        "codeOff" => {
            let code = |c: &str| with(proof("code_run", "{}"), |p| p.code = c.to_string());
            let ledger = vec![
                proven("a 50%", vec![code("odds@1#1a2b3c4d5e6f")], Status::Checked, ""),
                proven("b 50%", vec![code("odds@2#000000000000")], Status::Checked, ""),
                proven("c 50%", vec![proof("hand_odds", "{}")], Status::Checked, ""),
                proven("d 50%", vec![code("odds@2#000000000000")], Status::Quoted, "kept"),
            ];
            json!({
                "off": provens_json(&evidence::code_off(&ledger)),
                "unmounted": provens_json(&evidence::unmounted(&ledger, &["odds@1#1a2b3c4d5e6f".to_string()])),
            })
        }
        "lists" => json!({
            "deckTools": strings(evidence::DECK_TOOLS),
            "opinions": strings(&evidence::opinions()),
            "mapperTools": strings(evidence::MAPPER_TOOLS),
            "quotedTools": strings(evidence::QUOTED_TOOLS),
            "scriptTools": strings(evidence::SCRIPT_TOOLS),
            "rereadTools": strings(evidence::REREAD_TOOLS),
            "proofs": strings(evidence::PROOFS),
            "rerunnable": strings(evidence::RERUNNABLE),
            "bareTools": strings(numbers::BARE_TOOLS),
            "words": strings(&[
                evidence::PERSON, evidence::CONSULT, evidence::LINE_REACH, evidence::PER_SCRIPT, evidence::CARRIED,
                evidence::GOLDFISH, evidence::CODE_RUN, ledger::LIBRARY_MOVED,
            ]),
        }),
        "unproved" => {
            let names = str_list(field(input, "names"));
            str_list(field(input, "texts")).iter().map(|t| evidence::unproved(t, &names)).collect()
        }
        "sources" => {
            let turns: Vec<ChatTurn> = kotlinx::decode(text(input, "turns"), &chat::SESSION_JSON).expect("turns read");
            Value::Array(evidence::sources(&turns).iter().map(source_json).collect())
        }
        "judge" => {
            let pool = judge_pool(text(input, "pool"));
            let admit_all = text(input, "admitted") == "all";
            let carried = if text(input, "carried") == "records" { judge_records() } else { Vec::new() };
            let admitted = |_: &Source| admit_all;
            match evidence::judge(text(input, "entry"), &pool, "print-1", 1000, &carried, &admitted) {
                Verdict::Words => json!({ "words": true }),
                Verdict::Proved(p) => json!({ "proved": proven_json(&p) }),
                Verdict::Refused(m) => json!({ "refused": m }),
            }
        }
        "judgeInputs" => json!({
            "all": judge_pool("all").iter().map(source_json).collect::<Vec<_>>(),
            "records": provens_json(&judge_records()),
        }),
        "ledgerRead" => {
            let text = field(input, "text").as_str();
            let read = ledger::read(text);
            json!({
                "read": provens_json(&read),
                "written": ledger::write(&read).expect("a ledger writes"),
                "reads": ledger::read_or_none(text).is_some(),
            })
        }
        "paths" => {
            let ids: Vec<&str> =
                field(input, "ids").as_array().expect("ids").iter().map(|v| v.as_str().expect("an id")).collect();
            json!({
                "paths": ids.iter().map(|i| ledger::path(i)).collect::<Vec<_>>(),
                "safe": ids.iter().map(|i| ai_memory::safe_id(i)).collect::<Vec<_>>(),
            })
        }
        "prints" => {
            let made = |id: i32, name: &str| Card { id: CardId(id), name: name.to_string(), ..Card::default() };
            let (nine, seventy) = (made(9, "Made-up"), made(70, "Made-up extra"));
            let cards = |c: CardId| match c.0 {
                99 => Some(&nine),
                7 => Some(&seventy),
                _ => None,
            };
            let decks = [
                ("a", deck_of(&[3, 1, 3, 100, 99], &[7], &[8])),
                ("b", deck_of(&[1, 3, 99, 3, 100], &[7], &[])),
                ("empty", deck_of(&[], &[], &[])),
            ];
            let mut out = Map::new();
            for (n, d) in &decks {
                out.insert(
                    (*n).to_string(),
                    json!({
                        "plain": ledger::fingerprint(d, None),
                        "cards": ledger::fingerprint(d, Some(&cards)),
                        "v1": ledger::fingerprint_v1(d),
                        "prints": strings(&ledger::prints(d, Some(&cards))),
                    }),
                );
            }
            Value::Object(out)
        }
        "marks" => {
            let list = made_ledger();
            let entries: Vec<String> =
                ["one 50%", "four", "nothing", "seven 50%"].iter().map(ToString::to_string).collect();
            json!({
                "marks": list.iter().map(|p| opt_text_json(ledger::mark(Some(p)))).collect::<Vec<_>>(),
                "none": opt_text_json(ledger::mark(None)),
                "annotate": strings(&ledger::annotate(&entries, &list)),
            })
        }
        "stale" => {
            let also: Vec<String> = field(input, "also")
                .as_array()
                .expect("also")
                .iter()
                .map(|v| v.as_str().expect("a print").to_string())
                .collect();
            provens_json(&ledger::stale_against(
                &made_ledger(),
                text(input, "now"),
                field(input, "library").as_str(),
                &also,
            ))
        }
        "putPrune" => {
            let list = made_ledger();
            let entries: Vec<String> = ["one 50%", "four", "missing"].iter().map(ToString::to_string).collect();
            json!({
                "put": provens_json(&ledger::put(&list, proven("two 50%", Vec::new(), Status::Estimate, ""), Some("four"))),
                "putNew": provens_json(&ledger::put(&list[..2], proven("new", Vec::new(), Status::Checked, ""), None)),
                "prune": provens_json(&ledger::prune(&list, &entries)),
            })
        }
        "ledgerList" => provens_json(&made_ledger()),
        other => panic!("no op {other:?}"),
    }
}

// ---- ai-memory ---------------------------------------------------------------------------------------------------

/// The tolerance a value through `ln` is held to: the ceiling.
const NEAR: Within = Within { relative: 1e-9, absolute: 1e-12 };

fn opt_str_json(x: Option<&str>) -> Value {
    x.map_or(Value::Null, |s| json!(s))
}

fn doc_json(d: &MemoryDoc) -> Value {
    json!({ "preamble": d.preamble, "entries": d.entries, "used": d.used(), "render": d.render() })
}

fn write_json(w: &MemoryWrite) -> Value {
    match w {
        MemoryWrite::Done(d, m) => json!({ "done": doc_json(d), "message": m }),
        MemoryWrite::Refused(m) => json!({ "refused": m }),
    }
}

fn kind_of(name: &str) -> MemoryKind {
    *MemoryKind::ENTRIES.iter().find(|k| k.name() == name).unwrap_or_else(|| panic!("no kind {name:?}"))
}

fn made_doc() -> MemoryDoc {
    MemoryDoc {
        preamble: vec!["# Notes".to_string()],
        entries: [
            "Lines: open with card one",
            "Card roles: card two starts",
            "Weak points: floodgates",
            "Notes on the side",
        ]
        .iter()
        .map(ToString::to_string)
        .collect(),
    }
}

/// The made-up guide the budget and the reads are asked of, as the exporter writes it.
fn made_guide() -> Vec<String> {
    let labels = [
        "Goals",
        "Lines",
        "Notes",
        "Card roles",
        "Sources",
        "Matchups",
        "Open questions",
        "plan",
        "Unknown thing",
        "combo",
    ];
    let about = ["searching", "the graveyard", "deck b", "floodgates", "going second"];
    let mut out: Vec<String> = (1..=30)
        .map(|i: usize| format!("{}: entry {i} about {}{}", labels[i % 10], about[i % 5], " words".repeat(i % 7)))
        .collect();
    out.extend(
        ["[Deck B] a note on deck b", "no label at all, deck c", "Lines: Going Second with Card One", "Lines: a", "b"]
            .iter()
            .map(ToString::to_string),
    );
    out
}

fn focus_of(i: u64) -> Focus {
    let names = |xs: &[&str]| xs.iter().map(ToString::to_string).collect::<Vec<_>>();
    match i {
        0 => Focus::default(),
        1 => Focus { query: "how do we beat the graveyard going second".to_string(), names: Vec::new() },
        2 => Focus { query: String::new(), names: names(&["Deck B", " deck c ", "x"]) },
        3 => Focus { query: "searching searching entry".to_string(), names: names(&["deck b"]) },
        other => panic!("no focus {other}"),
    }
}

fn int(input: &Value, key: &str) -> i32 {
    i32::try_from(field(input, key).as_i64().unwrap_or_else(|| panic!("{key:?} is no number"))).expect("an Int")
}

fn opt_int(input: &Value, key: &str) -> Option<i32> {
    field(input, key).as_i64().map(|n| i32::try_from(n).expect("an Int"))
}

fn str_list(v: &Value) -> Vec<String> {
    v.as_array().expect("a list").iter().map(|x| x.as_str().expect("text").to_string()).collect()
}

/// `\p{L}` or `\p{N}` over every code point but the surrogates, as ranges.
fn class_ranges(letters: bool) -> Value {
    let inside = |cp: u32| if letters { kotlin::is_letter_code_point(cp) } else { kotlin::is_number_code_point(cp) };
    let mut out: Vec<Value> = Vec::new();
    let mut start: Option<u32> = None;
    for cp in 0..=0x11_0000u32 {
        let yes = cp < 0x11_0000 && !(0xD800..=0xDFFF).contains(&cp) && inside(cp);
        match (yes, start) {
            (true, None) => start = Some(cp),
            (false, Some(s)) => {
                out.push(json!([s, cp - 1]));
                start = None;
            }
            _ => {}
        }
    }
    Value::Array(out)
}

fn webs_made() -> WebLibrary {
    kotlinx::decode(
        r#"{"webs":[{"id":"w1","name":"Web One","entries":[{"deckId":"d1"},{"deckId":"d2","mine":true}]},{"id":"w2","name":"Web Two","entries":[{"deckId":"d2"}]}]}"#,
        &SETTINGS,
    )
    .expect("the webs read")
}

fn pairs_of(m: &[(&str, Option<&str>)]) -> Vec<(String, Option<String>)> {
    m.iter().map(|(k, v)| ((*k).to_string(), v.map(str::to_string))).collect()
}

/// `ai-memory`: memory files, the budget, reads and searches, the scope, the review, the voice, the profile's
/// coverage, a run's room and `Recall`.
#[allow(clippy::too_many_lines)]
pub fn ai_memory(input: &Value) -> Value {
    match text(input, "op") {
        "kinds" => Value::Array(
            MemoryKind::ENTRIES
                .iter()
                .map(|k| {
                    let r = memory_budget::room(*k);
                    let windows = [-1, 0, 1, 8_000, 32_000, 128_000, 200_000, 400_000, 1_000_000, i32::MAX];
                    json!({
                        "name": k.name(), "file": k.file(), "limit": k.limit(), "title": k.title(), "entryLimit": k.entry_limit(),
                        "bounded": k.bounded(), "path": ai_memory::path(*k, Some("deck 1")), "pathNull": ai_memory::path(*k, None),
                        "titled": ai_memory::title(*k, "Deck A"),
                        "room": [double_json(r.share), r.floor, r.ceiling],
                        "chars": windows.iter().map(|w| memory_budget::chars(*k, *w)).collect::<Vec<_>>(),
                    })
                })
                .collect(),
        ),
        "parse" => {
            let t = text(input, "text");
            json!({ "doc": doc_json(&ai_memory::parse(t)), "hasEntries": ai_memory::has_entries(Some(t)) })
        }
        "hasEntriesNull" => json!(ai_memory::has_entries(None)),
        "blank" => doc_json(&MemoryDoc::blank("Deck A")),
        "add" => write_json(&ai_memory::add(&made_doc(), text(input, "text"), int(input, "limit"), int(input, "entryLimit"))),
        "replace" => {
            let limit = int(input, "limit");
            write_json(&ai_memory::replace(&made_doc(), text(input, "old"), text(input, "new"), limit, limit / 2))
        }
        "remove" => write_json(&ai_memory::remove(&made_doc(), text(input, "old"))),
        "removeEmpty" => write_json(&ai_memory::remove(&MemoryDoc::default(), "x")),
        "fold" => {
            let strs = |xs: &[&str]| xs.iter().map(ToString::to_string).collect::<Vec<_>>();
            let web = MemoryDoc { preamble: strs(&["# Web"]), entries: strs(&["[Deck A] Lines: old", "shared note"]) };
            let deck = MemoryDoc { preamble: Vec::new(), entries: strs(&["Lines: old", "LINES: OLD", "new one", "new one"]) };
            doc_json(&ai_memory::fold(&web, &deck, "Deck A"))
        }
        "scores" => {
            let s = memory_budget::scores(
                &made_guide(),
                &focus_of(field(input, "focus").as_u64().expect("a focus")),
                kind_of(text(input, "kind")),
            );
            Value::Array(s.into_iter().map(|x| near(x, NEAR)).collect())
        }
        "pick" => {
            let shown = memory_budget::pick(
                &made_guide(),
                int(input, "budget"),
                &focus_of(field(input, "focus").as_u64().expect("a focus")),
                kind_of(text(input, "kind")),
                "guide",
            );
            json!({
                "indices": shown.indices, "total": shown.total, "shownChars": shown.shown_chars,
                "totalChars": shown.total_chars, "index": opt_str_json(shown.index.as_deref()),
                "complete": shown.complete(), "lines": shown.lines(),
            })
        }
        "pickTied" => {
            let tied: Vec<String> = ["Lines", "Sources", "Card roles", "Sources"]
                .iter()
                .enumerate()
                .map(|(i, l)| format!("{l}: tied {} {}", i + 1, "word ".repeat(20)))
                .collect();
            let focus = memory_budget::Focus::default();
            let shown = memory_budget::pick(&tied, int(input, "budget"), &focus, MemoryKind::Guide, "guide");
            json!({ "indices": shown.indices, "shownChars": shown.shown_chars })
        }
        "indexLine" => {
            let kind = kind_of(text(input, "kind"));
            let guide = made_guide();
            let odd: Vec<String> = ["x: one", "[y]: two", "http://a: b", "**Lines:** z"].iter().map(ToString::to_string).collect();
            json!([
                memory_budget::index_line(&guide[..12], 40, kind, "deck"),
                memory_budget::index_line(&[], 0, kind, "web"),
                memory_budget::index_line(&odd, 4, kind, "agent"),
            ])
        }
        "grouped" => Value::Array(
            [0, 7, 999, 1000, 20000, 1_234_567, -1, -123, -1234, i32::MAX, i32::MIN]
                .iter()
                .map(|n| json!(memory_budget::grouped(*n)))
                .collect(),
        ),
        "constants" => json!({
            "INDEX_MARK": memory_budget::INDEX_MARK, "DEFAULT_WINDOW": memory_budget::DEFAULT_WINDOW,
            "PAGE": memory_query::PAGE, "NEXT_RUN": guide_work::NEXT_RUN, "DEFAULT_NAME": persona::DEFAULT_NAME,
            "FILE": persona::FILE, "sections": strings(&profile_coverage::sections()),
        }),
        "terms" => {
            let q = text(input, "text");
            let matches: Vec<Value> = memory_query::matches(&made_guide(), q)
                .iter()
                .map(|m| json!([m.number, m.found, double_json(m.score)]))
                .collect();
            json!({
                "terms": memory_query::terms(q), "words": context_windows::recall_words(q), "matches": matches,
            })
        }
        "labels" => {
            let labelled = [
                "Lines: a", "**Lines:** b", "lines: c", "Combos: d", "Unknown: e", "[x]: f", "see http://x: g", "no colon here",
                ": empty", "A label of twenty-five ch: x", "Notes: h", "**Bold**: i", "Goals                      : padded",
            ];
            let mut has = Vec::new();
            for e in labelled {
                for l in ["Lines", "lines:", "combo", "Notes", "Unknown", " ", "Bold"] {
                    has.push(json!(memory_query::has_label(e, l)));
                }
            }
            json!({
                "of": labelled.iter().map(|e| opt_str_json(memory_query::label_of(e).as_deref())).collect::<Vec<_>>(),
                "has": has,
            })
        }
        "read" => {
            let full = MemoryDoc { preamble: vec!["# Guide".to_string()], entries: made_guide() };
            json!(memory_query::read(
                &full,
                "The guide",
                field(input, "query").as_str(),
                field(input, "label").as_str(),
                opt_int(input, "from"),
                opt_int(input, "count"),
                int(input, "page"),
            ))
        }
        "readEmpty" => {
            json!(memory_query::read(
                &MemoryDoc::blank("x").clone(),
                "Empty",
                None,
                None,
                None,
                None,
                memory_query::PAGE
            ))
        }
        "readLong" => {
            let doc = MemoryDoc { preamble: Vec::new(), entries: vec![format!("{}end", "w ".repeat(700)), "short".to_string()] };
            json!(memory_query::read(&doc, "Long", None, None, None, None, 900))
        }
        "search" => {
            let files = vec![
                (
                    "decks/a.md".to_string(),
                    format!(
                        "- graveyard plan one\n- other\n- {}graveyard far in a long entry {}",
                        "pad ".repeat(150),
                        "tail ".repeat(100)
                    ),
                ),
                ("MEMORY.md".to_string(), "- graveyard and going second\n- nothing\n".to_string()),
                ("webs/w.md".to_string(), "- going second only\n".to_string()),
                (
                    "decks/b.md".to_string(),
                    format!(
                        "- {} {}\u{130}lantern lantern {}",
                        "\u{130}".repeat(300),
                        "pad ".repeat(60),
                        "tail ".repeat(100)
                    ),
                ),
            ];
            let limit = usize::try_from(int(input, "limit")).expect("a limit");
            Value::Array(
                memory_query::search(&files, text(input, "query"), limit)
                    .iter()
                    .map(|h| json!({ "path": h.path, "number": h.number, "excerpt": h.excerpt, "found": h.found }))
                    .collect(),
            )
        }
        "class" => class_ranges(text(input, "class") == "\\p{L}"),
        "recallWords" => Value::Array(
            str_list(field(input, "texts")).iter().map(|t| json!(context_windows::recall_words(t))).collect(),
        ),
        "wordAt" => Value::Array(
            field(input, "pairs")
                .as_array()
                .expect("pairs")
                .iter()
                .map(|p| {
                    let p = str_list(p);
                    json!(context_windows::word_at(&p[0], &p[1]))
                })
                .collect(),
        ),
        "recallSearch" => {
            let sessions: Vec<AiSession> = kotlinx::decode(text(input, "sessions"), &chat::SESSION_JSON).expect("sessions read");
            let limit = usize::try_from(int(input, "limit")).expect("a limit");
            let hits = context_windows::recall(&sessions, text(input, "query"), limit);
            let one = |h: &context_windows::Hit| {
                json!({
                    "session": h.session, "title": h.title, "at": h.at, "who": h.who.serial_name(), "speaker": h.speaker(),
                    "excerpt": h.excerpt, "score": h.score,
                })
            };
            Value::Array(hits.iter().map(one).collect())
        }
        "scope" => {
            let s = memory_scope::of(
                text(input, "page"),
                field(input, "deck").as_str(),
                text(input, "name"),
                field(input, "web").as_str(),
                &webs_made(),
            );
            s.map_or(Value::Null, |s| json!({ "kind": s.kind.name(), "id": s.id, "name": s.name, "path": s.path() }))
        }
        "diff" => {
            let skill = "---\nname: My Skill!\ndescription: \"when to use it\"\n---\n\n# Steps\n\n1. one\n  2. two\n";
            let changed = skill.replace("2. two", "2. three");
            let before = pairs_of(&[
                ("MEMORY.md", Some("# Notes\n\n- one\n- two\n- three\n")),
                ("decks/a.md", Some("- kept\n")),
                ("skills/x/SKILL.md", Some(skill)),
                ("gone.md", Some("- old\n")),
                ("none.md", None),
            ]);
            let after = pairs_of(&[
                ("MEMORY.md", Some("# Notes\n\n- one\n- three\n- four\n- four\n")),
                ("decks/a.md", Some("- kept\n")),
                ("skills/x/SKILL.md", Some(&changed)),
                ("skills/y/SKILL.md", Some("---\nname: \n---\n\n## Heading here\nstep\n")),
                ("new.md", Some("- fresh\n")),
                ("none.md", None),
                ("A.md", Some("- capital\n")),
            ]);
            let diff = memory_review::diff(&before, &after);
            json!({
                "changes": diff.iter().map(|c| json!({ "path": c.path, "added": c.added, "removed": c.removed })).collect::<Vec<_>>(),
                "count": memory_review::count(&diff),
            })
        }
        "applyRevert" => {
            let strs = |xs: &[&str]| xs.iter().map(ToString::to_string).collect::<Vec<_>>();
            let c = MemoryChange { path: "MEMORY.md".to_string(), added: strs(&["four", "five", "one"]), removed: strs(&["two", "absent"]) };
            let texts = [Some("# Notes\n\n- one\n- two\n- three\n"), None, Some(""), Some("- two\n"), Some("# Title only\n"), Some("   \n")];
            Value::Array(
                texts
                    .iter()
                    .map(|t| {
                        json!([
                            opt_str_json(memory_review::apply(*t, &c).as_deref()),
                            opt_str_json(memory_review::revert(*t, &c).as_deref()),
                        ])
                    })
                    .collect(),
            )
        }
        "merge" => {
            let merges: [(Option<&str>, Option<&str>, &str); 7] = [
                (Some("- a\n- b\n"), Some("- a\n- b\n"), "# Mine\n\n- a\n- c\n"),
                (Some("- a\n- b\n"), Some("# Theirs\n\n- a\n- b\n- t\n"), "# Mine\n\n- a\n- c\n"),
                (Some("- a\n"), Some("- a\n- t\n"), "- a\n"),
                (None, Some("- t\n"), "- m\n"),
                (Some("- a\n"), None, "- b\n"),
                (Some("- a\n"), Some("- t\n"), ""),
                (Some("- a\n"), None, "- a\n"),
            ];
            Value::Array(merges.iter().map(|(b, t, m)| json!(memory_review::merge(*b, *t, m))).collect())
        }
        "personaDefault" => json!([persona::default(persona::DEFAULT_NAME), persona::default("Helper")]),
        "rename" => {
            let soul = text(input, "soul");
            let mut out: Vec<Value> = field(input, "pairs")
                .as_array()
                .expect("pairs")
                .iter()
                .map(|p| {
                    let p = str_list(p);
                    json!(persona::rename(soul, &p[0], &p[1]))
                })
                .collect();
            out.push(json!(persona::rename("abc a.c", "a.c", "Q")));
            Value::Array(out)
        }
        "coverage" => {
            let lines = profile_coverage::of(field(input, "user").as_str());
            json!({
                "lines": lines.iter().map(|l| json!([l.section, l.entries, depth_name(l.depth)])).collect::<Vec<_>>(),
                "thinnest": profile_coverage::thinnest(&lines),
                "brief": profile_coverage::brief(&lines),
            })
        }
        "intensities" => {
            let all: Vec<Value> = TuneIntensity::ENTRIES
                .iter()
                .map(|t| {
                    json!({
                        "name": intensity_name(*t), "id": t.id(), "label": t.label(), "questions": t.questions(),
                        "steps": t.steps(), "effort": t.effort(), "teachTime": t.teach_time(), "studyTime": t.study_time(),
                        "studies": t.studies(), "guideBudget": t.guide_budget(), "brief": guide_work::brief(*t),
                    })
                })
                .collect();
            let mut of: Vec<&str> =
                ["quick", "deep", "standard", "QUICK", "", "x"].iter().map(|i| intensity_name(TuneIntensity::of(Some(i)))).collect();
            of.push(intensity_name(TuneIntensity::of(None)));
            json!({ "all": all, "of": of })
        }
        "budgetWords" => {
            let asked = [(0, 100, 100), (0, 101, 100), (5000, 30000, 20000), (10, 5, 0)];
            json!({
                "refusals": asked.iter().map(|(a, b, c)| opt_str_json(guide_work::refusal(*a, *b, *c, "deep").as_deref())).collect::<Vec<_>>(),
                "filled": guide_work::filled(60000, "deep"),
            })
        }
        "leftOver" => {
            let qs: Option<Vec<String>> = field(input, "questions").as_array().map(|_| str_list(field(input, "questions")));
            json!({
                "left": guide_work::left_over(qs.as_deref()),
                "carry": opt_str_json(guide_work::carry_over(qs.as_deref()).as_deref()),
            })
        }
        "rewrite" => {
            let mut entries = vec!["Lines: one".to_string(), "Card roles: two".to_string()];
            entries.extend((1..=60).map(|i| format!("Notes: padding entry number {i} about nothing")));
            let doc = MemoryDoc { preamble: vec!["# Guide".to_string()], entries };
            let t = text(input, "text");
            json!({
                "entries": guide_work::rewrite_entries(t),
                "write": write_json(&guide_work::rewrite(&doc, t, 40)),
                "wide": write_json(&guide_work::rewrite(&doc, t, 100)),
            })
        }
        other => panic!("no op {other:?}"),
    }
}

fn depth_name(d: Depth) -> &'static str {
    match d {
        Depth::Empty => "EMPTY",
        Depth::Thin => "THIN",
        Depth::Covered => "COVERED",
    }
}

fn intensity_name(t: TuneIntensity) -> &'static str {
    match t {
        TuneIntensity::Quick => "QUICK",
        TuneIntensity::Standard => "STANDARD",
        TuneIntensity::Deep => "DEEP",
    }
}

// ---- ai-providers ------------------------------------------------------------------------------------------------

fn digest_opt(text: Option<&str>) -> Value {
    text.map_or(Value::Null, digest)
}

fn provider_json(p: &Provider) -> Value {
    json!({
        "id": p.id, "label": p.label, "kind": p.kind.name(), "wire": p.wire.name(), "blurb": digest(p.blurb),
        "baseUrl": digest_opt(p.base_url), "keyPage": digest_opt(p.key_page), "envVars": p.env_vars,
        "keyPrefix": opt_str_json(p.key_prefix), "needsKey": p.needs_key, "prefer": p.prefer,
        "presetModels": p.preset_models, "efforts": p.efforts, "defaultEffort": p.default_effort,
        "desktopOnly": p.desktop_only, "program": opt_str_json(p.program), "caution": digest_opt(p.caution),
        "headers": p.headers.iter().map(|(k, v)| json!([k, digest(v)])).collect::<Vec<_>>(),
        "sendsEffort": p.sends_effort, "docs": digest_opt(p.docs),
    })
}

const OSES: [Os; 4] = [Os::Windows, Os::Mac, Os::Linux, Os::Android];

fn price_json(p: Option<&Price>) -> Value {
    p.map_or(Value::Null, |p| {
        json!({
            "input": double_json(p.input), "output": double_json(p.output), "cacheRead": double_json(p.cache_read),
            "cacheWrite": double_json(p.cache_write), "above": p.above, "beyond": price_json(p.beyond),
        })
    })
}

fn usage(input: i64, output: i64, cache_read: i64, cache_write: i64) -> Usage {
    Usage { input, output, cache_read, cache_write, ..Usage::default() }
}

fn connection(id: &str, provider: &str, base: Option<&str>, label: &str, model: &str) -> AiConnection {
    let mut c: AiConnection =
        kotlinx::decode(&format!(r#"{{"id":"{id}","provider":"{provider}"}}"#), &SETTINGS).expect("a connection reads");
    c.base_url = base.map(str::to_string);
    c.label = label.to_string();
    c.model = model.to_string();
    c
}

/// `ai-providers`: the providers, model names, prices on a host, saved connections, the wizard and blind work.
#[allow(clippy::too_many_lines)]
pub fn ai_providers(input: &Value) -> Value {
    match text(input, "op") {
        "providers" => json!({
            "all": providers::ALL.iter().map(provider_json).collect::<Vec<_>>(),
            "efforts": providers::EFFORTS,
            "presets": providers::COMPATIBLE_PRESETS.iter().map(|p| json!([p.name, digest(p.base_url), digest_opt(p.key_page)])).collect::<Vec<_>>(),
            "kinds": ConnectKind::ENTRIES.iter().map(|k| json!([k.name(), k.title(), k.line()])).collect::<Vec<_>>(),
        }),
        "lookups" => {
            let mut ids: Vec<&str> = providers::ALL.iter().map(|p| p.id).collect();
            ids.extend(["made-up", "", "Anthropic"]);
            json!({
                "of": ConnectKind::ENTRIES.iter().map(|k| providers::of(*k).iter().map(|p| p.id).collect::<Vec<_>>()).collect::<Vec<_>>(),
                "byId": ids.iter().map(|i| opt_str_json(providers::by_id(Some(i)).map(|p| p.id))).collect::<Vec<_>>(),
                "byIdNull": opt_str_json(providers::by_id(None).map(|p| p.id)),
                "per": providers::ALL.iter().map(|p| json!({
                    "typed": providers::typed_address(p),
                    "available": OSES.iter().map(|o| providers::available(p, *o)).collect::<Vec<_>>(),
                    "install": OSES.iter().map(|o| providers::install(p, *o)).collect::<Vec<_>>(),
                    "login": opt_str_json(providers::login(p)),
                    "starting": [providers::starting_address(p, false), providers::starting_address(p, true)],
                    "phone": providers::example_phone_address(p),
                })).collect::<Vec<_>>(),
            })
        }
        "address" => {
            let u = text(input, "url");
            json!({
                "plain": providers::plain_http_allowed(u), "device": providers::is_this_device(u),
                "problem": opt_str_json(providers::address_problem(u)), "saved": saved_connections::address(Some(u)),
            })
        }
        "addressNull" => json!(saved_connections::address(None)),
        "keys" => {
            let keys = str_list(field(input, "keys"));
            Value::Array(
                providers::ALL
                    .iter()
                    .map(|p| {
                        Value::Array(
                            keys.iter().map(|k| opt_str_json(providers::key_problem(p, k).as_deref())).collect(),
                        )
                    })
                    .collect(),
            )
        }
        "models" => {
            let list = str_list(field(input, "list"));
            json!({
                "chat": providers::chat_models(&list),
                "recommended": providers::ALL.iter().map(|p| opt_str_json(providers::recommended(p, &list).as_deref())).collect::<Vec<_>>(),
            })
        }
        "names" => {
            let ids = str_list(field(input, "ids"));
            let per = |f: &dyn Fn(&str) -> String| Value::Array(ids.iter().map(|i| json!(f(i))).collect());
            let labels: Vec<Value> =
                ["", "claude-code", "anthropic"].iter().map(|p| per(&|i| model_names::label(i, p))).collect();
            let shorts: Vec<Value> =
                ["", "claude-code", "openai"].iter().map(|p| per(&|i| model_names::short_label(i, p))).collect();
            json!({
                "short": per(&model_names::short),
                "served": per(&model_names::served),
                "label": labels,
                "shortLabel": shorts,
            })
        }
        "modelWords" => {
            let mut ids: Vec<&str> = providers::ALL.iter().map(|p| p.id).collect();
            let means: Vec<String> = ids.iter().copied().chain(["made-up"]).map(model_names::default_means).collect();
            ids.push("");
            json!({ "defaultMeans": means, "note": ids.iter().map(|i| opt_str_json(model_names::note(i))).collect::<Vec<_>>() })
        }
        "price" => {
            let provider = text(input, "provider");
            let host = field(input, "host").as_str();
            Value::Array(
                str_list(field(input, "models"))
                    .iter()
                    .map(|m| price_json(prices::of_connection(provider, host, m)))
                    .collect(),
            )
        }
        "costs" => {
            let deepseek = ["deepseek-flash", "deepseek-v4-flash", "deepseek-v4-pro"];
            let usages = [
                usage(1000, 500, 0, 0),
                usage(100_000, 10, 100_000, 0),
                usage(0, 0, 0, 0),
                usage(150_000, 1, 0, 60_000),
            ];
            let asked: Vec<&Price> = prices_asked(&deepseek);
            let total_parts: Vec<(Option<&Price>, Usage)> = asked
                .iter()
                .zip(usages.iter().chain(usages.iter()).chain(usages.iter()))
                .take(3)
                .map(|(p, u)| (Some(*p), u.clone()))
                .collect();
            let assumed: Vec<Value> = [0i64, 1, 5, 10, 15, 25, 1_000_001, -10]
                .iter()
                .map(|t| {
                    let u = prices::assumed(*t);
                    json!([u.input, u.output])
                })
                .collect();
            let words: Vec<String> =
                [None, Some(0.0), Some(0.004), Some(0.019), Some(1.8), Some(24.0), Some(123.456), Some(1_234_567.8)]
                    .iter()
                    .map(|u| prices::words(*u))
                    .collect();
            json!({
                "cost": asked.iter().map(|p| usages.iter().map(|u| double_json(prices::cost(p, u))).collect::<Vec<_>>()).collect::<Vec<_>>(),
                "assumed": assumed,
                "estimate": asked.iter().map(|p| double_json(prices::estimate(p, 2_000_000))).collect::<Vec<_>>(),
                "words": words,
                "total": [
                    opt_str_json(prices::total(&[]).map(kotlin::double_to_string).as_deref()),
                    prices::total(&total_parts).map_or(Value::Null, double_json),
                    prices::total(&[(None, usages[0].clone()), (Some(asked[0]), usages[1].clone())]).map_or(Value::Null, double_json),
                ],
                "constants": [prices::UNKNOWN, prices::AS_OF],
                "share": double_json(prices::ESTIMATE_READ_SHARE),
            })
        }
        "saved" => saved_json(),
        "steps" => {
            let mut all: Vec<Option<&Provider>> = providers::ALL.iter().map(Some).collect();
            all.push(None);
            json!({
                "steps": SetupStep::ENTRIES.iter().map(|s| json!([s.name(), s.title(), s.short()])).collect::<Vec<_>>(),
                "per": all.iter().map(|p| json!({
                    "of": setup_steps::of(*p).iter().map(|s| s.name()).collect::<Vec<_>>(),
                    "next": SetupStep::ENTRIES.iter().map(|s| opt_str_json(setup_steps::next(*s, *p).map(SetupStep::name))).collect::<Vec<_>>(),
                    "back": SetupStep::ENTRIES.iter().map(|s| opt_str_json(setup_steps::back(*s, *p).map(SetupStep::name))).collect::<Vec<_>>(),
                    "position": SetupStep::ENTRIES.iter().map(|s| { let (a, b) = setup_steps::position(*s, *p); json!([a, b]) }).collect::<Vec<_>>(),
                })).collect::<Vec<_>>(),
            })
        }
        "guide" => {
            let mut all: Vec<Option<&Provider>> = providers::ALL.iter().map(Some).collect();
            all.push(None);
            let mut kinds: Vec<Option<ConnectKind>> = ConnectKind::ENTRIES.iter().copied().map(Some).collect();
            kinds.push(None);
            let mut needs = Vec::new();
            for k in &kinds {
                for p in &all {
                    for d in [false, true] {
                        needs.push(json!(setup_guide::needs(*k, *p, d)));
                    }
                }
            }
            let mut trouble = Vec::new();
            for s in SetupStep::ENTRIES {
                for p in &all {
                    for d in [false, true] {
                        trouble.push(Value::Array(
                            setup_guide::trouble(s, *p, d).iter().map(|t| json!([t.problem, t.fix])).collect(),
                        ));
                    }
                }
            }
            json!({ "choosing": setup_guide::CHOOSING, "needs": needs, "trouble": trouble })
        }
        "blind" => {
            let mut refusal: Vec<Value> = providers::ALL
                .iter()
                .map(|p| p.id)
                .chain(["made-up"])
                .map(|i| opt_str_json(blind_work::refusal(Some(i), "The exam").as_deref()))
                .collect();
            refusal.push(opt_str_json(blind_work::refusal(None, "x").as_deref()));
            let pins: [(Option<&str>, Option<&str>, Option<&str>); 5] = [
                (Some("c1"), Some("m1"), Some("anthropic")),
                (Some("c2"), Some("m1"), Some("anthropic")),
                (Some("c1"), Some("m2"), Some("openai")),
                (Some("c1"), Some("m1"), Some("codex")),
                (None, None, None),
            ];
            json!({
                "refusal": refusal,
                "pin": pins.iter().map(|(i, m, p)| opt_str_json(blind_work::pin_refusal("c1", "m1", *i, *m, *p, "Sleep").as_deref())).collect::<Vec<_>>(),
            })
        }
        other => panic!("no op {other:?}"),
    }
}

/// The prices the cost cases are asked at: `DeepSeek`'s table on its host, then Grok's on its.
fn prices_asked(deepseek: &[&str]) -> Vec<&'static Price> {
    let grok = ["grok-4.7", "grok-4.6", "grok-4.5", "grok-4.3", "grok-4.20-0309-"];
    deepseek
        .iter()
        .map(|m| prices::of_connection("compatible", Some("https://api.deepseek.com/v1"), m))
        .chain(grok.iter().map(|m| prices::of_connection("compatible", Some("https://api.x.ai/v1"), m)))
        .map(|p| p.expect("a price on the host"))
        .collect()
}

fn saved_json() -> Value {
    let c = connection;
    let saved = vec![
        c("a", "compatible", Some("https://api.example.com/v1/"), "Mine", ""),
        c("b", "compatible", Some("HTTPS://API.EXAMPLE.COM/v1"), " mine ", "model-a"),
        c("c", "compatible", Some("https://other.example.com/v1"), "Other", ""),
        c("d", "compatible", Some("  "), "Blank", ""),
        c("e", "compatible", None, "None", ""),
        c("f", "anthropic", None, "", "model-a"),
        c("g", "anthropic", Some("https://ignored.example.com"), "", "model-b"),
        c("h", "ollama", Some("http://localhost:11434/v1"), "", ""),
        c("i", "made-up", Some("https://x.example.com"), "", ""),
        c("j", "compatible", Some("https://api.example.com/V1"), "Mine", ""),
        c("k", "compatible", Some("https://api.example.com/v1"), "Second", ""),
    ];
    let with_keys = ["a", "c", "f", "h", "j", "k"];
    let asks: [(&str, Option<&str>); 10] = [
        ("compatible", Some("https://api.example.com/v1")),
        ("compatible", Some("https://API.example.com/v1/")),
        ("compatible", Some("https://api.example.com/V1")),
        ("anthropic", None),
        ("anthropic", Some("https://somewhere.example.com")),
        ("ollama", Some("http://localhost:11434/v1")),
        ("ollama", Some("http://LOCALHOST:11434/v1")),
        ("made-up", Some("https://x.example.com")),
        ("made-up", None),
        ("compatible", None),
    ];
    let news = [
        c("n1", "compatible", Some("https://api.example.com/v1"), "MINE", ""),
        c("n2", "compatible", Some("https://api.example.com/v1"), "Mine", "model-a"),
        c("n3", "anthropic", None, "", "model-b"),
        c("n4", "anthropic", None, "x", "model-a"),
        c("n5", "compatible", Some("https://new.example.com/v1"), "Mine", ""),
    ];
    json!({
        "presets": saved_connections::presets(&saved).iter().map(|c| c.id.clone()).collect::<Vec<_>>(),
        "same": asks.iter().map(|(p, b)| saved.iter().filter(|c| saved_connections::same_service(c, p, *b)).map(|c| c.id.clone()).collect::<Vec<_>>()).collect::<Vec<_>>(),
        "keyFrom": asks.iter().map(|(p, b)| opt_str_json(saved_connections::key_from(&saved, p, *b, |c| with_keys.contains(&c.id.as_str())).map(|c| c.id.as_str()))).collect::<Vec<_>>(),
        "replaced": news.iter().map(|n| opt_str_json(saved_connections::replaced(&saved, n).map(|c| c.id.as_str()))).collect::<Vec<_>>(),
    })
}

// ---- ai-text -----------------------------------------------------------------------------------------------------

fn inline_json(i: &Inline) -> Value {
    match i {
        Inline::Text(t) => json!(["text", t]),
        Inline::Bold(t) => json!(["bold", t]),
        Inline::Italic(t) => json!(["italic", t]),
        Inline::Code(t) => json!(["code", t]),
        Inline::Card(t) => json!(["card", t]),
    }
}

fn inlines_json(xs: &[Inline]) -> Value {
    Value::Array(xs.iter().map(inline_json).collect())
}

fn line_json(l: &CardLine) -> Value {
    json!([l.count, l.name])
}

fn group_json(g: &CardGroup) -> Value {
    json!({ "label": g.label, "lines": g.lines.iter().map(line_json).collect::<Vec<_>>() })
}

fn slot_json(s: Option<&Slot>) -> Value {
    s.map_or(Value::Null, |s| json!([s.name, s.set]))
}

fn chart_json(c: &Chart) -> Value {
    json!({
        "type": c.kind.name(), "title": c.title, "labels": c.labels, "unit": c.unit, "cards": c.cards,
        "series": c.series.iter().map(|s| json!({
            "name": s.name, "values": s.values.iter().map(|v| double_json(*v)).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "max": double_json(c.max()), "min": double_json(c.min()),
    })
}

fn board_json(b: &ChatBoard) -> Value {
    json!({
        "monsters": b.monsters.iter().map(|s| slot_json(s.as_ref())).collect::<Vec<_>>(),
        "emz": b.extra_monsters.iter().map(|s| slot_json(s.as_ref())).collect::<Vec<_>>(),
        "spells": b.spells.iter().map(|s| slot_json(s.as_ref())).collect::<Vec<_>>(),
        "field": slot_json(b.field.as_ref()),
        "hand": b.hand.iter().map(line_json).collect::<Vec<_>>(),
        "gy": b.graveyard.iter().map(line_json).collect::<Vec<_>>(),
        "banished": b.banished.iter().map(line_json).collect::<Vec<_>>(),
    })
}

fn block_json(b: &Block) -> Value {
    let many = |xs: &[Vec<Inline>]| Value::Array(xs.iter().map(|x| inlines_json(x)).collect());
    match b {
        Block::Heading(level, i) => json!({ "heading": level, "inlines": inlines_json(i) }),
        Block::Paragraph(i) => json!({ "paragraph": inlines_json(i) }),
        Block::Bullets(items) => json!({ "bullets": many(items) }),
        Block::Numbered(items, start) => json!({ "numbered": many(items), "start": start }),
        Block::Code(t, lang) => json!({ "code": t, "lang": lang }),
        Block::Quote(i) => json!({ "quote": inlines_json(i) }),
        Block::Table(header, rows, align) => json!({
            "table": many(header),
            "rows": rows.iter().map(|r| many(r)).collect::<Vec<_>>(),
            "align": align.iter().map(|a| match a { Align::Left => "LEFT", Align::Center => "CENTER", Align::Right => "RIGHT" }).collect::<Vec<_>>(),
        }),
        Block::Rule => json!({ "rule": true }),
        Block::Chart(c) => json!({ "chart": chart_json(c) }),
        Block::Cards(lines, groups) => json!({
            "cards": lines.iter().map(line_json).collect::<Vec<_>>(), "groups": groups.iter().map(group_json).collect::<Vec<_>>(),
        }),
        Block::Deck(sections) => json!({ "deck": sections.iter().map(group_json).collect::<Vec<_>>() }),
        Block::Compare(out, into) => json!({ "out": group_json(out), "into": group_json(into) }),
        Block::Line(steps) => json!({
            "line": steps.iter().map(|s| json!([opt_str_json(s.card.as_deref()), inlines_json(&s.action)])).collect::<Vec<_>>(),
        }),
        Block::Board(b) => json!({ "board": board_json(b) }),
        Block::Pending(w) => json!({ "pending": w }),
    }
}

fn blocks_json(xs: &[Block]) -> Value {
    Value::Array(xs.iter().map(block_json).collect())
}

fn float_of(v: &Value) -> f32 {
    let d = double(v);
    let f = d.to_string().parse::<f32>().expect("a float");
    assert!(f64::from(f).to_bits() == d.to_bits(), "{d} is no float");
    f
}

fn floats(v: &Value) -> Vec<f32> {
    v.as_array().expect("floats").iter().map(float_of).collect()
}

/// `ai-text`: markdown, the memo, charts, a table's fit, following the reader and micro caps.
#[allow(clippy::too_many_lines)]
pub fn ai_text(input: &Value) -> Value {
    match text(input, "op") {
        "parse" => blocks_json(&chat_markdown::parse(
            text(input, "text"),
            field(input, "streaming").as_bool().expect("a flag"),
        )),
        "settled" => json!(chat_markdown::settled(text(input, "text"))),
        "words" => {
            let s = text(input, "text");
            json!({
                "cards": chat_markdown::cards(s), "plain": chat_markdown::plain(s),
                "cardLines": chat_markdown::card_lines(s).iter().map(line_json).collect::<Vec<_>>(),
                "groups": chat_markdown::card_groups(s).iter().map(group_json).collect::<Vec<_>>(),
                "deck": chat_markdown::deck(s).as_ref().map_or(Value::Null, block_json),
                "compare": chat_markdown::compare(s).as_ref().map_or(Value::Null, block_json),
                "line": chat_markdown::line(s).as_ref().map_or(Value::Null, block_json),
                "board": chat_markdown::board(s).as_ref().map_or(Value::Null, board_json),
            })
        }
        "memo" => {
            let s = text(input, "text");
            let u = neue_core_units(s);
            let mut memo = MarkdownMemo::new();
            let mut out = Vec::new();
            let mut k = 0usize;
            while k <= u.len() {
                let prefix = String::from_utf16(&u[..k]).expect("a whole prefix");
                out.push(blocks_json(&memo.parse(&prefix, true)));
                k += 5;
                if (1..u.len()).contains(&k) && (0xD800..0xDC00).contains(&u[k - 1]) {
                    k += 1;
                }
            }
            out.push(blocks_json(&memo.parse(s, false)));
            Value::Array(out)
        }
        "inlines" => Value::Array(
            str_list(field(input, "texts")).iter().map(|t| inlines_json(&chat_markdown::inline(t))).collect(),
        ),
        "chart" => match chat_chart::parse(text(input, "text")) {
            Ok(c) => json!({ "ok": chart_json(&c) }),
            Err(Unread::Said(m)) => json!({ "refused": m }),
            Err(Unread::Json) => json!({ "refused": "json" }),
        },
        "chartWords" => {
            let values = [
                0.0,
                42.0,
                4.2,
                0.42,
                0.425,
                0.435,
                -1.005,
                1.0 / 3.0,
                31.0,
                38.1,
                33.76,
                1e21,
                -0.004,
                100.5,
                2.675,
                0.125,
                -0.125,
            ];
            let label: Vec<Vec<String>> =
                ["", "%", "cards"].iter().map(|u| values.iter().map(|v| chat_chart::label(*v, u)).collect()).collect();
            let labels = vec![
                chat_chart::labels(&values, ""),
                chat_chart::labels(&values, "%"),
                chat_chart::labels(&[31.0, 38.1], "%"),
                chat_chart::labels(&[], ""),
            ];
            let fixed: Vec<Vec<String>> =
                (0..=2).map(|p| values.iter().map(|v| chat_chart::fixed(*v, p)).collect()).collect();
            let ticks: Vec<Value> = [0.0, -3.0, 1.0, 7.0, 40.0, 81.0, 100.0, 0.3, 123.0, 9.5]
                .iter()
                .map(|m| doubles_json(&chat_chart::ticks(*m, 4)))
                .collect();
            json!({ "label": label, "labels": labels, "fixed": fixed, "ticks": ticks, "ticks6": doubles_json(&chat_chart::ticks(81.0, 6)) })
        }
        "fit" => {
            let layout = table_fit::fit(
                &floats(field(input, "natural")),
                &floats(field(input, "minimum")),
                float_of(field(input, "available")),
                float_of(field(input, "gap")),
            );
            match layout {
                TableLayout::Widths(w) => {
                    json!({ "widths": w.iter().map(|x| double_json(f64::from(*x))).collect::<Vec<_>>() })
                }
                TableLayout::Stacked => json!({ "stacked": true }),
            }
        }
        "follow" => {
            let mut f = ChatFollow::new(true);
            let mut out = vec![json!(f.following()), json!(f.should_follow(false)), json!(f.should_follow(true))];
            f.reader_scrolled(false);
            out.push(json!(f.following()));
            out.push(json!(f.should_follow(false)));
            f.sent();
            out.push(json!(f.following()));
            f.reader_scrolled(true);
            out.push(json!(f.should_follow(false)));
            out.push(json!(ChatFollow::new(false).following()));
            Value::Array(out)
        }
        "caps" => {
            let texts = str_list(field(input, "texts"));
            let keeps: [&[&str]; 5] = [&["Ai"], &["Ai", "Chessy"], &[], &[" ", ""], &["A", "Ai"]];
            Value::Array(
                keeps
                    .iter()
                    .map(|k| {
                        let keep: Vec<String> = k.iter().map(ToString::to_string).collect();
                        json!(texts.iter().map(|t| micro_caps::of(t, &keep)).collect::<Vec<_>>())
                    })
                    .collect(),
            )
        }
        "upperSpecial" => {
            let mut out = Vec::new();
            for cp in 0..0x11_0000u32 {
                let Some(c) = char::from_u32(cp) else { continue };
                let up = kotlin::uppercase(&c.to_string());
                let simple = char::from_u32(kotlin::uppercase_code_point(cp)).map(String::from).unwrap_or_default();
                if up != simple {
                    out.push(json!([cp, up]));
                }
            }
            Value::Array(out)
        }
        other => panic!("no op {other:?}"),
    }
}

fn neue_core_units(s: &str) -> Vec<u16> {
    s.encode_utf16().collect()
}

// ---- ai-prompt ------------------------------------------------------------------------------------------------------

/// A prompt held by its digest and a short digest of each line, as Kotlin's exporter holds it.
fn prompt_digest(text: &str) -> Value {
    let lines: Vec<String> = text.split('\n').map(|l| hex_text(l)[..12].to_string()).collect();
    json!({ "sha256": hex_text(text), "units": kotlin::length(text), "lines": lines })
}

fn setup_of(v: &Value) -> prompt_builder::Setup {
    let mut s = prompt_builder::Setup::new(
        text(v, "name"),
        text(v, "soul"),
        text(v, "userMemory"),
        text(v, "agentMemory"),
        text(v, "skillsIndex"),
        text(v, "device"),
    );
    s.via_mcp = field(v, "viaMcp").as_bool().expect("a flag");
    s.missing = str_list(field(v, "missing"));
    s.mode = text(v, "mode").to_string();
    s.voice = text(v, "voice").to_string();
    s
}

fn scope_of(v: &Value) -> Option<MemoryScope> {
    if v.is_null() {
        return None;
    }
    let kind = MemoryKind::ENTRIES.into_iter().find(|k| k.name() == text(v, "kind")).expect("a kind");
    Some(MemoryScope { kind, id: text(v, "id").to_string(), name: text(v, "name").to_string() })
}

/// `ai-prompt`: the system prompt of every mode, a helper's, and the block in front of a message.
pub fn ai_prompt(input: &Value) -> Value {
    if input.is_null() {
        return json!({
            "untrustedRule": prompt_digest(prompt_builder::UNTRUSTED_RULE),
            "helperCutShort": prompt_builder::HELPER_CUT_SHORT,
        });
    }
    if let Some(setup) = input.get("setup") {
        return prompt_digest(&prompt_builder::system(&setup_of(setup)));
    }
    if input.get("soul").is_some() {
        return prompt_digest(&prompt_builder::helper(text(input, "name"), text(input, "soul")));
    }
    let scope = scope_of(field(input, "scope"));
    let notes = field(input, "notes").as_str();
    json!(prompt_builder::context(
        &str_list(field(input, "lines")),
        scope.as_ref(),
        notes,
        field(input, "changed").as_bool().expect("a flag"),
    ))
}

// ---- ai-words -------------------------------------------------------------------------------------------------------

fn words_pool(v: &Value) -> CardIndex {
    let cards = v
        .as_array()
        .expect("a pool")
        .iter()
        .map(|c| Card {
            id: CardId(i32::try_from(c[0].as_i64().expect("an id")).expect("an Int")),
            name: c[1].as_str().expect("a name").to_string(),
            type_name: c[2].as_str().expect("a type").to_string(),
            frame_type: c[3].as_str().expect("a frame").to_string(),
            alternate_ids: c[4]
                .as_array()
                .expect("alternates")
                .iter()
                .map(|a| CardId(i32::try_from(a.as_i64().expect("an id")).expect("an Int")))
                .collect(),
            ..Card::default()
        })
        .collect();
    CardIndex::build(cards)
}

fn ids_json(xs: &[CardId]) -> Value {
    Value::Array(xs.iter().map(|c| json!(c.0)).collect())
}

/// `ai-words`: cards as a player writes them, Ai's notification on a phone, and a deck's files of what Ai learned.
pub fn ai_words(input: &Value) -> Value {
    match text(input, "op") {
        "split" => Value::Array(
            str_list(field(input, "raws"))
                .iter()
                .map(|r| {
                    let w = card_words::split(r);
                    json!([w.count, w.text, w.explicit])
                })
                .collect(),
        ),
        "resolve" => {
            let index = words_pool(field(input, "pool"));
            Value::Array(
                str_list(field(input, "raws"))
                    .iter()
                    .map(|r| match card_words::resolve(r, &index) {
                        Resolved::Found { card, count, guessed, explicit } => {
                            json!({ "found": card.id.0, "count": count, "guessed": guessed, "explicit": explicit })
                        }
                        Resolved::Unknown { text, suggestions } => {
                            json!({ "unknown": text, "suggestions": suggestions })
                        }
                    })
                    .collect(),
            )
        }
        "deckList" => {
            let index = words_pool(field(input, "pool"));
            let (deck, problems) = card_words::deck_list(text(input, "text"), &index);
            json!({ "main": ids_json(&deck.main), "extra": ids_json(&deck.extra), "side": ids_json(&deck.side), "problems": problems })
        }
        "notice" => {
            let doings = [
                None,
                Some(String::new()),
                Some("  ".to_string()),
                Some("Reading the deck".to_string()),
                Some("\u{3000}padded\u{3000}".to_string()),
                Some("w".repeat(200)),
                Some("\u{e9}".repeat(130)),
            ];
            let firsts = [
                None,
                Some(String::new()),
                Some(" \n ".to_string()),
                Some("The answer is here.".to_string()),
                Some("  padded first line  ".to_string()),
                Some("f".repeat(170)),
            ];
            let problems =
                [None, Some(String::new()), Some("  The connection dropped.  ".to_string()), Some("p".repeat(170))];
            let mut working = Vec::new();
            for n in ["Helper", "", "A {b}"] {
                for d in &doings {
                    let (t, w) = work_notice::working(n, d.as_deref());
                    working.push(json!([t, w]));
                }
            }
            let mut answered = Vec::new();
            for f in &firsts {
                for p in &problems {
                    let (t, w) = work_notice::answered("Helper", f.as_deref(), p.as_deref());
                    answered.push(json!([t, w]));
                }
            }
            json!({ "working": working, "answered": answered })
        }
        "learning" => {
            let id = text(input, "id");
            let exams = str_list(field(input, "exams"));
            json!({
                "paths": deck_learning::paths(id, &exams),
                "pathsAlone": deck_learning::paths(id, &[]),
                "folders": deck_learning::folders(id),
                "playbookWords": deck_learning::playbook_words(id),
                "outside": deck_learning::outside(id),
                "carried": deck_learning::carried(id, &format!("copy-of-{id}")).iter().map(|(a, b)| json!([a, b])).collect::<Vec<_>>(),
                "sitting": exams.iter().map(|e| deck_learning::sitting(id, e)).collect::<Vec<_>>(),
            })
        }
        "forgotten" => json!(deck_learning::FORGOTTEN),
        other => panic!("no op {other:?}"),
    }
}
