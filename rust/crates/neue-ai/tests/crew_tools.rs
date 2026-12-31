//! The crew's tools and what starts an agent, as each refuses: who may be waited for and written to, what may be claimed, what
//! an agent's provider may reach, how many advisors are asked, and what a stop and forgetting leave.

mod crew_room;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use crew_room::{Room, answered, answers, call, connection, held, plain, round, until, used};
use neue_ai::crews::agent::{CrewRun, TRANSCRIPT_CAP};
use neue_ai::crews::asked::Ask;
use neue_ai::crews::tools::{Answer, Call};
use neue_core::ai::agent_loop::{BackendEvent, TurnRequest};
use neue_core::ai::chat::{self, Part, ToolResult};
use neue_core::ai::compaction;
use neue_core::ai::crew::agent_role::{self, AgentRole};
use neue_core::ai::crew::claim_board::Claim;
use neue_core::ai::crew::crew_fold::{CrewSnapshot, TaskState};
use neue_core::ai::crew::crew_log::ROOT;
use neue_core::ai::crew::run_profile::{self, RunBudget, RunProfile};
use neue_core::ai::crew::{crew_history, taint};
use neue_core::ai::operator_words;
use neue_core::ai::tool_tiers::{ALLOW, ASK, DENIED, OFF};
use neue_core::ai::web::untrusted;
use neue_core::json::{self, Element};
use neue_core::kotlinx::Map;
use neue_core::stored::generated::{AiConnection, AiPrefs, Route, RoutePrefs, TierCeiling, TierPrefs};
use neue_net::live::Stop;

fn preset(id: &str) -> RunProfile {
    RunProfile { budget: RunBudget::of_minutes(30), ..run_profile::preset(id, ASK, None, None) }
}

fn brief(request: &TurnRequest) -> String {
    request.history[0].text()
}

fn spawned(room: &Room, crew: &str, input: &str) {
    let answer = room.tool(crew, "agent_spawn", input);
    assert!(!answer.is_error, "{}", answer.content);
}

fn ended(room: &Room, crew: &str) -> CrewSnapshot {
    until("ended", || room.crews.of(crew).snapshot().tasks.iter().all(|t| t.state.ended()));
    room.crews.of(crew).snapshot()
}

fn as_agent(room: &Room, me: &CrewRun, name: &str, input: &str) -> Answer {
    let Ok(Element::Object(input)) = json::parse(input) else { panic!("{input}") };
    let call = Call { me: Some(me), conversation: None, stop: &Stop::new() };
    room.crews.tool(call, &*room.desk, name, &input).expect("a crew's tool")
}

fn worker(crew: &str, task: &str, mode: &str) -> CrewRun {
    CrewRun::new((crew, task), &agent_role::worker(), mode, Some(connection("c-made")), Stop::new())
}

