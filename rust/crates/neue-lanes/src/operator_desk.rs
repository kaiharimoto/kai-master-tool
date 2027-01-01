//! R6.8a's lanes of what the operator lets be done and reads of the desk, in the shapes `ParityOperatorDesk.kt` wrote Kotlin's
//! answers: `operator-tools`, `operator-reach`, `operator-door`, `operator-files`, `operator-scripts`, `operator-sight` and
//! `operator-updates`.

use std::collections::BTreeSet;

use crate::sums::hex_text;
use neue_core::ai::tool_spec::{ToolGroup, ToolSpec};
use neue_core::background::{self, Thrown};
use neue_core::duel::lounge::lounge_gate;
use neue_core::files::{data_tree, path_scrub};
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::json::{self, Element, Object};
use neue_core::kotlin;
use neue_core::kotlinx::{self, Config, Map};
use neue_core::operator::desk_sight::{self, ShotBox, ShotDiff, SightNode};
use neue_core::operator::operator_door::{self, Knock, TokenLockout};
use neue_core::operator::operator_log::OperatorAlive;
use neue_core::operator::unattended::{self, Outcome, WindowsRollback, WindowsUpdate};
use neue_core::operator::{
    operator_files, operator_lock, operator_prefs_view, operator_probe, operator_reach, operator_tools, tunnel_health,
};
use neue_core::perf::class_archive::{self, Seen, State, Step, Tried};
use neue_core::perf::memory_guard::{self, Act, Limits, Memory, MemoryRise, Scene};
use neue_core::perf::rest_give_back_plan::{self, Flags};
use neue_core::stored::generated::{AiPrefs, OperatorPrefs};
use neue_core::update::github_release_api;
use neue_core::update::mac_install::{self, Check};
use neue_core::update::release_track::Release;
use neue_core::update::update_checker::{self, UpdateStatus};
use neue_parity::double_bits;
use serde_json::{Value, json};

use crate::course::{field, flag, int, list, long, maybe, size, text, word, words};

const LENIENT: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

pub(crate) fn held(t: &str) -> String {
    format!("{} {}", hex_text(t), kotlin::length(t))
}

fn unasked(op: &str) -> ! {
    panic!("no such question: {op}")
}

pub(crate) fn object(t: &str) -> Object {
    match json::parse_strict(t) {
        Ok(Element::Object(o)) => o,
        other => panic!("no object: {other:?}"),
    }
}

/// What may be null.
pub(crate) fn whole(v: &Value) -> Option<i64> {
    v.as_i64()
}

fn number(v: &Value) -> i32 {
    i32::try_from(v.as_i64().expect("a whole number")).expect("an Int")
}

// ---- operator-tools --------------------------------------------------------------------------------------------------

fn group(g: ToolGroup) -> &'static str {
    if g == ToolGroup::App { "APP" } else { "another" }
}

/// What Kotlin tells Claude of the improvements it finds: to write them into the app's public repository, whoever's app it is. Ours says so only
/// where that repository is in Claude's workspace (LATER 78).
const KOTLINS_IMPROVEMENTS: &str = "Write each one down as an entry in docs/IMPROVEMENTS.md in the kai-master-tool repository (what happened, the change, size, release). If you cannot reach the repository, say each one in a desk_note starting \"Improvement:\".";

/// Where Claude begins: ours by what it is asked, Kotlin's with the crashes whatever it is asked (B1771).
const OUR_START: &str = r#"Start from what the owner asks. How last night went and what waits for them: desk_report, then desk_runs with the crew's id. Anything of their decks, cards, siding, legality, lessons or guide: desk_ai_tool, whose about: "all" lists Ai's tools. What runs now: desk_status. Nothing asked: desk_digest, what happened since you last looked. A crash: desk_crashes, every crash kept, one line a fingerprint, with whether a release fixed it or it came back. A new or returned fingerprint: read its newest entry (desk_crashes with its id), then the log around it. To see"#;
const KOTLINS_START: &str = "Start with desk_crashes: every crash kept, one line a fingerprint, with whether a release fixed it or it came back. A new or returned fingerprint: read its newest entry (desk_crashes with its id), then the log around it. Then desk_status. To see";

