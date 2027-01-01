//! `:core`'s tests of the Library, the app's MCP server and the command-line apps, transcribed: `LibraryCatalogTest`,
//! `LibrarySectionsTest`, `LibrarySearchTest`, `LibraryScaleTest`, `McpServerCoreTest`, and `WireTest`'s, `VisionTest`'s and
//! `ServedModelTest`'s on the two apps. A real card's name in Kotlin's test is a made-up one here.

use std::cell::Cell;
use std::time::Instant;

use neue_core::ai::agent_loop::BackendEvent;
use neue_core::ai::chat::{ChatTurn, Context, Image, Part, Role, ToolResult, ToolUse};
use neue_core::ai::cli::claude::{self, ClaudeRun, ClaudeStream};
use neue_core::ai::cli::codex::{self, CodexRun, CodexStream};
use neue_core::ai::cli::{self, CliLaunch, CliWeb};
use neue_core::ai::library::library_catalog::{self, LibraryCatalog, LibraryDoc, LibraryKind as K, Shelf};
use neue_core::ai::library::library_knowledge::LibraryKnowledge;
use neue_core::ai::library::library_search::{self, LibraryHit, LibraryQuery};
use neue_core::ai::library::library_sections;
use neue_core::ai::library::{FileStat, LibraryFiles, LibraryReader};
use neue_core::ai::mcp::mcp_server_core::{self as mcp, McpIcon, McpReply, McpServerCore, ServerWords, Step};
use neue_core::ai::tool_spec::{SchemaBuilder, ToolGroup, ToolSpec};
use neue_core::json::{self, Element, Object};
use neue_core::world::world_api::WorldKnowledge;

// ---- The Library -----------------------------------------------------------------------------------------------------

struct Kept {
    texts: Vec<(String, Vec<u16>)>,
    opened: Cell<usize>,
}

impl Kept {
    fn new(texts: &[(&str, &str)]) -> Self {
        let one = |(path, t): &(&str, &str)| ((*path).to_string(), t.encode_utf16().collect());
        Self { texts: texts.iter().map(one).collect(), opened: Cell::new(0) }
    }
}

struct Pages<'a>(&'a [u16]);

impl LibraryReader for Pages<'_> {
    fn read(&mut self, into: &mut [u16]) -> Option<usize> {
        let n = into.len().min(self.0.len());
        let (now, rest) = self.0.split_at(n);
        into[..n].copy_from_slice(now);
        self.0 = rest;
        (n > 0).then_some(n)
    }
}

impl LibraryFiles for Kept {
    fn list(&self, dir: &str) -> Vec<FileStat> {
        let inside = self.texts.iter().filter(|(p, _)| p.strip_prefix(dir).is_some_and(|r| r.starts_with('/')));
        let size = |t: &[u16]| i64::try_from(t.len()).expect("a size");
        inside.map(|(p, t)| FileStat { path: p.clone(), bytes: size(t), updated: 1 }).collect()
    }

    fn reader(&self, path: &str) -> Option<Box<dyn LibraryReader + '_>> {
        let (_, t) = self.texts.iter().find(|(p, _)| p == path)?;
        self.opened.set(self.opened.get() + 1);
        Some(Box::new(Pages(t)))
    }
}

const GUIDE: &str = "# How Ponds plays\n\n- Open Newtling.";

fn folder() -> Kept {
    Kept::new(&[
        ("ai/guides/d1.md", GUIDE),
        ("ai/guides/d1.book.json", "{}"),
        ("ai/decks/d1.md", "- notes"),
        ("ai/reports/d1.json", "[]"),
        ("ai/evidence/d1.json", "[]"),
        ("ai/webs/w1.md", "- the field"),
        ("ai/MEMORY.md", "- lessons"),
        ("ai/SOUL.md", "who I am"),
        ("ai/USER.md", "- somebody"),
        ("ai/credentials.json", "hidden"),
        ("ai/guides/gone.md", "- an old deck's guide"),
        ("shootout/d1/alone.rubric.md", "- rubric"),
        ("shootout/d1/d2.rubric.md", "- against Marsh"),
        ("shootout/d1/alone.json", "{}"),
    ])
}

fn catalogue(files: &Kept) -> LibraryCatalog {
    let named = |all: &[(&str, &str)]| -> Vec<(String, String)> {
        all.iter().map(|(i, n)| ((*i).to_string(), (*n).to_string())).collect()
    };
    library_catalog::build(files, &named(&[("d1", "Ponds"), ("d2", "Marsh")]), &named(&[("w1", "Paris")]))
}

