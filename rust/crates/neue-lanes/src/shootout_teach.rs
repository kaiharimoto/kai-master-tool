//! What Shootout keeps and what Ai learns of it (R7.4a), in the shape `ParityShootoutTeach.kt` wrote Kotlin's answers:
//! `shootout-store`, `shootout-teach` and `shootout-trust`.

use neue_core::ai::memory::ai_memory::{MemoryDoc, MemoryWrite};
use neue_core::kotlin;
use neue_core::kotlinx::{self, Config, Typed};
use neue_core::model::card::{Card, CardId};
use neue_core::shootout::bench::{shootout_reasons, shootout_trust_words};
use neue_core::shootout::model::trial::{Answer, Stratum};
use neue_core::shootout::store::shootout_log::{self, AiVerdict, COMPARE, ShootoutLog, StoredTrial, TrialNote};
use neue_core::shootout::store::{plan_print, shootout_paths, shootout_priors};
use neue_core::shootout::teach::agreement::{self, JudgedPair, Range};
use neue_core::shootout::teach::example_bank::{self, Similarity, Situation};
use neue_core::shootout::teach::hand_kinds::{HandKind, HandKinds};
use neue_core::shootout::teach::judge_ablation::{self, AblationLog, Run, Variant};
use neue_core::shootout::teach::teach_steps::{self, CalibrationRun, StepState, Tally, TeachAction, TeachProgress};
use neue_core::shootout::teach::trust::{self, KindTrust, TrustState};
use neue_core::shootout::teach::{apprentice, judge_brief, priors_brief, rubric};
use neue_core::siding::deck_siding::SidePlan;
use neue_core::sync::sync_merges;
use serde_json::{Value, json};

use crate::prep::{
    bits, cards, dbl, field, flag, int, int_of, ints, list, long, near, text, text_of, text_or_none, texts,
};

/// `ParityShootoutTeach.BASE`.
const BASE: i32 = 900_000_000;
/// `ShootoutCodec.json`.
const CODEC: Config = shootout_log::CODEC;

/// A document the fixture keeps as the app's own words write it.
pub(crate) fn typed_text<T: Typed>(v: &Value) -> T {
    let text = v.as_str().unwrap_or_else(|| panic!("not a document's text: {v}"));
    kotlinx::decode(text, &CODEC).unwrap_or_else(|e| panic!("{e}: {text}"))
}

/// The port's own writing of a document, to the letter.
pub(crate) fn doc<T: Typed>(value: &T) -> Value {
    Value::String(kotlinx::encode(value, &CODEC).unwrap_or_else(|e| panic!("{e}")))
}

pub(crate) fn log(input: &Value) -> ShootoutLog {
    typed_text(field(input, "log"))
}

pub(crate) fn log_json(log: &ShootoutLog) -> Value {
    doc(log)
}

fn log_or_none(log: Option<&ShootoutLog>) -> Value {
    json!({ "log": log.map(log_json) })
}

fn trial(input: &Value) -> StoredTrial {
    typed_text(field(input, "trial"))
}

pub(crate) fn stratum(name: &str) -> Stratum {
    Stratum::ENTRIES.into_iter().find(|s| s.name() == name).unwrap_or_else(|| panic!("no stratum {name}"))
}

fn name(card: i32) -> String {
    format!("Made-up {}", card - BASE)
}

fn words(text: Option<impl AsRef<str>>) -> Value {
    json!({ "text": text.map(|t| t.as_ref().to_string()) })
}

fn bits_or_none(x: Option<f64>) -> Value {
    x.map_or(Value::Null, bits)
}

fn ids(trials: &[&StoredTrial]) -> Vec<String> {
    trials.iter().map(|t| t.id.clone()).collect()
}

fn note_texts(notes: &[TrialNote]) -> Vec<String> {
    notes.iter().map(|n| n.text.clone()).collect()
}

fn sorted<T: Ord>(mut xs: Vec<T>) -> Vec<T> {
    xs.sort();
    xs
}

// ---- the store ------------------------------------------------------------------------------------------------------