/// What is said otherwise since a Claude who had never seen the app was given these words and nothing else (B1767 to B1771): ours, and what
/// Kotlin says in its place. Each tool's has to be there, so that none is put back where nothing was changed.
const SINCE: &[(&str, &str, &str)] = &[
    (
        operator_tools::GUIDE,
        " Only the owner's own press puts a guide on their site or takes it down: make it ready, and tell them.",
        "",
    ),
    (operator_tools::STATUS, "their reasons. Pages", "their reasons. Start here. Pages"),
    (operator_tools::CRASHES, "Where a crash is asked about, begin here.", "Start every diagnosis here."),
    (
        operator_tools::DIGEST,
        "For your own check-in; what the owner asks of last night is in desk_report.",
        "Read it first at each check-in.",
    ),
    (
        operator_tools::RUNS,
        "a campaign's journal, why a crew's run is over, and what the crew wrote, each with the n that desk_crew keep and undo take;",
        "a campaign's journal;",
    ),
    (
        operator_tools::AI_TOOL,
        "Everything of decks, cards, siding, legality, lessons and the guide is done with them: `about`: \"all\" lists them, `about`: \"<name>\" says what one takes, and neither runs anything.",
        "Ai's tools and their inputs are Ai's catalogue.",
    ),
    (
        operator_tools::CREW,
        "(look-only 30 minutes, study 60 minutes, free-hand 60 minutes, overnight 480 minutes), a budget of `minutes` and",
        "(look-only, study, free-hand, overnight), an optional `minutes` budget and",
    ),
    (
        operator_tools::CREW,
        " It works with the deck open in the builder (Ai's open_deck opens another), and minutes are the one budget set here.",
        "",
    ),
    (
        operator_tools::CREW,
        "(`conversation`, `n`: desk_runs with that id lists them), decided once.",
        "(`conversation`, `n`).",
    ),
];
/// The same of an input.
const SINCE_IN: &[(&str, &str, &str)] = &[
    (operator_tools::AI_TOOL, "Not needed with page_of or about.", "Not needed with page_of."),
    (
        operator_tools::AI_TOOL,
        r#""about":{"type":"string","description":"Runs nothing: \"all\" for the names of Ai's tools with a line each, or one tool's name for all its words and its input."},"#,
        "",
    ),
    (operator_tools::CREW, "a clock budget in minutes; the preset's own without it.", "a clock budget in minutes."),
];

fn put_back(name: &str, words: &str, since: &[(&str, &str, &str)]) -> String {
    since.iter().filter(|(of, ..)| *of == name).fold(words.to_string(), |words, (_, ours, kotlins)| {
        assert!(words.matches(ours).count() == 1, "{name} no longer says: {ours}\n{words}");
        words.replace(ours, kotlins)
    })
}

/// `OperatorTools.INSTRUCTIONS`: ours, with those words put back.
fn instructions_as_kotlin() -> String {
    let (before, rest) = operator_tools::INSTRUCTIONS.split_once("Write each one down: ").expect("it says how");
    let (_, after) = rest.split_once("write nothing to that repository.").expect("its end");
    let before = before.replace(OUR_START, KOTLINS_START);
    assert!(before.contains(KOTLINS_START), "where it starts is said otherwise");
    format!("{before}{KOTLINS_IMPROVEMENTS}{after}")
}

/// `operator-tools`.
pub fn operator_tools(input: &Value) -> Value {
    let said = |t: &ToolSpec| {
        let schema = json::to_text(&Element::Object(t.schema.clone()));
        let schema = put_back(&t.name, &schema, SINCE_IN);
        json!([
            t.name,
            held(&put_back(&t.name, &t.description, SINCE)),
            held(&schema),
            group(t.group),
            t.destructive,
            t.read_only,
            t.phase
        ])
    };
    let names = |all: Vec<ToolSpec>| all.into_iter().map(|t| t.name).collect::<Vec<_>>();
    match text(input, "op") {
        "tool" => {
            let name = text(input, "name");
            let served = operator_tools::served();
            let mut of = served.iter().filter(|t| t.name == name);
            // The one departure (improvement 28): what Kotlin's desk_action cannot do, said at its description's end.
            let mut tool = of.next().expect("a tool").clone();
            if tool.name == operator_tools::ACTION {
                tool.description =
                    tool.description.strip_suffix(operator_tools::PALETTE).expect("it says so").to_string();
            }
            // And two more: that a connection's model may be chosen (improvement 2), and a note that is not marked as destructive (improvement 7).
            if tool.name == operator_tools::SET_PREFS {
                tool.description =
                    tool.description.strip_suffix(operator_tools::MODELS).expect("it says so").to_string();
            }
            tool.destructive |= tool.name == operator_tools::NOTE;
            let answer = said(&tool);
            assert!(of.next().is_none(), "{name} is served twice");
            answer
        }
        "named" => json!([
            names(operator_tools::all()),
            names(operator_tools::operate()),
            // Kotlin's is 12: `about` of desk_ai_tool came after it.
            operator_tools::CONTRACT - 1,
            operator_tools::REQUEST_ID,
            held(&instructions_as_kotlin())
        ]),
        op => unasked(op),
    }
}

// ---- operator-reach --------------------------------------------------------------------------------------------------

fn action(name: &str) -> DeskAction {
    *DeskAction::ENTRIES.iter().find(|a| a.name() == name).expect("an action")
}

fn prefs(t: &str) -> AiPrefs {
    kotlinx::decode(t, &LENIENT).expect("settings")
}

