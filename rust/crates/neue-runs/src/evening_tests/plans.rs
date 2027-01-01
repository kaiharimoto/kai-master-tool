//! The evening over a plan's command-line app: a made-up program that speaks the lines each of the two does, Claude Code's
//! `stream-json` with words queued on its input and Codex's `--json`, reaches the app's tools by the server it is handed, asks
//! the made-up models as an agent of its own, and keeps its conversations in a folder of its own. Neither app is ever run.

use std::fmt::Write as _;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::sync::mpsc::{Receiver, channel};

use neue_core::ai::crew::run_profile::{self, PLAN, RunBudget, RunProfile};
use neue_core::ai::operator_words;

use super::*;
use crate::quick::quick;

const PLAN_HOME: &str = "NEUE_PLAN_HOME";
const PLAN_ARGS: &str = "NEUE_PLAN_ARGS";
const PLAN_MODELS: &str = "NEUE_PLAN_MODELS";
/// The two, by their connections.
const BOTH: [&str; 2] = ["claude-code", "codex"];

/// The one of `name` put in `base`, asking the made-up models at `models`; its conversations are in `home` beside it.
pub(crate) fn program(base: &Path, name: &str, models: &str) -> PathBuf {
    let own = std::env::current_exe().expect("this program");
    // What a shell would hand on is handed on as it was given, a word a line.
    let script = format!(
        "#!/bin/sh\n{PLAN_ARGS}=$(printf '%s\\n' \"$0\" \"$@\")\nexport {PLAN_ARGS}\n{PLAN_HOME}='{}' {PLAN_MODELS}='{models}' \
         exec '{}' evening_tests::plans::a_plan_s_app --exact --ignored --nocapture --test-threads=1\n",
        base.join("home").display(),
        own.display()
    );
    let at = base.join(name);
    // By another process: a file this one holds open to write as another test starts a program cannot be run then.
    let written = Command::new("sh").args(["-c", "printf '%s' \"$1\" > \"$0\""]).arg(&at).arg(script).status();
    assert!(written.expect("a shell").success());
    fs::set_permissions(&at, fs::Permissions::from_mode(0o755)).expect("its owner's to run");
    at
}

/// Both apps, installed for a test.
pub(super) struct Plans {
    base: tempfile::TempDir,
}

impl Plans {
    pub(super) fn installed(models: &Models) -> Self {
        let base = tempfile::tempdir().expect("a folder");
        fs::create_dir(base.path().join("home")).expect("made");
        for name in ["claude", "codex"] {
            program(base.path(), name, &models.at);
        }
        Self { base }
    }

    /// Where they are.
    pub(super) fn base(&self) -> &Path {
        self.base.path()
    }

    /// The panel put on `which`, its agents beside it.
    pub(super) fn used_by(&self, app: &mut App, which: &str) {
        app.on_plan(self.base.path(), which);
    }

    fn home(&self) -> PathBuf {
        self.base.path().join("home")
    }

    /// The next launch meets `trouble`.
    fn meets(&self, trouble: &str) {
        fs::write(self.home().join("trouble"), trouble).expect("written");
    }

    fn lines(&self, of: &str) -> Vec<String> {
        fs::read_to_string(self.home().join(of)).unwrap_or_default().lines().map(String::from).collect()
    }

    /// Nothing of either runs any more.
    fn nothing_runs(&self) {
        let over = Instant::now() + Duration::from_secs(5);
        let runs = |pid: &String| {
            let stat = fs::read_to_string(format!("/proc/{pid}/stat")).unwrap_or_default();
            stat.rsplit(')').next().is_some_and(|rest| !rest.trim().is_empty() && !rest.trim().starts_with('Z'))
        };
        while self.lines("pids").iter().any(runs) {
            assert!(
                Instant::now() < over,
                "still running: {:?}",
                self.lines("pids").iter().filter(|p| runs(p)).collect::<Vec<_>>()
            );
            thread::sleep(Duration::from_millis(10));
        }
    }

    /// Nor is anything it was handed left where the app keeps things.
    fn left_nothing(&self, root: &DataRoot) {
        self.nothing_runs();
        // Each run takes its own away a moment after its program is gone; the next launch empties what an app that ended left.
        let over = Instant::now() + Duration::from_secs(5);
        while !root.files("cli-run").unwrap_or_default().is_empty() {
            assert!(Instant::now() < over, "left: {:?}", root.files("cli-run"));
            thread::sleep(Duration::from_millis(10));
        }
        let tokens = self.lines("tokens");
        assert!(!tokens.is_empty());
        for f in root.files("").unwrap_or_default() {
            let text = root.read(&f).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default();
            assert!(!tokens.iter().any(|t| text.contains(t.as_str())), "{f} holds a token");
        }
        // What any program on the computer can read of another: its arguments.
        for args in self.lines("args") {
            assert!(!tokens.iter().any(|t| args.contains(t.as_str())), "a token is among its arguments: {args}");
            assert!(!args.contains("lanterns"), "the person's words are among its arguments: {args}");
        }
    }
}

// ---- the program -----------------------------------------------------------------------------------------------------

/// One line of its output, whole.
fn out(line: &Value) {
    println!("{line}");
}

/// A request to `url`, and its answer's body, `head` among its headers.
fn posts(url: &str, head: &str, body: &Value) -> (String, String) {
    let rest = url.strip_prefix("http://").expect("plain");
    let (host, path) = rest.split_once('/').expect("a path");
    let mut line = TcpStream::connect(host).expect("it listens");
    let body = body.to_string();
    write!(line, "POST /{path} HTTP/1.1\r\nHost: {host}\r\nContent-Type: application/json\r\nAccept: application/json, text/event-stream\r\n{head}Content-Length: {}\r\nConnection: close\r\n\r\n{body}", body.len()).expect("asked");
    let mut said = Vec::new();
    line.read_to_end(&mut said).expect("answered");
    let said = String::from_utf8(said).expect("text");
    let (head, body) = said.split_once("\r\n\r\n").expect("an answer");
    (head.to_string(), body.to_string())
}