pub fn shootout_store(input: &Value) -> Value {
    match text(input, "op") {
        "read" => read_log(text_or_none(input, "text")),
        "read-priors" => {
            let p = shootout_priors::decode(text_or_none(input, "text"));
            json!({
                "written": p.as_ref().map(|p| shootout_priors::encode(p).expect("written")),
                "empty": p.as_ref().map(shootout_priors::ShootoutPriors::is_empty),
                "inUse": p.as_ref().map(shootout_priors::ShootoutPriors::in_use),
                "words": priors_brief::describe(p.as_ref(), &name),
            })
        }
        "read-ablation" => words(
            judge_ablation::decode(text_or_none(input, "text")).map(|l| judge_ablation::encode(&l).expect("written")),
        ),
        "step" => words(Some(shootout_priors::step_words(int(input, "step")))),
        "fixed" => json!({
            "lean": bits(shootout_priors::STEP),
            "version": shootout_priors::VERSION,
            "log": shootout_log::VERSION,
            "ablation": [judge_ablation::HANDS, judge_ablation::BEFORE, judge_ablation::TOKENS_EACH],
        }),
        "adjust" => log_or_none(log(input).adjusted(text(input, "id"), text(input, "to"), long(input, "at")).as_ref()),
        "mark" => {
            let decisive = field(input, "decisive").as_i64().map(|_| int(input, "decisive"));
            log_or_none(log(input).marked(text(input, "id"), &texts(input, "tags"), decisive).as_ref())
        }
        "plus" => log_or_none(Some(&log(input).plus(trial(input)))),
        "erase" => {
            let ids = texts(input, "ids");
            let e = log(input).erased(&ids.iter().map(String::as_str).collect::<Vec<_>>());
            let onto: ShootoutLog = typed_text(field(input, "onto"));
            let mut short = e.log.clone();
            short.trials.truncate(1);
            json!({
                "log": log_json(&e.log),
                "hands": e.hands(),
                "places": e.trials.iter().map(|(i, _)| i).collect::<Vec<_>>(),
                "notes": note_texts(&e.notes),
                "back": log_json(&e.log.restored(&e)),
                "changed": log_json(&onto.restored(&e)),
                "short": log_json(&short.restored(&e)),
            })
        }
        "join" => {
            let base: Option<ShootoutLog> = field(input, "base").is_string().then(|| typed_text(field(input, "base")));
            let (mine, theirs): (ShootoutLog, ShootoutLog) =
                (typed_text(field(input, "mine")), typed_text(field(input, "theirs")));
            json!({
                "synced": log_json(&mine.joined(base.as_ref(), &theirs, true)),
                "back": log_json(&theirs.joined(base.as_ref(), &mine, true)),
                "kept": log_json(&mine.joined(base.as_ref(), &theirs, false)),
            })
        }
        "merge" => {
            words(sync_merges::shootout(text_or_none(input, "base"), text(input, "mine"), text(input, "theirs")))
        }
        "tags" => {
            let tags = texts(input, "tags");
            let each = shootout_reasons::TAGS.into_iter().chain(["tired"]);
            json!({
                "clean": shootout_reasons::clean(&tags),
                "toggled": each.map(|t| shootout_reasons::toggled(&tags, t)).collect::<Vec<_>>(),
                "words": tags.iter().map(|t| shootout_reasons::words(t)).collect::<Vec<_>>(),
                "for": [shootout_reasons::tags_for(true), shootout_reasons::tags_for(false)],
            })
        }
        "path" => paths(input),
        "is-log" => json!({ "log": shootout_paths::is_log(text(input, "name")) }),
        "print" => {
            let plan = SidePlan { out: cards(input, "out"), into: cards(input, "into"), ..SidePlan::default() };
            let (from, to) = (int(input, "from"), int(input, "to"));
            let canon = |id: CardId| if id.0 == from { CardId(to) } else { id };
            json!({ "own": plan_print::of(&plan, |id| id), "canonical": plan_print::of(&plan, canon) })
        }
        "delta" => json!(sorted(plan_print::delta(text(input, "print")))),
        op => panic!("shootout-store does not know {op:?}"),
    }
}

fn read_log(text: Option<&str>) -> Value {
    let Some(log) = shootout_log::decode(text) else { return json!({ "written": null }) };
    let written_text = shootout_log::encode(&log).expect("written");
    let trials: Vec<Value> = log
        .trials
        .iter()
        .map(|t| {
            let holds = [1, 3, 7].map(|c| t.holds(c));
            let both = [(1, 2), (1, 7), (6, 7)].map(|(a, b)| t.holds_both(a, b));
            json!({
                "hands": t.hands(),
                "given": t.given(),
                "blind": t.blind(),
                "holds": holds,
                "both": both,
                "notes": log.notes_on(&t.id).iter().map(|n| n.text.clone()).collect::<Vec<_>>(),
            })
        })
        .collect();
    json!({
        "again": shootout_log::decode(Some(&written_text)).as_ref() == Some(&log),
        "trusted": doc(&log.trusted()),
        "trials": trials,
        "written": written_text,
    })
}

