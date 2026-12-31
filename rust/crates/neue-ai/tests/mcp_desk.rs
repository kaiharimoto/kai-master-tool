//! `AiEndToEndTest`'s and `PrivateFoldersTest`'s parts on the app's MCP server, transcribed by name, and what Kotlin has no
//! test of: its `Host`, a tool that waits while others are answered, one that breaks, its end, and a command-line app's own
//! call through it. The tools are made up, and nothing leaves this device.
#![allow(clippy::disallowed_types)] // Whoever asks is this test.

mod common;
#[path = "../../neue-sound/tests/common/quick.rs"]
mod quick;

use std::io::{Read, Write};
use std::net::TcpStream;
use std::ops::ControlFlow;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::{SOON, StandIn, alive, eventually};
use neue_ai::cli_backend::{CliApp, CliBackend};
use neue_ai::mcp_desk::{self, McpHandle, Runners};
use neue_core::ai::agent_loop::{BackendEvent, ModelBackend, Thrown, ToolRunner, TurnRequest};
use neue_core::ai::chat::{ChatTurn, Part, Role, Text, ToolResult, ToolUse};
use neue_core::ai::mcp::mcp_server_core::ServerWords;
use neue_core::ai::tool_spec::{ToolGroup, ToolSpec};
use neue_core::json::Object;
use neue_net::live::Stop;
use quick::quick;

struct Runs<F>(Arc<F>);

impl<F: Fn(&ToolUse) -> Result<ToolResult, Thrown>> ToolRunner for Runs<F> {
    fn run(&mut self, call: &ToolUse) -> Result<ToolResult, Thrown> {
        (self.0)(call)
    }
}

fn runners(does: impl Fn(&ToolUse) -> Result<ToolResult, Thrown> + Send + Sync + 'static) -> Runners {
    let does = Arc::new(does);
    Box::new(move || Box::new(Runs(Arc::clone(&does))))
}

fn said(call: &ToolUse, words: &str) -> ToolResult {
    ToolResult::new(&call.id, &call.name, words)
}

fn tool(name: &str) -> ToolSpec {
    ToolSpec::new(name, "A tool made up", Object::default(), ToolGroup::App)
}

fn server(does: impl Fn(&ToolUse) -> Result<ToolResult, Thrown> + Send + Sync + 'static) -> McpHandle {
    mcp_desk::own("9.9.9", vec![tool("made_up"), tool("other")], runners(does)).expect("a server")
}

fn at(server: &McpHandle) -> String {
    let url = &server.reaches().url;
    url.strip_prefix("http://").and_then(|u| u.strip_suffix("/mcp")).expect("on this device").to_string()
}

/// What is said to what is written, whole; empty when it is let go of without a word.
fn raw(server: &str, words: &str) -> String {
    let Ok(mut socket) = TcpStream::connect(server) else { return String::new() };
    socket.set_read_timeout(Some(SOON)).expect("a time");
    let _ = socket.write_all(words.as_bytes());
    let mut said = String::new();
    let _ = socket.read_to_string(&mut said);
    said
}

fn ask(server: &McpHandle, headers: &str, body: &str) -> String {
    let (at, token) = (at(server), &server.reaches().token);
    let length = body.len();
    raw(
        &at,
        &format!(
            "POST /mcp HTTP/1.1\r\nHost: {at}\r\nAuthorization: Bearer {token}\r\n{headers}Content-Length: {length}\r\n\r\n{body}"
        ),
    )
}

fn status(said: &str) -> u16 {
    said.split(' ').nth(1).and_then(|s| s.parse().ok()).unwrap_or(0)
}

