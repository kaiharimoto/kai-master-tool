//! What holds of Ai's tools whatever they are asked: every one is answered, none does what is the person's alone, a stop is
//! heard at once, and one that breaks down is an answer (`ArchitectureLawTest`, `AiPermissionsTest`, `AiToolsTest`).

mod common;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::task::Poll;
use std::time::Duration;

use common::window::Window;
use neue_core::ai::agent_loop::ToolRunner;
use neue_core::ai::ai_tools;
use neue_core::ai::asked::{Asked, Said};
use neue_core::ai::chat::{ToolResult, ToolUse};
use neue_core::ai::crew::agent_role;
use neue_core::ai::crew::claim_board::Claim;
use neue_core::ai::crew::run_profile::RunProfile;
use neue_core::ai::tool_tiers;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::json::{Element, Object, parse};
use neue_core::kotlinx::{self, Config, Typed};
use neue_core::stored::generated::AiConnection;
use neue_pages::shell::{App, PageId};
use neue_pages::tools::crews::{Agent, Before, Crews, NoCrews, Read, Waits, Wrote};
use neue_pages::tools::{Answer, Caller, Desk, Ends, Group, Host, Reply, Runner, Study};

/// Tools whose group is not here yet, each to go from this list with the slice that brings it.
const NOT_YET: &[&str] = &[
    "run_instrument",
    "delegate",
    "consult",
    "watch_video",
    "present_state",
    "present_edit",
    "present_view",
    "duel_state",
    "duel_moves",
    "duel_solve",
    "duel_search",
    "duel_opponent",
    "duel_act",
    "duel_peek",
    "duel_log",
    "duel_setup",
    "duel_combo",
    "duel_ruling",
    "duel_watch",
    "duel_records",
    "duel_ladder",
    "duel_review",
    "value_propose",
    "match_request",
    "match_results",
    "world_state",
    "world_new",
    "world_write",
    "world_read",
    "world_run",
    "world_tool",
    "world_show",
    "world_app",
    "world_open",
    "fx_state",
    "fx_check",
    "fx_request",
    "fx_target",
    "mapper_library",
    "mapper_starters",
    "mapper_map",
    "mapper_preset",
    "deck_compare",
    "mapper_ablate",
    "mapper_stress",
    "deck_ratios",
    "mapper_solve",
    "train_status",
    "train_start",
    "train_pause",
    "train_tune",
    "train_gate",
    "eval_heldout",
    "course_state",
    "course_chapters",
    "course_read",
    "course_frames",
    "course_pictures",
    "course_notes",
    "course_page_save",
    "browser_open",
    "browser_read",
    "browser_elements",
    "browser_click",
    "browser_scroll",
    "browser_screenshot",
    "replay_read",
    "replay_notes",
    "course_replays",
    "course_cards",
    "notes_coverage",
    "playbook_check",
    "agent_roles",
    "agent_spawn",
    "agent_wait",
    "agent_send",
    "agent_inbox",
    "agent_status",
    "agent_cancel",
    "profile_propose",
    "brain_check",
    "brain_candidates",
    "brain_hypothesis",
    "brain_measure",
    "schedule_run",
    "code_propose",
    "code_run",
    "code_admit",
    "code_list",
    "code_apply",
    "tell_claude",
];

fn input(text: &str) -> Object {
    match parse(text).expect("JSON") {
        Element::Object(o) => o,
        other => panic!("{other:?}"),
    }
}

/// A stored value from its text, its other fields as they begin.
fn stored<T: Typed>(text: &str) -> T {
    kotlinx::decode(text, &Config::DEFAULT).expect("stored")
}

fn tool(name: &str, text: &str) -> ToolUse {
    ToolUse { id: "call".into(), name: name.into(), input: input(text), extra: None, extra_from: String::new() }
}

fn host<R>(w: &mut Window, with: impl FnOnce(&mut Host, &mut App) -> R) -> R {
    w.hands.app.with(with)
}