/// The app's server, as the program reaches it.
struct Server {
    url: String,
    head: String,
}

impl Server {
    fn reached(url: &str, token: &str) -> Self {
        let mut own = Self { url: url.into(), head: format!("Authorization: Bearer {token}\r\n") };
        let hello = json!({ "protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": { "name": "made-up", "version": "1" } });
        let (head, _) = own.asks("initialize", &hello);
        let session =
            head.lines().find_map(|l| l.split_once(": ").filter(|(k, _)| k.eq_ignore_ascii_case("mcp-session-id")));
        if let Some((_, id)) = session {
            let _ = write!(own.head, "Mcp-Session-Id: {id}\r\n");
        }
        own
    }

    fn asks(&self, method: &str, params: &Value) -> (String, Value) {
        let (head, body) =
            posts(&self.url, &self.head, &json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }));
        let body = body.lines().find_map(|l| l.strip_prefix("data: ")).unwrap_or(&body).to_string();
        (head, serde_json::from_str(&body).unwrap_or(Value::Null))
    }
}

/// Its conversation, as it keeps it: the messages of an agent, written down as each is there.
struct Kept {
    at: PathBuf,
    messages: Vec<Value>,
}

impl Kept {
    fn adds(&mut self, message: Value) {
        self.messages.push(message);
        fs::write(&self.at, Value::Array(self.messages.clone()).to_string()).expect("written");
    }

    /// Gone on with: what it was cut off in is answered first, as both apps do.
    fn opened(at: PathBuf) -> Option<Self> {
        let text = fs::read_to_string(&at).ok()?;
        let messages: Vec<Value> = serde_json::from_str(&text).ok()?;
        let mut own = Self { at, messages };
        let calls = own.messages.iter().rposition(|m| m["tool_calls"].is_array());
        if let Some(from) = calls {
            let answered: Vec<&Value> = own.messages[from..].iter().map(|m| &m["tool_call_id"]).collect();
            let open: Vec<Value> = own.messages[from]["tool_calls"]
                .as_array()
                .expect("calls")
                .iter()
                .map(|c| c["id"].clone())
                .filter(|id| !answered.contains(&id))
                .collect();
            for id in open {
                own.adds(json!({ "role": "tool", "tool_call_id": id, "content": "Interrupted." }));
            }
        }
        Some(own)
    }
}

/// What a round of the made-up model says: its words, its calls as they are to be kept, and its tokens.
fn round(at: &str, system: &str, messages: &[Value], tools: &Value) -> (String, Vec<Value>, (i64, i64)) {
    let mut all = vec![json!({ "role": "system", "content": system })];
    all.extend(messages.iter().cloned());
    let (_, body) =
        posts(&format!("{at}/chat/completions"), "", &json!({ "model": "lamp", "messages": all, "tools": tools }));
    let (mut words, mut calls, mut used) = (String::new(), Vec::new(), (0, 0));
    for data in
        body.lines().filter_map(|l| l.strip_prefix("data: ")).filter_map(|d| serde_json::from_str::<Value>(d).ok())
    {
        let delta = &data["choices"][0]["delta"];
        words += delta["content"].as_str().unwrap_or_default();
        for c in delta["tool_calls"].as_array().into_iter().flatten() {
            calls.push(json!({ "id": c["id"], "type": "function", "function": c["function"] }));
        }
        if let Some(n) = data["usage"]["prompt_tokens"].as_i64() {
            used = (n, data["usage"]["completion_tokens"].as_i64().unwrap_or(0));
        }
    }
    (words, calls, used)
}

/// The app has read of a call, and written down that the first message was begun on, before the call is made. Ended by force between
/// the two, it would send the message again. What an agent is told is in no conversation of the app's, and is not waited for.
fn begun_on(messages: &[Value]) {
    let Some(said) = messages.iter().rfind(|m| m["role"] == "user").and_then(|m| m["content"].as_str()) else { return };
    // One of the app's own conversations, where the message is not said to be taken up. This runs in a folder beside them.
    let waits = |file: fs::DirEntry| {
        let text = fs::read_to_string(file.path()).unwrap_or_default();
        let session: Value = serde_json::from_str(&text).unwrap_or_default();
        let turns = session["turns"].as_array().map(Vec::as_slice).unwrap_or_default();
        turns.iter().rev().take_while(|t| t["role"] != "ASSISTANT").any(|t| {
            // What a page shows is said beside the words, the same in every conversation: the words alone tell them apart.
            let mut own = t["parts"].as_array().into_iter().flatten().filter(|p| p["type"] == "text");
            t["taken"] != true && own.any(|p| p["text"].as_str().is_some_and(|w| !w.is_empty() && said.contains(w)))
        })
    };
    let over = Instant::now() + Duration::from_secs(20);
    while Instant::now() < over && fs::read_dir("../ai/sessions").into_iter().flatten().flatten().any(waits) {
        thread::sleep(Duration::from_millis(3));
    }
}

/// What stands after `flag`.
fn after<'a>(args: &'a [String], flag: &str) -> Option<&'a str> {
    args.iter().position(|a| a == flag).and_then(|at| args.get(at + 1)).map(String::as_str)
}

fn noted(home: &Path, of: &str, line: &str) {
    let mut to = fs::OpenOptions::new().create(true).append(true).open(home.join(of)).expect("open");
    // In one go: several of them write here at once.
    to.write_all(format!("{line}\n").as_bytes()).expect("written");
}

