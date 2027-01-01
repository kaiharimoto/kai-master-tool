//! An evening of the person's, whole: what each part does by itself is asked elsewhere, and here what they do together. A server
//! of the test's own is strict about what it is sent, as a provider is, and counts what it gave, so that the traces, the
//! conversations and the crews' logs can be added up against it. The app is ended by force in the middle and opened again.
#![allow(clippy::disallowed_types, clippy::disallowed_methods)] // The server is the test's own, and so is the program it ends.

mod bad_line_tests;
mod campaign_ends_tests;
mod middle_tests;
#[cfg(target_os = "linux")]
pub(crate) mod plans;
mod talking;
#[cfg(target_os = "linux")]
mod whole_night_tests;

use std::collections::{BTreeSet, VecDeque};
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use neue_ai::crews::cut_calls::is_cut;
use neue_ai::remote::standing::Runs as OnPhone;
use neue_core::ai::asked::Said;
use neue_core::ai::chat::{AiSession, ChatTurn, Part};
use neue_core::ai::crew::crew_fold::{self, CrewSnapshot, TaskState};
use neue_core::ai::crew::crew_form::Fields;
use neue_core::ai::crew::crew_log;
use neue_core::ai::crew::run_profile::{CLOCK, FREE_HAND, OVERNIGHT};
use neue_core::ai::crew::{assumptions, crew_carry_on};
use neue_core::ai::playbook::playbook::{self, Play, Playbook};
use neue_core::ai::swarm::campaign::RouteStep;
use neue_core::ai::swarm::keep::keep_journal::{self, JournalOutcome};
use neue_core::ai::swarm::keep::keeper_verdict;
use neue_core::ai::swarm::{plan_admit, swarm_paths};
use neue_core::ai::tool_tiers::DENIED;
use neue_core::ai::trace::run_trace;
use neue_core::kotlinx;
use neue_core::search::card_index::CardIndex;
use neue_core::stored::generated::AiConnection;
use neue_host::{Host, builder};
use neue_kit::fonts::Fonts;
use neue_operator::desk::CrewRuns;
use neue_pages::ai::crews::{self, Engine, Wish};
use neue_pages::ai::setup::secret_name;
use neue_pages::ai::{AiState, apart, hands};
use neue_pages::desk::{Button, Input};
use neue_pages::library;
use neue_pages::tools::Host as Tools;
use neue_profile::DataRoot;
use neue_store::secrets::Secrets;
use serde_json::{Value, json};

use super::crews::Runs;
use super::desk_crews::AtDesk;
use super::table_tests::cards;
use super::whole_tests::door;
use super::{Place, talk};

/// Set for the process that is ended by force: its folder, and where its models are.
const FOLDER: &str = "NEUE_EVENING_FOLDER";
const MODELS: &str = "NEUE_EVENING_MODELS";
/// What it does meanwhile.
const SCENE: &str = "NEUE_EVENING_SCENE";
/// After how many milliseconds it closes.
const CLOSES: &str = "NEUE_EVENING_CLOSES";
/// Where a plan's app is installed, and the connection of the two that is in use.
const PLANS: &str = "NEUE_EVENING_PLANS";
const PLAN_USED: &str = "NEUE_EVENING_PLAN_USED";

/// What a model says to a request, told by how many answers of tools it holds and what else is in it.
type Mind = Arc<dyn Fn(&str, usize) -> Vec<Value> + Send + Sync>;

/// An answer as it would have been, and what is sent instead.
type Bend = Arc<dyn Fn(&str) -> Option<(Vec<u8>, bool)> + Send + Sync>;

/// Models of the test's own behind one door: `/v1/chat/completions` as an OpenAI-like server, `/v1/messages` as Anthropic's.
#[derive(Clone)]
struct Models {
    at: String,
    /// What was wrong with what was asked, as a provider would refuse it.
    wrong: Arc<Mutex<Vec<String>>>,
    asked: Arc<Mutex<Vec<String>>>,
    /// Tokens in and out of the answers that were given whole.
    gave: Arc<AtomicI64>,
    /// How many answers those were.
    given: Arc<AtomicI64>,
    /// How many of the next requests are answered as a provider in trouble does, and where its troubles have got to.
    trouble: Arc<AtomicI64>,
    seed: Arc<AtomicI64>,
    /// What the next requests are refused with, a status and its words each.
    refuses: Arc<Mutex<VecDeque<(u16, &'static str)>>>,
    /// The account is empty: every request is refused with this status and body until it is filled again. How often it was.
    empty: Arc<Mutex<Option<(u16, Value)>>>,
    turned_away: Arc<AtomicI64>,
    /// What becomes of an answer on its way: what is sent in its place, and whether the line is left open after it.
    bends: Arc<Mutex<Option<Bend>>>,
}

/// The last messages of a request, for when it is refused.
fn tail(asked: &Value) -> String {
    let messages = asked["messages"].as_array().cloned().unwrap_or_default();
    messages[messages.len().saturating_sub(5)..]
        .iter()
        .map(|m| take(&m.to_string(), 900))
        .collect::<Vec<_>>()
        .join("\n")
}

fn take(text: &str, n: usize) -> String {
    text.chars().take(n).collect()
}

fn words(text: &str) -> Vec<Value> {
    vec![json!({ "text": text })]
}

#[allow(clippy::needless_pass_by_value)] // It is made where it is handed over.
fn call(name: &str, input: Value) -> Vec<Value> {
    vec![json!({ "name": name, "input": input })]
}

impl Models {
    fn serve(mind: Mind) -> Self {
        let door = TcpListener::bind("127.0.0.1:0").expect("a port");
        let at = format!("http://{}/v1", door.local_addr().expect("its address"));
        let models = Self {
            at,
            wrong: Arc::default(),
            asked: Arc::default(),
            gave: Arc::default(),
            given: Arc::default(),
            trouble: Arc::default(),
            seed: Arc::default(),
            refuses: Arc::default(),
            empty: Arc::default(),
            turned_away: Arc::default(),
            bends: Arc::default(),
        };
        let own = models.clone();
        spawned(move || {
            for who in door.incoming().flatten() {
                let (own, mind) = (own.clone(), mind.clone());
                spawned(move || own.answers(who, &mind));
            }
        });
        models
    }

    fn answers(&self, mut who: TcpStream, mind: &Mind) {
        let mut reads = BufReader::new(who.try_clone().expect("the same line"));
        let (mut path, mut long) = (String::new(), 0usize);
        loop {
            let mut line = String::new();
            if reads.read_line(&mut line).unwrap_or(0) == 0 {
                return;
            }
            if path.is_empty() {
                path = line.split(' ').nth(1).unwrap_or_default().to_string();
            }
            if let Some(n) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                long = n.trim().parse().unwrap_or(0);
            }
            if line.trim().is_empty() {
                break;
            }
        }
        let mut body = vec![0; long];
        if reads.read_exact(&mut body).is_err() {
            return;
        }
        let body = String::from_utf8(body).expect("text");
        let asked: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
        if path.ends_with("/models") {
            let _ = who.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nConnection: close\r\n\r\n{\"data\":[{\"id\":\"lamp\"}]}");
            return;
        }
        let anthropic = path.contains("/messages");
        let (tools, why) = if anthropic { anthropic_is_sound(&asked) } else { openai_is_sound(&asked) };
        self.asked.lock().expect("asked").push(body.clone());
        if let Some(why) = why {
            self.wrong.lock().expect("wrong").push(format!("{why}\n{}", tail(&asked)));
            let said = format!("{{\"error\":{{\"message\":{}}}}}", json!(why));
            let _ = who.write_all(
                format!("HTTP/1.1 400 Bad Request\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{said}", said.len()).as_bytes(),
            );
            return;
        }
        let empty = self.empty.lock().expect("held").clone();
        self.turned_away.fetch_add(i64::from(empty.is_some()), Ordering::SeqCst);
        let once = || self.refuses.lock().expect("refuses").pop_front();
        let refusal =
            empty.or_else(|| once().map(|(status, words)| (status, json!({ "error": { "message": words } }))));
        if let Some((status, said)) = refusal {
            let said = said.to_string();
            let head =
                format!("HTTP/1.1 {status} No\r\nContent-Type: application/json\r\nContent-Length: {}", said.len());
            let _ = who.write_all(format!("{head}\r\nConnection: close\r\n\r\n{said}").as_bytes());
            return;
        }
        let says = mind(&body, tools);
        let id = body.len();
        let stream = if anthropic { anthropic_stream(&says, id) } else { openai_stream(&says, id) };
        let bend = self.bends.lock().expect("held").clone();
        if let Some((said, open)) = bend.and_then(|bend| bend(&stream)) {
            let _ = who.write_all(&said);
            // Until whoever asked lets go of it.
            let mut rest = String::new();
            let _ = open.then(|| reads.read_to_string(&mut rest));
            return;
        }
        if self.trouble.fetch_sub(1, Ordering::SeqCst) > 0 {
            let _ = who.write_all(&in_trouble(self.seed.fetch_add(1, Ordering::SeqCst), anthropic, &stream));
            return;
        }
        let head = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n";
        // Counted before it is sent: an answer is the app's once it arrives.
        let count = i64::try_from(id / 4 + 5).expect("few");
        self.gave.fetch_add(count, Ordering::SeqCst);
        self.given.fetch_add(1, Ordering::SeqCst);
        if who.write_all(format!("{head}{stream}").as_bytes()).is_err() {
            self.gave.fetch_sub(count, Ordering::SeqCst);
            self.given.fetch_sub(1, Ordering::SeqCst);
        }
    }

    fn refused_nothing(&self) {
        let wrong = self.wrong.lock().expect("wrong");
        assert!(wrong.is_empty(), "a provider refuses: {}", wrong.join("\n---\n"));
    }
}

fn spawned(does: impl FnOnce() + Send + 'static) -> thread::JoinHandle<()> {
    thread::Builder::new().name("a test's".into()).spawn(does).expect("a thread")
}

/// The `n`th answer of a provider in trouble: too many requests, overloaded, broken, a stream cut in its middle or before its
/// first word, or one line closed with nothing said. `stream` is what it would have said.
fn in_trouble(n: i64, anthropic: bool, stream: &str) -> Vec<u8> {
    let fails = |status: &str, kind: &str, more: &str| {
        let said =
            json!({ "type": "error", "error": { "type": kind, "message": format!("made-up {kind}") } }).to_string();
        format!(
            "HTTP/1.1 {status}\r\nContent-Type: application/json\r\n{more}Content-Length: {}\r\nConnection: close\r\n\r\n{said}",
            said.len()
        )
    };
    let head = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n";
    let said = match n % 7 {
        0 => fails("429 Too Many Requests", "rate_limit_error", "Retry-After: 0\r\n"),
        1 => format!("{head}{}", &stream[..stream.len() / 2]),
        2 => fails(if anthropic { "529 Overloaded" } else { "503 Service Unavailable" }, "overloaded_error", ""),
        3 => head.to_string(),
        4 => fails("500 Internal Server Error", "api_error", ""),
        5 => String::new(),
        _ => format!("{head}{}", &stream[..stream.len() - stream.len() / 5]),
    };
    said.into_bytes()
}