/// `operator-reach`: how each call stands, and what is refused whoever asks.
pub fn operator_reach(input: &Value) -> Value {
    match text(input, "op") {
        "fixed" => json!([
            operator_reach::REFUSED_AI_PREFS,
            operator_reach::REFUSED_SYNC_PREFS,
            operator_reach::REFUSED_LOUNGE_PREFS,
            operator_reach::PYTHON,
            operator_reach::OWN_WORDS,
            operator_prefs_view::WITHHELD
        ]),
        "call" => {
            let tool = text(input, "tool");
            let each = words(input, "inputs").into_iter().map(|i| {
                let reach = operator_lock::reach_of(tool, &object(&i));
                json!([reach.name(), operator_lock::acts(reach)])
            });
            json!([each.collect::<Vec<_>>()])
        }
        "actions" => {
            let each = words(input, "names").into_iter().map(|n| {
                let a = action(&n);
                json!([
                    operator_lock::action_changes(Some(a)),
                    operator_reach::action_refusal(a, true),
                    operator_reach::action_refusal(a, false)
                ])
            });
            json!([each.collect::<Vec<_>>()])
        }
        "unknown action" => json!([operator_lock::action_changes(None)]),
        "ai tool" => {
            let tool = text(input, "tool");
            let each = words(input, "inputs").into_iter().map(|i| {
                let i = object(&i);
                json!([operator_lock::ai_tool_changes(tool, &i), operator_reach::tool_refusal(tool, &i)])
            });
            json!([each.collect::<Vec<_>>()])
        }
        "looks" => {
            let looks = DeskAction::ENTRIES.iter().filter(|a| operator_lock::LOOKS.contains(a));
            json!(looks.map(|a| a.name()).collect::<Vec<_>>())
        }
        "patch" => {
            let (now, patch) = (object(text(input, "now")), object(text(input, "patch")));
            let said = |o: &Object| json::to_text(&Element::Object(o.clone()));
            let made = operator_reach::apply(&now, &patch);
            let decoded = made.clone().unwrap_or_else(|_| now.clone());
            let merged = operator_reach::merge(&Element::Object(now.clone()), &Element::Object(patch.clone()));
            let mut call = Object::default();
            call.put("patch", Element::Object(patch.clone()));
            json!([
                made.as_ref().ok().map(said),
                made.as_ref().err(),
                operator_reach::refusal(&patch),
                json::to_text(&merged),
                operator_reach::unkept(&patch, &now, ""),
                operator_reach::unkept(&patch, &decoded, ""),
                operator_lock::prefs_change(Some(&patch)),
                operator_lock::reach_of(operator_tools::SET_PREFS, &call).name(),
            ])
        }
        "patch of nothing" => {
            let under: Vec<Value> = operator_reach::REFUSED_UNDER.iter().map(|(p, of)| json!([p, of])).collect();
            json!([operator_lock::prefs_change(None), operator_reach::OWN, operator_reach::REFUSED_PREFS, under])
        }
        "widening" => json!(operator_reach::widening(&prefs(text(input, "before")), &prefs(text(input, "after")))),
        "redact" => json!(operator_prefs_view::redact(text(input, "text"))),
        "shell" => {
            let providers: Vec<Option<&str>> = list(input, "providers")[0]
                .as_array()
                .map(|p| p.iter().map(Value::as_str).collect())
                .expect("providers");
            json!(operator_reach::shell_refusal(&providers, "This crew"))
        }
        op => unasked(op),
    }
}

// ---- operator-door ---------------------------------------------------------------------------------------------------

fn steps(input: &Value) -> Vec<(String, i64)> {
    list(input, "steps")[0]
        .as_array()
        .expect("steps")
        .iter()
        .map(|s| (word(&s[0]), s[1].as_i64().expect("a time")))
        .collect()
}

fn crowd() -> Value {
    let max = i64::try_from(TokenLockout::MAX).expect("few");
    let mut many = TokenLockout::new(1, 10, 100);
    (0..=max).for_each(|n| many.failed(&format!("n{n}"), n));
    let first = [0, 1, 3_996, 3_997, 4_096].map(|n| many.wait_ms(&format!("n{n}"), 4_096));
    let mut crowd = TokenLockout::new(2, 1_000_000, 100);
    (0..=max).for_each(|n| crowd.failed(&format!("n{n}"), 5));
    crowd.failed("n0", 6);
    crowd.failed("n2", 6);
    let second = ["n0", "n2"].map(|n| crowd.wait_ms(n, 6));
    json!([first, second])
}