/// The words of a line written to Claude Code, its pictures counted.
fn person(line: &str) -> Value {
    let said: Value = serde_json::from_str(line).expect("a line of JSON");
    assert_eq!((&said["type"], &said["message"]["role"]), (&json!("user"), &json!("user")));
    let blocks = said["message"]["content"].as_array().expect("blocks").clone();
    let mut words: String = blocks.iter().filter_map(|b| b["text"].as_str()).collect::<Vec<_>>().join("\n");
    let pictures = blocks.iter().filter(|b| b["source"]["data"].as_str().is_some_and(|d| !d.is_empty())).count();
    let _ = write!(words, "{}", " [a picture]".repeat(pictures));
    json!({ "role": "user", "content": words, "uuid": said["uuid"] })
}

/// How often the person queues and stops.
const ROUNDS: u64 = 12;

/// A limit met, in each one's own words.
const LIMIT: &str = "You've hit your session limit \u{b7} resets 3:45pm";
const CODEX_LIMIT: &str = "You\u{2019}ve hit your usage limit. Try again later.";

/// The program itself.
#[test]
#[ignore = "begun by the app, as a plan's command-line app"]
fn a_plan_s_app() {
    let (Ok(home), Ok(args), Ok(at)) = (std::env::var(PLAN_HOME), std::env::var(PLAN_ARGS), std::env::var(PLAN_MODELS))
    else {
        return;
    };
    let home = PathBuf::from(home);
    let args: Vec<String> = args.split('\n').map(String::from).collect();
    noted(&home, "pids", &std::process::id().to_string());
    noted(&home, "args", &args.join(" "));
    // Past the words this program itself is run under.
    println!();
    let trouble = fs::read_to_string(home.join("trouble")).unwrap_or_default();
    // One that lasts is met by every launch until it is lifted.
    if !trouble.ends_with("always") {
        let _ = fs::remove_file(home.join("trouble"));
    }
    let claude = args.iter().any(|a| a == "-p");
    let (resume, system, server, says) = if claude { begins_claude(&args) } else { begins_codex(&args) };
    noted(&home, "tokens", server.head.lines().next().and_then(|l| l.rsplit(' ').next()).expect("a token"));
    let mut one = One {
        claude,
        home,
        at,
        system,
        says,
        turns: after(&args, "--max-turns").map(|n| n.parse().expect("a number")),
        used: (0, 0),
        trouble,
        says_back: args.iter().any(|a| a == "--replay-user-messages"),
        begun: false,
    };
    one.runs(resume, &server);
}

/// What it was handed, and where more comes from.
type Begun = (Option<String>, String, Server, Receiver<Value>);

fn begins_claude(args: &[String]) -> Begun {
    let (says, come) = channel();
    let lines = args.windows(2).any(|w| w == ["--input-format", "stream-json"]);
    let feed = move || {
        let mut all = String::new();
        if !lines {
            std::io::stdin().read_to_string(&mut all).expect("read");
            let _ = says.send(json!({ "role": "user", "content": all }));
            return;
        }
        for line in std::io::stdin().lines().map_while(Result::ok) {
            let _ = says.send(person(&line));
        }
    };
    thread::spawn(feed);
    let system = fs::read_to_string(after(args, "--system-prompt-file").expect("instructions")).expect("read");
    let config: Value =
        serde_json::from_str(&fs::read_to_string(after(args, "--mcp-config").expect("a server")).expect("read"))
            .expect("JSON");
    let ours = &config["mcpServers"]["neue"];
    let token = ours["headers"]["Authorization"].as_str().expect("a token").trim_start_matches("Bearer ").to_string();
    let server = Server::reached(ours["url"].as_str().expect("where"), &token);
    (after(args, "--resume").map(String::from), system, server, come)
}

fn begins_codex(args: &[String]) -> Begun {
    let (says, come) = channel();
    let mut words = String::new();
    std::io::stdin().read_to_string(&mut words).expect("read");
    for file in args.iter().filter_map(|a| a.strip_prefix("--image=")).flat_map(|f| f.split(',')) {
        assert!(!fs::read(file).expect("the picture").is_empty());
        words += " [a picture]";
    }
    says.send(json!({ "role": "user", "content": words })).expect("sent");
    let url = args.iter().find_map(|a| a.strip_prefix("mcp_servers.neue.url=")).expect("where");
    let server = Server::reached(url, &std::env::var("NEUE_MCP_TOKEN").expect("a token"));
    (after(args, "resume").map(String::from), "Codex's own instructions.".into(), server, come)
}

struct One {
    claude: bool,
    home: PathBuf,
    at: String,
    system: String,
    says: Receiver<Value>,
    turns: Option<usize>,
    used: (i64, i64),
    trouble: String,
    says_back: bool,
    /// Its first message is begun on. Words queued behind it are taken up later, when it turns to them.
    begun: bool,
}

impl One {
    fn runs(&mut self, resume: Option<String>, server: &Server) {
        let place = |id: &str| self.home.join(format!("{id}.session"));
        let named = resume.clone().unwrap_or_else(neue_pages::library::new_id);
        let mut kept = match resume {
            Some(id) => {
                let Some(kept) = Kept::opened(place(&id)) else {
                    let why = format!("No conversation found with session ID: {id}");
                    if !self.claude {
                        eprintln!("Error: made-up words for a thread that is not there");
                        std::process::exit(1);
                    }
                    out(
                        &json!({ "type": "result", "subtype": "error_during_execution", "is_error": true, "errors": [why], "result": why, "usage": {} }),
                    );
                    eprintln!("{why}");
                    std::process::exit(1);
                };
                kept
            }
            None => Kept { at: place(&named), messages: Vec::new() },
        };
        if self.claude {
            out(
                &json!({ "type": "system", "subtype": "init", "session_id": named, "model": "lamp-1", "mcp_servers": [{ "name": "neue", "status": "connected" }] }),
            );
        } else {
            out(&json!({ "type": "thread.started", "thread_id": named }));
            out(&json!({ "type": "turn.started" }));
        }
        let (_, listed) = server.asks("tools/list", &json!({}));
        let tools: Vec<Value> = listed["result"]["tools"].as_array().expect("tools").iter().map(|t| json!({ "type": "function", "function": { "name": t["name"], "description": t["description"], "parameters": t["inputSchema"] } })).collect();
        // Its input closed after its answer is its end; a line that came after it is a turn of its own.
        while let Ok(first) = self.says.recv() {
            self.takes_in(&mut kept, first);
            if !self.answers(&mut kept, server, &Value::Array(tools.clone())) {
                std::process::exit(1);
            }
        }
    }