fn openai_stream(says: &[Value], id: usize) -> String {
    let mut out = String::new();
    for (n, one) in says.iter().enumerate() {
        let delta = one.get("text").map_or_else(
            || {
                json!({ "tool_calls": [{ "index": n, "id": format!("c{n}-{id}"),
                    "function": { "name": one["name"], "arguments": one["input"].to_string() } }] })
            },
            |text| json!({ "content": text }),
        );
        out += &format!("data: {}\n\n", json!({ "choices": [{ "delta": delta }] }));
    }
    let ends = json!({ "choices": [{ "delta": {}, "finish_reason": "stop" }], "usage": { "prompt_tokens": id / 4, "completion_tokens": 5 } });
    out + &format!("data: {ends}\n\ndata: [DONE]\n\n")
}

fn anthropic_stream(says: &[Value], id: usize) -> String {
    let mut out = String::new();
    let mut event = |kind: &str, mut of: Value| {
        of["type"] = json!(kind);
        out += &format!("event: {kind}\ndata: {of}\n\n");
    };
    event(
        "message_start",
        json!({ "message": { "id": "m", "type": "message", "role": "assistant", "model": "lamp",
        "content": [], "usage": { "input_tokens": id / 4, "output_tokens": 0 } } }),
    );
    for (n, one) in says.iter().enumerate() {
        let (block, delta) = one.get("text").map_or_else(
            || {
                (
                    json!({ "type": "tool_use", "id": format!("t{n}-{id}"), "name": one["name"], "input": {} }),
                    json!({ "type": "input_json_delta", "partial_json": one["input"].to_string() }),
                )
            },
            |text| (json!({ "type": "text", "text": "" }), json!({ "type": "text_delta", "text": text })),
        );
        event("content_block_start", json!({ "index": n, "content_block": block }));
        event("content_block_delta", json!({ "index": n, "delta": delta }));
        event("content_block_stop", json!({ "index": n }));
    }
    let why = if says.iter().any(|s| s.get("name").is_some()) { "tool_use" } else { "end_turn" };
    event("message_delta", json!({ "delta": { "stop_reason": why }, "usage": { "output_tokens": 5 } }));
    event("message_stop", json!({}));
    out
}

/// How many results of tools it holds since the person last spoke, and why a server refuses it that reads as `OpenAI`'s does.
fn openai_is_sound(asked: &Value) -> (usize, Option<String>) {
    let none = Vec::new();
    let messages = asked["messages"].as_array().unwrap_or(&none);
    let mut open: BTreeSet<String> = BTreeSet::new();
    let mut tools = 0;
    for (n, m) in messages.iter().enumerate() {
        let role = m["role"].as_str().unwrap_or_default();
        if role == "tool" {
            tools += 1;
            if !open.remove(m["tool_call_id"].as_str().unwrap_or_default()) {
                return (tools, Some(format!("message {n} answers a call nobody made")));
            }
            continue;
        }
        if !open.is_empty() {
            return (tools, Some(format!("message {n} comes before the answers of {open:?}")));
        }
        if role == "user" {
            tools = 0;
        }
        let calls = m["tool_calls"].as_array().unwrap_or(&none);
        open.extend(calls.iter().filter_map(|c| c["id"].as_str()).map(String::from));
        let empty =
            m["content"].as_str().is_none_or(str::is_empty) && m["content"].as_array().is_none_or(Vec::is_empty);
        if empty && calls.is_empty() {
            return (tools, Some(format!("message {n}, the {role}'s, is empty")));
        }
    }
    let why = (!open.is_empty()).then(|| format!("nobody answered {open:?}"));
    (
        tools,
        why.or_else(|| {
            messages.last().filter(|m| m["role"] == "assistant").map(|_| "it ends with the model's own words".into())
        }),
    )
}

/// The same as Anthropic's server reads it: a call is answered in the very next message, before anything else in it.
fn anthropic_is_sound(asked: &Value) -> (usize, Option<String>) {
    let none = Vec::new();
    let messages = asked["messages"].as_array().unwrap_or(&none);
    let mut open: BTreeSet<String> = BTreeSet::new();
    let mut tools = 0;
    for (n, m) in messages.iter().enumerate() {
        let role = m["role"].as_str().unwrap_or_default();
        if n == 0 && role != "user" {
            return (0, Some("it does not begin with the person".into()));
        }
        let blocks = m["content"].as_array().unwrap_or(&none);
        if blocks.is_empty() && m["content"].as_str().is_none_or(str::is_empty) {
            return (tools, Some(format!("message {n}, the {role}'s, is empty")));
        }
        let mut before = true;
        let mut answered = 0;
        for b in blocks {
            match b["type"].as_str().unwrap_or_default() {
                "tool_result" => {
                    answered += 1;
                    if !before || !open.remove(b["tool_use_id"].as_str().unwrap_or_default()) {
                        return (
                            tools,
                            Some(format!("message {n} answers a call nobody just made, or after its words")),
                        );
                    }
                }
                "text" if b["text"].as_str().is_none_or(|t| t.trim().is_empty()) => {
                    return (tools, Some(format!("message {n} has a text of nothing")));
                }
                _ => before = false,
            }
        }
        if !open.is_empty() {
            return (tools, Some(format!("message {n} does not answer {open:?}")));
        }
        if role == "user" {
            tools = if answered > 0 { tools + answered } else { 0 };
        }
        open.extend(
            blocks.iter().filter(|b| b["type"] == "tool_use").filter_map(|b| b["id"].as_str()).map(String::from),
        );
    }
    let why = (!open.is_empty()).then(|| format!("nobody answered {open:?}"));
    (
        tools,
        why.or_else(|| {
            messages.last().filter(|m| m["role"] == "assistant").map(|_| "it ends with the model's own words".into())
        }),
    )
}

/// The app over a folder, with nothing shown.
struct App {
    host: Host,
    runs: Arc<Runs>,
    root: DataRoot,
}

impl App {
    /// Closed as `neue-app` closes it.
    fn closes(mut self) {
        hands::shut(&mut self.host.app);
        self.host.closing();
    }

    /// Opened over `root`, new or left by another, its connections at `at`.
    fn opens(root: &DataRoot, at: &str) -> Self {
        Self::opens_on(root, at, &|_| {})
    }

    /// The same, each connection changed by `change` before anything goes on where the app was ended.
    fn opens_on(root: &DataRoot, at: &str, change: &dyn Fn(&mut AiConnection)) -> Self {
        let mut host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(root)), None, Box::new(|_| {}));
        host.set_window(1400, 2400, 1.0);
        // Nothing is judged while the app has no cards.
        host.app.builder.renew_pool(CardIndex::build(cards()));
        let of = |id: &str, provider: &str, at: &str| -> AiConnection {
            let words = json!({ "id": id, "provider": provider, "label": id, "model": "lamp", "baseUrl": at });
            kotlinx::constant(&words.to_string())
        };
        // Anthropic's address is its server's, and its version is the wire's to say.
        let mut connections = vec![of("like", "custom", at), of("wire", "anthropic", at.trim_end_matches("/v1"))];
        connections.iter_mut().for_each(change);
        host.app.update_settings(|s| {
            s.ai.enabled = true;
            s.ai.panel_open = true;
            s.ai.fact_check = false;
            if s.ai.active.is_none() {
                s.ai.active = Some("like".into());
            }
            s.ai.connections = connections;
        });
        let secrets = Secrets::new(root.clone(), None);
        for id in ["like", "wire"] {
            secrets.put(&secret_name(id), "sk-planted-4d1b").expect("kept");
        }
        let runs = talk::answers(&mut host.app, root.clone(), secrets, &Place::desk());
        runs.launch(host.app.settings().ai.heavy_swarm);
        let mut app = App { host, runs, root: root.clone() };
        if let (Ok(base), Ok(on)) = (std::env::var(PLANS), std::env::var(PLAN_USED)) {
            app.on_plan(Path::new(&base), &on);
        }
        app
    }

    /// The panel put on the plan's app `which`, of those installed in `base`, and the other beside it.
    fn on_plan(&mut self, base: &Path, which: &str) {
        let of = |id: &str, program: &str| -> AiConnection {
            let program = base.join(program).display().to_string();
            kotlinx::constant(
                &json!({ "id": id, "provider": id, "label": id, "model": "lamp", "program": program }).to_string(),
            )
        };
        self.host.app.update_settings(|s| {
            s.ai.connections.extend([of("claude-code", "claude"), of("codex", "codex")]);
        });
        hands::use_connection(&mut self.host.app, which);
    }

    fn until<T>(&mut self, what: &str, mut has: impl FnMut(&mut Self) -> Option<T>) -> T {
        let over = Instant::now() + Duration::from_mins(3);
        while Instant::now() < over {
            self.host.dispatch(Input::Tick);
            if let Some(found) = has(self) {
                return found;
            }
            thread::sleep(Duration::from_millis(2));
        }
        let crews: Vec<_> =
            self.runs.crews().all_shown().into_iter().map(|(id, c)| (id, c.over, c.limit, c.tasks)).collect();
        eprintln!("crews: {crews:#?}");
        let (wrong, turns) = self.ai(|ai| (ai.wrong().map(String::from), ai.session().map(|s| s.turns.clone())));
        panic!("never: {what}; {wrong:?}, {turns:#?}");
    }

    fn ai<T>(&self, of: impl FnOnce(&AiState) -> T) -> T {
        of(self.host.app.held::<AiState>().expect("the panel"))
    }

    fn says(&mut self, words: &str) {
        hands::say(&mut self.host.app, words);
        self.host.dispatch(Input::Tick);
    }

    fn answered(&mut self) -> AiSession {
        self.until("an answer", |app| {
            app.ai(|ai| {
                assert!(ai.wrong().is_none(), "{:?}", ai.wrong());
                let session = ai.session()?;
                let done = !ai.running() && ai.waiting().is_empty() && !session.turns.last()?.text().is_empty();
                done.then(|| session.clone())
            })
        })
    }

    /// Every conversation in the folder, as its file has it.
    fn kept(&self) -> Vec<AiSession> {
        let files = self.root.files("ai/sessions").unwrap_or_default();
        let read = |f: &String| String::from_utf8(self.root.read(f).expect("read")).expect("text");
        files.iter().map(|f| kotlinx::constant::<AiSession>(&read(f))).collect()
    }

    fn press(&mut self, name: &str) {
        // What a test did behind the window's back is drawn first, or a button that is there now would be pressed as it was.
        self.host.invalidate();
        let r = self.until(name, |app| app.host.lay_out()?.placed.press_at(name));
        let (x, y) = (f32::midpoint(r[0], r[2]), f32::midpoint(r[1], r[3]));
        self.host.dispatch(Input::Moved(x, y));
        self.host.dispatch(Input::Pressed(x, y, Button::Primary, false));
        self.host.dispatch(Input::Released(x, y, Button::Primary));
    }

    /// What the model gave is what the traces hold, and what the conversation and its crew say they spent.
    fn adds_up(&mut self, talk: &AiSession, models: &Models) {
        self.runs.crews().settle();
        let gave = models.gave.load(Ordering::SeqCst);
        self.until("the traces written", |app| (app.traced() == gave).then_some(()));
        let crew = self.runs.crews().shown(&talk.id).map_or(0, |c| c.spent.input + c.spent.output);
        assert_eq!(talk.usage.input + talk.usage.output + crew, gave, "its crew's part {crew}");
    }

    /// The conversation's start summarised, by the dialog's own button; with an answer under way, once that is over.
    fn compacts(&mut self) {
        hands::open_context(&mut self.host.app);
        self.press("ai:context:compact");
        self.host.dispatch(Input::Tick);
    }

    /// The crews of conversations whose id begins with `of`, as their logs have them.
    fn crew_logs(&self, of: &str) -> Vec<CrewSnapshot> {
        let mut files = self.root.files("ai/crews").unwrap_or_default();
        files.retain(|f| f.contains("/log-") && f.contains(&format!("crews/{of}")));
        let read = |f: &String| String::from_utf8(self.root.read(f).expect("read")).expect("text");
        files.iter().map(|f| crew_fold::fold(&crew_log::read(&read(f)), true)).collect()
    }

    /// Every crew's log reads, and no agent of it works that nobody works on.
    fn nobody_is_left_at_work(&mut self) {
        // A conversation may have its last words while an agent of its has its own still to say: a report from before the app was
        // ended is all it waited for.
        self.until("nobody at work", |app| {
            app.runs.crews().settle();
            app.crew_logs("").iter().all(|crew| crew.active().count() == 0).then_some(())
        });
    }

    /// What the traces hold: the conversations' own runs, and their agents'.
    fn runs(&self) -> (i64, i64) {
        let files = self.root.files("ai/traces").unwrap_or_default();
        let of =
            |f: &String| run_trace::read_strict(&String::from_utf8(self.root.read(f).expect("read")).expect("text"));
        let runs: Vec<_> = files.iter().flat_map(|f| of(f).expect("every line reads")).collect();
        let sum = |agents: bool| {
            let of = runs.iter().filter(|t| t.mode.starts_with("agent:") == agents);
            of.map(|t| t.usage.input + t.usage.output).sum()
        };
        (sum(false), sum(true))
    }

    fn traced(&self) -> i64 {
        let (own, agents) = self.runs();
        own + agents
    }
}