/// `operator-door`.
pub fn operator_door(input: &Value) -> Value {
    match text(input, "op") {
        "fixed" => {
            json!([operator_probe::PATH, operator_probe::CLOSED, tunnel_health::REGISTERED, tunnel_health::LOST])
        }
        "knock" => {
            let k = Knock {
                peer: text(input, "peer"),
                forwarded: maybe(input, "forwarded"),
                origin: maybe(input, "origin"),
                authorization: maybe(input, "auth"),
            };
            let given = OperatorPrefs {
                on: true,
                door: flag(input, "door"),
                only_claude: flag(input, "only"),
                ..kotlinx::constant("{}")
            };
            let mut asked = Vec::new();
            let v = operator_door::knock(&k, maybe(input, "token"), &given, |a| {
                asked.push(a.to_string());
                long(input, "wait")
            });
            json!([v.status, v.way.word(), v.address, v.why, v.open(), v.bad_token(), asked])
        }
        "claude" => json!(operator_door::claude(lounge_gate::parse(text(input, "ip")).expect("an address"))),
        "in range" => {
            let bytes = |key: &str| -> Vec<u8> {
                list(input, key).iter().map(|b| u8::try_from(number(b)).expect("a byte")).collect()
            };
            let (ip, base) = (bytes("ip"), bytes("base"));
            json!([(-1..=33).map(|n| operator_door::in_range(&ip, &base, n)).collect::<Vec<_>>()])
        }
        "same" => json!(operator_door::same(text(input, "a"), text(input, "b"))),
        "host" => {
            let typed = text(input, "typed");
            let port = i32::try_from(kotlin::length(typed) * 97).expect("short");
            let kept = OperatorPrefs { hostname: typed.to_string(), port, ..kotlinx::constant("{}") }.sanitised();
            json!([
                operator_door::host(typed),
                operator_door::connector_url(typed),
                operator_probe::url(typed, "n0"),
                [json!(kept.hostname), json!(kept.port)]
            ])
        }
        "bearer" => {
            let auth = maybe(input, "auth");
            json!([operator_door::bearer(auth, "x"), operator_door::bearer(auth, "")])
        }
        "told" => json!([
            operator_probe::answer("n0"),
            operator_door::local_url(47617),
            operator_door::add_command(48000, "made-up"),
            operator_door::CLAUDE_RANGE
        ]),
        "probe" => {
            let status = whole(field(input, "status")).map(|s| i32::try_from(s).expect("a status"));
            let p = operator_probe::read(
                status,
                maybe(input, "body"),
                maybe(input, "error"),
                "n0",
                text(input, "host"),
                47617,
            );
            json!([p.verdict.name(), p.words, operator_probe::unnamed(&p.words, text(input, "host"))])
        }
        "lockout" => {
            let mut l = whole(field(input, "limit")).map_or_else(TokenLockout::default, |limit| {
                TokenLockout::new(usize::try_from(limit).expect("a limit"), long(input, "window"), long(input, "waits"))
            });
            let each = steps(input).into_iter().map(|(a, t)| {
                if let Some(a) = a.strip_prefix('?') {
                    l.wait_ms(a, t)
                } else {
                    l.failed(&a, t);
                    l.wait_ms(&a, t)
                }
            });
            json!([each.collect::<Vec<_>>()])
        }
        "crowd" => crowd(),
        "tunnel" => {
            let mut up = BTreeSet::new();
            let each = words(input, "lines").into_iter().map(|l| {
                let next = tunnel_health::next(&up, &l)?;
                up.clone_from(&next);
                Some(next)
            });
            json!([each.collect::<Vec<_>>()])
        }
        op => unasked(op),
    }
}

// ---- operator-files --------------------------------------------------------------------------------------------------

fn paged(which: i32) -> String {
    let long = "0123456789".repeat(2_940);
    match which {
        0 => String::new(),
        1 => "short".to_string(),
        2 => long[..14_700].to_string(),
        3 => long[..14_701].to_string(),
        4 | 5 => long,
        _ => "\u{e9}\u{1f0cf}".repeat(6_000),
    }
}

/// `operator-files`.
pub fn operator_files(input: &Value) -> Value {
    match text(input, "op") {
        "fixed" => json!([
            operator_files::through_the_inbox(),
            operator_files::REFUSED_FOLDERS,
            operator_files::PAGE,
            data_tree::ROOT,
            data_tree::HIDDEN,
            path_scrub::SEGMENTS
        ]),
        "open" => {
            let typed = text(input, "path");
            let n = operator_files::normalise(typed);
            let refused = n.as_ref().ok().map(|p| operator_files::refusal(p));
            json!([n.as_ref().ok(), n.as_ref().err(), refused.flatten(), operator_files::refusal(typed)])
        }
        "page" => {
            let p = operator_files::page(&paged(int(input, "which")), int(input, "offset"), text(input, "more"));
            let units: Vec<u16> = p.encode_utf16().collect();
            let end = units[units.len().saturating_sub(70)..].iter().filter(|u| **u < 0x80);
            json!([held(&p), String::from_utf16_lossy(&end.copied().collect::<Vec<_>>())])
        }
        "tree" => {
            let rel = text(input, "rel");
            json!([
                data_tree::visible(rel),
                data_tree::id_of(rel),
                data_tree::rel_of(rel),
                data_tree::rel_of(&format!("data/{rel}")),
                data_tree::rel_of(&format!("data{rel}"))
            ])
        }
        "scrub" => {
            let folders: Vec<(String, String)> =
                list(input, "folders").iter().map(|f| (word(&f[0]), word(&f[1]))).collect();
            json!(path_scrub::PathScrub::new(&folders).scrub(text(input, "text")))
        }
        "addresses" => json!(path_scrub::addresses(text(input, "text"))),
        "forms" => json!(path_scrub::forms(text(input, "path"))),
        op => unasked(op),
    }
}

