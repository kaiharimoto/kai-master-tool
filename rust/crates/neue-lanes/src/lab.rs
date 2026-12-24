//! R6.4b's `harness-lab`, in the shape `ParityAiLab.kt` wrote Kotlin's answers.

use neue_core::ai::chat::{ChatTurn, Usage};
use neue_core::ai::lab::guide_measures::{self, Deck, GuideMeasures};
use neue_core::ai::lab::harness_variant::{self, HarnessVariant};
use neue_core::ai::lab::lab_briefs;
use neue_core::ai::lab::lab_budget::{self, Day};
use neue_core::ai::lab::lab_desk::{self, Command};
use neue_core::ai::lab::lab_judge::{self, Judged, OperatorVerdict, Pick};
use neue_core::ai::lab::lab_log::{self, LabEvent, LabKept, VariantDecision};
use neue_core::ai::lab::lab_reading::{self, ByPair, JudgeInput, Reading, Said};
use neue_core::ai::lab::lab_snapshot::{LabSnapshot, SkillCopy};
use neue_core::ai::lab::lab_trial::{self, LabPaths, RunRecord, TrialPlan};
use neue_core::ai::lab::{lab_facts, lab_history, lab_pick_page, lab_prompt, lab_start, lab_tools, lab_wire};
use neue_core::ai::report::book::guide_book::{self, GuideBook};
use neue_core::ai::tool_spec::{ToolGroup, ToolSpec, schema_text};
use neue_core::ai::tune_intensity::TuneIntensity;
use neue_core::json::{self, Element, Object};
use neue_core::kotlin;
use neue_core::kotlinx::{self, Config, Typed};
use neue_core::stored::generated::LabPrefs;
use neue_core::sync::sha256::hex_text;
use neue_parity::{Within, double_bits, near};
use serde_json::{Value, json};

use crate::course::{double, field, flag, int, list, long, maybe, text, word, words};

/// How Kotlin's exporter writes a document into an input, its defaults left out.
const SMALL: Config = Config::DEFAULT;

/// A text by its digest and its length.
fn held(t: &str) -> String {
    format!("{} {}", hex_text(t), kotlin::length(t))
}

/// A text as it is, or by its digest when it is long.
fn short(t: &str) -> String {
    if kotlin::length(t) <= 700 { t.to_string() } else { held(t) }
}

/// How far a chance may be from Kotlin's: R4's tolerance.
const NEAR: Within = Within { relative: 1e-9, absolute: 1e-12 };

fn num(x: Option<f64>) -> Value {
    x.map_or(Value::Null, double_bits)
}

fn tried(made: Result<Value, String>) -> Value {
    made.unwrap_or_else(|why| json!({ "throws": why }))
}

/// A document handed in as Kotlin wrote it.
fn given<T: Typed>(text: &str, config: &Config) -> T {
    kotlinx::decode(text, config).expect("a document the exporter wrote")
}

fn written<T: Typed>(one: &T, config: &Config) -> Value {
    json!(kotlinx::encode(one, config).expect("a document is written"))
}

/// A lab document read and written again as the app keeps it; none when it does not read.
fn kept<T: Typed>(t: &str) -> Value {
    kotlinx::decode::<T>(t, &LabPaths::JSON).map_or(Value::Null, |x| written(&x, &LabPaths::JSON))
}

fn variant(input: &Value) -> HarnessVariant {
    harness_variant::read(text(input, "variant")).expect("a variant the exporter wrote")
}

fn skills(input: &Value) -> Vec<SkillCopy> {
    list(input, "skills")
        .iter()
        .map(|s| SkillCopy { name: word(&s[0]), description: word(&s[1]), body: word(&s[2]), built_in: false })
        .collect()
}

fn spec(name: &str) -> ToolSpec {
    ToolSpec::new(name, &format!("What {name} does."), Object::default(), ToolGroup::Look)
}

fn arms(input: &Value, key: &str) -> Vec<(i32, String)> {
    list(input, key).iter().map(|p| (number(&p[0]), word(&p[1]))).collect()
}

fn number(v: &Value) -> i32 {
    v.as_i64().and_then(|n| i32::try_from(n).ok()).expect("a whole number")
}

fn by_pair(input: &Value, key: &str) -> ByPair {
    list(input, key).iter().map(|p| (number(&p[0]), (word(&p[1]), word(&p[2])))).collect()
}

