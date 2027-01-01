//! R6.5a's lanes beside the engine, in the shapes `ParityCrew.kt` wrote Kotlin's answers: `crew-log`, `crew-words`,
//! `crew-claims`, `crew-profile`, `crew-routes`, `crew-schedules` and `crew-review`.

use crate::sums::hex_text;
use neue_core::ai::chat::{self, AiSession};
use neue_core::ai::chat::{ChatTurn, Part, Role, ToolResult};
use neue_core::ai::crew::agent_role::{self, AgentRole};
use neue_core::ai::crew::claim_board::{self, Claim, ClaimBoard};
use neue_core::ai::crew::claims::{self, Claims};
use neue_core::ai::crew::crew_budget::{self, CrewBudget};
use neue_core::ai::crew::crew_carry_on::{self, Ended, Memo, Next};
use neue_core::ai::crew::crew_fold;
use neue_core::ai::crew::crew_form::{self, Fields};
use neue_core::ai::crew::crew_log::{self, CrewEntry};
use neue_core::ai::crew::crew_review::{self, CrewWrite};
use neue_core::ai::crew::crew_rules::{self, CrewBounds};
use neue_core::ai::crew::routes::{self, Resolved};
use neue_core::ai::crew::run_profile::{self, RunBudget, RunProfile};
use neue_core::ai::crew::schedules::{self, Confirmed, Schedule};
use neue_core::ai::crew::unwatched::{self, Unwatched};
use neue_core::ai::crew::{
    assumptions, claim_scope, consult_brief, crew_clock, crew_ends, crew_failure, crew_history, review_targets,
    scope_targets, study_claims, taint,
};
use neue_core::ai::playbook::playbook::Playbook;
use neue_core::ai::tool_spec::ToolSpec;
use neue_core::ai::tool_tiers::ToolTier;
use neue_core::json::Object;
use neue_core::kotlin;
use neue_core::kotlinx::{self, Config};
use neue_core::stored::generated::{AiConnection, AiPrefs, Route, RoutePrefs};
use serde_json::{Value, json};
use std::sync::{Arc, Mutex};

use crate::course::{field, flag, int, list, long, maybe, text, word};
use crate::crew_engine::{claim, double, snapshot};
use crate::guide::{object_of, words};

/// `Json { ignoreUnknownKeys = true }`, as the exporter reads and writes.
const LENIENT: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

fn held(t: &str) -> String {
    format!("{} {}", hex_text(t), kotlin::length(t))
}

fn unasked(op: &str) -> ! {
    panic!("no such question: {op}")
}

fn number(v: &Value) -> Option<f64> {
    v.get("bits").and_then(Value::as_str).map(|b| f64::from_bits(u64::from_str_radix(b, 16).expect("bits")))
}

fn all(input: &Value, key: &str) -> Vec<String> {
    words(field(input, key))
}

// ---- crew-log --------------------------------------------------------------------------------------------------------

fn log_text(entries: &[CrewEntry]) -> String {
    entries.iter().map(|e| crew_log::line(e).expect("a line")).collect::<Vec<_>>().join("\n")
}

fn logged(t: &str) -> Value {
    let read = crew_log::read(t);
    let live = crew_fold::fold(&read, true);
    let later = crew_fold::fold(&read, false);
    let last = read.iter().map(|e| e.at).max().unwrap_or(0);
    let who = ["root", "t1", "t2"];
    let mut states: Vec<Value> = later.tasks.iter().map(|t| json!(t.state.word())).collect();
    states.push(json!(later.asking));
    let mut depth: Vec<i32> = live.tasks.iter().map(|t| live.depth(&t.id)).collect();
    depth.extend([live.depth("nobody"), i32::try_from(live.active().count()).expect("few")]);
    let inbox = who.iter().flat_map(|w| {
        [0, 7].map(|after| {
            crew_fold::inbox(&read, w, after).iter().map(|e| e.seq.to_string()).collect::<Vec<_>>().join(",")
        })
    });
    let children = who.map(|w| live.children(w).map(|t| t.id.as_str()).collect::<Vec<_>>().join(","));
    let mut ends: Vec<String> = live.tasks.iter().map(|t| crew_ends::task_line("c1", t, "", "")).collect();
    ends.extend([crew_ends::crew_line("c1", &live), crew_ends::crew_line("c1", &later)]);
    let history = [("chat-1", &later), ("match-1", &later), ("chat-1", &live)].map(|(c, crew)| {
        crew_history::of(c, "log-1", crew, 77).map(|h| held(&crew_history::write(&h).expect("a history")))
    });
    json!({
        "lines": held(&log_text(&read)),
        "live": snapshot(&live),
        "later": states,
        "worked": Vec::from([true, false])
            .iter()
            .flat_map(|l| [last, last + 1_000, last - 30].map(|n| crew_clock::worked(&read, n, *l)))
            .collect::<Vec<_>>(),
        "closes": read.iter().filter(|e| crew_clock::closes(e)).count(),
        "depth": depth,
        "inbox": inbox.collect::<Vec<_>>(),
        "children": children,
        "ends": ends,
        "stopped": crew_ends::stopped(&later),
        "history": history,
    })
}

