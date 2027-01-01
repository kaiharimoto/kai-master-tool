//! `FakeDesk`: a data folder as a night's run leaves it, with keys planted where the app keeps them and where it never
//! should: no tool's answer may hold [`SECRET`]. And a client that says HTTP by hand.
#![allow(dead_code)] // Each test takes what it needs.
#![allow(clippy::disallowed_types)] // The client is the tests' own.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use neue_core::ai::chat::{ToolResult, ToolUse};
use neue_core::ai::crew::crew_log::{self, CrewEntry};
use neue_core::json::{self, Element, Object};
use neue_core::operator::desk_sight::{ShotBox, SightNode};
use neue_core::operator::operator_door::Way;
use neue_core::operator::operator_log::{OperatorCall, OperatorRefusal};
use neue_core::stored::generated::OperatorPrefs;
use neue_operator::center;
use neue_operator::desk::Desk;
use neue_operator::sight::Shot;
use neue_operator::tools::{Tools, Who};
use neue_profile::DataRoot;
use tempfile::TempDir;

/// The key that is planted: made up, as long as a real one.
pub const SECRET: &str = "sk-PLANTED-5ecret-value-0123456789";

/// The switch on, and nothing else changed.
pub fn on() -> OperatorPrefs {
    OperatorPrefs { on: true, ..center::off() }
}

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |t| t.as_millis() as i64)
}

/// What a test may change of the window.
type Draws = Box<dyn Fn(Option<ShotBox>) -> Result<Shot, String> + Send + Sync>;

pub struct FakeDesk {
    dir: TempDir,
    root: DataRoot,
    pub prefs: Mutex<OperatorPrefs>,
    pub token: Mutex<Option<String>>,
    pub calls: Mutex<Vec<OperatorCall>>,
    pub refusals: Mutex<Vec<OperatorRefusal>>,
    pub draws: Mutex<Draws>,
    pub tree: Mutex<Result<SightNode, String>>,
    pub live: Mutex<Vec<String>>,
    /// Keys kept beside the one that is planted.
    pub more: Mutex<Vec<String>>,
    /// The number Settings' Test knocks with.
    pub nonce: Mutex<Option<String>>,
    /// Its clock.
    pub zone: Mutex<neue_host::log::Zone>,
    /// How far its clock is ahead, in milliseconds.
    pub ahead: AtomicI64,
}

pub fn jpeg() -> Vec<u8> {
    vec![255, 216, 255, 224, 1, 2, 3]
}

impl FakeDesk {
    pub fn new() -> Arc<Self> {
        let dir = TempDir::new().expect("a folder");
        let root = DataRoot::open_at(dir.path()).expect("the wall lets it be");
        let shot = || Shot { jpeg: jpeg(), window: (0, 0), part: None, pixels: Vec::new(), size: (0, 0) };
        let desk = Self {
            dir,
            root,
            prefs: Mutex::new(on()),
            token: Mutex::new(Some("c0ffee".repeat(10) + "abcd")),
            calls: Mutex::default(),
            refusals: Mutex::default(),
            draws: Mutex::new(Box::new(move |_| Ok(shot()))),
            tree: Mutex::new(Err("This desk has no window to read".to_string())),
            live: Mutex::default(),
            more: Mutex::default(),
            nonce: Mutex::default(),
            zone: Mutex::new(|_| 0),
            ahead: AtomicI64::default(),
        };
        desk.plant();
        Arc::new(desk)
    }

    pub fn path(&self, name: &str) -> PathBuf {
        let path = self.dir.path().join(name);
        std::fs::create_dir_all(path.parent().expect("a folder")).expect("the folder");
        path
    }

    pub fn write(&self, name: &str, text: impl AsRef<[u8]>) {
        std::fs::write(self.path(name), text).expect("written");
    }

