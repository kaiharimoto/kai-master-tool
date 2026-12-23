//! R7.6a's studies, in the shapes `ParityWorldStudy.kt` wrote Kotlin's answers: `world-hands`, `world-decks`,
//! `world-games`, `world-goldfish`, `world-forms`, `world-terminal`, `world-api` and `world-table`, all asked of the
//! made-up library of [`crate::world_library`].

use neue_core::json::{self, Element, Object};
use neue_core::kotlin;
use neue_core::world::desk::world_address::WorldAddress;
use neue_core::world::goals::{self, Clause, Goal};
use neue_core::world::instrument_form::{self, FormField, InstrumentForm};
use neue_core::world::instruments;
use neue_core::world::terminal_command::{self, Completion, TerminalCommand, TerminalHistory};
use neue_core::world::world_api::{Limits, Shown, Unanswered, WorldApi};
use neue_parity::{near, sha256_hex};
use serde_json::{Value, json};

use crate::input::{field, text};
use crate::world_desk::{address, int, many, name, or_null, real, steps, words};
use crate::world_library::library;
use crate::world_pages::NEAR;

/// The names Kotlin's own words quote: what holds one is said by its digest and length.
const REAL: [&str; 8] = [
    "Ash Blossom",
    "Ash line",
    "Snake-Eye",
    "Called by the Grave",
    "Droll",
    "Light and Darkness",
    "Infinite Impermanence",
    "Tenpai",
];

fn masked(t: String) -> String {
    if REAL.iter().any(|n| t.contains(n)) {
        return format!("sha {} {}", sha256_hex(t.as_bytes()), kotlin::length(&t));
    }
    t
}

fn args(t: &str) -> Object {
    match json::parse(t) {
        Ok(Element::Object(o)) => o,
        _ => panic!("arguments are an object: {t}"),
    }
}

/// The answer with what is held near taken out, and put in `beside`.
fn held(e: &Element, beside: &mut Vec<Value>) -> Element {
    match e {
        Element::Object(o) => {
            let mut out = Object::default();
            for (k, v) in o.entries() {
                let number = v.content().filter(|_| ["bo3", "low", "high", "point"].contains(&k));
                let kept = match number.and_then(kotlin::to_double_or_null) {
                    Some(x) => {
                        beside.push(near(x, NEAR));
                        Element::string("near")
                    }
                    None => held(v, beside),
                };
                out.put(k, kept);
            }
            Element::Object(out)
        }
        Element::Array(items) => Element::Array(items.iter().map(|e| held(e, beside)).collect()),
        other => other.clone(),
    }
}

/// How long a goldfish took is the machine's: the exporter cuts it too.
fn timeless(line: &str) -> String {
    let taken = line.strip_suffix(" ms").and_then(|l| l.rsplit_once("; "));
    match taken {
        Some((before, ms)) if !ms.is_empty() && ms.bytes().all(|b| b.is_ascii_digit()) => {
            format!("{before}; a while")
        }
        _ => line.to_string(),
    }
}

/// `world-hands`, `world-decks`, `world-games` and `world-goldfish`: an instrument's lines, boards, answer and claims.
pub fn world_instrument(input: &Value) -> Value {
    let named = text(input, "name");
    let host = library();
    let r = match instruments::run(named, &args(text(input, "args")), &*host) {
        Ok(r) => r,
        Err(why) => return json!(format!("refused: {}", masked(why))),
    };
    let mut beside = Vec::new();
    let answer = if named.starts_with("matchup") { held(&r.answer, &mut beside) } else { r.answer.clone() };
    let mut said: Vec<String> = r.lines.iter().map(|l| masked(timeless(l))).collect();
    for b in &r.boards {
        let id = or_null(b.id.as_ref());
        said.extend([format!("{id} {} {}", name(&b.kind), b.title), masked(b.payload.clone()), b.note.clone()]);
    }
    said.push(masked(json::to_text(&answer)));
    said.extend(instruments::claims(&answer, 24));
    if beside.is_empty() { json!(said) } else { json!({ "said": said, "near": beside }) }
}