fn paths(input: &Value) -> Value {
    let deck = text(input, "deck");
    let mut out: Vec<Vec<String>> = Vec::new();
    for other in texts(input, "others").iter().map(|o| Some(o.as_str())).chain([None]) {
        out.push(vec![
            shootout_paths::file(deck, other),
            shootout_paths::rubric(deck, other),
            shootout_paths::priors(deck, other),
            shootout_paths::ablation(deck, other),
            shootout_paths::versus(deck, other, BASE + 1, BASE + 2),
        ]);
    }
    out.push(vec![shootout_paths::folder(deck), shootout_paths::versus_folder(deck), shootout_paths::safe(deck)]);
    json!(out)
}

// ---- what Ai is taught with -----------------------------------------------------------------------------------------

fn hand_kinds() -> HandKinds {
    HandKinds { starters: vec![BASE + 1, BASE + 2, BASE + 3], interaction: vec![BASE + 21, BASE + 22] }
}

/// `ParityShootoutTeach.kindOf`.
fn kind_of(t: &StoredTrial) -> Option<String> {
    let stratum = Stratum::ENTRIES.into_iter().find(|s| s.name() == t.stratum)?;
    let hand = if t.kind == COMPARE { &t.left } else { &t.hand };
    Some(hand_kinds().of(stratum, hand, t.opponent.as_deref(), None).key())
}

fn role(card: i32) -> Option<String> {
    let role = match card - BASE {
        1..=3 => "Starters",
        4..=6 => "Extenders",
        7 => "Bricks",
        _ => return None,
    };
    Some(role.to_string())
}

pub fn shootout_teach(input: &Value) -> Value {
    match text(input, "op") {
        "constants" => constants(),
        "kinds" => json!(HandKind::all(flag(input, "alone")).iter().map(|k| [k.key(), k.words()]).collect::<Vec<_>>()),
        "parse-kind" => {
            words(HandKind::parse(text_or_none(input, "key")).map(|k| format!("{} | {}", k.key(), k.words())))
        }
        "kind-of" => {
            let opponent = field(input, "opponent").as_array().map(|o| o.iter().map(int_of).collect::<Vec<_>>());
            let draw = field(input, "draw").as_i64().map(|_| int(input, "draw"));
            let hand = ints(input, "hand");
            words(Some(hand_kinds().of(stratum(text(input, "stratum")), &hand, opponent.as_deref(), draw).key()))
        }
        "read-kinds" => read_kinds(input),
        "alike" => alike(input),
        "nearest" => nearest(input),
        "repeats" => {
            let log = log(input);
            let mut out = example_bank::repeats(&log.trials);
            out.sort_by(|a, b| kotlin::compare(a, b));
            json!(out)
        }
        "parse-answer" => words(judge_brief::parse_answer(text_or_none(input, "raw")).map(Answer::name)),
        "names" => words(Some(judge_brief::names(&ints(input, "ids"), &name))),
        "agrees" => json!(
            Answer::ENTRIES
                .iter()
                .flat_map(|a| Answer::ENTRIES.iter().map(|b| agreement::agrees(*a, *b)))
                .collect::<Vec<_>>()
        ),
        "agrees-with" => {
            let person = trial(input);
            let mut out = Vec::new();
            for a in list(input, "answers") {
                for prefer in [None, Some("left"), Some("right")] {
                    out.push(agreement::agrees_with(&person, a.as_str(), prefer));
                }
            }
            json!(out)
        }
        "wilson" => {
            let (k, n) = (dbl(input, "k"), dbl(input, "n"));
            json!([range(agreement::wilson80(k, n)), range(agreement::wilson(k, n, 1.96))])
        }
        "pairs" => pairs(&log(input)),
        "asks" => {
            let verdict: AiVerdict = typed_text(field(input, "verdict"));
            let since = field(input, "since").as_i64().map(|_| int(input, "since"));
            json!({ "asks": apprentice::asks(&verdict, &trial(input), since) })
        }
        op => shootout_teach_more(op, input),
    }
}