#[test]
fn the_shelves_hold_what_lives_where_it_lives_and_no_text_is_read() {
    let files = folder();
    let cat = catalogue(&files);
    assert_eq!(files.opened.get(), 0, "the catalogue reads no text");
    let deck = cat.shelf(Shelf::ThisDeck, Some("d1"));
    let kinds: Vec<K> = deck.iter().map(|d| d.kind).collect();
    assert_eq!(kinds, [K::Guide, K::Book, K::Notes, K::Reports, K::Evidence, K::Rubric, K::Rubric]);
    assert!(deck.iter().any(|d| d.title == "Rubric \u{b7} against Marsh"));
    assert_eq!(deck[0].title, "Guide \u{b7} Ponds");
    let titles = |s| cat.shelf(s, None).into_iter().map(|d| d.title).collect::<Vec<_>>();
    assert_eq!(titles(Shelf::Webs), ["Notes \u{b7} Paris"]);
    assert_eq!(titles(Shelf::Ai), ["Lessons", "Character", "About you"]);
    // A deck that is gone keeps its file's name; a file that is not knowledge is never listed.
    assert!(cat.docs.iter().any(|d| d.scope == "deck:gone"));
    assert_eq!(cat.doc("ai/credentials.json"), None);
    assert_eq!(cat.doc("shootout/d1/alone.json"), None);
    assert_eq!(cat.shelf(Shelf::Everything, None).len(), cat.docs.len());
    let count = |path: &str, text| library_catalog::count(cat.doc(path).expect("a document"), text);
    assert_eq!(count("ai/guides/d1.md", GUIDE), "Guide \u{b7} 5 words");
    assert_eq!(count("ai/evidence/d1.json", "[]"), "Evidence \u{b7} 0 numbers");
    assert_eq!(library_catalog::words(&"word ".repeat(12_345)), 12_345);
}

#[test]
fn knowledge_reads_only_what_is_catalogued() {
    let files = folder();
    let now = || catalogue(&files);
    let k = LibraryKnowledge::new(&files, &now);
    assert_eq!(k.list(Some("deck:d1")).len(), 7);
    let (doc, page) = k.read("ai/guides/d1.md", 0).expect("a guide");
    assert_eq!(doc.kind, "GUIDE");
    assert!(page.text.contains("Newtling"));
    assert_eq!(k.read("ai/credentials.json", 0), None, "never a file the catalogue does not list");
    assert_eq!(k.read("../../elsewhere", 0), None);
    let hits = k.search("newtling", None, 10);
    assert_eq!(hits.iter().map(|h| h.doc.path.as_str()).collect::<Vec<_>>(), ["ai/guides/d1.md"]);
}

#[test]
fn a_document_splits_at_its_headings_into_blocks_at_paragraph_breaks() {
    let text = "Before.\n\n# One\n\nFirst.\n\n## Two\nSecond.\n# Three ###\n";
    let s = library_sections::split(text);
    assert_eq!(
        s.iter().map(|x| (x.title.as_str(), x.level)).collect::<Vec<_>>(),
        [("", 0), ("One", 1), ("Two", 2), ("Three", 1)]
    );
    let [first] = s[1].blocks.as_slice() else { panic!("one block") };
    assert_eq!((first.text.as_str(), Some(first.offset)), ("First.", text.find("First.")));
    assert!(s[3].blocks.is_empty());
    assert_eq!(library_sections::split("#hashtag")[0].blocks[0].text, "#hashtag", "no space, no heading");

    let para = ["word"; 60].join(" ");
    let text = (1..=200).map(|n| format!("{n} {para}")).collect::<Vec<_>>().join("\n\n");
    let sections = library_sections::split(&text);
    let [only] = sections.as_slice() else { panic!("one section") };
    assert!(only.blocks.len() > 1);
    for b in &only.blocks {
        assert!(b.text.len() <= library_sections::BLOCK);
        assert_eq!(b.text, text[b.offset..b.offset + b.text.len()], "keyed by its offset");
        assert!(b.text.starts_with(|c: char| c.is_ascii_digit()), "starts at a paragraph");
    }
    assert_eq!(only.blocks.iter().map(|b| b.text.split("\n\n").count()).sum::<usize>(), 200);
    let cut = library_sections::blocks(&"y".repeat(10_000), 0, 10_000);
    assert_eq!(cut.iter().map(|b| b.text.len()).collect::<Vec<_>>(), [4096, 4096, 1808]);
}

fn page(path: &str) -> LibraryDoc {
    LibraryDoc {
        path: path.to_string(),
        kind: K::Guide,
        scope: "deck:d1".to_string(),
        title: "Guide".to_string(),
        bytes: 0,
        updated: 0,
        about: None,
    }
}

fn hits(text: &str, q: &str) -> Vec<LibraryHit> {
    let files = Kept::new(&[("ai/guides/d1.md", text)]);
    let mut out = Vec::new();
    let query = LibraryQuery::parse(q).expect("a query");
    let docs = [page("ai/guides/d1.md")];
    library_search::walk(&files, &docs, &query, library_search::MAX_HITS, &mut || false, &mut |h| out.push(h));
    out
}