/// What the models do all evening: a deck looked at, a note kept, an agent sent out and waited for, and then words.
fn evening() -> Mind {
    Arc::new(|body, tools| {
        if body.contains("You are a helper") {
            return if tools == 0 { call("get_deck", json!({})) } else { words("The scout counted three.") };
        }
        if body.contains("is being shortened to fit. Write a summary") {
            return words("They spoke of lanterns.");
        }
        match tools {
            0 => call("get_deck", json!({})),
            1 => call(
                "memory",
                json!({ "action": "add", "scope": "agent", "text": format!("Lanterns hang in threes, at {}.", body.len()) }),
            ),
            2 => call("agent_spawn", json!({ "role": "scout", "brief": "Count the lanterns" })),
            3 => call("agent_wait", json!({ "seconds": 20 })),
            _ => words("There are three."),
        }
    })
}

#[test]
fn an_evening_adds_up_on_each_kind_of_connection() {
    for on in ["like", "wire"] {
        let models = Models::serve(evening());
        let folder = DataRoot::scratch().expect("a folder");
        let mut app = App::opens(folder.root(), &models.at);
        hands::use_connection(&mut app.host.app, on);
        app.says("How many lanterns?");
        // One more said while it works, and it is read before the answer lands or sent after it.
        app.until("work under way", |app| app.ai(|ai| (ai.running() && ai.session()?.turns.len() > 1).then_some(())));
        app.says("And how many paper ones?");
        let talk = app.answered();
        app.says("Once more");
        let talk2 = app.answered();
        assert_eq!(talk.id, talk2.id);
        models.refused_nothing();
        app.adds_up(&talk2, &models);
        let crew = app.runs.crews().shown(&talk.id).expect("a crew");
        assert!(crew.tasks.iter().all(|t| t.state == TaskState::Done), "{on}: {:?}", crew.tasks);
        app.until("the conversation kept", |app| app.kept().iter().any(|s| s.turns == talk2.turns).then_some(()));
    }
}

/// A folder of an app's, that outlives the apps that are opened over it.
struct Home {
    at: PathBuf,
    /// A plan's app for the process that is ended: where it is, and which.
    plan: Option<(PathBuf, String)>,
    _base: tempfile::TempDir,
}

impl Home {
    fn new() -> Self {
        let base = tempfile::tempdir().expect("a folder");
        let at = base.path().join("data");
        std::fs::create_dir(&at).expect("made");
        Self { at, plan: None, _base: base }
    }

    fn root(&self) -> DataRoot {
        DataRoot::open_at(&self.at).expect("its folder")
    }

    /// The plan's app, told to a process of its own.
    fn planned(&self) -> impl Iterator<Item = (&'static str, String)> {
        self.plan.iter().flat_map(|(at, on)| [(PLANS, at.display().to_string()), (PLAN_USED, on.clone())])
    }

    /// The app in a process of its own, over this folder.
    fn apart(&self, models: &Models, scene: &str) -> Command {
        let mut app = Command::new(std::env::current_exe().expect("this program"));
        app.args(["evening_tests::the_app_that_is_ended", "--exact", "--ignored", "--nocapture", "--test-threads=1"])
            .env(FOLDER, &self.at)
            .env(MODELS, &models.at)
            .env(SCENE, scene)
            .envs(self.planned());
        app
    }

    /// The app closed as it should be, `after` it was opened: its process ends right after.
    fn closed(&self, models: &Models, scene: &str, after: Duration) {
        let mut app = self.apart(models, scene);
        let out = app.env(CLOSES, after.as_millis().to_string()).output().expect("begun");
        let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
        assert!(out.status.success(), "{scene}: {said}");
        models.refused_nothing();
    }

    /// The app opened here in a process of its own, set to do `scene`, and ended by force `after` it is open.
    fn ended(&self, models: &Models, scene: &str, after: Duration) {
        let mut ended = self.apart(models, scene).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().expect("begun");
        let mut said = BufReader::new(ended.stdout.take().expect("its words")).lines();
        assert!(said.by_ref().map_while(Result::ok).any(|line| line.contains("open")), "it opened");
        thread::sleep(after);
        assert!(ended.try_wait().expect("looked at").is_none(), "{scene}: it ended by itself");
        ended.kill().expect("ended");
        ended.wait().expect("gone");
        models.refused_nothing();
    }
}

fn swarm_form() -> Fields {
    Fields {
        brief: "Count the lanterns".into(),
        preset: OVERNIGHT.into(),
        kind: CLOCK.into(),
        minutes: "30".into(),
        dollars: String::new(),
        deck: None,
        deck_web: None,
        write_effects: "ask".into(),
        effects_cards: String::new(),
        inside_only: false,
    }
}

/// Two messages said while the start is summarised: they are asked after it, once, and the model is sent the summary and what
/// came after it.
#[test]
fn what_is_said_during_a_summary_is_asked_after_it() {
    for on in ["like", "wire"] {
        let models = Models::serve(evening());
        let folder = DataRoot::scratch().expect("a folder");
        let mut app = App::opens(folder.root(), &models.at);
        hands::use_connection(&mut app.host.app, on);
        for n in 0..3 {
            app.says(&format!("How many lanterns, time {n}?"));
            app.answered();
        }
        // Both wait behind the summary, and are one message after it.
        app.compacts();
        app.says("How many paper ones?");
        app.says("And how many glass ones?");
        app.until("a summary", |app| app.ai(|ai| (ai.session()?.summarized > 0).then_some(())));
        let talk = app.answered();
        models.refused_nothing();
        for words in ["How many paper ones?", "And how many glass ones?"] {
            let said = |t: &ChatTurn| t.person_words().iter().any(|w| w.contains(words));
            assert_eq!(talk.turns.iter().filter(|t| said(t)).count(), 1, "{on}: {words}");
        }
        app.says("Once more");
        let talk = app.answered();
        let last = models.asked.lock().expect("asked").last().cloned().expect("asked");
        assert!(last.contains("They spoke of lanterns.") && !last.contains("How many lanterns, time 0?"), "{on}");
        models.refused_nothing();
        app.adds_up(&talk, &models);
    }
}