// ---- operator-scripts ------------------------------------------------------------------------------------------------

fn log_read(log: Option<&str>, version: &str) -> Value {
    let said = |o: &Outcome| json!([o.word, o.version, o.line]);
    json!([
        unattended::outcomes(log).iter().map(said).collect::<Vec<_>>(),
        unattended::last(log).as_ref().map(said),
        unattended::first_start(log, version),
        unattended::started_at(log, version)
    ])
}

fn script(op: &str, a: &[Value]) -> Value {
    let t = |i: usize| a[i].as_str().expect("text");
    let n = |i: usize| a[i].as_i64().expect("a number");
    match op {
        "windows" => json!([unattended::windows(&WindowsUpdate {
            new_msi: t(0),
            kept_msi: a[1].as_str(),
            exe: t(2),
            alive: t(3),
            version: t(4),
            from: t(5),
            log: t(6),
            pid: n(7),
            quit: t(8),
            server: a[9].as_bool().expect("a flag"),
        })]),
        "rollback" => json!([unattended::windows_rollback(&WindowsRollback {
            new_msi: t(0),
            kept_msi: t(1),
            exe: t(2),
            version: t(3),
            to: t(4),
            log: t(5),
            pid: n(6),
            why: t(7),
            quit: t(8),
        })]),
        "manual" => json!([unattended::windows_manual(t(0), a[1].as_str(), n(2), t(3), t(4))]),
        "restart" => json!([unattended::windows_restart(t(0), n(1), t(2), t(3))]),
        "sh restart" => {
            let command: Vec<String> = a[0].as_array().expect("words").iter().map(word).collect();
            json!([unattended::sh_restart(&command, n(1), t(2))])
        }
        "keeper" => json!([
            unattended::windows_keeper(t(0), t(1)),
            unattended::mac_agent(t(0), t(1)),
            mac_install::hold_sh(t(1)),
            mac_install::quote(t(0))
        ]),
        "mac" => {
            let check = a[4].as_array().map(|c| Check {
                alive: word(&c[0]),
                version: word(&c[1]),
                from: word(&c[2]),
                report: word(&c[3]),
                seconds: number(&c[4]),
                server: c[5].as_bool().expect("a flag"),
            });
            let ours = mac_install::script(t(0), t(1), n(2), t(3), check.as_ref(), a[5].as_str());
            json!([mac_install::as_kotlin_writes(&ours)])
        }
        op => unasked(op),
    }
}

/// `operator-scripts`: every script byte for byte, and what is read off the update log and the releases' notes.
pub fn operator_scripts(input: &Value) -> Value {
    if let Some(args) = input.get("args").and_then(Value::as_array) {
        return script(text(input, "op"), args);
    }
    match text(input, "op") {
        "fixed" => json!([
            unattended::ALIVE_SECONDS,
            unattended::SERVER_SECONDS,
            unattended::CRASHES_TO_ROLL_BACK,
            unattended::CRASH_WINDOW_MS,
            unattended::UPDATES,
            unattended::LOG,
            unattended::KEEP,
            unattended::INSTALLING,
            unattended::ALIVE,
            unattended::INSTALLED,
            unattended::ROLLED_BACK,
            unattended::FAILED,
            unattended::STARTED,
            unattended::HOLD,
            unattended::HOLD_MINUTES,
            unattended::SHUTDOWN_MINUTES,
            unattended::WAIT_CEILING,
            unattended::TASK,
            unattended::AGENT,
            unattended::MINUTES,
            unattended::QUIT,
            mac_install::HOLD,
            mac_install::REHOLD
        ]),
        "task" => json!(unattended::windows_task(text(input, "keeper"), text(input, "start"))),
        "bundle" => json!(mac_install::bundle_of(text(input, "command"))),
        "log" => log_read(maybe(input, "log"), text(input, "version")),
        "kept" => {
            let name = words(input, "name").join("-");
            let kept = unattended::kept_name(&name, "msi");
            json!([unattended::kept_version(&name), kept.split('-').collect::<Vec<_>>()])
        }
        "crashes" => {
            let crashes: Vec<(i64, String)> = list(input, "crashes")[0]
                .as_array()
                .expect("crashes")
                .iter()
                .map(|c| (c[0].as_i64().expect("a time"), word(&c[1])))
                .collect();
            json!(unattended::crash_rollback(whole(field(input, "from")), text(input, "version"), &crashes))
        }
        "needs server" => {
            let before = whole(field(input, "at")).map(|server_at| OperatorAlive {
                version: "1".to_string(),
                at: 1,
                port: 0,
                server_at,
            });
            let on = flag(input, "on");
            json!([unattended::needs_server(on, before.as_ref()), unattended::alive_seconds(on)])
        }
        "schema" => json!(unattended::schema_change(text(input, "notes"))),
        "schemas" => {
            let notes = list(input, "notes")[0].as_array().expect("notes").iter().map(|n| (word(&n[0]), word(&n[1])));
            let found = unattended::schema_changes(&Map(notes.collect()), text(input, "from"), text(input, "to"));
            json!({ "ok": [found.iter().map(|(v, l)| json!([v, l])).collect::<Vec<_>>()] })
        }
        "margin" => json!(kotlin::trim_margin(text(input, "text"))),
        "busy" => json!(unattended::busy_words(&words(input, "busy"))),
        "begins" => {
            let (words, folder) = unattended::windows_begins(text(input, "path"));
            json!([words, folder])
        }
        "started" => json!([
            unattended::started_line("1.2.9", 77),
            unattended::forced_line(77),
            mac_install::waiting_line("1.2.9", "1.2.8")
        ]),
        op => unasked(op),
    }
}

