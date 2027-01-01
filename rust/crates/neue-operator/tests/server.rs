//! `OperatorServerTest`, by name: the server over real HTTP on a port of its own, and what is Rust's own beside it.

mod desk;

use std::sync::Arc;
use std::sync::atomic::Ordering;

use desk::{Came, FakeDesk, SECRET, failed, http, image, jpeg, number_after, parsed, rpc, text};
use neue_core::duel::action::{self, DuelAction};
use neue_core::duel::log::{DuelCodec, DuelGame, DuelHeader, SeatSetup};
use neue_core::json::{Element, Object};
use neue_core::operator::operator_probe;
use neue_core::operator::operator_tools as names;
use neue_core::ydk::deck_exports::base64;
use neue_operator::desk::Desk;
use neue_operator::server::{self, MAX_BODY, MAX_SESSION, MOST_CALLS, Server};
use neue_parity::hurt::{self, Dice};
use skia_safe::{Color, Data, EncodedImageFormat, Image, surfaces};

const SESSION: &str = "Mcp-Session-Id";
const VISITOR: &str = "CF-Connecting-IP";

struct Open {
    desk: Arc<FakeDesk>,
    server: Option<Server>,
    port: u16,
}

impl Open {
    fn new() -> Self {
        let desk = FakeDesk::new();
        let server = server::start(Arc::clone(&desk) as Arc<dyn Desk>, 0).expect("open");
        let port = server.at().port();
        Self { desk, server: Some(server), port }
    }

    fn close(&mut self) {
        self.server = None;
    }

    /// A POST with the token, and whatever headers beside it.
    fn post(&self, body: &str, more: &[(&str, &str)]) -> Came {
        let auth = format!("Bearer {}", self.desk.token());
        self.said(body, Some(&auth), more)
    }

    fn said(&self, body: &str, auth: Option<&str>, more: &[(&str, &str)]) -> Came {
        let mut headers = vec![("Content-Type", "application/json")];
        headers.extend(auth.map(|a| ("Authorization", a)));
        headers.extend_from_slice(more);
        http(self.port, "POST", "/mcp", &headers, body.as_bytes())
    }

    fn ping(&self, more: &[(&str, &str)]) -> u16 {
        self.post(&rpc("ping", "{}"), more).status
    }

    fn wrong(&self, more: &[(&str, &str)]) -> u16 {
        self.said(&rpc("ping", "{}"), Some("Bearer no"), more).status
    }

    fn call(&self, tool: &str, arguments: &str) -> Object {
        let came = self.post(&rpc("tools/call", &format!(r#"{{"name":"{tool}","arguments":{arguments}}}"#)), &[]);
        assert_eq!(came.status, 200, "{}", came.body);
        came.result()
    }
}

fn list<'a>(o: &'a Object, key: &str) -> Vec<&'a Object> {
    let Some(Element::Array(all)) = o.get(key) else { panic!("no list {key}: {o:?}") };
    all.iter().map(|e| if let Element::Object(o) = e { o } else { panic!("no object") }).collect()
}

fn said<'a>(o: &'a Object, key: &str) -> &'a str {
    neue_core::ai::tool_spec::string(o, key).unwrap_or_default()
}

fn inner<'a>(o: &'a Object, key: &str) -> &'a Object {
    if let Some(Element::Object(o)) = o.get(key) { o } else { panic!("no {key}: {o:?}") }
}

#[test]
fn the_token_is_asked() {
    let open = Open::new();
    let refused = open.said(&rpc("ping", "{}"), None, &[]);
    assert_eq!((refused.status, refused.header("WWW-Authenticate")), (401, "Bearer"));
    assert_eq!(open.wrong(&[]), 401);
    assert_eq!(open.ping(&[]), 200);
    // Made anew, the old one is refused from the next request.
    let old = format!("Bearer {}", open.desk.token());
    *open.desk.token.lock().expect("the token") = Some("f".repeat(64));
    assert_eq!(open.said(&rpc("ping", "{}"), Some(&old), &[]).status, 401);
    assert_eq!(open.ping(&[]), 200);
    // With none there is nobody it lets in, not even one who says nothing after Bearer.
    *open.desk.token.lock().expect("the token") = None;
    assert_eq!(open.said(&rpc("ping", "{}"), Some("Bearer "), &[]).status, 401);
}

#[test]
fn a_web_pages_origin_is_refused() {
    let open = Open::new();
    assert_eq!(open.ping(&[("Origin", "https://evil.example")]), 403);
    assert_eq!(open.ping(&[("Origin", "http://localhost:5173")]), 200);
}