/// The app that is ended by force: it goes on until it is.
#[test]
#[ignore = "begun by the test that ends it"]
fn the_app_that_is_ended() {
    let (Ok(folder), Ok(at)) = (std::env::var(FOLDER), std::env::var(MODELS)) else { return };
    let scene = std::env::var(SCENE).unwrap_or_default();
    let mut app = App::opens(&DataRoot::open_at(Path::new(&folder)).expect("its folder"), &at);
    if scene == "campaign" {
        app.host.app.update_settings(|s| {
            s.ai.heavy_swarm = true;
            // What an agent may read outside makes its drafts wait for a second advisor, of another maker.
            s.ai.tiers.outward = "off".into();
        });
        library::save_builder(&mut app.host.app).expect("the deck is kept");
        let deck = app.host.app.builder.deck_id.clone().expect("a deck");
        app.host.dispatch(Input::Tick);
        app.host.closing();
        let swarm = crews::swarm(&app.host.app).expect("it runs here");
        let on = std::env::var(PLAN_USED).unwrap_or_else(|_| "like".into());
        let steps = move || vec![RouteStep::new(&on, "")];
        spawned(move || swarm.start((&deck, "Lanterns"), steps(), steps(), None).expect("begun"));
        // And the person talks to Ai meanwhile.
    }
    // A campaign's app is ended once its settings are kept, however long a busy computer takes to keep them.
    println!("open");
    if scene == "swarm" {
        let runs = app.runs.clone();
        spawned(move || runs.start(&swarm_form()).expect("begun"));
        let closes = std::env::var(CLOSES).ok().and_then(|ms| ms.parse().ok()).map(Duration::from_millis);
        let begun = Instant::now();
        while closes.is_none_or(|after| begun.elapsed() < after) {
            app.host.dispatch(Input::Tick);
            thread::sleep(Duration::from_millis(2));
        }
        return app.closes();
    }
    if scene == "said" {
        app.says("How many lanterns?");
        app.until("it is said", |app| app.ai(|ai| (!ai.running()).then_some(())));
        return app.closes();
    }
    for n in 0.. {
        if scene == "compact" && n % 2 == 1 {
            app.compacts();
            app.says("How many paper ones?");
            app.says("And glass ones?");
            app.answered();
            continue;
        }
        if n % (if scene == "compact" { 6 } else { 3 }) == 0 {
            hands::new_chat(&mut app.host.app);
        }
        app.says(&format!("How many lanterns, time {n}?"));
        app.answered();
    }
}

#[test]
fn the_app_ended_by_force_opens_again_and_goes_on() {
    let models = Models::serve(evening());
    for (round, on) in ["like", "wire"].iter().cycle().take(20).enumerate() {
        let home = Home::new();
        // Which connection is in use is kept by an app that closed as it should.
        {
            let mut first = App::opens(&home.root(), &models.at);
            hands::use_connection(&mut first.host.app, on);
            first.host.closing();
        }
        let scene = if round % 4 < 2 { "talk" } else { "compact" };
        home.ended(&models, scene, Duration::from_millis(40 + (round as u64 * 97) % 1100));

        let mut app = App::opens(&home.root(), &models.at);
        for session in &app.kept() {
            hands::open_kept(&mut app.host.app, &session.id);
            app.says("Go on");
            let went = app.answered();
            assert!(went.id == session.id && went.turns.len() > session.turns.len(), "round {round}");
            models.refused_nothing();
        }
        app.nobody_is_left_at_work();
    }
}

/// The app closed as soon as an answer stands there: it is kept, and what it cost.
#[test]
fn the_app_closed_after_an_answer_has_kept_it() {
    let models = Models::serve(evening());
    for round in 0..12 {
        let home = Home::new();
        home.closed(&models, "said", Duration::ZERO);
        let kept = App::opens(&home.root(), &models.at).kept();
        let [talk] = &kept[..] else { panic!("round {round}: {kept:?}") };
        assert_eq!(talk.turns.last().map(ChatTurn::text).as_deref(), Some("There are three."), "round {round}");
        assert!(talk.usage.output > 0, "round {round}");
    }
}

/// A conversation long in the writing is on the disk once the app has closed: its process ends right after. The app waits five seconds
/// (`CLOSING_MS`) and no longer, so it is made as long as this machine writes well within them (B1451).
#[test]
fn the_app_closed_waits_for_a_slow_save() {
    let models = Models::serve(evening());
    let folder = DataRoot::scratch().expect("a folder");
    let mut app = App::opens(folder.root(), &models.at);
    app.says("How many lanterns?");
    let said = app.answered();
    app.until("it is kept", |app| app.kept().contains(&said).then_some(()));
    let talks = app.runs.window().talks.clone();
    let (mut long, mut lanterns) = (said.clone(), 4_000_000);
    loop {
        long.turns.truncate(said.turns.len());
        long.turns.push(ChatTurn::assistant(&"lantern ".repeat(lanterns), 1));
        let begun = Instant::now();
        talks.save(&long);
        talks.settle();
        if begun.elapsed() < Duration::from_secs(1) {
            break;
        }
        lanterns /= 2;
    }
    long.turns.push(ChatTurn::assistant("And one more.", 2));
    talks.save(&long);
    assert!(!talks.settle_within(Duration::ZERO), "it takes its time");
    app.closes();
    assert!(talks.settle_within(Duration::ZERO), "nothing is on its way any more");
    let kept = folder.root().read(&format!("ai/sessions/{}.json", long.id)).expect("read");
    let kept = String::from_utf8(kept).expect("words");
    assert!(kept.len() > lanterns * 8 && kept.contains("And one more."), "{}", kept.len());
}

/// One that cannot be kept as the app closes: nobody asks any more, so the log says it by itself, and before `closes` is over.
#[test]
fn a_save_that_fails_as_the_app_closes_is_in_the_log() {
    static SAID: Mutex<Vec<String>> = Mutex::new(Vec::new());
    crate::logs_to(|words| SAID.lock().expect("nobody fell").push(words.to_string()));
    let models = Models::serve(evening());
    let folder = DataRoot::scratch().expect("a folder");
    let mut app = App::opens(folder.root(), &models.at);
    app.says("How many lanterns?");
    let mut left = app.answered();
    app.until("it is kept", |app| app.kept().contains(&left).then_some(()));
    // A folder where its file is to be.
    left.id = "in-the-way".into();
    folder.root().create_dir("ai/sessions/in-the-way.json/full").expect("a folder");
    app.runs.window().talks.save(&left);
    app.closes();
    let said = SAID.lock().expect("nobody fell");
    let of_it = |line: &&String| line.starts_with("a conversation could not be saved: ") && line.contains("in-the-way");
    assert_eq!(said.iter().filter(of_it).count(), 1, "{said:?}");
}

/// The app closed while Ai answers: the question stands, what waited behind it is in the box again, and neither is told twice.
#[test]
fn the_app_closed_in_an_answer_keeps_what_waited() {
    let by_day = evening();
    let (closed, waits) = door();
    let models = Models::serve(Arc::new(move |body, tools| {
        waits();
        by_day(body, tools)
    }));
    let folder = DataRoot::scratch().expect("a folder");
    let mut app = App::opens(folder.root(), &models.at);
    app.says("How many lanterns?");
    app.says("And paper ones?");
    assert_eq!(app.ai(|ai| ai.waiting().len()), 1);
    app.closes();
    closed.store(true, Ordering::SeqCst);
    let mut app = App::opens(folder.root(), &models.at);
    let kept = app.kept();
    assert_eq!(kept.iter().map(|s| s.turns.len()).collect::<Vec<_>>(), [1], "{kept:?}");
    hands::open_kept(&mut app.host.app, &kept[0].id);
    app.host.dispatch(Input::Tick);
    app.press("ai:send");
    let talk = app.answered();
    let said: Vec<String> = talk.turns.iter().flat_map(ChatTurn::person_words).collect();
    assert_eq!(said, ["How many lanterns?", "And paper ones?"]);
    models.refused_nothing();
}

/// A night's swarm: a plan with a part open, a note, an agent sent out and waited for, and the part done.
fn night() -> Mind {
    let by_day = evening();
    Arc::new(move |body, tools| {
        // Ai takes its time, so that there is something to end.
        thread::sleep(Duration::from_millis(15));
        match tools {
            _ if body.contains("You are a helper") => by_day(body, tools),
            0 => call("todo_write", json!({ "items": ["[ ] Count the lanterns"] })),
            4 => call("todo_write", json!({ "items": ["[x] Count the lanterns"] })),
            n if n < 4 => by_day(body, n),
            _ => words("There are three."),
        }
    })
}

/// The app ended by force under it, and closed under it by the person, which is no Stop of theirs.
#[test]
fn a_swarm_the_app_was_ended_under_is_carried_on() {
    let models = Models::serve(night());
    for round in 0..32u64 {
        let home = Home::new();
        let after = Duration::from_millis(30 + round / 2 * 37);
        if round % 2 == 0 {
            home.ended(&models, "swarm", after);
        } else {
            home.closed(&models, "swarm", after);
        }
        let mut app = App::opens(&home.root(), &models.at);
        for session in app.kept() {
            let before = session.turns.len();
            hands::open_kept(&mut app.host.app, &session.id);
            // By itself: the supervisor cues what was cut off, and nobody says a word.
            let id = session.id.clone();
            app.until("the swarm over", |app| {
                app.ai(|ai| assert!(ai.wrong().is_none(), "round {round}: {:?}", ai.wrong()));
                // One that was over before the app was ended is not shown again, and its log says so.
                let logs = app.crew_logs(&id);
                let over = logs.iter().all(|c| c.over && c.active().count() == 0) && !logs.is_empty();
                (over && !app.ai(AiState::running)).then_some(())
            });
            models.refused_nothing();
            let now = app.ai(|ai| ai.session().cloned()).expect("it");
            // Whatever it was cut off in, its root said its last words.
            let last = now.turns.last().map(ChatTurn::text);
            assert_eq!(last.as_deref(), Some("There are three."), "round {round}: it had {before} turns");
        }
        app.nobody_is_left_at_work();
    }
}