// ---- operator-sight --------------------------------------------------------------------------------------------------

fn boxed(v: &Value) -> ShotBox {
    ShotBox { x: number(&v[0]), y: number(&v[1]), w: number(&v[2]), h: number(&v[3]) }
}

fn unboxed(b: ShotBox) -> Value {
    json!([b.x, b.y, b.w, b.h])
}

fn node(v: &Value) -> SightNode {
    SightNode {
        role: word(&v[0]),
        name: word(&v[1]),
        description: word(&v[2]),
        states: v[3].as_array().expect("states").iter().map(word).collect(),
        bounds: v[4].is_array().then(|| boxed(&v[4])),
        children: v[5].as_array().expect("children").iter().map(node).collect(),
    }
}

fn picture(w: usize, h: usize, blocks: &Value) -> Vec<u32> {
    let mut px = vec![0xff20_4060_u32; w * h];
    for b in blocks[0].as_array().expect("blocks") {
        let at = |i: usize| usize::try_from(b[i].as_i64().expect("a number")).expect("a size");
        let by = number(&b[4]).cast_unsigned();
        for j in at(1)..h.min(at(1) + at(3)) {
            for i in at(0)..w.min(at(0) + at(2)) {
                px[j * w + i] = px[j * w + i].wrapping_add(by);
            }
        }
    }
    px
}

/// `operator-sight`.
pub fn operator_sight(input: &Value) -> Value {
    match text(input, "op") {
        "sizes" => {
            json!([3, 4].map(|n| desk_sight::compare(&vec![0; n], &vec![0; n], 2, 2, desk_sight::TOLERANCE).is_none()))
        }
        "fixed" => json!([desk_sight::CELL, desk_sight::TOLERANCE, desk_sight::REGIONS, desk_sight::LINES]),
        "inside" => {
            let b = boxed(field(input, "box"));
            let turned = ShotBox { x: 10, y: b.x, w: 30, h: b.w };
            json!([
                ShotBox::inside(b, (100, 60)).map(unboxed),
                ShotBox::inside(turned, (100, 60)).map(unboxed),
                ShotBox { y: 1, h: 2, ..b }.right(),
                ShotBox { x: 1, y: b.x, w: 2, h: b.w }.bottom()
            ])
        }
        "compare" => {
            let dims = list(input, "size");
            let [wide, high] = [0, 1].map(|i| usize::try_from(number(&dims[i])).expect("a size"));
            let a = picture(wide, high, field(input, "a"));
            let mut b = picture(wide, high, field(input, "b"));
            b.truncate(b.len() - size(input, "short"));
            let d = desk_sight::compare(&a, &b, wide, high, int(input, "tolerance"));
            json!(d.map(|d| json!([
                d.changed,
                d.total,
                d.regions.iter().copied().map(unboxed).collect::<Vec<_>>(),
                double_bits(d.fraction()),
                d.words(1.0, 0, 0),
                d.words(1.5, 7, -3)
            ])))
        }
        "words" => {
            let diff =
                |changed: i32, total: i32, regions: &[ShotBox]| ShotDiff { changed, total, regions: regions.to_vec() };
            let at = |x: i32, y: i32, w: i32, h: i32| ShotBox { x, y, w, h };
            json!([
                diff(1, 0, &[]).words(1.0, 0, 0),
                double_bits(diff(1, 3, &[]).fraction()),
                diff(2, 3, &[at(1, 2, 3, 4)]).words(0.333, 5, 6),
                diff(1, 100_000, &[at(0, 0, 9, 9), at(5, 5, 1, 1)]).words(1e12, 0, 0)
            ])
        }
        "tree" => json!(desk_sight::lines(&node(field(input, "root")), maybe(input, "under"))),
        "many" => {
            let child =
                |i: usize| SightNode { role: "text".to_string(), name: format!("n{i}"), ..SightNode::default() };
            let children = (0..size(input, "n")).map(child).collect();
            let lines =
                desk_sight::lines(&SightNode { role: "panel".to_string(), children, ..SightNode::default() }, None);
            json!([lines.len(), lines.last()])
        }
        op => unasked(op),
    }
}

