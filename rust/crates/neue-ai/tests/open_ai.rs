//! `WireTest`'s and `ProviderWireTest`'s parts that go over HTTP, transcribed by name, against a server of our own on this
//! device; and a server that answers as none should. No request leaves the device, and every key is made up.
#![allow(clippy::disallowed_types)] // The ports are this test's own.

use std::ops::ControlFlow;
use std::sync::mpsc::Receiver;
use std::thread;
use std::time::{Duration, Instant};

use neue_ai::open_ai::OpenAiBackend;
use neue_core::ai::agent_loop::{BackendEvent, ModelBackend, TurnRequest};
use neue_core::ai::chat::{ChatTurn, StopReason};
use neue_core::ai::wire::open_ai_chat::OpenAiEndpoint;
use neue_core::ai::wire::unreachable;
use neue_net::live::Stop;
use quick::quick;
use server::answer;

#[path = "../../neue-sound/tests/common/quick.rs"]
mod quick;
mod server;

const KEY: &str = "made-up-key";

/// [`server::server`] under `/v1`, where these are asked.
fn server(answers: Vec<String>) -> (String, Receiver<String>) {
    let (at, asked) = server::server(answers);
    (format!("{at}/v1"), asked)
}

fn backend(at: &str, stop: &Stop) -> OpenAiBackend {
    let mut endpoint = OpenAiEndpoint::new(at);
    endpoint.api_key = Some(KEY.to_string());
    endpoint.headers = vec![("X-Title".to_string(), "Neue".to_string())];
    OpenAiBackend::new(endpoint, stop.clone(), Box::new(|| 7))
}

fn hi() -> TurnRequest {
    let mut request = TurnRequest::new("sys", vec![ChatTurn::user("hi", None, 0, Vec::new())], Vec::new());
    request.model = "m".to_string();
    request
}

fn events(backend: &mut OpenAiBackend) -> (Vec<BackendEvent>, ControlFlow<()>) {
    let mut out = Vec::new();
    let end = backend.turn(&hi(), None, &mut |event| {
        out.push(event);
        ControlFlow::Continue(())
    });
    (out, end)
}

/// The one event of a request that failed: its words, whether the key is at fault, whether it is worth another try.
fn failure(at: &str) -> (String, bool, bool) {
    let (all, _) = events(&mut backend(at, &Stop::new()));
    let Some(BackendEvent::Failed { message, auth, retryable }) = all.last() else { panic!("no failure: {all:?}") };
    assert!(!message.contains(KEY), "{message}");
    (message.clone(), *auth, *retryable)
}

const HELLO: &str = "data: {\"model\":\"m-served\",\"choices\":[{\"delta\":{\"content\":\"Hello\"}}]}\n\ndata: {\"choices\":[{\"finish_reason\":\"stop\",\"delta\":{}}]}\n\ndata: [DONE]\n\n";

/// `theBackendStreamsOverHttp`.
#[test]
fn the_backend_streams_over_http() {
    let (at, asked) = server(vec![answer("200 OK", HELLO)]);
    let (all, end) = events(&mut backend(&format!("{at}/"), &Stop::new()));
    assert_eq!(end, ControlFlow::Continue(()));
    assert_eq!(all[0], BackendEvent::TextDelta("Hello".to_string()));
    let Some(BackendEvent::Finished { turn: Some(turn), served, .. }) = all.last() else { panic!("{all:?}") };
    assert_eq!((turn.text().as_str(), served.as_str(), turn.at), ("Hello", "m-served", 7));
    let asked = asked.recv().expect("asked");
    let low = asked.to_ascii_lowercase();
    assert!(asked.starts_with("POST /v1/chat/completions HTTP/1.1\r\n"), "{asked}");
    for header in [
        "authorization: bearer made-up-key\r\n",
        "x-title: neue\r\n",
        "accept: text/event-stream\r\n",
        "content-type: application/json\r\n",
    ] {
        assert!(low.contains(header), "{header}");
    }
    assert!(asked.contains("\"model\":\"m\"") && asked.contains("\"stream\":true"));
}

/// `aRejectedKeyIsAnAuthFailure`, and what a server says back of it.
#[test]
fn a_rejected_key_is_an_auth_failure_and_is_not_shown() {
    let echoed = format!("{{\"error\":{{\"message\":\"Incorrect API key: {KEY}\"}}}}");
    let (at, _asked) = server(vec![answer("401 Unauthorized", &echoed), answer("403 Forbidden", &format!("no {KEY}"))]);
    assert_eq!(failure(&at), ("HTTP 401: Incorrect API key: [a key, withheld]".to_string(), true, false));
    assert_eq!(failure(&at), ("HTTP 403: no [a key, withheld]".to_string(), true, false));
}

