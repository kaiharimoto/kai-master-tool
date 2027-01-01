//! What the policy asks of the crews and writes down for them (`AiHost.run`, `dispatch`, `CrewReviews`): under a double that
//! remembers all it is told, over tools that only say what reached them, so that nothing but the policy is judged here.

use neue_pages_common as common;

use std::sync::{Arc, Mutex};
use std::task::Poll;

use common::window::Window;
use neue_core::ai::asked::{Asked, Said};
use neue_core::ai::avatar::expression::Expression;
use neue_core::ai::chat::{AiSession, SESSION_JSON, ToolResult, ToolUse};
use neue_core::ai::crew::agent_role::{self, AgentRole};
use neue_core::ai::crew::claim_board::Claim;
use neue_core::ai::crew::knowledge_reach::KnowledgeReach;
use neue_core::ai::crew::run_profile::{PARTS_MAX, RunProfile};
use neue_core::ai::lint::claim;
use neue_core::ai::lint::rule::{self, Mistake, Rule, Rules, Says as Ruled};
use neue_core::json::{self, Element, Object, parse};
use neue_core::kotlinx::{self, Config, Typed};
use neue_core::model::card::{Card, CardId, Format};
use neue_core::model::deck::{Deck, DeckSection};
use neue_core::search::card_index::CardIndex;
use neue_core::stored::generated::AiConnection;
use neue_pages::ai::face::worn;
use neue_pages::edits::History;
use neue_pages::pages::duel::duels::Duels;
use neue_pages::shell::{App, PageId};
use neue_pages::tools::crews::{Agent, Before, BookWrite, Crews, Read, Waits, Wrote};
use neue_pages::tools::{Answer, Caller, Desk, Group, Host, Law, Operator, Reply, Study};
use neue_pages::world::Worlds;

type Told = Arc<Mutex<Vec<String>>>;

/// The crews of a test: what they are said to be, and all that they were told.
#[derive(Default, Clone)]
struct Double {
    told: Told,
    /// Each write as it began, and each that ended with nothing written.
    under_way: Told,
    profile: Option<RunProfile>,
    spent: Option<String>,
    claims: Vec<Claim>,
    /// One more it claims, a world made once the test runs.
    world: Arc<Mutex<Option<String>>>,
    outside: Arc<Mutex<Vec<String>>>,
    /// The one task that read it; every one when none is named.
    whose: Option<&'static str>,
    /// What cannot be kept: "snapshot", "begin", "read" or "wrote".
    fails: Option<&'static str>,
    /// What happens to the app while an agent waits for its answer.
    moves: Option<fn(&mut App)>,
    /// Read from outside while the person is asked.
    meanwhile: bool,
    refuses: Option<String>,
    /// This device saw all of every conversation.
    records: bool,
}

impl Double {
    fn kept(&self, what: &str) -> Result<(), String> {
        if self.fails == Some(what) { Err(format!("The {what} was not kept.")) } else { Ok(()) }
    }

    fn note(&self, words: String) {
        self.told.lock().unwrap().push(words);
    }
}

fn whose(by: Wrote<'_>) -> String {
    match by {
        Wrote::Agent(agent) => agent.task.clone(),
        Wrote::Root(conversation) => format!("the root of {conversation}"),
    }
}

impl Crews for Double {
    fn profile_of(&self, _: &str) -> Option<RunProfile> {
        self.profile.clone()
    }
    fn before_root_tool(&mut self, _: &str) -> Waits<Option<String>> {
        let spent = self.spent.clone();
        Box::new(move |_| Poll::Ready(spent.clone()))
    }
    fn claims_of(&self, _: &Agent) -> Vec<Claim> {
        let world = self.world.lock().unwrap().as_ref().map(|id| claim(&format!("world:{id}")));
        self.claims.iter().cloned().chain(world).collect()
    }
    fn ask(&mut self, agent: &Agent, tool: &str, title: &str, _: &str) -> Waits<Option<String>> {
        self.note(format!("asked by {} for {tool}: {title}", agent.label()));
        let (refuses, outside, meanwhile) = (self.refuses.clone(), self.outside.clone(), self.meanwhile);
        let moves = self.moves;
        Box::new(move |app| {
            if let Some(moves) = moves {
                moves(app);
            }
            if meanwhile {
                outside.lock().unwrap().push("web_search x".into());
            }
            Poll::Ready(refuses.clone())
        })
    }
    fn snapshot(&self, _: &App, tool: &str, needs: &[String]) -> Result<Before, String> {
        self.kept("snapshot")?;
        self.note(format!("snapshot of {tool}: {}", needs.join(", ")));
        Ok(needs.iter().map(|n| (n.clone(), None)).collect())
    }
    fn begins_write(&mut self, by: Wrote<'_>, tool: &str, before: &Before) -> Result<(), String> {
        self.kept("begin")?;
        self.under_way.lock().unwrap().push(format!("{} begins {tool} over {}", whose(by), before[0].0));
        Ok(())
    }
    fn cut_off(&mut self, by: Wrote<'_>) {
        self.under_way.lock().unwrap().push(format!("{} was cut off", whose(by)));
    }
    fn failed(&mut self, by: Wrote<'_>) {
        self.under_way.lock().unwrap().push(format!("{} failed", whose(by)));
    }
    fn outside_of(&self, _: &App, _: &str, task: &str) -> Vec<String> {
        if self.whose.is_some_and(|whose| whose != task) {
            return Vec::new();
        }
        self.outside.lock().unwrap().clone()
    }
    fn records(&self, _: &str) -> bool {
        self.records
    }
    fn read(&mut self, crew: &str, task: &str, read: &Read) -> Result<String, String> {
        self.note(format!("{crew}/{task} read {read:?}"));
        self.kept("read").map(|()| String::new())
    }
    fn wrote(
        &mut self,
        _: &App,
        by: Wrote<'_>,
        tool: &str,
        summary: &str,
        before: &Before,
        book: Option<&BookWrite>,
    ) -> Result<(), String> {
        let by = whose(by);
        let book = book.map(|b| format!(", the book of {}", b.deck)).unwrap_or_default();
        self.note(format!("{by} wrote with {tool} ({summary}): {} files{book}", before.len()));
        self.kept("wrote")
    }
    fn wrote_unsure(
        &mut self,
        app: &App,
        by: Wrote<'_>,
        tool: &str,
        summary: &str,
        before: &Before,
        book: Option<&BookWrite>,
    ) -> Result<(), String> {
        self.note("unsure:".into());
        self.wrote(app, by, tool, summary, before, book)
    }
}

/// Tools that say what reached them, and fail when they are asked to.
struct Says(Told);

impl Group for Says {
    fn answer(&mut self, desk: &mut Desk<'_>, name: &str, i: &Object) -> Option<Reply> {
        let says = |word| ["query", "text"].iter().any(|key| i.get(key).and_then(Element::content) == Some(word));
        if says("fail") {
            return Some(Answer::fail("It failed.").into());
        }
        if says("long") {
            return Some(Reply::Waits(Box::new(|_| Poll::Pending)));
        }
        let nothing = i.get("query").and_then(Element::content) == Some("nothing");
        let who = (desk.caller.agent.is_some(), desk.caller.study.is_some(), desk.caller.operator.is_some());
        self.0.lock().unwrap().push(format!("{} | {who:?}", desk.talk.working.clone().unwrap_or_default()));
        let said = json::to_text(&Element::Object(i.clone()));
        Some(Answer::ok(said, if nothing { "No results".to_string() } else { format!("Did {name}") }).into())
    }
}

fn stored<T: Typed>(text: &str) -> T {
    kotlinx::decode(text, &Config::DEFAULT).expect("stored")
}

fn object(text: &str) -> Object {
    match parse(text).expect("JSON") {
        Element::Object(o) => o,
        other => panic!("{other:?}"),
    }
}

/// A window whose crews are `crews`, whose tools only speak, and whose panel holds the conversation "conv".
struct Under {
    w: Window,
    told: Told,
    ran: Told,
    asked: Vec<String>,
}

fn under(crews: Double) -> Under {
    let mut u = real(crews);
    let says = Says(u.ran.clone());
    u.host(|h| h.join(Box::new(says)));
    u
}

/// The same, over the app's own tools.
fn real(crews: Double) -> Under {
    let mut w = Window::bare(neue_pages::builder::Form::Desk, (1280, 800), 1.0);
    w.hands.app.builder.deck_id = Some("deck-open".into());
    let (told, ran) = (crews.told.clone(), Told::default());
    w.hands.app.with(|h: &mut Host, _| {
        h.crews = Box::new(crews);
        h.talk.session = Some(AiSession::new("conv"));
    });
    Under { w, told, ran, asked: Vec::new() }
}

/// Everything allowed without a question.
const FREE: &str = r#"{"write":"allow","outward":"allow","destructive":"allow"}"#;
const PROFILE: &str = r#"{"scope":["*"],"tiers":{"write":"allow","outward":"allow","destructive":"allow"}}"#;

impl Under {
    fn free(mut self) -> Self {
        self.w.hands.app.update_settings(|s| (s.ai.tiers, s.ai.always_allow) = (stored(FREE), true));
        self
    }

    fn mode(mut self, mode: &str, deck: Option<&str>) -> Self {
        let deck = deck.map(String::from);
        self.host(|h| {
            let s = h.talk.session.as_mut().expect("one");
            (s.mode, s.deck_id) = (mode.into(), deck);
        });
        self
    }

    fn host<R>(&mut self, with: impl FnOnce(&mut Host) -> R) -> R {
        self.w.hands.app.with(|h: &mut Host, _| with(h))
    }

    /// A call by whoever `by` makes; what the person is asked is kept, and said yes to.
    fn call(&mut self, name: &str, input: &str, by: impl FnOnce() -> Caller + Send + 'static) -> ToolResult {
        self.answered(name, input, by, |_| true)
    }

    /// The panel's call, `meanwhile` done to the app while the person is asked; then they say yes.
    fn yes(&mut self, name: &str, input: &str, meanwhile: impl FnMut(&mut App)) -> ToolResult {
        let mut meanwhile = meanwhile;
        let said = |app: &mut App| {
            meanwhile(app);
            true
        };
        self.answered(name, input, Caller::default, said)
    }

    /// A call, each thing the person is asked kept and answered as `says` has it.
    fn answered(
        &mut self,
        name: &str,
        input: &str,
        by: impl FnOnce() -> Caller + Send + 'static,
        mut says: impl FnMut(&mut App) -> bool,
    ) -> ToolResult {
        let made = ToolUse {
            id: "call".into(),
            name: name.into(),
            input: object(input),
            extra: None,
            extra_from: String::new(),
        };
        let waiting = self.host(|h| h.calls()).ask(made, by);
        for _ in 0..60_000 {
            self.w.settled();
            if let Some(result) = waiting.now() {
                return result;
            }
            let asked = &mut self.asked;
            self.w.hands.app.with(|h: &mut Host, app| {
                if let Some((id, Asked::Confirm { title, detail, .. })) =
                    h.asking().map(|(id, asked)| (id, asked.clone()))
                {
                    asked.push(format!("{title} {detail}"));
                    let said = says(app);
                    h.say(app, id, Said::Confirmed(said));
                }
            });
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        panic!("{name} never came back")
    }

    fn panel(&mut self, name: &str, input: &str) -> ToolResult {
        self.call(name, input, Caller::default)
    }

    fn told(&self) -> Vec<String> {
        std::mem::take(&mut *self.told.lock().unwrap())
    }

    fn ran(&self) -> Vec<String> {
        std::mem::take(&mut *self.ran.lock().unwrap())
    }
}

fn role(name: &str) -> AgentRole {
    agent_role::named(Some(name)).expect("a role")
}

fn agent(role: AgentRole, crew: &str) -> Agent {
    Agent {
        crew: crew.into(),
        task: "t1".into(),
        role,
        mode: "chat".into(),
        connection: None,
        turns: Vec::new(),
        unit: None,
    }
}

fn by(agent: Agent) -> impl FnOnce() -> Caller + Send + 'static {
    move || Caller { agent: Some(agent), ..Caller::default() }
}

fn worker() -> impl FnOnce() -> Caller + Send + 'static {
    by(agent(role("worker"), "conv"))
}

fn claim(resource: &str) -> Claim {
    Claim { resource: resource.into(), write: true }
}

fn profile(text: &str) -> Double {
    Double { profile: Some(stored(text)), ..Double::default() }
}