    fn plant(&self) {
        let token = self.token();
        self.write(
            "secrets/credentials.json",
            json::to_text(&object(&[("ai:made-up", SECRET), ("operator:token", &token)])),
        );
        self.write("ai/credentials.json", format!("{{\"old\":\"{SECRET}\"}}"));
        self.write("browser/Default/Cookies", format!("session={SECRET}"));
        self.write("cli-run/mcp-1.json", format!("Bearer {SECRET}"));
        let lines: Vec<String> = (1..=400).map(|n| format!("2026-12-04 02:{} line {n}", n % 60)).collect();
        self.write("logs/neue.log", lines.join("\n") + "\n2026-12-04 03:00 crew c1 task t2 stalled\n");
        // A key that a bug let into an ordinary file: withheld all the same.
        self.write("ai/notes.md", format!("The key was {SECRET}, written by mistake."));
        let of = |seq, at, from: &str, kind: &str| CrewEntry { seq, ..CrewEntry::new(at, from, kind) };
        let spawned = |seq, at, task: &str, text: &str, role: &str, lane: &str| CrewEntry {
            text: text.to_string(),
            role: Some(role.to_string()),
            parent: Some("root".to_string()),
            steps: Some(40),
            lane: Some(lane.to_string()),
            ..of(seq, at, task, crew_log::SPAWNED)
        };
        let ended = |seq, at, task: &str, state: &str, text: &str| CrewEntry {
            state: Some(state.to_string()),
            text: text.to_string(),
            ..of(seq, at, task, crew_log::ENDED)
        };
        let entries = [
            CrewEntry {
                model: Some("a-model".to_string()),
                ..spawned(1, 1_000, "t1", "Study the deck", "worker", "api:conn-1")
            },
            of(2, 1_100, "t1", crew_log::STARTED),
            spawned(3, 1_200, "t2", "Write the guide", "writer", "cli:conn-2"),
            of(4, 1_300, "t2", crew_log::STARTED),
            CrewEntry { input: 1_000, output: 200, cost_usd: Some(0.25), ..of(5, 2_000, "t1", crew_log::SPENT) },
            ended(6, 3_000, "t1", crew_log::DONE, ""),
            ended(7, 9_000, "t2", crew_log::FAILED, "Stalled: no progress in 20 minutes"),
        ];
        let lines: Vec<String> = entries.iter().map(|e| crew_log::line(e).expect("a line") + "\n").collect();
        self.write("ai/crews/c1/log-1000.jsonl", lines.concat());
        self.write("ai/crews/c1/t2/session.json", "{}");
        self.write("ai/swarm/camp1/campaign.json", r#"{"id":"camp1","name":"Overnight","deck":"d1"}"#);
        self.write("ai/swarm/camp1/journal.jsonl", "{\"at\":1,\"text\":\"Paused: the connection refused its key\"}\n");
        self.write(
            "ai/courses/study1/course.json",
            format!("{{\"state\":\"reading\",\"note\":\"{SECRET}\",\"at\":3}}"),
        );
        // A link out of the folder, and one inside it to the keys: neither is followed.
        #[cfg(unix)]
        {
            let elsewhere = self.dir.path().parent().expect("above it");
            std::os::unix::fs::symlink(elsewhere, self.path("ai/out")).expect("a link");
            std::os::unix::fs::symlink(self.path("secrets"), self.path("ai/keys")).expect("a link");
        }
    }

    pub fn token(&self) -> String {
        self.token.lock().expect("the token").clone().unwrap_or_default()
    }

    pub fn change(&self, change: impl FnOnce(&mut OperatorPrefs)) {
        change(&mut self.prefs.lock().expect("the switches"));
    }

    pub fn logged(&self) -> Vec<OperatorCall> {
        self.calls.lock().expect("the calls").clone()
    }

    /// Knocks refused, from one address or all.
    pub fn knocks(&self, address: Option<&str>) -> i32 {
        let rows = self.refusals.lock().expect("the refusals");
        rows.iter().filter(|r| address.is_none_or(|a| r.address == a)).map(|r| r.count).sum()
    }
}

impl Desk for FakeDesk {
    fn data(&self) -> &DataRoot {
        &self.root
    }
    fn version(&self) -> &'static str {
        "9.9.9-test"
    }
    fn now(&self) -> i64 {
        now() + self.ahead.load(Ordering::SeqCst)
    }
    fn zone(&self) -> neue_host::log::Zone {
        *self.zone.lock().expect("the zone")
    }
    fn token(&self) -> Option<String> {
        self.token.lock().expect("the token").clone()
    }
    fn prefs(&self) -> OperatorPrefs {
        self.prefs.lock().expect("the switches").clone()
    }
    fn probe_nonce(&self) -> Option<String> {
        self.nonce.lock().expect("the number").clone()
    }
    fn live(&self) -> Result<String, String> {
        Ok("App: Neue Master Tool 9.9.9-test\nConnections:\n- conn-1: made-up \u{b7} Main \u{b7} model a-model \u{2190} the \
            panel's\n"
            .to_string())
    }
    fn report(&self, back: usize) -> Result<String, String> {
        if back == 0 { Ok(format!("Changed: 2 lines. {SECRET}")) } else { Err("There is no page so far back.".into()) }
    }
    fn live_crews(&self) -> Vec<String> {
        self.live.lock().expect("the crews").clone()
    }
    fn prefs_json(&self) -> Result<String, String> {
        Ok(r#"{"theme":"PAPER","operator":{"on":true},"ai":{"connections":[{"id":"conn-1","provider":"made-up"}]}}"#
            .to_string())
    }
    fn shot(&self, _phone: bool, crop: Option<ShotBox>) -> Result<Shot, String> {
        (self.draws.lock().expect("the window"))(crop)
    }
    fn tree(&self, _phone: bool) -> Result<SightNode, String> {
        self.tree.lock().expect("the tree").clone()
    }
    fn secrets(&self) -> Vec<String> {
        let mut keys = self.more.lock().expect("the keys").clone();
        keys.extend([SECRET.to_string(), self.token()]);
        keys
    }
    fn called(&self, call: OperatorCall) {
        self.calls.lock().expect("the calls").push(call);
    }
    fn refused(&self, rows: &[OperatorRefusal]) {
        self.refusals.lock().expect("the refusals").extend_from_slice(rows);
    }
}