/// `crew-log`: a crew's log read, folded, timed and kept as history.
pub fn crew_log(input: &Value) -> Value {
    match text(input, "op") {
        "log" => json!({ "ok": logged(text(input, "text")) }),
        "paths" => {
            let id = text(input, "id");
            json!([
                crew_history::dir(id),
                crew_history::path(id, "log-5"),
                crew_history::path("c", id),
                crew_log::file(1_764_547_200_000),
                crew_review::path(id),
            ])
        }
        "kept" => json!(crew_history::read(maybe(input, "text")).map(|h| crew_history::write(&h).expect("a history"))),
        "long" => {
            let said = |seq: i32, kind: &str, text: String| CrewEntry {
                seq,
                text,
                ..CrewEntry::new(i64::from(seq), "t1", kind)
            };
            let log = [
                CrewEntry { role: Some("scout".to_string()), ..said(1, crew_log::SPAWNED, "b".repeat(2_001)) },
                said(2, crew_log::REPORT, "r".repeat(20_001)),
                CrewEntry { state: Some(crew_log::FAILED.to_string()), ..said(3, crew_log::ENDED, "w".repeat(601)) },
            ];
            let h = crew_history::of("c", "r", &crew_fold::fold(&log, true), 0).expect("a history");
            json!(held(&crew_history::write(&h).expect("a history")))
        }
        "footer" => json!(crew_fold::footer(usize::try_from(int(input, "n")).expect("a count"))),
        op => unasked(op),
    }
}

// ---- crew-words ------------------------------------------------------------------------------------------------------

/// Names in the order of their letters, as a set of Kotlin's is shown.
fn sorted(names: &[&str]) -> String {
    let mut names = names.to_vec();
    names.sort_unstable();
    names.join(", ")
}

fn constants() -> Value {
    let b = CrewBounds::default();
    let offered = crew_form::OFFERED;
    let begins_on =
        offered.iter().map(|of| crew_form::minutes_for(of, None).to_string()).collect::<Vec<_>>().join(", ");
    let of = |m: &str| {
        let to = |from: &&str| offered.iter().map(|to| crew_form::chosen(m, from, to, None)).collect::<Vec<_>>();
        offered.iter().flat_map(to).collect::<Vec<_>>().join("/")
    };
    let chosen = ["30", " 480 ", "", " ", "90", "480"].map(of).join(", ");
    let slashed = |all: Vec<String>| all.join("/");
    let kept = |k: Option<i32>| {
        let on = slashed(offered.iter().map(|of| crew_form::minutes_for(of, k).to_string()).collect());
        let of = |m: &str| {
            let to = slashed(offered.iter().map(|to| crew_form::chosen(m, run_profile::OVERNIGHT, to, k)).collect());
            format!("{to}/{}", crew_form::chosen(m, run_profile::FREE_HAND, run_profile::OVERNIGHT, k))
        };
        format!("{on} {}", slashed(["30", "200", "480"].map(of).to_vec()))
    };
    let kept = [None, Some(-5), Some(0), Some(30), Some(200), Some(480)].map(kept).join(", ");
    json!([
        assumptions::HEADING,
        consult_brief::OPINION,
        format!("{} {} {}", consult_brief::MOST_REFS, consult_brief::DEFAULT_CAP, consult_brief::MOST_CAP),
        crew_carry_on::BY,
        format!("{} {}", crew_carry_on::NO_CHANGE, crew_carry_on::CUES_MAX),
        taint::PROVIDER_WEB,
        taint::UNREADABLE,
        sorted(taint::KNOWLEDGE_READS),
        schedules::BY,
        schedules::PATH,
        schedules::CONFIRMED_PATH,
        routes::SEEN_PATH,
        claims::BROWSER,
        claim_scope::PINNED,
        claim_scope::PROPOSE,
        sorted(claim_scope::DECK_WRITES),
        sorted(claim_scope::DECK_CARDS),
        sorted(claim_scope::PERSONS_UNDER_A_CREW),
        run_profile::INSIDE_ONLY_REFUSAL,
        sorted(run_profile::PROOF_TOOLS),
        run_profile::PRESETS.join(", "),
        run_profile::ASKS.join(", "),
        format!("{} {} {}", run_profile::ROOT_STEPS_MAX, run_profile::PARTS_MAX, run_profile::PART_MAX),
        crew_form::OFFERED.join(", "),
        format!("{} {} {}", crew_ends::WHY_MAX, crew_form::MAX_MINUTES, crew_form::MAX_EFFECT_CARDS),
        begins_on,
        chosen,
        kept,
        format!(
            "{} {} {} {} {} {} {}",
            b.depth, b.tasks, b.lifetime, b.at_once_api, b.at_once_cli, b.stall_ms, b.progress_ms
        ),
        format!(
            "{} {} {} {}",
            crew_budget::ASK_AT,
            crew_budget::GRACE_ROUNDS,
            crew_budget::GRACE_MS,
            crew_budget::TICK_MS
        ),
        claim_board::RECHECK_MS.to_string(),
        crew_clock::CLOSED,
        crew_clock::CLOSED_BEFORE,
        agent_role::MATCH_CREW,
        crew_history::FOLDER,
        crew_log::FOLDER,
    ])
}

