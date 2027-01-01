//! R6.7a's second lanes, in the shapes `ParityAiServers.kt` wrote Kotlin's answers: `ai-library`, `ai-mcp` and `ai-cli`.

use neue_core::ai::agent_loop::{BackendEvent, TurnRequest};
use neue_core::ai::chat::{ChatTurn, Context, Image, Part, Reasoning, Role, ToolResult, ToolUse};
use neue_core::ai::cli::claude::{self, ClaudeRun, ClaudeStream};
use neue_core::ai::cli::codex::{self, CodexRun, CodexStream};
use neue_core::ai::cli::unread::CliUnread;
use neue_core::ai::cli::{self, CliLaunch, CliWeb};
use neue_core::ai::compaction;
use neue_core::ai::library::library_catalog::{self, LibraryDoc, LibraryKind, Shelf};
use neue_core::ai::library::library_knowledge::LibraryKnowledge;
use neue_core::ai::library::library_search::{self, LibraryQuery};
use neue_core::ai::library::library_sections::{self, Block};
use neue_core::ai::library::{FileStat, LibraryFiles, LibraryReader};
use neue_core::ai::mcp::mcp_server_core::{self as mcp, McpIcon, McpReply, McpServerCore, ServerWords, Step};
use neue_core::ai::queued::{self, Queued};
use neue_core::ai::tool_spec::{SchemaBuilder, ToolGroup, ToolSpec};
use neue_core::json::{self, Element, Object};
use neue_core::kotlin;
use neue_core::world::world_api::WorldKnowledge;
use serde_json::{Value, json};

use crate::ai_outside::usage;
use crate::input::text;
use crate::world_desk::{int, many, opt, or_null, sha, steps, words};

fn count(w: &str) -> usize {
    w.parse().expect("a count")
}

/// A long text whole up to 400 characters, else by its length and its SHA-256.
fn brief(t: &str) -> String {
    let long = kotlin::length(t);
    if long <= 400 { t.to_string() } else { format!("{long} {}", sha(t)) }
}

// ---- The Library -----------------------------------------------------------------------------------------------------

const KINDS: [LibraryKind; 12] = [
    LibraryKind::Guide,
    LibraryKind::Book,
    LibraryKind::Notes,
    LibraryKind::Reports,
    LibraryKind::Evidence,
    LibraryKind::Rubric,
    LibraryKind::Web,
    LibraryKind::Lessons,
    LibraryKind::Soul,
    LibraryKind::User,
    LibraryKind::Course,
    LibraryKind::Playbook,
];

/// Texts by where they lie, read `cuts` characters at a time, one after another and round again.
struct Kept {
    texts: Vec<(String, String)>,
    cuts: Vec<usize>,
}

struct Pages<'a> {
    units: Vec<u16>,
    at: usize,
    cuts: std::iter::Cycle<std::slice::Iter<'a, usize>>,
}

impl LibraryReader for Pages<'_> {
    fn read(&mut self, into: &mut [u16]) -> Option<usize> {
        let left = &self.units[self.at..];
        if left.is_empty() {
            return None;
        }
        let n = into.len().min(left.len()).min(*self.cuts.next().expect("a cut"));
        into[..n].copy_from_slice(&left[..n]);
        self.at += n;
        Some(n)
    }
}

impl LibraryFiles for Kept {
    fn list(&self, dir: &str) -> Vec<FileStat> {
        let inside = self.texts.iter().filter(|(at, _)| at.strip_prefix(dir).is_some_and(|r| r.starts_with('/')));
        let stat = |(updated, (path, t)): (i64, &(String, String))| FileStat {
            path: path.clone(),
            bytes: i64::try_from(kotlin::length(t)).expect("a size"),
            updated,
        };
        (0..).step_by(7).zip(inside).map(stat).collect()
    }

    fn reader(&self, path: &str) -> Option<Box<dyn LibraryReader + '_>> {
        let (_, t) = self.texts.iter().find(|(at, _)| at == path)?;
        Some(Box::new(Pages { units: t.encode_utf16().collect(), at: 0, cuts: self.cuts.iter().cycle() }))
    }
}

