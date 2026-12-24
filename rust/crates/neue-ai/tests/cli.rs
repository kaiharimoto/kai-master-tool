//! `CliQueueTest`, transcribed by name, and the rest of a command-line app's turn, against a stand-in of our own: neither
//! Claude Code nor Codex is ever run here.

use std::cell::Cell;
use std::fs;
use std::ops::ControlFlow;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use neue_ai::cli::{App, CliBackend, Tools};
use neue_ai::programs::{Places, Programs, System};
use neue_core::ai::agent_loop::{BackendEvent, ModelBackend, TurnRequest};
use neue_core::ai::chat::{ChatTurn, Image, Role, StopReason};
use neue_core::ai::queued::Queued;
use neue_net::live::Stop;
use stand::{Stand, gone};

mod stand;

const TOKEN: &str = "made-up-token";

fn backend(app: App, stand: &Stand, stop: &Stop) -> CliBackend {
    let tools = Tools { url: "http://127.0.0.1:1/mcp".to_string(), token: TOKEN.to_string() };
    let places =
        Places { path: "/made-up/path".to_string(), shell: Some("/bin/false".to_string()), ..Places::default() };
    let programs = Arc::new(Programs::new(System::here(), places));
    let folders = (stand.path("run"), stand.path("ai"));
    CliBackend::new((app, &stand.at), (&folders.0, &folders.1), tools, programs, stop.clone(), Box::new(|| 7))
}

fn queued(words: &str) -> Queued {
    Queued { text: words.to_string() }
}

fn asked() -> TurnRequest {
    TurnRequest::new("Made-up instructions.", vec![ChatTurn::user("Read the field", None, 0, Vec::new())], Vec::new())
}

fn events(
    backend: &mut CliBackend,
    request: &TurnRequest,
    inbox: Option<&mut dyn FnMut() -> Vec<Queued>>,
) -> Vec<BackendEvent> {
    let mut out = Vec::new();
    let end = backend.turn(request, inbox, &mut |event| {
        out.push(event);
        ControlFlow::Continue(())
    });
    assert_eq!(end, ControlFlow::Continue(()));
    out
}

fn failure(all: &[BackendEvent]) -> (&str, bool) {
    let Some(BackendEvent::Failed { message, auth, retryable: false }) = all.last() else { panic!("{all:?}") };
    (message, *auth)
}

fn words(all: &[BackendEvent]) -> String {
    let words =
        all.iter().filter_map(|e| if let BackendEvent::TextDelta(words) = e { Some(words.as_str()) } else { None });
    words.collect()
}

/// The folder it runs in holds nothing once the turn is over.
fn cleared(stand: &Stand) {
    let left: Vec<_> = fs::read_dir(stand.path("run")).expect("the folder").flatten().map(|e| e.path()).collect();
    assert!(left.is_empty(), "{left:?}");
}

/// `aQueuedMessageIsThePersonsAsSoonAsItIsWrittenWhileTheAppIsSilent`.
#[test]
fn a_queued_message_is_the_persons_as_soon_as_it_is_written_while_the_app_is_silent() {
    let stand = Stand::new("claude", "queue");
    let given = Cell::new(0);
    let mut inbox = || {
        given.set(given.get() + 1);
        if given.get() == 2 { vec![queued("Keep three")] } else { Vec::new() }
    };
    let mut backend = backend(App::Claude, &stand, &Stop::new());
    assert!(backend.runs_own_loop() && backend.takes_queue_mid_run());
    let all = events(&mut backend, &asked(), Some(&mut inbox));
    let delivered = all.iter().position(|e| matches!(e, BackendEvent::Delivered(_))).expect("delivered");
    let first = all.iter().position(|e| matches!(e, BackendEvent::TextDelta(_))).expect("words");
    assert!(delivered < first, "shown before the app said anything more: {all:?}");
    let BackendEvent::Delivered(turn) = &all[delivered] else { unreachable!() };
    assert_eq!((turn.person_words(), turn.at), (vec!["Keep three".to_string()], 7));
    let Some(BackendEvent::Finished { served, stop: StopReason::End, .. }) = all.last() else { panic!("{all:?}") };
    assert_eq!(served, "claude-fable-5-2");
    assert!(stand.kept("queued").contains("Keep three"));
    assert!(stand.kept("args").contains("--input-format\nstream-json"));
    cleared(&stand);
}