/// A book of the chapters named, a written one with a section.
fn outline(input: &Value) -> GuideBook {
    let section = json!([{ "title": "s" }]);
    let chapters: Vec<Value> = list(input, "book")
        .iter()
        .map(|c| json!({ "title": c[0], "sections": if c[1] == true { section.clone() } else { json!([]) } }))
        .collect();
    guide_book::read(Some(&json!({ "title": "Lanterns", "chapters": chapters }).to_string())).expect("a book")
}

fn size(input: &Value, key: &str) -> usize {
    usize::try_from(int(input, key)).expect("a count")
}

fn command(c: Command) -> Value {
    match c {
        Command::Status => json!(["status"]),
        Command::Variants => json!(["variants"]),
        Command::WriteVariant(t) => json!(["write", t]),
        Command::Trials => json!(["trials"]),
        Command::Make(plan) => json!(["make", written(&*plan, &LabPaths::JSON)]),
        Command::Start(t) => json!(["start", t]),
        Command::Stop => json!(["stop"]),
        Command::Results { trial, unblind, offset } => {
            json!(["results", trial, unblind.to_string(), offset.to_string()])
        }
        Command::JudgeNext { trial, offset } => json!(["next", trial, offset.to_string()]),
        Command::Judge { trial, pair, ask, teaches, reads, why } => {
            json!(["judge", trial, pair.to_string(), ask.to_string(), teaches, reads, why])
        }
        Command::Decide { trial, variant, decision, evidence } => {
            json!(["decide", trial, variant, decision, evidence])
        }
    }
}

/// `harness-lab`: Ai's own harness tried against itself.
pub fn harness_lab(input: &Value) -> Value {
    let op = text(input, "op");
    if op == "desk-reads" {
        return json!(lab_desk::reads(maybe(input, "for")));
    }
    arm(op, input)
        .or_else(|| spending(op, input))
        .or_else(|| trial(op, input))
        .or_else(|| reading(op, input))
        .or_else(|| judging(op, input))
        .or_else(|| log(op, input))
        .or_else(|| asking(op, input))
        .unwrap_or_else(|| panic!("no such question: {op}"))
}

/// An arm as data, and what it changes.
fn arm(op: &str, input: &Value) -> Option<Value> {
    Some(match op {
        "variant" => {
            let v = variant(input);
            json!({
                "written": harness_variant::write(&v).expect("a variant is written"),
                "baseline": v.is_baseline(),
                "problems": harness_variant::problems(&v, &words(input, "sections"), &words(input, "skills"), &words(input, "shipped")),
            })
        }
        "apply" => tried(lab_prompt::apply(&variant(input), text(input, "prompt"), &skills(input)).map(|p| json!(p))),
        "skills" => tried(
            lab_prompt::skills(&variant(input), &skills(input))
                .map(|all| json!(all.iter().map(|s| json!([s.name, s.description, s.body])).collect::<Vec<_>>())),
        ),
        "tools" => {
            let known = words(input, "known");
            let shipped: Vec<ToolSpec> = words(input, "shipped").iter().map(|n| spec(n)).collect();
            let offered =
                lab_tools::offered(&shipped, &variant(input), &|n| known.iter().any(|k| k == n).then(|| spec(n)));
            json!(offered.iter().map(|t| json!([t.name, t.description])).collect::<Vec<_>>())
        }
        "pieces" => {
            let p = text(input, "prompt");
            let pieces: Vec<Value> = lab_prompt::pieces(p).iter().map(|p| json!([p.heading, p.text])).collect();
            json!({ "pieces": pieces, "sections": lab_prompt::sections(p) })
        }
        "demoted" => json!(lab_prompt::demoted(text(input, "body"))),
        "variant-file" => harness_variant::read(text(input, "text"))
            .map_or(Value::Null, |v| json!(harness_variant::write(&v).expect("a variant is written"))),
        "variant-long" => {
            let t = "{\"id\":\"x\"}".to_string();
            let t = t.clone() + &" ".repeat(size(input, "length") - t.len());
            json!(harness_variant::read(&t).map_or_else(|why| why.what, |v| v.id))
        }
        "clear" | "left" => {
            let turns: Vec<ChatTurn> = given(text(input, "turns"), &SMALL);
            let now = if op == "clear" {
                lab_history::clear_written(&turns, size(input, "after"))
            } else {
                lab_history::steps_left(&turns, int(input, "left"))
            };
            written(&now, &SMALL)
        }
        "wire" => json!(lab_wire::sends_effort(maybe(input, "url"), maybe(input, "effort"))),
        _ => return None,
    })
}