/// A text from its pieces, each with how many times it stands.
fn laid(pieces: &[&str]) -> String {
    pieces.chunks(2).map(|p| p[0].repeat(count(p[1]))).collect()
}

fn doc_of(path: &str, kind: LibraryKind) -> LibraryDoc {
    let (scope, title) = ("deck:d".to_string(), path.to_string());
    LibraryDoc { path: path.to_string(), kind, scope, title, bytes: 0, updated: 0, about: None }
}

fn said_doc(d: &LibraryDoc) -> String {
    let LibraryDoc { path, kind, scope, title, bytes, updated, about } = d;
    format!(
        "LibraryDoc(path={path}, kind={}, scope={scope}, title={title}, bytes={bytes}, updated={updated}, about={})",
        kind.name(),
        or_null(about.as_ref())
    )
}

fn catalog(input: &Value) -> Vec<String> {
    let last = |f: &str| f.rsplit('/').next().unwrap_or(f).to_string();
    let written = |f: &&str| {
        let words = format!("The words of {f}.\nA second line of {}, and more words.", last(f));
        (f.to_string(), words)
    };
    let files = Kept { texts: words(input, "files").iter().map(written).collect(), cuts: vec![library_search::WINDOW] };
    let named = |key| -> Vec<(String, String)> {
        steps(input, key).iter().map(|w| (w[0].to_string(), w[1].to_string())).collect()
    };
    let cat = library_catalog::build(&files, &named("decks"), &named("webs"));
    let now = || cat.clone();
    let know = LibraryKnowledge::new(&files, &now);
    let paths = |of: &[LibraryDoc]| many(of.iter().map(|d| d.path.clone()));
    let mut out: Vec<String> = cat.docs.iter().map(said_doc).collect();
    for s in Shelf::ENTRIES {
        for d in [None, Some("d1"), Some("d-2"), Some("gone")] {
            out.push(format!("{}: {}", s.title(), paths(&cat.shelf(s, d))));
        }
    }
    for s in ["-", "", " ", "all", "ai", "deck:d1", "web:w1", "deck:"] {
        let s = opt(s);
        let hits = know.search("words second", s, 3);
        let hits = many(hits.iter().map(|h| format!("{} {}", h.doc.path, h.offset)));
        out.push(format!("{} {} {hits}", cat.scoped(s).len(), know.list(s).len()));
    }
    for d in know.list(None).iter().take(6) {
        out.push(format!("{} {} {} {} {} {}", d.path, d.kind, d.scope, d.title, d.bytes, d.updated));
    }
    let reads =
        [("ai/SOUL.md", 0), ("ai/SOUL.md", 9), ("ai/SOUL.md", 900), ("ai/credentials.json", 0), ("../SOUL.md", 0)];
    for (at, from) in reads {
        out.push(or_null(know.read(at, from).map(|(d, page)| {
            format!("{} {} {} {} {}", d.title, page.from, or_null(page.next), page.total, page.text)
        })));
    }
    for (q, n) in [("words", 0), ("words", -4), ("words", 5), ("words", 900), ("!", 5), ("second line of", 200)] {
        let hits = know.search(q, None, n);
        let hits: Vec<String> = hits.iter().map(|h| format!("{} {} {}", h.doc.title, h.offset, h.line)).collect();
        out.push(format!("{} {}", hits.len(), sha(&hits.join("\n"))));
    }
    let first = [cat.shelf(Shelf::Webs, None), cat.docs[..2].to_vec()].concat();
    out.extend(cat.ordered(&first).iter().map(|d| d.path.clone()));
    out.push(or_null(cat.doc("ai/USER.md").map(|d| d.kind.title())));
    out.push(or_null(cat.doc("ai/x").map(said_doc)));
    out.extend(library_catalog::deck_paths("d/2"));
    out
}