/// A call of the panel's, answered; whatever it asks is refused.
fn answered(w: &mut Window, name: &str, text: &str) -> ToolResult {
    let waiting = host(w, |h, _| h.calls()).ask(tool(name, text), Caller::default);
    for _ in 0..2_000 {
        w.settled();
        if let Some(result) = waiting.now() {
            return result;
        }
        host(w, |h, app| {
            if let Some((id, asked)) = h.asking().map(|(id, asked)| (id, asked.clone())) {
                let no = matches!(asked, Asked::Confirm { .. });
                h.say(app, id, if no { Said::Confirmed(false) } else { Said::Words("no".into()) });
            }
        });
        std::thread::sleep(Duration::from_millis(1));
    }
    panic!("{name} never came back")
}

/// `everyToolOfferedIsAnswered`: a model is never offered what nothing answers.
#[test]
fn every_tool_offered_is_answered() {
    let mut w = Window::bare(neue_pages::builder::Form::Desk, (1280, 800), 1.0);
    let mut silent = Vec::new();
    for spec in ai_tools::all() {
        // Asked of the groups alone, with nothing in it: what matters is that one of them knows the name.
        if !host(&mut w, |h, app| h.knows(app, &spec.name)) {
            silent.push(spec.name.as_str());
        }
    }
    assert!(ai_tools::all().len() > 100);
    assert_eq!(silent, NOT_YET, "offered to Ai, answered by nothing");
}

/// `thePagesAiMayGoToAreTheAppsPages`.
#[test]
fn the_pages_ai_may_go_to_are_the_apps_pages() {
    let mut w = Window::bare(neue_pages::builder::Form::Desk, (1280, 800), 1.0);
    assert_eq!(ai_tools::PAGES.len(), PageId::ALL.len());
    for page in ai_tools::PAGES {
        let result = answered(&mut w, "navigate", &format!("{{\"page\":\"{page}\"}}"));
        assert!(!result.is_error, "{page}: {}", result.content);
        assert_eq!(w.hands.shell.page().title().to_uppercase(), *page);
    }
}

/// `whatOnlyThePersonDoesIsNeverRunAction`, `runActionNeverAnswersAShootoutHandAsThePerson` and
/// `runActionNeverMovesThePersonsSeatAtTheTable`: each action of the person's is refused in words and does nothing.
#[test]
fn run_action_never_does_what_is_the_persons_alone() {
    let mut w = Window::bare(neue_pages::builder::Form::Desk, (1280, 800), 1.0);
    for action in DeskAction::person_only() {
        let name = action.name();
        let result = answered(&mut w, "run_action", &format!("{{\"action\":\"{name}\"}}"));
        assert!(result.is_error && result.content.contains("the person's own"), "{name}: {}", result.content);
        let told = match name {
            "WORLD_RUN" => "world_run",
            n if n.starts_with("SHOOTOUT_") => "Shootout asks you",
            _ => "duel_act",
        };
        assert!(result.content.contains(told), "{name}: {}", result.content);
    }
    for action in DeskAction::ENTRIES.iter().filter(|a| !a.ai_may_run() && !DeskAction::person_only().contains(a)) {
        let result = answered(&mut w, "run_action", &format!("{{\"action\":\"{}\"}}", action.name()));
        assert_eq!(result.content, format!("No action {}.", action.name()));
    }
    // On the Duel page undo may take back the person's last move.
    w.go(PageId::Duel);
    for action in ["UNDO", "REDO"] {
        let result = answered(&mut w, "run_action", &format!("{{\"action\":\"{action}\"}}"));
        assert!(result.is_error && result.content.contains("take-back"), "{}", result.content);
    }
}

/// Every action `run_action` may run is run, and none of them ends the app.
#[test]
fn every_action_ai_may_run_runs() {
    let may: Vec<DeskAction> = DeskAction::ENTRIES.iter().copied().filter(|a| a.ai_may_run()).collect();
    assert!(may.len() > 80, "{}", may.len());
    for action in may {
        let mut w = Window::bare(neue_pages::builder::Form::Desk, (1280, 800), 1.0);
        let result = answered(&mut w, "run_action", &format!("{{\"action\":\"{}\"}}", action.name()));
        assert_eq!((result.is_error, result.content), (false, format!("Done: {}.", action.name())));
    }
}