fn on(input: &Value) -> Object {
    object_of(text(input, "input"))
}

/// `crew-words`: what a crew is told and what is said of it.
pub fn crew_words(input: &Value) -> Value {
    match text(input, "op") {
        "assumed" => {
            let said = ChatTurn::new(Role::User, vec![Part::of_text("Not done: said, and this crew assumes no")], 0);
            let mut turns = vec![said];
            turns.extend(list(input, "results").iter().map(|k| {
                let results = words(k).iter().map(|r| Part::ToolResult(ToolResult::new("a", "tool", r))).collect();
                ChatTurn::new(Role::User, results, 0)
            }));
            let report = assumptions::appended(text(input, "report"), &turns);
            json!({ "of": assumptions::of(&turns), "report": report })
        }
        "assumed-no" => json!(assumptions::assumed_no(text(input, "tool"), text(input, "title"))),
        "consult" => {
            let refs: Vec<consult_brief::Ref> = list(input, "refs")
                .iter()
                .map(|r| consult_brief::Ref {
                    asked: word(&r[0]),
                    text: r[1].as_str().map(str::to_string),
                    why: word(&r[2]),
                })
                .collect();
            json!(consult_brief::build(text(input, "question"), &refs, text(input, "asker")))
        }
        "opinion" => json!(consult_brief::answer(text(input, "answer"))),
        "failure" => {
            let w = crew_failure::word(text(input, "message"), flag(input, "auth"), flag(input, "retryable"));
            json!({ "is": [crew_failure::key_refused(&w), crew_failure::busy(&w)], "word": w })
        }
        "open" => {
            let (parts, plan) = (all(input, "parts"), all(input, "plan"));
            let mut out = crew_carry_on::open(&parts, &plan);
            out.push("--".to_string());
            out.extend(crew_carry_on::seed(&parts));
            json!(out)
        }
        "next" => {
            let e: Vec<bool> = list(input, "ended").iter().map(|b| *b == json!(true)).collect();
            let may = (flag(input, "writes"), flag(input, "timed"));
            let ended = Ended { out_of_steps: e[0], budget_left: e[1], stopped: e[2], failed: e[3] };
            let m: Vec<i64> = list(input, "memo").iter().map(|n| n.as_i64().expect("a number")).collect();
            let small = |n: i64| i32::try_from(n).expect("an Int");
            let memo = if m == [0, 0, -1] {
                Memo::default()
            } else {
                Memo { cues: small(m[0]), unchanged: small(m[1]), changes: m[2] }
            };
            match crew_carry_on::next(
                &all(input, "parts"),
                &all(input, "plan"),
                ended,
                long(input, "changes"),
                memo,
                may,
            ) {
                Next::End { why, reason } => json!([why, reason]),
                Next::Cue { words, memo } => json!([words, memo.cues, memo.unchanged, memo.changes]),
            }
        }
        "lead" => json!(crew_carry_on::lead(text(input, "words"))),
        "reads" => json!(
            all(input, "tools").iter().map(|t| [taint::reads_outside(t), taint::provider_reads(t)]).collect::<Vec<_>>()
        ),
        "source" => json!(taint::source(text(input, "tool"), &on(input))),
        "sources" => json!(taint::words(&all(input, "sources"))),
        "taint" => {
            let now = all(input, "now");
            let unknown: Vec<Unwatched> = all(input, "unknown").iter().filter_map(|n| Unwatched::named(n)).collect();
            json!({ "added": taint::add(&now, &all(input, "more")), "claude": unwatched::for_claude(&now, &unknown) })
        }
        "unwatched" => {
            let named = |n: &str| Unwatched::named(n).map_or("null", Unwatched::name);
            let mut out: Vec<String> =
                Unwatched::ENTRIES.iter().map(|u| format!("{} {} {}", u.name(), u.words(), named(u.name()))).collect();
            out.push(named("LATER").to_string());
            json!(out)
        }
        "steps" => {
            let role = if text(input, "role") == "scout" { agent_role::scout() } else { agent_role::checker() };
            let asked = field(input, "asked").as_i64().map(|n| i32::try_from(n).expect("an Int"));
            json!(crew_rules::steps(&role, asked))
        }
        "circling" => json!(crew_rules::circling(&all(input, "calls"))),
        "task-line" => {
            let mut view = crew_fold::fold(&crew_log::read(text(input, "log")), true).tasks.swap_remove(1);
            view.served = text(input, "served").to_string();
            view.model = text(input, "model").to_string();
            json!(crew_ends::task_line("c1", &view, text(input, "provider"), text(input, "its")))
        }
        "constants" => constants(),
        op => unasked(op),
    }
}

// ---- crew-claims -----------------------------------------------------------------------------------------------------

fn ops(input: &Value) -> Vec<Vec<String>> {
    list(input, "ops").iter().map(words).collect()
}