fn search(input: &Value) -> Vec<String> {
    let at = |i: usize| format!("ai/guides/t{i}.md");
    let texts = steps(input, "texts").iter().enumerate().map(|(i, t)| (at(i), laid(t))).collect();
    let files = Kept { texts, cuts: words(input, "cuts").iter().map(|c| count(c)).collect() };
    let docs: Vec<LibraryDoc> = files
        .texts
        .iter()
        .map(|(at, _)| at.as_str())
        .chain(["ai/nowhere.md"])
        .map(|at| doc_of(at, LibraryKind::Guide))
        .collect();
    let (limit, stop) = (count(text(input, "limit")), int(text(input, "stop")));
    let mut out = Vec::new();
    for q in words(input, "of") {
        let Some(query) = LibraryQuery::parse(q) else {
            out.push("nothing".to_string());
            continue;
        };
        let (mut hits, mut asked) = (Vec::new(), 0);
        let mut cancelled = || {
            asked += 1;
            asked == stop
        };
        let n = library_search::walk(&files, &docs, &query, limit, &mut cancelled, &mut |h| {
            let ranges = many(h.ranges.iter().map(|(a, b)| format!("{a}..{}", b - 1)));
            hits.push(format!("{} {} {ranges} {}", h.doc.path, h.offset, h.line));
        });
        if hits.len() <= 12 {
            out.append(&mut hits);
        } else {
            out.extend_from_slice(&hits[..6]);
            out.push(sha(&hits.join("\n")));
        }
        out.push(format!("{n} {asked}"));
    }
    out
}

fn blocks(of: &[Block]) -> impl Iterator<Item = String> {
    of.iter().map(|b| format!("{} {}", b.offset, brief(&b.text)))
}

/// `ai-library`.
pub fn ai_library(input: &Value) -> Value {
    let counted = |k: LibraryKind, t: &str| library_catalog::count(&doc_of("x", k), t);
    match text(input, "op") {
        "catalog" => json!(catalog(input)),
        "words" => {
            let one = |t: String| format!("{} {}", library_catalog::words(&t), counted(LibraryKind::Guide, &t));
            steps(input, "of").iter().map(|p| one(laid(p))).collect()
        }
        "count" => words(input, "of").iter().flat_map(|t| KINDS.map(|k| counted(k, t))).collect(),
        "query" => {
            let one = |q: LibraryQuery| {
                let terms = q.terms.iter().map(|t| format!("Term(text={}, prefix={})", t.text, t.prefix));
                many(terms)
            };
            words(input, "of").iter().map(|q| or_null(LibraryQuery::parse(q).map(one))).collect()
        }
        "search" => json!(search(input)),
        "sections" => {
            let mut out = Vec::new();
            for t in steps(input, "of") {
                for s in library_sections::split(&laid(&t)) {
                    out.push(format!("{} {} {}", s.level, s.offset, s.title));
                    out.extend(blocks(&s.blocks));
                }
                out.push(".".to_string());
            }
            json!(out)
        }
        "own" => json!([
            library_catalog::AI.to_string(),
            library_catalog::DECK.to_string(),
            library_catalog::WEB.to_string(),
            library_catalog::MEMORY.to_string(),
            library_search::WINDOW.to_string(),
            library_search::MAX_HITS.to_string(),
            library_search::SHOWN.to_string(),
            library_search::MIN_LENGTH.to_string(),
            library_sections::BLOCK.to_string(),
        ]),
        "blocks" => {
            let whole = laid(&steps(input, "text")[0]);
            let mut out = Vec::new();
            for w in steps(input, "of") {
                out.extend(blocks(&library_sections::blocks(&whole, count(w[0]), count(w[1]))));
                out.push(".".to_string());
            }
            json!(out)
        }
        op => panic!("no such question {op}"),
    }
}

// ---- The app's MCP server --------------------------------------------------------------------------------------------

fn spec(name: &str, destructive: bool, read_only: bool) -> ToolSpec {
    let mut s = SchemaBuilder::default();
    s.string("deck_id", "The deck's id.", name == "drop");
    if read_only {
        s.integer("n", "How many.", false, None, None);
    }
    let what = format!("What \"{name}\" does, caf\u{e9} \u{2028} too.");
    ToolSpec { destructive, read_only, ..ToolSpec::new(name, &what, s.build(), ToolGroup::Look) }
}