#[test]
fn an_answer_that_fails_says_whether_another_try_is_worth_it() {
    let away =
        "HTTP/1.1 307 Temporary Redirect\r\nLocation: http://127.0.0.1:9/\r\nContent-Length: 0\r\n\r\n".to_string();
    let half = "HTTP/1.1 200 OK\r\nContent-Length: 900\r\n\r\ndata: {\"choices\":[]}\n".to_string();
    let odd = answer("200 OK", "data: {\"usage\":{\"prompt_tokens\":[1]},\"choices\":[]}\n\n");
    let (at, _asked) = server(vec![
        answer("429 Too Many Requests", "{\"error\":\"slow down\"}"),
        answer("500 Internal Server Error", ""),
        answer("404 Not Found", "{\"message\":\"no model\"}"),
        away,
        half,
        odd,
        answer("200 OK", &format!("data: {{\"error\":{{\"message\":\"bad {KEY}\"}}}}\n\n")),
    ]);
    let (said, auth, again) = failure(&at);
    assert!(said.starts_with("HTTP 429: slow down. The provider is busy") && !auth && again, "{said}");
    assert_eq!(
        failure(&at),
        ("HTTP 500. The provider cannot answer just now: try again in a few minutes.".to_string(), false, true)
    );
    assert_eq!(failure(&at), ("HTTP 404: no model".to_string(), false, false));
    assert_eq!(failure(&at), ("HTTP 307".to_string(), false, false));
    let (said, auth, again) = failure(&at);
    assert!(said.starts_with("127.0.0.1 closed the connection") && !auth && again, "{said}");
    let (said, auth, again) = failure(&at);
    assert!(said.starts_with("The app could not read 127.0.0.1's answer: ") && !auth && !again, "{said}");
    assert_eq!(failure(&at), ("bad [a key, withheld]".to_string(), false, false));
    // Not one let go of: another test may be given it meanwhile.
    let gone = "127.0.0.1:1";
    let (said, _, again) = failure(&format!("http://{gone}/v1"));
    assert!(said.starts_with("Could not connect to 127.0.0.1") && again, "{said}");
    let (said, _, again) = failure("http://example.org/v1");
    assert!(said.starts_with("Plain http only on this machine") && !again, "{said}");
}

#[test]
fn a_stop_ends_the_turn_at_once_with_nothing_said() {
    quick(Duration::from_millis(500), || {
        let (at, asked) = server(Vec::new());
        let stop = Stop::new();
        let by = stop.clone();
        let stopped = thread::spawn(move || {
            asked.recv().expect("asked");
            by.stop();
            Instant::now()
        });
        let mut backend = backend(&at, &stop);
        assert_eq!(events(&mut backend), (Vec::new(), ControlFlow::Break(())));
        let took = stopped.join().expect("stopped").elapsed();
        // It is stopped until it is given another run's.
        assert_eq!(events(&mut backend), (Vec::new(), ControlFlow::Break(())));
        let (at, _asked) = server(vec![answer("200 OK", HELLO)]);
        let mut again = self::backend(&at, &stop);
        again.under(Stop::new());
        assert_eq!(events(&mut again).0.len(), 2);
        took
    });
}

#[test]
fn whoever_takes_the_words_may_end_the_turn() {
    let (at, _asked) = server(vec![answer("200 OK", HELLO)]);
    let mut seen = 0;
    let end = backend(&at, &Stop::new()).turn(&hi(), None, &mut |_| {
        seen += 1;
        ControlFlow::Break(())
    });
    assert_eq!((seen, end), (1, ControlFlow::Break(())));
}

