//! The critic of Ai's own code, against a made-up model: it lets a package in only by saying so with its one tool, and every
//! other end of its run is a refusal. Nobody is asked anything here.

use std::sync::{Arc, Mutex};

use neue_ai::critic::Critic;
use neue_ai::traces::Traces;
use neue_core::ai::agent_loop::TurnRequest;
use neue_core::ai::chat::{Part, SESSION_JSON, StopReason, ToolUse};
use neue_core::ai::code::admission::{Admission, Gate};
use neue_core::ai::code::code_critic::{self, Verdict};
use neue_core::ai::code::code_package::{self, CodePackage};
use neue_core::json::{Element, Object};
use neue_core::kotlinx;
use neue_core::stored::generated::AiConnection;
use neue_net::live::Stop;
use neue_profile::DataRoot;
use scripted::{Model, Round, Ticking, answer, finished, says};

mod scripted;

fn package(main: &str) -> CodePackage {
    let text = r#"{"name":"odds","version":3,"kind":"instrument","summary":"a chance","main":"","tests":"no tests"}"#;
    CodePackage { main: main.to_string(), ..code_package::read(Some(text)).expect("a package") }
}

fn passed() -> Admission {
    let gates = vec![Gate { name: "tests pass twice".to_string(), ok: true, words: String::new() }];
    let nothing = r#"{"gates":[]}"#;
    Admission { gates, ..kotlinx::decode(nothing, &SESSION_JSON).expect("an admission") }
}

fn on(provider: &str) -> AiConnection {
    let text = format!(r#"{{"id":"c-1","provider":"{provider}","model":"scripted"}}"#);
    kotlinx::decode(&text, &SESSION_JSON).expect("a connection")
}

/// `verdict` given with `tool`, then an end.
fn gives(tool: &'static str, verdict: &'static str, why: &'static str) -> Vec<Round> {
    let round = says(move || {
        let mut input = Object::default();
        input.put("verdict", Element::string(verdict));
        input.put("why", Element::string(why));
        let call =
            ToolUse { id: "one".to_string(), name: tool.to_string(), input, extra: None, extra_from: String::new() };
        finished(StopReason::ToolUse, vec![Part::ToolUse(call)])
    });
    vec![round, answer("Done.")]
}

type Seen = Arc<Mutex<Vec<TurnRequest>>>;

/// What a critic whose model answers by `rounds` says of `p`, and what that model was asked; no model when there are none.
fn judged(rounds: Vec<Round>, p: &CodePackage, connection: &AiConnection, stop: &Stop) -> (Verdict, Vec<TurnRequest>) {
    let folder = DataRoot::scratch().expect("a folder");
    let (rounds, asked) = (Mutex::new(rounds), Seen::default());
    let seen = asked.clone();
    let critic = Critic {
        models: Box::new(move |_, _, stop| {
            let rounds = std::mem::take(&mut *rounds.lock().expect("rounds"));
            if rounds.is_empty() {
                return Err("no key is kept for it".to_string());
            }
            let (asked, stop) = (seen.clone(), stop.clone());
            Ok(Box::new(Model { rounds: rounds.into(), asked, stop, own_loop: false }))
        }),
        traces: Traces::new(folder.root().clone(), Arc::new(Ticking(Mutex::new(1000)))),
        version: "1.0.0".to_string(),
    };
    let verdict = critic.judge(p, &passed(), connection, stop);
    let asked = asked.lock().expect("asked").clone();
    (verdict, asked)
}

fn refused(verdict: &Verdict, why: &str) {
    assert!(!verdict.gate.ok && verdict.gate.words.contains(why), "{verdict:?}");
}

#[test]
fn it_passes_or_vetoes_with_its_one_tool_and_says_which_model_it_was() {
    let (p, connection, stop) = (package("main"), on("anthropic"), Stop::new());
    let (verdict, asked) = judged(gives(code_critic::TOOL, "pass", "It counts what it says."), &p, &connection, &stop);
    assert_eq!((verdict.gate.ok, &*verdict.model), (true, "scripted"));
    let first = asked.first().expect("asked");
    assert_eq!(first.tools.iter().map(|t| &*t.name).collect::<Vec<_>>(), [code_critic::TOOL]);
    assert_eq!(first.system, code_critic::SYSTEM);
    let (verdict, _) = judged(gives(code_critic::TOOL, "veto", "It sends a file."), &p, &connection, &stop);
    refused(&verdict, "vetoed: It sends a file.");
}

#[test]
fn every_other_end_is_a_refusal() {
    let (p, connection, stop) = (package("main"), on("anthropic"), Stop::new());
    let says_so = || vec![answer("Verdict: pass. It is fine.")];
    refused(&judged(says_so(), &p, &connection, &stop).0, "the critic gave no verdict");
    refused(&judged(gives("code_run", "pass", "Mine."), &p, &connection, &stop).0, "the critic gave no verdict");
    refused(&judged(gives(code_critic::TOOL, "maybe", "Perhaps."), &p, &connection, &stop).0, "gave no verdict");
    refused(&judged(Vec::new(), &p, &connection, &stop).0, "no key is kept for it");
    let stopped = Stop::new();
    stopped.stop();
    refused(&judged(gives(code_critic::TOOL, "pass", "Yes."), &p, &connection, &stopped).0, "it was stopped");
}

/// A model that could run what it reads, and one that could not read it whole, are never asked.
#[test]
fn a_model_with_a_shell_and_a_package_too_long_are_not_asked() {
    let stop = Stop::new();
    let pass = || gives(code_critic::TOOL, "pass", "Yes.");
    let (verdict, asked) = judged(pass(), &package("main"), &on("codex"), &stop);
    refused(&verdict, "never runs on Codex");
    assert!(asked.is_empty());
    let long = package(&"x".repeat(2_000_000));
    let (verdict, asked) = judged(pass(), &long, &on("anthropic"), &stop);
    assert!(!verdict.gate.ok && asked.is_empty(), "{verdict:?}");
}