/// What the orchestrator asks of the person stands no longer than it may in a night's swarm, which goes on without; in any other
/// swarm it stands until somebody comes.
#[test]
fn what_nobody_answers_at_night_is_gone_on_without() {
    let asks: Mind = Arc::new(|_, tools| match tools {
        0 => call("ask_user", json!({ "question": "Which lantern first?", "options": ["Left", "Right"] })),
        1 => call("memory", json!({ "action": "add", "scope": "agent", "text": "Lanterns hang in threes." })),
        _ => words("There are three."),
    });
    let models = Models::serve(asks);
    for preset in [OVERNIGHT, FREE_HAND] {
        let home = Home::new();
        let mut app = App::opens(&home.root(), &models.at);
        app.host.app.update_settings(|s| s.ai.tiers.write = "ask".into());
        app.runs.crews().stands_for(Duration::from_millis(60));
        let asked = |app: &App| app.host.app.held::<Tools>().is_some_and(|host| host.asking().is_some());
        let runs = app.runs.clone();
        spawned(move || runs.start(&Fields { preset: preset.into(), ..swarm_form() }).expect("begun"));
        if preset == FREE_HAND {
            app.until("its question", |app| asked(app).then_some(()));
            let later = Instant::now() + Duration::from_millis(400);
            while Instant::now() < later {
                app.host.dispatch(Input::Tick);
                thread::sleep(Duration::from_millis(5));
            }
            assert!(app.ai(AiState::running) && asked(&app), "it waits for the person");
            continue;
        }
        let talk = app.answered();
        assert!(!asked(&app), "its card is gone");
        let results: Vec<_> = talk
            .turns
            .iter()
            .flat_map(|turn| &turn.parts)
            .filter_map(|part| match part {
                Part::ToolResult(r) => Some((r.name.as_str(), r.is_error, r.content.as_str(), r.summary.as_str())),
                _ => None,
            })
            .collect();
        let [(_, false, question, _), ("memory", true, card, said)] = results[..] else { panic!("{results:#?}") };
        assert_eq!(question, assumptions::UNANSWERED);
        assert!(card.starts_with(assumptions::PREFIX) && !card.contains(DENIED), "{card}");
        assert!(said.starts_with("Nobody answered in ten minutes"), "{said}");
        let notes = |app: &App| {
            app.root.read("ai/MEMORY.md").is_ok_and(|text| String::from_utf8_lossy(&text).contains("threes"))
        };
        assert!(!notes(&app), "what the card asked for is not done");
        models.refused_nothing();

        // Behind another swarm's card, which stands until the person comes, its time goes too, and that card stands on.
        let home = Home::new();
        let mut app = App::opens(&home.root(), &models.at);
        app.runs.crews().stands_for(Duration::from_millis(60));
        app.host.app.update_settings(|s| s.ai.tiers.write = "ask".into());
        app.host.dispatch(Input::Tick);
        let gone = Arc::default();
        let budget = app.runs.window().wishes.ask(|to| Wish::Confirm {
            title: "Go on with the swarm?".into(),
            detail: "It used most of it.".into(),
            action: "crew_budget".into(),
            to,
            gone,
        });
        app.until("the other's card", |app| asked(app).then_some(()));
        let runs = app.runs.clone();
        spawned(move || runs.start(&swarm_form()).expect("begun"));
        app.answered();
        assert!(!notes(&app) && asked(&app) && budget.try_recv().is_err(), "another swarm's card waits for the person");

        // Answered in the time it has, it is done, as ever.
        let home = Home::new();
        let mut app = App::opens(&home.root(), &models.at);
        app.host.app.update_settings(|s| s.ai.tiers.write = "ask".into());
        app.host.dispatch(Input::Tick);
        let runs = app.runs.clone();
        spawned(move || runs.start(&swarm_form()).expect("begun"));
        for said in [Said::Words("Left".into()), Said::Confirmed(true)] {
            let asked = app.until("its question", |app| {
                app.host.app.held::<Tools>().and_then(|host| host.asking().map(|(id, _)| id))
            });
            app.host.app.with(|host: &mut Tools, app| host.say(app, asked, said));
        }
        app.answered();
        assert!(notes(&app), "it was answered");
    }
}