#[test]
fn the_models_are_read_live() {
    let list = "{\"object\":\"list\",\n\"data\":[{\"id\":\"m-a\"},{\"id\":\"models/m-b\"}]}";
    let (at, asked) =
        server(vec![answer("200 OK", list), answer("401 Unauthorized", &format!("{{\"error\":\"bad {KEY}\"}}"))]);
    let one = backend(&at, &Stop::new());
    assert_eq!(one.models(), Ok(vec!["m-a".to_string(), "m-b".to_string()]));
    let asked = asked.recv().expect("asked");
    assert!(
        asked.starts_with("GET /v1/models HTTP/1.1\r\n") && asked.to_ascii_lowercase().contains("bearer made-up-key")
    );
    let why = one.models().expect_err("refused");
    let said = unreachable::key_tried(&at, &why);
    assert_eq!(said, "That key did not work: HTTP 401: bad [a key, withheld]");
    // Google refuses with a 400, its error in a list of one.
    let refused = r#"[{"error":{"code":400,"message":"API key not valid."}}]"#;
    let (at, _asked) = server(vec![answer("400 Bad Request", refused)]);
    let why = backend(&at, &Stop::new()).models().expect_err("refused");
    assert_eq!(unreachable::key_tried(&at, &why), "That key did not work: HTTP 400: API key not valid.");
    // Down, and gone: the key was not tried (B1013).
    let (at, _asked) = server(vec![answer("503 Service Unavailable", "{\"error\":\"Overloaded\"}")]);
    let one = backend(&at, &Stop::new());
    let down = |one: &OpenAiBackend| unreachable::key_tried(&at, &one.models().expect_err("down"));
    assert_eq!(
        down(&one),
        "Could not reach 127.0.0.1: HTTP 503: Overloaded. The provider cannot answer just now: try again in a few minutes."
    );
    let gone = "Could not connect to 127.0.0.1: the network did not answer. Check the connection and try again.";
    assert_eq!(down(&backend("http://127.0.0.1:9/v1", &Stop::new())), gone);
    assert!(!format!("{one:?}").contains(KEY));
}

