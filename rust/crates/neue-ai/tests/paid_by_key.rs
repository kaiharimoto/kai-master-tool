//! Claude Code and Codex run on a plan, or on an API key, which the person may have without knowing it: one in the environment goes before the
//! plan. Then it is money, counted where money is counted and held by a budget in dollars (B1834). Nobody is asked anything.

mod crew_room;

use std::ops::ControlFlow;
use std::process::Command;
use std::sync::Arc;

use crew_room::{Room, answers, held, round, until, used};
use neue_ai::traces::{Clock, Traces};
use neue_core::ai::agent_loop::{BackendEvent, ModelBackend, TurnRequest};
use neue_core::ai::chat::{SESSION_JSON, Usage};
use neue_core::ai::crew::crew_log;
use neue_core::ai::crew::run_profile::{self, RunBudget, RunProfile};
use neue_core::ai::queued::Queued;
use neue_core::ai::tool_tiers::ASK;
use neue_core::ai::usage::spend::{self, WEEK};
use neue_core::kotlinx;
use neue_core::stored::generated::AiConnection;
use neue_profile::DataRoot;

struct Still;

impl Clock for Still {
    fn now(&self) -> i64 {
        1_000
    }

    fn today(&self) -> String {
        "2099-01-02".to_string()
    }
}

/// An app of a plan's that says these things.
struct Says(Vec<BackendEvent>);

impl ModelBackend for Says {
    fn runs_own_loop(&self) -> bool {
        true
    }

    fn turn(
        &mut self,
        _: &TurnRequest,
        _: Option<&mut dyn FnMut() -> Vec<Queued>>,
        emit: &mut dyn FnMut(BackendEvent) -> ControlFlow<()>,
    ) -> ControlFlow<()> {
        self.0.drain(..).try_for_each(emit)
    }
}