fn shootout_teach_more(op: &str, input: &Value) -> Value {
    match op {
        "pick" => {
            let log = log(input);
            let n = usize::try_from(int(input, "n")).expect("from 0");
            json!({
                "blind": judge_ablation::blind(&log.trials).len(),
                "pick": judge_ablation::pick(&log.trials, n).map(|p| ids(&p)),
                "short": judge_ablation::short(&log.trials, n),
            })
        }
        "score" => {
            let log = judge_ablation::decode(field(input, "log").as_str()).expect("a log");
            let scores = judge_ablation::score(&log.runs[0]);
            json!(
                scores
                    .iter()
                    .map(|s| json!({
                        "variant": s.variant.name(),
                        "agreed": s.agreed,
                        "of": s.of,
                        "range": range(s.range),
                        "brier": bits_or_none(s.brier),
                        "lost": s.lost,
                        "gained": s.gained,
                        "p": near(s.p),
                        "share": bits(s.share()),
                        "words": judge_ablation::words(s),
                    }))
                    .collect::<Vec<_>>()
            )
        }
        "said" => {
            let variant = text(input, "variant");
            let variant = Variant::ENTRIES.into_iter().find(|v| v.name() == variant).expect("a variant");
            let said = judge_ablation::said(&trial(input), variant, Some("LEAN_WIN"), Some("left"), Some(0.25));
            let run = Run {
                id: "r".to_string(),
                at: 1,
                model: None,
                connection: None,
                hands: Vec::new(),
                said: vec![said],
                failed: 0,
                deck_print: None,
            };
            let log = AblationLog { version: 1, deck: String::new(), opponent: None, runs: vec![run] };
            json!(judge_ablation::encode(&log).expect("written"))
        }
        "rubric" => rubrics(text_or_none(input, "text")),
        "before" => {
            json!({ "before": rubric::before(field(input, "rubric").as_i64(), long(input, "answered")) })
        }
        "file-time" => json!({ "at": rubric::file_time(long(input, "at")) }),
        "themes" => {
            let size = |key: &str| usize::try_from(int(input, key)).expect("from 0");
            let themes = rubric::recurring(&log(input).notes, size("min"), size("max"));
            json!(themes.iter().map(|t| json!({ "word": t.word, "notes": note_texts(&t.notes) })).collect::<Vec<_>>())
        }
        "note-words" => json!(rubric::words(text(input, "text"))),
        "gate" => {
            let t = teach_steps::tally(&log(input));
            let sums = [false, true].map(|taught| {
                let sum = t.plus(Tally { hands: 2, taught });
                json!([sum.hands, sum.taught])
            });
            json!({
                "hands": t.hands,
                "taught": t.taught,
                "shown": teach_steps::shown(t, false),
                "rubric": teach_steps::shown(t, true),
                "toGo": teach_steps::to_go(t),
                "line": teach_steps::line(t, "Ai"),
                "sum": sums,
            })
        }
        "refresh" => json!({ "due": trust::refresh_due(flag(input, "audit"), int(input, "since")) }),
        "audit-rate" => {
            json!({ "rate": bits(trust::audit_rate(usize::try_from(int(input, "solo")).expect("from 0"))) })
        }
        "label" => labels(text(input, "action")),
        "help" => {
            let name = text(input, "name");
            let states = [StepState::NotStarted, StepState::InProgress, StepState::Done];
            let mut out = vec![
                shootout_trust_words::bar_help(name),
                shootout_trust_words::sure_help(name),
                shootout_trust_words::kind_help(name),
            ];
            out.extend(states.iter().map(|s| s.words().to_string()));
            json!(out)
        }
        "lean" => words(Some(shootout_trust_words::lean(dbl(input, "points")))),
        "ceiling" => words(Some(shootout_trust_words::ceiling(
            dbl(input, "self"),
            usize::try_from(int(input, "repeats")).expect("from 0"),
            dbl(input, "bar"),
        ))),
        "bars" => json!(trust::BARS.map(bits)),
        op => panic!("shootout-teach does not know {op:?}"),
    }
}