/// A night's swarm waits for a provider at its limit and goes on, by a cue that is not counted; another ends there, and so does one
/// whose account has nothing left. Stop, Ai turned off and its connection removed each end the wait.
#[test]
fn a_provider_at_its_limit_is_waited_for_at_night() {
    // One busy is asked three times before its answer has failed.
    const BUSY: [(u16, &str); 3] = [(429, "Too many requests"); 3];
    let begun = |preset: &str, refuses: &[(u16, &'static str)], time: Duration| {
        let models = Models::serve(Arc::new(|_, _| words("There are three.")));
        models.refuses.lock().expect("refuses").extend(refuses);
        let home = Home::new();
        let mut app = App::opens(&home.root(), &models.at);
        app.runs.crews().waits_for(time);
        app.host.dispatch(Input::Tick);
        let (runs, form) = (app.runs.clone(), Fields { preset: preset.into(), ..swarm_form() });
        spawned(move || runs.start(&form).expect("begun"));
        let id = app.until("it is asked", |app| {
            app.ai(|ai| ai.session().filter(|s| !s.turns.is_empty()).map(|s| s.id.clone()))
        });
        (home, models, app, id)
    };
    let over = |app: &mut App, id: &str| {
        app.until("the run over", |app| {
            let logs = app.crew_logs(id);
            (!app.ai(AiState::running) && logs.iter().any(|crew| crew.over)).then_some(())
        });
        app.ai(|ai| ai.session().cloned()).expect("it")
    };
    let cues = |talk: &AiSession| -> Vec<String> {
        // What it is asked for want of a list (B1399) is no wait's.
        let waited = |turn: &&ChatTurn| turn.by == crew_carry_on::BY && turn.text() == crew_carry_on::waited();
        talk.turns.iter().filter(waited).map(ChatTurn::text).collect()
    };
    for (preset, refuses, goes_on) in [
        (OVERNIGHT, &BUSY[..], true),
        (FREE_HAND, &BUSY, false),
        (OVERNIGHT, &[(402, "Your credit balance is too low")], false),
        (OVERNIGHT, &[(400, "This model takes no such thing")], false),
    ] {
        let (_home, _models, mut app, id) = begun(preset, refuses, Duration::from_millis(40));
        let talk = over(&mut app, &id);
        let expected = if goes_on { vec![crew_carry_on::waited()] } else { Vec::new() };
        assert_eq!(cues(&talk), expected, "{preset}: {refuses:?}");
        assert_eq!(
            talk.turns.last().map(ChatTurn::text).as_deref() == Some("There are three."),
            goes_on,
            "{refuses:?}"
        );
        assert!(app.runs.crews().waits(&id).is_none());
    }
    // Another conversation opened meanwhile neither ends it nor holds it up: it is cued beside that one.
    let (_home, _models, mut app, id) = begun(OVERNIGHT, &BUSY, Duration::from_millis(40));
    app.until("its wait", |app| app.runs.crews().waits(&id));
    hands::new_chat(&mut app.host.app);
    app.until("the run over", |app| {
        let logs = app.crew_logs(&id);
        (!apart::is(&app.host.app, &id) && logs.iter().any(|crew| crew.over)).then_some(())
    });
    assert!(app.ai(|ai| ai.session().is_none()), "the person's own panel is as they left it");
    // Read again where it is over, it is not told that the app closed (B1412).
    app.runs.crews().restore(&id);
    let talk = app.kept().into_iter().find(|talk| talk.id == id).expect("kept");
    assert_eq!(
        (cues(&talk), talk.turns.last().map(ChatTurn::text)),
        (vec![crew_carry_on::waited()], Some("There are three.".into()))
    );

    // One that never answers ends it after so many waits in a row.
    let silent: Vec<_> = BUSY.iter().copied().cycle().take(12).collect();
    let (_home, _models, mut app, id) = begun(OVERNIGHT, &silent, Duration::from_millis(40));
    app.runs.crews().waits_most(1);
    let talk = over(&mut app, &id);
    assert_eq!(cues(&talk).len(), 1);
    let why = app.crew_logs(&id).iter().find_map(|crew| crew.over_why.clone());
    assert_eq!(why.as_deref(), Some(crew_carry_on::SILENT));

    let ends: [fn(&mut App, &str); 3] = [
        |app, id| app.runs.crews().stop(id),
        |app, _| app.host.app.update_settings(|s| s.ai.enabled = false),
        |app, _| app.host.app.update_settings(|s| s.ai.connections.clear()),
    ];
    for end in ends {
        let (_home, _models, mut app, id) = begun(OVERNIGHT, &BUSY, Duration::from_mins(10));
        app.until("its wait", |app| app.runs.crews().waits(&id));
        assert!(app.runs.crews().budgeted(&id).is_some());
        end(&mut app, &id);
        let talk = app.until("the wait over", |app| {
            let over = app.crew_logs(&id).iter().any(|crew| crew.over) && app.runs.crews().waits(&id).is_none();
            over.then(|| app.kept().into_iter().find(|talk| talk.id == id)).flatten()
        });
        assert!(cues(&talk).is_empty());
    }
    // Forgotten with everything else (B1400), it leaves no wait that looks for ever, and nothing is written of it again.
    let (_home, _models, mut app, id) = begun(OVERNIGHT, &BUSY, Duration::from_mins(10));
    app.until("its wait", |app| app.runs.crews().waits(&id));
    app.runs.crews().forget();
    app.until("the wait over", |app| app.runs.crews().waits(&id).is_none().then_some(()));
    assert!(app.runs.crews().budgeted(&id).is_none());
}

/// Stopped from the phone or by Claude at the desk, an orchestrator that is answering stops too: it went on, free to start others, after
/// the person had stopped it (B1399). Another swarm's Stop is nothing to it.
#[test]
fn a_stop_from_elsewhere_stops_the_orchestrator_too() {
    for claude in [false, true] {
        let asked = Arc::new(AtomicI64::new(0));
        let counts = asked.clone();
        let (stopped, waits) = door();
        let models = Models::serve(Arc::new(move |_, _| {
            counts.fetch_add(1, Ordering::SeqCst);
            waits();
            words("There are three.")
        }));
        let home = Home::new();
        let mut app = App::opens(&home.root(), &models.at);
        let runs = app.runs.clone();
        spawned(move || runs.start(&swarm_form()).expect("begun"));
        app.until("it is asked", |app| (app.ai(AiState::running) && asked.load(Ordering::SeqCst) == 1).then_some(()));
        let id = app.ai(|ai| ai.session().map(|s| s.id.clone())).expect("a conversation");
        for (at, runs_on) in [("s-another", true), (id.as_str(), false)] {
            let (runs, at) = (app.runs.clone(), at.to_string());
            let stops = thread::spawn(move || {
                if claude { CrewRuns::stop(&AtDesk(runs), &at) } else { OnPhone::stop(&runs.on_desk(), &at) }
            });
            app.until("the stop", |_| stops.is_finished().then_some(()));
            assert_eq!(app.ai(AiState::running), runs_on, "by Claude: {claude}");
        }
        // Its model answers after all, and nobody listens.
        stopped.store(true, Ordering::SeqCst);
        let later = Instant::now() + Duration::from_secs(2);
        while Instant::now() < later {
            app.host.dispatch(Input::Tick);
            thread::sleep(Duration::from_millis(5));
        }
        assert_eq!(asked.load(Ordering::SeqCst), 1, "it is not cued again");
        let why = app.crew_logs(&id).iter().find_map(|crew| crew.over_why.clone());
        assert_eq!(why.as_deref(), Some(crew_carry_on::STOPPED), "by Claude: {claude}");
    }
}

/// A conversation deleted takes what its crew left with it, whether the crew is done or at work under its budget in another
/// conversation's shadow, and nothing of it comes back.
#[test]
fn a_conversation_deleted_takes_its_crew_with_it() {
    for at_work in [false, true] {
        let by_day = evening();
        // An agent whose model answers only once its conversation is gone is still at work as that is deleted.
        let (gone, waits) = door();
        let models = Models::serve(Arc::new(move |body, tools| {
            if at_work && body.contains("You are a helper") {
                waits();
            }
            by_day(body, tools)
        }));
        let home = Home::new();
        let id = {
            let mut app = App::opens(&home.root(), &models.at);
            if at_work {
                let runs = app.runs.clone();
                spawned(move || runs.start(&swarm_form()).expect("begun"));
                app.until("an agent at work", |app| app.runs.crews().all_working().first().map(|_| ()));
            } else {
                app.says("How many lanterns?");
                app.answered();
            }
            let id = app.ai(|ai| ai.session().map(|s| s.id.clone())).expect("a conversation");
            app.until("its logs", |app| {
                (!app.root.files(&format!("ai/crews/{id}")).unwrap_or_default().is_empty()).then_some(())
            });
            // What waits for an answer cannot be deleted: a new conversation is begun, and the swarm works on.
            hands::new_chat(&mut app.host.app);
            app.host.dispatch(Input::Tick);
            assert_eq!(app.runs.crews().working(&id), at_work, "a swarm the person started works on");
            hands::open_more(&mut app.host.app);
            app.press("ai:directory:scope:2");
            app.press("ai:directory:row:0");
            app.press("ai:directory:delete");
            app.press("ai:directory:really");
            app.until("it is gone", |app| app.kept().is_empty().then_some(()));
            // Its crew's files go on a thread of their own, begun when the machine comes to it.
            app.until("its crew is gone", |app| {
                let files = app.root.files(&format!("ai/crews/{id}")).unwrap_or_default();
                files.is_empty().then_some(())
            });
            gone.store(true, Ordering::SeqCst);
            let over = Instant::now() + Duration::from_millis(if at_work { 2500 } else { 200 });
            while Instant::now() < over {
                app.host.dispatch(Input::Tick);
                thread::sleep(Duration::from_millis(5));
            }
            app.runs.crews().settle();
            assert!(app.runs.crews().all_working().is_empty(), "nobody works for a conversation that is gone");
            id
        };
        let left: Vec<String> =
            home.root().files("ai").expect("listed").into_iter().filter(|f| f.contains(&id)).collect();
        assert!(left.is_empty(), "at work {at_work}: {left:?}");
        models.refused_nothing();
    }
}

/// Stopped wherever it stands and spoken to at once: nothing a provider refuses, and what was given is all counted.
#[test]
fn stop_at_any_moment_leaves_a_conversation_that_goes_on() {
    for on in ["like", "wire"] {
        let models = Models::serve(evening());
        let folder = DataRoot::scratch().expect("a folder");
        let mut app = App::opens(folder.root(), &models.at);
        hands::use_connection(&mut app.host.app, on);
        for n in 0..40u64 {
            app.says(&format!("How many lanterns, time {n}?"));
            if n % 2 == 0 {
                app.says("And paper ones?");
            }
            let until = Instant::now() + Duration::from_millis((n * 7) % 90);
            while Instant::now() < until {
                app.host.dispatch(Input::Tick);
                thread::sleep(Duration::from_millis(1));
            }
            hands::stops(&mut app.host.app);
            app.host.dispatch(Input::Tick);
        }
        app.says("Go on");
        let talk = app.answered();
        models.refused_nothing();
        app.runs.crews().settle();
        app.nobody_is_left_at_work();
        let kept =
            app.until("it is kept", |app| app.kept().into_iter().find(|s| s.id == talk.id && s.turns == talk.turns));
        // What was cut off is reckoned beside it, and no trace has it yet (LATER 39).
        let log = app.runs.crews().of(&talk.id).entries();
        let told = log.iter().filter(|e| e.kind == crew_log::SPENT && !is_cut(e));
        let spent: i64 = told.map(|e| e.input + e.output).sum();
        // Rounds the person stopped are paid for too, and said so. An agent stopped as its answer comes is not charged for it.
        let (own, agents) = app.runs();
        assert_eq!(kept.usage.input + kept.usage.output, own, "{on}");
        assert!(spent <= agents, "{on}: its crew's part {spent} of {agents}");
    }
}

/// A campaign's minds: a unit writes one principle and reports, the advisor keeps, the planner proposes nothing.
fn campaign() -> Mind {
    let by_day = evening();
    let written = AtomicI64::new(0);
    Arc::new(move |body, tools| {
        thread::sleep(Duration::from_millis(10));
        let offers = |name: &str| body.contains(&format!("\"name\":\"{name}\""));
        if offers(keeper_verdict::TOOL) {
            let id = body.split("# Draft ").nth(1).and_then(|rest| rest.split(['\\', '"']).next()).unwrap_or_default();
            let says = json!({ "draft": id, "verdict": "keep", "sure": 4, "reasons": ["Made-up words."] });
            return if tools == 0 { call(keeper_verdict::TOOL, says) } else { words("Done.") };
        }
        if offers(plan_admit::TOOL) {
            return words("Nothing more.");
        }
        if !body.contains("You are a helper") {
            return by_day(body, tools);
        }
        if tools == 1 && offers("playbook_search") {
            return call("playbook_search", json!({ "query": "Hold lantern" }));
        }
        if tools > 0 || !offers("playbook_write") {
            return words("Nothing more.");
        }
        let n = written.fetch_add(1, Ordering::SeqCst);
        let entry = json!({ "kind": "principle", "title": format!("Hold lantern {n} up"),
            "body": format!("Keep made-up lantern {n} for their starter, and never for their second monster."),
            "sources": [{ "ref": "Ai's own study" }] });
        call("playbook_write", json!({ "op": "add", "entry": entry }))
    })
}

/// A campaign at work while the person talks to Ai, the app ended by force under both: opened again, what its journal says was
/// kept is in the playbook, once, and the campaign goes on to a Keep.
#[test]
fn a_campaign_the_app_was_ended_under_goes_on_to_a_keep() {
    let models = Models::serve(campaign());
    ended_campaigns(&models, 8, &Home::new);
}

/// Another made-up evening's number, where one is asked for: the same test at other moments.
fn dice() -> Option<u64> {
    std::env::var("NEUE_EVENING_DICE").ok()?.parse().ok()
}

fn ended_campaigns(models: &Models, rounds: u64, homes: &dyn Fn() -> Home) {
    for round in 0..rounds {
        let home = homes();
        home.ended(
            models,
            "campaign",
            Duration::from_millis(150 + round * 260 + dice().unwrap_or(0) * (round + 7) % 260),
        );
        goes_on_to_a_keep(models, &home, &format!("round {round}"));
    }
}

/// The app opened again over `home`, where it was ended under a campaign: whether there was one to go on with, and then what the journal says
/// was kept is in the playbook, once.
fn goes_on_to_a_keep(models: &Models, home: &Home, round: &str) -> bool {
    let mut app = App::opens(&home.root(), &models.at);
    if let Some((at, on)) = &home.plan {
        app.on_plan(at, on);
    }
    app.says("How many lanterns?");
    app.answered();
    let read =
        |app: &App, path: &str| app.root.read(&format!("ai/{path}")).ok().map(|b| String::from_utf8(b).expect("text"));
    let Some(id) =
        app.root.list("ai/swarm").unwrap_or_default().into_iter().find(|f| read(&app, &swarm_paths::log(f)).is_some())
    else {
        // Ended before it had begun.
        return false;
    };
    assert!(app.host.app.settings().ai.heavy_swarm);
    app.until("a draft kept", |app| {
        let journal = keep_journal::read(read(app, &swarm_paths::journal(&id)).as_deref());
        journal.iter().any(|e| e.outcome == JournalOutcome::Kept).then_some(())
    });
    let swarm = crews::swarm(&app.host.app).expect("it runs here");
    let of = id.clone();
    spawned(move || drop(swarm.stop(&of)));
    app.until("it stopped", |app| {
        let swarm = crews::swarm(&app.host.app)?;
        (swarm.at_work() == 0 && app.runs.crews().all_working().is_empty()).then_some(())
    });
    let deck = app.host.app.builder.deck_id.clone().expect("a deck");
    // A Keep under way as it was stopped still lands whole.
    let (since, mut told) = (Instant::now(), false);
    app.until("each that is kept there, once, and nothing else", |app| {
        let book = read(app, &format!("playbooks/{deck}.json"));
        let book = playbook::read(book.as_deref(), &deck).expect("a playbook");
        let journal = keep_journal::read(read(app, &swarm_paths::journal(&id)).as_deref());
        // A unit the app was ended under goes on in its draft, so one Keep may hold more than one entry.
        let kept: usize = journal.iter().filter(|e| e.outcome == JournalOutcome::Kept).map(|e| e.items.len()).sum();
        let titles: BTreeSet<&str> = book.entries.iter().map(|p| p.title.as_str()).collect();
        // Seen once in some two hundred runs and not explained: what is there then is told.
        if since.elapsed() > Duration::from_secs(20) && !std::mem::replace(&mut told, true) {
            let journal = read(app, &swarm_paths::journal(&id)).unwrap_or_default();
            eprintln!("{round}: {kept} kept of {titles:?}, {journal}");
        }
        (kept > 0 && titles.len() == kept && book.entries.len() == kept).then_some(())
    });
    // Each unit read its own draft back, before anybody kept it.
    let asked = models.asked.lock().expect("asked").clone();
    let back = |b: &&String| b.contains("Matches 1") && b.contains("A draft for the advisor's Keep");
    assert!(asked.iter().any(|b| back(&b)), "{round}");
    models.refused_nothing();
    true
}

/// Campaigns begun on `decks` in the app, as the person does: what an agent may read outside makes its drafts wait for a second
/// advisor, of another maker, so nothing is.
fn campaigns_on(app: &mut App, decks: &[String]) {
    campaigns_by(app, decks, "like");
}

/// Its units and its advisor on the connection `on`.
fn campaigns_by(app: &mut App, decks: &[String], on: &str) {
    app.host.app.update_settings(|s| {
        s.ai.heavy_swarm = true;
        s.ai.tiers.outward = "off".into();
    });
    app.host.dispatch(Input::Tick);
    let swarm = crews::swarm(&app.host.app).expect("it runs here");
    let (decks, on) = (decks.to_vec(), on.to_string());
    let begun = spawned(move || {
        for deck in decks {
            let steps = || vec![RouteStep::new(&on, "")];
            swarm.start((&deck, "Lanterns"), steps(), steps(), None).expect("begun");
            // A campaign is named by the moment it was made.
            thread::sleep(Duration::from_millis(5));
        }
    });
    app.until("they began", |_| begun.is_finished().then_some(()));
}

/// The campaign that studies `deck`.
fn campaign_on(app: &App, deck: &str) -> String {
    let reads = |id: &String| app.root.read(&format!("ai/{}", swarm_paths::campaign(id))).unwrap_or_default();
    let ids = app.root.list("ai/swarm").expect("listed");
    ids.into_iter().find(|id| String::from_utf8_lossy(&reads(id)).contains(deck)).expect("its campaign")
}

fn a_deck(app: &mut App, name: &str) -> String {
    app.host.app.builder.deck_id = None;
    app.host.app.builder.name = name.into();
    library::save_builder(&mut app.host.app).expect("the deck is kept");
    app.host.app.builder.deck_id.clone().expect("a deck")
}

fn titles(app: &App, deck: &str) -> BTreeSet<String> {
    let kept = app.root.read(&format!("ai/playbooks/{deck}.json")).ok().map(|b| String::from_utf8(b).expect("text"));
    let book = playbook::read(kept.as_deref(), deck).expect("a playbook");
    book.entries.into_iter().map(|p| p.title).collect()
}

/// The switch off under a unit at work: its next write is refused, and nothing of it is written anywhere.
#[test]
fn a_unit_writes_nothing_once_heavy_swarm_is_off() {
    let (written, off) = (Arc::new(AtomicI64::new(0)), Arc::new(AtomicI64::new(0)));
    let (by_night, writes, is_off) = (campaign(), written.clone(), off.clone());
    let models = Models::serve(Arc::new(move |body, tools| {
        let says = by_night(body, tools);
        if says.iter().any(|s| s["name"] == "playbook_write") {
            writes.fetch_add(1, Ordering::SeqCst);
            while is_off.load(Ordering::SeqCst) == 0 {
                thread::sleep(Duration::from_millis(2));
            }
        }
        says
    }));
    let home = Home::new();
    let mut app = App::opens(&home.root(), &models.at);
    let deck = a_deck(&mut app, "Lanterns");
    campaigns_on(&mut app, std::slice::from_ref(&deck));
    app.until("a unit about to write", |_| (written.load(Ordering::SeqCst) > 0).then_some(()));
    app.host.app.update_settings(|s| s.ai.heavy_swarm = false);
    off.store(1, Ordering::SeqCst);
    app.until("it is refused", |_| {
        let asked = models.asked.lock().expect("asked");
        asked.iter().any(|b| b.contains("campaign is not running here: nothing is written")).then_some(())
    });
    assert!(titles(&app, &deck).is_empty());
    let drafts = |f: &String| {
        f.contains("/drafts/")
            && app.root.read(&format!("ai/{f}")).is_ok_and(|b| String::from_utf8_lossy(&b).contains("Hold lantern"))
    };
    assert!(!app.root.files("ai").expect("listed").iter().any(drafts), "a draft was written");
}

/// Two campaigns at once, a deck each: neither's agents, advisor or planner is shown a word of the other's, and each deck keeps
/// its own.
#[test]
fn two_campaigns_at_once_know_nothing_of_each_other() {
    let models = Models::serve(campaign());
    let home = Home::new();
    let mut app = App::opens(&home.root(), &models.at);
    let decks = [a_deck(&mut app, "Lanterns"), a_deck(&mut app, "Moths")];
    assert_ne!(decks[0], decks[1]);
    campaigns_on(&mut app, &decks);
    // They share the desk's places, and with units that take no time whoever looks first has them all: the first to two Keeps is
    // stopped, and the other has its turn.
    let first = app.until("two Keeps", |app| decks.iter().position(|d| titles(app, d).len() >= 2));
    let of = campaign_on(&app, &decks[first]);
    let swarm = crews::swarm(&app.host.app).expect("it runs here");
    spawned(move || drop(swarm.stop(&of)));
    app.until("two Keeps of the other's", |app| (titles(app, &decks[1 - first]).len() >= 2).then_some(()));
    let [ours, theirs] = decks.each_ref().map(|d| titles(&app, d));
    assert!(ours.is_disjoint(&theirs), "{ours:?}, {theirs:?}");
    let asked = models.asked.lock().expect("asked").clone();
    let mut shown = 0;
    for body in &asked {
        let of = |titles: &BTreeSet<String>| titles.iter().any(|t| body.contains(t.as_str()));
        assert!(!(of(&ours) && of(&theirs)), "one is shown the other's: {body}");
        shown += usize::from(of(&ours) || of(&theirs));
    }
    assert!(shown > 4, "{shown}");
    models.refused_nothing();
}

/// A profile last opened by a version before 1.0.99, whose keys were in Ai's folder: moved to their own, and Ai answers with them.
#[test]
fn keys_an_old_version_kept_are_found() {
    let models = Models::serve(evening());
    let home = Home::new();
    let root = home.root();
    drop(App::opens(&root, &models.at));
    let kept = root.read("secrets/credentials.json").expect("the keys");
    root.create_dir("ai").expect("made");
    root.write("ai/credentials.json", &kept).expect("written");
    root.remove_file("secrets/credentials.json").expect("taken away");
    let secrets = Secrets::new(root.clone(), None);
    let mut host = Host::new(Fonts::new().expect("the fonts"), builder::own(Ok(&root)), None, Box::new(|_| {}));
    talk::answers(&mut host.app, root.clone(), secrets.clone(), &Place::desk());
    assert_eq!(secrets.get(&secret_name("like")).as_deref(), Some("sk-planted-4d1b"));
    assert!(root.read("ai/credentials.json").is_err(), "no key stays in Ai's folder");
}

/// A provider in trouble, in every way and wherever it falls: the app says so or tries again, it never hangs, what the person
/// said is kept once, no conversation is sent that a provider refuses, and once the trouble is over it answers.
#[test]
fn a_provider_in_trouble_never_spoils_a_conversation() {
    for on in ["like", "wire"] {
        let models = Models::serve(evening());
        let folder = DataRoot::scratch().expect("a folder");
        let mut app = App::opens(folder.root(), &models.at);
        hands::use_connection(&mut app.host.app, on);
        for round in 0..14i64 {
            // From one trouble to more than it tries again for, begun at each kind of it.
            models.seed.store(round, Ordering::SeqCst);
            models.trouble.store(1 + round % 9, Ordering::SeqCst);
            app.says(&format!("How many lanterns, time {round}?"));
            app.until("it is over", |app| app.ai(|ai| (!ai.running() && ai.waiting().is_empty()).then_some(())));
            models.trouble.store(0, Ordering::SeqCst);
            app.says("Go on");
            let talk = app.answered();
            models.refused_nothing();
            for n in 0..=round {
                let words = format!("How many lanterns, time {n}?");
                let holds = |t: &&ChatTurn| t.person_words().iter().any(|w| w.contains(&words));
                assert_eq!(talk.turns.iter().filter(holds).count(), 1, "{on}, round {round}: {words}");
            }
        }
        app.nobody_is_left_at_work();
    }
}

/// The deck of the week, on the builder: made the first time.
fn the_deck(app: &mut App) -> String {
    const NAMED: &str = "deck-of-the-week";
    let Ok(id) = app.root.read(NAMED) else {
        let id = a_deck(app, "Lanterns");
        app.root.write(NAMED, id.as_bytes()).expect("written");
        return id;
    };
    let id = String::from_utf8(id).expect("text");
    assert!(library::load(&mut app.host.app, &id), "it is kept");
    app.host.dispatch(Input::Tick);
    id
}

/// One opening of the app in the week: what the person does in it, a word each.
#[test]
#[ignore = "begun by the week, on a clock of its own"]
fn an_opening_of_the_week() {
    let (Ok(folder), Ok(at)) = (std::env::var(FOLDER), std::env::var(MODELS)) else { return };
    // Before it opens: a run that is due may begin before this thread goes on.
    let opened = crate::talk::now();
    let mut app = App::opens(&DataRoot::open_at(Path::new(&folder)).expect("its folder"), &at);
    let scene = std::env::var(SCENE).unwrap_or_default();
    for does in scene.split(' ') {
        match does {
            // The week's one conversation, begun or gone on with.
            "talk" => {
                if let Some(first) =
                    app.kept().iter().filter(|s| !s.id.starts_with("sched-")).min_by_key(|s| s.created_at)
                {
                    let id = first.id.clone();
                    hands::open_kept(&mut app.host.app, &id);
                }
                for words in ["How many lanterns?", "And paper ones?"] {
                    app.says(words);
                    app.answered();
                }
            }
            "schedule" => {
                hands::new_chat(&mut app.host.app);
                app.says("Count them every day");
                app.press("ai:yes");
                app.answered();
            }
            "compact" => {
                // Waited for to its end: what is asked for as the app closes is paid for and in no trace (B1152).
                app.compacts();
                app.until("a summary", |app| {
                    app.ai(|ai| (!ai.running() && ai.session()?.summarized > 0).then_some(()))
                });
            }
            "pause" | "resume" => {
                let id = app.runs.schedules()[0].schedule.id.clone();
                app.runs.pause(&id, does == "pause").expect("kept");
            }
            // The deck of the week, learned of: one principle a day, and the same one again.
            "learn" => {
                let deck = the_deck(&mut app);
                for words in ["Learn of the shelf", "Learn of the shelf again"] {
                    app.says(words);
                    app.answered();
                }
                assert!(!titles(&app, &deck).is_empty(), "{:?}", app.ai(|ai| ai.session().cloned()));
            }
            // A sleep on it by code alone, all it would do kept.
            "sleep" => {
                let deck = the_deck(&mut app);
                let (sleeps, of) = (crews::sleeps(&app.host.app).expect("here"), deck.clone());
                let slept = spawned(move || {
                    let was = sleeps.light(&of).expect("it slept");
                    println!(
                        "slept {}: {:?}",
                        was.n,
                        was.ops.iter().map(|o| (o.n, &o.kind, &o.ids)).collect::<Vec<_>>()
                    );
                    for op in was.ops.iter().map(|o| o.n) {
                        println!("{:?}", sleeps.decide(&of, was.n, op, true).map(|_| ()));
                    }
                });
                app.until("it slept", |_| slept.is_finished().then_some(()));
                slept.join().expect("whole");
            }
            "cut" => {
                // Its last words are on the disk a moment after they are shown.
                let shown = app.ai(|ai| ai.session().cloned()).expect("a conversation");
                app.until("it is kept", |app| app.kept().contains(&shown).then_some(()));
                let own = std::process::id().to_string();
                let _ = Command::new("kill").args(["-9", &own]).status();
            }
            // A run that is due begins as the app opens, and its report is waited for.
            "runs" => {
                app.until("its report", |app| {
                    // Its clock's thread may be late to begin it.
                    app.runs.schedules().iter().any(|s| s.schedule.last_run >= opened).then_some(())?;
                    let runs: Vec<_> = app.kept().into_iter().filter(|s| s.id.starts_with("sched-")).collect();
                    (!runs.is_empty() && runs.iter().all(|s| s.turns.len() > 1)).then_some(())
                });
            }
            _ => thread::sleep(Duration::from_millis(400)),
        }
    }
    app.runs.crews().settle();
    app.nobody_is_left_at_work();
    app.closes();
}

/// What the models do over it: the evening's, a schedule asked for, and what is learned of the deck, a principle a day and the
/// same in other words.
fn week() -> Mind {
    const SHELF: &str = "Learn of the shelf";
    let by_day = evening();
    Arc::new(move |body, tools| {
        // What the person said last, whatever came after it.
        let said =
            [SHELF, "Count them every day", "lanterns?", "paper ones?"].iter().filter_map(|w| body.rfind(w)).max();
        let last = said.map_or("", |at| &body[at..]);
        if body.contains("You are a helper") || !last.starts_with(SHELF) && !last.starts_with("Count them every day") {
            return by_day(body, tools);
        }
        if tools > 0 {
            return words("It is done.");
        }
        if !last.starts_with(SHELF) {
            let set = json!({ "brief": "Count the lanterns", "preset": "look-only", "minutes": 20, "every": "daily" });
            return call("schedule_run", set);
        }
        let day = body.rsplit("Date: ").next().and_then(|rest| rest.get(..10)).unwrap_or_default();
        let again = last.starts_with("Learn of the shelf again");
        let title = if again { format!("Of {day}, the shelf") } else { format!("The shelf of {day}") };
        let entry = json!({ "kind": "principle", "title": title,
            "body": format!("On {day} the lanterns of the upper shelf are held for their starter, never for the second."),
            "sources": [{ "ref": "Ai's own study" }] });
        call("playbook_write", json!({ "op": "add", "entry": entry }))
    })
}

/// The week's playbook in `root`: where it is, and what it holds.
fn learned(root: &DataRoot) -> Option<(String, Playbook)> {
    let names = root.list("ai/playbooks").ok()?;
    let deck = names.iter().find_map(|name| name.strip_suffix(".json"))?;
    let path = format!("ai/playbooks/{deck}.json");
    let text = String::from_utf8(root.read(&path).expect("read")).expect("text");
    Some((path, playbook::read(Some(&text), deck).expect("a playbook")))
}

/// Another device wrote the last of it again while this one was shut.
fn doubled(root: &DataRoot, n: usize) {
    let Some((path, mut book)) = learned(root) else { return };
    let twin = Play { id: format!("principle-{}", 90 + n), ..book.entries.last().expect("an entry").clone() };
    book.entries.push(twin);
    root.write(&path, playbook::write(&book).expect("written").as_bytes()).expect("written");
}

/// The app opened at `at`, seconds since 1970, by a clock of its own (`warp`), closed again after what it `does`.
fn opened(home: &Home, models: &Models, warp: &Path, at: i64, does: &str) {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).expect("a clock").as_nanos();
    let out = Command::new(std::env::current_exe().expect("this program"))
        .args(["evening_tests::an_opening_of_the_week", "--exact", "--ignored", "--nocapture", "--test-threads=1"])
        .env(FOLDER, &home.at)
        .env(MODELS, &models.at)
        .env(SCENE, does)
        .envs(home.planned())
        .env("LD_PRELOAD", warp)
        .env("WALK_CLOCK_FASTER", "1")
        .env("WALK_CLOCK_WALL", now.to_string())
        .env("WALK_CLOCK_STEADY", "0")
        .env("WALK_CLOCK_BEGINS", (at * 1_000_000_000).to_string())
        .output()
        .expect("begun");
    let said = format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    let whole = out.status.success() || does.ends_with("cut") && !said.contains("panicked");
    assert!(whole, "{does}: {said}");
    models.refused_nothing();
}