/// What a run may spend.
fn spending(op: &str, input: &Value) -> Option<Value> {
    let prefs = || given::<LabPrefs>(text(input, "prefs"), &LabPaths::JSON);
    let usage = || given::<Usage>(text(input, "usage"), &SMALL);
    let cents = || Some(field(input, "cents")).filter(|c| !c.is_null()).map(|_| double(input, "cents"));
    let day = || given::<Day>(text(input, "day"), &SMALL);
    Some(match op {
        "start" => json!(lab_budget::start_refusal(&prefs(), &day())),
        "stop" => json!(lab_budget::stop_refusal(&prefs(), &usage(), cents())),
        "spend" => {
            let today = text(input, "today");
            json!({
                "add": written(&lab_budget::add(&day(), today, &usage(), cents()), &LabPaths::JSON),
                "on": written(&lab_budget::on(&day(), today), &LabPaths::JSON),
                "tokens": lab_budget::tokens(&usage()),
            })
        }
        "day-file" => kept::<Day>(text(input, "text")),
        _ => return None,
    })
}

/// The trial, its runs and what they measured, as they are kept.
fn trial(op: &str, input: &Value) -> Option<Value> {
    Some(match op {
        "plan" => {
            let p: TrialPlan = given(text(input, "plan"), &LabPaths::JSON);
            let mut out = json!({
                "written": written(&p, &LabPaths::JSON), "problems": p.problems(), "weak": p.judge_weak(),
                "chapters": (0..5).map(|k| p.chapter_of(k)).collect::<Vec<_>>(),
            });
            if p.arms.len() >= 2 {
                out["order"] = json!(p.order().iter().map(|(k, a)| format!("{k} {a}")).collect::<Vec<_>>());
            }
            out
        }
        "plan-file" => kept::<TrialPlan>(text(input, "text")),
        "run-file" => {
            let t = text(input, "text");
            let mut out = json!({ "kept": kept::<RunRecord>(t) });
            if let Ok(r) = kotlinx::decode::<RunRecord>(t, &LabPaths::JSON) {
                out["counts"] = json!(r.counts());
                out["ms"] = json!(r.ms());
            }
            out
        }
        "paths" => json!([
            LabPaths::variant("v"),
            LabPaths::trial("t"),
            LabPaths::plan("t"),
            LabPaths::snapshot("t"),
            LabPaths::run("t", 3, "a"),
            LabPaths::run("t", 123, "a"),
            LabPaths::judged("t"),
            LabPaths::picks("t"),
            LabPaths::reading("t"),
        ]),
        "measures" => {
            let t = text(input, "text");
            let m: GuideMeasures = given(t, &LabPaths::JSON);
            let shares = [
                m.deck_coverage(),
                m.roles_coverage(),
                m.matchup_coverage(),
                m.proven_share(),
                m.step_support(),
                m.claims_whole_per_k(),
                m.choices_coverage(),
                m.worked_per_k(),
                m.terms_in_order(),
                m.coverage_per_kiloword(),
            ];
            json!({
                "kept": kept::<GuideMeasures>(t),
                "shares": shares.map(double_bits),
                "metrics": lab_reading::METRICS.iter().map(|(_, f)| double_bits(f(&m))).collect::<Vec<_>>(),
            })
        }
        "measures-file" => kept::<GuideMeasures>(text(input, "text")),
        "target" => json!(guide_measures::target(text(input, "intensity"))),
        "deck" => {
            json!(Deck { main: words(input, "main"), extra: words(input, "extra"), side: words(input, "side") }.all())
        }
        _ => return None,
    })
}