fn field_text(f: &FormField) -> String {
    format!(
        "FormField(name={}, label={}, kind={}, hint={}, default={}, min={}, max={}, options={})",
        f.name,
        f.label,
        name(&f.kind),
        f.hint,
        f.default,
        f.min,
        f.max,
        many(f.options)
    )
}

fn clause_text(c: &Clause) -> String {
    format!("Clause(word={}, min={}, max={})", c.word, c.min, c.max)
}

fn goal_text(g: &Goal) -> String {
    let any = many(g.any.iter().map(|all| many(all.iter().map(clause_text))));
    format!("Goal(text={}, any={any}) {}", g.text, many(g.words()))
}

fn filled(f: &InstrumentForm, values: &[(String, String)]) -> String {
    match f.args(values) {
        Ok(o) => json::to_text(&Element::Object(o)),
        Err(why) => masked(format!("refused: {why}")),
    }
}

/// `world-forms`.
pub fn world_forms(input: &Value) -> Value {
    let form = || instrument_form::of(text(input, "name")).expect("a form");
    let value = |k: &str, v: &str| (k.to_string(), v.to_string());
    match text(input, "op") {
        "form" => match instrument_form::of(text(input, "name")) {
            None => json!("null"),
            Some(f) => {
                let fields = f.fields.iter().map(|f| masked(field_text(f)));
                std::iter::once(f.question.to_string()).chain(fields).collect()
            }
        },
        "declared" => {
            instruments::SPECS.iter().map(|s| format!("{} {}", s.name, many(instrument_form::declared(s)))).collect()
        }
        "typed" => {
            let (f, typed) = (form(), words(input, "words"));
            f.fields.iter().flat_map(|x| typed.iter().map(|t| filled(f, &[value(x.name, t)]))).collect()
        }
        "whole" => {
            let values: Vec<(String, String)> = steps(input, "values").iter().map(|w| value(w[0], w[1])).collect();
            json!(filled(form(), &values))
        }
        "words" => {
            let read = |t: &str| match goals::parse(t) {
                Ok(g) => goal_text(&g),
                Err(why) => masked(format!("refused: {why}")),
            };
            words(input, "texts").iter().flat_map(|t| [goals::words(t), read(t)]).collect()
        }
        "split" => words(input, "texts").iter().map(|t| many(instruments::split_list(t))).collect(),
        "claims" => {
            let e = json::parse(text(input, "text")).expect("JSON");
            let few = instruments::claims(&e, 3);
            instruments::claims(&e, 24).into_iter().chain(["|".to_string()]).chain(few).collect()
        }
        "percent" => {
            words(input, "of").iter().flat_map(|x| [instruments::pct(real(x)), instruments::points(real(x))]).collect()
        }
        other => panic!("no such question {other}"),
    }
}

fn command_text(c: &TerminalCommand) -> String {
    match c {
        TerminalCommand::Run(p) => format!("Run(path={p})"),
        TerminalCommand::Js(code) => format!("Js(code={code})"),
        TerminalCommand::Py(code) => format!("Py(code={code})"),
        TerminalCommand::Tool(name, args) => {
            format!("Tool(name={name}, args={})", json::to_text(&Element::Object(args.clone())))
        }
        TerminalCommand::Open(WorldAddress::Unknown(..)) => panic!("opened no page"),
        TerminalCommand::Open(a) => format!("Open(address={})", address(a)),
        TerminalCommand::Ls(p) => format!("Ls(path={})", or_null(p.as_ref())),
        TerminalCommand::Cat(p) => format!("Cat(path={p})"),
        TerminalCommand::Clear => "Clear".to_string(),
        TerminalCommand::Help => "Help".to_string(),
        TerminalCommand::Blank => "Blank".to_string(),
        TerminalCommand::Wrong(why) => format!("Wrong(why={why})"),
    }
}