    /// A message the model is handed next. Claude Code says it back then, by the name it was written under, where it was asked to.
    fn takes_in(&self, kept: &mut Kept, mut message: Value) {
        let name = message.as_object_mut().and_then(|m| m.remove("uuid")).filter(Value::is_string);
        kept.adds(message.clone());
        if let Some(name) = name.filter(|_| self.says_back) {
            out(&json!({ "type": "user", "message": message, "uuid": name, "isReplay": true }));
        }
    }

    /// One turn to its end; whether it came to one.
    fn answers(&mut self, kept: &mut Kept, server: &Server, tools: &Value) -> bool {
        self.used = (0, 0);
        for n in 0.. {
            if self.turns.is_some_and(|most| n >= most) {
                let why = format!("Reached maximum number of turns ({n})");
                self.ends(Err(("error_max_turns", &why)));
                return false;
            }
            // What was written to it meanwhile is read before its next step.
            while let Ok(more) = self.says.try_recv() {
                self.takes_in(kept, more);
            }
            if n == 1 && !self.troubled() {
                return false;
            }
            // The first of a message is there as the model begins it, long before what it asks for is run.
            if self.claude {
                out(&json!({ "type": "stream_event", "event": { "type": "message_start" } }));
            }
            let (words, calls, used) = round(&self.at, &self.system, &kept.messages, tools);
            self.used = (self.used.0 + used.0, self.used.1 + used.1);
            let mut said = json!({ "role": "assistant", "content": words });
            if !calls.is_empty() {
                said["tool_calls"] = Value::Array(calls.clone());
            }
            kept.adds(said);
            self.speaks(&words, &calls);
            if calls.is_empty() {
                self.ends(Ok(&words));
                return true;
            }
            if n == 0 && !calls.is_empty() && !std::mem::replace(&mut self.begun, true) {
                begun_on(&kept.messages);
            }
            for c in &calls {
                let name = c["function"]["name"].as_str().expect("a name");
                let input: Value =
                    serde_json::from_str(c["function"]["arguments"].as_str().expect("words")).expect("JSON");
                let (head, answer) = server.asks("tools/call", &json!({ "name": name, "arguments": input }));
                let text = answer["result"]["content"][0]["text"]
                    .as_str()
                    .map_or_else(|| format!("no answer: {head}"), String::from);
                kept.adds(json!({ "role": "tool", "tool_call_id": c["id"], "content": text }));
                if self.claude {
                    let answer = json!([{ "type": "tool_result", "tool_use_id": c["id"], "content": text }]);
                    out(&json!({ "type": "user", "message": { "role": "user", "content": answer } }));
                } else {
                    let result = json!({ "content": [{ "type": "text", "text": text }], "structured_content": null });
                    out(
                        &json!({ "type": "item.completed", "item": { "id": "item_1", "type": "mcp_tool_call", "server": "neue", "tool": name, "result": result, "error": null, "status": "completed" } }),
                    );
                }
            }
        }
        true
    }

    /// Words and calls as each of the two prints them.
    fn speaks(&self, words: &str, calls: &[Value]) {
        if !self.claude {
            for c in calls {
                out(
                    &json!({ "type": "item.started", "item": { "id": "item_1", "type": "mcp_tool_call", "server": "neue", "tool": c["function"]["name"], "status": "in_progress" } }),
                );
            }
            if !words.is_empty() {
                out(
                    &json!({ "type": "item.completed", "item": { "id": "item_2", "type": "agent_message", "text": words } }),
                );
            }
            return;
        }
        for piece in words.split_inclusive(' ') {
            out(
                &json!({ "type": "stream_event", "event": { "type": "content_block_delta", "delta": { "type": "text_delta", "text": piece } } }),
            );
        }
        let mut content: Vec<Value> = calls.iter().map(|c| json!({ "type": "tool_use", "id": c["id"], "name": format!("mcp__neue__{}", c["function"]["name"].as_str().unwrap_or_default()), "input": {} })).collect();
        if !words.is_empty() {
            content.insert(0, json!({ "type": "text", "text": words }));
        }
        out(&json!({ "type": "assistant", "message": { "model": "lamp-1", "content": content } }));
        out(&json!({ "type": "rate_limit_event", "rate_limit_info": { "status": "allowed" } }));
    }

    fn ends(&self, how: Result<&str, (&str, &str)>) {
        let (input, output) = self.used;
        if self.claude {
            let mut end = json!({ "type": "result", "subtype": "success", "is_error": false, "total_cost_usd": 0.25, "usage": { "input_tokens": input, "output_tokens": output } });
            match how {
                Ok(words) => end["result"] = json!(words),
                Err(("success", why)) => (end["is_error"], end["result"]) = (json!(true), json!(why)),
                Err((kind, why)) => {
                    (end["is_error"], end["subtype"], end["errors"]) = (json!(true), json!(kind), json!([why]));
                }
            }
            return out(&end);
        }
        match how {
            Ok(_) => out(
                &json!({ "type": "turn.completed", "usage": { "input_tokens": input, "cached_input_tokens": 0, "output_tokens": output } }),
            ),
            Err((_, why)) => {
                out(&json!({ "type": "error", "message": why }));
                out(&json!({ "type": "turn.failed", "error": { "message": why } }));
            }
        }
    }