#[test]
fn the_tunnel_is_refused_while_the_door_is_shut_and_outside_claudes_range() {
    let open = Open::new();
    let claude = [(VISITOR, "160.79.104.20")];
    let other = [(VISITOR, "203.0.113.9")];
    assert_eq!(open.ping(&claude), 403, "door off, even with the token");
    open.desk.change(|p| p.door = true);
    assert_eq!(open.ping(&other), 403, "outside the range");
    for _ in 0..6 {
        assert_eq!(open.wrong(&other), 403);
    }
    assert_eq!(open.ping(&claude), 200);
    assert_eq!(open.said(&rpc("ping", "{}"), None, &claude).status, 401);
    open.desk.change(|p| p.only_claude = false);
    assert_eq!(open.wrong(&other), 401, "a knock the door was shut to tells no token, and counts as no wrong one");
    assert_eq!(open.ping(&other), 200);
    let calls = open.desk.logged();
    assert!(calls.iter().any(|c| c.door == "tunnel" && c.address == "160.79.104.20" && c.tool == "ping"), "{calls:?}");
}

#[test]
fn five_wrong_tokens_lock_an_address_and_only_that_one() {
    let mut open = Open::new();
    open.desk.change(|p| (p.door, p.only_claude) = (true, false));
    let (one, other) = ([(VISITOR, "198.51.100.7")], [(VISITOR, "198.51.100.8")]);
    for _ in 0..5 {
        assert_eq!(open.wrong(&one), 401);
    }
    assert_eq!(open.wrong(&one), 429, "locked: a wrong token waits");
    assert_eq!(open.ping(&one), 200, "the right one never does");
    assert_eq!(open.ping(&other), 200, "another address is not");
    assert_eq!(open.ping(&[]), 200, "nor this computer");
    open.close();
    assert_eq!(open.desk.knocks(Some("198.51.100.7")), 6, "refusals are counted, apart");
    assert!(open.desk.logged().iter().all(|c| c.tool == "ping"), "and never among the calls");
}

#[test]
fn get_is405_and_delete_is200() {
    let open = Open::new();
    let auth = format!("Bearer {}", open.desk.token());
    let get = http(open.port, "GET", "/mcp", &[("Authorization", &auth)], b"");
    assert_eq!((get.status, get.header("Allow")), (405, "POST, DELETE"));
    for method in ["HEAD", "PUT", "OPTIONS", "PATCH", "post"] {
        assert_eq!(http(open.port, method, "/mcp", &[], b"").status, 405, "{method}, before anything is asked");
    }
    assert_eq!(http(open.port, "DELETE", "/mcp", &[("Authorization", &auth)], b"").status, 200);
    // It asks for the token as a POST does.
    assert_eq!(http(open.port, "DELETE", "/mcp", &[], b"").status, 401);
}

#[test]
fn initialize_lists_the_tools_with_their_hints() {
    let open = Open::new();
    let init = r#"{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"test","version":"1"}}"#;
    let init = open.post(&rpc("initialize", init), &[]).result();
    let info = inner(&init, "serverInfo");
    // Its own name, never the shipping app's.
    assert_eq!((said(info, "name"), said(info, "version")), ("neue-desk-preview", "9.9.9-test"));
    let icons = list(info, "icons");
    let sizes: Vec<_> = icons
        .iter()
        .map(|i| if let Some(Element::Array(s)) = i.get("sizes") { s[0].clone() } else { panic!("no sizes") })
        .collect();
    assert_eq!(sizes, ["48x48", "96x96", "192x192", "512x512"].map(Element::string));
    for icon in icons {
        assert!(said(icon, "src").starts_with("data:image/png;base64,iVBORw0KGgo"));
    }
    let instructions = said(&init, "instructions");
    assert!(instructions.starts_with("This is the Rust preview"), "it says which app it is first");
    assert!(instructions.contains("ai/crews/<conversation>/log"));
    // What Claude finds goes into the app's public repository only from a workspace that has it, which a stranger's has not (LATER 78).
    let where_to = "Where the app's own repository, kai-master-tool, is already in your workspace, write it as an entry in its docs/IMPROVEMENTS.md. \
                    Everywhere else, say it in a desk_note starting \"Improvement:\"";
    assert!(instructions.contains(where_to));
    assert_eq!(instructions.matches("docs/IMPROVEMENTS.md").count(), 1);
    let listed = open.post(&rpc("tools/list", "{}"), &[]).result();
    let tools = list(&listed, "tools");
    // Those that read, then those that act, each saying which it is.
    let served: Vec<String> = neue_operator::tools::served().into_iter().map(|t| t.name).collect();
    assert_eq!(tools.iter().map(|t| said(t, "name")).collect::<Vec<_>>(), served);
    let reading = names::all().len();
    assert!(served.len() > reading);
    for (n, tool) in tools.iter().enumerate() {
        let notes = inner(tool, "annotations");
        let hints = (said(notes, "readOnlyHint"), said(notes, "destructiveHint"));
        // A client takes one that says nothing for one that destroys: the note says that it does not (IMPROVEMENTS 7).
        let acts = if said(tool, "name") == names::NOTE { "false" } else { "true" };
        assert_eq!(hints, if n < reading { ("true", "") } else { ("", acts) }, "{tool:?}");
    }
    assert!(open.desk.logged().iter().any(|c| c.tool == "initialize"));
}