pub fn object(entries: &[(&str, &str)]) -> Element {
    let mut out = Object::default();
    for (key, value) in entries {
        out.put(*key, Element::string(*value));
    }
    Element::Object(out)
}

/// An object read from its text.
pub fn parsed(text: &str) -> Object {
    match json::parse_strict(text) {
        Ok(Element::Object(o)) => o,
        other => panic!("not an object: {text}: {other:?}"),
    }
}

/// The tools with no server before them.
pub fn tools(desk: &Arc<FakeDesk>) -> Tools {
    Tools::new(Arc::clone(desk) as Arc<dyn Desk>, Arc::default())
}

pub fn ask(tools: &Tools, name: &str, input: &str) -> ToolResult {
    let call = ToolUse {
        id: "t".to_string(),
        name: name.to_string(),
        input: parsed(input),
        extra: None,
        extra_from: String::new(),
    };
    tools.call(&call, &Who { way: Way::Here, address: "127.0.0.1".to_string() })
}

/// What came back over HTTP.
#[derive(Debug, Clone)]
pub struct Came {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

impl Came {
    pub fn header(&self, name: &str) -> &str {
        self.headers.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)).map_or("", |(_, v)| v)
    }

    /// The `result` of the one answer there is.
    pub fn result(&self) -> Object {
        match parsed(&self.body).get("result") {
            Some(Element::Object(o)) => o.clone(),
            _ => panic!("no result: {}", self.body),
        }
    }
}

/// One request, whole, said to 127.0.0.1.
pub fn http(port: u16, method: &str, path: &str, headers: &[(&str, &str)], body: &[u8]) -> Came {
    let mut socket = TcpStream::connect(("127.0.0.1", port)).expect("the door is open");
    let mut head = format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Length: {}\r\n", body.len());
    for (name, value) in headers {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    head.push_str("\r\n");
    socket.write_all(head.as_bytes()).expect("said");
    // A request refused by its head alone may be answered before its body is taken.
    let _ = socket.write_all(body);
    let mut came = Vec::new();
    socket.read_to_end(&mut came).expect("answered");
    let text = String::from_utf8(came).expect("text");
    let (head, body) = text.split_once("\r\n\r\n").expect("a head");
    let mut lines = head.split("\r\n");
    let status = lines.next().and_then(|l| l.split(' ').nth(1)).and_then(|s| s.parse().ok()).expect("a status");
    let headers = lines.filter_map(|l| l.split_once(": ")).map(|(n, v)| (n.to_string(), v.to_string())).collect();
    Came { status, headers, body: body.to_string() }
}

pub fn rpc(method: &str, params: &str) -> String {
    format!(r#"{{"jsonrpc":"2.0","id":1,"method":"{method}","params":{params}}}"#)
}

/// The words of a tool's result.
pub fn text(result: &Object) -> String {
    let Some(Element::Array(content)) = result.get("content") else { panic!("no content: {result:?}") };
    let Some(Element::Object(first)) = content.first() else { panic!("nothing in it") };
    neue_core::ai::tool_spec::string(first, "text").expect("text").to_string()
}

/// The picture in a tool's result: its type and its base64.
pub fn image(result: &Object) -> (String, String) {
    let Some(Element::Array(content)) = result.get("content") else { panic!("no content: {result:?}") };
    let said = |o: &Object, key| neue_core::ai::tool_spec::string(o, key).unwrap_or_default().to_string();
    let one = content.iter().find_map(|e| match e {
        Element::Object(o) if said(o, "type") == "image" => Some((said(o, "mimeType"), said(o, "data"))),
        _ => None,
    });
    one.expect("a picture")
}

pub fn failed(result: &Object) -> bool {
    neue_core::ai::tool_spec::bool(result, "isError") == Some(true)
}

/// The first whole number after `mark`.
pub fn number_after(text: &str, mark: &str) -> Option<usize> {
    let rest = text.split_once(mark)?.1;
    let end = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
    rest[..end].parse().ok()
}