    /// What it was told to meet, after its first round; whether it goes on.
    fn troubled(&self) -> bool {
        match self.trouble.split(' ').next().unwrap_or_default() {
            "limit" => {
                if self.claude {
                    out(&json!({ "type": "rate_limit_event", "rate_limit_info": { "status": "rejected" } }));
                }
                self.ends(Err(("success", if self.claude { LIMIT } else { CODEX_LIMIT })));
            }
            "dies" => std::process::abort(),
            "hangs" => thread::sleep(Duration::from_mins(10)),
            "half" => {
                print!("{{\"type\":\"assistant\",\"message\":{{\"model\":\"lamp-1\",\"cont");
                std::io::stdout().flush().expect("said");
                std::process::exit(1);
            }
            "long" => {
                let much = "x".repeat(10 * 1024 * 1024);
                out(&json!({ "type": "system", "subtype": "noise", "words": much }));
                return true;
            }
            _ => return true,
        }
        false
    }
}

/// Of what the person said, the program was told again only what nothing had come of: said twice in its conversation, no call after
/// the first was answered before the next. One it was ended in before it had said a word of it may stand there.
fn nothing_begun_is_told_again(models: &Models, words: &str) {
    let last = models.asked.lock().expect("asked").last().cloned().expect("asked");
    let asked: Value = serde_json::from_str(&last).expect("JSON");
    let messages = asked["messages"].as_array().expect("messages");
    let told: Vec<usize> = (0..messages.len())
        .filter(|n| messages[*n]["role"] == "user" && messages[*n]["content"].to_string().contains(words))
        .collect();
    assert!(!told.is_empty(), "it was never told {words}");
    for between in told.windows(2) {
        let came = |m: &&Value| m["role"] == "tool" && m["content"] != "Interrupted.";
        let came = messages[between[0]..between[1]].iter().find(came);
        assert!(came.is_none(), "told again though it was at work on it: {words}: {came:?}");
    }
}

// ---- the evening -----------------------------------------------------------------------------------------------------

#[test]
fn an_evening_adds_up_on_each_plan() {
    for on in BOTH {
        let models = Models::serve(evening());
        let plans = Plans::installed(&models);
        let folder = DataRoot::scratch().expect("a folder");
        let mut app = App::opens(folder.root(), &models.at);
        plans.used_by(&mut app, on);
        app.says("How many lanterns?");
        app.until("work under way", |app| app.ai(|ai| (ai.running() && ai.session()?.turns.len() == 1).then_some(())));
        app.says("And how many paper ones?");
        app.answered();
        app.says("Once more");
        let talk = app.answered();
        for words in ["How many lanterns?", "And how many paper ones?", "Once more"] {
            let holds = |t: &&ChatTurn| t.person_words().iter().any(|w| w.contains(words));
            assert_eq!(talk.turns.iter().filter(holds).count(), 1, "{on}: {words}: {:#?}", talk.turns);
        }
        models.refused_nothing();
        app.adds_up(&talk, &models);
        let crew = app.runs.crews().shown(&talk.id).expect("a crew");
        assert!(crew.tasks.iter().all(|t| t.state == TaskState::Done), "{on}: {:?}", crew.tasks);
        app.until("the conversation kept", |app| app.kept().iter().any(|s| s.turns == talk.turns).then_some(()));
        plans.left_nothing(folder.root());
    }
}

/// Whatever becomes of the program, the person is told, nothing of it is left, and the same conversation goes on. What it said it
/// had used is counted.
#[test]
fn whatever_becomes_of_the_program_the_conversation_goes_on() {
    for on in BOTH {
        quick(Duration::from_secs(2), || {
            let models = Models::serve(evening());
            let plans = Plans::installed(&models);
            let folder = DataRoot::scratch().expect("a folder");
            let mut app = App::opens(folder.root(), &models.at);
            plans.used_by(&mut app, on);
            let mut took = Duration::MAX;
            let limit = if on == "codex" { CODEX_LIMIT } else { LIMIT };
            let name = if on == "codex" { "codex stopped" } else { "claude stopped" };
            for (n, (trouble, why)) in
                [("limit", limit), ("dies", name), ("half", name), ("hangs", ""), ("long", "")].into_iter().enumerate()
            {
                plans.meets(trouble);
                app.says(&format!("How many lanterns, time {n}?"));
                if trouble == "hangs" {
                    app.until("it hangs", |app| app.ai(AiState::running).then_some(()));
                    thread::sleep(Duration::from_millis(700));
                    assert!(app.ai(AiState::running));
                    let began = Instant::now();
                    hands::stops(&mut app.host.app);
                    app.host.dispatch(Input::Tick);
                    took = began.elapsed();
                    assert!(!app.ai(AiState::running));
                } else {
                    app.until("it is over", |app| {
                        app.ai(|ai| (!ai.running() && ai.waiting().is_empty()).then_some(()))
                    });
                }
                let wrong = app.ai(|ai| ai.wrong().map(String::from)).unwrap_or_default();
                assert!(
                    if why.is_empty() { wrong.is_empty() } else { wrong.contains(why) },
                    "{on}, {trouble}: {wrong}"
                );
                app.says(&format!("Go on, time {n}"));
                let talk = app.answered();
                for words in [format!("How many lanterns, time {n}?"), format!("Go on, time {n}")] {
                    let holds = |t: &&ChatTurn| t.person_words().iter().any(|w| w.contains(&words));
                    assert_eq!(talk.turns.iter().filter(holds).count(), 1, "{on}, {trouble}: {words}");
                }
                // It is the same conversation of the program's: what was said before is before it.
                let last = models.asked.lock().expect("asked").last().cloned().expect("asked");
                assert!(last.contains("How many lanterns, time 0?"), "{on}, {trouble}");
                nothing_begun_is_told_again(&models, &format!("How many lanterns, time {n}?"));
                models.refused_nothing();
            }
            app.nobody_is_left_at_work();
            plans.left_nothing(folder.root());
            took
        });
    }
}