/// `aProgramThatEndsWithNoResultEndsTheRunThoughStdinWasOpen`.
#[test]
fn a_program_that_ends_with_no_result_ends_the_run_though_stdin_was_open() {
    let stand = Stand::new("claude", "auth");
    let all = events(&mut backend(App::Claude, &stand, &Stop::new()), &asked(), Some(&mut Vec::new));
    assert_eq!(failure(&all), ("Invalid API key \u{b7} Please run /login", true));
    cleared(&stand);
}

/// `withNoInboxTheProgramGetsPlainWordsOnAClosedStdinAsBefore`.
#[test]
fn with_no_inbox_the_program_gets_plain_words_on_a_closed_stdin_as_before() {
    let stand = Stand::new("claude", "plain");
    let mut request = asked();
    request.history.push(ChatTurn::assistant("Read.", 0));
    request.history.push(ChatTurn::user("And now?", Some("Made-up page."), 0, Vec::new()));
    let all = events(&mut backend(App::Claude, &stand, &Stop::new()), &request, None);
    assert!(matches!(all.last(), Some(BackendEvent::Finished { .. })), "{all:?}");
    assert!(all.contains(&BackendEvent::Session("s1".to_string())));
    assert_eq!(
        stand.kept("stdin"),
        "<app_context>\nMade-up page.\n</app_context>\n\nAnd now?",
        "the new message alone"
    );
    let args = stand.kept("args");
    assert!(args.starts_with("-p\n") && !args.contains("--input-format") && !args.contains(TOKEN), "{args}");
    assert_eq!(stand.kept("system"), "Made-up instructions.");
    let tools = stand.kept("mcp");
    assert!(tools.contains("http://127.0.0.1:1/mcp") && tools.contains(TOKEN));
    // Its own folder comes first, so that what it runs on is found beside it.
    let path = stand.kept("env");
    let first = std::env::split_paths(path.lines().next().unwrap_or_default()).next().expect("a path");
    assert_eq!(first, stand.folder.path());
    cleared(&stand);
}

#[test]
fn a_conversation_begun_elsewhere_is_carried_to_a_new_one() {
    let stand = Stand::new("claude", "lost");
    let mut request = asked();
    request.history.push(ChatTurn::assistant("Read.", 0));
    request.history.push(ChatTurn::user("And now?", None, 0, Vec::new()));
    request.resume = Some("s0".to_string());
    let all = events(&mut backend(App::Claude, &stand, &Stop::new()), &request, None);
    assert_eq!(words(&all), "Noted.", "nothing of the first is shown: {all:?}");
    let told = stand.kept("stdin");
    assert!(told.contains("Read the field") && told.contains("Read.") && told.ends_with("And now?"), "{told}");
    assert!(!stand.kept("args").contains("--resume"));
    // Codex's is not looked for again.
    let stand = Stand::new("codex", "lost");
    let all = events(&mut backend(App::Codex, &stand, &Stop::new()), &request, None);
    assert!(matches!(all.last(), Some(BackendEvent::Failed { .. })), "{all:?}");
}