fn prefs(w: &mut Window, change: impl FnOnce(&mut neue_core::stored::generated::AiPrefs)) {
    w.hands.app.update_settings(|s| change(&mut s.ai));
}

/// `aCallIsJudgedByEveryTierItNeeds`.
#[test]
fn a_call_is_judged_by_every_tier_it_needs() {
    let mut w = Window::bare(neue_pages::builder::Form::Desk, (1280, 800), 1.0);
    let local: AiConnection = stored(r#"{"id":"c-local","provider":"ollama","ceiling":{"outward":"off"}}"#);
    prefs(&mut w, |ai| {
        ai.connections = vec![local];
        ai.active = Some("c-local".into());
    });
    for call in ["{\"code\":\"print(1)\",\"lang\":\"py\"}", "{\"path\":\"lab/odds.py\"}"] {
        let py = answered(&mut w, "world_run", call);
        assert!(py.is_error && py.content.starts_with("Reaching outside the app"), "{}", py.content);
        assert!(py.content.contains("Python") && tool_tiers::refused(&py.content), "{}", py.content);
    }
    let js = answered(&mut w, "world_run", "{\"code\":\"1+1\",\"lang\":\"js\"}");
    assert!(!tool_tiers::refused(&js.content), "JavaScript is a change only: {}", js.content);
    prefs(&mut w, |ai| {
        (ai.connections, ai.active) = (Vec::new(), None);
        ai.tiers = stored(r#"{"write":"off"}"#);
    });
    let imported = answered(&mut w, "import_ygopro_deck", "{\"deck_number\":1}");
    assert!(imported.is_error && imported.content.starts_with("Changing"), "{}", imported.content);
    assert!(tool_tiers::refused(&imported.content));
    prefs(&mut w, |ai| {
        ai.tiers = stored(r#"{"destructive":"off"}"#);
        ai.always_allow = true;
    });
    let calls = host(&mut w, |h, _| h.calls());
    let waiting = calls.ask(tool("world_app", "{\"action\":\"delete\",\"slug\":\"notes\"}"), Caller::default);
    w.settled();
    assert!(host(&mut w, |h, _| h.asking().is_none()), "refused, never asked");
    let deleted = waiting.now().expect("answered");
    assert!(deleted.is_error && deleted.content.starts_with("Deleting is turned off"), "{}", deleted.content);
}

/// An agent that claimed one deck's guide.
struct OneClaim;

impl Crews for OneClaim {
    fn outside_of(&self, _: &str, _: &str) -> Vec<String> {
        Vec::new()
    }

    fn profile_of(&self, _: &str) -> Option<RunProfile> {
        None
    }
    fn before_root_tool(&mut self, of: &str) -> Waits<Option<String>> {
        NoCrews.before_root_tool(of)
    }
    fn claims_of(&self, _: &Agent) -> Vec<Claim> {
        vec![Claim { resource: "guide:deck-open".into(), write: true }]
    }
    /// The person says yes, and has opened another deck by then.
    fn ask(&mut self, _: &Agent, _: &str, _: &str, _: &str) -> Waits<Option<String>> {
        Box::new(|app| {
            app.builder.deck_id = Some("deck-far".into());
            Poll::Ready(None)
        })
    }
    fn snapshot(&self, _: &App, _: &str, _: &[String]) -> Before {
        Vec::new()
    }
    fn read(&mut self, _: &str, _: &str, _: &Read) {}
    fn wrote(&mut self, _: &App, _: Wrote<'_>, _: &str, _: &str, _: &Before) {}
}

/// A crew the person started whose tasks read from outside the app while the person was asked.
struct ReadOutside(Arc<Mutex<bool>>);

impl Crews for ReadOutside {
    fn outside_of(&self, crew: &str, task: &str) -> Vec<String> {
        assert_eq!((crew, task), ("conv", "root"));
        if *self.0.lock().unwrap() { vec!["web_search: a made-up deck".into()] } else { Vec::new() }
    }
    fn profile_of(&self, of: &str) -> Option<RunProfile> {
        (of == "conv").then(|| stored(r#"{"tiers":{"write":"ask","destructive":"ask"},"scope":["*"]}"#))
    }
    fn before_root_tool(&mut self, of: &str) -> Waits<Option<String>> {
        NoCrews.before_root_tool(of)
    }
    fn claims_of(&self, agent: &Agent) -> Vec<Claim> {
        NoCrews.claims_of(agent)
    }
    fn ask(&mut self, agent: &Agent, tool: &str, title: &str, detail: &str) -> Waits<Option<String>> {
        NoCrews.ask(agent, tool, title, detail)
    }
    fn snapshot(&self, app: &App, tool: &str, needs: &[String]) -> Before {
        NoCrews.snapshot(app, tool, needs)
    }
    fn read(&mut self, _: &str, _: &str, _: &Read) {}
    fn wrote(&mut self, _: &App, _: Wrote<'_>, _: &str, _: &str, _: &Before) {}
}

/// What can neither wait for a Keep nor be taken back is refused to a crew's root that read outside the app, before anyone is
/// asked and again as it would run.
#[test]
fn nothing_is_deleted_or_set_after_reading_outside() {
    let mut w = Window::bare(neue_pages::builder::Form::Desk, (1280, 800), 1.0);
    let read = Arc::new(Mutex::new(false));
    host(&mut w, |h, _| {
        h.crews = Box::new(ReadOutside(read.clone()));
        h.talk.session = Some(neue_core::ai::chat::AiSession::new("conv"));
    });
    prefs(&mut w, |ai| ai.tiers = stored(r#"{"write":"ask"}"#));
    let sets = || tool("set_setting", r#"{"key":"theme","value":"INK"}"#);
    let calls = host(&mut w, |h, _| h.calls());
    let waiting = calls.ask(sets(), Caller::default);
    w.settled();
    let id = host(&mut w, |h, _| h.asking().map(|(id, _)| id));
    let id = id.unwrap_or_else(|| panic!("the person is not asked: {:?}", waiting.now()));
    *read.lock().unwrap() = true;
    host(&mut w, |h, app| h.say(app, id, Said::Confirmed(true)));
    w.settled();
    let why = waiting.now().expect("answered");
    assert!(why.is_error && why.content.starts_with("Not done: this task"), "{}", why.content);
    let waiting = calls.ask(sets(), Caller::default);
    w.settled();
    assert!(waiting.now().expect("answered").is_error && host(&mut w, |h, _| h.asking().is_none()), "nobody is asked");
    // In a conversation that is no crew's it is done.
    host(&mut w, |h, _| h.talk.session = Some(neue_core::ai::chat::AiSession::new("other")));
    let waiting = calls.ask(sets(), Caller::default);
    w.settled();
    let id = host(&mut w, |h, _| h.asking().map(|(id, _)| id)).expect("the person is asked");
    host(&mut w, |h, app| h.say(app, id, Said::Confirmed(true)));
    w.settled();
    let done = waiting.now().expect("answered");
    assert!(!done.is_error, "{}", done.content);
}

/// What a file of Ai's says.
fn kept(w: &Window, path: &str) -> Option<String> {
    let root = w.hands.app.folder.as_ref().expect("a folder");
    root.read(&format!("ai/{path}")).ok().map(|b| String::from_utf8(b).expect("text"))
}

/// An agent writes where its claim was judged, whatever is open; and only a number of its own is a proof there.
#[test]
fn an_agent_writes_the_guide_it_claimed() {
    let mut w = Window::bare(neue_pages::builder::Form::Desk, (1280, 800), 1.0);
    w.hands.app.builder.deck_id = Some("deck-open".into());
    let turn = |text: &str| stored::<neue_core::ai::chat::ChatTurn>(text);
    let said = |words: &str| turn(&format!(r#"{{"role":"USER","parts":[{{"type":"text","text":"{words}"}}]}}"#));
    host(&mut w, |h, _| {
        h.crews = Box::new(OneClaim);
        let mut s = neue_core::ai::chat::AiSession::new("conv");
        s.turns = vec![said("I see it in 34% of hands.")];
        h.talk.session = Some(s);
    });
    let by = |turns: Vec<neue_core::ai::chat::ChatTurn>| {
        let role = agent_role::named(Some("worker")).expect("a role");
        let (crew, task, mode) = ("conv".into(), "t1".into(), "chat".into());
        let agent = Agent { crew, task, role, mode, connection: None, turns };
        move || Caller { agent: Some(agent), ..Caller::default() }
    };
    prefs(&mut w, |ai| ai.tiers = stored(r#"{"write":"ask"}"#));
    let mut asks = |turns, text: &str| {
        w.hands.app.builder.deck_id = Some("deck-open".into());
        let input = format!(r#"{{"action":"add","scope":"guide","text":"{text}"}}"#);
        let waiting = host(&mut w, |h, _| h.calls()).ask(tool("memory", &input), by(turns));
        w.settled();
        waiting.now().expect("answered")
    };
    let plain = asks(Vec::new(), "Lines: hold on.");
    assert!(!plain.is_error, "{}", plain.content);
    let theirs = asks(Vec::new(), "Lines: 34% of hands.");
    assert!(theirs.is_error, "the panel's number is no agent's proof: {}", theirs.content);
    let own = asks(vec![said("It is 34% of hands.")], "Lines: 34% of hands.");
    assert!(!own.is_error, "{}", own.content);
    assert!(
        kept(&w, "guides/deck-open.md").is_some_and(|t| t.starts_with("# How this deck plays") && t.contains("34%"))
    );
    assert_eq!(kept(&w, "guides/deck-far.md"), None);
}

/// What a run leaves for its end: that it used its room in the guide, the report it filed, what the summary must keep; and a book
/// the desk writes now is read here and not written.
#[test]
fn a_run_says_what_it_leaves() {
    let mut w = Window::bare(neue_pages::builder::Form::Desk, (1280, 800), 1.0);
    w.hands.app.builder.deck_id = Some("deck-open".into());
    host(&mut w, |h, _| {
        let mut s = neue_core::ai::chat::AiSession::new("conv");
        (s.mode, s.deck_id) = ("tune".into(), Some("deck-open".into()));
        h.talk.session = Some(s);
        h.talk.guide_start = Some((0, 5, "Quick".into()));
        h.talk.desk_writes = vec!["deck-open".into()];
    });
    let long = answered(&mut w, "memory", r#"{"action":"add","scope":"guide","text":"Lines: hold on."}"#);
    assert!(long.is_error && long.content.contains("at Quick"), "{}", long.content);
    let filed = answered(
        &mut w,
        "session_report",
        r#"{"summary":"Held.","understanding":61,"playing":2,"mirror":3,"why":"So."}"#,
    );
    assert!(!filed.is_error, "{}", filed.content);
    answered(&mut w, "compact", r#"{"focus":"the siding"}"#);
    let book = answered(&mut w, "reader_guide", r#"{"action":"set_front","big_idea":"Hold."}"#);
    assert!(book.is_error && book.content.starts_with("Heavy Swarm is studying"), "{}", book.content);
    host(&mut w, |h, _| {
        assert!(h.talk.guide_filled.as_deref().is_some_and(|t| t.starts_with("This run used all of its room")));
        assert_eq!(h.talk.report.as_ref().map(|r| r.understanding), Some(61));
        assert_eq!(h.talk.compact, Some(Some("the siding".into())));
        // Any other conversation has no such room.
        h.talk.session.as_mut().expect("one").mode = "chat".into();
        h.talk.desk_writes.clear();
    });
    let short = answered(&mut w, "memory", r#"{"action":"add","scope":"guide","text":"Lines: hold on."}"#);
    assert!(!short.is_error, "{}", short.content);
    // A study's words go to the study, not to the conversation on the panel.
    host(&mut w, |h, _| h.talk.guide_filled = None);
    let study = Study { deck: "deck-far".into(), room: Some((0, 3, "Study".into())), ..Study::default() };
    let its = study.filled.clone();
    let calls = host(&mut w, |h, _| h.calls());
    let one = tool("memory", r#"{"action":"add","scope":"guide","text":"Lines: hold on."}"#);
    let waiting = calls.ask(one, move || Caller { study: Some(study), ..Caller::default() });
    w.settled();
    assert!(waiting.now().expect("answered").is_error);
    assert!(its.lock().expect("whole").as_deref().is_some_and(|t| t.contains("at Study")));
    assert!(host(&mut w, |h, _| h.talk.guide_filled.is_none()));
}

/// A phone or a tablet is offered no crews, and a word to Claude only while Claude at the desk is on.
#[test]
fn what_is_offered_is_what_there_is_here() {
    let offers = |w: &mut Window, name: &str| host(w, |h, app| h.tools(app).iter().any(|t| t.name == name));
    let mut w = Window::bare(neue_pages::builder::Form::Desk, (1280, 800), 1.0);
    assert!(offers(&mut w, "agent_spawn") && !offers(&mut w, "tell_claude"));
    w.hands.app.update_settings(|s| s.operator.on = true);
    assert!(offers(&mut w, "tell_claude"));
    let mut w = Window::bare(neue_pages::builder::Form::Tablet, (1280, 800), 1.0);
    w.hands.app.update_settings(|s| s.operator.on = true);
    assert!(!offers(&mut w, "agent_spawn") && !offers(&mut w, "tell_claude") && offers(&mut w, "edit_deck"));
    assert_eq!(
        answered(&mut w, "agent_spawn", "{}").content,
        "There is no tool agent_spawn in this version of the app."
    );
}

/// The tools of a test's own.
struct Odd(Arc<Mutex<Vec<String>>>);

impl Group for Odd {
    fn answer(&mut self, desk: &mut Desk<'_>, name: &str, _: &Object) -> Option<Reply> {
        match name {
            // Two holders deep when it falls.
            "goldfish" | "web_search" => desk.app.with(|webs: &mut neue_pages::webs::Webs, _| {
                panic!("the {} fell in", webs.library().webs.len());
            }),
            "web_fetch" => {
                self.0.lock().unwrap().push(format!("{name} by {:?}", desk.talk.tool));
                let gone = Gone(self.0.clone());
                Some(Reply::Waits(Box::new(move |_| {
                    let _ = &gone;
                    std::task::Poll::Pending
                })))
            }
            _ => None,
        }
    }
}

/// Says that it was let go of.
struct Gone(Arc<Mutex<Vec<String>>>);

impl Drop for Gone {
    fn drop(&mut self) {
        self.0.lock().unwrap().push("let go".into());
    }
}

/// One tool that breaks down is an answer, and the next is answered as if nothing had happened.
#[test]
fn a_tool_that_breaks_down_is_an_answer() {
    let mut w = Window::bare(neue_pages::builder::Form::Desk, (1280, 800), 1.0);
    host(&mut w, |h, _| h.join(Box::new(Odd(Arc::default()))));
    let quiet = std::panic::take_hook();
    std::panic::set_hook(Box::new(|_| {}));
    let fell = answered(&mut w, "web_search", "{\"query\":\"x\"}");
    std::panic::set_hook(quiet);
    assert_eq!((fell.content.as_str(), fell.is_error), ("web_search failed: the 0 fell in", true));
    assert_eq!(answered(&mut w, "list_decks", "{}").content, "No decks.");
    host(&mut w, |h, _| assert_eq!((&h.talk.tool, &h.talk.working), (&None, &None)));
}

/// A run on a thread of its own is answered by the window, and a stop ends its wait at once: what the call began is let go
/// of, and what it asked the person is withdrawn.
#[test]
fn a_stop_ends_the_wait_and_withdraws_the_call() {
    let mut w = Window::bare(neue_pages::builder::Form::Desk, (1280, 800), 1.0);
    let told = Arc::new(Mutex::new(Vec::new()));
    host(&mut w, |h, _| h.join(Box::new(Odd(told.clone()))));
    let stop: Arc<Mutex<Option<Ends>>> = Arc::default();
    let begin = |w: &mut Window, call: ToolUse| {
        let (calls, stop) = (host(w, |h, _| h.calls()), stop.clone());
        std::thread::spawn(move || {
            let until = move |ends: Ends| {
                *stop.lock().unwrap() = Some(ends);
                Box::new(()) as Box<dyn std::any::Any>
            };
            Runner { calls, caller: Arc::new(Caller::default), until: Box::new(until) }.run(&call)
        })
    };
    let until = |w: &mut Window, done: &dyn Fn(&mut Window) -> bool| {
        for _ in 0..2_000 {
            w.settled();
            if done(w) {
                return;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        panic!("it never came");
    };
    // Answered.
    let run = begin(&mut w, tool("list_decks", "{}"));
    until(&mut w, &|_| run.is_finished());
    assert_eq!(run.join().unwrap().expect("an answer").content, "No decks.");
    // Stopped while a tool works.
    let run = begin(&mut w, tool("web_fetch", "{\"url\":\"https://example.org\"}"));
    until(&mut w, &|_| !told.lock().unwrap().is_empty());
    let ends = stop.lock().unwrap().take().expect("a wait");
    ends();
    assert!(run.join().unwrap().is_err());
    w.settled();
    assert_eq!(*told.lock().unwrap(), ["web_fetch by Some(\"web_fetch\")", "let go"]);
    host(&mut w, |h, _| assert_eq!((&h.talk.tool, &h.talk.working), (&None, &None)));
    // Stopped while the person is asked.
    let run = begin(&mut w, tool("delete_deck", "{\"deck_id\":\"deck-1\"}"));
    until(&mut w, &|w| host(w, |h, _| h.asking().is_some()));
    let ends = stop.lock().unwrap().take().expect("a wait");
    ends();
    assert!(run.join().unwrap().is_err());
    w.settled();
    host(&mut w, |h, _| assert!(h.asking().is_none()));
}

/// Two questions stand one after the other, and an answer to one that is gone is nothing.
#[test]
fn the_person_is_asked_one_thing_at_a_time() {
    let mut w = Window::bare(neue_pages::builder::Form::Desk, (1280, 800), 1.0);
    let calls = host(&mut w, |h, _| h.calls());
    let ask =
        |q: &str| calls.ask(tool("ask_user", &format!("{{\"question\":\"{q}\",\"options\":[]}}")), Caller::default);
    let (one, two) = (ask("One?"), ask("Two?"));
    w.settled();
    let now = |w: &mut Window| {
        host(w, |h, _| match h.asking() {
            Some((id, Asked::Question { question, .. })) => (id, question.clone()),
            other => panic!("{other:?}"),
        })
    };
    let (first, question) = now(&mut w);
    assert_eq!(question, "One?");
    host(&mut w, |h, app| h.say(app, first, Said::Words("1".into())));
    assert_eq!(one.now().expect("answered").content, "The person answered: 1");
    let (second, question) = now(&mut w);
    assert_eq!(question, "Two?");
    host(&mut w, |h, app| h.say(app, first, Said::Words("again".into())));
    assert!(two.now().is_none());
    host(&mut w, |h, app| h.say(app, second, Said::Words("2".into())));
    assert_eq!(two.now().expect("answered").content, "The person answered: 2");
    assert!(w.hands.app.settings().ai.panel_open, "the panel comes out for a question");
}

/// Answers whoever waits even when the window is let go of first.
#[test]
fn a_window_that_closes_ends_every_wait() {
    let mut w = Window::bare(neue_pages::builder::Form::Desk, (1280, 800), 1.0);
    let calls = host(&mut w, |h, _| h.calls());
    let waiting = calls.ask(tool("ask_user", "{\"question\":\"Why?\",\"options\":[]}"), Caller::default);
    w.settled();
    drop(w);
    let done = Arc::new(AtomicBool::new(false));
    let told = done.clone();
    std::thread::spawn(move || {
        assert_eq!(waiting.wait(), None);
        told.store(true, Ordering::Release);
    })
    .join()
    .unwrap();
    assert!(done.load(Ordering::Acquire));
    let _ = Answer::default();
}