fn read_kinds(input: &Value) -> Value {
    let pool: Vec<Card> = list(input, "cards")
        .iter()
        .map(|c| Card {
            id: CardId(int(c, "id")),
            name: text(c, "name").to_string(),
            type_name: text(c, "type").to_string(),
            frame_type: text(c, "frame").to_string(),
            description: text(c, "text").to_string(),
            race: text_or_none(c, "race").map(ToString::to_string),
            ..Card::default()
        })
        .collect();
    let roles: Vec<(i32, String)> = list(input, "roles").iter().map(|r| (int_of(&r[0]), text_of(&r[1]))).collect();
    let main = ints(input, "main");
    let find = |id: i32| pool.iter().find(|c| c.id.0 == id);
    let role = |id: i32| roles.iter().find(|(c, _)| *c == id).map(|(_, r)| r.as_str());
    let distinct = |cards: Vec<i32>| {
        let mut cards = sorted(cards);
        cards.dedup();
        cards
    };
    json!({
        "starters": distinct(HandKinds::starters_of(&main, role, find)),
        "interaction": distinct(HandKinds::interaction_of(&main, find)),
    })
}

fn similarity() -> Similarity<'static> {
    const INTERACTION: [i32; 2] = [BASE + 21, BASE + 22];
    Similarity { role_of: &role, interaction: &INTERACTION }
}

fn alike(input: &Value) -> Value {
    let a = Situation::of(&trial(input));
    let similar = similarity();
    let each = list(input, "others").iter().map(|o| {
        let other: StoredTrial = typed_text(o);
        match (&a, Situation::of(&other)) {
            (Some(x), Some(y)) => json!({
                "same": x.same(&y),
                "like": bits(similar.of(x, &y)),
                "cards": bits(example_bank::jaccard(&x.hand, &y.hand)),
                "turn": bits(example_bank::turn(x.stratum, y.stratum)),
            }),
            _ => Value::Null,
        }
    });
    Value::Array(each.collect())
}

fn nearest(input: &Value) -> Value {
    let log = log(input);
    let target: StoredTrial = typed_text(field(input, "target"));
    let target = Situation::of(&target).expect("a situation");
    let exclude = texts(input, "exclude");
    let exclude: Vec<&str> = exclude.iter().map(String::as_str).collect();
    let k = usize::try_from(int(input, "k")).expect("from 0");
    let found =
        example_bank::nearest(&target, &log.trials, &similarity(), &log.notes, k, long(input, "asOf"), &exclude);
    json!(
        found
            .iter()
            .map(|e| json!({ "id": e.trial.id, "like": bits(e.similarity), "notes": note_texts(&e.notes) }))
            .collect::<Vec<_>>()
    )
}

fn range(r: Range) -> Value {
    json!([bits(r.lower), bits(r.upper)])
}

fn pairs(log: &ShootoutLog) -> Value {
    let each = JudgedPair::all(&log.trials, &kind_of);
    let drift = trust::drift(&each);
    let drift = json!([drift.seen, bits_or_none(drift.same_seen), drift.blind, bits_or_none(drift.same_blind)]);
    let each: Vec<Value> = each
        .iter()
        .map(|p| {
            json!({
                "person": p.person.id,
                "ai": p.ai_trial.as_ref().map(|t| t.id.clone()),
                "agrees": p.agrees,
                "heldOut": p.held_out,
                "kind": p.kind,
                "seen": p.seen(),
                "sure": bits_or_none(p.sure()),
                "at": p.at(),
                "counts": p.counts(),
                "same": p.same(),
            })
        })
        .collect();
    json!({ "drift": drift, "pairs": each })
}

fn write_json(w: &MemoryWrite) -> Value {
    match w {
        MemoryWrite::Done(doc, said) => json!({ "doc": doc.render(), "said": said }),
        MemoryWrite::Refused(why) => json!({ "refused": why }),
    }
}

fn rubrics(text: Option<&str>) -> Value {
    let doc = rubric::read(text, "d", None);
    let full =
        MemoryDoc { preamble: Vec::new(), entries: (0..11).map(|n| format!("{n}{}", "y".repeat(539))).collect() };
    json!({
        "alone": rubric::read(text, "Made-up Deck", None).render(),
        "against": rubric::read(text, "Made-up Deck", Some("Made-up Two")).render(),
        "hash": rubric::hash(text),
        "prompt": rubric::for_prompt(text),
        "add": write_json(&rubric::add(&doc, "A new rule.")),
        "long": write_json(&rubric::add(&doc, &"x".repeat(601))),
        "most": write_json(&rubric::add(&doc, &"x".repeat(600))),
        "replace": write_json(&rubric::replace(&doc, "Only", "Another")),
        "remove": write_json(&rubric::remove(&doc, "Two")),
        "full": write_json(&rubric::add(&full, &"z".repeat(80))),
    })
}

