//! `ai-code`, in the shapes `ParityAiCode.kt` wrote Kotlin's answers.

use crate::sums as sha256;
use neue_core::ai::code::admission::{self, Admission, Gate, Ran};
use neue_core::ai::code::code_critic::{self, Verdict};
use neue_core::ai::code::code_package::{self, CodeManifest, CodePackage};
use neue_core::ai::code::code_reading::{self, CodeReading};
use neue_core::ai::code::mutants::{self, Mutant};
use neue_core::ai::code::{agent_recipe, code_tools, package_harness, prior_package};
use neue_core::ai::crew::agent_role;
use neue_core::ai::tool_spec::{ToolGroup, schema_text};
use neue_core::duel::effects::goldfish::goldfish_result;
use neue_core::duel::search::worlds::Prior;
use neue_core::json::{self, Element};
use neue_core::kotlinx::Map;
use neue_parity::double_bits;
use serde_json::{Value, json};

use crate::learn::{asked, digested, field, flag, int_of, items, list, long_of, maybe, text, texts};
use crate::learn_proposals::{from_text, plain_text};

fn data(of: Option<&str>) -> Option<Element> {
    of.map(|t| json::parse(t).unwrap_or_else(|_| panic!("no JSON: {t}")))
}

fn gate_of(g: &Gate) -> Value {
    json!([g.name, g.ok, g.words])
}

pub fn ai_code(input: &Value) -> Value {
    asked(input, answer)
}

fn answer(input: &Value) -> Value {
    match text(input, "op") {
        "names" => texts(input, "of").iter().map(|n| json!(code_package::valid_name(n))).collect(),
        "package" => {
            json!(
                code_package::read(maybe(input, "text"))
                    .map(|p| json!([plain_text(&p), code_package::write(&p).expect("it writes")]))
            )
        }
        "manifest" => json!(code_package::read_manifest(maybe(input, "text")).map(|m: CodeManifest| {
            let used: serde_json::Map<String, Value> = m.in_use.0.iter().map(|(k, v)| (k.clone(), json!(v))).collect();
            json!([used, code_package::write_manifest(&m)])
        })),
        "refusal" => {
            let held = list(input, "exists");
            let exists = |at: &str| held.iter().any(|v| at == code_package::version("a deck", "opener", int_of(v)));
            let one = |v: &Value| code_package::refusal(&from_text::<CodePackage>(v), exists, text(input, "deck"));
            list(input, "of").iter().map(|v| json!(one(v))).collect()
        }
        "places" => {
            let one = |d: &String| {
                json!([
                    code_package::dir(d),
                    code_package::version(d, "opener", 2).replace('@', " at "),
                    code_package::manifest(d),
                    code_reading::dir(d),
                    code_reading::path(d, "opener"),
                    code_tools::admitted_path(d)
                ])
            };
            texts(input, "of").iter().map(one).collect()
        }
        "admitted" => {
            let r = code_tools::read_admitted(maybe(input, "text"));
            let files = texts(input, "files");
            let here = |f: &String| code_tools::admitted_here(&r, f).map(plain_text);
            json!([
                r.0.iter().map(|(k, _)| k).collect::<Vec<_>>(),
                code_tools::write_admitted(&r).expect("it writes"),
                files.iter().map(|f| code_tools::hash(f)).collect::<Vec<_>>(),
                files.iter().map(here).collect::<Vec<_>>()
            ])
        }
        "nothing" => {
            let kinds = list(input, "kinds");
            let one = |v: &Value| {
                let a: Admission = from_text(v);
                kinds.iter().map(|kind| json!(admission::on_nothing(&a, kind.as_str()))).collect::<Value>()
            };
            list(input, "of").iter().map(one).collect()
        }
        "vouches" => list(input, "of").iter().map(|v| json!(admission::vouches(&from_text::<Admission>(v)))).collect(),
        "vouches here" => {
            let files = texts(input, "files");
            let one = |v: &Value| {
                let r = Map(files.iter().take(2).map(|f| (code_tools::hash(f), from_text(v))).collect());
                files.iter().map(|f| json!(code_tools::vouches_here(&r, f))).collect::<Value>()
            };
            list(input, "of").iter().map(one).collect()
        }
        "passed" => {
            let one = |v: &Value| {
                let a: Admission = from_text(v);
                json!([Admission::passed(&a), a.same_model(), a.same_model_words()])
            };
            list(input, "of").iter().map(one).collect()
        }
        "fixed" => fixed(),
        op => judged(op, input),
    }
}

