//! `WireTest`'s and `ProviderWireTest`'s parts that go over HTTP, transcribed by name, against a server of our own on this
//! device; and a server that answers as none should. No request leaves the device, and every key is made up.
#![allow(clippy::disallowed_types)] // The servers are this test's own.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::ops::ControlFlow;
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::{Duration, Instant};

use neue_ai::open_ai::OpenAiBackend;
use neue_core::ai::agent_loop::{BackendEvent, ModelBackend, TurnRequest};
use neue_core::ai::chat::ChatTurn;
use neue_core::ai::wire::open_ai_chat::OpenAiEndpoint;
use neue_core::ai::wire::unreachable;
use neue_net::live::Stop;

const KEY: &str = "made-up-key";

/// A server that answers each who asks with the next of `answers`, a whole HTTP answer; what each asked comes by the
/// channel. After the last, it says nothing and holds on.
fn server(answers: Vec<String>) -> (String, Receiver<String>) {
    let door = TcpListener::bind("127.0.0.1:0").expect("a port");
    let at = format!("http://{}/v1", door.local_addr().expect("its address"));
    let (told, asked) = channel();
    thread::spawn(move || {
        let mut held = Vec::new();
        for (n, who) in door.incoming().enumerate() {
            let Ok(mut who) = who else { return };
            let _ = told.send(heard(&mut who));
            match answers.get(n) {
                // One that begins so is written and then held open.
                Some(answer) if answer.starts_with("hold:") => {
                    let _ = who.write_all(&answer.as_bytes()[5..]);
                    held.push(who);
                }
                Some(answer) => drop(who.write_all(answer.as_bytes())),
                None => held.push(who),
            }
        }
    });
    (at, asked)
}

fn heard(who: &mut TcpStream) -> String {
    let mut said = Vec::new();
    let mut chunk = [0; 4096];
    loop {
        let text = String::from_utf8_lossy(&said).to_ascii_lowercase();
        if let Some(end) = text.find("\r\n\r\n") {
            let length = text.split("content-length: ").nth(1).and_then(|l| l.split("\r\n").next()?.parse().ok());
            if said.len() >= end + 4 + length.unwrap_or(0) {
                return String::from_utf8_lossy(&said).into_owned();
            }
        }
        match who.read(&mut chunk) {
            Ok(n) if n > 0 => said.extend_from_slice(&chunk[..n]),
            _ => return String::from_utf8_lossy(&said).into_owned(),
        }
    }
}

fn answer(status: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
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
    assert_eq!(failure(&at), ("HTTP 401: Incorrect API key: [your key]".to_string(), true, false));
    assert_eq!(failure(&at), ("HTTP 403: no [your key]".to_string(), true, false));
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
    assert_eq!(failure(&at), ("HTTP 429: slow down".to_string(), false, true));
    assert_eq!(failure(&at), ("HTTP 500".to_string(), false, true));
    assert_eq!(failure(&at), ("HTTP 404: no model".to_string(), false, false));
    assert_eq!(failure(&at), ("HTTP 307".to_string(), false, false));
    let (said, auth, again) = failure(&at);
    assert!(said.starts_with("Could not reach http://127.0.0.1:") && !auth && again, "{said}");
    let (said, auth, again) = failure(&at);
    assert!(said.starts_with("The app could not read 127.0.0.1's answer: ") && !auth && !again, "{said}");
    assert_eq!(failure(&at), ("bad [your key]".to_string(), false, false));
    let gone = TcpListener::bind("127.0.0.1:0").expect("a port").local_addr().expect("its address");
    let (said, _, again) = failure(&format!("http://{gone}/v1"));
    assert!(said.starts_with("Could not connect to 127.0.0.1") && again, "{said}");
    let (said, _, again) = failure("http://example.org/v1");
    assert!(said.starts_with("Plain http only on this machine") && !again, "{said}");
}

#[test]
fn a_stop_ends_the_turn_at_once_with_nothing_said() {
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
    assert!(stopped.join().expect("stopped").elapsed() < Duration::from_millis(500));
    // It is stopped until it is given another run's.
    assert_eq!(events(&mut backend), (Vec::new(), ControlFlow::Break(())));
    let (at, _asked) = server(vec![answer("200 OK", HELLO)]);
    let mut again = self::backend(&at, &stop);
    again.under(Stop::new());
    assert_eq!(events(&mut again).0.len(), 2);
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
    assert_eq!(unreachable::of(&at, &why), "HTTP 401: bad [your key]");
    assert!(!format!("{one:?}").contains(KEY));
}

/// However a server writes a key back, and whichever header it came in, it is not shown.
#[test]
fn a_key_said_back_is_not_shown_however_it_is_written() {
    let bodies = [
        r#"{"error":{"message":"bad made-up\/key+1"}}"#.to_string(),
        r#"{"error":{"message":"bad made-up/key\u002b1"}}"#.to_string(),
        r#"{"error":{"message":"bad other-made-up"}}"#.to_string(),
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
        if n < 3 {
            assert_eq!(message, "HTTP 401: bad [your key]");
        } else {
            assert!(message.contains("xxx") && !message.contains("made") && !message.contains("key+"), "{message}");
        }
    }
}

/// An address that holds a key is said without it.
#[test]
fn a_key_in_the_address_is_not_shown() {
    let half = "HTTP/1.1 200 OK\r\nContent-Length: 900\r\n\r\ndata: {\"choices\":[]}\n".to_string();
    let (at, _asked) = server(vec![half]);
    let (said, _, again) = failure(&format!("{at}?key={KEY}"));
    assert!(said.starts_with("Could not reach http://127.0.0.1:") && said.contains("[your key]") && again, "{said}");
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