#[test]
fn every_tool_answers() {
    let open = Open::new();
    let ask = |tool, arguments| text(&open.call(tool, arguments));
    let status = ask(names::STATUS, "{}");
    assert!(status.contains("conn-1: made-up"), "{status}");
    assert!(status.contains("Stalled: no progress in 20 minutes"), "the last ends with their reasons: {status}");
    assert!(ask(names::FILES, r#"{"path":"ai","depth":2}"#).contains("crews/"));
    assert!(ask(names::READ, r#"{"path":"logs/neue.log","tail":5}"#).contains("line 400"));
    assert!(ask(names::LOG, r#"{"grep":"stalled"}"#).contains("stalled"));
    let runs = ask(names::RUNS, r#"{"id":"c1"}"#);
    assert!(runs.contains("t2 \u{b7} writer \u{b7} failed \u{b7} lane cli:conn-2"), "{runs}");
    assert!(runs.contains("END: \u{201c}Stalled: no progress in 20 minutes"), "{runs}");
    assert!(runs.contains("ai/crews/c1/t2/session.json"), "{runs}");
    assert!(ask(names::RUNS, "{}").contains("Overnight"));
    assert!(ask(names::RUNS, r#"{"id":"camp1"}"#).contains("refused its key"));
    let night = ask(names::REPORT, "{}");
    assert!(night.contains("Changed: 2 lines.") && !night.contains(SECRET), "{night}");
    let back = open.call(names::REPORT, r#"{"back":1}"#);
    assert!(failed(&back) && text(&back).contains("no page so far back"), "{back:?}");
    assert!(ask(names::PREFS, "{}").contains("\"theme\""));
    let refused = open.call(names::READ, r#"{"path":"secrets/credentials.json"}"#);
    assert!(failed(&refused) && !format!("{refused:?}").contains(SECRET));
    // One that operates is not here: said, never made.
    let note = open.post(&rpc("tools/call", r#"{"name":"desk_note","arguments":{"text":"hello"}}"#), &[]);
    assert!(!note.body.contains("\"result\"") || failed(&note.result()), "{}", note.body);
    let calls = open.desk.logged();
    let reads: Vec<_> = calls.iter().filter(|c| c.tool == names::READ).collect();
    assert!(reads.iter().any(|c| c.ok) && reads.iter().any(|c| !c.ok), "each call is written down, ok or failed");
    for call in &reads {
        assert_eq!(call.ok, call.why.is_empty(), "why it failed, and nothing where it did not: {call:?}");
        assert!(call.reach.is_empty() && (0..60_000).contains(&call.ms), "{call:?}");
    }
    // What a read covered, and what one that failed did not.
    let of = |ok| calls.iter().filter(move |c| c.tool == names::RUNS && c.ok == ok).flat_map(|c| c.reads.clone());
    assert!(of(true).any(|r| r == "crew:c1") && of(false).next().is_none(), "{calls:?}");
}

/// What is no text is not sent as one, by its name or by what it holds, and neither is a folder.
#[test]
fn a_folder_and_what_is_no_text_are_refused_in_words() {
    let open = Open::new();
    open.desk.write("made up.bin", b"some words\0and more");
    let file = std::fs::File::create(open.desk.path("pictures/vast.PNG")).expect("a file");
    file.set_len(40 * 1024 * 1024 + 1).expect("so large");
    for (path, says) in [
        ("ai", "ai is a folder: list it with desk_files"),
        ("made up.bin", "made up.bin is not text (19 B): not sent"),
        ("pictures/vast.PNG", "pictures/vast.PNG is a picture of 40.0 MB: too large to send"),
    ] {
        let came = open.call(names::READ, &format!(r#"{{"path":"{path}"}}"#));
        assert!(failed(&came) && text(&came).contains(says), "{path}: {}", text(&came));
    }
}

#[test]
fn a_long_answer_pages_and_continues() {
    let open = Open::new();
    let lines: Vec<String> = (1..=3_000).map(|n| format!("a line of the log, number {n}")).collect();
    open.desk.write("big.log", lines.join("\n"));
    let first = text(&open.call(names::READ, r#"{"path":"big.log"}"#));
    assert!(first.encode_utf16().count() <= 15_000 + 400, "{}", first.len());
    let mut next = number_after(&first, "offset=");
    let mut pages = 1;
    let mut last = first;
    while let Some(offset) = next {
        last = text(&open.call(names::READ, &format!(r#"{{"path":"big.log","offset":{offset}}}"#)));
        next = number_after(&last, "offset=");
        pages += 1;
    }
    assert!(last.contains("number 3000") && pages > 5, "{pages}");
}

#[test]
fn the_screenshot_is_an_image() {
    let open = Open::new();
    let (kind, data) = image(&open.call(names::SCREENSHOT, "{}"));
    assert_eq!((kind.as_str(), data), ("image/jpeg", base64(&jpeg())));
}

/// The bytes a picture's base64 stands for, by the pieces of the ones it could.
fn decoded(data: &str) -> Vec<u8> {
    const DIGITS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let of = |c: u8| DIGITS.iter().position(|d| *d == c).map(|at| at as u32);
    let mut out = Vec::new();
    for four in data.as_bytes().chunks(4) {
        let known: Vec<u32> = four.iter().filter_map(|c| of(*c)).collect();
        let bits = known.iter().fold(0, |bits, d| bits << 6 | d) << (6 * (4 - known.len()));
        out.extend_from_slice(&bits.to_be_bytes()[1..known.len()]);
    }
    out
}

#[test]
fn a_picture_in_the_data_folder_comes_back_as_a_smaller_jpeg() {
    let open = Open::new();
    let mut surface = surfaces::raster_n32_premul((2_000, 1_000)).expect("a surface");
    surface.canvas().clear(Color::BLACK);
    let png = surface.image_snapshot().encode(None, EncodedImageFormat::PNG, None).expect("a picture");
    open.desk.write("pictures/board.png", png.as_bytes());
    let (_, data) = image(&open.call(names::READ, r#"{"path":"pictures/board.png"}"#));
    let jpeg = Image::from_encoded(Data::new_copy(&decoded(&data))).expect("a picture");
    assert_eq!((jpeg.width(), jpeg.height()), (1_280, 640));
    // One that is not what its name says is refused in words.
    open.desk.write("pictures/not.png", "no picture");
    assert!(failed(&open.call(names::READ, r#"{"path":"pictures/not.png"}"#)));
}

#[test]
fn the_right_token_is_never_locked_out_here() {
    let open = Open::new();
    for _ in 0..5 {
        assert_eq!(open.wrong(&[]), 401);
    }
    assert_eq!(open.wrong(&[]), 429);
    assert_eq!(open.ping(&[]), 200, "the person's own client still comes in");
}

#[test]
fn a_pages_get_is_answered_before_anything_is_counted() {
    let mut open = Open::new();
    for _ in 0..20 {
        assert_eq!(http(open.port, "GET", "/mcp", &[], b"").status, 405);
    }
    for _ in 0..4 {
        assert_eq!(open.wrong(&[]), 401, "the GETs counted for nothing");
    }
    open.close();
    assert_eq!(open.desk.knocks(None), 4);
}

#[test]
fn the_tunnel_never_starves_this_computers_door() {
    let mut open = Open::new();
    let flood = [(VISITOR, "203.0.113.50")];
    // Four at once, as a flood is: the budget is a minute's, which a slow machine would pass with one after the other.
    let knocks = || (0..65).filter(|_| open.ping(&flood) == 429).count();
    let throttled: usize = std::thread::scope(|scope| {
        let four: Vec<_> = (0..4).map(|_| scope.spawn(knocks)).collect();
        four.into_iter().map(|one| one.join().expect("answered")).sum()
    });
    assert_eq!(throttled, 20, "the tunnel's own budget of 240 ran out");
    assert_eq!(open.ping(&[]), 200);
    assert!(open.desk.logged().len() < 5, "a flood is never written a line a knock");
    open.close();
    assert_eq!(
        open.desk.knocks(Some("203.0.113.50")),
        260,
        "but each is counted: 240 with the door shut, and those past them"
    );
}

#[test]
fn a_key_never_comes_out_a_piece_at_a_time() {
    let open = Open::new();
    let at = "ai/sessions/s1.json";
    // A key pasted in a conversation, placed across the first page's edge.
    let whole = format!("{}{SECRET}{}\nline with {SECRET} in it\n", "a".repeat(14_690), "b".repeat(20_000));
    open.desk.write(at, whole);
    let read = |more: &str| text(&open.call(names::READ, &format!(r#"{{"path":"{at}"{more}}}"#)));
    let mut pages = String::new();
    let mut next = Some(0);
    while let Some(offset) = next {
        let page = read(&format!(r#","offset":{offset}"#));
        next = number_after(&page, "offset=");
        pages.push_str(&page);
    }
    // Run together, with the footers and the envelope's lines let go.
    let kept: String = pages.lines().filter(|l| !l.starts_with('[') && !l.starts_with('<')).collect();
    assert!(!kept.contains(SECRET) && !kept.contains("5ecret"), "a key across a page's edge");
    // A character at a time.
    let one = |offset: usize| {
        let page = read(&format!(r#","offset":{offset},"limit":1"#));
        let inside = page.lines().skip_while(|l| !l.starts_with('<')).nth(1).unwrap_or_default().to_string();
        inside.chars().next().map(String::from).unwrap_or_default()
    };
    let chars: String = (14_680..14_760).map(one).collect();
    assert!(chars.contains("aaaa") && !chars.contains(&SECRET[..12]), "{chars}");
    // And `grep` as an oracle on guesses.
    for guess in ["sk-PLA", "sk-PLANTED-5", SECRET] {
        assert!(!read(&format!(r#","grep":"{guess}""#)).contains("line with"), "{guess}");
    }
    assert!(read(r#","grep":"line with""#).contains("line with"), "it does find what is no key");
}

#[test]
fn a_run_id_never_leaves_its_folder() {
    let open = Open::new();
    for id in ["../../secrets", "..", "a/b", r"..\\secrets"] {
        let r = open.call(names::RUNS, &format!(r#"{{"id":"{id}"}}"#));
        assert!(failed(&r) && !format!("{r:?}").contains(SECRET), "{id}");
    }
}

#[test]
fn a_session_begun_on_another_builds_tools_hears_they_changed() {
    let open = Open::new();
    let init = open.post(&rpc("initialize", r#"{"protocolVersion":"2025-06-18"}"#), &[]);
    let session = init.header(SESSION).to_string();
    assert!(!session.is_empty() && session.len() <= MAX_SESSION, "{session}");
    let hello = rpc("tools/call", r#"{"name":"desk_hello","arguments":{}}"#);
    let fresh = open.post(&hello, &[(SESSION, &session)]);
    assert!(fresh.header("Content-Type").starts_with("application/json"), "this build's list: answered as before");
    // A session begun on another list: the notice, and then the answer.
    let stale = open.post(&hello, &[(SESSION, "0123456789abcdef-1")]);
    assert_eq!(stale.status, 200, "never refused");
    assert!(stale.header("Content-Type").starts_with("text/event-stream"));
    let events: Vec<Object> = stale.body.lines().filter_map(|l| l.strip_prefix("data: ")).map(parsed).collect();
    assert_eq!(said(&events[0], "method"), "notifications/tools/list_changed");
    let last = text(inner(&events[events.len() - 1], "result"));
    assert!(last.contains(&format!("contract v{}", names::CONTRACT)), "{last}");
    let auth = format!("Bearer {}", open.desk.token());
    assert_eq!(http(open.port, "DELETE", "/mcp", &[("Authorization", &auth), (SESSION, &session)], b"").status, 200);
    assert!(open.post(&rpc("ping", "{}"), &[]).header("Content-Type").starts_with("application/json"));
}

#[test]
fn what_is_written_down_of_a_call_holds_no_key() {
    let open = Open::new();
    let called = format!(r#"{{"name":"{SECRET}","arguments":{{"text":"The word is {SECRET}."}}}}"#);
    let came = open.post(&rpc("tools/call", &called), &[("User-Agent", &format!("agent {SECRET}"))]);
    assert_eq!(came.status, 200, "{}", came.body);
    open.call(names::NOTE, &format!(r#"{{"text":"The word is {SECRET}."}}"#));
    let calls = open.desk.logged();
    // A tool nobody has is refused before anything is called, and nothing is written down of it.
    assert_eq!(calls.len(), 1);
    assert!(calls[0].input.contains(&format!("The word is {}.", neue_core::ai::withheld::KEY)), "{}", calls[0].input);
    for call in &calls {
        let kept = [&call.tool, &call.input, &call.client, &call.why].map(String::as_str).join(" ");
        assert!(!kept.contains("sk-PLANTED") && call.reads.iter().all(|r| !r.contains("sk-PLANTED")), "{kept}");
    }
}

#[test]
fn connections_that_send_no_more_do_not_shut_the_door() {
    use std::io::Write as _;
    let open = Open::new();
    #[allow(clippy::disallowed_types)] // The test's own knocks.
    let idle: Vec<_> = (0..100)
        .map(|_| {
            let mut one = std::net::TcpStream::connect(("127.0.0.1", open.port)).expect("in");
            // One that was sent away for the next may be gone already.
            let _ = one.write_all(b"POST /mcp HTTP/1.1\r\nHost: x\r\n");
            one
        })
        .collect();
    assert_eq!(open.ping(&[]), 200);
    assert_eq!(idle.len(), 100);
}

#[test]
fn what_decides_who_may_come_in_is_said_once() {
    let open = Open::new();
    let auth = format!("Bearer {}", open.desk.token());
    let ping = rpc("ping", "{}");
    let twice = |name, first: &str, then: &str| {
        let mut said = vec![("Content-Type", "application/json")];
        if name != "Authorization" {
            said.push(("Authorization", auth.as_str()));
        }
        said.extend([(name, first), (name, then)]);
        http(open.port, "POST", "/mcp", &said, ping.as_bytes()).status
    };
    assert_eq!(twice("Authorization", &auth, "Bearer x"), 400);
    assert_eq!(twice("Origin", "http://127.0.0.1", "https://evil.example"), 400);
    assert_eq!(twice(VISITOR, "160.79.104.1", "127.0.0.1"), 400);
}

// ---- Rust's own ------------------------------------------------------------------------------------------------------

#[test]
fn what_is_said_twice_is_refused_and_so_is_every_other_address() {
    let mut open = Open::new();
    let auth = format!("Bearer {}", open.desk.token());
    let ping = rpc("ping", "{}");
    for twice in [("Authorization", auth.as_str()), ("Origin", "http://localhost"), (VISITOR, "160.79.104.20")] {
        assert_eq!(open.post(&ping, &[twice, twice]).status, 400, "{}", twice.0);
    }
    for path in ["/", "/mcp/", "/MCP", "/probe-neue-desk"] {
        assert_eq!(http(open.port, "POST", path, &[("Authorization", &auth)], ping.as_bytes()).status, 404, "{path}");
    }
    open.close();
    assert_eq!(open.desk.knocks(None), 3);
}

#[test]
fn a_body_past_its_bound_is_never_read() {
    let open = Open::new();
    let large = "x".repeat(MAX_BODY + 1);
    assert_eq!(open.post(&large, &[]).status, 413);
    assert_eq!(open.post(&"x".repeat(MAX_BODY), &[]).status, 400, "as large as may be is read, and is no JSON");
}

#[test]
fn a_batch_is_answered_whole_and_each_of_it_written_down() {
    let open = Open::new();
    let batch = format!(
        "[{},{},{}]",
        rpc("ping", "{}"),
        rpc("tools/call", r#"{"name":"desk_hello","arguments":{}}"#),
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#
    );
    let came = open.post(&batch, &[("User-Agent", "a client/1.0")]);
    assert_eq!(came.status, 200, "{}", came.body);
    assert!(came.body.starts_with('[') && came.body.contains("contract v"));
    let calls = open.desk.logged();
    assert_eq!(calls.iter().map(|c| c.tool.as_str()).collect::<Vec<_>>(), ["ping", "desk_hello"]);
    assert!(calls.iter().all(|c| c.client == "a client/1.0" && c.door == "here" && c.address == "127.0.0.1"));
}

#[test]
fn so_many_are_answered_at_once_and_the_next_is_told_to_come_back() {
    let mut open = Open::new();
    open.desk.change(|p| (p.door, p.only_claude) = (true, false));
    // The tree is read while nobody can: whoever asks for it waits for the lock this test holds.
    let tree = open.desk.tree.lock().expect("the tree");
    let auth = format!("Bearer {}", open.desk.token());
    let port = open.port;
    let one = |from: Option<String>| {
        let (auth, body) = (auth.clone(), rpc("tools/call", r#"{"name":"desk_tree","arguments":{}}"#));
        std::thread::spawn(move || {
            let mut headers = vec![("Authorization", auth.as_str())];
            headers.extend(from.as_deref().map(|from| (VISITOR, from)));
            http(port, "POST", "/mcp", &headers, body.as_bytes()).status
        })
    };
    // One that is let in by mistake would wait for ever.
    let told = |one: std::thread::JoinHandle<u16>| {
        let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while !one.is_finished() {
            assert!(std::time::Instant::now() < until, "it was let in");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        one.join().expect("told")
    };
    // Eight from one address through the tunnel, and eight more from others; then this computer's own sixteen.
    let mut waiting: Vec<_> = (0..8).map(|_| one(Some("203.0.113.1".to_string()))).collect();
    let settled = || std::thread::sleep(std::time::Duration::from_millis(400));
    settled();
    assert_eq!(told(one(Some("203.0.113.1".to_string()))), 429, "a ninth from there");
    waiting.extend((0..8).map(|n| one(Some(format!("203.0.113.{}", 10 + n)))));
    settled();
    assert_eq!(told(one(Some("203.0.113.99".to_string()))), 429, "a seventeenth through the tunnel");
    waiting.extend((0..16).map(|_| one(None)));
    settled();
    assert_eq!(told(one(None)), 429, "a seventeenth here");
    drop(tree);
    assert!(waiting.into_iter().all(|w| w.join().expect("answered") == 200), "each of the rest is answered");
    // And once they are, there is room again.
    assert_eq!(one(None).join().expect("answered"), 200);
    assert_eq!(one(Some("203.0.113.1".to_string())).join().expect("answered"), 200);
    open.close();
    for from in ["203.0.113.1", "203.0.113.99", "127.0.0.1"] {
        assert_eq!(open.desk.knocks(Some(from)), 1, "who was told to come back is counted: {from}");
    }
}

/// Whoever knocks in vain is written down by the minute, by the next who comes in or is refused, and not only as it closes.
#[test]
fn the_knocks_of_a_minute_are_written_once_it_is_over() {
    let open = Open::new();
    let later = || open.desk.ahead.fetch_add(61_000, Ordering::SeqCst);
    assert_eq!((open.wrong(&[]), open.wrong(&[]), open.ping(&[])), (401, 401, 200));
    assert_eq!(open.desk.knocks(None), 0, "the minute is not over");
    later();
    open.ping(&[]);
    assert_eq!(open.desk.knocks(None), 2);
    open.wrong(&[]);
    later();
    open.wrong(&[]);
    assert_eq!(open.desk.knocks(None), 3);
}

#[test]
fn a_key_in_a_clients_own_name_is_not_written_down() {
    let open = Open::new();
    open.post(&rpc("ping", "{}"), &[("User-Agent", &format!("{}{SECRET}", "x".repeat(60)))]);
    let calls = open.desk.logged();
    assert_eq!(calls.len(), 1);
    assert!(calls[0].client.starts_with("xxx") && !calls[0].client.contains("sk-PLANTED"), "{}", calls[0].client);
}

#[test]
fn letting_go_of_it_shuts_the_door_and_its_port_is_there_to_open_again() {
    let mut open = Open::new();
    assert_eq!(open.ping(&[]), 200);
    open.close();
    let again = server::start(Arc::clone(&open.desk) as Arc<dyn Desk>, open.port).expect("open again at once");
    assert_eq!(open.ping(&[]), 200);
    let other = server::start(Arc::clone(&open.desk) as Arc<dyn Desk>, open.port);
    assert_eq!(other.err().as_deref(), Some("another app has it"), "one that is held is not taken");
    drop(again);
    #[allow(clippy::disallowed_types)] // The test's own knock.
    let knocks = || std::net::TcpStream::connect(("127.0.0.1", open.port)).is_ok();
    let until = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while knocks() && std::time::Instant::now() < until {
        std::thread::yield_now();
    }
    assert!(!knocks(), "nobody listens any more");
}

#[test]
fn it_listens_on_this_computer_alone() {
    let open = Open::new();
    assert!(open.server.as_ref().expect("open").at().ip().is_loopback());
}

#[test]
#[allow(clippy::disallowed_types)] // The test's own knock.
fn a_second_call_of_a_batch_is_not_made_once_the_server_is_off() {
    let mut open = Open::new();
    let (port, server) = (open.port, std::sync::Mutex::new(open.server.take()));
    *open.desk.draws.lock().expect("the window") = Box::new(move |_| {
        // The person turns it off while the first is answered.
        let off = server.lock().expect("the server").take();
        std::thread::spawn(move || drop(off));
        for _ in 0..6_000 {
            if std::net::TcpStream::connect(("127.0.0.1", port)).is_err() {
                return Err("off".to_string());
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        panic!("the door never shut");
    });
    let call = |name: &str| rpc("tools/call", &format!(r#"{{"name":"{name}","arguments":{{}}}}"#));
    let batch = format!("[{},{}]", call(names::SCREENSHOT), call(names::STATUS));
    // Whether an answer still gets out is the socket's; what was called is what is asked.
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| open.post(&batch, &[])));
    let moment = || std::thread::sleep(std::time::Duration::from_millis(10));
    (0..500).take_while(|_| open.desk.logged().is_empty()).for_each(|_| moment());
    // Time enough for the second, were it made.
    (0..30).for_each(|_| moment());
    let called: Vec<String> = open.desk.logged().into_iter().map(|c| c.tool).collect();
    assert_eq!(called, [names::SCREENSHOT]);
}

#[test]
fn the_probe_answers_its_own_nonce_through_the_tunnel_only() {
    let open = Open::new();
    let probe = |method: &str, n: &str, from: Option<&str>| {
        let headers: Vec<(&str, &str)> = from.map(|at| (VISITOR, at)).into_iter().collect();
        http(open.port, method, &format!("{}?n={n}", operator_probe::PATH), &headers, b"")
    };
    let through = Some("203.0.113.1");
    assert_eq!(probe("GET", "", through).status, 404, "nobody is testing");
    *open.desk.nonce.lock().expect("the number") = Some("abc123".to_string());
    assert_eq!(probe("GET", "abc123", None).status, 404, "from this computer directly: no");
    assert_eq!(probe("GET", "abc123", through).status, 403, "door shut");
    open.desk.change(|p| p.door = true);
    for other in ["nope", "", "abc1234", "abc123%20"] {
        assert_eq!(probe("GET", other, through).status, 404, "{other}");
    }
    let ok = probe("GET", "abc123", through);
    assert_eq!((ok.status, ok.body), (200, operator_probe::answer("abc123")));
    assert_eq!(probe("POST", "abc123", through).status, 404);
    assert!(open.desk.logged().is_empty() && open.desk.knocks(None) == 0, "none of it is a call, or a knock refused");
}

/// A batch is one knock, so it holds no more calls than a few knocks would: one more is not begun, and none of it is.
#[test]
fn one_message_holds_so_many_calls_and_no_more() {
    let mut open = Open::new();
    let calls =
        |n: usize| format!("[{}]", vec![rpc("tools/call", r#"{"name":"desk_status","arguments":{}}"#); n].join(","));
    let made = || open.desk.logged().iter().filter(|c| c.tool == names::STATUS).count();
    assert_eq!((open.post(&calls(MOST_CALLS), &[]).status, made()), (200, MOST_CALLS));
    let refused = open.post(&calls(MOST_CALLS + 1), &[]);
    assert_eq!((refused.status, made()), (413, MOST_CALLS), "{}", refused.body);
    assert_eq!(refused.body, "At most 50 calls in one message.");
    open.close();
    assert_eq!(open.desk.knocks(None), 1);
}

/// Whoever holds the token may still send anything at all, up to the largest: each is answered, however
/// many calls it holds, and the next one after it too.
#[test]
fn a_broken_or_a_vast_message_is_answered_and_the_next_one_too() {
    let mut dice = Dice(hurt::seed());
    let calls = [
        (names::STATUS, "{}"),
        (names::FILES, r#"{"path":"logs","page":1}"#),
        (names::READ, r#"{"path":"logs/neue.log","offset":0,"limit":20}"#),
        (names::LOG, r#"{"lines":50,"contains":"opened"}"#),
        (names::RUNS, r#"{"id":"none","page":2}"#),
        (names::PREFS, r#"{"page":1}"#),
    ];
    let mut good: Vec<String> = calls
        .iter()
        .map(|(tool, given)| rpc("tools/call", &format!(r#"{{"name":"{tool}","arguments":{given}}}"#)))
        .collect();
    good.push(rpc("initialize", r#"{"protocolVersion":"2025-03-26","clientInfo":{"name":"made-up","version":"1"}}"#));
    good.push(format!("[{},{}]", rpc("tools/list", "{}"), rpc("ping", "{}")));
    let mut open = Open::new();
    for n in 0..hurt::cases(120) {
        let body = match n % 30 {
            0 => format!("[{}]", vec!["1"; 500_000].join(",")),
            1 => format!("[{}]", vec![rpc("ping", "{}"); 12_000].join(",")),
            2 => rpc(
                "tools/call",
                &format!(r#"{{"name":"{}","arguments":{{"path":"{}"}}}}"#, names::READ, "a/".repeat(500_000)),
            ),
            _ => hurt::spoilt(&mut dice, &good),
        };
        if body.len() > MAX_BODY {
            continue;
        }
        let begun = std::time::Instant::now();
        let came = open.post(&body, &[]);
        assert!(
            begun.elapsed().as_secs() < 8,
            "{n} took {:?}: {:?}",
            begun.elapsed(),
            body.chars().take(200).collect::<String>()
        );
        assert!(came.status < 500, "{n}: {} to {:?}", came.status, body.chars().take(200).collect::<String>());
        if came.status == 429 {
            open = Open::new();
        }
    }
    assert_eq!(Open::new().ping(&[]), 200);
}

/// The duel in play as its file has it: two seats, every card with a number of its own.
fn duel(id: &str, over: bool) -> String {
    let main = |from: i32| (0..40).map(|n| from + n).collect::<Vec<_>>();
    let seat = |name: &str, from| SeatSetup { name: name.into(), main: main(from), ..SeatSetup::default() };
    let seats = vec![seat("Ash", 900_001_000), seat("Robin", 900_002_000)];
    let game = DuelGame::start(&DuelHeader { id: id.into(), seats, ..DuelHeader::default() }, 1).expect("dealt");
    let ends = [DuelAction::Concede(action::Concede { seat: 0 })];
    let game = if over { game.act(&ends, Some(0), 2, false, None, &[]).expect("over").game } else { game };
    DuelCodec::encode(&game.record("", None, None, 3)).expect("written")
}

/// A table of two devices is read through its player's own view.
#[test]
fn a_table_of_two_devices_is_read_through_its_players_own_view() {
    let open = Open::new();
    open.desk.data().create_dir("duel/net").expect("a folder");
    let put = |name: &str, text: &str| open.desk.data().write(name, text.as_bytes()).expect("written");
    let read = |path: &str| open.call(names::READ, &format!(r#"{{"path":"{path}"}}"#));
    let planted = "900002";
    let shut = |path: &str| {
        let came = read(path);
        let told = text(&came);
        assert!(failed(&came) && told.contains("duel_state") && !told.contains(planted), "{path}: {told}");
    };
    let theirs = "n1800000000000";
    for file in ["duel/current.json", "duel/current.json.unread", "duel/net/current.json", "duel/net/seat-7.txt"] {
        put(file, &duel(theirs, false));
    }
    for path in ["duel/current.json", "duel//current.json", "duel/net/current.json", "duel/net/seat-7.txt", "duel/net"]
    {
        shut(path);
    }
    // Nor in any spelling a disk may take for the same, nor half written.
    for path in ["DUEL/Net/current.json", "duel/net./seat-7.txt", "duel/net /seat-7.txt", "duel/Current.JSON"] {
        shut(path);
    }
    for path in ["duel/.current.json.tmp", "duel/current.json.writing-1-2.tmp", "duel/net/.current.json.tmp"] {
        shut(path);
    }
    let listed = text(&open.call(names::FILES, r#"{"path":"duel","depth":3}"#));
    assert!(
        listed.contains("net/  [refused") && listed.contains("current.json  [refused") && !listed.contains("seat-7"),
        "{listed}"
    );
    // Left in the middle of it.
    open.desk.data().remove_file("duel/net/current.json").expect("removed");
    shut("duel/current.json");
    // Over, and the table left; and over, with the table standing.
    put("duel/current.json", &duel(theirs, true));
    assert!(text(&read("duel/current.json")).contains(planted));
    shut("duel/current.json.unread");
    put("duel/net/current.json", "{}");
    shut("duel/current.json");
    // A duel on this screen alone is read as ever, and one that cannot be read is not handed out.
    open.desk.data().remove_file("duel/net/current.json").expect("removed");
    put("duel/current.json", &duel("d1800000000000", false));
    assert!(text(&read("duel/current.json")).contains(planted));
    put("duel/current.json", &duel(theirs, false)[1..]);
    shut("duel/current.json");
}
