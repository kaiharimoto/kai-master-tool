//! What no lane asks of a crew: the laws `CrewBudgetTest`, `ClaimScopeTest`, `ConsultTest` and `CrewTest` hold over the
//! whole catalogue, and what a host may do that a script of Kotlin's cannot.

use neue_core::ai::chat::Usage;
use neue_core::ai::crew::agent_role;
use neue_core::ai::crew::crew_budget::CrewBudget;
use neue_core::ai::crew::crew_carry_on;
use neue_core::ai::crew::crew_engine::{CrewEngine, Effect, End, Gate, Made, Outcome, Spawn};
use neue_core::ai::crew::crew_fold::TaskState;
use neue_core::ai::crew::crew_log::{ASKED, BUDGET, ROOT, STARTED};
use neue_core::ai::crew::crew_rules::CrewBounds;
use neue_core::ai::crew::run_profile::{CLOCK, DOLLARS, RunBudget};
use neue_core::ai::crew::{claim_scope, review_targets, scope_targets};
use neue_core::ai::tool_tiers::{self, ToolTier};
use neue_core::ai::{ai_tools, crew_tools, question_tools};
use neue_core::json::{Element, Object};

fn changes(tiers: &[ToolTier]) -> bool {
    tiers.iter().any(|t| matches!(t, ToolTier::Write | ToolTier::Destructive))
}

#[test]
fn every_changing_tool_declares_what_it_touches() {
    let declared = scope_targets::declared();
    let all = ai_tools::all();
    let changing: Vec<&str> =
        all.iter().filter(|s| changes(&tool_tiers::tiers_of(s, None))).map(|s| s.name.as_str()).collect();
    assert!(changing.len() > 50, "read {} tools", changing.len());
    let missing: Vec<&&str> = changing.iter().filter(|n| !declared.contains(n)).collect();
    assert!(missing.is_empty(), "changing tools with no scope declaration: {missing:?}");
    let stale: Vec<&&str> = declared.iter().filter(|n| !all.iter().any(|s| s.name == **n)).collect();
    assert!(stale.is_empty(), "declared tools the catalogue no longer has: {stale:?}");
}

/// Whether the person reviews what a crew wrote with a tool is said of each one that changes anything: once, and of none that is gone.
#[test]
fn every_changing_tool_is_reviewed_or_says_why_not() {
    let all = ai_tools::all();
    let why_not = review_targets::UNREVIEWED.iter().flat_map(|(_, tools)| *tools);
    let said: Vec<&str> = review_targets::REVIEWED.iter().chain(why_not).copied().collect();
    let changing = all.iter().filter(|s| changes(&tool_tiers::tiers_of(s, None))).map(|s| s.name.as_str());
    let wrong: Vec<(&str, usize)> = changing
        .map(|name| (name, said.iter().filter(|one| **one == name).count()))
        .filter(|(_, times)| *times != 1)
        .collect();
    assert!(wrong.is_empty(), "changing tools not said once in review_targets.rs: {wrong:?}");
    let gone: Vec<&&str> = said.iter().filter(|name| !all.iter().any(|s| s.name == ***name)).collect();
    assert!(gone.is_empty(), "tools the catalogue no longer has: {gone:?}");
}

#[test]
fn the_worker_is_headless_and_every_write_it_holds_is_claimable() {
    let worker = agent_role::worker();
    let holds = |name: &&&str| worker.tools.iter().any(|t| t == **name);
    assert_eq!(claim_scope::HEADLESS.iter().find(holds), None, "it holds nothing that moves the screen");
    assert_eq!(claim_scope::DECK_CARDS.iter().find(holds), None);
    let mut writes = 0;
    for spec in worker.tools.iter().filter_map(|t| ai_tools::named(t)) {
        let mut input = Object::default();
        if !changes(&tool_tiers::tiers_of(spec, Some(&input))) {
            continue;
        }
        if spec.name == "memory" {
            input.put("scope", Element::string("guide"));
        }
        writes += 1;
        assert!(
            claim_scope::needed(&spec.name, &input, Some("d1"), Some("web1"), Some("w1")).is_some(),
            "{} is offered to a worker but no claim holds it",
            spec.name
        );
    }
    assert!(writes > 0);
}

#[test]
fn scouts_and_advisors_only_look_and_no_helper_starts_agents() {
    let reads = |t: &String| ai_tools::read_only().contains(t);
    let scout = agent_role::scout();
    // A question is held for the person, and changes nothing of theirs.
    let asks = |t: &String| *t == question_tools::HOLD;
    assert!(scout.tools.iter().all(|t| reads(t) || asks(t) || agent_role::TALK.contains(&t.as_str())));
    assert!(agent_role::advisor().tools.iter().all(reads));
    assert!(!agent_role::advisor().tools.iter().any(|t| crew_tools::names().contains(t)));
    assert!(!crew_tools::names().iter().any(reads), "no helper holds the crew's tools");
    for role in [scout, agent_role::advisor(), agent_role::worker()] {
        assert!(role.spawns.is_empty(), "{} starts no one", role.name);
    }
}

fn engine() -> CrewEngine {
    let bounds = CrewBounds { stall_ms: 60_000, ..CrewBounds::default() };
    CrewEngine::new(Made { bounds, ..Made::new("c1") }, 0).expect("a crew")
}

fn spawn(e: &mut CrewEngine, now: i64) -> String {
    let scout = agent_role::scout();
    let ask = Spawn {
        parent: ROOT,
        parent_role: None,
        role: Some(&scout),
        brief: "Look",
        steps: None,
        lane: "api",
        model: "",
        claims: Vec::new(),
        wait_claims: true,
    };
    e.spawn(ask, now).task.expect("granted")
}