fn on(provider: &str, model: &str) -> AiConnection {
    let text = format!(r#"{{"id":"c-1","provider":"{provider}","label":"Made-up","model":"{model}"}}"#);
    kotlinx::decode(&text, &SESSION_JSON).expect("a connection")
}

/// A run of `connection`'s that says `by_key` of who pays, or nothing, and ends with `used`.
fn run(traces: &Traces, connection: &AiConnection, by_key: Option<bool>, used: Usage) {
    let trace = traces.begin("chat", "s", connection);
    let says = by_key.map(BackendEvent::PaidByKey).into_iter().chain([round(Vec::new(), used)]).collect();
    let mut model = trace.counts(Box::new(Says(says)), connection);
    let mut told = Vec::new();
    let _ = model.turn(&TurnRequest::new("", Vec::new(), Vec::new()), None, &mut |event| {
        trace.turn_event(&event);
        told.push(event);
        ControlFlow::Continue(())
    });
    assert!(matches!(told[..], [BackendEvent::Finished { .. }]), "who pays is no part of the answer: {told:?}");
    trace.end(false);
}

fn near(says: f64, dollars: f64) -> bool {
    (says - dollars).abs() < 1e-9
}

#[test]
fn what_a_key_pays_for_is_money_and_what_a_plan_has_is_not() {
    let folder = DataRoot::scratch().expect("a folder");
    let traces = Traces::new(folder.root().clone(), Arc::new(Still));
    let claude = on("claude-code", "made-up");
    assert!(!traces.by_key(&claude), "nothing is known, and so nothing is said");
    run(&traces, &claude, None, used(10, 10, Some(0.25)));
    run(&traces, &claude, Some(true), used(10, 10, Some(0.5)));
    assert!(traces.by_key(&claude));
    // It says so of each; one that says nothing is as the last was.
    run(&traces, &claude, None, used(10, 10, Some(1.0)));
    run(&traces, &claude, Some(false), used(10, 10, Some(2.0)));
    assert!(!traces.by_key(&claude) && !traces.by_key(&on("codex", "")), "each app for itself");
    let kept = traces.read(9);
    assert_eq!(kept.iter().map(|t| t.by_key).collect::<Vec<_>>(), [false, true, true, false]);
    let paid = spend::by_key(&kept, 1_000, "claude-code").expect("some was paid for");
    assert!(near(paid.week.dollars, 1.5) && paid.week.runs == 2 && paid.day == paid.week, "{paid:?}");
    assert_eq!(spend::plan(&kept, 1_000, "claude-code").week.runs, 2, "the plan's own, and no more");
    assert_eq!(spend::by_key(&kept, 1_000 + WEEK, "claude-code"), None, "none this week");
    assert_eq!(spend::by_key(&kept, 1_000, "codex"), None);
    // Its connection says both; with that gone, what was paid is still told.
    assert_eq!(spend::others(&kept, 1_000, std::slice::from_ref(&claude)), []);
    let [(name, gone)] = &spend::others(&kept, 1_000, &[])[..] else { panic!("one") };
    assert!(name.contains("no connection now") && near(gone.week.dollars, 1.5), "{name} {gone:?}");
}

/// Codex says what it used and not what that cost: the list says it, and nobody where the list has no such model.
#[test]
fn codex_by_a_key_is_counted_by_the_list() {
    let folder = DataRoot::scratch().expect("a folder");
    let traces = Traces::new(folder.root().clone(), Arc::new(Still));
    // 300,000 at $2 and 2,000 at $10 a million: many requests together are no long one, which is at twice that.
    for (model, by_key, cost) in
        [("gpt-6.2-sol", true, Some(0.62)), ("gpt-6.2-sol", false, None), ("made-up", true, None), ("", true, None)]
    {
        run(&traces, &on("codex", model), Some(by_key), used(300_000, 2_000, None));
        let last = traces.recent().pop().expect("it");
        assert_eq!(last.by_key, by_key);
        assert!(last.cost_usd.zip(cost).map_or(last.cost_usd == cost, |(is, be)| near(is, be)), "{model}: {last:?}");
    }
}

/// A swarm on a plan's app takes no budget in dollars. Once the app says that a key pays, it does, and the budget ends it.
#[test]
fn a_budget_in_dollars_holds_what_a_key_pays_for() {
    let room = Room::new();
    held(&room.desk.prefs).connections[0] = AiConnection { model: "made-up".into(), ..on("claude-code", "") };
    held(&room.desk.prefs).active = Some("c-1".into());
    let can = || room.crews.routed().map(|routed| (routed.priced, routed.plan));
    assert_eq!(can(), Some((false, true)));
    let budget = RunBudget::of_dollars(1.0);
    let profile = RunProfile { budget, ..run_profile::preset(run_profile::LOOK_ONLY, ASK, None, None) };
    room.crews.begin("s", &profile).expect("begun");
    room.mind(|_, _, _| {
        let BackendEvent::Finished { stop, turn, text, served, .. } = answers("Three.") else { panic!("an answer") };
        let usage = Some(used(10, 10, Some(0.6)));
        vec![BackendEvent::PaidByKey(true), BackendEvent::Finished { stop, turn, usage, text, served }]
    });
    let spawns = || room.tool("s", "agent_spawn", r#"{"role":"scout","brief":"look"}"#);
    assert!(!spawns().is_error);
    until("ended", || !room.crews.working("s"));
    assert_eq!(can(), Some((true, false)));
    assert!(!spawns().is_error);
    until("ended", || !room.crews.working("s"));
    let log = room.crews.of("s").entries();
    assert_eq!(log.iter().filter(|e| e.kind == crew_log::SPENT).count(), 2);
    let no = spawns();
    assert!(no.is_error && no.content.contains("$1"), "{}", no.content);
}

/// A key in the environment goes before the plan, and is a hint until the app itself says who pays. Asked in a program of its own, whose
/// environment has one: `NEUE_KEY_OF` is the app that it is for.
#[test]
fn a_key_in_the_environment_is_a_hint_and_the_apps_word_goes_before_it() {
    const OF: &str = "NEUE_KEY_OF";
    let providers = ["claude-code", "codex"];
    if let Ok(of) = std::env::var(OF) {
        let folder = DataRoot::scratch().expect("a folder");
        let traces = Traces::new(folder.root().clone(), Arc::new(Still));
        for provider in providers {
            assert_eq!(traces.by_key(&on(provider, "")), provider == of, "{provider}");
        }
        assert!(!traces.by_key(&on("anthropic", "")), "a key's own connection is no plan's");
        traces.paid(&of, false);
        assert!(!traces.by_key(&on(&of, "")));
        return;
    }
    let me = std::env::current_exe().expect("this program");
    for (name, of) in [("ANTHROPIC_API_KEY", "claude-code"), ("CODEX_API_KEY", "codex"), ("OPENAI_API_KEY", "nobody")] {
        let mut asks = Command::new(&me);
        asks.args(["--exact", "a_key_in_the_environment_is_a_hint_and_the_apps_word_goes_before_it"]);
        asks.env_remove("ANTHROPIC_API_KEY").env_remove("CODEX_API_KEY").env(name, "made-up").env(OF, of);
        let said = asks.output().expect("run");
        assert!(said.status.success(), "{name}: {}", String::from_utf8_lossy(&said.stdout));
    }
}