/// The lists of tools a build may have.
fn lists() -> [Vec<ToolSpec>; 4] {
    let plain = |name| spec(name, false, false);
    [
        vec![plain("look"), spec("drop", true, false), plain("swap"), plain("show")],
        vec![plain("look"), spec("read", false, true)],
        Vec::new(),
        vec![spec("look", true, true), plain("swap")],
    ]
}

/// What a made-up tool answers: `swap` changes the list to the one its input names.
fn answer(c: &ToolUse, now: &mut usize) -> ToolResult {
    let asked = c.input.get("n").map(json::to_text).and_then(|n| kotlin::to_int_or_null(&n));
    let asked = asked.map(|n| usize::try_from(n).expect("a count"));
    if c.name == "swap" {
        *now = asked.unwrap_or(1);
    }
    let input = json::to_text(&Element::Object(c.input.clone()));
    let mut said = format!("{} {} {input} caf\u{e9} \"quoted\"\n", c.id, c.name);
    if let Some(n) = asked.filter(|_| c.name == "look") {
        said.push_str(&"\u{1d552}b".repeat(n));
    }
    let picture = |mime: &str, data: Option<&str>| Image {
        file: "a.png".to_string(),
        mime: mime.to_string(),
        width: 1,
        height: 1,
        data: data.map(str::to_string),
    };
    let mut out = ToolResult::new(&c.id, &c.name, &said);
    out.is_error = c.name == "drop";
    if c.name == "show" {
        out.pictures =
            vec![picture("image/png", Some("QUJD")), picture("image/png", None), picture("image/jpeg", Some(""))];
    }
    out
}

fn served(way: &str, asks: &[Vec<&str>]) -> Vec<String> {
    let known = way.contains('i');
    let icon = |src: &str, mime: &str, sizes: &[&str], theme: Option<&str>| McpIcon {
        src: src.to_string(),
        mime_type: mime.to_string(),
        sizes: sizes.iter().map(ToString::to_string).collect(),
        theme: theme.map(str::to_string),
    };
    let mut said = ServerWords { pictures: way.contains('p'), sessions: way.contains('s'), ..ServerWords::default() };
    if known {
        said.name = "Neue \"desk\"".to_string();
        said.version = "1.2.3".to_string();
        said.instructions = Some("Use the app.\nSay so.".to_string());
        said.icons = vec![
            icon("data:image/png;base64,AA==", "image/png", &["48x48", "96x96"], None),
            icon("https://example.org/i.svg", "image/svg+xml", &[], Some("dark")),
        ];
    }
    let (mut server, lists, mut now) = (McpServerCore::new(said), lists(), 0);
    let mut given: Vec<String> = Vec::new();
    let mut out = Vec::new();
    for ask in asks {
        let &[body, session, list] = ask.as_slice() else { panic!("three words") };
        if list != "-" {
            now = count(list);
        }
        let from = match session.strip_prefix('@') {
            _ if session == "-" => None,
            Some(k) => Some(given.get(count(k)).cloned().unwrap_or_default()),
            None => Some(session.to_string()),
        };
        if body == "forget" {
            server.forget(from.as_deref());
            out.push("forgotten".to_string());
            continue;
        }
        // Drawn in the app: here each its own.
        let fresh = 0x00ab_cdef_0123_4567 + u64::try_from(given.len()).expect("a count");
        let mut step = server.begin(body, from.as_deref(), &lists[now], || fresh);
        let McpReply { status, body, headers, events } = loop {
            match step {
                Step::Reply(reply) => break reply,
                Step::Call(call, waiting) => {
                    let answered = answer(&call, &mut now);
                    step = server.answered(*waiting, &answered, &lists[now]);
                }
            }
        };
        let headers: Vec<String> = headers
            .into_iter()
            .map(|(k, v)| {
                let (print, drawn) = v.split_once('-').expect("a session");
                let hex = (1..=16).contains(&drawn.len()) && drawn.bytes().all(|b| b.is_ascii_hexdigit());
                let line = format!("{k} {print} {hex}");
                given.push(v);
                line
            })
            .collect();
        let body = or_null(body);
        let body = if kotlin::length(&body) > 3000 { brief(&body) } else { body };
        out.push(format!("{status} {events} {} {body}", many(headers)));
    }
    out
}