fn fixed() -> Value {
    json!([
        code_package::KINDS,
        code_package::FOLDER,
        admission::SAME_MODEL,
        admission::EXAMPLE,
        admission::ALONE,
        admission::REFERENCES,
        admission::MUTANTS_DESK,
        admission::MUTANTS_PHONE,
        admission::BUDGET_DESK_MS,
        admission::BUDGET_PHONE_MS,
        code_critic::TOOL,
        code_critic::GATE,
        code_critic::MAX,
        package_harness::SEED,
        agent_recipe::PREFIX,
        agent_recipe::MOST_STEPS,
        agent_recipe::ALLOW,
        agent_role::TALK,
        prior_package::MOST,
        mutants::COMPARISON,
        mutants::BOUND,
        mutants::LOGIC,
        mutants::CONSTANT,
        mutants::BRANCH,
        mutants::RETURN,
        goldfish_result::EXAMPLE,
        goldfish_result::MOST_CONDITIONS
    ])
}

fn judged(op: &str, input: &Value) -> Value {
    match op {
        "mutants" => {
            let src = text(input, "src");
            let one = |m: &Mutant| json!([m.kind, m.at, m.code, m.words]);
            let most = usize::try_from(long_of(field(input, "most"))).expect("a count");
            json!([
                mutants::all(src).iter().map(one).collect::<Vec<_>>(),
                mutants::pick(src, most).into_iter().map(|m| m.code).collect::<Vec<_>>()
            ])
        }
        "harness" => {
            let tests = text(input, "tests");
            let one = |v: &Value| {
                let (main, args) = (v[0].as_str().expect("main"), v[1].as_str().expect("arguments"));
                let run = package_harness::run(main, args, package_harness::SEED);
                let tail = run.rsplit("(function").next().expect("a call");
                json!([
                    digested(&run),
                    tail,
                    digested(&package_harness::tests(main, tests, package_harness::SEED)),
                    digested(&package_harness::tests(main, args, 7)),
                    package_harness::is_json(args)
                ])
            };
            list(input, "of").iter().map(one).collect()
        }
        "admit" => admit(input),
        "cases" => {
            let one = |v: &Value| admission::cases(&Ran { data: data(v.as_str()), ..Ran::default() });
            list(input, "of").iter().map(|v| json!(one(v))).collect()
        }
        "assertions" => texts(input, "of").iter().map(|t| json!(admission::assertions(t))).collect(),
        "decodes" => {
            let one = |v: &Value| admission::decodes(v[0].as_str().expect("a kind"), data(v[1].as_str()).as_ref());
            list(input, "of").iter().map(|v| json!(one(v))).collect()
        }
        "target" => {
            let one = |v: &Value| {
                let all = data(v.as_str());
                goldfish_result::target("t1", text(input, "name"), "d1", all.as_ref(), "ai", 5)
                    .map_or_else(|why| why, |t| goldfish_result::encode_target(&t).expect("it writes"))
            };
            list(input, "of").iter().map(|v| json!(one(v))).collect()
        }
        "recipe" => list(input, "of").iter().map(|v| recipe(data(v.as_str()).as_ref())).collect(),
        "prior" => {
            let cards = field(input, "cards");
            let card = |n: &str| cards.get(n).map(int_of);
            let one = |v: &Value| match prior_package::read(data(v.as_str()).as_ref(), flag(input, "admitted"), card) {
                Ok(Prior::Interaction(chance)) => {
                    chance.iter().map(|(c, p)| json!([c, double_bits(*p)])).collect::<Value>()
                }
                Ok(other) => panic!("no interaction: {other:?}"),
                Err(why) => json!(why),
            };
            list(input, "of").iter().map(one).collect()
        }
        "reading" => {
            let p: CodePackage = from_text(field(input, "package"));
            let one = |v: &Value| {
                let of = data(v.as_str()).expect("an answer");
                let of = of.as_object().expect("an object");
                code_reading::of(&p, text(input, "code"), of, 12)
                    .map(|r: CodeReading| json!([code_reading::write(&r), r.counts(), r.words()]))
            };
            list(input, "of").iter().map(|v| json!(one(v))).collect()
        }
        "readings" => {
            let one =
                |v: &Value| code_reading::read(v.as_str()).map(|r| json!([plain_text(&r), code_reading::write(&r)]));
            list(input, "of").iter().map(|v| json!(one(v))).collect()
        }
        op => critic(op, input),
    }
}