/// A trial read as pairs.
fn reading(op: &str, input: &Value) -> Option<Value> {
    Some(match op {
        "reading" => {
            let runs: Vec<(RunRecord, GuideMeasures)> = list(input, "runs")
                .iter()
                .map(|r| (given(&word(&r[0]), &SMALL), given(&word(&r[1]), &SMALL)))
                .collect();
            let judges = list(input, "judges")
                .iter()
                .map(|j| JudgeInput {
                    judge: text(j, "judge").to_string(),
                    weak: flag(j, "weak"),
                    teaches: by_pair(j, "teaches"),
                    reads: by_pair(j, "reads"),
                })
                .collect();
            let said = Said {
                picks: arms(input, "picks"),
                judged: by_pair(input, "judged"),
                reads: arms(input, "reads"),
                judges,
            };
            let r = lab_reading::read("t-1", "baseline", text(input, "armB"), &runs, &said);
            let mut bare = r.clone();
            let each = std::iter::once(&mut bare.kai_p)
                .chain(bare.judges.iter_mut().map(|j| &mut j.p))
                .chain(bare.measures.iter_mut().map(|m| &mut m.p));
            let chances: Vec<Value> = each.map(|p| near(std::mem::take(p), NEAR)).collect();
            json!({ "kept": written(&bare, &LabPaths::JSON), "chances": chances, "words": r.words() })
        }
        "reading-file" => {
            let t = text(input, "text");
            let mut out = json!({ "kept": kept::<Reading>(t) });
            if let Ok(r) = kotlinx::decode::<Reading>(t, &LabPaths::JSON) {
                out["words"] = json!(r.words());
            }
            out
        }
        "measure" => {
            let pair = |p: &Value| {
                let at = json!({ "a": p[0], "b": p[1] });
                (double(&at, "a"), double(&at, "b"))
            };
            let m = lab_reading::measure("m", &list(input, "pairs").iter().map(pair).collect::<Vec<_>>());
            json!({
                "numbers": [num(Some(m.a)), num(Some(m.b)), num(Some(m.mean_diff)), num(m.low), num(m.high), near(m.p, NEAR)],
                "n": [m.n.to_string(), m.a_up.to_string(), m.b_up.to_string(), m.call],
            })
        }
        "t95" => double_bits(lab_reading::t95(int(input, "df"))),
        "words" => {
            let x = double(input, "x");
            let mut m = lab_reading::measure("m", &[(1.0, 1.0)]);
            (m.a, m.b, m.mean_diff, m.low, m.high) = (x, 0.0, 0.0, Some(x), None);
            (m.p, m.call) = (0.000_999_9, "c".to_string());
            let mut r = lab_reading::read("t-1", "baseline", "short", &[], &Said::default());
            r.measures = vec![m];
            json!([r.words().last()])
        }
        _ => return None,
    })
}

/// Who judges a trial.
fn judging(op: &str, input: &Value) -> Option<Value> {
    Some(match op {
        "verdict" => json!(lab_judge::verdict(text(input, "answer"), text(input, "key"))),
        "winner" => json!(lab_judge::winner(maybe(input, "verdict"), "a", "b")),
        "sides" => {
            let (seed, pair) = (long(input, "seed"), int(input, "pair"));
            let mut out = vec![lab_judge::first_of(seed, pair, &["a".to_string(), "b".to_string()]).to_string()];
            out.extend((1..=3).map(|ask| {
                let (left, right) = lab_judge::operator_sides(seed, pair, ask, "a", "b");
                left + &right
            }));
            json!(out)
        }
        "operator" => {
            let verdicts: Vec<OperatorVerdict> = given(text(input, "verdicts"), &SMALL);
            let teaches = text(input, "question") == "teaches";
            let read = lab_judge::operator_read(
                &verdicts,
                &|run| run.split_once('-').map_or(run, |(_, arm)| arm).to_string(),
                &|v| if teaches { v.teaches.clone() } else { v.reads.clone() },
            );
            json!(read.into_iter().map(|(k, (one, two))| json!([k, one, two])).collect::<Vec<_>>())
        }
        "picks-file" => kept::<Vec<Pick>>(text(input, "text")),
        "judged-file" => kept::<Vec<Judged>>(text(input, "text")),
        "verdicts-file" => kept::<Vec<OperatorVerdict>>(text(input, "text")),
        "instructions" => json!(held(lab_judge::INSTRUCTIONS)),
        "page" => json!(held(&lab_pick_page::html(int(input, "pair")))),
        _ => return None,
    })
}

fn lines<T: Typed>(all: &[T]) -> Value {
    json!(all.iter().map(|x| lab_log::line(x).expect("a line is written")).collect::<Vec<_>>())
}

/// The lab's logs, and the operator's door.
fn log(op: &str, input: &Value) -> Option<Value> {
    Some(match op {
        "decision" => {
            let d: VariantDecision = given(text(input, "d"), &SMALL);
            let log: Vec<VariantDecision> = lab_log::read(maybe(input, "log"));
            let reading: Option<Reading> = maybe(input, "reading").map(|t| given(t, &SMALL));
            json!(lab_log::refusal(&d, &log, reading.as_ref(), field(input, "made").as_i64()))
        }
        "log" => lines::<LabEvent>(&lab_log::read(maybe(input, "text"))),
        "decisions" => lines::<VariantDecision>(&lab_log::read(maybe(input, "text"))),
        "kept" => lines::<LabKept>(&lab_log::read(maybe(input, "text"))),
        "standing" => {
            let all: Vec<LabKept> = lab_log::read(maybe(input, "text"));
            let trial = text(input, "trial");
            let one = lab_log::standing(&all, trial, text(input, "run"), text(input, "title"));
            json!(one.map(|k| lab_log::line(k).expect("a line is written")))
        }
        "desk" => {
            let Ok(Element::Object(o)) = json::parse(text(input, "input")) else { panic!("an object") };
            match lab_desk::read(&o) {
                Ok(c) => command(c),
                Err(why) => json!({ "refused": why }),
            }
        }
        "blind" => json!(lab_desk::blind_refusal(&lab_log::read(maybe(input, "log")), text(input, "trial"))),
        "spec" => {
            let t = lab_desk::spec();
            let group = if t.group == ToolGroup::App { "APP" } else { "another" };
            json!({
                "name": t.name, "description": held(&t.description), "schema": held(&schema_text(&t.schema)),
                "group": group, "destructive": t.destructive, "readOnly": t.read_only, "phase": t.phase,
            })
        }
        _ => return None,
    })
}