/// The same person over a week: the same conversation gone on with each day, a schedule of theirs, a day the app stays shut, a
/// summary half-way, a schedule paused, a deck learned of and slept on, and the app ended by force on two of the days. Each day is
/// told as itself, the schedule runs once a day it can and once for the days it could not, what came twice stands once after a
/// sleep, and what the week cost adds up over its days' traces.
#[cfg_attr(not(target_os = "linux"), ignore = "its clock is laid over Linux's own")]
#[test]
fn a_week_goes_by() {
    let models = Models::serve(week());
    a_week(&models, &Home::new());
}

fn a_week(models: &Models, home: &Home) {
    // 29 March 2027, 09:00 UTC: the week crosses into April.
    const MONDAY: i64 = 1_806_310_800;
    const DAYS: [&str; 7] = [
        "2027-03-29 (Monday)",
        "2027-03-30 (Tuesday)",
        "2027-03-31 (Wednesday)",
        "2027-04-01 (Thursday)",
        "2027-04-02 (Friday)",
        "2027-04-03 (Saturday)",
        "2027-04-04 (Sunday)",
    ];
    // The day and the hour it is opened at, what is done, and how often the schedule has run by then.
    const WEEK: [(usize, i64, &str, usize); 10] = [
        (0, 0, "talk schedule", 0),
        (0, 5, "talk learn", 0),
        (1, 1, "runs talk learn cut", 1),
        (1, 3, "look sleep", 1),
        // On Wednesday it stays shut. One run stands for both days.
        (3, 1, "runs talk compact", 2),
        (3, 9, "talk", 2),
        (4, 2, "runs pause talk learn sleep cut", 3),
        (5, 2, "look talk sleep", 3),
        (6, 1, "look resume", 3),
        (6, 2, "runs talk learn sleep", 4),
    ];
    let clock = tempfile::tempdir().expect("a folder");
    let warp = clock.path().join("clock.so");
    let from = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tools/rewrite/walk_clock.c");
    let made = Command::new("cc").args(["-shared", "-fPIC", "-O1", "-o"]).arg(&warp).arg(from).arg("-ldl").status();
    if !made.is_ok_and(|s| s.success()) {
        eprintln!("no C compiler: the week is not played");
        return;
    }
    for (n, (day, hour, does, ran)) in WEEK.into_iter().enumerate() {
        let before = models.asked.lock().expect("asked").len();
        // A plan's app shortens its conversation by itself.
        let does = if home.plan.is_some() { does.replace("compact", "look") } else { does.to_string() };
        if does.contains("sleep") {
            doubled(&home.root(), n);
        }
        opened(home, models, &warp, MONDAY + i64::try_from(day).expect("a day") * 86_400 + hour * 3_600, &does);
        let mut runs = home.root().list("ai/sessions").expect("listed");
        runs.retain(|f| f.starts_with("sched-"));
        assert_eq!(runs.len(), ran, "opening {n}, {does}: {runs:?}");
        if does.contains("talk") {
            let date = format!("Date: {}", DAYS[day]);
            let asked = models.asked.lock().expect("asked");
            assert!(asked[before..].iter().any(|b| b.contains(&date)), "opening {n}: {date}");
        }
        if does.contains("sleep") {
            let entries = learned(&home.root()).expect("a playbook").1.entries;
            let titles: BTreeSet<&str> = entries.iter().map(|p| p.title.as_str()).collect();
            assert_eq!(titles.len(), entries.len(), "opening {n}: {entries:?}");
        }
    }
    // Every token given is in the traces, a file a day, and each day's is its own.
    let root = home.root();
    let mut days = root.list("ai/traces").expect("listed");
    days.sort();
    let open: BTreeSet<String> = WEEK.iter().map(|(day, ..)| format!("{}.jsonl", &DAYS[*day][..10])).collect();
    assert_eq!(days, Vec::from_iter(open));
    let read = |of: &str| String::from_utf8(root.read(of).expect("read")).expect("text");
    let of_day = |f: &String| run_trace::read_strict(&read(&format!("ai/traces/{f}"))).expect("it reads");
    let runs: Vec<_> = days.iter().flat_map(of_day).collect();
    let cost = |of: &dyn Fn(&run_trace::RunTrace) -> bool| -> i64 {
        runs.iter().filter(|r| of(r)).map(|r| r.usage.input + r.usage.output).sum()
    };
    assert_eq!(cost(&|_| true), models.gave.load(Ordering::SeqCst));
    // Each conversation says its own part of it, whole, over seven days and a summary.
    for f in root.files("ai/sessions").expect("listed").iter().filter(|f| !f.contains("/sched-")) {
        let talk: AiSession = kotlinx::constant(&read(f));
        let own = cost(&|r| r.session == talk.id && !r.mode.starts_with("agent:"));
        assert_eq!(talk.usage.input + talk.usage.output, own, "{}", talk.title);
    }
}