#[test]
fn words_match_whole_and_the_last_as_it_is_typed() {
    let text = "- Open with Newtling.\n- Pond Bell & Joyous Heron stops it.\n- Darkness and Light.";
    let found = hits(text, "pond bell");
    assert_eq!(found.iter().map(|h| h.offset).collect::<Vec<_>>(), [22], "the second line");
    for (q, n) in [
        ("jOyOuS", 1),
        ("joy", 1),
        ("joy ", 0),
        ("and newtling", 0),
        ("darkness light", 1),
        ("\"light and\"", 0),
        ("\"darkness and light\"", 1),
        ("\"bell joyous\"", 1),
    ] {
        assert_eq!(hits(text, q).len(), n, "{q}");
    }
    for q in ["", "x", "  !! "] {
        assert_eq!(LibraryQuery::parse(q), None);
    }
    assert!(LibraryQuery::parse("ok").is_some());
}

#[test]
fn a_hit_shows_its_line_with_the_match_and_one_across_a_window_is_found_once() {
    let h = hits("first\n- Pond Bell & Joyous Heron stops it.", "joyous").remove(0);
    let (from, to) = h.ranges[0];
    assert_eq!((h.offset, &h.line[from..to]), (6, "Joyous"));
    let long = "x ".repeat(2_000) + "needle " + &"y ".repeat(2_000);
    let cut = hits(&long, "needle").remove(0);
    let (from, to) = cut.ranges[0];
    assert!(cut.line.len() <= library_search::SHOWN && &cut.line[from..to] == "needle");

    let w = library_search::WINDOW;
    assert_eq!(hits(&("a ".repeat(w / 2 - 3) + "straddle " + &"b ".repeat(w) + "end"), "straddle").len(), 1);
    let line = |n: i32| if n == 31_337 { "here is the needle".to_string() } else { format!("line {n}") };
    let lines: Vec<String> = (1..=50_000).map(line).collect();
    assert_eq!(hits(&lines.join("\n"), "needle").len(), 1);
    let many: Vec<String> = (1..=2_000).map(|n| format!("hit {n}")).collect();
    assert_eq!(hits(&many.join("\n"), "hit").len(), library_search::MAX_HITS);
}

#[test]
fn the_next_keystroke_cancels() {
    let lines: Vec<String> = (1..=200_000).map(|n| format!("line {n} with words")).collect();
    let files = Kept::new(&[("ai/guides/d1.md", &lines.join("\n"))]);
    let seen = Cell::new(0);
    let query = LibraryQuery::parse("words").expect("a query");
    let docs = [page("ai/guides/d1.md")];
    library_search::walk(&files, &docs, &query, library_search::MAX_HITS, &mut || seen.get() >= 3, &mut |_| {
        seen.set(seen.get() + 1);
    });
    assert_eq!(seen.get(), 3, "it stopped at once");
}

/// Fifty megabytes of guide-shaped text searched by walking it: the first hit under 100 ms and the whole walk under 1.5 s, the
/// best of three. The times are asked of an optimised build alone; the sizes and what is found, of any.
#[test]
fn fifty_megabytes_are_walked_in_under_a_second_and_a_half() {
    const DOCS: usize = 20;
    const PER_DOC: usize = 50 * 1024 * 1024 / DOCS + 1;
    let words = "Newtling the Ponds fusion Marsh searches Heron and sends Bell to the GY going first hand trap Otter Quiet Rite";
    let words: Vec<&str> = words.split(' ').collect();
    // A made-up order, the same on every run.
    let mut at: u64 = 3;
    let mut next = |n: usize| {
        at = at.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(at >> 40).expect("a number") % n
    };
    let mut texts = Vec::new();
    for d in 0..DOCS {
        let mut t = format!("# How deck {d} plays\n\n");
        while t.len() < PER_DOC {
            if next(12) == 0 {
                t.push_str(&format!("\n## Section {}\n\n", t.len()));
            }
            t.push_str("- ");
            for _ in 0..8 + next(30) {
                t.push_str(words[next(words.len())]);
                t.push_str(if next(9) == 0 { ", " } else { " " });
            }
            t.push_str(&format!("({} %).\n", next(100)));
        }
        texts.push((format!("ai/guides/d{d}.md"), t));
    }
    let docs: Vec<LibraryDoc> = texts.iter().map(|(path, _)| page(path)).collect();
    let files = Kept::new(&texts.iter().map(|(p, t)| (p.as_str(), t.as_str())).collect::<Vec<_>>());
    assert!(texts.iter().map(|t| t.1.len()).sum::<usize>() >= 50 * 1024 * 1024);
    let ms = |from: Instant| from.elapsed().as_millis();
    let (mut first, mut whole) = (u128::MAX, u128::MAX);
    for _ in 0..3 {
        let near = LibraryQuery::parse("marsh gy").expect("a query");
        let start = Instant::now();
        assert_eq!(library_search::walk(&files, &docs, &near, 1, &mut || false, &mut |_| {}), 1);
        first = first.min(ms(start));
        // Words that are nowhere, so every character of every document is read.
        let none = LibraryQuery::parse("\"nobody the supreme\"").expect("a query");
        let start = Instant::now();
        assert_eq!(library_search::walk(&files, &docs, &none, 1, &mut || false, &mut |_| {}), 0);
        whole = whole.min(ms(start));
    }
    println!("the first hit {first} ms, the whole walk {whole} ms");
    if !cfg!(debug_assertions) {
        assert!(first < 100, "the first hit took {first} ms");
        assert!(whole < 1_500, "the whole walk took {whole} ms");
    }
}