/// `ai-mcp`.
pub fn ai_mcp(input: &Value) -> Value {
    match text(input, "op") {
        "talk" => json!(served(text(input, "way"), &steps(input, "asks"))),
        "crowd" => {
            let look = r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"look","arguments":{}}}"#;
            let one = r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"look","arguments":{}}}"#;
            let list = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;
            let names: Vec<[String; 2]> =
                (0..count(text(input, "of"))).map(|i| [format!("b{i}-1"), format!("c{i}-1")]).collect();
            let mut asks = vec![vec![look, "a-1", "0"], vec![list, "a-1", "-"], vec![look, "a-1", "-"]];
            for [b, c] in &names {
                asks.push(vec![list, b.as_str(), "-"]);
                asks.push(vec![one, c.as_str(), "-"]);
            }
            let before = asks.len();
            let after = steps(input, "after");
            asks.extend(after);
            json!(served("s", &asks).split_off(before))
        }
        "origins" => {
            let all = words(input, "of");
            all.into_iter().map(Some).chain([None]).map(|o| mcp::origin_allowed(o).to_string()).collect()
        }
        "tokens" => {
            let all = steps(input, "of");
            let asked = all.iter().map(|w| (Some(w[0]), w[1])).chain([(None, "abc"), (None, "")]);
            asked.map(|(h, t)| mcp::authorised(h, t).to_string()).collect()
        }
        "own" => json!([
            mcp::SESSION_HEADER.to_string(),
            mcp::SESSIONS.to_string(),
            json::to_text(&Element::Object(mcp::list_changed())),
            mcp::STALE_WORDS.to_string(),
            many(mcp::VERSIONS),
            mcp::PARSE_ERROR.to_string(),
            mcp::INVALID_REQUEST.to_string(),
            mcp::METHOD_NOT_FOUND.to_string(),
            mcp::INVALID_PARAMS.to_string(),
            compaction::RESULT_CAP.to_string(),
            mcp::list_print(&Object::default()),
        ]),
        op => panic!("no such question {op}"),
    }
}

// ---- The command-line apps -------------------------------------------------------------------------------------------

fn launched(l: CliLaunch) -> Value {
    let env = l.env.into_iter().map(|(k, v)| format!("{k}={v}"));
    l.args.into_iter().chain(["<".to_string(), l.stdin]).chain(env).collect()
}

fn heard(e: &BackendEvent) -> String {
    match e {
        BackendEvent::TextDelta(t) => format!("says {t}"),
        BackendEvent::ReasoningDelta(t) => format!("thinks {t}"),
        BackendEvent::ToolSeen { name, summary } => format!("ran {name}: {summary}"),
        BackendEvent::Status(t) => format!("is {t}"),
        BackendEvent::Session(id) => format!("session {id}"),
        BackendEvent::Finished { stop, turn, usage: used, text, served } => {
            assert!(turn.is_none(), "the app keeps its own turns");
            format!("finished {} null {} [{served}] {text}", stop.name(), or_null(used.as_ref().map(usage)))
        }
        BackendEvent::Failed { message, auth, retryable } => format!("failed {auth} {retryable} {message}"),
        BackendEvent::Delivered(_) => "delivered".to_string(),
        BackendEvent::AsksToWait(seconds) => format!("asks for {seconds}"),
        BackendEvent::PaidByKey(by_key) => format!("paid by a key: {by_key}"),
        BackendEvent::Begun(u) => format!("begun {}", usage(u)),
        BackendEvent::Taken(left) => format!("taken but {left}"),
        BackendEvent::Spent(u) => format!("spent {}", usage(u)),
        BackendEvent::Lost { usage: u, .. } => format!("lost {}", or_null(u.as_ref().map(usage))),
    }
}