/// A limit met after work was done: Claude Code says what that used, and it is counted.
#[test]
fn what_a_run_used_before_its_limit_is_counted() {
    let models = Models::serve(evening());
    let plans = Plans::installed(&models);
    let folder = DataRoot::scratch().expect("a folder");
    let mut app = App::opens(folder.root(), &models.at);
    plans.used_by(&mut app, "claude-code");
    plans.meets("limit");
    app.says("How many lanterns?");
    app.until("it is over", |app| app.ai(|ai| ai.wrong().is_some()).then_some(()));
    let talk = app.ai(|ai| ai.session().cloned()).expect("a conversation");
    app.adds_up(&talk, &models);
}

/// An agent that comes to its last step on a plan: what it found is its report, said to be cut short, and what it used is counted.
#[test]
fn an_agent_out_of_steps_on_a_plan_reports_what_it_has() {
    let by_day = evening();
    let models = Models::serve(Arc::new(move |body, tools| {
        if !body.contains("You are a helper") {
            return by_day(body, tools);
        }
        vec![
            json!({ "text": format!("So far I have counted {tools}.") }),
            json!({ "name": "calculate", "input": { "expression": format!("{tools}+1") } }),
        ]
    }));
    for on in ["like", "claude-code"] {
        let plans = Plans::installed(&models);
        let folder = DataRoot::scratch().expect("a folder");
        let mut app = App::opens(folder.root(), &models.at);
        plans.used_by(&mut app, on);
        models.gave.store(0, Ordering::SeqCst);
        app.says("How many lanterns?");
        let talk = app.answered();
        let crew = app.runs.crews().shown(&talk.id).expect("a crew");
        let sent = &crew.tasks[0];
        assert!(sent.report.contains("So far I have counted 1"), "{on}: {sent:?}");
        assert_eq!(sent.state, TaskState::Done, "{on}: {sent:?}");
        app.adds_up(&talk, &models);
    }
}

/// A plan's limit under a campaign: its unit is not failed, it waits and is tried again, and what it writes once the plan
/// answers is kept.
#[test]
fn a_campaign_waits_out_a_plan_s_limit() {
    for on in BOTH {
        let models = Models::serve(campaign());
        let plans = Plans::installed(&models);
        let home = Home::new();
        let mut app = App::opens(&home.root(), &models.at);
        plans.used_by(&mut app, on);
        plans.meets("limit always");
        let deck = a_deck(&mut app, "Lanterns");
        campaigns_by(&mut app, std::slice::from_ref(&deck), on);
        let id = campaign_on(&app, &deck);
        let log = |app: &App| {
            let read = app.root.read(&format!("ai/{}", swarm_paths::log(&id))).unwrap_or_default();
            String::from_utf8(read).expect("text")
        };
        app.until("a unit's end", |app| {
            let log = log(app);
            (log.contains("unit-ended") || log.contains("requeued")).then_some(())
        });
        let said = log(&app);
        assert!(said.contains("its connection is busy") && !said.contains("unit-ended"), "{on}: {said}");
        let _ = fs::remove_file(plans.home().join("trouble"));
        app.until("a Keep", |app| (!titles(app, &deck).is_empty()).then_some(()));
        let swarm = crews::swarm(&app.host.app).expect("it runs here");
        spawned(move || drop(swarm.stop(&id)));
        app.until("it stopped", |app| {
            let swarm = crews::swarm(&app.host.app)?;
            (swarm.at_work() == 0 && app.runs.crews().all_working().is_empty()).then_some(())
        });
        models.refused_nothing();
        plans.left_nothing(&home.root());
    }
}