/// A window that goes in the middle of an answer without a word of it, as a phone's may, keeps what was said so far.
#[test]
fn an_answer_under_way_as_its_window_goes_keeps_what_it_said() {
    let door = TcpListener::bind("127.0.0.1:0").expect("a port");
    let at = format!("http://{}/v1", door.local_addr().expect("its address"));
    // It says no more for as long as the test lasts.
    let (_lasts, over) = std::sync::mpsc::channel::<()>();
    thread::spawn(move || {
        for came in door.incoming() {
            let mut came = came.expect("a caller");
            let mut asked = vec![0; 1 << 16];
            let _ = std::io::Read::read(&mut came, &mut asked);
            let said = json!({ "choices": [{ "delta": { "content": "Three " } }] });
            let head = "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n";
            let _ = std::io::Write::write_all(&mut came, format!("{head}data: {said}\n\n").as_bytes());
            let _ = over.recv();
        }
    });
    let folder = DataRoot::scratch().expect("a folder");
    let mut app = App::opens(folder.root(), &at);
    app.says("How many lanterns?");
    // Once they stand on the page, however long they were on their way: what had not come yet cannot be kept.
    app.until("the first words, on the page", |app| {
        app.host.invalidate();
        app.host.lay_out()?;
        app.host.tell().nodes.iter().any(|(_, said)| said.value() == Some("Three")).then_some(())
    });
    assert!(app.ai(AiState::running), "it answers still");
    let talks = app.runs.window().talks.clone();
    drop(app);
    assert!(talks.settle_within(Duration::from_secs(20)), "on its way to the disk still");
    let file = folder.root().files("ai/sessions").expect("kept");
    let kept = String::from_utf8(folder.root().read(&file[0]).expect("read")).expect("text");
    assert!(kept.contains("\"Three \u{2026}\""), "the words so far, and that they stop there: {kept}");
}