/// What a run is asked and handed.
fn asking(op: &str, input: &Value) -> Option<Value> {
    Some(match op {
        "brief" => {
            let brief = text(input, "brief");
            let intensity = TuneIntensity::of(Some(text(input, "intensity")));
            let t = lab_briefs::of(brief, text(input, "deck"), intensity, Some(&outline(input)), text(input, "focus"));
            if brief == lab_briefs::TEXTBOOK {
                let units: Vec<u16> = t.encode_utf16().collect();
                json!(format!("{} {}", held(&t), String::from_utf16_lossy(&units[units.len() - 120..])))
            } else {
                json!(t)
            }
        }
        "chapter" => json!(held(&lab_briefs::chapter(text(input, "title"), "Lanterns", Some(&outline(input))))),
        "chapter-at" => {
            let (title, what) = lab_briefs::CHAPTERS[size(input, "at")];
            json!([held(title), held(what), held(&lab_briefs::chapter(title, "Lanterns", None))])
        }
        "facts" => json!(lab_facts::lines(&words(input, "main"))),
        "snapshot" => {
            let t = text(input, "text");
            let s: LabSnapshot = given(t, &SMALL);
            let deck = s.deck();
            let bar = ["|".to_string()];
            let parts = [&deck.main[..], &bar, &deck.extra, &bar, &deck.side].concat();
            json!({
                "kept": short(kept::<LabSnapshot>(t).as_str().expect("a snapshot reads")),
                "context": short(&s.context()),
                "entries": s.notes_entries().len(),
                "prompt": held(&s.shipped_prompt("- a: when a")),
                "deck": parts,
            })
        }
        "snapshot-file" => kept::<LabSnapshot>(text(input, "text")),
        "constants" => {
            let ends = [
                lab_trial::DONE,
                lab_trial::OUT_OF_STEPS,
                lab_trial::BUDGET,
                lab_trial::FAILED,
                lab_trial::STOPPED,
                lab_trial::VOID,
            ];
            let decisions = [lab_log::ADOPT, lab_log::REJECT, lab_log::REVERT];
            let metrics: Vec<&str> = lab_reading::METRICS.iter().map(|(name, _)| *name).collect();
            json!([
                lab_budget::MAX_ROUNDS.to_string(),
                lab_budget::NOT_ALLOWED,
                harness_variant::MAX_CHARS.to_string(),
                harness_variant::CLEAR_AFTER.to_string(),
                harness_variant::STEPS_LEFT_MAX.to_string(),
                lab_history::KEPT_LINE,
                lab_history::LEFT_MARK,
                lab_judge::WHY_MAX.to_string(),
                lab_judge::API,
                lab_judge::OPERATOR,
                lab_tools::NOT_HERE,
                lab_tools::LAB_OWN.join(", "),
                lab_tools::PASS_THROUGH.join(", "),
                lab_tools::answered().join(", "),
                lab_tools::efforts().join(", "),
                lab_wire::DEEPSEEK_EFFORTS.join(", "),
                lab_start::ALL.join(", "),
                lab_briefs::ALL.join(", "),
                lab_desk::NAME,
                lab_desk::BY,
                lab_desk::SEEN,
                lab_desk::SIDES.join(", "),
                lab_desk::OPS.join(", "),
                kotlin::double_to_string(lab_reading::ALPHA),
                lab_trial::GUIDE,
                lab_trial::MAX_REPEATS.to_string(),
                harness_variant::OPS.join(", "),
                LabPaths::FOLDER,
                LabPaths::LOG,
                LabPaths::DECISIONS,
                LabPaths::SPEND,
                LabPaths::KEPT,
                metrics.join(", "),
                decisions.join(", "),
                ends.join(", "),
            ])
        }
        _ => return None,
    })
}