fn board(input: &Value) -> Value {
    let gone = all(input, "gone");
    let leaks: Arc<Mutex<Vec<String>>> = Arc::default();
    let said = Arc::clone(&leaks);
    let leak = move |by: &str| said.lock().expect("one thread").push(format!("leak {by}"));
    let mut b = ClaimBoard::new(Box::new(move |by| !gone.iter().any(|g| g == by)), Box::new(leak));
    let mut out: Vec<Value> = Vec::new();
    for o in ops(input) {
        let (shares, claims): (Vec<&String>, Vec<&String>) = o[2..].iter().partition(|w| w.starts_with('+'));
        let shares: Vec<String> = shares.iter().map(|s| s[1..].to_string()).collect();
        let claims: Vec<Claim> = claims.iter().map(|c| claim(c)).collect();
        match o[0].as_str() {
            "take" => {
                let changed = b.changed();
                let why = b.look(&o[1], &claims, &shares).err();
                let leaked: Vec<String> = leaks.lock().expect("one thread").drain(..).collect();
                assert_eq!(b.changed() != changed, !leaked.is_empty(), "a leak is a change");
                out.extend(leaked.iter().map(|l| json!(l)));
                out.push(json!(why));
            }
            "look" => {
                out.push(json!(b.blocker(&o[1], &claims, &shares).map(|x| format!("{} {}", x.resource, x.holder))));
            }
            _ => {
                let (changed, held) = (b.changed(), b.holders().iter().any(|(h, _)| *h == o[1]));
                b.release(&o[1]);
                assert_eq!(b.changed() != changed, held, "a release is a change");
            }
        }
    }
    let holders = b
        .holders()
        .iter()
        .map(|(h, cs)| json!(std::iter::once(h.clone()).chain(cs.iter().map(ToString::to_string)).collect::<Vec<_>>()));
    out.extend(holders);
    json!(out)
}

fn turns(input: &Value) -> Value {
    let mut c = Claims::default();
    let said = ops(input).into_iter().map(|o| {
        // Whether what it says of itself is so. Where it is not, the answer is another than Kotlin's: a lane tells a wrong port
        // by its answers.
        let right = match o[0].as_str() {
            "take" => c.take(&o[1], &o[2]) == (c.holder(&o[1]) == Some(o[2].as_str())),
            "stop" => {
                c.give_up(&o[1], &o[2]);
                true
            }
            _ => c.release_all(&o[1]).iter().all(|(thing, to)| c.holder(thing) == Some(to.as_str())),
        };
        ["browser", "other"].map(|t| if right { c.holder(t).unwrap_or("null") } else { "wrong" }.to_string())
    });
    json!(said.collect::<Vec<_>>())
}

fn role(name: &str) -> AgentRole {
    let all = [
        agent_role::scout(),
        agent_role::checker(),
        agent_role::advisor(),
        agent_role::worker(),
        agent_role::sleeper(),
        agent_role::student(),
        agent_role::judge(),
        agent_role::seat(),
        agent_role::critic(),
        agent_role::keeper(),
        agent_role::planner(),
    ];
    all.into_iter().find(|r| r.name == name).expect("a role")
}

/// `crew-claims`: what a task may write, within its claims and its crew's scope.
pub fn crew_claims(input: &Value) -> Value {
    let claims = || all(input, "claims").iter().map(|c| claim(c)).collect::<Vec<Claim>>();
    match text(input, "op") {
        "claim" => {
            let w = text(input, "word");
            json!([Claim::valid(w), Claim::parse(w).map(|c| c.to_string())])
        }
        "target" => json!(claim_scope::target(text(input, "resource"))),
        "board" => board(input),
        "turns" => turns(input),
        "touches" => {
            let (name, sent) = (text(input, "tool"), on(input));
            let (deck, web, world) = (maybe(input, "deck"), maybe(input, "web"), maybe(input, "world"));
            json!([scope_targets::of(name, &sent, deck, web), claim_scope::needed(name, &sent, deck, web, world)])
        }
        "declared" => {
            let mut out: Vec<String> = scope_targets::declared().iter().map(ToString::to_string).collect();
            out.sort();
            out.extend([scope_targets::course("c"), scope_targets::notes("w")]);
            let mut headless: Vec<String> = claim_scope::HEADLESS.iter().map(ToString::to_string).collect();
            headless.sort();
            out.extend(headless);
            json!(out)
        }
        "spawn-refusal" => {
            let profile = maybe(input, "profile").map(|p| kotlinx::decode::<RunProfile>(p, &LENIENT).expect("one"));
            json!(claim_scope::spawn_refusal(&claims(), profile.as_ref()))
        }
        "write-refusal" => {
            let needed = field(input, "needed").as_array().map(|_| all(input, "needed"));
            json!(claim_scope::write_refusal("a_tool", needed.as_deref(), &claims()))
        }
        "role" => {
            let r = role(text(input, "name"));
            json!({
                "said": [
                    r.summary.clone(),
                    held(&r.instructions),
                    r.effort.clone(),
                    format!("{} {} {}", r.steps, r.most_steps, r.looks_only),
                ],
                "tools": r.tools,
                "spawns": r.spawns,
                "packages": r.packages,
            })
        }
        "named" => {
            let n = maybe(input, "name");
            json!([agent_role::named(n).map(|r| r.name), n.and_then(routes::role_of).map(|r| r.name)])
        }
        "roles" => {
            let mut out: Vec<String> = agent_role::all().into_iter().map(|r| r.name).collect();
            out.extend(agent_role::TALK.iter().chain(agent_role::WRITES).map(ToString::to_string));
            json!(out)
        }
        "study" => {
            let d = text(input, "deck");
            let said = |cs: Vec<Claim>| cs.iter().map(ToString::to_string).collect::<Vec<_>>();
            json!({
                "study": said(study_claims::study(d)),
                "exam": said(study_claims::exam(d)),
                "profiles": [
                    written(&study_claims::profile(d, "c1")),
                    written(&study_claims::tune_profile(d)),
                    study_claims::tune_holder(d),
                ],
            })
        }
        op => unasked(op),
    }
}