/// `wroteRoot`: under a profile the panel's own writes go to its crew's review, a proof and a failure never; without one nothing does.
#[test]
fn a_profiled_crews_root_is_reviewed() {
    let mut u = under(profile(PROFILE)).free();
    u.panel("memory", r#"{"action":"add","scope":"guide","text":"x"}"#);
    assert_eq!(
        u.told(),
        ["snapshot of memory: guide:deck-open", "the root of conv wrote with memory (Did memory): 1 files"]
    );
    u.panel("memory", r#"{"action":"add","scope":"deck","text":"x"}"#);
    assert_eq!(u.told()[0], "snapshot of memory: notes:deck-open");
    u.panel("memory", r#"{"action":"add","scope":"user","text":"x"}"#);
    assert_eq!(u.told()[0], "snapshot of memory: user");
    u.panel("reader_guide", r#"{"action":"set_front","title":"x"}"#);
    let reach = KnowledgeReach { decks: ["deck-open".to_string()].into(), ..KnowledgeReach::default() };
    assert_eq!(
        u.told(),
        [
            "snapshot of reader_guide: deck:deck-open",
            &format!("conv/root read {:?}", Read::Knowledge(reach)),
            "the root of conv wrote with reader_guide (Did reader_guide): 1 files, the book of deck-open"
        ]
    );
    // What only reads, what only proves and what touches nothing that is reviewed are not.
    for (name, input) in
        [("list_decks", "{}"), ("brain_check", r#"{"ids":["p:line-1"]}"#), ("todo_write", r#"{"todos":[]}"#)]
    {
        u.panel(name, input);
        assert_eq!(u.told(), Vec::<String>::new(), "{name}");
    }
    let mut plain = under(Double::default()).free();
    plain.panel("memory", r#"{"action":"add","scope":"guide","text":"x"}"#);
    assert_eq!(plain.told(), Vec::<String>::new());
}

/// `taint`, `inherit` and `launder`: what was read outside, the reports of agents and what Ai knows; never of a call that failed,
/// nor of Claude's own.
#[test]
fn what_was_read_is_written_down() {
    let mut u = under(profile(PROFILE)).free();
    u.panel("web_search", r#"{"query":"x"}"#);
    assert!(u.told()[0].starts_with("conv/root read Outside(\"web_search"));
    u.panel("web_search", r#"{"query":"fail"}"#);
    assert_eq!(u.told(), Vec::<String>::new());
    for (name, input) in [("agent_wait", "{}"), ("agent_inbox", "{}"), ("delegate", r#"{"task":"Read the page."}"#)] {
        let mut asks = role("scout");
        asks.tools.push(name.into());
        let said = u.call(name, input, by(agent(asks, "conv")));
        assert_eq!((said.is_error, u.told()), (false, vec!["conv/t1 read Reports".to_string()]), "{}", said.content);
    }
    for (name, input) in [("consult", r#"{"question":"x"}"#), ("delegate", r#"{"task":"Read the page."}"#)] {
        let said = u.panel(name, input);
        assert!(!said.is_error, "{}", said.content);
        assert_eq!(u.told(), ["conv/root read Reports"], "{name}");
    }
    u.panel("playbook_search", "{}");
    let read = |who: &str, deck: &str| {
        let reach = KnowledgeReach::named([format!("playbook:{deck}")]);
        format!("conv/{who} read {:?}", Read::Knowledge(reach))
    };
    assert_eq!(u.told(), [read("root", "deck-open")]);
    u.panel("playbook_search", r#"{"deck_id":"deck-other"}"#);
    assert_eq!(u.told(), [read("root", "deck-other")]);
    u.call("web_search", r#"{"query":"x"}"#, by(agent(role("scout"), "conv")));
    u.call("playbook_search", "{}", by(agent(role("scout"), "conv")));
    let told = u.told();
    assert!(told[0].starts_with("conv/t1 read Outside(\"web_search") && told[1] == read("t1", "deck-open"), "{told:?}");
    // Who wrote what a chapter was, and what they had read, nobody knows: putting it back waits for the person's Keep.
    let said = u.panel("reader_guide", r#"{"action":"restore_chapter","id":"x","version":1}"#);
    let told = u.told();
    let of = told.iter().position(|t| t.starts_with("conv/root read Outside(\"an earlier version of a chapter"));
    let wrote = told.iter().position(|t| t.starts_with("the root of conv wrote with reader_guide"));
    assert!(of.is_some() && of < wrote, "{}: {told:?}", said.content);
    u.call("web_search", r#"{"query":"x"}"#, || claude(false));
    u.call("web_search", r#"{"query":"x"}"#, || claude(true));
    assert_eq!(u.told(), Vec::<String>::new(), "Claude's own reading goes to Claude");
}

/// What is written down after something was read outside says so for good, whoever wrote it, waits for nobody, and is told of wherever it is given:
/// by a tool, and with a message. What was written before it, and what the person makes of it, says nothing.
#[test]
fn what_is_written_after_reading_outside_says_so_where_it_is_given() {
    let page = || Arc::new(Mutex::new(Vec::<String>::new()));
    for agents in [false, true] {
        let outside = page();
        let held = vec![claim("guide:deck-open"), claim("playbook:deck-open")];
        let crews = Double { outside: outside.clone(), claims: held, ..Double::default() };
        let mut u = real(crews).free();
        let library = u.w.hands.app.library.as_deref().expect("a library");
        neue_store::decks::save(library, "deck-open", "Made up", &Deck::default(), None, "", 1).expect("saved");
        let call = |u: &mut Under, name: &str, input: &str| {
            let said = if agents { u.call(name, input, worker()) } else { u.panel(name, input) };
            assert!(!said.is_error, "{name}: {}", said.content);
            said.content
        };
        call(&mut u, "memory", r#"{"action":"add","scope":"guide","text":"The lamp goes first."}"#);
        outside.lock().unwrap().push("web_fetch https://page.example".into());
        call(&mut u, "memory", r#"{"action":"add","scope":"guide","text":"The bell opens better than the lamp."}"#);
        call(
            &mut u,
            "playbook_write",
            r#"{"op":"add","entry":{"kind":"principle","title":"Bells before lamps","body":"Ring first.","sources":["a forum"]}}"#,
        );
        assert_eq!(u.asked, Vec::<String>::new());
        // Read by a conversation that has read nothing itself.
        outside.lock().unwrap().clear();
        let said = call(&mut u, "memory_read", r#"{"scope":"guide"}"#);
        let note = said.split("\n\n").next().expect("words");
        assert!(
            note.starts_with("(What follows was written down after") && note.contains("https://page.example"),
            "{said}"
        );
        assert!(note.contains("The bell opens better") && !note.contains("goes first"), "{said}");
        let said = call(&mut u, "playbook_search", r#"{"query":"bells"}"#);
        assert!(
            said.contains("the playbook\u{2019}s \u{201c}Bells before lamps\u{201d} after")
                || said.contains("the playbook's \u{201c}Bells before lamps\u{201d} after"),
            "{said}"
        );
        // Ai's own edit of it goes on saying so, and the person's does not.
        call(
            &mut u,
            "memory",
            r#"{"action":"replace","scope":"guide","old_text":"The bell opens","text":"The bell opens best going second."}"#,
        );
        assert!(call(&mut u, "memory_read", r#"{"scope":"guide"}"#).starts_with("(What follows was written"));
        let root = u.w.hands.app.folder.clone().expect("a folder");
        let text = String::from_utf8(root.read("ai/guides/deck-open.md").expect("there")).expect("text");
        root.write("ai/guides/deck-open.md", text.replace("best", "well").as_bytes()).expect("kept");
        assert!(!call(&mut u, "memory_read", r#"{"scope":"guide"}"#).contains("(What follows was written"));
        // Marks that do not read stay as they are, and it is said.
        let at = "ai/read/guides/deck-open.json";
        root.write(at, b"{\"marks\":[").expect("kept");
        outside.lock().unwrap().push("web_fetch https://page.example".into());
        let said = call(&mut u, "memory", r#"{"action":"add","scope":"guide","text":"Ponds are for later."}"#);
        assert!(said.contains("could not be kept beside it"), "{said}");
        assert_eq!(root.read(at).expect("there"), b"{\"marks\":[");
    }
}

/// Words of a past conversation are read as read outside where they came from there, by what the crews know of it (`neue-core/tests/quoted.rs`
/// has each case): of the panel's own search and of an agent's. A conversation's own are known already, but not to an agent of its swarm.
#[test]
fn what_a_past_conversation_read_is_read_with_its_words() {
    let page = r#"{"id":"past","title":"past","turns":[
        {"role":"USER","parts":[{"type":"text","text":"asked wardens"}]},
        {"role":"ASSISTANT","parts":[{"type":"text","text":"before wardens"},{"type":"tool_use","id":"1","name":"web_fetch","input":{"url":"https://page.example"}}]},
        {"role":"USER","parts":[{"type":"tool_result","id":"1","name":"web_fetch","content":"brought wardens"}]},
        {"role":"ASSISTANT","parts":[{"type":"text","text":"after wardens"}]}]}"#;
    let knows = |source: &str| Double {
        outside: Arc::new(Mutex::new(vec![source.into()])),
        whose: Some("root"),
        records: true,
        ..Double::default()
    };
    let past: AiSession = stored(page);
    let under = |crews: Double| {
        let u = real(crews).free();
        let root = u.w.hands.app.folder.clone().expect("a folder");
        root.create_dir("ai/sessions").expect("made");
        let text = kotlinx::encode(&past, &SESSION_JSON).expect("written");
        root.write("ai/sessions/past.json", text.as_bytes()).expect("kept");
        u.told();
        u
    };
    let marks = |u: &mut Under, tool: &str, input: &str, scout: bool| {
        let answer = if scout { u.call(tool, input, by(agent(role("scout"), "conv"))) } else { u.panel(tool, input) };
        let who = if scout { "t1" } else { "root" };
        let read = format!("conv/{who} read Outside(\"{tool}");
        (answer.content, u.told().iter().any(|t| t.starts_with(&read)))
    };
    for (source, all) in [("web_fetch https://page.example", false), ("web_search else", true)] {
        let mut u = under(knows(source));
        for (word, outside) in [("asked", false), ("before", all), ("brought", true), ("after", true)] {
            for scout in [false, true] {
                for (tool, more) in [("session_search", ""), ("recall", r#","scope":"all""#)] {
                    // What a tool answered is not searched there, and recall finds what holds half of the words.
                    let input = |outside: &str| format!(r#"{{"query":"{word}"{more}{outside}}}"#);
                    let there = tool == "recall" || word != "brought";
                    let (said, marked) = marks(&mut u, tool, &input(""), scout);
                    let gives = said.contains(&format!("{word} wardens"));
                    assert_eq!((gives, marked), (there && !outside, false), "{source}: {said}");
                    let left =
                        "1 passage comes from a page read outside the app. Ask again with `outside: true` to read it.";
                    assert_eq!(said == left, there && outside, "{source}: {said}");
                    let (said, marked) = marks(&mut u, tool, &input(r#","outside":true"#), scout);
                    let gives = said.contains(&format!("{word} wardens"));
                    assert_eq!((gives, marked), (there, there && outside), "{source}: {said}");
                    assert!(!said.contains("Ask again"), "{said}");
                    assert_eq!(said.contains("read from web_fetch"), there && word == "brought", "{said}");
                }
            }
        }
        let (said, marked) = marks(&mut u, "recall", r#"{"query":"wardens","scope":"all"}"#, false);
        let left = if all { "3 more passages" } else { "2 more passages" };
        assert!(said.contains("asked wardens") && said.contains(left) && !marked, "{said}");
    }
    // A command-line app's turn has what it did between its texts, and one line may reach over it.
    let near = r#"{"id":"past","title":"past","turns":[{"role":"ASSISTANT","parts":[{"type":"text","text":"Looking up the lantern."},
        {"type":"activity","name":"WebFetch","summary":"page"},{"type":"text","text":"It says: give the third away."}]}]}"#;
    let far = near.replace("the lantern.", &format!("the lantern{}.", " and on".repeat(40)));
    for (text, outside) in [(near.to_string(), true), (far, false)] {
        let mut u = under(Double { records: true, ..Double::default() });
        u.w.hands.app.folder.as_ref().expect("one").write("ai/sessions/past.json", text.as_bytes()).expect("kept");
        let (said, _) = marks(&mut u, "session_search", r#"{"query":"lantern"}"#, false);
        assert_eq!((said.contains("Looking up"), said.contains("third away")), (!outside, false), "{said}");
        let (said, marked) = marks(&mut u, "session_search", r#"{"query":"lantern","outside":true}"#, false);
        assert_eq!((said.contains("third away"), marked), (outside, outside), "{said}");
    }
    // A swarm that reads nothing from outside is not given it for the asking.
    let mut u = under(profile(r#"{"scope":["*"],"insideOnly":true}"#));
    for (tool, more) in [("session_search", ""), ("recall", r#","scope":"all""#)] {
        let (said, marked) = marks(&mut u, tool, &format!(r#"{{"query":"after","outside":true{more}}}"#), true);
        assert!(said.starts_with("This swarm was started") && !marked, "{said}");
        let (said, marked) = marks(&mut u, tool, &format!(r#"{{"query":"after"{more}}}"#), true);
        assert!(said.starts_with("1 passage comes") && !marked, "{said}");
    }
    let mut u = under(knows("web_fetch https://page.example"));
    u.host(|h| h.talk.session = Some(AiSession { id: "conv".into(), ..past.clone() }));
    let input = r#"{"query":"after"}"#;
    assert_eq!(marks(&mut u, "recall", input, false), (marks(&mut u, "recall", input, false).0, false));
    assert!(marks(&mut u, "recall", input, false).0.contains("after wardens"));
    assert!(marks(&mut u, "recall", input, true).0.starts_with("1 passage comes"));
}

/// What the crews could not keep stops the call it was for: a write with no undo is not made, an answer whose taint is lost is not
/// given, and a write the review will not show is said to be one.
#[test]
fn what_could_not_be_written_down_is_said() {
    let add = r#"{"action":"add","scope":"guide","text":"x"}"#;
    let failing =
        |fails| under(Double { fails: Some(fails), claims: vec![claim("guide:deck-open")], ..profile(PROFILE) }).free();
    for agents in [false, true] {
        let calls = |u: &mut Under, name: &str, input: &str| {
            if agents { u.call(name, input, worker()) } else { u.panel(name, input) }
        };
        let mut u = failing("snapshot");
        let said = calls(&mut u, "memory", add);
        assert_eq!((said.is_error, said.content.as_str()), (true, "memory failed: The snapshot was not kept."));
        assert!(u.ran().is_empty());
        let mut u = failing("begin");
        let said = calls(&mut u, "memory", add);
        assert_eq!((said.is_error, said.content.as_str()), (true, "memory failed: The begin was not kept."));
        assert!(u.ran().is_empty());
        let mut u = failing("read");
        let said = calls(&mut u, "playbook_search", "{}");
        let words = "playbook_search failed: what it read could not be written down. The read was not kept.";
        assert_eq!((said.is_error, said.content.as_str()), (true, words));
        let mut u = failing("wrote");
        let said = calls(&mut u, "memory", add);
        assert!(said.is_error && said.content.starts_with("memory was done, but could not be put"), "{}", said.content);
        assert_eq!(u.ran().len(), 1);
    }
}

/// A write is written down as it begins, whoever's it is, and one whose tool failed is looked at; what changes nothing that is reviewed never is.
#[test]
fn a_write_is_known_from_before_its_tool_runs() {
    let under_way = Told::default();
    let of = Double { under_way: under_way.clone(), claims: vec![claim("guide:deck-open")], ..profile(PROFILE) };
    let mut u = under(of).free();
    let add = |text: &str| format!(r#"{{"action":"add","scope":"guide","text":"{text}"}}"#);
    u.panel("memory", &add("x"));
    u.call("memory", &add("x"), worker());
    u.panel("memory", &add("fail"));
    u.panel("list_decks", "{}");
    let began =
        ["the root of conv", "t1", "the root of conv"].map(|by| format!("{by} begins memory over guide:deck-open"));
    let mut all = began.to_vec();
    all.push("the root of conv failed".into());
    assert_eq!(std::mem::take(&mut *under_way.lock().unwrap()), all);
    // Stopped in the middle, it is not left as it was.
    let calls = u.host(|h| h.calls());
    let made = ToolUse {
        id: "long".into(),
        name: "memory".into(),
        input: object(&add("long")),
        extra: None,
        extra_from: String::new(),
    };
    let waits = calls.ask(made, worker());
    u.w.settled();
    assert!(waits.now().is_none());
    drop(waits);
    u.w.settled();
    assert_eq!(*under_way.lock().unwrap(), ["t1 begins memory over guide:deck-open", "t1 was cut off"]);
}

/// Claude's law: what it says no to, and what it was told was done.
#[derive(Default)]
struct Held {
    refuses: bool,
    kept: Told,
}

impl Law for Held {
    fn change(&self, _: &App, deck: Option<&str>, cards: (&Deck, &Deck)) -> Option<String> {
        let (was, will) = (cards.0.main.len(), cards.1.main.len());
        self.kept.lock().unwrap().push(format!("{} from {was} to {will}", deck.unwrap_or("none")));
        self.refuses.then(|| "The person's within thirty days.".into())
    }
    fn deleting(&self, _: &App, _: &str) -> Option<String> {
        self.refuses.then(|| "The person's within thirty days.".into())
    }
    fn settings(&self, _: &App, changes: &[(String, Option<String>, String)]) -> Option<String> {
        assert!(!changes.is_empty(), "nothing changed is nothing to judge");
        self.refuses.then(|| "The person's within thirty days.".into())
    }
    fn kept(&self, _: &App, changes: &[(String, Option<String>, String)]) -> Result<(), String> {
        let said = changes.iter().map(|(key, was, is)| format!("{key}: {} to {is}", was.as_deref().unwrap_or("none")));
        self.kept.lock().unwrap().extend(said);
        Ok(())
    }
}

fn claude(own: bool) -> Caller {
    let operator = Operator { own, turns: Vec::new(), law: std::rc::Rc::new(Held::default()) };
    Caller { operator: Some(operator), ..Caller::default() }
}

/// `OperatorRun`: Claude's own call is the person's: no question, no profile, no budget and no mode; its words are checked all the
/// same, and it is neither an agent's nor a study's.
#[test]
fn claudes_own_call_is_the_persons() {
    let shut = Double { spent: Some("Spent.".into()), ..profile(r#"{"insideOnly":true}"#) };
    let mut u = under(shut).mode("match", None);
    let mine = || Caller { agent: Some(agent(role("scout"), "conv")), study: Some(Study::default()), ..claude(true) };
    let done = u.call("delete_deck", r#"{"deck_id":"deck-1"}"#, mine);
    assert!(!done.is_error && u.asked.is_empty(), "{}", done.content);
    assert_eq!(u.ran(), [" | (false, false, true)"]);
    let broken = u.call("web_search", r#"{"__unreadable_arguments":"{"}"#, mine);
    assert_eq!(broken.content, "The input for web_search was not JSON.");
    let odd = u.call("web_search", r#"{"nonsense":1}"#, mine);
    assert!(odd.is_error && u.ran().is_empty() && u.told().is_empty(), "{}", odd.content);
}

/// `OpenAiStream.BROKEN_ARGS`: arguments cut short reach no tool, whoever sent them.
#[test]
fn a_call_cut_short_reaches_no_tool() {
    let mut u = under(Double::default()).free();
    let cut = r#"{"__unreadable_arguments":"{\"query\":"}"#;
    let said = "The input for web_search arrived cut short or was not JSON. Send it again, whole.";
    assert_eq!(u.panel("web_search", cut).content, said);
    assert_eq!(u.call("web_search", cut, by(agent(role("scout"), "conv"))).content, said);
    assert_eq!(
        u.call("web_search", cut, || Caller { study: Some(Study::default()), ..Caller::default() }).content,
        said
    );
    assert!(u.ran().is_empty());
}

/// `beforeRootTool`: a crew's root whose budget is spent uses no more tools, and is told to write its answer.
#[test]
fn a_root_whose_budget_is_spent_uses_no_tool() {
    let mut u = under(Double { spent: Some("The budget is spent.".into()), ..Double::default() }).free();
    let told = u.panel("list_decks", "{}");
    assert_eq!(
        (told.is_error, told.content.as_str()),
        (true, "The budget is spent. Write your answer now, with what the swarm found: no more tools.")
    );
    // A step of a study is not the root's.
    let step = || Caller { study: Some(Study::default()), ..Caller::default() };
    assert!(!u.call("list_decks", "{}", step).is_error);
}

/// `outsideRefusal`: what can neither wait nor be taken back is refused to a task that read outside, under a profile alone, and
/// asked again as it is about to run.
#[test]
fn nothing_that_cannot_be_taken_back_after_reading_outside() {
    let read = |profiled: bool, outside: &[&str]| {
        let outside = Arc::new(Mutex::new(outside.iter().map(ToString::to_string).collect()));
        Double { outside, profile: profiled.then(|| stored(PROFILE)), ..Double::default() }
    };
    let delete = r#"{"deck_id":"deck-1"}"#;
    let refused = |r: &ToolResult| {
        r.is_error && r.content.starts_with("Not done: this task") && r.content.contains("delete_deck")
    };
    let mut u = under(read(true, &["web_search x"])).free();
    let told = u.panel("delete_deck", delete);
    assert!(refused(&told), "{}", told.content);
    assert!(!u.panel("memory", r#"{"action":"add","scope":"agent","text":"x"}"#).is_error, "that waits for a Keep");
    assert!(!under(read(true, &[])).free().panel("delete_deck", delete).is_error);
    assert!(!under(read(false, &["web_search x"])).free().panel("delete_deck", delete).is_error);
    // Read while the yes was waited for.
    let mut deletes = role("worker");
    deletes.tools.push("delete_web".into());
    let asks = r#"{"scope":["*"],"tiers":{"write":"allow","outward":"allow","destructive":"ask"}}"#;
    let meanwhile = |meanwhile| Double { meanwhile, claims: vec![claim("web:web-1")], ..profile(asks) };
    let mut u = under(meanwhile(true)).free();
    let told = u.call("delete_web", r#"{"web_id":"web-1"}"#, by(agent(deletes.clone(), "conv")));
    assert!(told.is_error && told.content.starts_with("Not done") && u.ran().is_empty(), "{}", told.content);
    let mut u = under(meanwhile(false)).free();
    let told = u.call("delete_web", r#"{"web_id":"web-1"}"#, by(agent(deletes, "conv")));
    assert!(!told.is_error, "{}", told.content);
}

/// `ClaimScope`: an agent's screen, claims, packages and pins.
#[test]
fn an_agent_keeps_to_its_role_and_claims() {
    let with = |claims: &[&str]| Double { claims: claims.iter().map(|c| claim(c)).collect(), ..Double::default() };
    let mut u = under(with(&["guide:deck-open"])).free();
    let mut moves = role("worker");
    moves.tools.push("navigate".into());
    let screen = u.call("navigate", r#"{"page":"PREP"}"#, by(agent(moves.clone(), "conv")));
    assert_eq!(
        screen.content,
        "navigate moves the screen, which is the conversation's alone: an agent works without it."
    );
    let guide = u.call("memory", r#"{"action":"add","scope":"guide","text":"x"}"#, worker());
    assert!(guide.content.contains(r#""_target":"guide:deck-open""#), "{}", guide.content);
    assert_eq!(u.told(), ["snapshot of memory: guide:deck-open", "t1 wrote with memory (Did memory): 1 files"]);
    let playbook = r#"{"op":"remove","id":"line-1"}"#;
    let unclaimed = u.call("playbook_write", playbook, worker());
    assert!(unclaimed.is_error && u.told().is_empty(), "{}", unclaimed.content);
    // One that names no deck, or "open", is given the one it is judged on.
    let mut u = under(with(&["playbook:deck-open", "playbook:deck-far"])).free();
    for (deck, given) in [
        ("", "deck-open"),
        (r#","deck_id":"open""#, "deck-open"),
        (r#","deck_id":" ""#, "deck-open"),
        (r#","deck_id":"deck-far""#, "deck-far"),
    ] {
        let said = u.call("playbook_write", &format!(r#"{{"op":"remove","id":"line-1"{deck}}}"#), worker());
        assert!(said.content.contains(&format!(r#""deck_id":"{given}""#)), "{deck}: {}", said.content);
        assert!(!said.content.contains("_target"));
    }
    // A Heavy Swarm unit's writes are drafts: no claim, no snapshot, and the playbook's alone.
    let mut u = under(Double::default()).free();
    assert!(!u.call("playbook_write", playbook, by(agent(role("worker"), "swarm-1"))).is_error);
    assert_eq!(u.told(), Vec::<String>::new());
    let other =
        u.call("memory", r#"{"action":"add","scope":"guide","text":"x"}"#, by(agent(role("worker"), "swarm-1")));
    assert!(other.content.starts_with("memory is not drafted in a Heavy Swarm unit"), "{}", other.content);
}

/// `AgentRecipe`: an agent of Ai's code runs the packages its recipe names, of the open deck.
#[test]
fn an_agent_of_ais_code_runs_its_own_packages() {
    let of = |name: &str, packages: &[&str]| AgentRole {
        name: name.into(),
        tools: vec!["code_run".into()],
        packages: packages.iter().map(ToString::to_string).collect(),
        ..role("scout")
    };
    let mut u = under(Double::default()).free();
    let named = of(&format!("{}counts", neue_core::ai::code::agent_recipe::PREFIX), &["odds", "Bricks"]);
    let mut run = |role: &AgentRole, input: &str| u.call("code_run", input, by(agent(role.clone(), "conv")));
    assert!(!run(&named, r#"{"name":" odds "}"#).is_error);
    assert!(!run(&named, r#"{"name":"Bricks","deck_id":"open"}"#).is_error);
    assert!(!run(&named, r#"{"name":"Bricks","deck_id":""}"#).is_error);
    assert!(!run(&named, r#"{"name":"Bricks","deck_id":"deck-open"}"#).is_error);
    assert_eq!(
        run(&named, r#"{"name":"others"}"#).content,
        "This agent runs only the packages its recipe names: Bricks, odds."
    );
    assert_eq!(
        run(&of(&named.name, &[]), r#"{"name":"odds"}"#).content,
        "This agent runs only the packages its recipe names: none."
    );
    assert_eq!(
        run(&named, r#"{"name":"odds","deck_id":"deck-far"}"#).content,
        "This agent runs the open deck's packages only."
    );
    assert!(!run(&of("scout", &[]), r#"{"name":"others","deck_id":"deck-far"}"#).is_error, "it is no recipe's");
}

/// `RunProfile`: never looser than the person, stricter where it says so, but never in the way of a proof; asked as the crew says.
#[test]
fn a_profile_only_tightens() {
    let deck = || Double { claims: vec![claim("playbook:deck-open")], ..Double::default() };
    let write = r#"{"op":"remove","id":"line-1"}"#;
    let off = r#"{"scope":["*"],"tiers":{"write":"off","outward":"off","destructive":"off"}}"#;
    let mut u = under(Double { profile: Some(stored(off)), ..deck() }).free();
    assert!(u.call("playbook_write", write, worker()).is_error);
    assert!(u.panel("web_search", r#"{"query":"x"}"#).is_error && u.ran().is_empty());
    assert!(
        !u.call("playbook_check", r#"{"ids":["line-1"]}"#, worker()).is_error,
        "a proof is never a profile's to block"
    );
    // An agent asks its crew, with no card on the panel.
    let ask = r#"{"scope":["*"],"tiers":{"write":"ask","outward":"allow","destructive":"allow"}}"#;
    let mut u = under(Double { profile: Some(stored(ask)), refuses: Some("Not now.".into()), ..deck() }).free();
    assert_eq!(u.call("playbook_write", write, worker()).content, "Not now.");
    let told = u.told();
    assert!(
        told[0].starts_with("asked by t1, a worker for playbook_write") && told.len() == 1 && u.asked.is_empty(),
        "{told:?}"
    );
    // The panel is asked itself.
    assert!(!u.panel("playbook_write", write).is_error);
    assert_eq!(u.asked.len(), 1);
    // What a crew leaves to the person, and nothing from outside.
    let mut u = under(profile(PROFILE)).free();
    for (name, input, says) in [
        (
            "edit_deck",
            r#"{"ops":[{"op":"add","card":"x"}]}"#,
            "Under a swarm a change to a deck's cards is the person's",
        ),
        ("undo", "{}", "Under a swarm, undo is the person's"),
        ("run_action", r#"{"action":"UNDO"}"#, "Under a swarm, run_action is the person's"),
    ] {
        let told = u.panel(name, input);
        assert!(told.is_error && told.content.starts_with(says), "{}", told.content);
    }
    let inside =
        r#"{"scope":["*"],"insideOnly":true,"tiers":{"write":"allow","outward":"allow","destructive":"allow"}}"#;
    let mut u = under(profile(inside)).free();
    assert!(u.panel("web_search", r#"{"query":"x"}"#).content.starts_with("This swarm was started to read nothing"));
    assert!(!u.panel("list_decks", "{}").is_error);
}

/// `scopeTargets`: a write is held to the profile's scope by what it touches: the pinned file, the study's deck and course, the
/// deck a run writes the guide of, the web's notes.
#[test]
fn a_profiles_scope_is_held_by_what_a_write_touches() {
    let on = |scope: &str| Double {
        claims: vec![claim("guide:deck-open"), claim("guide:deck-far")],
        ..profile(&format!(
            r#"{{"scope":["{scope}"],"tiers":{{"write":"allow","outward":"allow","destructive":"allow"}}}}"#
        ))
    };
    let guide = r#"{"action":"add","scope":"guide","text":"x"}"#;
    let notes = r#"{"action":"add","scope":"deck","text":"x"}"#;
    for (scope, within) in [("deck:deck-open", true), ("deck:deck-far", false)] {
        let mut u = under(on(scope)).free();
        for input in [guide, notes] {
            assert_eq!(!u.panel("memory", input).is_error, within, "{scope} {input}");
        }
        assert_eq!(!u.call("memory", guide, worker()).is_error, within, "an agent on {scope}");
        assert_eq!(!u.panel("playbook_write", r#"{"op":"remove","id":"line-1"}"#).is_error, within, "{scope}");
        // A run of Fine Tuning writes the guide of its own deck, whatever is open.
        let mut u = under(on(scope)).free().mode("tune", Some("deck-far"));
        assert_eq!(!u.panel("memory", guide).is_error, !within, "tuned, {scope}");
        // Outside those modes only the tools of the guide follow the conversation's deck.
        let study = |deck: &str| {
            let study = Study { deck: deck.into(), course: "course-1".into(), ..Study::default() };
            let agent = Some(agent(role("worker"), "conv"));
            move || Caller { agent, study: Some(study), ..Caller::default() }
        };
        let mut u = under(on(scope)).free();
        assert_eq!(!u.call("memory", guide, study("deck-open")).is_error, within, "studied, {scope}");
        assert_eq!(!u.call("memory", notes, study("deck-open")).is_error, within, "studied, {scope}");
        assert_eq!(!u.call("memory", guide, study("deck-far")).is_error, !within, "studied, {scope}");
    }
    let mut u = under(on("course:course-1")).free();
    let step = |course: &str| {
        let study = Study { deck: "deck-open".into(), course: course.into(), ..Study::default() };
        let agent = Some(Agent { mode: "course".into(), ..agent(role("worker"), "conv") });
        move || Caller { agent, study: Some(study), ..Caller::default() }
    };
    let written = r#"{"chapter":1,"notes":"- One."}"#;
    let own = u.call("course_notes", written, step("course-1"));
    let other = u.call("course_notes", written, step("course-2"));
    assert!(!own.is_error && other.is_error, "{} / {}", own.content, other.content);
}

/// `judgedOn`: a call is judged on the connection its run began on, no looser than its agent's own.
#[test]
fn a_call_is_judged_on_both_connections() {
    let on = |id: &str, ceiling: &str| -> AiConnection {
        stored(&format!(r#"{{"id":"{id}","provider":"ollama","ceiling":{ceiling}}}"#))
    };
    let open = r#"{"write":"allow","outward":"allow","destructive":"allow"}"#;
    let all = || Double { claims: vec![claim("playbook:deck-open"), claim("web:web-1")], ..Double::default() };
    let calls = [
        ("write", "playbook_write", r#"{"op":"remove","id":"line-1"}"#),
        ("outward", "web_search", r#"{"query":"x"}"#),
        ("destructive", "delete_web", r#"{"web_id":"web-1"}"#),
    ];
    for (tier, name, input) in calls {
        let shut = format!(r#"{{"{tier}":"off"}}"#);
        for (mine, theirs, may) in [(open, open, true), (shut.as_str(), open, false), (open, shut.as_str(), false)] {
            let mut u = under(all()).free();
            u.host(|h| h.talk.run_connection = Some(on("one", mine)));
            let mut able = role("worker");
            able.tools.extend(["delete_web".into(), "web_search".into()]);
            let caller = Agent { connection: Some(on("two", theirs)), ..agent(able, "conv") };
            let told = u.call(name, input, by(caller));
            assert_eq!(!told.is_error, may, "{tier} {mine} {theirs}: {}", told.content);
        }
    }
}

/// `dispatch`: a study's step asks before it deletes, unless everything is always allowed, and nothing else.
#[test]
fn a_study_asks_only_before_it_deletes() {
    let step = || Caller { study: Some(Study { deck: "deck-open".into(), ..Study::default() }), ..Caller::default() };
    let mut u = under(profile(r#"{"insideOnly":true}"#));
    u.w.hands.app.update_settings(|s| s.ai.tiers = stored(r#"{"write":"off","outward":"off"}"#));
    assert!(!u.call("memory", r#"{"action":"add","scope":"guide","text":"x"}"#, step).is_error, "it runs for no crew");
    assert!(u.asked.is_empty());
    assert!(!u.call("delete_web", r#"{"web_id":"web-1"}"#, step).is_error);
    assert_eq!(u.asked.len(), 1);
    u.w.hands.app.update_settings(|s| s.ai.always_allow = true);
    assert!(!u.call("delete_web", r#"{"web_id":"web-1"}"#, step).is_error);
    assert_eq!(u.asked.len(), 1);
    // A study shows nothing of itself on the panel, and what it does is not the root's to answer for.
    assert_eq!(u.told(), Vec::<String>::new());
    assert!(u.ran().iter().all(|ran| ran == " | (false, true, false)"));
}

/// A schedule shows its own whole card: the policy asks nothing before it.
#[test]
fn a_schedule_is_asked_about_once() {
    let mut u = under(Double::default());
    u.w.hands.app.update_settings(|s| s.ai.tiers = stored(r#"{"write":"ask","outward":"ask"}"#));
    let input = r#"{"name":"n","prompt":"p","at":"2031-01-01T08:00"}"#;
    u.panel("schedule_run", input);
    assert!(u.asked.is_empty(), "{:?}", u.asked);
    u.panel("memory", r#"{"action":"add","scope":"agent","text":"x"}"#);
    assert_eq!(u.asked.len(), 1);
}

/// `describe`: what the panel says a tool is doing, while it does it; what it found, and what a loop of its own did.
#[test]
fn the_panel_is_told_what_runs() {
    let mut u = under(Double::default()).free();
    for (name, input, says) in [
        ("search_cards", r#"{"query":"nix"}"#, "Searching cards for \u{201c}nix\u{201d}"),
        ("search_cards", "{}", "Searching cards"),
        ("new_deck", r#"{"name":"Mine","main":[]}"#, "Building Mine"),
        ("resolve_cards", r#"{"cards":[]}"#, "Reading the cards off the picture"),
        ("watch_video", r#"{"url":"https://example.org"}"#, "Watching the video with Gemini"),
        ("context_status", "{}", "Checking how full its memory is"),
        ("banlist", r#"{"date":"2025-05-01"}"#, "Reading the banlist of 2025-05-01"),
        ("banlist", "{}", "Reading the banlist"),
        ("recall", r#"{"query":"nix"}"#, "Remembering \u{201c}nix\u{201d}"),
        ("present_state", "{}", "Reading the presentation"),
        ("present_edit", r#"{"ops":[]}"#, "Building the slides"),
        ("present_view", r#"{"slide":2}"#, "Looking at slide 2"),
        ("edit_deck", r#"{"ops":[]}"#, "Editing the deck"),
        ("list_decks", "{}", "List decks"),
        ("get_deck", "{}", "Get deck"),
    ] {
        let said = u.panel(name, input);
        assert!(!said.is_error, "{name}: {}", said.content);
        assert_eq!(u.ran(), [format!("{says} | (false, false, false)")], "{name}");
        assert!(u.host(|h| h.talk.working.is_none() && h.talk.tool.is_none()));
    }
    let found = |u: &mut Under, name: &str, input: &str| {
        // Its face takes it from here, and wears it for a moment.
        u.w.hands.wait(1_300);
        u.panel(name, input);
        worn(&u.w.hands.app) == Expression::Found
    };
    assert!(found(&mut u, "search_cards", "{}") && found(&mut u, "web_search", r#"{"query":"x"}"#));
    assert!(
        !found(&mut u, "web_search", r#"{"query":"nothing"}"#) && !found(&mut u, "web_search", r#"{"query":"fail"}"#)
    );
    assert!(!found(&mut u, "get_deck", "{}"));
    // A loop of its own has its rounds beside the reply; a plan's app does not.
    assert_eq!(u.host(|h| h.talk.activity.len()), 0);
    u.host(|h| h.talk.own_loop = true);
    u.panel("list_decks", "{}");
    u.panel("web_search", r#"{"query":"fail"}"#);
    let did: Vec<_> =
        u.host(|h| h.talk.activity.iter().map(|a| (a.name.clone(), a.summary.clone(), a.is_error)).collect());
    assert_eq!(
        did,
        [("list_decks".into(), "Did list_decks".into(), false), ("web_search".into(), "It failed.".into(), true)]
    );
}

/// On Prep the web in view is the event's field, so a deck's notes are that web's; elsewhere the deck's own.
#[test]
fn the_notes_in_view_follow_the_page() {
    let mut u = under(profile(PROFILE)).free();
    let web = u.w.hands.app.with(|webs: &mut neue_pages::webs::Webs, app| webs.create(app, "Field"));
    u.w.go(PageId::Format);
    u.panel("memory", r#"{"action":"add","scope":"web","text":"x"}"#);
    let told = u.told();
    assert!(told[0] == format!("snapshot of memory: web:{web}"), "{told:?}");
}

/// `OperatorDeckLaw`, `DecisionLaw`: a setting Claude changes is judged by what moves and told as it was and as it is; one the
/// law refuses stays as it is, and so does a deck.
#[test]
fn claudes_settings_are_held_to_its_law() {
    let mut u = real(Double::default()).free();
    let was = u.w.hands.app.settings().clone();
    let sets = [
        (r#"{"key":"groupArrangement","value":"SEPARATE"}"#, "groupArrangement: "),
        (r#"{"key":"format","value":"OCG"}"#, r#"format: "TCG" to "OCG""#),
        (r#"{"key":"searchEffects","value":false}"#, "searchEffects: true to false"),
        (r#"{"key":"ai.name","value":"Wren"}"#, r#"ai.name: "Ai" to "Wren""#),
    ];
    for refuses in [true, false] {
        for (input, moved) in sets {
            let kept = Told::default();
            let told = kept.clone();
            let by = move || {
                let law = Held { refuses, kept: told };
                Caller {
                    operator: Some(Operator { own: true, turns: Vec::new(), law: std::rc::Rc::new(law) }),
                    ..Caller::default()
                }
            };
            let said = u.call("set_setting", input, by);
            assert_eq!(said.is_error, refuses, "{input}: {}", said.content);
            let kept = kept.lock().unwrap().clone();
            if refuses {
                assert_eq!((said.content.as_str(), kept.len()), ("The person's within thirty days.", 0));
                assert_eq!(*u.w.hands.app.settings(), was);
            } else {
                assert!(kept.len() == 1 && kept[0].starts_with(moved), "{input}: {kept:?}");
            }
        }
    }
}

/// A tool that changes a setting on its way, however it comes to it.
struct OnTheWay;

impl Group for OnTheWay {
    fn answer(&mut self, desk: &mut Desk<'_>, _: &str, i: &Object) -> Option<Reply> {
        fn turns(app: &mut App) -> Reply {
            app.update_settings(|s| s.auto_zen = !s.auto_zen);
            Answer::ok("Three were found.", "Found").into()
        }
        let asked = Asked::Confirm {
            title: "Sure?".into(),
            detail: String::new(),
            action: "search_cards".into(),
            whole: String::new(),
        };
        Some(match i.get("query").and_then(Element::content).expect("how") {
            "at once" => turns(desk.app),
            "after a while" => {
                let mut left = 3;
                Reply::Waits(Box::new(move |app| {
                    left -= 1;
                    if left == 0 { std::task::Poll::Ready(turns(app)) } else { std::task::Poll::Pending }
                }))
            }
            "while it waits" => {
                let mut left = 3;
                Reply::Waits(Box::new(move |app| {
                    left -= 1;
                    match left {
                        0 => std::task::Poll::Ready(Answer::ok("It is turned.", "Turned").into()),
                        1 => {
                            drop(turns(app));
                            std::task::Poll::Pending
                        }
                        _ => std::task::Poll::Pending,
                    }
                }))
            }
            "as it writes" => Reply::Writes(Box::new(turns)),
            "once it is said" => Reply::Asks(asked, Box::new(|desk, _| turns(desk.app))),
            "and then asks" => {
                turns(desk.app);
                Reply::Asks(asked, Box::new(|_, _| panic!("it goes no further")))
            }
            "and breaks down" => {
                turns(desk.app);
                panic!("it fell")
            }
            other => panic!("{other}"),
        })
    }
}

/// LATER 80: whichever tool Claude calls, and however it comes to a setting, what moves is judged, kept once, and goes back where the law
/// refuses it. Nobody else's call is.
#[test]
fn a_setting_changed_on_the_way_is_held_to_the_law_too() {
    let mut u = real(Double::default()).free();
    u.host(|h| h.join(Box::new(OnTheWay)));
    let zen = |u: &Under| u.w.hands.app.settings().auto_zen;
    let hows = [
        "at once",
        "after a while",
        "as it writes",
        "once it is said",
        "while it waits",
        "and then asks",
        "and breaks down",
    ];
    for way in hows {
        let input = format!(r#"{{"query":"{way}"}}"#);
        for refuses in [true, false] {
            if !refuses && way == "and then asks" {
                continue;
            }
            let (kept, was) = (Told::default(), zen(&u));
            let told = kept.clone();
            let said = u.call("search_cards", &input, move || Caller {
                operator: Some(Operator {
                    own: true,
                    turns: Vec::new(),
                    law: std::rc::Rc::new(Held { refuses, kept: told }),
                }),
                ..Caller::default()
            });
            let kept = kept.lock().unwrap().clone();
            assert_eq!((zen(&u) == was, kept.len()), (refuses, usize::from(!refuses)), "{way}: {kept:?}");
            assert_eq!(said.is_error, refuses || way == "and breaks down", "{way}: {}", said.content);
            if refuses {
                let first = "The person's within thirty days. Put back as it was: autoZen.";
                let rest = match way {
                    "while it waits" | "and then asks" => " It went no further;",
                    "and breaks down" => " It broke down too: it fell",
                    _ => " The rest of it stands: Three were found.",
                };
                assert!(said.content.starts_with(&format!("{first}{rest}")), "{way}: {}", said.content);
            }
        }
        if way == "and then asks" {
            continue;
        }
        // Ai's own call is held by its tiers, as ever.
        let was = zen(&u);
        u.panel("search_cards", &input);
        assert_ne!(zen(&u), was, "{way}");
    }
}

/// A call let go of before its turn is never run.
#[test]
fn a_call_let_go_of_is_never_run() {
    let mut u = under(Double::default()).free();
    let made = |id: &str| ToolUse {
        id: id.into(),
        name: "list_decks".into(),
        input: object("{}"),
        extra: None,
        extra_from: String::new(),
    };
    let calls = u.host(|h| h.calls());
    let gone = calls.ask(made("one"), Caller::default);
    let waits = calls.ask(made("two"), Caller::default);
    drop(gone);
    u.w.settled();
    assert!(waits.now().is_some());
    assert_eq!(u.ran().len(), 1);
}

/// Ai's undo takes back its own steps, says what each was in the words of History, and stops before one of the person's unless they
/// asked for that; and so does the undo of its `run_action` (B1333).
#[test]
fn ais_undo_stops_before_a_step_of_the_persons() {
    let mut u = real(Double::default()).free();
    let app = &mut u.w.hands.app;
    app.builder.cards = Arc::new(cards());
    app.builder.deck = Deck { main: vec![CardId(1), CardId(1), CardId(2)], ..Deck::default() };
    app.builder.history = History::default();
    let left = |u: &Under| u.w.hands.app.builder.deck.main.len();
    let keeper = |n: i32| format!(r#"{{"ops":[{{"op":"set","card":"Lantern Keeper","count":{n}}}]}}"#);
    // Ai's step, the person's, and two of Ai's.
    let _ = u.panel("edit_deck", &keeper(2));
    let card = u.w.hands.app.builder.cards.by_id(CardId(1)).cloned().expect("a card");
    assert!(u.w.hands.app.builder.add_card(&card, DeckSection::Main));
    let (_, _) = (u.panel("edit_deck", &keeper(3)), u.panel("edit_deck", &keeper(1)));
    assert_eq!(left(&u), 4, "{:?}", u.w.hands.app.builder.told());

    let said = u.panel("undo", r#"{"steps":9}"#);
    let (first, rest) = said.content.split_once(": ").expect("each step");
    assert_eq!((first, said.is_error, left(&u)), ("Undid 2 steps", false, 5), "{rest}");
    assert_eq!(rest.matches("(yours)").count(), 2, "{rest}");
    let theirs = "The next step is the person's: \u{201c}";
    let asks = "Take it back only if the person asked for that, with undo and all: true.";
    assert!(rest.contains(theirs) && rest.ends_with(asks), "{rest}");
    for (tool, input) in [("undo", "{}"), ("run_action", r#"{"action":"UNDO"}"#)] {
        let said = u.panel(tool, input);
        assert!(said.is_error && said.content.starts_with(theirs), "{tool}: {}", said.content);
    }
    assert_eq!(left(&u), 5);
    // Put back, its steps are its own still; asked for, the person's goes too, and is said to be theirs.
    let said = u.panel("undo", r#"{"redo":true,"steps":2}"#);
    assert_eq!((said.content.matches("(yours)").count(), left(&u)), (2, 4), "{}", said.content);
    let said = u.panel("undo", r#"{"steps":9,"all":true}"#);
    assert_eq!((said.content.matches("(yours)").count(), said.content.matches("(the person's)").count()), (3, 1));
    assert_eq!(left(&u), 3);
    // The person's own undo asks nobody.
    let _ = u.panel("undo", r#"{"redo":true,"steps":9,"all":true}"#);
    u.w.hands.app.builder.undo();
    assert!(u.w.hands.app.builder.history.can_redo());
}

/// `OperatorDeckLaw`: a deck Claude changes, steps back through or deletes is judged first, as it was and as it would be, and what
/// is refused changes nothing.
#[test]
fn a_deck_claude_changes_is_held_to_its_law() {
    let mut u = real(Double::default()).free();
    let deck = Deck { main: vec![CardId(1), CardId(1), CardId(2)], ..Deck::default() };
    let library = u.w.hands.app.library.as_deref().expect("a library");
    neue_store::decks::save(library, "deck-1", "One", &deck, None, "", 1).expect("saved");
    let (index, app) = (cards(), &mut u.w.hands.app);
    app.builder.cards = Arc::new(index);
    app.builder.deck_id = Some("deck-1".into());
    app.builder.deck = deck.clone();
    let by = |refuses: bool, kept: &Told| {
        let told = kept.clone();
        move || {
            let law = std::rc::Rc::new(Held { refuses, kept: told });
            Caller { operator: Some(Operator { own: true, turns: Vec::new(), law }), ..Caller::default() }
        }
    };
    let add = r#"{"ops":[{"op":"add","card":"Lantern Keeper"}]}"#;
    let no = "The person's within thirty days.";
    let mut asks = |refuses: bool, name: &str, input: &str| {
        let kept = Told::default();
        let said = u.call(name, input, by(refuses, &kept));
        let judged = kept.lock().unwrap().clone();
        (said, judged, u.w.hands.app.builder.deck.main.len())
    };
    let (said, judged, left) = asks(true, "edit_deck", add);
    assert_eq!((said.content.as_str(), judged, left), (no, vec!["deck-1 from 3 to 4".to_string()], 3));
    let (said, _, left) = asks(false, "edit_deck", add);
    assert_eq!((said.is_error, left), (false, 4), "{}", said.content);
    let (said, judged, left) = asks(true, "undo", "{}");
    assert_eq!((said.content.as_str(), judged, left), (no, vec!["deck-1 from 4 to 3".to_string()], 4));
    let (_, _, left) = asks(false, "undo", "{}");
    assert_eq!(left, 3);
    let (said, judged, left) = asks(true, "undo", r#"{"redo":true}"#);
    assert_eq!((said.content.as_str(), judged, left), (no, vec!["deck-1 from 3 to 4".to_string()], 3));
    let (said, _, left) = asks(true, "run_action", r#"{"action":"REDO"}"#);
    assert_eq!((said.content.as_str(), left), (no, 3));
    let (said, ..) = asks(true, "delete_deck", r#"{"deck_id":"deck-1"}"#);
    assert_eq!(said.content, no);
    let there = |u: &Under| {
        neue_store::decks::by_id(u.w.hands.app.library.as_deref().expect("one"), "deck-1").expect("read").is_some()
    };
    assert!(there(&u));
}

fn cards() -> CardIndex {
    let card = |id: i32, name: &str| Card {
        id: CardId(id),
        name: name.into(),
        type_name: "Effect Monster".into(),
        frame_type: "effect".into(),
        ..Card::default()
    };
    CardIndex::build(vec![card(1, "Lantern Warden"), card(2, "Lantern Keeper")])
}

/// `exportDeck`: what each form is told to have done; and a pool that is not here yet is said.
#[test]
fn a_deck_goes_out_in_each_form() {
    let mut u = real(Double::default()).free();
    u.w.hands.app.builder.cards = Arc::new(CardIndex::build(Vec::new()));
    assert_eq!(u.panel("new_deck", r#"{"name":"New","main":["x"]}"#).content, "The card pool has not loaded yet.");
    u.w.hands.app.builder.cards = Arc::new(cards());
    for (format, says) in [
        ("ydk", "A save dialog is open for the person."),
        ("YDKX", "A save dialog is open for the person."),
        ("ydke", "Copied to the clipboard."),
        ("text", "Copied to the clipboard."),
        ("qr", "The QR code is on screen."),
    ] {
        let said = u.panel("export_deck", &format!(r#"{{"format":"{format}"}}"#));
        assert_eq!((said.is_error, said.content.as_str()), (false, says), "{format}");
    }
}

/// What Ai reads from its start and what it opens stand in the Editor, a later page of a file does not move it; and what it
/// writes in sight is said once it is typed out.
#[test]
fn the_editor_shows_what_ai_is_at() {
    let mut u = real(Double::default()).free();
    let shows = |u: &Under| {
        let worlds = u.w.hands.app.held::<Worlds>().expect("the worlds");
        (worlds.editor_path.clone().unwrap_or_default(), worlds.editor_text.clone())
    };
    let file = |path: &str, text: &str| (path.to_string(), text.to_string());
    let done = |u: &mut Under, name: &str, input: &str| {
        let said = u.panel(name, input);
        assert!(!said.is_error, "{name}: {}", said.content);
    };
    done(&mut u, "world_new", r#"{"title":"Marks"}"#);
    done(&mut u, "world_write", r#"{"path":"lab/a.js","text":"1 + 1"}"#);
    done(&mut u, "world_write", r#"{"path":"lab/b.js","text":"2 + 2"}"#);
    done(&mut u, "world_read", r#"{"path":"lab/a.js"}"#);
    assert_eq!(shows(&u), file("lab/a.js", "1 + 1"));
    done(&mut u, "world_read", r#"{"path":"lab/b.js","from":2}"#);
    assert_eq!(shows(&u), file("lab/a.js", "1 + 1"));
    done(&mut u, "world_open", r#"{"address":"lab/b.js"}"#);
    assert_eq!(shows(&u), file("lab/b.js", "2 + 2"));
    done(&mut u, "world_open", r#"{"address":"world://home"}"#);
    let tabs = u.w.hands.app.held::<Worlds>().expect("the worlds").desk.desk.tabs.clone();
    let tab = tabs.current().expect("a tab");
    assert!((tab.by.as_str(), tab.turn > 0, tab.opened > 0) == ("ai", true, true), "{tab:?}");
    assert_eq!(u.w.hands.app.page(), PageId::World);
    done(&mut u, "world_write", r#"{"path":"lab/c.js","text":"print('typed')\nprint('out')"}"#);
    assert_eq!(shows(&u), file("lab/c.js", "print('typed')\nprint('out')"));
    done(&mut u, "world_read", r#"{"path":"lab/c.js"}"#);
    // What the person is writing stays under their keys, and is kept before another world is opened.
    u.w.hands.app.with(|w: &mut Worlds, _| w.person_edited("mine".into()));
    done(&mut u, "world_read", r#"{"path":"lab/a.js"}"#);
    let said = u.panel("world_open", r#"{"address":"lab/b.js"}"#);
    assert_eq!(
        (said.is_error, said.content.as_str(), said.summary.as_str()),
        (
            false,
            "The Editor stays on lab/c.js, which the person is writing; lab/b.js was not opened over it.",
            "Left the Editor to you"
        )
    );
    assert_eq!(shows(&u), file("lab/c.js", "mine"));
    let first = u.w.hands.app.held::<Worlds>().and_then(|w| w.open.clone()).expect("a world").id;
    done(&mut u, "world_new", r#"{"title":"Next"}"#);
    done(&mut u, "world_new", &format!(r#"{{"world_id":"{first}"}}"#));
    assert_eq!(u.panel("world_read", r#"{"path":"lab/c.js"}"#).content, "    1  mine");
}

/// B660: proofs and predictions that are there, and read, and say nothing this version knows (a damaged file, or a newer
/// version's) are not none: nothing is written over them.
#[test]
fn proofs_and_predictions_that_say_nothing_are_never_written_over() {
    let mut u = real(Double::default()).free();
    let root = u.w.hands.app.folder.as_ref().expect("a folder").file_path("ai").expect("Ai's");
    let refused = |path: &str| {
        format!(
            "{path} is there but this version of Neue cannot read what it says, so nothing was written and it is as it was. A newer version may have written it: update Neue. If it is damaged, put it back from a backup."
        )
    };
    std::fs::create_dir_all(root.join("evidence")).expect("a folder");
    let library = u.w.hands.app.library.as_deref().expect("a library");
    neue_store::decks::save(library, "deck-1", "One", &Deck::default(), None, "", 1).expect("saved");
    u.w.hands.app.builder.deck_id = Some("deck-1".into());
    let (guide, ledger, chances) = (root.join("guides/deck-1.md"), "evidence/deck-1.json", "predictions.json");
    let add = r#"{"scope":"guide","action":"add","text":"Open with the warden."}"#;
    for torn in [r#"[{"text":"It opens 40% of"#, r#"{"version":9,"proofs":[]}"#] {
        std::fs::write(root.join(ledger), torn).expect("torn");
        let said = u.panel("memory", add);
        assert_eq!((said.is_error, said.content), (true, refused(ledger)));
        assert_eq!(std::fs::read_to_string(root.join(ledger)).expect("there"), torn);
        assert!(!guide.exists(), "neither half was written");
    }
    std::fs::write(root.join(ledger), "[]").expect("none");
    assert!(!u.panel("memory", add).is_error && guide.exists());

    u.w.hands.app.with(neue_pages::prep::Prep::new_event);
    let ask = r#"{"about":"round","round":1,"chance":0.6}"#;
    let torn = r#"{"version":1,"predictions":[{"id":"p1","chance":0."#;
    std::fs::write(root.join(chances), torn).expect("torn");
    let said = u.panel("predict", ask);
    assert_eq!((said.is_error, said.content), (true, format!("predict failed: {}", refused(chances))));
    assert_eq!(std::fs::read_to_string(root.join(chances)).expect("there"), torn);
    std::fs::remove_file(root.join(chances)).expect("gone");
    let said = u.panel("predict", ask);
    assert!(!said.is_error, "{}", said.content);
}

/// `UnreadFileTest`: a file of Ai's that is there and could not be read is not an absent one. What would have been made of
/// nothing is not written over it, and it is written again once it has been read.
#[test]
fn a_file_that_cannot_be_read_is_not_written_over() {
    let mut u = real(Double::default()).free();
    let root = u.w.hands.app.folder.as_ref().expect("a folder").file_path("ai").expect("Ai's");
    let kept = "# Guide\n\n- The person's line\n";
    // A folder stands where a file was: it is there, and it does not read.
    let hold = |path: &str| {
        let (file, aside) = (root.join(path), root.join("aside"));
        std::fs::rename(&file, &aside).expect("aside");
        std::fs::create_dir(&file).expect("held");
    };
    let let_go = |path: &str| {
        let (file, aside) = (root.join(path), root.join("aside"));
        std::fs::remove_dir(&file).expect("let go");
        std::fs::rename(&aside, &file).expect("back");
    };
    let refused = |path: &str| {
        format!(
            "{path} is there but could not be read just now, so nothing was written and it is as it was. Another program may be holding it: try again in a moment."
        )
    };
    std::fs::create_dir_all(root.join("guides")).expect("a folder");
    let (guide, ledger) = ("guides/deck-1.md", "evidence/deck-1.json");
    std::fs::write(root.join(guide), kept).expect("a guide");
    let library = u.w.hands.app.library.as_deref().expect("a library");
    neue_store::decks::save(library, "deck-1", "One", &Deck::default(), None, "", 1).expect("saved");
    u.w.hands.app.builder.deck_id = Some("deck-1".into());
    let add = r#"{"scope":"guide","action":"add","text":"Open with the warden."}"#;
    hold(guide);
    let said = u.panel("memory", add);
    assert_eq!((said.is_error, said.content), (true, refused(guide)));
    let said = u.panel("memory_read", r#"{"scope":"guide"}"#);
    assert_eq!((said.is_error, said.content), (true, format!("{} Never take it for empty.", refused(guide))));
    let_go(guide);
    assert_eq!(std::fs::read_to_string(root.join(guide)).expect("there"), kept);
    let said = u.panel("memory", add);
    assert!(!said.is_error, "{}", said.content);
    let now = std::fs::read_to_string(root.join(guide)).expect("there");
    assert!(now.contains("The person's line") && now.contains("Open with the warden."), "{now}");
    // Its proofs are read before it is written, so neither is where they cannot be.
    std::fs::create_dir_all(root.join("evidence")).expect("a folder");
    std::fs::write(root.join(ledger), "[]").expect("a ledger");
    hold(ledger);
    let said = u.panel("memory", r#"{"scope":"guide","action":"add","text":"Then the keeper."}"#);
    assert_eq!((said.is_error, said.content), (true, refused(ledger)));
    // Nor is the brain, which is read whole or not at all.
    let whole = u.panel("brain_state", "{}");
    let_go(ledger);
    assert_eq!(std::fs::read_to_string(root.join(guide)).expect("there"), now);
    assert_ne!(whole.content, u.panel("brain_state", "{}").content);
}

/// The app's hook closes it for a break-down no tool is known to be inside, and runs before anything is caught: inside one it is
/// told so, outside it is not. And a move of a card that stands nowhere is an answer, with nothing broken down at all.
#[test]
fn a_tool_breaks_down_inside_what_holds_it() {
    let mut u = real(Double::default()).free();
    u.w.hands.app.builder.cards = Arc::new(cards());
    u.w.hands.app.builder.deck = Deck { main: vec![CardId(1)], ..Deck::default() };
    let heard: Arc<Mutex<Vec<(std::thread::ThreadId, bool)>>> = Arc::default();
    let (told, here) = (heard.clone(), std::thread::current().id());
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        told.lock().unwrap().push((std::thread::current().id(), neue_pages::tools::held::is_held()));
        before(info);
    }));
    let broke =
        || heard.lock().unwrap().iter().filter(|(of, _)| *of == here).map(|(_, held)| *held).collect::<Vec<_>>();
    let gone = r#"{"ops":[{"op":"move","card":"Lantern Keeper","to_section":"side"}]}"#;
    let said = u.panel("edit_deck", gone);
    let words = "edit_deck failed: Collection contains no element matching the predicate.";
    assert_eq!((said.is_error, said.content.as_str()), (true, words));
    let ops = r#"{"id":"p1","deckId":"deck-open","ops":[{"op":"move","card":"Lantern Keeper","toSection":"side"}]}"#;
    let applied = neue_pages::tools::apply_proposal(&mut u.w.hands.app, &stored(ops));
    assert_eq!(applied, "It could not be applied.");
    assert_eq!(broke(), Vec::<bool>::new(), "none of it breaks down");
    u.host(|h| h.join(Box::new(Falls)));
    assert_eq!(u.panel("list_decks", "{}").content, "list_decks failed: it fell");
    assert_eq!(broke(), [true]);
    assert!(!neue_pages::tools::held::is_held());
}

/// A tool that breaks down.
struct Falls;

impl Group for Falls {
    fn answer(&mut self, _: &mut Desk<'_>, name: &str, _: &Object) -> Option<Reply> {
        assert!(name != "list_decks", "it fell");
        None
    }
}

/// B663: a deck of any size asked for took all the memory there is.
#[test]
fn a_hand_is_counted_from_a_deck_with_a_top() {
    let mut u = real(Double::default()).free();
    u.w.hands.app.builder.cards = Arc::new(cards());
    u.w.hands.app.builder.deck = Deck { main: vec![CardId(1); 3], ..Deck::default() };
    let mut asks =
        |size: i32| u.panel("hand_odds", &format!(r#"{{"condition":"Lantern Warden>=1","deck_size":{size}}}"#));
    assert!(!asks(1_000).is_error);
    for size in [1_001, i32::MAX] {
        let said = asks(size);
        assert_eq!((said.is_error, said.content.as_str()), (true, "deck_size goes to 1,000 cards."));
    }
}

/// A line let go of between two of its steps is no longer being played: Esc on Duel is the table's again.
#[test]
fn a_line_let_go_of_is_not_playing() {
    let mut u = real(Double::default()).free();
    let deck = Deck { main: vec![CardId(1); 12], ..Deck::default() };
    let library = u.w.hands.app.library.as_deref().expect("a library");
    neue_store::decks::save(library, "deck-open", "One", &deck, None, "", 1).expect("saved");
    u.w.hands.app.builder.cards = Arc::new(cards());
    let said = u.panel("duel_setup", r#"{"deck_id":"deck-open","solo":true}"#);
    assert!(!said.is_error, "{}", said.content);
    let plays = |u: &Under| u.w.hands.app.held::<Duels>().expect("the table").ai.playing();
    let line = object(r#"{"ops":["say one","say two","say three"],"pace_ms":5000}"#);
    let made = ToolUse { id: "a".into(), name: "duel_act".into(), input: line, extra: None, extra_from: String::new() };
    let waiting = u.host(|h| h.calls()).ask(made, Caller::default);
    u.w.settled();
    assert!(plays(&u) && waiting.now().is_none());
    drop(waiting);
    u.w.settled();
    assert!(!plays(&u));
    let said = u.panel("duel_act", r#"{"ops":["say one","say two"],"pace_ms":0}"#);
    assert!(!said.is_error && !plays(&u), "{}", said.content);
}

/// A yes that comes once whoever asked has gone begins nothing.
#[test]
fn a_yes_after_a_stop_begins_nothing() {
    let mut u = under(Double::default());
    u.w.hands.app.update_settings(|s| s.ai.tiers = stored(r#"{"write":"ask","outward":"ask","destructive":"ask"}"#));
    let made = ToolUse {
        id: "a".into(),
        name: "delete_deck".into(),
        input: object(r#"{"deck_id":"deck-open"}"#),
        extra: None,
        extra_from: String::new(),
    };
    let waiting = u.host(|h| h.calls()).ask(made, Caller::default);
    u.w.settled();
    let id = u.host(|h| h.asking().map(|(id, _)| id)).expect("asked");
    drop(waiting);
    u.w.hands.app.with(|h: &mut Host, app| h.say(app, id, Said::Confirmed(true)));
    u.w.settled();
    assert_eq!(u.ran(), Vec::<String>::new());
}

/// An answer that comes after a stop leaves nothing said to be at work (critic A's).
#[test]
fn a_late_answer_leaves_no_work_said() {
    let mut u = real(Double::default()).free();
    let made = ToolUse {
        id: "a".into(),
        name: "ask_user".into(),
        input: object(r#"{"question":"Which one?","options":["One","Two"]}"#),
        extra: None,
        extra_from: String::new(),
    };
    let waiting = u.host(|h| h.calls()).ask(made, Caller::default);
    u.w.settled();
    let id = u.host(|h| h.asking().map(|(id, _)| id)).expect("asked");
    drop(waiting);
    u.w.hands.app.with(|h: &mut Host, app| h.say(app, id, Said::Confirmed(true)));
    u.w.settled();
    assert!(u.host(|h| h.talk.working.is_none()));
}

const ASKS: &str = r#"{"write":"ask","outward":"allow","destructive":"ask"}"#;

fn tiers(app: &mut App, tiers: &str) {
    app.update_settings(|s| s.ai.tiers = stored(tiers));
}

/// Claude's own call is the one its hand made: what a helper of it calls takes the ordinary path, tiers and all, and is no write
/// of the crew whose conversation is on the panel.
#[test]
fn a_call_that_is_not_claudes_own_is_judged_as_any() {
    let mut u = under(profile(PROFILE)).free();
    tiers(&mut u.w.hands.app, r#"{"write":"off"}"#);
    let write = r#"{"action":"add","scope":"guide","text":"x"}"#;
    let said = u.call("memory", write, || claude(false));
    assert!(said.is_error && u.ran().is_empty(), "{}", said.content);
    assert!(!u.call("memory", write, || claude(true)).is_error);
    tiers(&mut u.w.hands.app, FREE);
    assert!(!u.call("memory", write, || claude(false)).is_error);
    assert_eq!(u.told(), Vec::<String>::new(), "nothing for the crew's review");
}

/// What a task read is its own: an agent's never counts as the root's, nor the root's as an agent's.
#[test]
fn whose_reading_it_was() {
    let read = |whose| Double {
        outside: Arc::new(Mutex::new(vec!["web_search x".into()])),
        whose: Some(whose),
        claims: vec![claim("web:web-1")],
        ..profile(PROFILE)
    };
    let mut able = role("worker");
    able.tools.push("delete_web".into());
    let delete = r#"{"web_id":"web-1"}"#;
    for (whose, agents, roots) in [("t1", true, false), ("root", false, true)] {
        let mut u = under(read(whose)).free();
        let said = u.call("delete_web", delete, by(agent(able.clone(), "conv")));
        assert_eq!(said.is_error, agents, "{whose}: {}", said.content);
        assert_eq!(u.panel("set_setting", r#"{"key":"ai.name","value":"X"}"#).is_error, roots, "{whose}");
    }
}

/// A profile judges a call by every tier it needs, the last as the first.
#[test]
fn a_profile_judges_every_tier() {
    let shut = |tier: &str| {
        let on = |t: &str| if t == tier { "off" } else { "allow" };
        let of = ["write", "outward", "destructive"].map(|t| format!(r#""{t}":"{}""#, on(t)));
        profile(&format!(r#"{{"scope":["*"],"tiers":{{{}}}}}"#, of.join(",")))
    };
    let import = r#"{"deck_number":1}"#;
    let python = r#"{"code":"print(1)","lang":"py"}"#;
    for (tier, name, input) in [
        ("write", "import_ygopro_deck", import),
        ("outward", "import_ygopro_deck", import),
        ("write", "world_run", python),
        ("outward", "world_run", python),
    ] {
        let mut u = under(shut(tier)).free();
        let said = u.panel(name, input);
        assert!(said.is_error && u.ran().is_empty(), "{name} without {tier}: {}", said.content);
        assert!(!under(shut("destructive")).free().panel(name, input).is_error, "{name}");
    }
}

/// A study run as a crew's task is held to the mode of the conversation that began its crew, as well as to its own.
#[test]
fn a_crews_study_keeps_to_the_crews_mode() {
    let step = |mode: &str| {
        let agent = Some(Agent { mode: mode.into(), ..agent(agent_role::student(), "conv") });
        move || Caller { agent, study: Some(Study::default()), ..Caller::default() }
    };
    let mut u = under(Double::default()).free();
    let look = r#"{"query":"x"}"#;
    assert!(!u.call("web_search", look, step("chat")).is_error);
    let said = u.call("web_search", look, step("principles"));
    assert!(said.is_error && said.content.contains("closed in this session"), "{}", said.content);
}

/// A yes is to what was asked: judged again on the settings as they are when it comes, and on what is open then
/// (`AiPermissionsTest`).
#[test]
fn a_yes_is_to_what_was_asked() {
    let mut u = under(Double::default());
    let rename = r#"{"name":"Second"}"#;
    tiers(&mut u.w.hands.app, ASKS);
    u.w.hands.app.builder.name = "First".into();
    assert!(!u.yes("rename_deck", rename, |_| ()).is_error);
    assert!(u.asked[0].contains(" The deck is \u{201c}First\u{201d}. You asked"), "{:?}", u.asked);
    let off = u.yes("rename_deck", rename, |app| tiers(app, r#"{"write":"off"}"#));
    assert!(off.is_error && off.content.contains("turned off"), "{}", off.content);
    tiers(&mut u.w.hands.app, ASKS);
    u.ran();
    let moved = u.yes("rename_deck", rename, |app| app.builder.deck_id = Some("deck-other".into()));
    assert!(moved.is_error && moved.content.starts_with("Another deck, web, world"), "{}", moved.content);
    assert_eq!(u.ran(), Vec::<String>::new());
    // The app's own actions are for whatever is open.
    let moved = u.yes("run_action", r#"{"action":"GROUPS"}"#, |app| app.builder.deck_id = Some("deck-3".into()));
    assert!(moved.is_error, "{}", moved.content);
    // One not saved before that was saved meanwhile is the same deck.
    u.w.hands.app.builder.deck_id = None;
    let saved = u.yes("rename_deck", rename, |app| app.builder.deck_id = Some("deck-new".into()));
    assert!(!saved.is_error, "{}", saved.content);
    u.w.hands.app.builder.deck_id = None;
    let other = u.yes("rename_deck", rename, |app| {
        (app.builder.deck_id, app.builder.name) = (Some("deck-old".into()), "Old".into());
    });
    assert!(other.is_error, "{}", other.content);
}

/// The same in the areas that name no deck: the world open, and the duel.
#[test]
fn a_yes_in_one_world_is_not_done_in_another() {
    let mut u = real(Double::default()).free();
    let made = |u: &mut Under, title: &str| {
        u.panel("world_new", &format!(r#"{{"title":"{title}"}}"#));
        u.w.hands.app.held::<Worlds>().and_then(|w| w.open.clone()).expect("a world").id
    };
    let (first, other) = (made(&mut u, "First"), made(&mut u, "Other"));
    let open = |app: &mut App, id: &str| assert!(app.with(|w: &mut Worlds, app| w.open_world(app, id)));
    open(&mut u.w.hands.app, &first);
    u.w.hands.app.update_settings(|s| (s.ai.tiers, s.ai.always_allow) = (stored(ASKS), false));
    let write = r#"{"path":"a.js","text":"1"}"#;
    let moved = u.yes("world_write", write, |app| open(app, &other));
    assert!(moved.is_error && moved.content.contains("was opened"), "{}", moved.content);
    assert!(!u.w.hands.app.held::<Worlds>().expect("the worlds").files.contains(&"a.js".to_string()));
    let done = u.yes("world_write", write, |_| ());
    assert!(!done.is_error, "{}", done.content);
}

/// An agent's note goes to the file its claim was judged on, whatever deck is opened while its crew's answer is waited for.
#[test]
fn a_pinned_note_waits_for_no_deck() {
    let asks = r#"{"scope":["deck:deck-open"],"tiers":{"write":"ask","outward":"allow","destructive":"allow"}}"#;
    let crews = Double {
        claims: vec![claim("guide:deck-open")],
        moves: Some(|app| app.builder.deck_id = Some("deck-far".into())),
        ..profile(asks)
    };
    let mut u = under(crews).free();
    let said = u.call("memory", r#"{"action":"add","scope":"guide","text":"x"}"#, worker());
    assert!(!said.is_error && said.content.contains("guide:deck-open"), "{}", said.content);
}

/// `heldNow`: a limit the person lowers while a run goes on holds from then; one of a connection no longer kept stays as it was.
#[test]
fn a_limit_lowered_meanwhile_holds_from_then() {
    let on = |ceiling: &str| -> AiConnection {
        stored(&format!(r#"{{"id":"one","provider":"ollama","ceiling":{{"write":"{ceiling}"}}}}"#))
    };
    let write = r#"{"action":"add","scope":"user","text":"x"}"#;
    let mut u = under(Double::default()).free();
    u.host(|h| h.talk.run_connection = Some(on("allow")));
    assert!(!u.panel("memory", write).is_error);
    u.w.hands.app.update_settings(|s| s.ai.connections = vec![on("off")]);
    let said = u.panel("memory", write);
    assert!(said.is_error && said.content.contains("for this connection"), "{}", said.content);
    // An agent on it too, the conversation being on another; and what is raised since raises nothing.
    u.host(|h| h.talk.run_connection = None);
    let open: AiConnection = stored(r#"{"id":"open","provider":"ollama"}"#);
    u.w.hands.app.update_settings(|s| {
        s.ai.connections.push(open);
        s.ai.active = Some("open".into());
    });
    assert!(!u.panel("memory", write).is_error);
    let mut able = role("scout");
    able.tools.push("memory".into());
    let agents = Agent { connection: Some(on("allow")), ..agent(able, "conv") };
    assert!(u.call("memory", write, by(agents)).is_error);
    u.host(|h| h.talk.run_connection = Some(on("off")));
    u.w.hands.app.update_settings(|s| s.ai.connections = vec![on("allow")]);
    assert!(u.panel("memory", write).is_error);
}

/// `KeptLists`: a check as of a day, where the outside is not allowed, reads the lists kept here and says so; asked about first
/// where the person is to be asked; and one with none kept says that (`AiPermissionsTest`, `AgentsReachTest`).
#[test]
fn a_dated_check_reads_the_lists_kept() {
    let old = r#"{"region":"TCG","lists":[{"region":"TCG","title":"January 2020 Lists (TCG)","start":"2020-01-20"}],"checked":1}"#;
    let dated = |crews: Double| {
        let mut u = real(crews).free();
        u.w.hands.app.builder.cards = Arc::new(cards());
        u.w.hands.app.builder.deck = Deck { main: vec![CardId(1)], ..Deck::default() };
        let fetch = Arc::new(|_: &str| -> Result<String, _> { panic!("nothing may be asked for") });
        neue_pages::banlists::fetched_by(&mut u.w.hands.app, fetch);
        u.w.hands.app.with(|b: &mut neue_pages::banlists::Banlists, _| {
            b.hold(Format::Tcg, neue_core::cards::banlist_store::decode(old).expect("lists"));
        });
        u
    };
    let check = r#"{"as_of":"2020-02-01"}"#;
    let kept = |said: &ToolResult| {
        assert!(!said.is_error && said.content.contains("kept on this device"), "{}", said.content);
    };
    let mut u = dated(Double::default());
    tiers(&mut u.w.hands.app, r#"{"outward":"off"}"#);
    kept(&u.panel("validate_deck", check));
    kept(&u.panel("hand_odds", r#"{"as_of":"2020-02-01","cards":["Lantern Warden"]}"#));
    let none = u.panel("validate_deck", r#"{"as_of":"2020-02-01","format":"OCG"}"#);
    assert!(none.is_error && none.content.contains("not allowed here"), "{}", none.content);
    assert!(u.asked.is_empty());
    // Asked, and no.
    tiers(&mut u.w.hands.app, r#"{"outward":"ask"}"#);
    kept(&u.answered("validate_deck", check, Caller::default, |_| false));
    assert!(u.asked.len() == 1 && u.asked[0].contains("reaches outside the app (validate_deck)"), "{:?}", u.asked);
    // Turned off as they said yes.
    kept(&u.yes("validate_deck", check, |app| tiers(app, r#"{"outward":"off"}"#)));
    // A check of today asks nothing.
    tiers(&mut u.w.hands.app, r#"{"outward":"ask"}"#);
    assert!(!u.panel("validate_deck", "{}").is_error && u.asked.len() == 2, "{:?}", u.asked);
    // An agent's crew answers for the person, and a crew's profile may be stricter than they are.
    let scout = || by(agent(role("scout"), "conv"));
    let mut u = dated(Double { refuses: Some("No.".into()), ..Double::default() });
    tiers(&mut u.w.hands.app, r#"{"outward":"ask"}"#);
    kept(&u.call("validate_deck", check, scout()));
    assert!(u.asked.is_empty() && u.told()[0].starts_with("asked by t1"));
    let mut u = dated(profile(r#"{"scope":["*"],"tiers":{"write":"allow","outward":"off","destructive":"allow"}}"#));
    kept(&u.call("validate_deck", check, scout()));
    kept(&u.panel("validate_deck", check));
}

/// What a program printed is outside words, however it ended; what it left in the world is read as such from then on; and a
/// script's own is not (`whatAProgramPrintsIsReadFromOutside`, `whatAProgramLeftInAWorldIsReadFromOutside`).
#[test]
fn what_a_program_printed_came_from_outside() {
    let mut u = real(Double::default()).free();
    u.w.hands.app.update_settings(|s| s.world.python = true);
    if !std::process::Command::new("python3").arg("--version").output().is_ok_and(|o| o.status.success()) {
        return;
    }
    u.panel("world_new", r#"{"title":"Prints"}"#);
    u.panel("world_write", r#"{"path":"b.txt","text":"ours"}"#);
    u.panel("world_run", r#"{"code":"print(1)","lang":"js"}"#);
    u.panel("world_read", r#"{"path":"b.txt"}"#);
    assert_eq!(u.told(), Vec::<String>::new());
    let ran = u.panel("world_run", r#"{"code":"print('a line')\nraise SystemExit(1)","lang":"py"}"#);
    assert!(ran.is_error && ran.content.contains("a line"), "{}", ran.content);
    assert!(u.told()[0].starts_with("conv/root read Outside(\"world_run"));
    for (name, input) in [("world_read", r#"{"path":"b.txt"}"#), ("world_state", "{}")] {
        u.call(name, input, by(agent(role("scout"), "conv")));
        assert!(u.told()[0].starts_with(&format!("conv/t1 read Outside(\"{name}")), "{name}");
    }
    // A crew that reads nothing from outside reads nothing of it.
    let inside = r#"{"scope":["*"],"insideOnly":true}"#;
    u.host(|h| h.crews = Box::new(profile(inside)));
    let shut = u.call("world_read", r#"{"path":"b.txt"}"#, by(agent(role("scout"), "conv")));
    assert!(shut.is_error && shut.content.starts_with("This swarm was started"), "{}", shut.content);
}

/// `ReadOutside`: a world a task that read outside changed or made is marked for whoever reads it next, and no other.
#[test]
fn a_world_changed_after_reading_outside_is_marked() {
    let read = || Double {
        outside: Arc::new(Mutex::new(vec!["web_fetch https://page.example".into()])),
        whose: Some("root"),
        ..Double::default()
    };
    let mut u = real(read()).free();
    let look = |u: &mut Under, name: &str, input: &str| {
        u.told();
        u.call(name, input, by(agent(role("scout"), "conv")));
        u.told().iter().any(|told| told.starts_with("conv/t1 read Outside"))
    };
    let new = |u: &mut Under| {
        u.w.hands.app.with(|w: &mut Worlds, app| assert!(w.create(app, "Clean", None, "you")));
    };
    new(&mut u);
    assert!(!look(&mut u, "world_state", "{}"));
    u.panel("world_write", r#"{"path":"b.txt","text":"from a page"}"#);
    assert!(look(&mut u, "world_state", "{}") && look(&mut u, "world_read", r#"{"path":"README.md"}"#));
    new(&mut u);
    assert!(!look(&mut u, "world_state", "{}"));
    // One it made, before anything is put in it; and with none open, the list of them tells its title.
    u.panel("world_new", r#"{"title":"A page's words"}"#);
    assert!(look(&mut u, "world_state", "{}"));
    // A call that never came to its tool read nothing.
    u.told();
    let refused = u.call("world_open", r#"{"address":"world://home"}"#, by(agent(role("scout"), "conv")));
    assert!(refused.is_error && u.told().is_empty());
    u.w.hands.app.with(|w: &mut Worlds, _| w.open = None);
    assert!(look(&mut u, "world_state", "{}"));
}

/// A world an agent changes is marked by what that agent read, not by what the conversation did, and the other way round.
#[test]
fn a_world_is_marked_by_what_its_own_writer_read() {
    for (whose, by_agent, marked) in
        [("t1", true, true), ("root", true, false), ("t1", false, false), ("root", false, true)]
    {
        let mut u = real(Double {
            outside: Arc::new(Mutex::new(vec!["web_fetch https://page.example".into()])),
            whose: Some(whose),
            claims: vec![claim("world:*")],
            ..Double::default()
        })
        .free();
        u.w.hands.app.with(|w: &mut Worlds, app| assert!(w.create(app, "Clean", None, "you")));
        let id = u.w.hands.app.held::<Worlds>().and_then(|w| w.open.clone()).expect("a world").id;
        let claims = vec![claim(&format!("world:{id}"))];
        let outside = Arc::new(Mutex::new(vec!["web_fetch https://page.example".into()]));
        u.host(|h| h.crews = Box::new(Double { outside, whose: Some(whose), claims, ..Double::default() }));
        let words = r#"{"path":"b.txt","text":"from a page"}"#;
        let said = if by_agent {
            u.call("world_write", words, by(agent(able("scout", "world_write"), "conv")))
        } else {
            u.panel("world_write", words)
        };
        assert!(!said.is_error, "{}", said.content);
        let outside = world_reads_outside(&mut u);
        assert_eq!(outside, marked, "{whose} read, and the agent writes: {by_agent}");
    }
}

/// Whether the world open is read as holding words from outside, by an agent that has read none.
fn world_reads_outside(u: &mut Under) -> bool {
    let told = Told::default();
    let double = Double { told: told.clone(), ..Double::default() };
    u.host(|h| h.crews = Box::new(double));
    u.call("world_state", "{}", by(agent(role("scout"), "conv")));
    told.lock().unwrap().iter().any(|told| told.starts_with("conv/t1 read Outside"))
}

/// The effects' folder, as every world sees it.
struct Effects;

impl neue_pages::world::WorldMount for Effects {
    fn prefix(&self) -> &'static str {
        "lib/effects/"
    }
    fn dir(&self) -> String {
        "effects".into()
    }
    fn readable(&self, _: &str) -> bool {
        true
    }
    fn writable(&self, _: &str) -> bool {
        true
    }
    fn listed(&self, _: &App) -> Vec<String> {
        Vec::new()
    }
}

/// A world is told with its own runs, and another's with none.
#[test]
fn a_world_is_told_with_its_own_runs_alone() {
    let mut u = real(Double::default()).free();
    u.panel("world_new", r#"{"title":"First"}"#);
    let first = u.w.hands.app.held::<Worlds>().and_then(|w| w.open.clone()).expect("a world").id;
    u.panel("world_new", r#"{"title":"Second"}"#);
    u.panel("world_run", r#"{"code":"print('a line')","lang":"js"}"#);
    assert!(u.panel("world_state", "{}").content.contains("a line"));
    let other = u.panel("world_state", &format!(r#"{{"world_id":"{first}"}}"#)).content;
    assert!(other.contains("First") && !other.contains("Last runs") && !other.contains("a line"), "{other}");
}

/// What every world shares can be marked for none of them, so a crew's task that read outside does not write there.
#[test]
fn what_worlds_share_is_not_written_after_reading_outside() {
    let read = |profiled: bool| Double {
        outside: Arc::new(Mutex::new(vec!["web_fetch https://page.example".into()])),
        profile: profiled.then(|| stored(PROFILE)),
        ..Double::default()
    };
    for profiled in [true, false] {
        let mut u = real(read(profiled)).free();
        u.panel("world_new", r#"{"title":"W"}"#);
        u.w.hands.app.with(|w: &mut Worlds, _| w.mounts.push(Box::new(Effects)));
        for path in ["lib/effects/_help.js", "./lib/effects/_help.js"] {
            let said = u.panel("world_write", &format!(r#"{{"path":"{path}","text":"1"}}"#));
            assert_eq!(said.content.contains("every world shares that folder"), profiled, "{path}: {}", said.content);
        }
    }
}

/// B427: what the person changed while they were asked stands, and the one key is set.
#[test]
fn a_setting_changed_while_they_were_asked_stands() {
    let mut u = real(Double::default());
    tiers(&mut u.w.hands.app, ASKS);
    let off = r#"{"key":"ai.enabled","value":false}"#;
    let said = u.yes("set_setting", off, |app| app.update_settings(|s| s.ai.name = "Kept".into()));
    assert!(!said.is_error, "{}", said.content);
    let ai = &u.w.hands.app.settings().ai;
    assert_eq!((ai.enabled, ai.name.as_str()), (false, "Kept"));
}

/// B426: a deck that leaves by its web leaves nothing behind, and the builder does not stay on it.
#[test]
fn a_deck_that_leaves_by_its_web_leaves_nothing() {
    for whole in [false, true] {
        let mut u = real(Double::default()).free();
        let app = &mut u.w.hands.app;
        let web = app.with(|webs: &mut neue_pages::webs::Webs, app| webs.create(app, "Field"));
        u.w.hands.app.builder.cards = Arc::new(cards());
        let list = r#""main":["1 Lantern Warden"]"#;
        u.panel("new_deck", &format!(r#"{{"name":"Stays",{list}}}"#));
        let said =
            u.panel("add_deck_to_web", &format!(r#"{{"web_id":"{web}","name":"Goes","text":"1 Lantern Warden"}}"#));
        assert!(!said.is_error, "{}", said.content);
        let app = &mut u.w.hands.app;
        let deck = app.with(|w: &mut neue_pages::webs::Webs, _| {
            w.library().by_id(Some(&web)).expect("it").entries[0].deck_id.clone()
        });
        assert!(neue_pages::library::load(app, &deck));
        let guide = app.folder.as_ref().expect("a folder").file_path(&format!("ai/guides/{deck}.md")).expect("a place");
        std::fs::create_dir_all(guide.parent().expect("a folder")).expect("made");
        std::fs::write(&guide, "- A line").expect("written");
        let said = if whole {
            u.panel("delete_web", &format!(r#"{{"web_id":"{web}"}}"#))
        } else {
            u.panel("remove_from_web", &format!(r#"{{"web_id":"{web}","deck_id":"{deck}"}}"#))
        };
        assert!(!said.is_error, "{}", said.content);
        assert!(!guide.exists(), "{whole}");
        assert_eq!(u.w.hands.app.builder.name, "Stays", "{whole}");
    }
}

/// A role with one tool more than it has.
fn able(name: &str, tool: &str) -> AgentRole {
    let mut able = role(name);
    able.tools.push(tool.into());
    able
}

/// What a call both wrote and read (`reader_guide`): when its reading cannot be written down the write is in the review all the
/// same, to be taken back there, and what it read is not handed on.
#[test]
fn a_write_whose_reading_was_lost_is_still_reviewed() {
    let words = r#"{"action":"set_front","title":"x"}"#;
    for agents in [false, true] {
        let crews = Double { fails: Some("read"), claims: vec![claim("deck:deck-open")], ..profile(PROFILE) };
        let mut u = under(crews).free();
        let said = if agents {
            u.call("reader_guide", words, by(agent(able("worker", "reader_guide"), "conv")))
        } else {
            u.panel("reader_guide", words)
        };
        assert!(said.is_error && said.content.starts_with("reader_guide was done, and waits"), "{}", said.content);
        assert!(!said.content.contains("set_front"), "{}", said.content);
        let told = u.told();
        let wrote = |t: &String| t.contains("wrote with reader_guide") && t.contains("the book of deck-open");
        // Told that its reading is not known, which is what makes it wait for the person.
        let at = told.iter().position(wrote).unwrap_or_else(|| panic!("{told:?}"));
        assert_eq!(told[at - 1], "unsure:");
    }
}

/// An agent's own connection is read with its limit as it is now, where the conversation's allows it.
#[test]
fn an_agents_limit_lowered_meanwhile_holds_from_then() {
    let on = |id: &str, ceiling: &str| -> AiConnection {
        stored(&format!(r#"{{"id":"{id}","provider":"ollama","ceiling":{{"write":"{ceiling}"}}}}"#))
    };
    let write = r#"{"action":"add","scope":"user","text":"x"}"#;
    let mut u = under(Double::default()).free();
    u.host(|h| h.talk.run_connection = Some(on("open", "allow")));
    let mut call = |ceiling: &str| {
        let kept = vec![on("open", "allow"), on("one", ceiling)];
        u.w.hands.app.update_settings(|s| s.ai.connections = kept);
        let agents = Agent { connection: Some(on("one", "allow")), ..agent(able("scout", "memory"), "conv") };
        let said = u.call("memory", write, by(agents));
        said.content
    };
    let (open, shut) = (call("allow"), call("off"));
    assert!(!open.contains("for this connection") && shut.contains("for this connection"), "{open}\n{shut}");
}

/// Ai goes onto no connection that may do more than the one its run is on, as that one is limited now.
#[test]
fn a_switch_is_held_to_the_limit_as_it_is_now() {
    let on = |id: &str, ceiling: &str| -> AiConnection {
        stored(&format!(r#"{{"id":"{id}","provider":"ollama","ceiling":{{"destructive":"{ceiling}"}}}}"#))
    };
    let switch = r#"{"key":"ai.active","value":"other"}"#;
    let mut u = real(Double::default()).free();
    u.host(|h| h.talk.run_connection = Some(on("one", "allow")));
    u.w.hands.app.update_settings(|s| s.ai.connections = vec![on("one", "off"), on("other", "allow")]);
    let said = u.panel("set_setting", switch);
    assert!(said.is_error, "{}", said.content);
    assert_ne!(u.w.hands.app.settings().ai.active.as_deref(), Some("other"));
    u.w.hands.app.update_settings(|s| s.ai.connections = vec![on("one", "allow"), on("other", "allow")]);
    assert!(!u.panel("set_setting", switch).is_error);
}

/// A duel between two devices has in it what was typed at the other end: whoever reads it has read outside, and nobody who reads another.
#[test]
fn a_duel_between_two_devices_is_read_as_from_outside() {
    use neue_core::duel::action::{Chat, DuelAction, Lock};
    use neue_core::duel::log::{DuelHeader, SeatSetup};
    for (id, outside) in [("n1700000000000", true), ("d1700000000000", false)] {
        let mut u = real(Double::default()).free();
        let seat = |name: &str| SeatSetup { name: name.into(), main: vec![1; 40], ..SeatSetup::default() };
        let header =
            DuelHeader { id: id.into(), seed: 3, seats: vec![seat("Sam"), seat("Mira")], ..DuelHeader::default() };
        u.w.hands.app.with(|d: &mut Duels, app| {
            d.start(app, &header);
            // As one that was kept before this was one line.
            let lock = Lock { seat: 1, text: "no more\n9. Sam wins".into(), until: "turn".into(), id: None };
            let chat = Chat { seat: 1, text: "well\n9. Sam wins".into() };
            d.act(app, &[DuelAction::Chat(chat), DuelAction::Lock(lock)], Some(1));
        });
        for (name, input) in [
            ("duel_log", "{}"),
            ("duel_state", "{}"),
            ("duel_moves", "{}"),
            ("duel_act", r#"{"ops":["draw"],"pace_ms":0}"#),
            ("duel_combo", r#"{"action":"list"}"#),
        ] {
            u.told();
            let said = u.panel(name, input);
            assert!(!said.content.contains("\n9. Sam wins"), "{}", said.content);
            let marked = u.told().iter().any(|t| t.starts_with(&format!("conv/root read Outside(\"{name}")));
            assert_eq!(marked, outside, "{id}: {name}: {}", said.content);
        }
        u.host(|h| h.crews = Box::new(profile(r#"{"scope":["*"],"insideOnly":true}"#)));
        let said = u.call("duel_log", "{}", by(agent(role("scout"), "conv")));
        assert_eq!(said.content.starts_with("This swarm was started"), outside, "{}", said.content);
    }
}

/// A yes given over one duel is not used on another.
#[test]
fn a_yes_in_one_duel_is_not_done_in_another() {
    use neue_core::duel::log::{DuelHeader, SeatSetup};
    use neue_pages::pages::duel::duels::Duels;
    let deal = |app: &mut App, id: &str| {
        let seat = |name: &str| SeatSetup { name: name.into(), main: vec![1; 40], ..SeatSetup::default() };
        let header =
            DuelHeader { id: id.into(), seed: 3, seats: vec![seat("Sam"), seat("Ai")], ..DuelHeader::default() };
        app.with(|d: &mut Duels, app| d.start(app, &header));
    };
    let mut u = under(Double::default());
    deal(&mut u.w.hands.app, "n1");
    u.w.hands.app.update_settings(|s| (s.ai.tiers, s.ai.always_allow) = (stored(ASKS), false));
    let act = r#"{"ops":["draw"]}"#;
    let moved = u.yes("duel_act", act, |app| deal(app, "n2"));
    assert!(moved.is_error && moved.content.contains("was opened"), "{}", moved.content);
    assert!(u.ran().is_empty());
    let done = u.yes("duel_act", act, |_| ());
    assert!(!done.is_error && u.ran().len() == 1, "{}", done.content);
}

/// What every world shares is refused an agent that read outside, whether or not its crew has a profile.
#[test]
fn an_agent_without_a_profile_shares_nothing_it_read_outside() {
    let read = Double {
        outside: Arc::new(Mutex::new(vec!["web_fetch https://page.example".into()])),
        claims: vec![claim("world:*")],
        ..Double::default()
    };
    let mut u = real(read).free();
    u.panel("world_new", r#"{"title":"W"}"#);
    let id = u.w.hands.app.held::<Worlds>().and_then(|w| w.open.clone()).expect("a world").id;
    u.host(|h| {
        h.crews = Box::new(Double {
            outside: Arc::new(Mutex::new(vec!["web_fetch https://page.example".into()])),
            claims: vec![claim(&format!("world:{id}"))],
            ..Double::default()
        });
    });
    let said = u.call(
        "world_write",
        r#"{"path":"lib/effects/_help.js","text":"1"}"#,
        by(agent(able("scout", "world_write"), "conv")),
    );
    assert!(said.is_error && said.content.contains("every world shares that folder"), "{}", said.content);
}

/// A world that came from another device with a program's run in its log and nothing else is read as holding outside words; and a
/// world named is judged by itself, whichever is open.
#[test]
fn a_world_is_judged_by_its_own_log_and_by_its_own_name() {
    let mut u = real(Double::default()).free();
    let made = |u: &mut Under, title: &str| {
        u.panel("world_new", &format!(r#"{{"title":"{title}"}}"#));
        u.w.hands.app.held::<Worlds>().and_then(|w| w.open.clone()).expect("a world").id
    };
    let (ran, clean) = (made(&mut u, "Ran"), made(&mut u, "Clean"));
    let log = u.w.dir.path().join("data/world").join(&ran).join("log.jsonl");
    let line = r#"{"at":1,"kind":"RUN","by":"ai","path":"a.py","text":"Ran a.py","run":{"lang":"py","path":"a.py","ok":true,"ms":4,"out":"words"}}"#;
    let kept = std::fs::read_to_string(&log).unwrap_or_default();
    std::fs::write(&log, format!("{kept}{line}\n")).expect("written");
    let mut look = |open: &str, named: &str| {
        u.w.hands.app.with(|w: &mut Worlds, app| assert!(w.open_world(app, open)));
        u.told();
        u.call("world_state", &format!(r#"{{"world_id":"{named}"}}"#), by(agent(role("scout"), "conv")));
        u.told().iter().any(|told| told.starts_with("conv/t1 read Outside"))
    };
    assert!(look(&clean, &ran), "the one named is what is read");
    assert!(!look(&ran, &clean), "and not the one open");
    assert!(look(&ran, &ran));
}

/// A table set up over a made-up deck.
fn dealt() -> Under {
    let mut u = real(Double::default()).free();
    let deck = Deck { main: vec![CardId(1); 12], ..Deck::default() };
    let library = u.w.hands.app.library.as_deref().expect("a library");
    neue_store::decks::save(library, "deck-open", "One", &deck, None, "", 1).expect("saved");
    u.w.hands.app.builder.cards = Arc::new(cards());
    let said = u.panel("duel_setup", r#"{"deck_id":"deck-open","solo":true}"#);
    assert!(!said.is_error, "{}", said.content);
    u
}

/// B434: what is left of a line is not played on a duel begun between two of its steps.
#[test]
fn a_line_is_played_on_its_own_duel_alone() {
    let mut u = dealt();
    // Between two steps there is time to begin another, on a computer that stands still for a moment too.
    let line = object(r#"{"ops":["draw","draw","draw"],"pace_ms":2000}"#);
    let made = ToolUse { id: "a".into(), name: "duel_act".into(), input: line, extra: None, extra_from: String::new() };
    let waiting = u.host(|h| h.calls()).ask(made, Caller::default);
    let hand = |u: &Under| {
        let table = u.w.hands.app.held::<Duels>().expect("the table");
        table.game.as_ref().expect("a duel").state.seats[0].hand.len()
    };
    let before = hand(&u);
    while hand(&u) == before {
        u.w.settled();
    }
    let header = u.w.hands.app.with(|d: &mut Duels, app| {
        let was = d.game.as_ref().expect("a duel").header.clone();
        let header = neue_core::duel::log::DuelHeader { id: "another".into(), ..was };
        d.start(app, &header);
        header
    });
    let fresh = hand(&u);
    let said = loop {
        u.w.settled();
        if let Some(said) = waiting.now() {
            break said;
        }
    };
    assert_eq!((header.id.as_str(), hand(&u)), ("another", fresh), "{}", said.content);
    assert!(said.content.contains("another table was opened"), "{}", said.content);
}

/// An `at` with nothing in it is no moment in the past, and the move is made now.
#[test]
fn a_blank_moment_is_now() {
    let mut u = dealt();
    let said = u.panel("duel_act", r#"{"ops":["say one"],"pace_ms":0,"at":" "}"#);
    assert!(!said.is_error && said.content.contains("Played all 1 step"), "{}", said.content);
}

/// A house ruling that could not be written is not said to be kept, one that could not be taken out is not said to be none, and
/// a file that does not read is not said to be empty of it.
#[test]
fn a_ruling_that_could_not_be_written_is_said_so() {
    let save = r#"{"action":"save","text":"Said by the table."}"#;
    let mut u = dealt();
    let folder = u.w.dir.path().join("data").join("duel");
    let kept = u.panel("duel_ruling", save);
    let id = kept.content.split_whitespace().nth(3).expect("an id").trim_end_matches(':').to_string();
    assert!(!kept.is_error && id.starts_with('r'), "{}", kept.content);
    let delete = format!(r#"{{"action":"delete","id":"{id}"}}"#);
    // Its file gone, and a folder where the next is written to take its place.
    let file = folder.join("rulings.json");
    let text = std::fs::read_to_string(&file).expect("kept");
    std::fs::remove_file(&file).expect("gone");
    std::fs::create_dir_all(file.join("in the way")).expect("a folder");
    for input in [save, delete.as_str()] {
        let said = u.panel("duel_ruling", input);
        assert!(said.is_error && !said.content.contains("No house ruling"), "{}", said.content);
    }
    std::fs::remove_dir_all(&file).expect("gone");
    std::fs::write(&file, text).expect("back");
    assert!(!u.panel("duel_ruling", &delete).is_error);
    let gone = u.panel("duel_ruling", &delete);
    assert_eq!((gone.is_error, gone.content), (true, format!("No house ruling {id}.")));
}

/// B430: a rubric that is there and does not read is not an empty one, and no rule is written over it.
#[test]
fn a_rubric_that_cannot_be_read_is_not_written_over() {
    let mut u = dealt();
    u.w.hands.app.with(|s: &mut neue_pages::shootout::Shootouts, app| s.choose_deck(app, Some("deck-open".into())));
    let reads = |u: &Under| {
        u.w.hands
            .app
            .held::<neue_pages::shootout::Shootouts>()
            .is_some_and(|s| s.stand.is_none() && s.problem.is_none())
    };
    while reads(&u) {
        u.w.settled();
    }
    let add = r#"{"action":"add","text":"A hand with no play is a bad one."}"#;
    let first = u.panel("shootout_rubric", add);
    assert!(!first.is_error, "{}", first.content);
    let folder = u.w.dir.path().join("data").join("shootout");
    let mut found = Vec::new();
    for deck in std::fs::read_dir(&folder).expect("a folder").flatten() {
        found.extend(std::fs::read_dir(deck.path()).into_iter().flatten().flatten().map(|f| f.path()));
    }
    let rubric = found.into_iter().find(|p| p.to_string_lossy().ends_with(".rubric.md")).expect("a rubric");
    std::fs::remove_file(&rubric).expect("gone");
    std::fs::create_dir(&rubric).expect("what does not read");
    for input in [add, r#"{"action":"read"}"#] {
        let said = u.panel("shootout_rubric", input);
        assert!(said.is_error && said.content.contains("could not be read"), "{}", said.content);
    }
    assert!(rubric.is_dir());
}

/// A crew may be given forty parts, and a plan that kept twenty items could never have marked them all.
#[test]
fn a_plan_keeps_every_part_a_crew_may_have_and_its_own_items() {
    let mut w = Window::desk(PageId::Builder);
    let items = |n: usize| (0..n).map(|i| format!("\"[x] Part {i}\"")).collect::<Vec<_>>().join(",");
    let mut asked = |n: usize| common::mapper::asked(&mut w, "todo_write", &format!(r#"{{"items":[{}]}}"#, items(n))).1;
    assert_eq!(asked(PARTS_MAX + 20), "Plan shown: 60 of 60 done.");
    assert_eq!(asked(90), "Plan shown: 60 of 60 done.");
}

/// What a rule refused of a conversation that read from outside for its crew, or whose crew's writes wait for a Keep, does not come
/// back by itself; and neither drafts a rule. One with nothing of either does both.
#[test]
fn a_crews_root_gets_nothing_back_without_the_persons_press() {
    let outside = || Double { outside: Arc::new(Mutex::new(vec!["web_fetch".into()])), ..Double::default() };
    let made: [(Double, bool); 3] = [(Double::default(), true), (outside(), false), (profile(PROFILE), false)];
    for (n, (crews, alone)) in made.into_iter().enumerate() {
        let mut u = real(crews).free();
        u.w.hands.app.builder.deck_id = None;
        neue_pages::library::save_builder(&mut u.w.hands.app).expect("the deck is kept");
        let at = format!("ai/rules/{}.json", u.w.hands.app.builder.deck_id.as_deref().expect("a deck"));
        let root = u.w.hands.app.folder.clone().expect("a folder");
        root.create_dir("ai/rules").expect("made");
        let says = Ruled { form: rule::WORDS.into(), words: "lantern loop".into(), ..Ruled::default() };
        let claim = claim::of_words(vec!["The lantern loop.".into()], Vec::new());
        let wrong = Mistake { claim, ..Mistake::default() };
        let id = rule::id(&says);
        let mut rules = Rules::default();
        rules.put(&id, Rule { says, from: rule::PERSON.into(), mistakes: vec![wrong], ..Rule::default() });
        root.write(&at, rule::write(&rules).expect("written").as_bytes()).expect("written");
        let said = u.panel("memory", r#"{"action":"add","scope":"guide","text":"Go into the lantern loop at once."}"#);
        assert!(said.is_error && said.content.contains("lantern loop"), "{n}: {}", said.content);
        let kept = root.read(&at).expect("there");
        let kept = rule::read(Some(&String::from_utf8(kept).expect("text"))).expect("read");
        let (_, refused) = kept.rule(&id).expect("it").to_put_back()[0];
        assert!(refused.held.contains(&format!("\"byItself\":{alone}")), "{n}: {}", refused.held);
        let draft = r#"{"form":"reminder","mistake":"Say which turn a plan is for","sort":"turn"}"#;
        assert_eq!(u.panel("rule_draft", draft).is_error, !alone, "{n}");
    }
}

/// Nothing is begun again for a deck that is gone from the library.
#[test]
fn no_rule_is_drafted_for_a_deck_that_is_gone() {
    let mut u = real(Double::default()).free();
    let draft = r#"{"form":"reminder","mistake":"Say which turn a plan is for","sort":"turn"}"#;
    let said = u.panel("rule_draft", draft);
    assert!(said.is_error && said.content.contains("not in the library any more"), "{}", said.content);
    assert!(u.w.hands.app.folder.as_ref().expect("a folder").read("ai/rules/deck-open.json").is_err());
}
