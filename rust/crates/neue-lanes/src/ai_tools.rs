//! R6.1b's lanes, the rest of Ai's harness, in the shapes `ParityAi*.kt` wrote Kotlin's answers: `ai-catalogue` and
//! `ai-settings`.

use neue_core::ai::ai_settings;
use neue_core::ai::code::code_tools;
use neue_core::ai::tool_spec::{self, ToolGroup, ToolSpec};
use neue_core::ai::{
    ai_tools, brain_tools, claude_tools, course_tools, crew_tools, fx_tools, learn_tools, mapper_tools, schedule_tools,
    seminar_tools, shootout_tools, train_tools, usage_tools,
};
use neue_core::duel::mapper::board_query::{BoardFilter, BoardPreset};
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::json::{self, Element, Object};
use neue_core::kotlin;
use neue_core::kotlinx::{self, Config};
use neue_core::stored::generated::NeuePreferences;
use neue_core::sync::sha256::hex_text;
use neue_parity::double_bits;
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
        weights: vec![("bodies".to_string(), 2.0)],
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
                "weights": p.weights.iter().map(|(h, x)| json!([h, double_json(*x)])).collect::<Vec<_>>(),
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