#[test]
fn codex_is_told_its_instructions_once_and_its_token_by_its_environment() {
    let stand = Stand::new("codex", "codex");
    fs::create_dir_all(stand.path("ai/images")).expect("made");
    fs::write(stand.path("ai/images/a.png"), "x").expect("written");
    let picture =
        |file: &str| Image { file: file.to_string(), mime: "image/png".to_string(), width: 1, height: 1, data: None };
    let mut request = asked();
    request.history = vec![ChatTurn::user("Look", None, 0, vec![picture("images/a.png"), picture("images/gone.png")])];
    let mut codex = backend(App::Codex, &stand, &Stop::new());
    assert!(!codex.takes_queue_mid_run());
    let asked_of = Cell::new(false);
    let all = events(
        &mut codex,
        &request,
        Some(&mut || {
            asked_of.set(true);
            vec![queued("Lost?")]
        }),
    );
    let Some(BackendEvent::Finished { usage: Some(usage), .. }) = all.last() else { panic!("{all:?}") };
    assert_eq!((usage.input, usage.output, asked_of.get()), (3, 2, false), "what is queued waits for the next message");
    assert_eq!(stand.kept("stdin"), "<instructions>\nMade-up instructions.\n</instructions>\n\nLook");
    let args = stand.kept("args");
    assert!(args.starts_with("exec\n") && !args.contains(TOKEN), "{args}");
    assert!(args.contains("a.png") && !args.contains("gone.png"), "{args}");
    assert!(stand.kept("env").ends_with(&format!("\n{TOKEN}")));
    request.resume = Some("t1".to_string());
    events(&mut codex, &request, None);
    assert_eq!(stand.kept("stdin"), "Look", "a conversation carried on keeps its own");
}

#[test]
fn what_it_says_of_itself_is_said_and_never_the_token() {
    let stand = Stand::new("claude", "silent");
    let all = events(&mut backend(App::Claude, &stand, &Stop::new()), &asked(), None);
    assert_eq!(failure(&all), (format!("claude{} stopped (exit 7).", std::env::consts::EXE_SUFFIX).as_str(), false));
    let stand = Stand::new("codex", "echo");
    let all = events(&mut backend(App::Codex, &stand, &Stop::new()), &asked(), None);
    assert_eq!(failure(&all), ("bad token [your key]", false));
    fs::remove_file(&stand.at).expect("gone");
    let mut lost = backend(App::Codex, &stand, &Stop::new());
    assert!(failure(&events(&mut lost, &asked(), None)).0.starts_with("Could not start "));
    assert!(!format!("{lost:?}").contains(TOKEN));
}

#[test]
fn a_stop_ends_it_with_what_it_began_and_its_files() {
    for by_whom in ["the person", "whoever takes the words"] {
        let stand = Stand::new("claude", "works");
        let stop = Stop::new();
        let mut claude = backend(App::Claude, &stand, &stop);
        let mut stopped = Instant::now();
        let mut end = Vec::new();
        let flow = claude.turn(&asked(), Some(&mut Vec::new), &mut |event| {
            let words = matches!(event, BackendEvent::TextDelta(_));
            end.push(event);
            if !words {
                return ControlFlow::Continue(());
            }
            stopped = Instant::now();
            if by_whom != "the person" {
                return ControlFlow::Break(());
            }
            let by = stop.clone();
            thread::spawn(move || {
                thread::sleep(Duration::from_millis(100));
                by.stop();
            });
            ControlFlow::Continue(())
        });
        assert_eq!(flow, ControlFlow::Break(()));
        assert!(stopped.elapsed() < Duration::from_millis(600), "{by_whom}");
        assert!(
            !end.iter().any(|e| matches!(e, BackendEvent::Failed { .. } | BackendEvent::Finished { .. })),
            "{end:?}"
        );
        cleared(&stand);
        assert!(gone(&stand.kept("child")), "{by_whom}");
        if by_whom == "the person" {
            assert_eq!(claude.turn(&asked(), None, &mut |e| panic!("{e:?}")), ControlFlow::Break(()));
        }
    }
}

#[test]
fn an_answer_from_no_message_still_asks() {
    let stand = Stand::new("claude", "plain");
    let mut request = asked();
    request.history = vec![ChatTurn::new(Role::Assistant, Vec::new(), 0)];
    let all = events(&mut backend(App::Claude, &stand, &Stop::new()), &request, None);
    assert!(matches!(all.last(), Some(BackendEvent::Finished { .. })), "{all:?}");
}
