//! `AnthropicAdvisorTest`, transcribed by name, and Anthropic's wire over HTTP against a server of our own on this device;
//! and a server that answers as none should. No request leaves the device, and every key is made up.

use std::ops::ControlFlow;
use std::thread;
use std::time::{Duration, Instant};

use neue_ai::anthropic::AnthropicBackend;
use neue_core::ai::advisor;
use neue_core::ai::agent_loop::{BackendEvent, ModelBackend, TurnRequest};
use neue_core::ai::ai_tools;
use neue_core::ai::chat::{ChatTurn, Opaque, Part, Role, ToolResult, ToolUse, Usage};
use neue_core::ai::providers::prices;
use neue_core::ai::tool_spec::{ToolGroup, ToolSpec};
use neue_core::ai::wire::anthropic;
use neue_core::ai::wire::anthropic_stream::AnthropicStream;
use neue_core::json::{self, Element, Object};
use neue_net::live::Stop;
use quick::quick;
use server::{answer, server};

#[path = "../../neue-sound/tests/common/quick.rs"]
mod quick;
mod server;

const KEY: &str = "made-up/key+1";

// An earlier turn of this wire: a consultation whose advice came back encrypted, then words.
const CONSULTED: &str = r#"[{"type":"server_tool_use","id":"srvtoolu_1","name":"advisor","input":{}},{"type":"advisor_tool_result","tool_use_id":"srvtoolu_1","content":{"type":"advisor_redacted_result","encrypted_content":"ENC-abc"}},{"type":"text","text":"Planned."}]"#;

fn user(words: &str) -> ChatTurn {
    ChatTurn::user(words, None, 0, Vec::new())
}

fn kept(blocks: &str) -> Part {
    Part::Opaque(Opaque { provider: advisor::PROVIDER.to_string(), json: blocks.to_string() })
}

fn request() -> TurnRequest {
    let planned = ChatTurn::new(Role::Assistant, vec![Part::of_text("Planned."), kept(CONSULTED)], 0);
    let tools = ["one", "two", "three"].map(|name| ToolSpec::new(name, "A tool.", Object::default(), ToolGroup::App));
    let mut request =
        TurnRequest::new("system", vec![user("Plan my side deck"), planned, user("Go on")], tools.to_vec());
    request.model = "claude-sonnet-5-5".to_string();
    request.advisor = Some("claude-opus-5-5".to_string());
    request
}

fn list<'a>(object: &'a Object, key: &str) -> &'a [Element] {
    let Some(Element::Array(items)) = object.get(key) else { panic!("no list under {key}") };
    items
}

fn word<'a>(value: &'a Element, key: &str) -> &'a str {
    value.as_object().and_then(|o| o.get(key)?.content()).expect(key)
}

fn blocks(message: &Element) -> &[Element] {
    list(message.as_object().expect("a message"), "content")
}

/// `theRequestOffersTheAdvisorAndReplaysItsBlocksAsTheyCame`.
#[test]
fn the_request_offers_the_advisor_and_replays_its_blocks_as_they_came() {
    let sent = anthropic::request(&request(), None).expect("a request");
    let tools = list(&sent.body, "tools");
    assert_eq!(tools.len(), 4, "the request's own tools, then the advisor");
    let last = tools.last().expect("the advisor");
    assert_eq!((word(last, "type"), word(last, "model")), (advisor::TYPE, "claude-opus-5-5"));
    assert!(sent.betas.contains(&advisor::BETA));
    let messages = list(&sent.body, "messages");
    assert_eq!(messages.iter().map(|m| word(m, "role")).collect::<Vec<_>>(), ["user", "assistant", "user"]);
    assert_eq!(
        json::to_text(messages[1].as_object().and_then(|m| m.get("content")).expect("its blocks")),
        CONSULTED,
        "encrypted advice goes back untouched"
    );
}

/// `thePlainWireNeverReplaysTheAdvisorsBlocks`.
#[test]
fn the_plain_wire_never_replays_the_advisors_blocks() {
    let turn = ChatTurn::new(Role::Assistant, vec![Part::of_text("Planned."), kept(CONSULTED)], 0);
    let blocks = anthropic::blocks(&turn);
    assert_eq!((blocks.len(), word(&blocks[0], "text")), (1, "Planned."));
}