/// The gates, with each script's outcome said in the exporter's order and the time as it ticks.
fn admit(input: &Value) -> Value {
    let p: CodePackage = from_text(field(input, "package"));
    let runs: Vec<Ran> = list(input, "runs")
        .iter()
        .map(|r| Ran {
            data: data(r[0].as_str()),
            err: r[1].as_str().expect("an error").to_string(),
            timed_out: r[2].as_bool().expect("whether it was late"),
        })
        .collect();
    let ticks: Vec<i64> = list(input, "ticks").iter().map(long_of).collect();
    let mut scripts: Vec<String> = Vec::new();
    let mut tick = 0;
    let out = admission::admit(
        &p,
        |script| {
            let r = runs[scripts.len().min(runs.len() - 1)].clone();
            scripts.push(sha256::hex_text(script)[..12].to_string());
            r
        },
        flag(input, "phone"),
        long_of(field(input, "now")),
        || {
            tick += 1;
            ticks[(tick - 1).min(ticks.len() - 1)]
        },
    );
    json!([plain_text(&out), scripts.len(), scripts, tick])
}

fn recipe(answer: Option<&Element>) -> Value {
    match agent_recipe::read(answer) {
        Err(why) => json!(why),
        Ok(r) => {
            let role = r.role("scout2", "Finds openers");
            json!([
                r.instructions,
                r.tools,
                r.packages,
                r.steps,
                role.name,
                role.summary,
                digested(&role.instructions),
                role.tools,
                role.effort,
                role.steps,
                role.most_steps,
                role.spawns,
                role.looks_only,
                role.packages
            ])
        }
    }
}

fn critic(op: &str, input: &Value) -> Value {
    match op {
        "critic" => {
            let s = code_critic::spec();
            assert_eq!(s.group, ToolGroup::Meta);
            let schema: Value = serde_json::from_str(&schema_text(&s.schema)).expect("a schema");
            json!([
                digested(code_critic::SYSTEM),
                {
                    "name": s.name,
                    "description": s.description,
                    "schema": schema,
                    "group": "META",
                    "destructive": s.destructive,
                    "phase": s.phase,
                    "readOnly": s.read_only
                }
            ])
        }
        "brief" => {
            let p: CodePackage = from_text(field(input, "package"));
            list(input, "of").iter().map(|v| json!(code_critic::brief(&p, &from_text(v)))).collect()
        }
        "verdict" => {
            let one = |v: &Value| code_critic::read(data(v.as_str()).as_ref().and_then(Element::as_object));
            list(input, "of").iter().map(|v| gate_of(&one(v))).collect()
        }
        "closed" => gate_of(&code_critic::closed(text(input, "why"))),
        "judged" => {
            let gate = Gate {
                name: code_critic::GATE.to_string(),
                ok: flag(input, "ok"),
                words: text(input, "words").to_string(),
            };
            let verdict = Verdict { gate: gate.clone(), model: text(input, "model").to_string() };
            let one = |v: &Value| {
                let a: Admission = from_text(v);
                let judged = code_critic::judged(&a, &verdict, text(input, "author"));
                json!([plain_text(&code_critic::with_verdict(&a, &gate)), plain_text(&judged)])
            };
            items(field(input, "of")).iter().map(one).collect()
        }
        "long" => list(input, "of").iter().map(|v| json!(code_critic::too_long(&from_text(v)))).collect(),
        op => panic!("no op {op}"),
    }
}