fn labels(action: &str) -> Value {
    const ACTIONS: [TeachAction; 5] = [
        TeachAction::Calibration,
        TeachAction::Exam,
        TeachAction::Apprentice,
        TeachAction::Supervised,
        TeachAction::Trust,
    ];
    let action = ACTIONS.into_iter().find(|a| a.name() == action).expect("an action");
    let run = |examined: usize| CalibrationRun {
        session: "s".to_string(),
        judged: 3,
        examined,
        agreed: examined,
        at: 5,
        print: None,
    };
    json!({
        "bare": teach_steps::label(action, "Ai", None),
        "begun": teach_steps::label(action, "Ai", Some(&run(1))),
        "waiting": teach_steps::label(action, "Ai", Some(&run(0))),
    })
}

// ---- the gate -------------------------------------------------------------------------------------------------------

fn kind_trust(k: &KindTrust, bar: f64) -> Value {
    json!({
        "kind": k.kind.key(),
        "agree": bits(k.agree),
        "pairs": bits(k.pairs),
        "range": range(k.range),
        "sureAgree": bits(k.sure_agree),
        "surePairs": bits(k.sure_pairs),
        "sureRange": range(k.sure_range),
        "current": k.current,
        "stale": k.stale,
        "open": k.open,
        "why": k.why,
        "audits": k.audits,
        "misses": k.misses,
        "closedAt": k.closed_at,
        "solo": k.solo,
        "share": bits_or_none(k.share()),
        "words": shootout_trust_words::kind(k),
        "status": shootout_trust_words::status(k),
        "needed": shootout_trust_words::sure_needed(k),
        "reason": shootout_trust_words::reason(k, bar),
    })
}

pub(crate) fn steps(p: &TeachProgress) -> Value {
    let each = |s: &teach_steps::TeachStep| {
        let state = match s.state {
            StepState::NotStarted => "NOT_STARTED",
            StepState::InProgress => "IN_PROGRESS",
            StepState::Done => "DONE",
        };
        json!([s.number.to_string(), s.name, state, s.status, s.words, s.action.name(), s.label])
    };
    json!({ "next": p.next().map(|s| s.number), "steps": p.steps.iter().map(each).collect::<Vec<_>>() })
}

pub(crate) fn state(s: &TrustState) -> Value {
    let keys = |kinds: Vec<&KindTrust>| kinds.iter().map(|k| k.kind.key()).collect::<Vec<_>>();
    let c = &s.calibration;
    let bins: Vec<Value> = c
        .bins
        .iter()
        .map(|b| {
            json!({
                "from": bits(b.from),
                "to": bits(b.to),
                "n": b.n,
                "said": bits(b.said),
                "agreed": bits(b.agreed),
                "words": shootout_trust_words::certainty_bin(b),
            })
        })
        .collect();
    let audits: Vec<Value> = s
        .audits
        .iter()
        .map(|a| {
            json!([a.kind, a.at.to_string(), a.agrees.to_string(), a.person.id, a.ai.as_ref().map(|t| t.id.clone())])
        })
        .collect();
    json!({
        "kinds": s.kinds.iter().map(|k| kind_trust(k, s.settings.bar)).collect::<Vec<_>>(),
        "ordered": keys(shootout_trust_words::ordered(&s.kinds)),
        "open": keys(s.open()),
        "n": c.n,
        "brier": bits(c.brier),
        "ece": bits(c.ece),
        "calibrated": c.calibrated(),
        "certainty": shootout_trust_words::certainty(c),
        "bins": bins,
        "audits": audits,
        "seen": s.seen.seen,
        "sameSeen": bits_or_none(s.seen.same_seen),
        "blind": s.seen.blind,
        "sameBlind": bits_or_none(s.seen.same_blind),
        "drift": bits_or_none(s.seen.drift()),
        "pairs": s.pairs,
        "counted": s.counted,
        "solo": s.solo,
        "answers": s.ai_answers,
        "self": bits_or_none(s.self_agree),
        "repeats": s.repeats,
        "headline": shootout_trust_words::headline(s, "Ai"),
    })
}