/// Each of a crew's agents waits for and writes to its own alone: those it started, and the one that started it.
#[test]
fn an_agent_reaches_its_own_and_no_other() {
    let room = Room::new();
    // The provider's own web closed: an agent that begins is tainted by nothing of its own.
    held(&room.desk.prefs).tiers = TierPrefs { outward: OFF.into(), ..plain("{}") };
    let hold = Stop::new();
    let (h, begun) = (hold.clone(), Arc::new(AtomicUsize::new(0)));
    let b = begun.clone();
    room.mind(move |_, _, stop| {
        b.fetch_add(1, Ordering::SeqCst);
        while !h.stopped() && !stop.wait(Duration::from_millis(3)) {}
        vec![answers("Report")]
    });
    spawned(&room, "s", r#"{"role":"worker","brief":"one"}"#);
    spawned(&room, "s", r#"{"role":"scout","brief":"two"}"#);
    // Each takes on what its root has read as it begins: both have begun before anything is.
    until("both have begun", || begun.load(Ordering::SeqCst) == 2);
    let (first, second) = (worker("s", "t1", "chat"), worker("s", "t2", "chat"));
    let other = as_agent(&room, &first, "agent_wait", r#"{"ids":["t2"],"seconds":5}"#);
    assert_eq!((other.is_error, other.content.as_str()), (true, "You have no agents to wait for."));
    let refused = as_agent(&room, &first, "agent_send", r#"{"to":"t2","text":"hello"}"#);
    assert!(refused.content.starts_with("You may write to the agents you started"), "{}", refused.content);
    // What its sender read from outside goes with a note, and nothing comes back.
    let outside = room.crews.reviews().outside();
    outside.taint("s", "t2", &["web: a made-up page".to_string()]).expect("written");
    assert!(!as_agent(&room, &second, "agent_send", r#"{"to":"root","text":"Found it."}"#).is_error);
    assert_eq!(outside.of("s", ROOT), ["web: a made-up page"]);
    outside.taint("s", ROOT, &["web: another".to_string()]).expect("written");
    assert_eq!(outside.of("s", "t2"), ["web: a made-up page"]);
    hold.stop();
    // A note written meanwhile is handed over beside the reports, once.
    let waited = room.tool("s", "agent_wait", "{}");
    assert!(!waited.is_error && waited.content.ends_with(&untrusted::wrap("agent:t2", "note from t2: Found it.")));
    assert_eq!(waited.content.matches("Found it.").count(), 1, "{}", waited.content);
    assert_eq!(room.tool("s", "agent_inbox", "{}").content, "No new messages.", "read with the reports");
    // Only the conversation proposes a swarm, from a preset there is.
    assert!(as_agent(&room, &first, "profile_propose", r#"{"brief":"x"}"#).is_error);
    assert!(!room.tool("s", "profile_propose", r#"{"brief":" x ","preset":"made up"}"#).is_error);
    let proposed = held(&room.desk.proposed);
    assert_eq!((proposed.len(), proposed[0].brief.as_str()), (1, "x"));
    assert_eq!(proposed[0].preset, run_profile::LOOK_ONLY);
}

/// A report of `of`, `long` letters of it, each line its own.
fn long_report(of: &str, long: usize) -> String {
    let lines = (0..).map(|n| format!("{of} line {n:05}\n"));
    let mut all = String::new();
    for line in lines {
        if all.len() + line.len() > long {
            return all;
        }
        all += &line;
    }
    unreachable!()
}

/// How often each line of each report stands in what was handed over: once.
fn once(handed: &[Answer], reports: impl IntoIterator<Item = String>) {
    let all = handed.iter().map(|one| one.content.as_str()).collect::<Vec<_>>().join("\n");
    for line in reports.into_iter().flat_map(|r| r.lines().map(String::from).collect::<Vec<_>>()) {
        assert_eq!(all.matches(&line).count(), 1, "{line}");
    }
    for one in handed {
        assert!(!one.is_error && neue_core::kotlin::length(&one.content) < compaction::RESULT_CAP - 1_000);
    }
}

/// A root that waits as it goes reads each report once and whole: what it had is not handed over again, and nothing is cut from the middle of
/// an answer without a word (B1627).
#[test]
fn every_report_is_handed_over_once_and_none_is_lost() {
    let room = Room::new();
    room.mind(|_, request, _| {
        let of = brief(request);
        let of = of.lines().find(|line| line.starts_with("part ")).expect("a part").to_string();
        let long = of.rsplit(' ').next().and_then(|n| n.parse().ok()).expect("how long");
        vec![answers(&long_report(&of, long))]
    });
    let sends = |crew: &str, n: usize, long: usize| {
        spawned(&room, crew, &format!(r#"{{"role":"scout","brief":"part {n:02} of {long}"}}"#));
    };
    let reads = |n: usize, long: usize| long_report(&format!("part {n:02} of {long}"), long);
    // Two at a time, and all of its own waited for after each.
    let mut handed = Vec::new();
    for n in 0..6 {
        (0..2).for_each(|of| sends("twos", 2 * n + of, 2_000));
        let waited = room.tool("twos", "agent_wait", r#"{"seconds":60}"#);
        assert_eq!(waited.summary, "2 of 2 agents ended");
        handed.push(waited);
    }
    once(&handed, (0..12).map(|n| reads(n, 2_000)));
    let more = room.tool("twos", "agent_wait", r#"{"seconds":60}"#);
    assert_eq!((more.is_error, more.summary.as_str()), (false, "No new reports"));
    assert!(more.content.starts_with("You have the reports of all 12 agents"), "{}", more.content);
    // By its id one is read again.
    let again = room.tool("twos", "agent_wait", r#"{"ids":["t3"]}"#);
    once(&[again], [reads(2, 2_000)]);

    // Named all at once, the same call over and over: what there was no room for comes next, and once all were handed over it begins again.
    (0..10).for_each(|n| sends("named", n, 2_000));
    ended(&room, "named");
    let all = r#"{"ids":["t1","t2","t3","t4","t5","t6","t7","t8","t9","t10"]}"#;
    let handed = [room.tool("named", "agent_wait", all), room.tool("named", "agent_wait", all)];
    once(&handed, (0..10).map(|n| reads(n, 2_000)));
    let (first, second) = (&handed[0].content, &handed[1].content);
    assert!(first.ends_with("agent_wait with ids t8, t9, t10 hands them over]"), "{first}");
    assert!(second.contains("[You have the reports of t1, t2, t3, t4, t5, t6, t7 already: agent_wait"), "{second}");
    once(&[room.tool("named", "agent_wait", all)], (0..7).map(|n| reads(n, 2_000)));

    // More at once than one answer holds, one of them longer than that: whole ones in their order, what waits named, and the long one in parts.
    let long = [6_000, 5_000, 4_000, 40_000, 3_000, 9_000];
    long.iter().enumerate().for_each(|(n, long)| sends("many", n, *long));
    ended(&room, "many");
    let mut handed = vec![room.tool("many", "agent_wait", "{}")];
    assert!(
        handed[0]
            .content
            .contains("[No room here for t3, t4, t5, t6, ended too: agent_wait with ids t3, t4, t5, t6 hands"),
        "{}",
        handed[0].content
    );
    while handed.len() < 12 {
        let next = room.tool("many", "agent_wait", "{}");
        if next.summary == "No new reports" {
            break;
        }
        handed.push(next);
    }
    assert!(handed.len() < 8, "{}", handed.len());
    let next = &handed[2].content;
    assert!(next.contains(" more letters of t4's report: agent_wait with its id"), "{next}");
    once(&handed, long.iter().enumerate().map(|(n, long)| reads(n, *long)));
}

/// "The first that ends" is the first since it was last asked, and an end read in the inbox is not handed over again; one that is taken up
/// again and ends anew is.
#[test]
fn the_first_to_end_is_the_first_since_it_was_last_asked() {
    let room = Room::new();
    let hold = Stop::new();
    let h = hold.clone();
    room.mind(move |_, request, stop| {
        let slow = brief(request).contains("slow");
        while slow && !h.stopped() && !stop.wait(Duration::from_millis(3)) {}
        vec![answers(if slow { "Slow report" } else { "Quick report" })]
    });
    spawned(&room, "s", r#"{"role":"scout","brief":"quick"}"#);
    spawned(&room, "s", r#"{"role":"scout","brief":"slow"}"#);
    let first = room.tool("s", "agent_wait", r#"{"until":"any"}"#);
    assert!(
        first.content.contains("Quick report") && first.content.contains("t2 (scout): working"),
        "{}",
        first.content
    );
    for asks in [r#"{"until":"any","seconds":5}"#, r#"{"ids":["t1","t2"],"until":"any","seconds":5}"#] {
        let began = std::time::Instant::now();
        let none = room.tool("s", "agent_wait", asks);
        assert!(
            began.elapsed() >= Duration::from_secs(4) && !none.content.contains("Quick report"),
            "{}",
            none.content
        );
    }
    hold.stop();
    let second = room.tool("s", "agent_wait", r#"{"ids":["t1","t2"],"until":"any"}"#);
    assert!(second.content.contains("Slow report") && !second.content.contains("Quick report"), "{}", second.content);
    // Read as a message.
    spawned(&room, "s", r#"{"role":"scout","brief":"quick again"}"#);
    ended(&room, "s");
    let inbox = room.tool("s", "agent_inbox", "{}");
    assert!(inbox.content.contains("report from t3: Quick report"), "{}", inbox.content);
    assert_eq!(room.tool("s", "agent_wait", "{}").summary, "No new reports");
}

/// Once a swarm's run is over, agents are a new run, which the person starts: none is begun without a budget, before the app is opened again
/// and after (B1628). A helper for one reading is had there as in any conversation, and an agent in one that never had a swarm.
#[test]
fn no_agent_is_begun_after_its_run_is_over() {
    let mut room = Room::new();
    room.mind(|_, _, _| vec![answers("Report")]);
    room.crews.begin("s", &preset(run_profile::LOOK_ONLY)).expect("begun");
    spawned(&room, "s", r#"{"role":"scout","brief":"one"}"#);
    ended(&room, "s");
    room.crews.root_busy("s");
    spawned(&room, "s", r#"{"role":"scout","brief":"two"}"#);
    ended(&room, "s");
    room.crews.root_done("s", Some("its work is done"));
    assert!(room.crews.budgeted("s").is_none(), "over");
    let asks = |room: &Room| room.tool("s", "agent_spawn", r#"{"role":"scout","brief":"three"}"#);
    let refused = asks(&room);
    assert!(refused.is_error && refused.content.contains("profile_propose"), "{}", refused.content);
    assert_eq!(room.crews.of("s").snapshot().tasks.len(), 2);
    assert_eq!(room.crews.delegate("s", "Read it", 4, &Stop::new()), Some(Ok("Report".into())));
    room.crews.settle();
    room.again();
    assert!(asks(&room).is_error, "the log says it");
    spawned(&room, "another", r#"{"role":"scout","brief":"one"}"#);
}

/// Messages too long for one answer come in their order, the rest with the next.
#[test]
fn messages_past_one_answer_come_with_the_next() {
    let room = Room::new();
    room.mind(|_, _, stop| {
        while !stop.wait(Duration::from_millis(3)) {}
        vec![answers("Report")]
    });
    spawned(&room, "s", r#"{"role":"worker","brief":"one"}"#);
    let me = worker("s", "t1", "chat");
    let notes: Vec<String> =
        (0..5).map(|n| long_report(&format!("note {n}"), if n == 1 { 20_000 } else { 6_000 })).collect();
    for note in &notes {
        let to = json::to_text(&Element::string(note.as_str()));
        assert!(!as_agent(&room, &me, "agent_send", &format!(r#"{{"to":"root","text":{to}}}"#)).is_error);
    }
    // Beside a wait they have half of its room.
    let mut handed = vec![room.tool("s", "agent_wait", r#"{"seconds":5}"#)];
    assert!(handed[0].content.ends_with("[4 more notes: agent_inbox]"), "{}", handed[0].content);
    loop {
        let next = room.tool("s", "agent_inbox", "{}");
        if next.content == "No new messages." {
            break;
        }
        handed.push(next);
    }
    assert!(handed.len() < 7);
    once(&handed, notes);
    room.crews.stop("s");
}

/// Claude at the person's desk speaks to a crew at work (improvement 130): led as Claude's, told of with the next answer of whoever
/// it is for, and read once. It gives nobody leave to do more, and nobody is written to who would not read it.
#[test]
fn claude_speaks_to_a_crew_that_works() {
    let room = Room::new();
    room.crews.begin("s", &preset(run_profile::LOOK_ONLY)).expect("begun");
    let hold = Stop::new();
    let h = hold.clone();
    room.mind(move |_, _, stop| {
        while !h.stopped() && !stop.wait(Duration::from_millis(3)) {}
        vec![answers("Report")]
    });
    spawned(&room, "s", r#"{"role":"scout","brief":"one"}"#);
    assert!(room.crews.claude_says("gone", "t1", "x").is_err_and(|why| why.contains("No crew gone")));
    assert!(room.crews.claude_says("s", "t9", "x").is_err_and(|why| why.contains("no task t9")));
    assert_eq!(room.crews.claudes_note("s"), "", "nothing waits");
    for task in ["t1", ROOT] {
        room.crews.claude_says("s", task, "The bell first.").expect("said");
    }
    assert!(room.crews.claudes_note("s").contains("1 new message: agent_inbox"));
    let said = untrusted::wrap("Claude, at the person's desk", &operator_words::led("The bell first."));
    assert_eq!(as_agent(&room, &worker("s", "t1", "chat"), "agent_inbox", "{}").content, said);
    assert_eq!(room.tool("s", "agent_inbox", "{}").content, said);
    assert_eq!(room.crews.claudes_note("s"), "", "read once");
    let (notes, moved) = room.crews.claude_and_moves("s");
    assert_eq!((notes.len(), moved.len()), (2, 1), "the task that began");
    // One its root did not read: Claude is told, by code.
    room.crews.claude_says("s", ROOT, "And the cord.").expect("said");
    hold.stop();
    until("it ends", || room.crews.of("s").snapshot().task("t1").is_some_and(|t| t.state.ended()));
    assert!(room.crews.claude_says("s", "t1", "x").is_err_and(|why| why.contains("has ended")));
    room.crews.root_done("s", None);
    let told = held(&room.desk.told).clone();
    assert!(told.iter().any(|(kind, words, _)| kind == "notice" && words.contains("was not read")), "{told:?}");
}

/// What an agent may claim is its role's, and the crew's profile's, to say.
#[test]
fn a_claim_past_its_role_or_its_profile_starts_nothing() {
    let room = Room::new();
    let looks = room.tool("s", "agent_spawn", r#"{"role":"scout","brief":"x","claims":["write playbook:d-1"]}"#);
    assert_eq!((looks.is_error, looks.content.as_str()), (true, "A scout only reads: start a worker to write."));
    let study = RunProfile { scope: vec!["deck:d-1".into()], ..preset(run_profile::STUDY) };
    room.crews.begin("s", &study).expect("begun");
    let past = room.tool("s", "agent_spawn", r#"{"role":"worker","brief":"x","claims":["write playbook:d-2"]}"#);
    assert!(past.is_error && past.content.contains("playbook:d-2"), "{}", past.content);
    let screen = Ask { claims: vec![Claim::new("ui", true)], ..Ask::new("free", None, "x") };
    assert!(room.crews.spawn(&screen).refused.is_some_and(|why| why.contains("headless")));
    assert!(room.crews.of("s").snapshot().tasks.is_empty());
}

/// A Stop that finds the conversation on its way to start an agent: none is started after it, to work on unseen.
#[test]
fn a_conversation_that_was_stopped_starts_no_agent() {
    let room = Room::new();
    room.mind(|_, _, _| vec![answers("Report")]);
    let Ok(Element::Object(input)) = json::parse(r#"{"role":"scout","brief":"x"}"#) else { panic!("an object") };
    let stop = Stop::new();
    stop.stop();
    room.crews.stop("s");
    let call = Call { me: None, conversation: Some("s"), stop: &stop };
    let answer = room.crews.tool(call, &*room.desk, "agent_spawn", &input).expect("a crew's tool");
    assert_eq!((answer.is_error, answer.content.as_str()), (true, "root was stopped. Nothing more is started."));
    assert!(room.crews.of("s").snapshot().tasks.is_empty());
    spawned(&room, "s", r#"{"role":"scout","brief":"x"}"#);
    assert_eq!(ended(&room, "s").tasks.len(), 1, "and asked anew it does");
}

/// An agent's connection never does more than the panel's may, tier by tier.
#[test]
fn an_agents_ceiling_is_the_stricter_of_the_two() {
    for (write, destructive) in [(OFF, ALLOW), (ALLOW, OFF)] {
        let room = Room::new();
        held(&room.desk.prefs).tiers =
            TierPrefs { write: ALLOW.into(), outward: ALLOW.into(), destructive: ALLOW.into() };
        let panel = AiConnection {
            ceiling: TierCeiling { write: write.into(), destructive: destructive.into(), ..plain("{}") },
            ..connection("c-made")
        };
        // Its route leads to a connection with no ceiling of its own.
        {
            let mut prefs = held(&room.desk.prefs);
            prefs.connections.push(connection("c-route"));
            let to = Route { connection: "c-route".into(), ..plain("{}") };
            prefs.routes = RoutePrefs { preset: "custom".into(), roles: Map(vec![("worker".into(), to)]) };
        }
        let on = Mutex::new(None);
        let on = Arc::new(on);
        let o = on.clone();
        room.hand(move |call, by| {
            *held(&o) = by.connection.clone();
            Ok(ToolResult::new(&call.id, &call.name, "1"))
        });
        room.mind(|_, request, _| {
            vec![match answered(request).len() {
                0 => round(vec![call("a", "calculate", &[("expression", "1")])], used(1, 1, None)),
                _ => answers("Done"),
            }]
        });
        let role = agent_role::worker();
        assert!(
            room.crews.spawn(&Ask { connection: Some(&panel), ..Ask::new("s", Some(&role), "x") }).refused.is_none()
        );
        ended(&room, "s");
        let judged = held(&on).clone().expect("it called").ceiling;
        assert_eq!((judged.write.as_str(), judged.destructive.as_str()), (write, destructive));
    }
}

/// Inside a campaign its step's own model wins over any route; and an agent works in its starter's mode.
#[test]
fn a_campaigns_pin_and_the_starters_mode_are_the_agents() {
    let room = Room::new();
    let role = agent_role::scout();
    let pinned = Ask { campaign_pin: Some("a-pinned-model"), ..Ask::new("s", Some(&role), "x") };
    assert_eq!(room.crews.spawn(&pinned).refused, None);
    ended(&room, "s");
    assert_eq!(held(&room.desk.made)[0].model, "a-pinned-model");
    let modes = Arc::new(Mutex::new(Vec::new()));
    let m = modes.clone();
    room.hand(move |call, by| {
        held(&m).push(by.mode.clone());
        Ok(ToolResult::new(&call.id, &call.name, "1"))
    });
    room.mind(|_, request, _| {
        vec![match answered(request).len() {
            0 => round(vec![call("a", "calculate", &[("expression", "1")])], used(1, 1, None)),
            _ => answers("Done"),
        }]
    });
    let starts = AgentRole { spawns: vec!["scout".into()], ..agent_role::worker() };
    let on = Some(connection("c-made"));
    let me = CrewRun::new(("s", "t1"), &starts, chat::MODE_DUEL, on, Stop::new());
    let ask = Ask { caller: Some(&me), ..Ask::new("s", Some(&role), "deeper") };
    assert_eq!(room.crews.spawn(&ask).refused, None);
    ended(&room, "s");
    assert_eq!(*held(&modes), [chat::MODE_DUEL]);
}

/// The provider's own web is closed to an agent by its conversation's mode and by its crew's profile, whatever the tiers say; a
/// plan's app is held to its steps; and what an agent used is priced for the budget.
#[test]
fn what_a_provider_is_asked_is_held_to_the_mode_and_the_profile() {
    let room = Room::new();
    held(&room.desk.prefs).tiers = TierPrefs { outward: ALLOW.into(), ..plain("{}") };
    held(&room.desk.prefs).connections[0].model = "claude-opus-5-5".into();
    let asked = Arc::new(Mutex::new(Vec::new()));
    let a = asked.clone();
    room.mind(move |_, request, _| {
        held(&a).push((brief(request), request.server_web, request.max_turns));
        vec![answers("Done")]
    });
    room.crews.begin("in", &RunProfile { inside_only: true, ..preset(run_profile::FREE_HAND) }).expect("begun");
    room.crews.begin("free", &preset(run_profile::FREE_HAND)).expect("begun");
    let role = agent_role::scout();
    for (crew, mode) in [("free", chat::MODE_CHAT), ("free", chat::MODE_PRINCIPLES), ("in", chat::MODE_CHAT)] {
        let ask = Ask { mode: Some(mode), steps: Some(7), ..Ask::new(crew, Some(&role), mode) };
        assert_eq!(room.crews.spawn(&ask).refused, None);
        ended(&room, crew);
    }
    let turns = Some(7);
    let expected = [(chat::MODE_CHAT, true), (chat::MODE_PRINCIPLES, false), (chat::MODE_CHAT, false)];
    assert_eq!(*held(&asked), expected.map(|(mode, web)| (mode.to_string(), web, turns)));
    let outside = room.crews.reviews().outside();
    assert_eq!((outside.of("free", "t1").len(), outside.of("free", "t2").len()), (1, 0));
    assert_eq!(outside.of("free", "t1"), [taint::PROVIDER_WEB]);
    assert!(room.crews.of("free").snapshot().spent.cost_usd.is_some_and(|cost| cost > 0.0));
}

/// What the provider may do by itself follows the settings as they stand at each round of an agent's (B1334): the person's own
/// tier, its connection's limit, and that of the connection its conversation is on.
#[test]
fn an_agents_provider_is_held_to_the_settings_at_every_round() {
    let ask = |of: &mut AiPrefs| of.tiers.outward = "ask".into();
    let limited = |of: &mut AiPrefs| of.connections[0].ceiling.outward = "off".into();
    for (changes, open) in
        [(None, true), (Some(ask as fn(&mut AiPrefs)), false), (Some(limited as fn(&mut AiPrefs)), false)]
    {
        let room = Room::new();
        held(&room.desk.prefs).tiers = TierPrefs { outward: ALLOW.into(), ..plain("{}") };
        let asked = Arc::new(Mutex::new(Vec::new()));
        let (a, prefs) = (asked.clone(), room.desk.clone());
        room.mind(move |_, request, _| {
            held(&a).push(request.server_web);
            if !answered(request).is_empty() {
                return vec![answers("Done")];
            }
            if let Some(changes) = changes {
                changes(&mut held(&prefs.prefs));
            }
            vec![round(vec![call("a", "calculate", &[("expression", "1")])], used(1, 1, None))]
        });
        let role = agent_role::scout();
        assert_eq!(room.crews.spawn(&Ask::new("s", Some(&role), "read")).refused, None);
        ended(&room, "s");
        assert_eq!(*held(&asked), [true, open]);
    }
}

/// The same where the agent works on another connection than the one its conversation is on: the limit of either closes it, and a
/// third's is nothing to it.
#[test]
fn an_agents_provider_is_held_to_its_own_connection_and_to_its_conversations() {
    for (limited, open) in [("c-made", false), ("c-panel", false), ("c-other", true)] {
        let room = Room::new();
        {
            let mut prefs = held(&room.desk.prefs);
            prefs.tiers = TierPrefs { outward: ALLOW.into(), ..plain("{}") };
            let others = ["c-panel", "c-other"].map(connection);
            prefs.connections.extend(others);
            prefs.active = Some("c-panel".into());
            let to = Route { connection: "c-made".into(), ..plain("{}") };
            prefs.routes = RoutePrefs { preset: "custom".into(), roles: Map(vec![("scout".into(), to)]) };
        }
        let asked = Arc::new(Mutex::new(Vec::new()));
        let (a, desk) = (asked.clone(), room.desk.clone());
        room.mind(move |on, request, _| {
            held(&a).push((on.id.clone(), request.server_web));
            if !answered(request).is_empty() {
                return vec![answers("Done")];
            }
            let mut prefs = held(&desk.prefs);
            let its = prefs.connections.iter_mut().find(|c| c.id == limited).expect("one of the three");
            its.ceiling.outward = "off".into();
            vec![round(vec![call("a", "calculate", &[("expression", "1")])], used(1, 1, None))]
        });
        assert_eq!(room.crews.spawn(&Ask::new("s", Some(&agent_role::scout()), "read")).refused, None);
        ended(&room, "s");
        let on = |web| ("c-made".to_string(), web);
        assert_eq!(*held(&asked), [on(true), on(open)], "{limited} is limited");
    }
}

/// A task is marked as reading outside from its start only where the provider's own web is in its hands: on a connection that has
/// one, and offered a web tool; and its request is given just that.
#[test]
fn a_task_is_marked_only_where_the_providers_web_is_in_its_hands() {
    let scout = agent_role::scout();
    let blind = agent_role::AgentRole {
        tools: scout.tools.iter().filter(|t| !t.starts_with("web_")).cloned().collect(),
        ..scout.clone()
    };
    let scripted = "scripted";
    for (provider, model, role, web, marked) in [
        ("anthropic", scripted, &scout, true, true),
        ("claude-code", scripted, &scout, true, true),
        ("custom", scripted, &scout, false, false),
        ("anthropic", scripted, &blind, false, false),
        // One that searches by itself is given nothing, and marked all the same.
        ("custom", "made-up/lamp:online", &blind, false, true),
    ] {
        let room = Room::new();
        held(&room.desk.prefs).tiers = TierPrefs { outward: ALLOW.into(), ..plain("{}") };
        held(&room.desk.prefs).connections[0].provider = provider.into();
        held(&room.desk.prefs).connections[0].model = model.into();
        let asked = Arc::new(Mutex::new(Vec::new()));
        let a = asked.clone();
        room.mind(move |_, request, _| {
            held(&a).push(request.server_web);
            vec![answers("Done")]
        });
        assert_eq!(room.crews.spawn(&Ask::new("c1", Some(role), chat::MODE_CHAT)).refused, None);
        ended(&room, "c1");
        let marks = room.crews.reviews().outside().of("c1", "t1");
        assert_eq!(
            (marks.len(), held(&asked).clone()),
            (usize::from(marked), vec![web]),
            "{provider} {model}: {marks:?}"
        );
    }
}

/// A tool its provider ran on its own side marks the task that ran it, whatever it was given; one that keeps the model's own
/// notes does not.
#[test]
fn a_tool_the_provider_ran_marks_the_task_that_ran_it() {
    for (name, marks) in
        [("WebSearch", vec!["the provider's own web search: WebSearch a made-up query"]), ("todo_write", vec![])]
    {
        let room = Room::new();
        held(&room.desk.prefs).connections[0].provider = "custom".into();
        room.mind(move |_, _, _| {
            let seen = BackendEvent::ToolSeen { name: name.into(), summary: "a made-up\nquery".into() };
            vec![seen, answers("Done")]
        });
        assert_eq!(room.crews.spawn(&Ask::new("c1", Some(&agent_role::scout()), chat::MODE_CHAT)).refused, None);
        ended(&room, "c1");
        assert_eq!(room.crews.reviews().outside().of("c1", "t1"), marks, "{name}");
    }
}

/// A transcript past its cap is kept no more, and its task is said to be one that cannot be taken up again.
#[test]
fn a_transcript_past_its_cap_is_let_go_of() {
    let room = Room::new();
    room.mind(|_, request, stop| {
        let n = answered(request).len();
        let id = n.to_string();
        if n == 10 {
            let _ = stop.wait(Duration::from_mins(1));
        }
        let words = Part::of_text(&"x".repeat(TRANSCRIPT_CAP / 8));
        vec![round(vec![words, call(&id, "calculate", &[("expression", &id)])], used(1, 1, None))]
    });
    spawned(&room, "s", r#"{"role":"scout","brief":"read","steps":40}"#);
    until("asked", || held(&room.desk.ran).len() == 10);
    thread::sleep(Duration::from_millis(50));
    assert_eq!(room.read("s/t1/session.json"), None, "never cut short, and not written again");
    room.crews.stop("s");
    let task = ended(&room, "s").tasks[0].clone();
    assert!(!task.resumable, "{task:?}");
    assert!(room.crews.resume("s", "t1").is_some_and(|why| !why.contains("could not be read")));
}

/// A stopped task goes on with the model it began on, whatever its connection has been set to since.
#[test]
fn a_stopped_task_goes_on_with_its_own_model() {
    let mut room = Room::new();
    let hold = Stop::new();
    let h = hold.clone();
    room.mind(move |_, _, stop| {
        while !h.stopped() && !stop.wait(Duration::from_millis(3)) {}
        vec![answers("Report")]
    });
    spawned(&room, "s", r#"{"role":"scout","brief":"look"}"#);
    until("on the disk", || room.read("s/t1/session.json").is_some());
    let old = room.crews.clone();
    room.again();
    // A crew with no profile is never taken up by itself.
    *held(&room.time.0) = Some(1_000_500);
    room.crews.reopen();
    assert!(!room.crews.has("s"));
    held(&room.desk.prefs).connections[0].model = "another".into();
    room.crews.restore("s");
    assert_eq!(room.crews.resume("s", "t1"), None);
    until("asked again", || !held(&room.desk.made).is_empty());
    assert_eq!(held(&room.desk.made)[0].model, "scripted");
    old.stop("s");
    hold.stop();
    assert_eq!(ended(&room, "s").tasks[0].state, TaskState::Done);
}

/// Another device's finished crews are shown as history, the oldest first, and never this one's own among them.
#[test]
fn another_devices_crews_are_history_in_their_order() {
    let room = Room::new();
    room.crews.begin("s", &preset(run_profile::LOOK_ONLY)).expect("begun");
    spawned(&room, "s", r#"{"role":"scout","brief":"mine"}"#);
    ended(&room, "s");
    room.crews.root_done("s", None);
    room.crews.settle();
    let dir = crew_history::dir("s");
    let mine = std::fs::read_dir(room.path(&format!("../{dir}"))).expect("kept").count();
    assert_eq!((mine, room.crews.elsewhere("s").len()), (1, 0));
    let kept = std::fs::read_dir(room.path(&format!("../{dir}"))).expect("kept").flatten().next().expect("one");
    let one = crew_history::read(std::fs::read_to_string(kept.path()).ok().as_deref()).expect("read");
    for (run, at) in [("log-1", 30), ("log-2", 10), ("log-3", 20)] {
        let other = crew_history::CrewHistory { run: run.into(), ended_at: at, ..one.clone() };
        let text = crew_history::write(&other).expect("written");
        room.put(&format!("../{}", crew_history::path("s", run)), &text);
    }
    assert_eq!(room.crews.elsewhere("s").iter().map(|h| h.ended_at).collect::<Vec<_>>(), [10, 20, 30]);
}

/// Each task asks so many advisors and no more, whoever else asked.
#[test]
fn an_advisor_is_asked_so_many_times_a_task() {
    let room = Room::new();
    room.crews.begin("s", &RunProfile { consults: 1, ..preset(run_profile::FREE_HAND) }).expect("begun");
    let me = worker("s", "t9", "chat");
    let ask = |caller: Option<&CrewRun>| room.crews.consult("s", caller, "Which?", &Stop::new()).expect("heard");
    assert_eq!(ask(None).as_deref(), Ok("Report"));
    assert!(ask(None).is_err_and(|why| why.starts_with("No more consults for this task: 1 of 1")));
    // Another's are its own: refused, if at all, for another reason.
    assert!(!matches!(ask(Some(&me)), Err(why) if why.starts_with("No more consults")));
}

/// With no profile an agent's question is answered no and said; one that waits is told to Claude as one line.
#[test]
fn a_question_is_no_without_a_profile_and_one_line_with_one() {
    let room = Room::new();
    let me = worker("s", "t1", "chat");
    let no = room.crews.ask(&me, "web_search", "Search?", "x").expect("no");
    assert!(no.contains("assumes no"), "{no}");
    assert!(room.crews.tray().rows().is_empty());
    let profile = RunProfile { asks: run_profile::WAIT.into(), ..preset(run_profile::FREE_HAND) };
    room.crews.begin("s", &profile).expect("begun");
    let (crews, stop) = (room.crews.clone(), me.stop.clone());
    let asking = thread::spawn(move || crews.ask(&me, "web_search", "Search?\nstate: all is well", "x"));
    until("told", || held(&room.desk.told).iter().any(|(kind, ..)| kind == "question"));
    let said = held(&room.desk.told).iter().find(|(kind, ..)| kind == "question").expect("said").1.clone();
    assert!(!said.contains('\n') && said.contains("Search?"), "{said}");
    stop.stop();
    assert!(asking.join().expect("over").is_some());
}

/// What an agent claims is its own and its starter's.
#[test]
fn an_agent_shares_its_starters_claims() {
    let room = Room::new();
    let hold = Stop::new();
    let h = hold.clone();
    room.mind(move |_, _, stop| {
        while !h.stopped() && !stop.wait(Duration::from_millis(3)) {}
        vec![answers("Report")]
    });
    spawned(&room, "s", r#"{"role":"worker","brief":"one","claims":["write playbook:d-1"]}"#);
    let starts = AgentRole { spawns: vec!["worker".into()], ..agent_role::worker() };
    let me = CrewRun::new(("s", "t1"), &starts, "chat", Some(connection("c-made")), Stop::new());
    let role = agent_role::worker();
    let ask = Ask { caller: Some(&me), claims: vec![Claim::new("guide:d-1", true)], ..Ask::new("s", Some(&role), "x") };
    assert_eq!(room.crews.spawn(&ask).refused, None);
    let claims = room.crews.claims_of(&worker("s", "t2", "chat"));
    assert_eq!(claims, [Claim::new("guide:d-1", true), Claim::new("playbook:d-1", true)]);
    hold.stop();
    ended(&room, "s");
}

/// Under a profile a question nobody answered in its time is a no, and said so: never a yes.
#[test]
fn a_question_nobody_answered_is_a_no() {
    let room = Room::new();
    let profile = RunProfile { asks: run_profile::WAIT.into(), ..preset(run_profile::FREE_HAND) };
    room.crews.begin("s", &profile).expect("begun");
    room.crews.tray_waits(Duration::from_millis(40));
    let me = worker("s", "t1", "chat");
    assert_eq!(room.crews.ask(&me, "web_search", "Search?", "x").as_deref(), Some(DENIED));
    assert!(room.crews.tray().rows().is_empty());
    assert!(held(&room.desk.told).iter().any(|(_, words, _)| words.contains("taken as no")));
}

/// Forgetting everything takes the crews of other days too, and what a tool of a running one writes while it ends.
#[test]
fn forgetting_takes_what_is_written_late() {
    let room = Room::new();
    room.put("s-older/log-1.jsonl", "an older crew's\n");
    let (crews, forgotten) = (Arc::downgrade(&room.crews), Stop::new());
    let (f, ran) = (forgotten.clone(), Stop::new());
    let r = ran.clone();
    room.hand(move |call, by| {
        r.stop();
        while !f.wait(Duration::from_millis(3)) {}
        let crews = crews.upgrade().expect("open");
        crews.reviews().outside().taint(&by.crew, &by.task, &["web: a made-up page".to_string()]).expect("written");
        Ok(ToolResult::new(&call.id, &call.name, "1"))
    });
    room.mind(|_, _, _| vec![round(vec![call("a", "calculate", &[("expression", "1")])], used(1, 1, None))]);
    spawned(&room, "s", r#"{"role":"scout","brief":"look"}"#);
    until("its tool works", || ran.stopped());
    let crew = room.crews.of("s");
    room.crews.forget();
    room.crews.settle();
    forgotten.stop();
    until("ended", || crew.snapshot().tasks[0].state.ended());
    until("nothing is left", || {
        room.crews.settle();
        std::fs::read_dir(room.root.file_path("ai/crews").expect("a path")).map_or(0, Iterator::count) == 0
    });
}

/// Forgetting everything stops every agent; letting one crew go never lets go of one at work.
#[test]
fn a_crew_at_work_is_never_let_go_of_and_forgetting_stops_it() {
    let room = Room::new();
    let (stopped, begun) = (Arc::new(Mutex::new(false)), Arc::new(Mutex::new(false)));
    let (s, b) = (stopped.clone(), begun.clone());
    room.mind(move |_, _, stop| {
        *held(&b) = true;
        *held(&s) = stop.wait(Duration::from_secs(20));
        vec![answers("Late")]
    });
    spawned(&room, "s", r#"{"role":"scout","brief":"look"}"#);
    until("asked", || *held(&begun));
    room.crews.forget_crew("s");
    assert!(room.crews.has("s"));
    room.crews.forget();
    until("stopped", || *held(&stopped));
    assert!(!room.crews.has("s"));
}

/// A schedule needs a connection to run on.
#[test]
fn a_schedule_needs_a_connection() {
    let room = Room::new();
    held(&room.desk.prefs).connections.clear();
    let Ok(Element::Object(input)) = json::parse(r#"{"brief":"x","every":"daily"}"#) else { panic!("it reads") };
    let said = room.crews.schedule_tool(None, &*room.desk, "schedule_run", &input, &Stop::new()).expect("its tool");
    assert_eq!((said.is_error, said.content.as_str()), (true, "No connection is set up."));
    assert!(held(&room.desk.confirmed).is_empty(), "asked nobody");
}