// ---- The app's MCP server --------------------------------------------------------------------------------------------

fn tools() -> Vec<ToolSpec> {
    let mut s = SchemaBuilder::default();
    s.string("deck_id", "The deck's id.", true);
    let state = ToolSpec::new("app_state", "What is open.", SchemaBuilder::default().build(), ToolGroup::Look);
    let delete = ToolSpec::new("delete_deck", "Deletes a deck.", s.build(), ToolGroup::Build);
    vec![state, ToolSpec { destructive: true, ..delete }]
}

/// A reply, each tool answered with "state!", an error for the one that deletes; the calls are kept.
fn ask(s: &mut McpServerCore, tools: &[ToolSpec], body: &str, session: Option<&str>) -> (McpReply, Vec<ToolUse>) {
    let mut calls = Vec::new();
    let mut step = s.begin(body, session, tools, || 7);
    loop {
        match step {
            Step::Reply(reply) => return (reply, calls),
            Step::Call(call, waiting) => {
                let mut answer = ToolResult::new(&call.id, &call.name, "state!");
                answer.is_error = call.name == "delete_deck";
                calls.push(*call);
                step = s.answered(*waiting, &answer, tools);
            }
        }
    }
}

fn said(words: ServerWords, body: &str) -> McpReply {
    ask(&mut McpServerCore::new(words), &tools(), body, None).0
}

fn text(r: &McpReply) -> &str {
    r.body.as_deref().unwrap_or_default()
}

