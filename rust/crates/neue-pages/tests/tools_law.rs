//! What holds of Ai's tools whatever they are asked: every one is answered, none does what is the person's alone, a stop is
//! heard at once, and one that breaks down is an answer (`ArchitectureLawTest`, `AiPermissionsTest`, `AiToolsTest`).

mod common;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::window::Window;
use neue_core::ai::agent_loop::ToolRunner;
use neue_core::ai::ai_tools;
use neue_core::ai::asked::{Asked, Said};
use neue_core::ai::chat::{ToolResult, ToolUse};
use neue_core::ai::tool_tiers;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::json::{Element, Object, parse};
use neue_core::kotlinx::{self, Config, Typed};
use neue_core::stored::generated::AiConnection;
use neue_pages::shell::{App, PageId};
use neue_pages::tools::{Answer, Caller, Desk, Ends, Group, Host, Reply, Runner};

/// Tools whose group is not here yet, each to go from this list with the slice that brings it.
const NOT_YET: &[&str] = &[
    "analyze_deck",
    "list_webs",
    "get_web",
    "get_siding",
    "side_coverage",
    "side_choose",
    "run_instrument",
    "create_web",
    "add_deck_to_web",
    "set_web_entry",
    "set_web_notes",
    "remove_from_web",
    "delete_web",
    "set_siding_plan",
    "memory",
    "memory_read",
    "skill_view",
    "skill_manage",
    "session_search",
    "ygopro_tournament_decks",
    "ygopro_deck",
    "ygopro_player",
    "import_ygopro_deck",
    "ygopro_field_snapshot",
    "field_profile",
    "field_compare",
    "past_format",
    "calculate",
    "hand_odds",
    "todo_write",
    "web_search",
    "web_fetch",
    "rulings",
    "banlist",
    "archetype_guide",
    "delegate",
    "consult",
    "prep_state",
    "set_event",
    "log_game",
    "matchup_matrix",
    "expected_winrate",
    "drill",
    "predict",
    "express",
    "session_report",
    "resolve_cards",
    "watch_video",
    "context_status",
    "compact",
    "recall",
    "reader_guide",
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
    "shootout_state",
    "shootout_judge",
    "shootout_rubric",
    "shootout_results",
    "shootout_whatif",
    "shootout_priors",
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
    "playbook_search",
    "playbook_read",
    "playbook_write",
    "playbook_gaps",
    "playbook_check",
    "course_search",
    "course_open",
    "replay_library",
    "agent_roles",
    "agent_spawn",
    "agent_wait",
    "agent_send",
    "agent_inbox",
    "agent_status",
    "agent_cancel",
    "profile_propose",
    "brain_state",
    "brain_search",
    "brain_read",
    "brain_check",
    "brain_candidates",
    "brain_hypothesis",
    "brain_measure",
    "usage_status",
    "schedule_run",
    "code_propose",
    "code_run",
    "code_admit",
    "code_list",
    "code_apply",
    "seminar_search",
    "seminar_read",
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