// ---- crew-profile ----------------------------------------------------------------------------------------------------

fn written(p: &RunProfile) -> String {
    run_profile::encode(p).expect("a profile")
}

fn connection(t: Option<&str>) -> Option<AiConnection> {
    t.map(|t| kotlinx::decode(t, &LENIENT).expect("a connection"))
}

/// The person's settings and connections the profiles are read under: the `prefs` case holds them to the exporter's.
const PREFS: [&str; 4] = [
    "{}",
    r#"{"tiers":{"write":"ask","outward":"off"}}"#,
    r#"{"alwaysAllow":true}"#,
    r#"{"tiers":{"write":"off","outward":"ask","destructive":"off"}}"#,
];
const CONNECTIONS: [Option<&str>; 3] = [
    None,
    Some(r#"{"id":"c1","provider":"made-up"}"#),
    Some(r#"{"id":"c2","provider":"made-up","ceiling":{"write":"ask","outward":"off","destructive":"off"}}"#),
];

fn small_spec(name: &str) -> ToolSpec {
    let mut spec = neue_core::ai::ai_tools::named(name).expect("a tool of the app's").clone();
    spec.name = name.to_string();
    spec
}

fn profiled(input: &Value) -> Value {
    let t = maybe(input, "text");
    let raw: RunProfile = t.and_then(|t| kotlinx::decode(t, &LENIENT).ok()).unwrap_or_default();
    let prefs = PREFS.map(|p| kotlinx::decode::<AiPrefs>(p, &LENIENT).expect("settings"));
    let connections = CONNECTIONS.map(connection);
    let bounds = CrewBounds { depth: 2, at_once_api: 2, ..CrewBounds::default() };
    let targets: [Option<&[&str]>; 7] = [
        None,
        Some(&[]),
        Some(&["deck:a"]),
        Some(&["deck:"]),
        Some(&["deck:a", "web:w"]),
        Some(&["deck:b"]),
        Some(&["settings"]),
    ];
    let scope = targets.map(|t| {
        let t = t.map(|all| all.iter().map(ToString::to_string).collect::<Vec<_>>());
        raw.scope_refusal(t.as_deref()).unwrap_or_else(|| "-".to_string())
    });
    let tiers = [ToolTier::Read, ToolTier::Write, ToolTier::Destructive, ToolTier::Outward];
    let policy = prefs.iter().flat_map(|p| {
        connections.iter().flat_map(|k| {
            let mut out: Vec<String> = tiers.iter().map(|t| raw.policy(*t, p, k.as_ref())).collect();
            out.push(raw.server_web(p, k.as_ref()).to_string());
            out
        })
    });
    let offers = all(input, "specs").into_iter().map(|n| small_spec(&n)).map(|s| {
        [raw.bars_outside(&s.name), raw.offers_outward(&s, &prefs[0], None), raw.offers_outward(&s, &prefs[1], None)]
    });
    json!({
        "read": written(&run_profile::decode(t)),
        "raw": written(&raw),
        "bounded": written(&raw.sanitised_within(&bounds)),
        "words": raw.budget.words(),
        "rounds": raw.root_rounds(),
        "may": raw.may_change(&|d| (d == "a").then(|| "Lanterns".to_string())),
        "scope": scope,
        "policy": policy.collect::<Vec<_>>(),
        "offers": offers.collect::<Vec<_>>(),
    })
}

fn budget_of(v: &Value) -> RunBudget {
    let small = |v: &Value| i32::try_from(v.as_i64().expect("a number")).expect("an Int");
    RunBudget {
        kind: word(&v[0]),
        minutes: small(&v[1]),
        plan_percent: small(&v[2]),
        dollars: number(&v[3]).expect("dollars"),
    }
}

fn marks(all: impl Iterator<Item = bool>) -> String {
    all.map(|b| if b { '1' } else { '0' }).collect()
}

/// `crew-profile`: what a crew may do and spend.
pub fn crew_profile(input: &Value) -> Value {
    match text(input, "op") {
        "profile" => json!({ "ok": profiled(input) }),
        "prefs" => {
            let again = |t: &str| {
                kotlinx::encode(&kotlinx::decode::<AiPrefs>(t, &LENIENT).expect("settings"), &Config::DEFAULT)
                    .expect("settings")
            };
            let known = PREFS.iter().map(|p| json!(again(p)));
            let connections = CONNECTIONS
                .iter()
                .map(|c| json!(connection(*c).map(|c| kotlinx::encode(&c, &Config::DEFAULT).expect("a connection"))));
            json!(known.chain(connections).collect::<Vec<_>>())
        }
        "narrows" => {
            let read = |t: &str| kotlinx::decode::<RunProfile>(t, &LENIENT).expect("a profile");
            let one = read(text(input, "one"));
            json!(marks(all(input, "others").iter().map(|o| one.narrows(&read(o)))))
        }
        "preset" => json!(written(&run_profile::preset(
            text(input, "id"),
            text(input, "effects"),
            maybe(input, "deck"),
            maybe(input, "web")
        ))),
        "budget" => {
            let b = budget_of(field(input, "budget"));
            let sane = b.sanitised();
            json!({
                "sane": [json!(sane.kind), json!(sane.minutes), json!(sane.plan_percent), double(Some(sane.dollars))],
                "words": b.words(),
                "within": marks(list(input, "others").iter().map(|o| b.within(&budget_of(o)))),
            })
        }
        "measure" => {
            let mut budget = CrewBudget::new(budget_of(field(input, "budget")), 1_000);
            budget.plan_at_start = number(field(input, "start"));
            let m = budget.measure_of(
                number(field(input, "dollars")).expect("dollars"),
                flag(input, "unpriced"),
                long(input, "now"),
                number(field(input, "plan")),
            );
            json!([double(m.used), m.why, budget.spent_words(&m), budget.ask_words(&m)])
        }
        "form" => {
            let [brief, preset, kind, minutes, dollars, write_effects, effects_cards] =
                <[String; 7]>::try_from(all(input, "fields")).expect("seven fields");
            let fields = Fields {
                brief,
                preset,
                kind,
                minutes,
                dollars,
                deck: maybe(input, "deck").map(str::to_string),
                deck_web: maybe(input, "web").map(str::to_string),
                write_effects,
                effects_cards,
                inside_only: flag(input, "inside"),
            };
            match crew_form::read(&fields, flag(input, "priced"), flag(input, "plan")) {
                Ok(profile) => json!([written(&profile), null]),
                Err(why) => json!([null, why]),
            }
        }
        op => unasked(op),
    }
}

// ---- crew-routes -----------------------------------------------------------------------------------------------------

fn route(v: &Value) -> Route {
    Route { connection: word(&v[0]), family: word(&v[1]), model: word(&v[2]), effort: word(&v[3]) }
}

fn of(r: &Route) -> Value {
    json!([r.connection, r.family, r.model, r.effort])
}

fn connections(input: &Value) -> Vec<AiConnection> {
    list(input, "connections").iter().filter_map(|c| connection(c.as_str())).collect()
}

fn preferred(input: &Value) -> Value {
    let p: RoutePrefs = kotlinx::decode(text(input, "text"), &LENIENT).expect("the exporter read it");
    let kept = |p: &RoutePrefs| kotlinx::encode(p, &LENIENT).expect("routes");
    let edits: Vec<Route> = list(input, "edits").iter().map(route).collect();
    let edited = ["scout", "advisor", "keeper"];
    let edited = edited.iter().flat_map(|r| edits.iter().map(|e| kept(&p.with_role(r, e.clone()))));
    let routed = ["scout", "worker", "advisor", "keeper"].map(|r| routes::route_for(&p, r));
    let mut words = vec![routes::words(&p.preset).to_string()];
    words.extend(routed.iter().map(routes::route_words));
    json!({
        "sane": kept(&p.clone().sanitised()),
        "custom": kept(&p.custom()),
        "edited": edited.collect::<Vec<_>>(),
        "for": routed.iter().map(of).collect::<Vec<_>>(),
        "words": words,
    })
}

/// `crew-routes`: which model each kind of agent runs on.
pub fn crew_routes(input: &Value) -> Value {
    let live = |c: &AiConnection| -> Option<Vec<String>> {
        let list: &[&str] = match c.id.as_str() {
            "c1" => &["made-opus-5", "made-haiku-4"],
            "c4" | "c2" => &["x"],
            _ => return None,
        };
        Some(list.iter().map(ToString::to_string).collect())
    };
    let panel = || connection(maybe(input, "panel"));
    match text(input, "op") {
        "prefs" => preferred(input),
        "role-words" => json!(routes::role_words(text(input, "role"))),
        "newest" => json!(routes::newest(&all(input, "models"), text(input, "family"))),
        "resolve" => {
            match routes::resolve(&route(field(input, "route")), &connections(input), panel().as_ref(), &live) {
                Resolved::Not(why) => json!(why),
                Resolved::To(x) => json!([x.connection.id, x.model, x.effort, x.note, x.words()]),
            }
        }
        "budgetable" => {
            let connections = connections(input);
            let listed = |_: &AiConnection| Some(vec!["claude-opus-4-6".to_string()]);
            let to: Vec<Resolved> = list(input, "routes")
                .iter()
                .map(|r| routes::resolve(&route(r), &connections, connections.first(), &listed))
                .collect();
            let panel = panel().expect("a panel");
            // The plans' apps that an API key pays for, where that is asked.
            let (priced, plan) = match input.get("byKey") {
                Some(_) => routes::budgetable_where(&panel, &to, &|on| all(input, "byKey").contains(&on.provider)),
                None => routes::budgetable(&panel, &to),
            };
            json!([priced, plan])
        }
        "campaign" => {
            let r = route(field(input, "route"));
            let step = connection(maybe(input, "step")).expect("a step");
            let own = [("worker".to_string(), "c5".to_string())];
            json!([
                of(&routes::in_campaign(&r, &step, text(input, "pinned"))),
                of(&routes::on_device(&r, "scout", &own)),
                of(&routes::on_device(&r, "worker", &own)),
            ])
        }
        "seen" => {
            let seen = routes::read_seen(maybe(input, "text"));
            let now: Vec<(String, String)> = list(input, "now").iter().map(|p| (word(&p[0]), word(&p[1]))).collect();
            let changed = routes::changed(&seen, text(input, "profile"), &now);
            json!({
                "kept": routes::write_seen(&seen).expect("what was seen"),
                "changed": changed.iter().map(|(r, then, now)| format!("{r} {then} {now}")).collect::<Vec<_>>(),
            })
        }
        op => unasked(op),
    }
}

// ---- crew-schedules --------------------------------------------------------------------------------------------------

fn scheduled(input: &Value) -> Value {
    let all = schedules::read(maybe(input, "text"));
    let kept = |all: &[Schedule]| schedules::write(all).expect("schedules");
    let yes = all.iter().enumerate().filter(|(i, _)| *i != 1).fold(Confirmed::default(), |mut yes, (_, s)| {
        yes.0.retain(|(id, _)| *id != s.id);
        yes.0.push((s.id.clone(), schedules::print(s)));
        yes
    });
    let ids = |all: &[Schedule]| all.iter().map(|s| s.id.as_str()).collect::<Vec<_>>().join(",");
    let due = ["d", "5f0c-desk"].iter().flat_map(|d| {
        [0_i64, 7_199_995, 105_400_000, 1_764_892_800_000].map(|now| {
            let due = schedules::due(&all, now, d, &yes, &|s| s.id == "r");
            format!("{}|{}", ids(&due.run), ids(&due.skipped))
        })
    });
    let mut other = Confirmed::default();
    for s in &all {
        other.0.retain(|(id, _)| *id != s.id);
        other.0.push((s.id.clone(), "0f1e".to_string()));
    }
    let here =
        ["d", "other", "", "5f0c-desk"].map(|d| marks(all.iter().map(|s| schedules::confirmed_here(s, d, &yes))));
    let righted = [0, 9, 1_764_720_000_000_i64]
        .map(|now| kept(&all.iter().map(|s| schedules::righted(s, now)).collect::<Vec<_>>()));
    let forgotten = ["d", " ", ""].map(|d| ids(&schedules::forget(&all, d)));
    let before = [("p".to_string(), 4), ("q".to_string(), 59)];
    let ahead = [-9, 0, 99, 1_764_720_000_000_i64].iter().flat_map(|now| {
        ["d", "5f0c-desk"].map(|d| {
            let ahead = schedules::ahead(&all, *now, d, &before);
            ahead.iter().map(|(id, ticks)| format!("{id} {ticks}")).collect::<Vec<_>>().join(",")
        })
    });
    json!({
        "ahead": ahead.collect::<Vec<_>>(),
        "changed": marks(all.iter().map(|s| schedules::confirmed_here(s, &s.desk, &other))),
        "kept": kept(&all),
        "next": all.iter().map(Schedule::next_at).collect::<Vec<_>>(),
        "print": all.iter().map(schedules::print).collect::<Vec<_>>(),
        "card": all.iter().map(schedules::card).collect::<Vec<_>>(),
        "here": here,
        "due": due.collect::<Vec<_>>(),
        "forgotten": forgotten,
        "righted": righted,
        "ran": all.first().map(|s| kept(&[schedules::ran(s, 9, "conv")])),
    })
}

/// `crew-schedules`: the crews that start by themselves.
pub fn crew_schedules(input: &Value) -> Value {
    match text(input, "op") {
        "file" => json!({ "ok": scheduled(input) }),
        "report" => {
            let log = crew_log::read(text(input, "log"));
            json!([true, false].map(|live| schedules::report(&crew_fold::fold(&log, live))))
        }
        "reported" => {
            let run: AiSession = kotlinx::decode(text(input, "run"), &chat::SESSION_JSON).expect("a run");
            let after = schedules::reported(&run, "Found.", 77);
            json!([schedules::owed(&run), kotlinx::encode(&after, &chat::SESSION_JSON).expect("written")])
        }
        "goes-on" => {
            let run: AiSession = kotlinx::decode(text(input, "run"), &chat::SESSION_JSON).expect("a run");
            json!([schedules::is_run(&run), schedules::owed(&run), schedules::REPORT, schedules::NOT_YOURS])
        }
        "rhythm" => json!(schedules::rhythm(maybe(input, "words"))),
        "ahead-ticks" => json!(schedules::AHEAD_TICKS),
        "rhythm-words" => json!(schedules::rhythm_words(int(input, "minutes"))),
        "confirmed" => {
            json!(schedules::write_confirmed(&schedules::read_confirmed(maybe(input, "text"))).expect("yeses"))
        }
        op => unasked(op),
    }
}

// ---- crew-review -----------------------------------------------------------------------------------------------------

/// `crew-review`: what a crew wrote, kept and undone.
pub fn crew_review(input: &Value) -> Value {
    let kept = |all: &[CrewWrite]| crew_review::write(all).expect("writes");
    let base = || crew_review::read(maybe(input, "base")).swap_remove(0);
    let one = |w: Option<&CrewWrite>| json!(w.map(|w| kept(std::slice::from_ref(w))));
    match text(input, "op") {
        "file" => {
            let all = crew_review::read(maybe(input, "text"));
            let decided = [1, 2, 3].map(|n| kept(&crew_review::decide(&all, n, crew_review::UNDONE, "said so")));
            let numbers = |ws: &[&CrewWrite]| ws.iter().map(|w| w.n.to_string()).collect::<Vec<_>>().join(",");
            json!({
                "kept": kept(&all),
                "settled": kept(&crew_review::settle(&all)),
                "decided": decided,
                "rate": crew_review::keep_rate(&all)
                    .iter()
                    .map(|(role, (kept, of))| format!("{role} {kept}/{of}"))
                    .collect::<Vec<_>>(),
                "tasks": crew_review::by_task(&all)
                    .iter()
                    .map(|(task, ws)| format!("{task} {}", numbers(ws)))
                    .collect::<Vec<_>>(),
                "is": all.iter().map(|w| format!("{} {}", w.pending(), w.tainted())).collect::<Vec<_>>(),
            })
        }
        "memory" => {
            let w = crew_review::memory(&base(), maybe(input, "before"), maybe(input, "after"));
            let undone = w.iter().flat_map(|w| {
                all(input, "later").into_iter().map(|now| json!(crew_review::undo_memory(w, Some(&now))))
            });
            json!({ "write": one(w.as_ref()), "undone": undone.collect::<Vec<_>>() })
        }
        "whole" => {
            let w = crew_review::file(&base(), maybe(input, "before"), maybe(input, "after"));
            let undone = w.iter().flat_map(|w| {
                list(input, "now").iter().map(|now| match crew_review::undo_file(w, now.as_str()) {
                    Ok(was) => json!([was]),
                    Err(why) => json!(why),
                })
            });
            json!({ "write": one(w.as_ref()), "undone": undone.collect::<Vec<_>>() })
        }
        "playbook" => {
            let book = |t: &str| kotlinx::decode::<Playbook>(t, &LENIENT).expect("a playbook");
            let (before, after) = (maybe(input, "before").map(book), maybe(input, "after").map(book));
            let w = crew_review::playbook(&base(), before.as_ref(), after.as_ref()).expect("a playbook writes");
            let undone = w.iter().flat_map(|w| {
                all(input, "now").into_iter().map(|now| match crew_review::undo_playbook(w, &book(&now)) {
                    Ok(was) => json!([kotlinx::encode(&was, &LENIENT).expect("a playbook")]),
                    Err(why) => json!(why),
                })
            });
            json!({ "write": one(w.as_ref()), "undone": undone.collect::<Vec<_>>() })
        }
        "book" => {
            let w = crew_review::book(&base(), maybe(input, "before"), maybe(input, "after")).expect("a book writes");
            let undone = w.iter().filter(|w| w.kind == crew_review::BOOK).flat_map(|w| {
                list(input, "now").iter().map(|now| match crew_review::undo_book(w, now.as_str(), 9) {
                    Ok(was) => json!([was]),
                    Err(why) => json!(why),
                })
            });
            json!({
                "write": one(w.as_ref()),
                "undone": undone.collect::<Vec<_>>(),
                "chapters": w.as_ref().map(crew_review::chapters),
            })
        }
        "before-it" => {
            let all = crew_review::read(maybe(input, "text"));
            let row = |w| all.iter().map(|o| json!(crew_review::after(w, o))).collect::<Vec<_>>();
            json!(all.iter().map(row).collect::<Vec<_>>())
        }
        "targets" => {
            let tool = text(input, "tool");
            let to = |r: &String| review_targets::target(tool, r).map(|(path, kind)| [path, kind.to_string()]);
            json!(all(input, "resources").iter().map(to).collect::<Vec<_>>())
        }
        "on" => {
            json!(review_targets::resources(text(input, "tool"), &on(input), Some(vec!["claimed".to_string()])))
        }
        "lists" => {
            let mut why: Vec<String> = Vec::new();
            for (said, tools) in review_targets::UNREVIEWED {
                why.extend(tools.iter().map(|tool| format!("{tool}: {said}")));
            }
            why.sort();
            json!([review_targets::REVIEWED, why, review_targets::NOT_AFTER_OUTSIDE])
        }
        "outside" => json!(review_targets::outside_refusal(text(input, "tool"), &all(input, "outside"))),
        op => unasked(op),
    }
}