/// `anAdvisorIterationIsPricedAtTheAdvisorsModel`.
#[test]
fn an_advisor_iteration_is_priced_at_the_advisors_model() {
    let mut stream = AnthropicStream::new("claude-sonnet-5-5", true);
    let said = [
        r#"{"type":"message_start","message":{"model":"m","usage":{"input_tokens":10000,"output_tokens":1}}}"#,
        r#"{"type":"message_delta","delta":{},"usage":{"output_tokens":2000,"iterations":[{"type":"message","input_tokens":10000,"output_tokens":2000},{"type":"advisor_message","model":"claude-opus-5-5","input_tokens":20000,"output_tokens":1000,"cache_read_input_tokens":0,"cache_creation_input_tokens":0}]}}"#,
        r#"{"type":"message_stop"}"#,
    ];
    let mut begun = Vec::new();
    for event in said {
        for line in ["event: message_delta", &format!("data: {event}"), ""] {
            begun.extend(stream.line(line).expect("read").into_iter().map(|told| {
                let BackendEvent::Begun(used) = told else { panic!("{told:?}") };
                (used.input, used.output)
            }));
        }
    }
    // What it has cost so far, as it begins and once more with all it wrote, before its end (LATER 39).
    assert_eq!(begun, [(10_000, 1), (10_000, 2_000)]);
    let told = stream.finish(0);
    let Some(BackendEvent::Finished { usage: Some(used), .. }) = told.last() else { panic!("{told:?}") };
    assert_eq!(used.input, 30_000);
    let cost = |model, input, output| {
        prices::cost(prices::of("anthropic", model).expect("a price"), &Usage { input, output, ..Usage::default() })
    };
    let expected = cost("claude-sonnet-5-5", 10_000, 2_000) + cost("claude-opus-5-5", 20_000, 1_000);
    assert!((used.cost_usd.expect("a cost") - expected).abs() < 1e-9);
}

/// `aPausedAdvisorCallIsCarriedOnTheBetaWireWithTheToolStillOffered`.
#[test]
fn a_paused_advisor_call_is_carried_on_the_beta_wire_with_the_tool_still_offered() {
    let pending = r#"[{"type":"server_tool_use","id":"srvtoolu_9","name":"advisor","input":{}}]"#;
    let mut paused = request();
    paused.history = vec![user("Plan my side deck"), ChatTurn::new(Role::Assistant, vec![kept(pending)], 0)];
    let sent = anthropic::request(&paused, None).expect("a request");
    assert!(sent.url.ends_with("?beta=true"));
    assert_eq!(word(list(&sent.body, "tools").last().expect("the tool"), "type"), advisor::TYPE);
    let last = list(&sent.body, "messages").last().expect("the last");
    assert_eq!((word(last, "role"), word(&blocks(last)[0], "id")), ("assistant", "srvtoolu_9"));
}

fn backend(at: &str, stop: &Stop) -> AnthropicBackend {
    AnthropicBackend::new(KEY, Some(at), stop.clone(), Box::new(|| 7))
}

fn hi() -> TurnRequest {
    TurnRequest::new("sys", vec![user("hi")], Vec::new())
}

/// What it told, but for what it has cost so far.
fn events(backend: &mut AnthropicBackend, request: &TurnRequest) -> (Vec<BackendEvent>, ControlFlow<()>) {
    let (mut out, end) = all(backend, request);
    out.retain(|e| !matches!(e, BackendEvent::Begun(_)));
    (out, end)
}

fn all(backend: &mut AnthropicBackend, request: &TurnRequest) -> (Vec<BackendEvent>, ControlFlow<()>) {
    let mut out = Vec::new();
    let end = backend.turn(request, None, &mut |event| {
        out.push(event);
        ControlFlow::Continue(())
    });
    (out, end)
}

fn events_of(at: &str, request: &TurnRequest) -> (Vec<BackendEvent>, ControlFlow<()>) {
    events(&mut backend(at, &Stop::new()), request)
}

fn failure(at: &str) -> (String, bool, bool) {
    let (all, _) = events(&mut backend(at, &Stop::new()), &hi());
    let Some(BackendEvent::Failed { message, auth, retryable }) = all.last() else { panic!("no failure: {all:?}") };
    assert!(!message.contains("made-up/") && !message.contains("key+1"), "{message}");
    (message.clone(), *auth, *retryable)
}

fn said(events: &[&str]) -> String {
    events.iter().flat_map(|e| ["event: message_delta\ndata: ", e, "\n\n"]).collect()
}

const START: &str =
    r#"{"type":"message_start","message":{"model":"m-served","usage":{"input_tokens":3,"output_tokens":1}}}"#;