fn call(id: i32, name: &str) -> String {
    format!(r#"{{"jsonrpc":"2.0","id":{id},"method":"tools/call","params":{{"name":"{name}","arguments":{{}}}}}}"#)
}

const PING: &str = r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#;

/// `theMcpServerAnswersOverHttpAndOnlyWithTheToken`.
#[test]
fn the_mcp_server_answers_over_http_and_only_with_the_token() {
    let server = server(|c| Ok(said(c, "ok")));
    let (here, token) = (at(&server), server.reaches().token.clone());
    let with = |authorization: &str| {
        status(&raw(
            &here,
            &format!("POST /mcp HTTP/1.1\r\nHost: {here}\r\n{authorization}Content-Length: 2\r\n\r\n{{}}"),
        ))
    };
    assert_eq!(with(""), 401);
    assert_eq!(with("Authorization: Bearer wrong\r\n"), 401);
    assert_eq!(with(&format!("Authorization: Bearer {}\r\n", &token[..47])), 401);
    assert_eq!(with(&format!("Authorization: Bearer {token}0\r\n")), 401);
    assert_eq!(with(&format!("Authorization: Bearer {token}\r\nAuthorization: Bearer {token}\r\n")), 400);
    let list = ask(&server, "", r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#);
    assert!(status(&list) == 200 && list.contains("made_up") && list.contains("Content-Type: application/json\r\n"));
    assert!(ask(&server, "", &call(2, "made_up")).contains("\"ok\""));
    let none = ask(&server, "", r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#);
    assert!(status(&none) == 202 && !none.contains("Content-Type"));
    assert!(server.reaches().url.starts_with("http://127.0.0.1:") && token.len() == 48);
    assert!(!format!("{server:?}").contains(&token));
    // Not on every address of the machine, which the one it says would answer on too.
    assert!(server.at().ip().is_loopback() && server.at().to_string() == here, "{}", server.at());
    let begun = ask(&server, "", r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#);
    assert!(begun.contains(r#""version":"9.9.9""#) && begun.contains("for this piece of work only."));
    assert!(!begun.contains("Mcp-Session-Id"));
}

/// `theMcpServerRefusesAPageWhoseOriginOnlyContainsLoopback`, and a page led here by a name of its own.
#[test]
fn the_mcp_server_refuses_a_page_whose_origin_only_contains_loopback() {
    let server = server(|c| Ok(said(c, "ok")));
    let origin = |origin: &str| status(&ask(&server, &format!("Origin: {origin}\r\n"), PING));
    assert_eq!(status(&ask(&server, "", PING)), 200);
    assert_eq!(origin("http://127.0.0.1:5173"), 200);
    for page in ["http://127.0.0.1.evil.example", "http://localhost.attacker", "null"] {
        assert_eq!(origin(page), 403, "{page}");
    }
    assert_eq!(origin("http://127.0.0.1:1\r\nOrigin: https://made-up.example"), 400);

    let (here, token) = (at(&server), &server.reaches().token);
    let asks = |line: &str, host: &str| {
        raw(&here, &format!("{line} HTTP/1.1\r\n{host}Authorization: Bearer {token}\r\nContent-Length: 0\r\n\r\n"))
    };
    let port = here.split_once(':').expect("a port").1;
    for host in ["", "Host: made-up.example\r\n", &format!("Host: made-up.example:{port}\r\n"), "Host: 127.0.0.1\r\n"] {
        assert_eq!(status(&asks("DELETE /mcp", host)), 403, "{host}");
    }
    let ours = format!("Host: localhost:{port}\r\n");
    assert_eq!(status(&asks("DELETE /mcp", &ours)), 200);
    let get = asks("GET /mcp", &ours);
    assert!(status(&get) == 405 && get.contains("Allow: POST\r\n"));
    assert_eq!(status(&asks("POST /mcpx", &ours)), 404);
    assert_eq!(status(&asks("POST /mcp", &ours)), 400, "not JSON");
}

/// A tool that waits for the person: others are answered meanwhile, the same tool too.
#[test]
fn a_tool_that_waits_holds_up_nobody() {
    let (go, goes): (Sender<()>, Receiver<()>) = channel();
    let (goes, runs) = (Mutex::new(goes), Arc::new(AtomicUsize::new(0)));
    let counted = Arc::clone(&runs);
    let server = Arc::new(server(move |c| {
        counted.fetch_add(1, Ordering::SeqCst);
        if c.name == "made_up" {
            let _ = goes.lock().expect("one waits").recv_timeout(SOON);
        }
        Ok(said(c, &format!("done {}", c.name)))
    }));
    let waits = {
        let server = Arc::clone(&server);
        std::thread::spawn(move || ask(&server, "", &call(7, "made_up")))
    };
    eventually("it waits", || runs.load(Ordering::SeqCst) == 1);
    assert_eq!(status(&ask(&server, "", PING)), 200);
    assert!(ask(&server, "", &call(8, "other")).contains("done other"));
    go.send(()).expect("go on");
    let said = waits.join().expect("answered");
    assert!(said.contains("done made_up") && said.contains(r#""id":7"#));
    // A batch runs its calls in their order.
    go.send(()).expect("go on");
    let both = ask(&server, "", &format!("[{},{}]", call(1, "other"), call(2, "made_up")));
    assert!(both.find("done other").expect("one") < both.find("done made_up").expect("the other"));
}

#[test]
fn a_tool_that_breaks_is_said_and_the_next_is_answered() {
    let server = server(|c| {
        assert!(c.name != "other", "a tool's own fault");
        Err(Thrown { message: None, kind: "IOException".into() })
    });
    assert_eq!(status(&ask(&server, "", &call(1, "made_up"))), 500);
    assert_eq!(status(&ask(&server, "", &call(1, "other"))), 500);
    assert_eq!(status(&ask(&server, "", PING)), 200);
}

/// Stopped, it is gone at once: whoever waits is let go of, and the rest of a batch is never begun.
#[test]
fn a_server_ends_with_its_run() {
    quick(Duration::from_secs(1), || {
        let (go, goes): (Sender<()>, Receiver<()>) = channel();
        let (goes, runs) = (Mutex::new(goes), Arc::new(AtomicUsize::new(0)));
        let counted = Arc::clone(&runs);
        let server = server(move |c| {
            counted.fetch_add(1, Ordering::SeqCst);
            let _ = goes.lock().expect("one waits").recv_timeout(SOON);
            Ok(said(c, "done"))
        });
        let (here, token) = (at(&server), server.reaches().token.clone());
        let batch = format!("[{},{}]", call(1, "made_up"), call(2, "other"));
        let words = format!(
            "POST /mcp HTTP/1.1\r\nHost: {here}\r\nAuthorization: Bearer {token}\r\nContent-Length: {}\r\n\r\n{batch}",
            batch.len()
        );
        let waits = {
            let (here, words) = (here.clone(), words.clone());
            std::thread::spawn(move || (raw(&here, &words), Instant::now()))
        };
        eventually("it waits", || runs.load(Ordering::SeqCst) == 1);
        let stopped = Instant::now();
        // Stopped, though it is still held.
        server.stop();
        let (said, let_go) = waits.join().expect("let go of");
        assert!(said.is_empty());
        go.send(()).expect("go on");
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(runs.load(Ordering::SeqCst), 1);
        assert!(raw(&here, &words).is_empty());
        let_go.duration_since(stopped)
    });
}

/// Two at once are apart: neither's token opens the other, and each has its own tools.
#[test]
fn each_run_has_a_server_and_a_token_of_its_own() {
    let one = mcp_desk::own("1", vec![tool("made_up")], runners(|c| Ok(said(c, "one")))).expect("one");
    let two = mcp_desk::own("1", vec![tool("other")], runners(|c| Ok(said(c, "two")))).expect("two");
    assert!(one.reaches().url != two.reaches().url && one.reaches().token != two.reaches().token);
    let here = at(&two);
    let crossed =
        format!("POST /mcp HTTP/1.1\r\nHost: {here}\r\nAuthorization: Bearer {}\r\n\r\n", one.reaches().token);
    assert_eq!(status(&raw(&here, &crossed)), 401);
    assert!(ask(&one, "", &call(1, "other")).contains("No tool named other"));
    assert!(ask(&two, "", &call(1, "other")).contains("\"two\""));
}

/// One that keeps sessions, whose list of tools changes under one of them: its next answer is events, the notice first.
#[test]
fn a_session_hears_that_its_tools_changed() {
    let many = Arc::new(AtomicUsize::new(1));
    let counted = Arc::clone(&many);
    let tools = move || (0..counted.load(Ordering::SeqCst)).map(|n| tool(&format!("t{n}"))).collect();
    let words = ServerWords { sessions: true, ..ServerWords::default() };
    let server = mcp_desk::start(words, Box::new(tools), runners(|c| Ok(said(c, "ok")))).expect("a server");
    let begun = ask(&server, "", r#"{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}"#);
    let id = begun.split("Mcp-Session-Id: ").nth(1).and_then(|s| s.split("\r\n").next()).expect("its session");
    let session = format!("mcp-session-id: {id}\r\n");
    assert!(ask(&server, &session, PING).contains("Content-Type: application/json\r\n"));
    many.store(2, Ordering::SeqCst);
    let told = ask(&server, &session, PING);
    assert!(told.contains("Content-Type: text/event-stream\r\n") && told.contains("tools/list_changed"));
    // Once it has listed them it knows, until it is let go of and what was kept of it goes.
    let events = |said: &str| said.contains("text/event-stream");
    let _ = ask(&server, &session, r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#);
    assert!(!events(&ask(&server, &session, PING)));
    let (here, token) = (at(&server), &server.reaches().token);
    let gone = format!("DELETE /mcp HTTP/1.1\r\nHost: {here}\r\nAuthorization: Bearer {token}\r\n{session}\r\n");
    assert_eq!(status(&raw(&here, &gone)), 200);
    assert!(events(&ask(&server, &session, PING)));
}

fn request() -> TurnRequest {
    let words = Part::Text(Text { text: "Read the field".to_string() });
    TurnRequest::new("system words", vec![ChatTurn::new(Role::User, vec![words], 0)], Vec::new())
}

/// The whole way round, as either app goes it: started by the app, it finds the server by what it was told, calls a tool and
/// ends with an answer.
#[test]
fn a_command_line_app_calls_the_apps_tools() {
    let done = r#"out {"type":"result","subtype":"success","result":"ok"}"#;
    let codex = r#"out {"type":"turn.completed","usage":{}}"#;
    for (which, name, end) in [(CliApp::Claude, "claude", done), (CliApp::Codex, "codex", codex)] {
        let server = server(|c| Ok(said(c, "from the app")));
        let app = StandIn::named(name, &format!("all heard\ntool answer\n{end}"));
        let program = app.program.display().to_string();
        let folders = (&*app.at("cli-run"), &*app.at("ai"));
        let mut backend =
            CliBackend::new(which, &program, folders, server.reaches().clone(), Stop::new(), Box::new(|| 0));
        let mut last = None;
        let _ = backend.turn(&request(), None, &mut |event| {
            last = Some(event);
            ControlFlow::Continue(())
        });
        assert!(matches!(last, Some(BackendEvent::Finished { .. })), "{last:?}");
        assert!(app.read("answer").contains("from the app"), "{}", app.read("answer"));
    }
}

/// Stopped while the app answers a tool for it: at once, and both are gone.
#[test]
fn a_stop_in_a_tool_is_answered_within_a_second() {
    quick(Duration::from_millis(900), || {
        let (_go, goes): (Sender<()>, Receiver<()>) = channel();
        let (goes, stop, waits) = (Mutex::new(goes), Stop::new(), Arc::new(AtomicUsize::new(0)));
        let began = Arc::clone(&waits);
        let server = server(move |c| {
            began.fetch_add(1, Ordering::SeqCst);
            let _ = goes.lock().expect("one waits").recv_timeout(Duration::from_secs(3));
            Ok(said(c, "too late"))
        });
        let app = StandIn::new("pid pid\nall heard\ntool answer\nrest");
        let program = app.program.display().to_string();
        let folders = (&*app.at("cli-run"), &*app.at("ai"));
        let reaches = server.reaches().clone();
        let mut backend = CliBackend::new(CliApp::Claude, &program, folders, reaches, stop.clone(), Box::new(|| 0));
        let stopping = std::thread::spawn(move || {
            eventually("in the tool", || waits.load(Ordering::SeqCst) == 1);
            stop.stop();
            Instant::now()
        });
        let end = backend.turn(&request(), None, &mut |_| ControlFlow::Continue(()));
        let answered = Instant::now();
        assert_eq!(end, ControlFlow::Break(()));
        let took = answered.saturating_duration_since(stopping.join().expect("stopped"));
        drop(server);
        eventually("gone", || !alive(&app.read("pid")));
        took
    });
}