/// However a server writes a key back, and whichever header it came in, it is not shown.
#[test]
fn a_key_said_back_is_not_shown_however_it_is_written() {
    let bodies = [
        r#"{"error":{"message":"bad made-up\/key+1"}}"#.to_string(),
        r#"{"error":{"message":"bad made-up/key\u002b1"}}"#.to_string(),
        r#"{"error":{"message":"bad other-made-up"}}"#.to_string(),
        // So deep in slashes that it is a key only once it was read.
        format!(r#"{{"error":{{"message":"bad made-up{}/key+1"}}}}"#, "\\".repeat(14)),
        // One that does not read is shown as it is, cut short: not in the middle of a key.
        format!("{}made-up\\/key+1", "x".repeat(195)),
    ];
    let (at, _asked) = server(bodies.iter().map(|body| answer("401 Unauthorized", body)).collect());
    let mut endpoint = OpenAiEndpoint::new(&at);
    endpoint.api_key = Some("made-up/key+1".to_string());
    endpoint.headers = vec![("X-Api-Key".to_string(), "other-made-up".to_string())];
    let mut backend = OpenAiBackend::new(endpoint, Stop::new(), Box::new(|| 7));
    for n in 0..bodies.len() {
        let (all, _) = events(&mut backend);
        let Some(BackendEvent::Failed { message, .. }) = all.last() else { panic!("{all:?}") };
        if n < 4 {
            assert_eq!(message, "HTTP 401: bad [a key, withheld]");
        } else {
            assert!(message.contains("xxx") && !message.contains("made") && !message.contains("key+"), "{message}");
        }
    }
}

/// A key of nothing is none, and what a header says that is no key's is said as it came.
#[test]
fn no_key_is_no_header_and_no_secret() {
    let (at, asked) = server(vec![answer("400 Bad Request", r#"{"error":{"message":"No such app: made-up-title"}}"#)]);
    let mut endpoint = OpenAiEndpoint::new(&at);
    endpoint.api_key = Some(" ".to_string());
    endpoint.headers = vec![("X-Title".to_string(), "made-up-title".to_string())];
    let (all, _) = events(&mut OpenAiBackend::new(endpoint, Stop::new(), Box::new(|| 7)));
    let Some(BackendEvent::Failed { message, .. }) = all.last() else { panic!("{all:?}") };
    assert_eq!(message, "HTTP 400: No such app: made-up-title");
    assert!(!asked.recv().expect("asked").to_ascii_lowercase().contains("authorization"));
}

/// A server that gives no reason but says that it is done has answered whole.
#[test]
fn words_and_the_last_word_are_a_whole_answer() {
    let words = "data: {\"choices\":[{\"delta\":{\"content\":\"Hello\"}}]}\n\ndata: [DONE]\n\n";
    let (at, _asked) = server(vec![answer("200 OK", words)]);
    let (all, _) = events(&mut backend(&at, &Stop::new()));
    let Some(BackendEvent::Finished { stop, turn: Some(turn), .. }) = all.last() else { panic!("{all:?}") };
    assert_eq!((*stop, turn.text().as_str()), (StopReason::End, "Hello"));
}

/// An address that holds a key is said without it.
#[test]
fn a_key_in_the_address_is_not_shown() {
    let half = "HTTP/1.1 200 OK\r\nContent-Length: 900\r\n\r\ndata: {\"choices\":[]}\n".to_string();
    let (at, _asked) = server(vec![half]);
    let (said, _, again) = failure(&format!("{at}?key={KEY}"));
    // Only the host is named: neither the key nor the place it stood in.
    assert!(said.starts_with("127.0.0.1 closed the connection") && !said.contains("key") && again, "{said}");
    assert!(!said.contains(KEY), "{said}");
}

#[test]
fn a_stop_while_an_errors_words_are_read_says_nothing() {
    let (at, asked) = server(vec!["hold:HTTP/1.1 500 Oh\r\nContent-Length: 900\r\n\r\nsome".to_string()]);
    let stop = Stop::new();
    let by = stop.clone();
    thread::spawn(move || {
        asked.recv().expect("asked");
        thread::sleep(Duration::from_millis(100));
        by.stop();
    });
    assert_eq!(events(&mut backend(&at, &stop)), (Vec::new(), ControlFlow::Break(())));
}

/// A server that holds the line open after its last word has said all it has to say (B423).
#[test]
fn the_word_that_ends_it_ends_it() {
    let held = format!("hold:HTTP/1.1 200 OK\r\nContent-Length: 9000\r\n\r\n{HELLO}");
    for held in [held.clone(), held.replace("data: [DONE]", "data:[DONE] ")] {
        quick(Duration::from_secs(5), || {
            let (at, _asked) = server(vec![held.clone()]);
            let began = Instant::now();
            let (all, _) = events(&mut backend(&at, &Stop::new()));
            let took = began.elapsed();
            assert!(matches!(all.last(), Some(BackendEvent::Finished { .. })), "{all:?}");
            took
        });
    }
}

/// A call that came with no id is given one that no other day's is (B425).
#[test]
fn a_call_with_no_id_is_given_one_of_its_own() {
    let calls = "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"name\":\"t\",\"arguments\":\"{}\"}},{\"index\":1,\"function\":{\"name\":\"t\",\"arguments\":\"{}\"}}]},\"finish_reason\":\"tool_calls\"}]}\n\ndata: [DONE]\n\n";
    let (at, _asked) = server(vec![answer("200 OK", calls)]);
    let (all, _) = events(&mut backend(&at, &Stop::new()));
    let Some(BackendEvent::Finished { turn: Some(turn), .. }) = all.last() else { panic!("{all:?}") };
    let ids: Vec<&str> = turn.tool_uses().iter().map(|u| u.id.as_str()).collect();
    assert!(ids.len() == 2 && ids[0] != ids[1], "{ids:?}");
    assert!(ids.iter().all(|id| id.starts_with("call_") && id.len() > 12), "when the app was opened is in it: {ids:?}");
}

/// B407: a server that says `"error": null` beside each piece had its whole answer thrown away.
#[test]
fn an_error_that_is_null_is_none() {
    let (at, _asked) = server(vec![answer("200 OK", &HELLO.replace("{\"choices\"", "{\"error\":null,\"choices\""))]);
    let (all, _) = events(&mut backend(&at, &Stop::new()));
    let Some(BackendEvent::Finished { turn: Some(turn), stop, .. }) = all.last() else { panic!("{all:?}") };
    assert_eq!((turn.text().as_str(), *stop), ("Hello", StopReason::End));
}

/// B406: a server that hangs up just after a tool's name has asked for nothing yet.
#[test]
fn a_call_cut_off_after_its_name_is_not_run_with_nothing() {
    let half = "data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"a\",\"function\":{\"name\":\"undo\",\"arguments\":\"\"}}]}}]}\n\n";
    let (at, _asked) = server(vec![answer("200 OK", half)]);
    let (all, _) = events(&mut backend(&at, &Stop::new()));
    let Some(BackendEvent::Finished { turn: Some(turn), .. }) = all.last() else { panic!("{all:?}") };
    assert!(turn.tool_uses().iter().all(|call| !call.input.is_empty()), "{turn:?}");
}