/// Stopped wherever it stands, in the middle of a tool or of its first word, and spoken to at once.
#[test]
fn stop_at_any_moment_leaves_a_conversation_on_a_plan_that_goes_on() {
    for on in BOTH {
        let models = Models::serve(evening());
        let plans = Plans::installed(&models);
        let folder = DataRoot::scratch().expect("a folder");
        let mut app = App::opens(folder.root(), &models.at);
        plans.used_by(&mut app, on);
        for n in 0..24u64 {
            app.says(&format!("How many lanterns, time {n}?"));
            if n % 2 == 0 {
                app.says("And paper ones?");
            }
            let until = Instant::now() + Duration::from_millis((n * 37) % 400);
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
        app.nobody_is_left_at_work();
        // Whatever it was stopped in, what was said is said once, and the program has heard of it.
        for n in 0..24 {
            let words = format!("How many lanterns, time {n}?");
            let holds = |t: &&ChatTurn| t.person_words().iter().any(|w| w.contains(&words));
            assert_eq!(talk.turns.iter().filter(holds).count(), 1, "{on}: {words}");
            nothing_begun_is_told_again(&models, &words);
        }
        plans.left_nothing(folder.root());
    }
}

/// Queued, stopped, and queued again, at any step of an answer and as the next one begins: what stood in the box after a Stop is
/// sent as it is. Every word reaches the program, none twice once something came of it, and the conversation has each once.
#[test]
fn queued_stopped_and_queued_again_nothing_is_lost_or_told_twice() {
    for on in BOTH {
        // A step takes no longer than a line needs to reach the app on a busy computer: what tells the two apart is what the program says
        // back, and that it is heard out after a Stop (B1621).
        let models = Models::serve(Arc::new(|_, tools| {
            thread::sleep(Duration::from_millis(20));
            if tools < 3 { call("calculate", json!({ "expression": "1+2" })) } else { words("There are three.") }
        }));
        let plans = Plans::installed(&models);
        let folder = DataRoot::scratch().expect("a folder");
        let mut app = App::opens(folder.root(), &models.at);
        plans.used_by(&mut app, on);
        // Moments of a made-up person, the same each time, or others where they are asked for.
        let mut moment = dice().unwrap_or(7);
        let mut wait = |app: &mut App, most: u64| {
            moment = moment.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            let until = Instant::now() + Duration::from_millis((moment >> 33) % most);
            while Instant::now() < until {
                app.host.dispatch(Input::Tick);
                thread::sleep(Duration::from_millis(1));
            }
        };
        let mut said = Vec::new();
        for n in 0..ROUNDS {
            for of in 0..=n % 4 {
                let words = format!("Lantern {n} of {of}?");
                app.says(&words);
                said.push(words);
                wait(&mut app, if of == 0 { 900 } else { 220 });
            }
            if n % 5 == 4 {
                app.until("it is over", |app| app.ai(|ai| (!ai.running() && ai.waiting().is_empty()).then_some(())));
                continue;
            }
            hands::stops(&mut app.host.app);
            if n % 3 != 0 {
                wait(&mut app, 60);
            }
            app.host.dispatch(Input::Tick);
            // What came back to the box is sent again.
            app.press("ai:send");
            wait(&mut app, 500);
        }
        app.says("Go on");
        app.until("it is over", |app| app.ai(|ai| (!ai.running() && ai.waiting().is_empty()).then_some(())));
        let talk = app.answered();
        models.refused_nothing();
        app.nobody_is_left_at_work();
        for words in &said {
            let times: usize =
                talk.turns.iter().flat_map(ChatTurn::person_words).map(|w| w.matches(words.as_str()).count()).sum();
            assert_eq!(times, 1, "{on}: {words}");
            nothing_begun_is_told_again(&models, words);
        }
        plans.left_nothing(folder.root());
    }
}

/// A conversation from another computer, or whose app has forgotten it: begun again with what was said, on both.
#[test]
fn a_conversation_the_plan_s_app_does_not_know_is_begun_again() {
    for on in BOTH {
        let models = Models::serve(evening());
        let plans = Plans::installed(&models);
        let folder = DataRoot::scratch().expect("a folder");
        let mut app = App::opens(folder.root(), &models.at);
        plans.used_by(&mut app, on);
        app.says("How many lanterns?");
        app.answered();
        for f in fs::read_dir(plans.home()).expect("listed").flatten() {
            if f.path().extension().is_some_and(|e| e == "session") {
                fs::remove_file(f.path()).expect("gone");
            }
        }
        app.says("Go on");
        let talk = app.answered();
        let last = models.asked.lock().expect("asked").last().cloned().expect("asked");
        assert!(last.contains("How many lanterns?") && last.contains("There are three."), "{on}: {last}");
        app.adds_up(&talk, &models);
        plans.left_nothing(folder.root());
    }
}

/// Three agents at once, each on a launch of its own with a server of its own that offers its role's tools alone, and a
/// picture sent with the words.
#[test]
fn three_agents_on_a_plan_each_have_their_own_server() {
    let by_day = evening();
    let models = Models::serve(Arc::new(move |body, tools| {
        if body.contains("You are a helper") {
            thread::sleep(Duration::from_millis(60));
            return by_day(body, tools);
        }
        let sends = |n: usize| json!({ "name": "agent_spawn", "input": { "role": "scout", "brief": format!("Count shelf {n}") } });
        match tools {
            0 => (0..3).map(sends).collect(),
            3..=5 => call("agent_wait", json!({ "seconds": 20 })),
            _ => words("There are nine."),
        }
    }));
    for on in BOTH {
        let plans = Plans::installed(&models);
        let folder = DataRoot::scratch().expect("a folder");
        let mut app = App::opens(folder.root(), &models.at);
        plans.used_by(&mut app, on);
        models.gave.store(0, Ordering::SeqCst);
        models.asked.lock().expect("asked").clear();
        let picture = include_bytes!("../../../../../fixtures/ui/foil/scene/art/900000006.png");
        neue_pages::ai::pictures::attach(&mut app.host.app, "lamp.png", picture);
        app.until("the picture ready", |app| app.host.lay_out()?.placed.press_at("ai:out:1").map(drop));
        app.says("How many lanterns?");
        let talk = app.answered();
        let crew = app.runs.crews().shown(&talk.id).expect("a crew");
        assert_eq!(crew.tasks.len(), 3, "{on}");
        assert!(crew.tasks.iter().all(|t| t.state == TaskState::Done), "{on}: {:?}", crew.tasks);
        app.adds_up(&talk, &models);
        let asked = models.asked.lock().expect("asked").clone();
        assert!(asked.iter().any(|b| b.contains("[a picture]")), "{on}: no picture came");
        for body in &asked {
            let offers = body.contains("\"name\":\"agent_spawn\"");
            assert!(!(offers && body.contains("You are a helper")), "{on}: an agent has the panel's tools");
        }
        // The panel's launch and its three agents', none with another's token.
        let tokens = plans.lines("tokens");
        assert_eq!(tokens.iter().collect::<BTreeSet<_>>().len(), 4, "{on}");
        models.refused_nothing();
        plans.left_nothing(folder.root());
    }
}

/// The app ended by force while a plan's app works for it, or hangs: nothing of it runs on, and opened again the conversation
/// goes on and nothing it was handed is left.
#[test]
fn the_app_ended_by_force_leaves_no_program_behind() {
    let models = Models::serve(evening());
    for round in 0..12u64 {
        let on = BOTH[usize::try_from(round % 2).expect("few")];
        let plans = Plans::installed(&models);
        if round % 3 == 0 {
            plans.meets("hangs");
        }
        let mut home = Home::new();
        home.plan = Some((plans.base.path().into(), on.into()));
        home.ended(&models, "talk", Duration::from_millis(60 + round * 113));
        plans.nothing_runs();
        let _ = fs::remove_file(plans.home().join("trouble"));
        let mut app = App::opens(&home.root(), &models.at);
        plans.used_by(&mut app, on);
        for session in &app.kept() {
            hands::open_kept(&mut app.host.app, &session.id);
            app.says("Go on");
            let went = app.answered();
            assert!(went.id == session.id && went.turns.len() > session.turns.len(), "round {round}");
            models.refused_nothing();
            for words in session.turns.iter().flat_map(ChatTurn::person_words) {
                nothing_begun_is_told_again(&models, &words);
            }
        }
        app.nobody_is_left_at_work();
        app.host.closing();
        if !plans.lines("tokens").is_empty() {
            plans.left_nothing(&home.root());
        }
    }
}

/// The app closed as it should be while a plan's app works for it: nothing runs on.
#[test]
fn the_app_closed_leaves_no_program_behind() {
    let models = Models::serve(evening());
    for round in 0..8u64 {
        let on = BOTH[usize::try_from(round % 2).expect("few")];
        let plans = Plans::installed(&models);
        let home = Home::new();
        let mut app = App::opens(&home.root(), &models.at);
        plans.used_by(&mut app, on);
        if round < 2 {
            plans.meets("hangs");
        }
        app.says("How many lanterns?");
        app.until("it is begun", |_| (!plans.lines("tokens").is_empty()).then_some(()));
        thread::sleep(Duration::from_millis(round * 70));
        app.host.closing();
        drop(app);
        plans.left_nothing(&home.root());
        let mut app = App::opens(&home.root(), &models.at);
        plans.used_by(&mut app, on);
        let kept = app.kept();
        assert_eq!(kept.len(), 1, "round {round}");
        hands::open_kept(&mut app.host.app, &kept[0].id);
        app.says("Go on");
        app.answered();
        models.refused_nothing();
        app.host.closing();
    }
}

/// The same week over a plan: its conversation gone on with by the program's own session, day after day.
#[test]
fn a_week_goes_by_on_each_plan() {
    for on in BOTH {
        let models = Models::serve(week());
        let plans = Plans::installed(&models);
        let mut home = Home::new();
        home.plan = Some((plans.base.path().into(), on.into()));
        a_week(&models, &home);
        plans.left_nothing(&home.root());
    }
}

/// A campaign whose units and advisor are on a plan, the app ended by force under it.
#[test]
fn a_campaign_on_a_plan_goes_on_to_a_keep_after_the_app_was_ended() {
    for on in BOTH {
        let models = Models::serve(campaign());
        let plans = Plans::installed(&models);
        let homes = || Home { plan: Some((plans.base.path().into(), on.into())), ..Home::new() };
        ended_campaigns(&models, 5, &homes);
        plans.nothing_runs();
    }
}

/// An orchestrator on a plan has a loop of its own: told that its budget is spent, it has one round more there too, however many calls of
/// the first were refused, and its program is ended once it asks for tools again. A plan's share that cannot be read is spent.
#[test]
fn a_swarm_on_a_plan_whose_budget_is_spent_is_asked_once_more() {
    for on in BOTH {
        for asks_on in [true, false] {
            let round = move |_: &str, tools: usize| {
                let mut says = words("I look.");
                if asks_on || tools == 0 {
                    says.extend(call("get_deck", json!({})));
                    says.extend(call("app_state", json!({})));
                    says.extend(call("get_deck", json!({})));
                }
                says
            };
            let models = Models::serve(Arc::new(round));
            let plans = Plans::installed(&models);
            let home = Home::new();
            let mut app = App::opens(&home.root(), &models.at);
            plans.used_by(&mut app, on);
            app.host.dispatch(Input::Tick);
            let budget = RunBudget { kind: PLAN.into(), plan_percent: 10, ..RunBudget::default() };
            let profile = RunProfile { budget, ..run_profile::preset(OVERNIGHT, "ask", None, None) };
            let runs = app.runs.clone();
            spawned(move || drop(runs.starts("Count the lanterns.", &profile, operator_words::BY).expect("begun")));
            let id = app.until("its run over", |app| {
                let logs = app.crew_logs("");
                let over = logs.iter().any(|crew| crew.over) && !app.ai(AiState::running);
                over.then(|| app.ai(|ai| ai.session().map(|s| s.id.clone()))).flatten()
            });
            let later = Instant::now() + Duration::from_millis(2_500);
            while Instant::now() < later {
                app.host.dispatch(Input::Tick);
                thread::sleep(Duration::from_millis(5));
            }
            let (asked, talk) = (models.asked.lock().expect("asked").len(), app.ai(|ai| ai.session().cloned()));
            let turns = talk.expect("it").turns;
            // It asks again in the moment it takes to end it, at the most.
            assert!(asked == 2 || asks_on && asked == 3, "{on}: {asked}");
            let texts: Vec<_> = turns.iter().map(ChatTurn::text).collect();
            assert!(texts[1].contains("I look."), "{on}: what it said stays: {texts:?}");
            let ended = crew_carry_on::ended_there();
            assert_eq!(texts.iter().filter(|t| **t == ended).count(), usize::from(asks_on), "{on}: {texts:?}");
            assert_eq!(turns.iter().filter(|t| t.by == crew_carry_on::BY).count(), usize::from(asks_on), "{on}");
            let why = app.crew_logs(&id).iter().find_map(|crew| crew.over_why.clone());
            assert_eq!(why.as_deref(), Some(crew_carry_on::SPENT), "{on}");
            plans.nothing_runs();
            app.host.closing();
        }
    }
}