fn turn(w: &[&str]) -> ChatTurn {
    let said = || Part::of_text(w[1]);
    let seen = |t: &str| Part::Context(Context { text: t.to_string() });
    let (role, parts) = match w[0] {
        "P" => (Role::User, vec![seen("a page"), said()]),
        "A" => (Role::Assistant, vec![Part::Reasoning(Reasoning { text: "hm".to_string() }), said()]),
        "AA" => (Role::Assistant, vec![said(), said()]),
        "T" => (Role::User, vec![Part::ToolResult(ToolResult::new("t", "look", w[1]))]),
        "S" | "K" => (Role::User, vec![said()]),
        "Q" | "QK" => (Role::User, queued::turn(&[Queued { text: w[1].to_string() }], 0).parts),
        _ => (Role::User, vec![seen(w[1])]),
    };
    let by = if w[0] == "S" { "app:crew" } else { "" }.to_string();
    ChatTurn { by, taken: w[0].ends_with('K'), ..ChatTurn::new(role, parts, 0) }
}

fn web(w: CliWeb) -> String {
    format!("CliWeb(search={}, fetch={})", w.search, w.fetch)
}

/// Whose web is in a turn's hands, by its provider, what it is offered and whether it is open.
fn web_held(input: &Value) -> Value {
    let mut out = Vec::new();
    for m in words(input, "makers") {
        for o in words(input, "of") {
            let names: Vec<&str> = o.split(' ').collect();
            out.extend([false, true].map(|on| format!("{m} {on} {o}: {}", CliWeb::in_hands(m, &names, on))));
        }
    }
    json!(out)
}

/// What is carried into a conversation begun again, what was never heard, and what is marked as taken.
fn carry(input: &Value) -> Value {
    let history: Vec<ChatTurn> = steps(input, "history").iter().map(|w| turn(w)).collect();
    let mut said = vec![cli::carried(&history, text(input, "message"), count(text(input, "cap")))];
    said.extend(cli::unheard(&history).iter().map(|t| t.text()));
    for left in 0..3 {
        let mut marked = history.clone();
        cli::taken(&mut marked, left);
        said.push(marked.iter().map(|t| if t.taken { 't' } else { '-' }).collect());
    }
    let mut placed = history;
    cli::answered(&mut placed, ChatTurn::new(Role::Assistant, vec![Part::of_text("so far")], 0));
    let brief = |t: &ChatTurn| {
        let first = |s: &str| s.chars().take(6).collect::<String>();
        format!("{}/{}", first(kotlin::trim(&t.text())), first(&t.person_text()))
    };
    said.push(placed.iter().map(brief).collect::<Vec<_>>().join(" "));
    json!(said)
}

/// What a command-line app was written and has not begun on, a step at a time.
fn unread(input: &Value) -> Value {
    let mut unread = CliUnread::of(input["first"].as_str().unwrap_or_default());
    let told = |s: &Vec<&str>| {
        let now = i64::from(int(s[1]));
        if s[0] == "w" {
            unread.written(s.get(4).unwrap_or(&""), now);
            return "-".to_string();
        }
        // Said back, by what each was written under.
        if s[0] == "b" {
            unread.said_back(&s[4..].iter().map(ToString::to_string).collect::<Vec<_>>());
            return format!("{} left", unread.left());
        }
        let of = |n: &str| usize::try_from(int(n)).expect("a count");
        or_null(unread.line(of(s[2]), of(s[3]), s[0] == "call", now).map(|left| left.to_string()))
    };
    steps(input, "script").iter().map(told).collect()
}

/// Claude Code's lines, one at a time, and what is known at their end.
fn claude_said(input: &Value) -> Value {
    let mut s = if input["goesOn"] == true { ClaudeStream::that_goes_on() } else { ClaudeStream::default() };
    let lines = words(input, "lines");
    let mut out: Vec<String> = Vec::new();
    for line in &lines {
        let told = many(s.line(line).iter().map(heard));
        out.push(told + if s.begun() { " begun" } else { "" });
    }
    if input["whole"] == true {
        out.push(format!("said back {} answers {:?}", s.said_back().join(" "), s.tool_answers()));
    }
    let used = or_null(s.used().map(usage));
    out.push(format!(
        "{} {} used {used} steps {} turnings {} calls {}",
        or_null(s.finished().map(heard)),
        s.model_served(),
        s.steps(),
        s.turnings(),
        s.calls()
    ));
    json!(out)
}