pub fn shootout_trust(input: &Value) -> Value {
    let log = log(input);
    let print = text_or_none(input, "print");
    let read = trust::read(&log.trials, log.trusted(), flag(input, "alone"), print, &kind_of);
    let runs: Vec<Value> = teach_steps::calibration_runs(&log.trials)
        .iter()
        .map(|r| {
            json!([
                r.session,
                r.judged.to_string(),
                r.examined.to_string(),
                r.agreed.to_string(),
                r.at.to_string(),
                r.print,
                r.examined_whole().to_string()
            ])
        })
        .collect();
    json!({ "state": state(&read), "steps": steps(&teach_steps::read(&log, &read, print, "Ai")), "runs": runs })
}

/// The constants themselves, some of which only a screen reads.
fn constants() -> Value {
    let mut out = json!({});
    out["shootout_log.RATE"] = json!(shootout_log::RATE);
    out["shootout_log.COMPARE"] = json!(shootout_log::COMPARE);
    out["shootout_log.LEFT"] = json!(shootout_log::LEFT);
    out["shootout_log.RIGHT"] = json!(shootout_log::RIGHT);
    out["shootout_log.PERSON"] = json!(shootout_log::PERSON);
    out["shootout_log.AI"] = json!(shootout_log::AI);
    out["shootout_paths.FOLDER"] = json!(shootout_paths::FOLDER);
    out["shootout_paths.ALONE"] = json!(shootout_paths::ALONE);
    out["shootout_paths.RUBRIC"] = json!(shootout_paths::RUBRIC);
    out["shootout_paths.PRIORS"] = json!(shootout_paths::PRIORS);
    out["shootout_paths.ABLATION"] = json!(shootout_paths::ABLATION);
    out["shootout_paths.VERSUS"] = json!(shootout_paths::VERSUS);
    out["shootout_priors.BY_AI"] = json!(shootout_priors::BY_AI);
    out["shootout_priors.BY_PERSON"] = json!(shootout_priors::BY_PERSON);
    out["shootout_priors.MOST_STEPS"] = json!(shootout_priors::MOST_STEPS);
    out["agreement.CALIBRATION"] = json!(agreement::CALIBRATION);
    out["agreement.EXAM"] = json!(agreement::EXAM);
    out["agreement.APPRENTICE"] = json!(agreement::APPRENTICE);
    out["agreement.SUPERVISED"] = json!(agreement::SUPERVISED);
    out["agreement.SOLO"] = json!(agreement::SOLO);
    out["agreement.AUDIT"] = json!(agreement::AUDIT);
    out["apprentice.EVERY"] = json!(apprentice::EVERY);
    out["apprentice.UNSURE"] = json!(bits(apprentice::UNSURE));
    out["example_bank.CARDS"] = json!(bits(example_bank::CARDS));
    out["example_bank.ROLES"] = json!(bits(example_bank::ROLES));
    out["example_bank.TURN"] = json!(bits(example_bank::TURN));
    out["example_bank.OPPONENT"] = json!(bits(example_bank::OPPONENT));
    out["example_bank.K"] = json!(example_bank::K);
    out["rubric.LIMIT"] = json!(rubric::LIMIT);
    out["rubric.ENTRY"] = json!(rubric::ENTRY);
    out["rubric.FILE_SLACK_MS"] = json!(rubric::FILE_SLACK_MS);
    out["teach_steps.HANDS"] = json!(teach_steps::HANDS);
    out["teach_steps.APPRENTICE_HANDS"] = json!(teach_steps::APPRENTICE_HANDS);
    out["teach_steps.SUPERVISED_HANDS"] = json!(teach_steps::SUPERVISED_HANDS);
    out["trust.STALE"] = json!(bits(trust::STALE));
    out["trust.EARLY_RATE"] = json!(bits(trust::EARLY_RATE));
    out["trust.CALIBRATION_ECE"] = json!(bits(trust::CALIBRATION_ECE));
    out["trust.AUDIT_RATE"] = json!(bits(trust::AUDIT_RATE));
    out["trust.RECHECK"] = json!(trust::RECHECK);
    out["trust.MIN_SURE"] = json!(trust::MIN_SURE);
    out["trust.EARLY"] = json!(trust::EARLY);
    out["trust.CALIBRATION_MIN"] = json!(trust::CALIBRATION_MIN);
    out["trust.REFRESH_EVERY"] = json!(trust::REFRESH_EVERY);
    out
}