// ---- operator-updates ------------------------------------------------------------------------------------------------

fn released(r: &Release) -> Value {
    let files: Vec<Value> = r.assets.iter().map(|a| json!([a.name, a.url, a.size_bytes])).collect();
    let apk = github_release_api::apk(r);
    json!([
        r.version_name,
        r.tag_name,
        r.notes,
        apk.map(|a| &a.url),
        apk.map(|a| a.size_bytes),
        r.html_url,
        r.pre_release,
        apk.is_some(),
        files
    ])
}

/// What Kotlin's client makes of an answer: none of a 404, a failure of any other refusal.
fn answered<T>(
    input: &Value,
    none: T,
    read: impl FnOnce(&str) -> Result<T, kotlinx::Failure>,
) -> Result<T, Option<String>> {
    match int(input, "status") {
        404 => Ok(none),
        200 => read(text(input, "body")).map_err(|_| Some("unreadable".to_string())),
        status => {
            let words = match status {
                301 => "Moved Permanently",
                403 => "Forbidden",
                _ => "Internal Server Error",
            };
            Err(Some(format!("GitHub returned {status} {words}")))
        }
    }
}

fn latest(input: &Value) -> Result<Option<Release>, Option<String>> {
    answered(input, None, |t| github_release_api::one(t).map(Some))
}

fn thrown(v: &Value) -> Thrown {
    Thrown {
        kind: v[0].as_str().map(str::to_string),
        message: v[1].as_str().map(str::to_string),
        cause: v[2].is_array().then(|| Box::new(thrown(&v[2]))),
    }
}

fn guarded(input: &Value) -> Value {
    const HOUR: i64 = 60 * 60_000;
    let m = list(input, "memory");
    let memory = Memory {
        warned: m[0].as_bool().expect("a flag"),
        noted_at: whole(&m[1]),
        restarts: m[2].as_array().expect("times").iter().filter_map(whole).collect(),
    };
    let limits = memory_guard::limits(16_384, Some(20_000));
    let (mb, free) = (long(input, "mb"), whole(field(input, "free")));
    let acts = [(false, false), (true, false), (true, true), (false, true)].map(|(idle, busy)| {
        let act = memory_guard::decide(mb, limits, Scene { idle, busy }, &memory, 100 * HOUR, free);
        let name = match act {
            Act::None => "NONE",
            Act::Warn => "WARN",
            Act::Note => "NOTE",
            Act::Restart => "RESTART",
        };
        let after = memory_guard::after(&memory, act, 100 * HOUR);
        json!([name, [json!(after.warned), json!(after.noted_at), json!(after.restarts)]])
    });
    json!([acts, memory_guard::past_ceiling(mb, limits, free)])
}

fn state_name(s: State) -> &'static str {
    match s {
        State::None => "NONE",
        State::Loaded => "LOADED",
        State::Writing => "WRITING",
        State::Unused => "UNUSED",
        State::NoBase => "NO_BASE",
        State::Off => "OFF",
    }
}

fn archive(input: &Value) -> Value {
    let state = |input: &Value| {
        let name = text(input, "state");
        *State::ENTRIES.iter().find(|s| state_name(**s) == name).expect("a state")
    };
    match text(input, "op") {
        "archive" => json!(state_name(class_archive::state(&Seen {
            configured: maybe(input, "configured").map(str::to_string),
            sharing: flag(input, "sharing"),
            auto_create: field(input, "auto").as_bool(),
            writes_at_exit: maybe(input, "writes").map(str::to_string),
            file: flag(input, "file"),
            folder: flag(input, "folder"),
        }))),
        "archive steps" => {
            let steps =
                class_archive::steps(&words(input, "names"), "neue-1.2.9.jsa", state(input), flag(input, "off"));
            let said = steps.iter().map(|s| match s {
                Step::Delete(n) => json!(["delete", n]),
                Step::TurnOff(n) => json!(["off", n]),
                Step::TurnOn(n) => json!(["on", n]),
                Step::CheckWritable => json!(["check"]),
            });
            json!([said.collect::<Vec<_>>()])
        }
        "archive line" => {
            let writable = field(input, "writable").as_bool();
            let did =
                if writable == Some(true) { vec!["deleted a".to_string(), "deleted b".to_string()] } else { vec![] };
            let off = flag(input, "off").then_some("the switch");
            let bytes = whole(field(input, "bytes"));
            json!(class_archive::line(state(input), "neue-1.jsa", bytes, off, &did, writable))
        }
        "archive name" => {
            let n = text(input, "name");
            json!([class_archive::ours(n), class_archive::aside_name(n, 77), class_archive::file_name(n)])
        }
        "tried" => {
            let said = |t: &Tried| kotlinx::encode(t, &LENIENT).expect("a text");
            let read = kotlinx::decode::<Tried>(text(input, "text"), &LENIENT).ok();
            json!(read.map(|t| json!([t.has("a1"), said(&t.with("a1")), said(&t.with("new"))])))
        }
        op => unasked(op),
    }
}