fn begin(e: &mut CrewEngine, now: i64) {
    assert!(matches!(e.pump(now), Some(Effect::Begin(_))));
    assert_eq!(e.pump(now), None);
}

/// Two tools of one round run at once: the task works until both are done.
#[test]
fn a_task_is_quiet_only_once_none_of_its_tools_works() {
    let mut e = engine();
    let t = spawn(&mut e, 0);
    begin(&mut e, 0);
    assert_eq!((e.tool(&t, 1), e.tool(&t, 1)), (Gate::Go, Gate::Go));
    e.tool_done(&t, 10);
    for beat in 1..20 {
        assert_eq!(e.pump(beat * 15_000), None, "one of its tools still works");
    }
    e.tool_done(&t, 290_000);
    let mut now = 300_000;
    while e.pump(now).is_none() {
        now = e.next_due().expect("the watch goes on");
        assert!(now <= 360_000, "a minute's quiet is a stall");
    }
    assert_eq!(now, 360_000, "counted from the last tool's end, a watch at a time");
    e.ended(&t, End::Cancelled, now);
    assert_eq!(
        e.snapshot().task(&t).map(|t| (t.state, t.why.clone())),
        Some((TaskState::Failed, "Stalled: nothing for 1 minutes.".to_string()))
    );
}

/// A host that comes late, or says a thing twice, breaks nothing.
#[test]
fn a_late_host_and_a_word_too_many_change_nothing() {
    let mut e = engine();
    let t = spawn(&mut e, 0);
    e.ended(&t, End::Cancelled, 0);
    assert_eq!(e.entries().len(), 1, "it has not begun: there is nothing to end");
    begin(&mut e, 0);
    assert_eq!(e.next_due(), Some(15_000));
    assert_eq!(e.pump(14_999), None);
    e.ended(&t, End::Outcome(Outcome { report: "Found".to_string(), ..Outcome::default() }), 20_000);
    let len = e.entries().len();
    e.ended(&t, End::Threw("late".to_string()), 20_001);
    e.answer(true, 20_002);
    assert_eq!(e.tool(&t, 20_003), Gate::Stopped, "nothing of an ended task goes on");
    assert_eq!(e.spent(&t, &Usage::default(), "", 20_004), Gate::Stopped);
    assert!(!e.progress(&t, "x", 20_005) && !e.part(&t, "x", 20_006) && !e.draft(&t, "x"));
    assert_eq!((e.entries().len(), e.next_due(), e.pump(1_000_000)), (len, None, None));
    let written = e.take_written();
    assert_eq!((written.len(), e.take_written().len()), (len, 0));
    assert_eq!(written.iter().filter(|w| w.kind == STARTED).count(), 1);
}

/// B417: a finished item that only held a part's words ended the crew with the part never begun.
#[test]
fn a_part_is_done_only_by_its_own_item() {
    let open = |part: &str, item: &str| !crew_carry_on::open(&[part.into()], &[item.into()]).is_empty();
    for item in ["[x] Read the siding notes", "[x] Siding notes read", "[x] Siding: read the notes", "[x] Sidings"] {
        assert!(open("Siding", item), "{item}");
    }
    let own =
        ["[x] Siding", "[X]  siding.", "[x] Siding \u{2014} three plans", "[x] Siding (three)", "[x] 2. **Siding**"];
    for item in own {
        assert!(!open("Siding", item), "{item}");
    }
    assert!(open("Siding - going second", "[x] Siding"));
}

/// An answer given once the run is over says nothing in its log (B93).
#[test]
fn an_answer_after_the_run_is_over_is_not_written_down() {
    for yes in [true, false] {
        let budget = RunBudget { kind: DOLLARS.to_string(), dollars: 1.0, ..RunBudget::default() };
        let budget = Some(CrewBudget { budget, started: 0, plan_at_start: None });
        let mut e = CrewEngine::new(Made { budget, ..Made::new("c1") }, 0).expect("a crew");
        e.root_spent(&Usage { cost_usd: Some(0.85), ..Usage::default() }, 10);
        let said = |e: &CrewEngine| {
            let told = e.entries().iter().filter(|x| x.kind == BUDGET);
            told.map(|x| x.state.clone().unwrap_or_default()).collect::<Vec<_>>()
        };
        while said(&e).is_empty() {
            assert!(e.pump(20).is_some(), "it asks at four fifths");
        }
        e.close();
        e.answer(yes, 30);
        while e.pump(40).is_some() {}
        assert_eq!(said(&e), [ASKED]);
    }
}

/// The budget's question that the clock itself asked is taken off the person's screen as the crew is closed. No lane sees it: an
/// answer that comes all the same says nothing by then.
#[test]
fn the_clocks_own_question_goes_with_its_crew() {
    let budget = RunBudget { kind: CLOCK.to_string(), minutes: 2, ..RunBudget::default() };
    let budget = Some(CrewBudget { budget, started: 0, plan_at_start: None });
    let mut e = CrewEngine::new(Made { budget, ..Made::new("c1") }, 0).expect("a crew");
    e.root_busy(0);
    spawn(&mut e, 0);
    let mut now = 0;
    let mut told = Vec::new();
    while !told.iter().any(|x| matches!(x, Effect::Ask(_))) {
        assert!(now < 120_000, "it asks at four fifths: {told:?}");
        while let Some(effect) = e.pump(now) {
            told.push(effect);
        }
        now = e.next_due().expect("the clock").max(now);
    }
    e.close();
    let after: Vec<Effect> = std::iter::from_fn(|| e.pump(now)).collect();
    assert!(after.iter().any(|x| matches!(x, Effect::Unasked)), "{after:?}");
}