#[test]
fn initialize_answers_the_version_asked_when_it_knows_it() {
    let words = || ServerWords { instructions: Some("Use the app.".to_string()), ..ServerWords::default() };
    let ask = |version: &str| {
        let body =
            format!(r#"{{"jsonrpc":"2.0","id":1,"method":"initialize","params":{{"protocolVersion":"{version}"}}}}"#);
        said(words(), &body)
    };
    let known = ask("2025-03-26");
    assert_eq!(known.status, 200);
    assert!(text(&known).contains(r#""protocolVersion":"2025-03-26""#));
    assert!(text(&known).contains(r#""instructions":"Use the app.""#));
    assert!(!text(&known).contains("icons"), "no icons unless the server was given some");
    assert!(known.headers.is_empty() && text(&known).contains(r#""listChanged":false"#), "no sessions either");
    assert!(text(&ask("2099-01-01")).contains(&format!(r#""protocolVersion":"{}""#, mcp::VERSIONS[0])));
    let icon = |mime: &str, sizes: &[&str], theme: Option<&str>| McpIcon {
        src: "data:x;base64,AA==".to_string(),
        mime_type: mime.to_string(),
        sizes: sizes.iter().map(ToString::to_string).collect(),
        theme: theme.map(str::to_string),
    };
    let icons = vec![icon("image/png", &["48x48"], None), icon("image/svg+xml", &["any"], Some("dark"))];
    let shown = said(ServerWords { icons, ..ServerWords::default() }, r#"{"id":1,"method":"initialize"}"#);
    let wanted = r#""icons":[{"src":"data:x;base64,AA==","mimeType":"image/png","sizes":["48x48"]},{"src":"data:x;base64,AA==","mimeType":"image/svg+xml","sizes":["any"],"theme":"dark"}]"#;
    assert!(text(&shown).contains(wanted), "{}", text(&shown));
}

#[test]
fn tools_are_listed_and_called_and_what_asks_nothing_is_acknowledged() {
    let mut s = McpServerCore::new(ServerWords::default());
    let all = tools();
    let mut one = |body: &str| ask(&mut s, &all, body, None);
    let quiet = one(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#).0;
    assert_eq!((quiet.status, quiet.body), (202, None));
    let list = one(r#"{"jsonrpc":"2.0","id":3,"method":"tools/list"}"#).0;
    assert!(text(&list).contains(r#""annotations":{"destructiveHint":true}"#));
    assert!(text(&list).contains(r#""inputSchema":{"type":"object""#));
    let ok = one(r#"{"id":4,"method":"tools/call","params":{"name":"app_state","arguments":{}}}"#).0;
    assert_eq!(
        text(&ok),
        r#"{"jsonrpc":"2.0","id":4,"result":{"content":[{"type":"text","text":"state!"}],"isError":false}}"#
    );
    let (bad, calls) =
        one(r#"{"id":5,"method":"tools/call","params":{"name":"delete_deck","arguments":{"deck_id":"x"}}}"#);
    assert!(text(&bad).contains(r#""isError":true"#));
    assert_eq!(calls[0].input.get("deck_id"), Some(&Element::string("x")));
    let missing = one(r#"{"id":6,"method":"tools/call","params":{"name":"nope"}}"#).0;
    assert!(text(&missing).contains(&format!(r#""code":{}"#, mcp::INVALID_PARAMS)));
    let batch =
        one(r#"[{"jsonrpc":"2.0","id":7,"method":"ping"},{"jsonrpc":"2.0","method":"notifications/cancelled"}]"#).0;
    assert_eq!(text(&batch), r#"[{"jsonrpc":"2.0","id":7,"result":{}}]"#);
    assert_eq!(one("not json").0.status, 400);
    assert!(mcp::authorised(Some("Bearer abc"), "abc"));
    assert!(!mcp::authorised(Some("Bearer abd"), "abc") && !mcp::authorised(None, "abc"));
}

#[test]
fn the_origin_is_parsed_whole_never_searched() {
    for origin in [
        "http://127.0.0.1",
        "http://127.0.0.1:53682",
        "https://localhost",
        "http://LOCALHOST:8080",
        "http://[::1]:9000",
    ] {
        assert!(mcp::origin_allowed(Some(origin)), "{origin} should pass");
    }
    assert!(mcp::origin_allowed(None), "a command-line app sends none");
    for origin in [
        "http://127.0.0.1.evil.com",
        "http://localhost.attacker",
        "http://localhost.attacker:80",
        "https://evil.com/127.0.0.1",
        "http://evil.com?localhost",
        "http://127.0.0.1@evil",
        "http://localhost:80@evil",
        "http://evil-localhost",
        "http://127.0.0.1:99999",
        "http://127.0.0.1:0",
        "http://127.0.0.1:",
        "http://localhost/",
        "ws://localhost",
        "file://localhost",
        "null",
        "",
        " http://localhost",
        "http://127.0.0.2",
        "http://0.0.0.0",
    ] {
        assert!(!mcp::origin_allowed(Some(origin)), "{origin} should be refused");
    }
}

#[test]
fn a_session_whose_list_changed_under_it_is_told_so_and_never_refused() {
    let (both, first) = (tools(), tools()[..1].to_vec());
    let mut s = McpServerCore::new(ServerWords { sessions: true, ..ServerWords::default() });
    let init = r#"{"id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}"#;
    let begun = ask(&mut s, &first, init, None).0;
    let (header, session) = begun.headers[0].clone();
    assert_eq!(header, mcp::SESSION_HEADER);
    assert!(text(&begun).contains(r#""listChanged":true"#));
    let list = r#"{"id":2,"method":"tools/list"}"#;
    let listed = json::parse(text(&ask(&mut s, &first, list, Some(&session)).0)).expect("a list");
    let result = listed.as_object().and_then(|o| o.get("result")).and_then(Element::as_object).expect("a result");
    assert_eq!(session.split('-').next(), Some(mcp::list_print(result).as_str()), "stamped with the list it began on");

    let call = r#"{"id":3,"method":"tools/call","params":{"name":"app_state","arguments":{}}}"#;
    let mut one = |tools: &[ToolSpec], body: &str, session: Option<&str>| ask(&mut s, tools, body, session).0;
    assert!(!one(&first, call, Some(&session)).events);
    // The list changes: the next request hears the notice first, then its answer, and the first result says so.
    let told = one(&both, call, Some(&session));
    assert!(told.status == 200 && told.events);
    let notice = text(&told).find("notifications/tools/list_changed").expect("the notice");
    assert!(notice < text(&told).find("state!").expect("the answer"));
    assert!(text(&told).contains("Reconnect to this server"));
    let again = one(&both, call, Some(&session));
    assert!(again.events && !text(&again).contains("Reconnect"), "said in words once");
    assert!(one(&both, r#"{"id":4,"method":"ping"}"#, Some(&session)).events);
    // Listing again: fresh.
    assert!(!one(&both, list, Some(&session)).events);
    assert!(!one(&both, call, Some(&session)).events);
    // A session begun on another build's list: told too, never refused.
    let older = one(&both, call, Some("0123456789abcdef-1"));
    assert!(older.status == 200 && older.events);
    assert!(!one(&both, call, None).events);
    assert_eq!(one(&both, r#"{"method":"notifications/initialized"}"#, Some("0123456789abcdef-1")).status, 202);
    // Let go: what it had listed is forgotten, and its stamp is read again.
    s.forget(Some(&session));
    assert!(ask(&mut s, &both, call, Some(&session)).0.events);
}

// ---- The command-line apps -------------------------------------------------------------------------------------------

const BOTH: CliWeb = CliWeb { search: true, fetch: true };

fn claude_run<'a>() -> ClaudeRun<'a> {
    ClaudeRun { program: "claude", system_file: "/s", mcp_file: "/m", ..ClaudeRun::default() }
}

fn codex_run<'a>() -> CodexRun<'a> {
    CodexRun { program: "codex", work_dir: "/w", mcp_url: "u", token: "a-token", ..CodexRun::default() }
}

fn after<'a>(l: &'a CliLaunch, flag: &str) -> Option<&'a str> {
    let at = l.args.iter().position(|a| a == flag)?;
    l.args.get(at + 1).map(String::as_str)
}

fn picture(data: &str) -> Image {
    Image {
        file: "a.png".to_string(),
        mime: "image/png".to_string(),
        width: 800,
        height: 600,
        data: Some(data.to_string()),
    }
}

#[test]
fn claude_code_starts_with_the_apps_tools_only_and_its_web_follows_the_apps() {
    let l =
        ClaudeRun { model: "opus", effort: "high", resume: Some("s1"), web: BOTH, ..claude_run() }.launch("hi", &[]);
    assert_eq!(l.stdin, "hi");
    assert_eq!(after(&l, "--tools"), Some("WebSearch,WebFetch"));
    assert_eq!(after(&l, "--allowedTools"), Some("mcp__neue,WebSearch,WebFetch"));
    assert_eq!((after(&l, "--disallowedTools"), after(&l, "--resume")), (None, Some("s1")));
    assert_eq!(after(&l, "--permission-prompts"), Some("none"));
    assert!(claude::mcp_config("http://127.0.0.1:5/mcp", "tok").contains("Bearer tok"));
    assert!(l.args.iter().all(|a| !a.contains("Bearer")), "the token never rides on the command line");

    assert_eq!(CliWeb::offered(&["web_search", "web_fetch", "card_info"]), BOTH);
    assert_eq!(CliWeb::offered(&["card_info"]), CliWeb::default());
    let closed = ClaudeRun { model: "fable", ..claude_run() }.launch("hello", &[]);
    assert_eq!(
        closed.args,
        [
            "claude",
            "-p",
            "--output-format",
            "stream-json",
            "--verbose",
            "--include-partial-messages",
            "--system-prompt-file",
            "/s",
            "--mcp-config",
            "/m",
            "--strict-mcp-config",
            "--tools=",
            "--allowedTools",
            "mcp__neue",
            "--disallowedTools",
            "WebSearch,WebFetch",
            "--permission-prompts",
            "none",
            "--model",
            "fable",
        ]
    );
    assert_eq!(closed.stdin, "hello");
    let search = ClaudeRun { web: CliWeb { search: true, fetch: false }, ..claude_run() }.launch("hi", &[]);
    assert_eq!((after(&search, "--tools"), after(&search, "--disallowedTools")), (Some("WebSearch"), Some("WebFetch")));
    // Lines on stdin, with no picture or with one.
    let lines = ClaudeRun { stream_input: true, ..claude_run() }.launch("hello", &[]);
    assert_eq!(after(&lines, "--input-format"), Some("stream-json"));
    assert!(lines.stdin.starts_with(r#"{"type":"user""#));
    let shown = claude_run().launch("What is this?", &[picture("QUJD")]);
    assert_eq!(after(&shown, "--input-format"), Some("stream-json"));
    let (words, seen) = (shown.stdin.find("What is this?"), shown.stdin.find("QUJD"));
    assert!(words < seen && words.is_some(), "{}", shown.stdin);
}

#[test]
fn codex_starts_read_only_with_the_apps_server() {
    let l = CodexRun { effort: "low", resume: Some("th-1"), ..codex_run() }.launch("hi");
    assert_eq!(l.args[..3], ["codex", "exec", "--json"]);
    assert_eq!((after(&l, "-s"), after(&l, "-C")), (Some("read-only"), Some("/w")));
    assert!(l.args.iter().any(|a| a == "approval_policy=never"));
    assert!(l.args.iter().any(|a| a == "web_search=disabled"));
    assert!(l.args.iter().all(|a| !a.contains('"')), "no quotes for a shim to mangle");
    assert!(l.args.iter().all(|a| !a.contains("a-token")), "the token never rides on the command line");
    assert_eq!(l.env, [(codex::TOKEN_ENV.to_string(), "a-token".to_string())]);
    assert_eq!(l.args[l.args.len() - 3..], ["resume", "th-1", "-"]);
    let open = CodexRun { web: BOTH, ..codex_run() }.launch("hi");
    assert!(open.args.iter().any(|a| a == "web_search=live"));
    let files = vec!["/a/1.png".to_string(), "/a/2.png".to_string()];
    let shown = CodexRun { image_files: files, ..codex_run() }.launch("hi");
    assert!(shown.args.iter().any(|a| a == "--image=/a/1.png,/a/2.png"));
    assert_eq!(shown.args.last().map(String::as_str), Some("-"), "the prompt still comes from stdin");
    assert!(!codex::logged_in(1, "Not logged in") && codex::logged_in(0, "Logged in using a plan"));
}

fn heard_by_claude(lines: &[&str]) -> (ClaudeStream, Vec<BackendEvent>) {
    let mut s = ClaudeStream::default();
    let events = lines.iter().flat_map(|l| s.line(l)).collect();
    (s, events)
}

#[test]
fn claude_code_streams_text_and_ends_with_its_result() {
    let (s, events) = heard_by_claude(&[
        r#"{"type":"system","subtype":"init","session_id":"abc","mcp_servers":[{"name":"neue","status":"connected"}]}"#,
        r#"{"type":"stream_event","event":{"type":"message_start"}}"#,
        r#"{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Let me "}}}"#,
        r#"{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"look."}}}"#,
        r#"{"type":"assistant","message":{"content":[{"type":"text","text":"Let me look."},{"type":"tool_use","id":"t1","name":"mcp__neue__app_state","input":{}},{"type":"tool_use","id":"t2","name":"WebSearch","input":{"query":"Paris top 8"}}]}}"#,
        r#"{"type":"assistant","message":{"content":[{"type":"text","text":"Done."}]}}"#,
        r#"{"type":"result","subtype":"success","is_error":false,"result":"Done.","total_cost_usd":0.012,"usage":{"input_tokens":10,"output_tokens":5}}"#,
    ]);
    assert_eq!(events[0], BackendEvent::Session("abc".to_string()));
    let seen: Vec<_> = events.iter().filter(|e| matches!(e, BackendEvent::ToolSeen { .. })).collect();
    let wanted = BackendEvent::ToolSeen { name: "WebSearch".to_string(), summary: "Paris top 8".to_string() };
    assert_eq!(seen, [&wanted], "the app's own tools are the app's to show");
    let Some(BackendEvent::Finished { text, usage: Some(usage), .. }) = s.finished() else { panic!("an end") };
    assert_eq!((text.as_str(), usage.cost_usd), ("Let me look.\n\nDone.", Some(0.012)));
}

#[test]
fn claude_code_commits_what_its_snapshots_say_even_if_a_delta_was_lost() {
    let (s, _) = heard_by_claude(&[
        r#"{"type":"stream_event","event":{"type":"message_start"}}"#,
        r#"{"type":"stream_event","event":{"type":"content_block_delta","index":0,"delta":{"type":"text_delta","text":"Pond Ne"}}}"#,
        // "wt is a starter." was lost on the way.
        r#"{"type":"assistant","message":{"content":[{"type":"text","text":"Pond Newt is a starter."}]}}"#,
        r#"{"type":"result","subtype":"success","is_error":false,"result":"Pond Newt is a starter."}"#,
    ]);
    assert!(matches!(s.finished(), Some(BackendEvent::Finished { text, .. }) if text == "Pond Newt is a starter."));
}

#[test]
fn claude_code_says_the_model_it_runs_and_a_second_turn_adds_up() {
    let turn = |said: &str, cost: f64| {
        [
            format!(
                r#"{{"type":"assistant","message":{{"model":"m-one","content":[{{"type":"text","text":"{said}"}}]}}}}"#
            ),
            format!(
                r#"{{"type":"result","result":"{said}","total_cost_usd":{cost},"usage":{{"input_tokens":2,"output_tokens":5}}}}"#
            ),
        ]
    };
    let mut s = ClaudeStream::default();
    s.line(r#"{"type":"system","subtype":"init","session_id":"abc","model":"m-one","mcp_servers":[]}"#);
    assert_eq!(s.model_served(), "m-one");
    for line in turn("Hi", 0.0002).iter().chain(&turn("Bye", 0.0004)) {
        s.line(line);
    }
    let Some(BackendEvent::Finished { text, usage: Some(usage), served, .. }) = s.finished() else { panic!("an end") };
    // A turn's tokens add, the cost is the run's so far.
    assert_eq!((usage.output, usage.cost_usd, served.as_str()), (10, Some(0.0004), "m-one"));
    assert_eq!(text, "Hi\n\nBye");
}

#[test]
fn a_login_that_is_needed_is_an_auth_failure() {
    let (s, _) = heard_by_claude(&[
        r#"{"type":"result","subtype":"success","is_error":true,"result":"Invalid API key · Please run /login"}"#,
    ]);
    assert!(matches!(s.finished(), Some(BackendEvent::Failed { auth: true, .. })));
    assert_eq!(claude::logged_in(r#"{"loggedIn": true, "authMethod": "x"}"#), Some(true));
    assert_eq!(claude::logged_in(r#"{"loggedIn": false}"#), Some(false));
    let mut f = CodexStream::default();
    f.line(r#"{"type":"error","message":"Reconnecting... 2/5 (unexpected status 401 Unauthorized)"}"#);
    f.line(r#"{"type":"turn.failed","error":{"message":"unexpected status 401 Unauthorized: Missing bearer"}}"#);
    assert!(matches!(f.finished(), Some(BackendEvent::Failed { auth: true, .. })));
}

#[test]
fn codex_streams_its_items() {
    let mut s = CodexStream::default();
    let events: Vec<BackendEvent> = [
        r#"{"type":"thread.started","thread_id":"th-1"}"#,
        r#"{"type":"turn.started"}"#,
        r#"{"type":"item.started","item":{"type":"mcp_tool_call","server":"neue","tool":"edit_deck","arguments":{}}}"#,
        r#"{"type":"item.completed","item":{"type":"agent_message","text":"Built it."}}"#,
        r#"{"type":"turn.completed","usage":{"input_tokens":5,"cached_input_tokens":2,"output_tokens":3}}"#,
    ]
    .iter()
    .flat_map(|l| s.line(l))
    .collect();
    let said = BackendEvent::TextDelta("Built it.".to_string());
    assert_eq!(events, [BackendEvent::Session("th-1".to_string()), said], "the app's own tool is the app's to show");
    assert!(matches!(s.finished(), Some(BackendEvent::Finished { text, .. }) if text == "Built it."));
}

#[test]
fn a_conversation_the_app_lost_is_carried_into_a_new_session() {
    assert!(cli::lost_session(Some("No conversation found with session ID: 1b2c")));
    assert!(!cli::lost_session(Some("Invalid API key")) && !cli::lost_session(None));
    let turn = |role, parts| ChatTurn::new(role, parts, 0);
    let state = ToolUse {
        id: "t1".to_string(),
        name: "app_state".to_string(),
        input: Object::default(),
        extra: None,
        extra_from: String::new(),
    };
    let seen = Part::Context(Context { text: "Page: Builder".to_string() });
    let history = [
        turn(Role::User, vec![seen, Part::of_text("Build me a deck")]),
        turn(Role::Assistant, vec![Part::of_text("Looking."), Part::ToolUse(state)]),
        turn(Role::User, vec![Part::ToolResult(ToolResult::new("t1", "app_state", "{\"hidden\":1}"))]),
        turn(Role::Assistant, vec![Part::of_text("Here it is.")]),
        turn(Role::User, vec![Part::of_text("Now side it")]),
    ];
    let carried = cli::carried(&history, "Now side it", cli::CAP);
    assert!(carried.ends_with("Now side it"));
    for said in ["Person: Build me a deck", "Ai: Looking.", "Ai: Here it is."] {
        assert!(carried.contains(said), "{carried}");
    }
    assert!(!carried.contains("hidden") && !carried.contains("Page: Builder"), "{carried}");
    assert_eq!(carried.matches("Now side it").count(), 1);
    assert_eq!(cli::carried(&history[4..], "hi", cli::CAP), "hi", "nothing before: the message alone");
    let capped = cli::carried(&history, "Now side it", 30);
    assert!(capped.contains("Ai: Here it is.") && !capped.contains("Build me a deck"), "{capped}");
}

/// What Claude Code says itself, where no model answered, was Ai's answer and then the failure, the same words twice (B1838).
#[test]
fn a_programs_own_words_are_said_once_and_never_as_ais() {
    let mut stream = claude::ClaudeStream::default();
    let own = r#"{"type":"assistant","message":{"model":"<synthetic>","content":[{"type":"text","text":"Credit balance is too low"}]}}"#;
    assert!(stream.line(own).is_empty(), "nothing of it is an answer");
    stream.line(r#"{"type":"result","subtype":"success","is_error":true,"result":"Credit balance is too low"}"#);
    let Some(BackendEvent::Failed { message, .. }) = stream.finished() else { panic!("it failed") };
    assert!(message.contains("Credit balance is too low"), "{message}");
    // A model's are an answer as they were.
    let model = own.replace("<synthetic>", "a-model");
    assert!(!claude::ClaudeStream::default().line(&model).is_empty());
}