/// `operator-updates`.
pub fn operator_updates(input: &Value) -> Value {
    let flags = |key: &str| {
        let f = list(input, key);
        Flags { min_free: number(&f[0]), max_free: number(&f[1]), periodic_ms: f[2].as_i64().expect("a time") }
    };
    let fixed = [rest_give_back_plan::AT_REST, rest_give_back_plan::JDK_DEFAULTS]
        .map(|f| json!([f.min_free, f.max_free, f.periodic_ms]));
    match text(input, "op") {
        "fixed" => json!([
            fixed,
            memory_guard::COMMIT_FLOOR_MB,
            memory_guard::WARN_FLOOR_MB,
            memory_guard::RESTART_FLOOR_MB,
            memory_guard::IDLE_MS,
            memory_guard::NOTE_EVERY_MS,
            memory_guard::LOOP_MAX,
            memory_guard::LOOP_WINDOW_MS,
            MemoryRise::MINUTES,
            MemoryRise::RISE_MB_PER_MIN,
            MemoryRise::HEAP_FLAT_MB,
            rest_give_back_plan::HOLD_MS,
            rest_give_back_plan::MIN_FREE,
            rest_give_back_plan::MAX_FREE,
            rest_give_back_plan::PERIODIC,
            class_archive::PREFIX,
            class_archive::SUFFIX,
            class_archive::OFF_FILE,
            class_archive::OFF_PROPERTY,
            class_archive::KEEP
        ]),
        "asked" => {
            let headers: Vec<Value> = github_release_api::HEADERS.iter().map(|(k, v)| json!([k, v])).collect();
            let urls = [
                github_release_api::latest_url(),
                github_release_api::releases_url(30),
                github_release_api::releases_url(5),
            ];
            json!([urls.map(|u| json!([u, headers]))])
        }
        "releases" => {
            let failed = |why: Option<String>| json!(why);
            let one = latest(input).map_or_else(failed, |r| json!(r.as_ref().map(released)));
            let many = answered(input, Vec::new(), github_release_api::many)
                .map_or_else(failed, |all| json!([all.iter().map(released).collect::<Vec<_>>()]));
            json!([one, many])
        }
        "check" => json!({ "ok": match update_checker::check(latest(input), text(input, "now")) {
            UpdateStatus::UpToDate => json!(["up to date"]),
            UpdateStatus::Available(r) => json!(["available", r.tag_name]),
            UpdateStatus::AvailableWithoutApk(r) => json!(["no apk", r.tag_name]),
            UpdateStatus::Failed(why) => json!(["failed", why]),
        } }),
        "limits" => {
            let Limits { warn_mb, restart_mb, ceiling_mb } =
                memory_guard::limits(long(input, "mb"), whole(field(input, "commit")));
            json!([warn_mb, restart_mb, ceiling_mb])
        }
        "guard" => guarded(input),
        "rise" => {
            let mut m = MemoryRise::default();
            let readings = list(input, "readings")[0].as_array().expect("readings");
            let each = readings.iter().map(|r| {
                let rising = m.add(r[0].as_i64().expect("MB"), r[1].as_i64().expect("MB"));
                json!([rising, m.per_minute()])
            });
            json!([each.collect::<Vec<_>>()])
        }
        "rest" => {
            let steps = match rest_give_back_plan::steps(flags("from"), flags("to")) {
                Ok(steps) => {
                    json!({ "ok": [steps.iter().map(|(k, v)| json!([k, v])).collect::<Vec<_>>()] })
                }
                Err(_) => json!({ "throws": "IllegalArgumentException" }),
            };
            json!([steps, rest_give_back_plan::words(flags("to"))])
        }
        "failed" => json!(background::words(&thrown(field(input, "thrown")))),
        "owned" => json!([github_release_api::OWNER, github_release_api::REPO, github_release_api::BASE_URL]),
        _ => archive(input),
    }
}