fn completion_text(c: &Completion) -> String {
    format!("Completion(line={}, choices={})", c.line, many(&c.choices))
}

/// `world-terminal`.
pub fn world_terminal(input: &Value) -> Value {
    let owned = |key: &str| words(input, key).iter().map(ToString::to_string).collect::<Vec<String>>();
    let all: Vec<String> = instruments::names().iter().map(ToString::to_string).collect();
    let tab = |files: &[String], own: &[String]| -> Value {
        let one = |t: &&str| completion_text(&terminal_command::complete(t, files, own));
        words(input, "typed").iter().map(one).collect()
    };
    match text(input, "op") {
        "lines" => words(input, "lines").iter().map(|l| masked(command_text(&terminal_command::parse(l)))).collect(),
        "help" => terminal_command::HELP.iter().map(|(a, b)| format!("({a}, {b})")).collect(),
        "complete" => tab(&owned("files"), &all),
        "complete-own" => tab(&[], &owned("own")),
        "history" => {
            let start: Vec<String> = (0..int(text(input, "start"))).map(|i| format!("old {i}")).collect();
            let mut h = TerminalHistory::new(&start);
            let mut step = |s: &Vec<&str>| match s[0] {
                "push" => {
                    h.push(s[1]);
                    format!("{} {}", h.all().len(), or_null(h.all().last()))
                }
                "up" => or_null(h.up()),
                _ => or_null(h.down()),
            };
            let mut said: Vec<String> = steps(input, "steps").iter().map(&mut step).collect();
            said.extend(h.all().iter().take(3).cloned());
            json!(said)
        }
        other => panic!("no such question {other}"),
    }
}

fn shown_text(b: &Shown) -> String {
    format!(
        "Shown(id={}, title={}, kind={}, payload={}, note={})",
        or_null(b.id.as_ref()),
        b.title,
        name(&b.kind),
        b.payload,
        b.note
    )
}

fn called(api: &mut WorldApi<'_>, name: &str, args_text: &str) -> String {
    masked(match api.call(name, &args(args_text)) {
        Ok(e) => json::to_text(&e),
        Err(Unanswered::Said(why)) => format!("refused: {why}"),
        Err(Unanswered::Thrown(_)) => "threw".to_string(),
    })
}

/// `world-api` and `world-table`.
pub fn world_api(input: &Value) -> Value {
    let host = library();
    let unseeded = || panic!("a table asked for with no seed");
    let mut printed: Vec<String> = Vec::new();
    match text(input, "op") {
        "call" => {
            let mut api = WorldApi::new(&*host, Limits::default(), |_| {}, unseeded);
            json!(called(&mut api, text(input, "name"), text(input, "args")))
        }
        "calls" => {
            let most: Vec<i32> = words(input, "limits").iter().map(|n| int(n)).collect();
            let count = |n: i32| usize::try_from(n).expect("a count");
            let limits = Limits { shows: count(most[0]), duels: count(most[1]), search: most[2] };
            let mut api = WorldApi::new(&*host, limits, |l| printed.push(masked(l.to_string())), unseeded);
            let calls = steps(input, "calls");
            let mut said: Vec<String> = calls.iter().map(|c| called(&mut api, c[0], c[1])).collect();
            let shown: Vec<String> = api.shown.iter().map(|b| masked(shown_text(b))).collect();
            drop(api);
            said.append(&mut printed);
            said.extend(shown);
            json!(said)
        }
        "python" => {
            let api = WorldApi::new(&*host, Limits::default(), |_| {}, unseeded);
            let most = words(input, "most");
            most.iter().map(|n| api.python_data(usize::try_from(int(n)).expect("a count"))).collect()
        }
        other => panic!("no such question {other} of {}", field(input, "op")),
    }
}