const BLOCK: &str = r#"{"type":"content_block_start","index":0,"content_block":{"type":"text","text":""}}"#;
const WORDS: &str = r#"{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Hello"}}"#;
const CLOSE: &str = r#"{"type":"content_block_stop","index":0}"#;
const WHY: &str = r#"{"type":"message_delta","delta":{"stop_reason":"end_turn"},"usage":{"output_tokens":5}}"#;
const STOP: &str = r#"{"type":"message_stop"}"#;

fn hello() -> String {
    answer("200 OK", &said(&[START, BLOCK, WORDS, CLOSE, WHY, STOP]))
}

#[test]
fn an_answer_comes_over_http_and_the_key_goes_in_its_header_alone() {
    let (at, asked) = server(vec![hello(), hello()]);
    let (all, end) = events(&mut backend(&at, &Stop::new()), &hi());
    assert_eq!(end, ControlFlow::Continue(()));
    assert_eq!(all[0], BackendEvent::TextDelta("Hello".to_string()));
    let Some(BackendEvent::Finished { turn: Some(turn), served, usage: Some(usage), .. }) = all.last() else {
        panic!("{all:?}")
    };
    assert_eq!((turn.text().as_str(), served.as_str(), turn.at), ("Hello", "m-served", 7));
    assert_eq!((usage.input, usage.output), (3, 5));
    let plain = asked.recv().expect("asked");
    assert!(plain.starts_with("POST /v1/messages HTTP/1.1\r\n"), "{plain}");
    let low = plain.to_ascii_lowercase();
    for header in [
        "x-api-key: made-up/key+1\r\n",
        "anthropic-version: 2023-06-01\r\n",
        "anthropic-beta: server-side-fallback-2026-07-01\r\n",
        "accept: text/event-stream\r\n",
        "content-type: application/json\r\n",
    ] {
        assert!(low.contains(header), "{header}: {plain}");
    }
    assert_eq!(plain.matches(KEY).count(), 1);
    assert!(plain.contains(r#""stream":true"#) && plain.contains(r#""model":"claude-opus-5-5""#));

    assert_eq!(events(&mut backend(&at, &Stop::new()), &request()).0.len(), 2);
    let advised = asked.recv().expect("asked");
    assert!(advised.starts_with("POST /v1/messages?beta=true HTTP/1.1\r\n"), "{advised}");
    let low = advised.to_ascii_lowercase();
    let betas: Vec<&str> = low.lines().filter_map(|l| l.strip_prefix("anthropic-beta: ")).collect();
    assert_eq!(betas, ["advisor-tool-2026-03-01", "server-side-fallback-2026-07-01"]);
}

const LATER: &str = "The provider cannot answer just now: try again in a few minutes.";

#[test]
fn a_failure_says_what_it_is_and_never_the_key() {
    let wrong = r#"{"type":"error","error":{"message":"bad made-up\/key\u002b1"}}"#;
    let half = format!("HTTP/1.1 200 OK\r\nContent-Length: 9000\r\n\r\n{}", said(&[START, BLOCK, WORDS]));
    let odd = r#"{"type":"made-up/key+1"}"#;
    let broke = format!("event: error\ndata: {wrong}\n\n");
    let away = "HTTP/1.1 307 Temporary Redirect\r\nLocation: http://127.0.0.1:9/\r\nContent-Length: 0\r\n\r\n";
    let (at, asked) = server(vec![
        answer("401 Unauthorized", wrong),
        answer("403 Forbidden", "no made-up%2Fkey%2B1"),
        answer("429 Too Many Requests", wrong),
        answer("529 Overloaded", ""),
        half,
        answer("200 OK", &said(&[START, BLOCK, WORDS])),
        answer("200 OK", &said(&[START, odd, STOP])),
        answer("200 OK", &broke),
        away.to_string(),
    ]);
    let refused = "bad [a key, withheld]";
    assert_eq!(failure(&at), (format!("Anthropic did not accept the key (401): {refused}"), true, false));
    assert_eq!(
        failure(&at),
        ("The key cannot use claude-opus-5-5 (403): no [a key, withheld]".to_string(), true, false)
    );
    let slow = "Anthropic is rate-limiting this key; try again in a moment.";
    assert_eq!(failure(&at), (slow.to_string(), false, true));
    assert_eq!(failure(&at), (format!("Anthropic answered 529. {LATER}"), false, true));
    let early = "The connection broke off before the answer was whole. Say \u{201c}go on\u{201d} for the rest.";
    assert_eq!(failure(&at), (early.to_string(), false, true), "the line lost in the middle of its words");
    assert_eq!(failure(&at), (early.to_string(), false, true));
    let unknown = "The app could not read Anthropic's answer: Unknown RawMessageStreamEvent: {type=[a key, withheld]}";
    assert_eq!(failure(&at), (unknown.to_string(), false, false));
    assert_eq!(failure(&at), (format!("Anthropic answered 200: {refused}"), false, false), "of no kind we know");
    assert_eq!(failure(&at), ("Anthropic answered 307".to_string(), false, false));
    assert_eq!(asked.try_iter().count(), 9, "each was asked once, and nobody was sent elsewhere");
}

/// An error in the middle of an answer is what it says it is, as the same one is at the start (B631).
#[test]
fn an_error_in_the_middle_is_what_it_says_it_is() {
    for (kind, begins, auth, again) in [
        ("overloaded_error", "Anthropic answered 529: Made-up. The", false, true),
        ("api_error", "Anthropic answered 500: Made-up. The", false, true),
        ("rate_limit_error", "Anthropic is rate-limiting this key;", false, true),
        ("authentication_error", "Anthropic did not accept the key (401): Made-up.", true, false),
        ("invalid_request_error", "Anthropic answered 400: Made-up.", false, false),
    ] {
        let error = format!(r#"{{"type":"error","error":{{"type":"{kind}","message":"Made-up."}}}}"#);
        let body = format!("{}event: error\ndata: {error}\n\n", said(&[START, BLOCK, WORDS]));
        let (at, _asked) = server(vec![answer("200 OK", &body)]);
        let (message, about_key, retryable) = failure(&at);
        assert!(message.starts_with(begins), "{message}");
        assert_eq!((about_key, retryable), (auth, again), "{kind}");
    }
}

/// An answer another model took over is read whole on either wire: no call of the one that declined is run, no thought of
/// its sent back, and the mark keeps its place (B632).
#[test]
fn an_answer_another_model_took_over_is_read() {
    let block = |n: usize, block: &str| -> [String; 2] {
        [
            format!(r#"{{"type":"content_block_start","index":{n},"content_block":{block}}}"#),
            format!(r#"{{"type":"content_block_stop","index":{n}}}"#),
        ]
    };
    let call = |id: &str| format!(r#"{{"type":"tool_use","id":"{id}","name":"t","input":{{}}}}"#);
    let search = |id: &str| format!(r#"{{"type":"server_tool_use","id":"{id}","name":"web_search","input":{{}}}}"#);
    let mark = |to: &str| format!(r#"{{"type":"fallback","from":{{"model":"m-asked"}},"to":{{"model":"{to}"}}}}"#);
    let of = [
        r#"{"type":"thinking","thinking":"Hm.","signature":"S1"}"#.to_string(),
        r#"{"type":"text","text":"First words."}"#.to_string(),
        search("st_1"),
        r#"{"type":"web_search_tool_result","tool_use_id":"st_1","content":[]}"#.to_string(),
        search("st_2"),
        call("tu_1"),
        call("mcp_1").replace("tool_use", "mcp_tool_result_made_up"),
        r#"{"type":"web_search_tool_result","tool_use_id":"st_9","content":[]}"#.to_string(),
        mark("m-second"),
        r#"{"type":"redacted_thinking","data":"D"}"#.to_string(),
        mark("m-third"),
        r#"{"type":"thinking","thinking":"So.","signature":"S2"}"#.to_string(),
        r#"{"type":"text","text":"The rest."}"#.to_string(),
        r#"{"type":"made_up","text":"Of no known name."}"#.to_string(),
        call("tu_2"),
    ];
    let mut events = vec![START.to_string()];
    for (n, one) in of.iter().enumerate() {
        let [begins, ends] = block(n, one);
        events.push(begins);
        if one.contains("tool_use\"") {
            let input = r#"{"type":"input_json_delta","partial_json":""}"#;
            events.push(format!(r#"{{"type":"content_block_delta","index":{n},"delta":{input}}}"#));
        }
        events.push(ends);
    }
    events.extend([WHY.replace("end_turn", "tool_use"), STOP.to_string()]);
    let body = said(&events.iter().map(String::as_str).collect::<Vec<_>>());
    for request in [hi(), request()] {
        let (at, _asked) = server(vec![answer("200 OK", &body)]);
        let (all, _) = events_of(&at, &request);
        let Some(BackendEvent::Finished { turn: Some(turn), served, .. }) = all.last() else { panic!("{all:?}") };
        assert_eq!((turn.text().as_str(), served.as_str()), ("First words.\n\nThe rest.", "m-third"));
        assert_eq!(turn.tool_uses().iter().map(|u| u.id.as_str()).collect::<Vec<_>>(), ["tu_2"]);
        let Some(Part::Opaque(kept)) = turn.parts.last() else { panic!("{turn:?}") };
        let Ok(Element::Array(blocks)) = json::parse_strict(&kept.json) else { panic!("{}", kept.json) };
        // Sent again to a model that is asked for no other, the mark is flagged all the same.
        let mut next = request.clone();
        next.model = "made-up".to_string();
        next.history.push(turn.clone());
        let sent = anthropic::request(&next, None).expect("a request");
        assert!(sent.betas.contains(&"server-side-fallback-2026-07-01"), "{:?}", sent.betas);
        assert!(!json::to_text(&Element::Object(sent.body)).contains("fallbacks"));
        let kinds: Vec<&str> = blocks.iter().map(|b| word(b, "type")).collect();
        let wanted = [
            "text",
            "server_tool_use",
            "web_search_tool_result",
            "fallback",
            "fallback",
            "thinking",
            "text",
            "tool_use",
        ];
        assert_eq!(kinds, wanted);
        assert!(
            !kept.json.contains("st_2")
                && !kept.json.contains("st_9")
                && !kept.json.contains("tu_1")
                && !kept.json.contains("S1")
        );
    }
}

/// A takeover that does not say who took over: the answer stands, by the model it began with.
#[test]
fn a_takeover_that_names_nobody_is_read() {
    let begins = r#"{"type":"content_block_start","index":1,"content_block":{"type":"fallback"}}"#;
    let ends = r#"{"type":"content_block_stop","index":1}"#;
    let body = said(&[START, BLOCK, WORDS, CLOSE, begins, ends, WHY, STOP]);
    let (at, _asked) = server(vec![answer("200 OK", &body)]);
    let (all, _) = events_of(&at, &hi());
    let Some(BackendEvent::Finished { turn: Some(turn), served, .. }) = all.last() else { panic!("{all:?}") };
    assert_eq!((turn.text().as_str(), served.as_str()), ("Hello", "m-served"));
}

#[test]
fn nobody_there_and_nowhere_to_ask() {
    let (said, _, again) = failure("http://127.0.0.1:1");
    assert_eq!(
        (said.as_str(), again),
        ("Could not connect to 127.0.0.1: the network did not answer. Check the connection and try again.", true)
    );
    let (said, _, again) = failure("http://example.org");
    assert!(said.starts_with("Plain http only on this machine") && !again, "{said}");
    let mut request = hi();
    request.model = "claude-wren-99999999999".to_string();
    let (all, _) = events(&mut backend("http://127.0.0.1:1", &Stop::new()), &request);
    let [BackendEvent::Failed { message, .. }] = &all[..] else { panic!("{all:?}") };
    assert_eq!(message, "The app could not read the model's name: claude-wren-99999999999");
}

#[test]
fn a_stop_ends_it_at_once_before_a_word_and_in_the_middle() {
    let begun = format!("hold:HTTP/1.1 200 OK\r\nContent-Length: 9000\r\n\r\n{}", said(&[START, BLOCK, WORDS]));
    let refused = "hold:HTTP/1.1 500 Oh\r\nContent-Length: 900\r\n\r\nsome".to_string();
    for (held, words) in [(None, 0), (Some(begun), 1), (Some(refused), 0)] {
        quick(Duration::from_millis(500), || {
            let (at, asked) = server(held.clone().into_iter().collect());
            let stop = Stop::new();
            let by = stop.clone();
            let stopped = thread::spawn(move || {
                asked.recv().expect("asked");
                thread::sleep(Duration::from_millis(100));
                by.stop();
                Instant::now()
            });
            let mut backend = backend(&at, &stop);
            // What it has cost is told as it begins, before its first word and before any stop.
            let (mut all, end) = all(&mut backend, &hi());
            if words == 1 {
                assert!(matches!(all.remove(0), BackendEvent::Begun(told) if told.input > 0));
            }
            assert_eq!((all.len(), end), (words, ControlFlow::Break(())), "{all:?}");
            let took = stopped.join().expect("stopped").elapsed();
            assert_eq!(events(&mut backend, &hi()), (Vec::new(), ControlFlow::Break(())), "it stays stopped");
            assert_eq!(backend.models().map_err(|why| why.message), Err("Stopped.".to_string()));
            let (at, _asked) = server(vec![hello()]);
            let mut again = self::backend(&at, &stop);
            again.under(Stop::new());
            assert_eq!(events(&mut again, &hi()).0.len(), 2);
            took
        });
    }
}

#[test]
fn whoever_takes_the_words_may_end_it() {
    let seen_by = r#"{"type":"content_block_start","index":0,"content_block":{"type":"server_tool_use","name":"web_search","input":{}}}"#;
    let input = r#"{"type":"content_block_delta","index":0,"delta":{"type":"input_json_delta","partial_json":"{}"}}"#;
    let (at, _asked) = server(vec![hello(), answer("200 OK", &said(&[START, seen_by, input, CLOSE, WHY, STOP]))]);
    for _ in 0..2 {
        let mut seen = 0;
        let end = backend(&at, &Stop::new()).turn(&hi(), None, &mut |_| {
            seen += 1;
            ControlFlow::Break(())
        });
        assert_eq!((seen, end), (1, ControlFlow::Break(())));
    }
}

#[test]
fn the_models_are_listed_a_page_at_a_time() {
    let page = |id: &str, more: bool| {
        answer("200 OK", &format!(r#"{{"data":[{{"id":"{id}"}}],"has_more":{more},"last_id":"{id}"}}"#))
    };
    let (at, asked) = server(vec![page("made a", true), page("made-b", false), answer("401 Unauthorized", KEY)]);
    let one = backend(&format!("{at}/"), &Stop::new());
    assert_eq!(one.models(), Ok(vec!["made a".to_string(), "made-b".to_string()]));
    let first = asked.recv().expect("asked");
    assert!(first.starts_with("GET /v1/models HTTP/1.1\r\n") && first.contains(KEY), "{first}");
    let second = asked.recv().expect("asked");
    assert!(second.starts_with("GET /v1/models?after_id=made+a HTTP/1.1\r\n"), "{second}");
    let why = one.models().expect_err("refused");
    assert_eq!((why.status, &*why.message), (Some(401), "HTTP 401: \"[a key, withheld]\""));
    assert!(!format!("{one:?}").contains("key+1"));
    // One that always says there is another is not asked for ever.
    let (at, _asked) = server(vec![page("made-a", true); 60]);
    assert_eq!(backend(&at, &Stop::new()).models().map(|all| all.len()), Ok(50));
}

/// `everyToolBecomesAnAnthropicToolAndAReplyIsReplayedExactly`.
#[test]
fn every_tool_becomes_an_anthropic_tool_and_a_reply_is_replayed_exactly() {
    let kept = r#"[{"signature":"sig-123","thinking":"hm","type":"thinking"},{"text":"Done.","type":"text"}]"#;
    let replied = |parts: Vec<Part>| ChatTurn::new(Role::Assistant, parts, 0);
    let used = ToolUse {
        id: "toolu_1".to_string(),
        name: "app_state".to_string(),
        input: Object::default(),
        extra: None,
        extra_from: String::new(),
    };
    let result = Part::ToolResult(ToolResult::new("toolu_1", "app_state", "{}"));
    let opaque = Part::Opaque(Opaque { provider: "anthropic".to_string(), json: kept.to_string() });
    let history = vec![
        ChatTurn::user("hi", Some("Page: Builder"), 0, Vec::new()),
        replied(vec![Part::of_text("Looking."), Part::ToolUse(used)]),
        ChatTurn::new(Role::User, vec![result], 0),
        replied(vec![Part::of_text("Done."), opaque]),
    ];
    let mut request = TurnRequest::new("system", history, ai_tools::all().to_vec());
    request.model = "claude-opus-5-5".to_string();
    request.effort = "medium".to_string();
    let body = anthropic::request(&request, None).expect("a request").body;
    let list = |key: &str| match body.get(key) {
        Some(Element::Array(items)) => items.clone(),
        other => panic!("{key}: {other:?}"),
    };
    assert_eq!(list("tools").len(), ai_tools::all().len());
    let messages = list("messages");
    assert_eq!(messages.len(), 4);
    let replayed = json::to_text(messages[3].as_object().and_then(|m| m.get("content")).expect("its blocks"));
    assert_eq!(replayed, kept, "thinking and its seal come back as they went out");
}