/// `ai-cli`.
pub fn ai_cli(input: &Value) -> Value {
    let own = || CliWeb { search: text(input, "search") == "true", fetch: text(input, "fetch") == "true" };
    match text(input, "op") {
        "claude-launch" => {
            let picture = |w: &Vec<&str>| Image {
                file: "a".to_string(),
                mime: w[0].to_string(),
                width: 1,
                height: 1,
                data: opt(w[1]).map(str::to_string),
            };
            let run = ClaudeRun {
                program: "claude",
                system_file: "/s.md",
                mcp_file: "/m.json",
                model: text(input, "model"),
                effort: text(input, "effort"),
                resume: opt(text(input, "resume")),
                web: own(),
                max_turns: opt(text(input, "turns")).map(int),
                stream_input: text(input, "stream") == "true",
                name: input["name"].as_str().unwrap_or_default(),
            };
            let pictures: Vec<Image> = steps(input, "pictures").iter().map(picture).collect();
            launched(run.launch(text(input, "prompt"), &pictures))
        }
        "codex-launch" => {
            let run = CodexRun {
                program: "codex",
                work_dir: "/work",
                mcp_url: "http://127.0.0.1:5/mcp",
                token: "a token",
                model: text(input, "model"),
                effort: text(input, "effort"),
                resume: opt(text(input, "resume")),
                image_files: words(input, "pictures").iter().map(ToString::to_string).collect(),
                web: own(),
            };
            launched(run.launch(text(input, "prompt")))
        }
        "claude" => claude_said(input),
        "codex" => {
            let mut s = CodexStream::default();
            let lines = words(input, "lines");
            let mut out: Vec<String> = lines.iter().map(|l| many(s.line(l).iter().map(heard))).collect();
            out.push(format!("{} steps {}", or_null(s.finished().as_ref().map(heard)), s.steps()));
            if input["whole"] == true {
                out.push(format!("rounds {} answers {:?}", s.rounds(), s.tool_answers()));
            }
            json!(out)
        }
        "cli-unread" => unread(input),
        "claude-login" => words(input, "of").iter().map(|t| or_null(claude::logged_in(t))).collect(),
        "codex-login" => steps(input, "of").iter().map(|w| codex::logged_in(int(w[0]), w[1]).to_string()).collect(),
        "failures" => words(input, "of")
            .iter()
            .map(|m| format!("{} {}", claude::looks_like_auth(m), cli::lost_session(Some(m))))
            .chain([cli::lost_session(None).to_string()])
            .collect(),
        "web" => {
            let mut out = Vec::new();
            for offer in words(input, "of") {
                let names: Vec<&str> = offer.split(' ').collect();
                for on in [false, true] {
                    let tools = names.iter().map(|n| spec(n, false, false)).collect();
                    let mut request = TurnRequest::new("s", Vec::new(), tools);
                    request.server_web = on;
                    out.push(web(CliWeb::for_turn(&request)));
                }
                out.push(web(CliWeb::offered(&names)));
            }
            out.push(web(CliWeb::default()));
            json!(out)
        }
        "web-itself" => words(input, "of").iter().map(|m| format!("{m}: {}", CliWeb::by_itself(m))).collect(),
        "web-held" => web_held(input),
        "config" => {
            let all = steps(input, "of");
            let mut out: Vec<String> = all.iter().map(|w| claude::mcp_config(w[0], w[1])).collect();
            out.extend([cli::MCP_NAME, cli::CLAUDE_PREFIX, codex::TOKEN_ENV].map(str::to_string));
            out.extend([claude::TOOL_WAIT_MS.to_string(), cli::CAP.to_string(), cli::summarise(None)]);
            json!(out)
        }
        "carry" => carry(input),
        op => panic!("no such question {op}"),
    }
}
