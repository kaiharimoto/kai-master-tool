//! `CrewCarryOnRunTest`, by name, and a crew's root in the conversation's own run: its budget, what it is offered, what it reads
//! from outside, and how its crew's run ends.

mod crew_room;
mod scripted;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use crew_room::{Room, call, connection, held, plain, round, until, used};
use neue_ai::crews::carry_on::opening;
use neue_ai::crews::reviews::{BookWrite, Follows, Writer};
use neue_ai::talk::{Begin, Desk, Inbox, Talk, Talker, Told, Work};
use neue_ai::talks::Talks;
use neue_ai::traces::Traces;
use neue_core::ai::agent_loop::{AgentEvent, BackendEvent, TurnRequest};
use neue_core::ai::ai_tools;
use neue_core::ai::chat::{self, AiSession, ChatTurn, Part, Role, ToolResult};
use neue_core::ai::crew::crew_carry_on::{self, BY, LEAD};
use neue_core::ai::crew::crew_log::{self, ROOT};
use neue_core::ai::crew::crew_review::CrewWrite;
use neue_core::ai::crew::run_profile::{self, RunBudget, RunProfile};
use neue_core::ai::crew::study_claims;
use neue_core::ai::playbook::playbook::Playbook;
use neue_core::ai::queued::Queued;
use neue_core::ai::tool_tiers::ASK;
use neue_core::ai::wire::provider_trouble;
use neue_core::stored::generated::AiPrefs;
use neue_net::live::Stop;
use scripted::{Model, Round, Tools};

struct Nothing;

impl Desk for Nothing {
    fn standing(&self, _: &AiSession) -> String {
        String::new()
    }
}

impl Inbox for Nothing {
    fn take(&self) -> Vec<Queued> {
        Vec::new()
    }
}

type Asked = Arc<Mutex<Vec<TurnRequest>>>;

/// The conversation's own run, on a model that answers by what it is asked.
fn run(
    room: &Room,
    session: &AiSession,
    asked: &Asked,
    mind: impl Fn(&TurnRequest) -> BackendEvent + Send + 'static,
) -> (Talk, mpsc::Receiver<()>) {
    runs(room, session, asked, Box::new(move |request, _, emit| emit(mind(request))))
}

/// The same on a model that answers as `answers` does.
fn runs(room: &Room, session: &AiSession, asked: &Asked, answers: Round) -> (Talk, mpsc::Receiver<()>) {
    let stop = Stop::new();
    let model = Model { rounds: vec![answers].into(), asked: asked.clone(), stop: stop.clone(), own_loop: false };
    let (woken, wakes) = mpsc::channel();
    let woken = Mutex::new(woken);
    let prefs = held(&room.desk.prefs).clone();
    let desk = room.desk.clone();
    let runner = Tools(Box::new(move |call| {
        if call.name == "todo_write" {
            let items = neue_core::ai::tool_spec::strings(&call.input, "items");
            *held(&desk.plan) = items;
        }
        Ok(ToolResult::new(&call.id, &call.name, "Done."))
    }));
    let traces = Traces::new(room.root.clone(), room.time.clone());
    let talker = Talker::new(Talks::new(room.root.clone()), traces).with_crews((*room.crews).clone());
    *held(&room.desk.panel_shows) = Some((session.id.clone(), true));
    let begun = talker.begin(Begin {
        session: session.clone(),
        connection: prefs.connections[0].clone(),
        prefs,
        model: Box::new(model),
        stop,
        tools: ai_tools::all().to_vec(),
        runner: Box::new(runner),
        desk: Box::new(Nothing),
        inbox: Arc::new(Nothing),
        wake: Arc::new(move || {
            let _ = held(&woken).send(());
        }),
        strength: "strong".into(),
        rounds: None,
        work: Work::Answer,
        tells_claude: false,
    });
    (begun.expect("begun"), wakes)
}

/// To its end: the conversation as it is then, and what went wrong.
fn to_the_end(room: &Room, (talk, wakes): (Talk, mpsc::Receiver<()>)) -> (Option<AiSession>, Option<String>) {
    let mut last = None;
    loop {
        while let Some(told) = talk.next() {
            match told {
                Told::Session(session) => last = Some(*session),
                Told::Over { problem, .. } => {
                    if let Some((_, answers)) = &mut *held(&room.desk.panel_shows) {
                        *answers = false;
                    }
                    return (last, problem.map(|p| p.message));
                }
                _ => {}
            }
        }
        wakes.recv_timeout(Duration::from_secs(20)).expect("something more");
    }
}

fn asking(id: &str, words: &str) -> AiSession {
    AiSession { turns: vec![ChatTurn::user(words, None, 1, Vec::new())], ..AiSession::new(id) }
}

fn words(text: &str) -> BackendEvent {
    round(vec![Part::of_text(text)], used(100, 10, None))
}

fn free(parts: &[&str]) -> RunProfile {
    RunProfile {
        budget: RunBudget::of_minutes(30),
        parts: parts.iter().map(|p| (*p).to_string()).collect(),
        ..run_profile::preset(run_profile::FREE_HAND, ASK, None, None)
    }
}

/// How the crew's run ended, as its log keeps it.
fn why(room: &Room, conversation: &str) -> Option<String> {
    room.crews.of(conversation).entries().iter().rev().find_map(|e| e.why.clone())
}

/// The rounds of an answer are its profile's only while a run counts them; after its end they are the panel's own (B1302).
#[test]
fn a_profiles_rounds_are_for_its_run_alone() {
    let room = Room::new();
    room.crews.begin("s", &RunProfile { root_steps: 40, ..free(&[]) }).expect("begun");
    let rounds = || {
        let asked = Asked::default();
        let looks = |_: &TurnRequest| round(vec![call("c", "list_decks", &[])], used(100, 10, None));
        to_the_end(&room, run(&room, &asking("s", "Look."), &asked, looks));
        held(&asked).len()
    };
    assert_eq!(rounds(), 40);
    room.crews.root_done("s", Some("over"));
    until("over", || room.crews.budgeted("s").is_none());
    assert!(room.crews.profile_of("s").is_some(), "its limits stay");
    assert_eq!(rounds(), neue_core::ai::agent_loop::MAX_STEPS);
}

/// `aSummaryIsCountedAgainstTheSwarmsBudget`: what a long conversation's summary costs is its swarm's budget's too, once.
#[test]
fn a_summary_is_counted_against_the_swarms_budget() {
    let room = Room::new();
    held(&room.desk.prefs).connections[0].window = Some(12_000);
    let mut session = asking("s-sum", "Begin.");
    for n in 1..=12 {
        let said = format!("{n} {}", "word ".repeat(1_200));
        session.turns.push(ChatTurn::assistant(&said, 1));
        session.turns.push(ChatTurn::user(&said, None, 1, Vec::new()));
    }
    session.turns.push(ChatTurn::assistant("So.", 1));
    session.turns.push(ChatTurn::user("Go on.", None, 1, Vec::new()));
    room.crews.begin("s-sum", &free(&[])).expect("begun");
    let asked = Asked::default();
    let going =
        run(&room, &session, &asked, |_| round(vec![Part::of_text("In short: a plan.")], used(1_000, 10, None)));
    let (last, problem) = to_the_end(&room, going);
    assert_eq!(problem, None);
    let asked = held(&asked).len();
    assert!(asked > 1 && held(&room.desk.prefs).connections.len() == 1, "a summary, then the answer: {asked}");
    let each = i64::try_from(asked).expect("a few") * 1_000;
    assert_eq!(last.expect("the conversation").usage.input, each);
    assert_eq!(room.crews.of("s-sum").snapshot().spent.input, each, "{asked} asked");
}

/// `aRootThatStopsEarlyIsCuedUntilItsPartsAreDone`.
#[test]
fn a_root_that_stops_early_is_cued_until_its_parts_are_done() {
    let room = Room::new();
    let profile = free(&["Part one", "Part two"]);
    room.crews.begin("s", &profile).expect("begun");
    *held(&room.desk.plan) = crew_carry_on::seed(&profile.parts);
    let mind = |request: &TurnRequest| {
        let asked = request.history.iter().rfind(|t| t.role == Role::User && !t.is_tool_results()).expect("asked");
        let answered = request.history.last().is_some_and(ChatTurn::is_tool_results);
        if !asked.text().contains(LEAD) {
            words("I wrote part one.")
        } else if answered {
            words("Both parts are written.")
        } else {
            let mut plan = call("p1", "todo_write", &[]);
            if let Part::ToolUse(plan) = &mut plan {
                let done = ["[x] Part one", "[x] Part two"].map(neue_core::json::Element::string);
                plan.input.put("items", neue_core::json::Element::Array(done.to_vec()));
            }
            // What it marks done it has written: nothing else is done (B1399).
            let wrote = call("p2", "memory", &[("target", "memory"), ("action", "add"), ("text", "Two parts.")]);
            round(vec![plan, wrote], used(100, 10, None))
        }
    };
    let (session, problem) =
        to_the_end(&room, run(&room, &asking("s", "Write the two parts."), &Asked::default(), mind));
    assert_eq!(problem, None);
    until("cued", || held(&room.desk.cues).len() == 1);
    let (to, cue) = held(&room.desk.cues)[0].clone();
    assert!(to == "s" && cue.starts_with(LEAD) && cue.contains("still open: Part one; Part two"), "{cue}");
    assert!(room.crews.budgeted("s").is_some(), "its run goes on");
    // Sent as the app's turn, it is nobody's words.
    let mut session = session.expect("kept");
    let mut turn = ChatTurn::user(&cue, None, 2, Vec::new());
    turn.by = BY.into();
    assert!(turn.person_words().is_empty());
    session.turns.push(turn);
    let (session, _) = to_the_end(&room, run(&room, &session, &Asked::default(), mind));
    until("over", || room.crews.budgeted("s").is_none());
    assert_eq!(held(&room.desk.cues).len(), 1, "one cue");
    assert!(session.expect("kept").turns.iter().any(|t| t.text().contains("Both parts are written")));
    assert_eq!(why(&room, "s").as_deref(), Some(crew_carry_on::DONE));
}

/// A swarm that wrote chapters and calls it done has its guide read back to it by the app, once: what stands in two of them it answers,
/// and then it is over whatever it answered. One whose chapters say nothing twice is over as before.
#[test]
fn a_swarm_that_wrote_chapters_has_the_guide_read_back_to_it_once() {
    let twice = "Hold the paper lantern back until the second bell has answered the first of their monsters.";
    let other = "Side the kiln out when they go first, and keep the heron for the turn after the net.";
    let chapter = |id: &str, words: &str| {
        format!(
            r#"{{"id":"{id}","title":"Of {id}","sections":[{{"id":"{id}/a","title":"A","blocks":[{{"type":"text","id":"{id}/a/1","text":"{words}"}}]}}]}}"#
        )
    };
    let book = |of: &[String]| format!(r#"{{"title":"Made","chapters":[{}]}}"#, of.join(","));
    for (second, told) in [(twice, true), (other, false)] {
        let room = Room::new();
        let profile = free(&["The guide"]);
        room.crews.begin("s", &profile).expect("begun");
        *held(&room.desk.plan) = vec!["[x] The guide".to_string()];
        let was = book(&[chapter("lines", twice)]);
        let is = book(&[chapter("lines", twice), chapter("herons", second)]);
        room.put("../guides/d-1.book.json", &was);
        let reviews = room.crews.reviews();
        let before = reviews.snapshot("reader_guide", &["deck:d-1".into()]).expect("read");
        room.put("../guides/d-1.book.json", &is);
        let by = Writer { crew: "s", task: "t1", role: "worker" };
        let wrote = BookWrite { before: Some(was), after: Some(is) };
        reviews.wrote(by, ("reader_guide", "x"), &before, Some(&wrote), 7).expect("written down");
        let session = asking("s", "Write the guide.");
        let _ = to_the_end(&room, run(&room, &session, &Asked::default(), |_| words("All of it is written.")));
        if told {
            until("read back", || held(&room.desk.cues).len() == 1);
            let cue = held(&room.desk.cues)[0].1.clone();
            assert!(
                cue.starts_with(LEAD) && cue.contains("read the guide back whole") && cue.contains("Of herons"),
                "{cue}"
            );
            assert!(room.crews.budgeted("s").is_some(), "its run goes on for the answer");
            let _ =
                to_the_end(&room, run(&room, &session, &Asked::default(), |_| words("It stays: a rule said again.")));
        }
        until("over", || room.crews.budgeted("s").is_none());
        assert_eq!(held(&room.desk.cues).len(), usize::from(told), "once, and never as a judge of the answer");
        assert_eq!(why(&room, "s").as_deref(), Some(crew_carry_on::DONE));
    }
}

/// What the person took back is no longer the swarm's: the same words, written by the person since, are not read back to it. And what it
/// was is kept no longer, or the next run could put it back.
#[test]
fn what_was_taken_back_is_not_read_back_nor_kept() {
    let twice = "Hold the paper lantern back until the second bell has answered the first of their monsters.";
    let chapter = |id: &str, words: &str| {
        format!(
            r#"{{"id":"{id}","title":"Of {id}","sections":[{{"id":"{id}/a","title":"A","blocks":[{{"type":"text","id":"{id}/a/1","text":"{words}"}}]}}]}}"#
        )
    };
    let book = |of: &[&str]| format!(r#"{{"title":"Made","chapters":[{}]}}"#, of.join(","));
    let (lines, kiln, herons) =
        (chapter("lines", twice), chapter("kiln", "Side it out when they go first."), chapter("herons", twice));
    let room = Room::new();
    room.crews.begin("s", &free(&["The guide"])).expect("begun");
    *held(&room.desk.plan) = vec!["[x] The guide".to_string()];
    let reviews = room.crews.reviews();
    let path = "../guides/d-1.book.json";
    let steps = [book(&[&lines]), book(&[&lines, &kiln]), book(&[&lines, &kiln, &herons])];
    room.put(path, &steps[0]);
    for pair in steps.windows(2) {
        let before = reviews.snapshot("reader_guide", &["deck:d-1".into()]).expect("read");
        room.put(path, &pair[1]);
        let by = Writer { crew: "s", task: "t1", role: "worker" };
        let wrote = BookWrite { before: Some(pair[0].clone()), after: Some(pair[1].clone()) };
        reviews.wrote(by, ("reader_guide", "x"), &before, Some(&wrote), 7).expect("written down");
    }
    let version = |of: &str, id: &str| format!(r#""{id}@5":{{"chapter":"{id}","at":5,"text":{of}}}"#);
    let kept = [version(&herons, "herons"), version(&lines, "lines")].join(",");
    room.put("../brain/d-1/chapters.json", &format!(r#"{{"version":1,"kept":{{{kept}}}}}"#));
    reviews.undo("s", 2, &Alone, 9).expect("undone");
    let past = std::fs::read_to_string(room.path("../brain/d-1/chapters.json")).expect("the versions");
    assert!(!past.contains("herons") && past.contains("lines@5"), "{past}");
    // The person's own, word for word.
    room.put(path, &steps[2]);
    let _ = to_the_end(&room, run(&room, &asking("s", "Write the guide."), &Asked::default(), |_| words("Written.")));
    until("over", || room.crews.budgeted("s").is_none());
    assert!(held(&room.desk.cues).is_empty(), "{:?}", held(&room.desk.cues));
}

/// Nothing follows an undo.
struct Alone;

impl Follows for Alone {
    fn playbook(&self, _: &Playbook) -> Result<(), String> {
        Ok(())
    }
    fn with_book(&self, _: &str, step: &mut dyn FnMut()) {
        step();
    }
    fn undone(&self, _: &CrewWrite) {}
}

/// B1399: with no list, or with its own ticked and nothing written, a root is not done by its first answer: it is asked, three times
/// at the most where nothing comes of it, and its end says so. One that only looks has done what it ticks.
#[test]
fn a_root_with_no_list_or_a_ticked_one_is_asked_before_it_is_done() {
    let looks = run_profile::preset(run_profile::LOOK_ONLY, ASK, None, None);
    let mut night = run_profile::preset(run_profile::OVERNIGHT, ASK, None, None);
    night.tiers.write = looks.tiers.write.clone();
    let lesson = RunProfile { budget: RunBudget::default(), ..free(&[]) };
    for (id, profile, plan, says) in [
        ("s-none", free(&[]), &[][..], Some("You have no plan")),
        ("s-ticked", free(&[]), &["[x] The one part"][..], Some("nothing was written")),
        ("s-looks", looks.clone(), &["[x] The one part"][..], None),
        // One started for a question is over with its answer; a night's goes on though it only looks.
        ("s-question", looks, &[][..], None),
        ("s-night", night, &[][..], Some("You have no plan")),
        // A lesson's own crew has no budget to use, and is over with its answer.
        ("s-lesson", lesson, &[][..], None),
    ] {
        let room = Room::new();
        room.crews.begin(id, &profile).expect("begun");
        *held(&room.desk.plan) = plan.iter().map(ToString::to_string).collect();
        let mut session = asking(id, "Go");
        for n in 1..=3 {
            let _ = to_the_end(&room, run(&room, &session, &Asked::default(), |_| words("Done.")));
            if says.is_none() {
                break;
            }
            until("cued", || held(&room.desk.cues).len() == n);
            session.turns.push(ChatTurn::assistant("Done.", 2));
            session.turns.push(ChatTurn { by: BY.into(), ..ChatTurn::user("Go on.", None, 2, Vec::new()) });
        }
        if let Some(says) = says {
            assert!(
                held(&room.desk.cues).iter().all(|(_, cue)| cue.contains(says)),
                "{id}: {:?}",
                held(&room.desk.cues)
            );
            let _ = to_the_end(&room, run(&room, &session, &Asked::default(), |_| words("Done.")));
        }
        until("over", || room.crews.budgeted(id).is_none());
        let over = why(&room, id).expect("why");
        assert_eq!(over == crew_carry_on::DONE, says.is_none(), "{id}: {over}");
        assert_eq!(held(&room.desk.cues).len(), if says.is_some() { 3 } else { 0 });
    }
}

/// Stopped by the person, broken off by an error, or left for another conversation: nothing is cued, and the log says why.
#[test]
fn a_stop_an_error_and_another_conversation_end_the_crews_run() {
    let room = Room::new();
    for (id, how) in
        [("s-stop", "stop"), ("s-fail", "fail"), ("s-empty", "empty"), ("s-key", "key"), ("s-left", "left")]
    {
        room.crews.begin(id, &free(&["Part one"])).expect("begun");
        *held(&room.desk.plan) = vec!["[ ] Part one".into()];
        let stopped = Arc::new(AtomicBool::new(false));
        let by_then = Arc::clone(&stopped);
        let mind = move |_: &TurnRequest| match how {
            "fail" => BackendEvent::Failed { message: "made up".into(), auth: false, retryable: false },
            "empty" => BackendEvent::Failed {
                message: provider_trouble::worded("made up", 402, None),
                auth: false,
                retryable: false,
            },
            "key" => BackendEvent::Failed { message: "made up".into(), auth: true, retryable: false },
            "stop" => {
                // It has nothing to say until the stop is over, so a stop that waited for it would wait for its whole time.
                let began = Instant::now();
                while !by_then.load(Ordering::Acquire) && began.elapsed() < Duration::from_secs(5) {
                    std::thread::sleep(Duration::from_millis(2));
                }
                by_then.store(true, Ordering::Release);
                words("late")
            }
            _ => words("One."),
        };
        let running = run(&room, &asking(id, "Go"), &Asked::default(), mind);
        if how == "stop" {
            assert!(running.0.stop().is_some());
            assert!(
                !stopped.swap(true, Ordering::AcqRel),
                "answered at once, and not once its model had said its last"
            );
        } else {
            if how == "left" {
                *held(&room.desk.panel_shows) = Some(("another".into(), false));
            }
            let _ = to_the_end(&room, running);
        }
        until("over", || room.crews.budgeted(id).is_none());
    }
    assert_eq!(why(&room, "s-stop").as_deref(), Some(crew_carry_on::STOPPED));
    assert_eq!(why(&room, "s-fail").as_deref(), Some(crew_carry_on::FAILED));
    // Somebody has to fill the account, or give a key that is taken: the page of the morning says which.
    assert_eq!(why(&room, "s-empty").as_deref(), Some(crew_carry_on::EMPTY));
    assert_eq!(why(&room, "s-key").as_deref(), Some(crew_carry_on::LOCKED_OUT));
    assert_eq!(why(&room, "s-left").as_deref(), Some("its conversation was no longer the one in the panel"));
    std::thread::sleep(Duration::from_millis(100));
    assert!(held(&room.desk.cues).is_empty());
}

/// The app closed while the root answers: it is cut off, to be cued again. Asked something once its swarm's run is over, it is a
/// chat like any other, and what it had said is kept.
#[test]
fn the_app_closed_leaves_a_swarm_at_work_cut_off_and_keeps_the_words_of_one_that_is_over() {
    for over in [false, true] {
        let room = Room::new();
        room.crews.begin("s-closed", &free(&[])).expect("begun");
        if over {
            room.crews.root_done("s-closed", None);
            until("its run over", || room.crews.of("s-closed").is_over());
        }
        let hold = Stop::new();
        let held_on = hold.clone();
        let answers: Round = Box::new(move |_, _, emit| {
            let on = emit(BackendEvent::TextDelta("There were".into()));
            while !held_on.wait(Duration::from_millis(5)) && !held_on.stopped() {}
            on
        });
        let (talk, _wakes) = runs(&room, &asking("s-closed", "How many?"), &Asked::default(), answers);
        until("a word", || {
            std::iter::from_fn(|| talk.next()).any(|told| matches!(told, Told::Event(AgentEvent::Text(_))))
        });
        let left = talk.leave().expect("it answered");
        assert!(talk.leave().is_none(), "once");
        hold.stop();
        let said: Vec<String> = left.turns.iter().map(ChatTurn::text).collect();
        let kept: &[&str] = if over { &["How many?", "There were \u{2026}"] } else { &["How many?"] };
        assert_eq!(said, kept, "over: {over}");
        assert_eq!(room.crews.of("s-closed").is_over(), over, "no Stop of the person's");
    }
}

/// What the root spends is the crew's budget's, read before its next tool; spent, no part of it goes on.
#[test]
fn the_root_spends_from_its_crews_budget() {
    let room = Room::new();
    *held(&room.desk.says_yes) = false;
    let profile = RunProfile { budget: RunBudget::of_dollars(1.0), ..free(&["Part one"]) };
    room.crews.begin("s", &profile).expect("begun");
    *held(&room.desk.plan) = vec!["[ ] Part one".into()];
    let crews = room.crews.clone();
    let mind = move |request: &TurnRequest| {
        if request.history.len() < 4 {
            let n = request.history.len().to_string();
            round(vec![call(&n, "calculate", &[("expression", &n)])], used(1, 1, Some(0.45)))
        } else {
            // As the host does before each tool of the root's.
            let refused = crews.before_root_tool("s", &Stop::new()).expect("heard");
            assert!(refused.is_some_and(|why| why.contains("budget")));
            words("What I have.")
        }
    };
    let _ = to_the_end(&room, run(&room, &asking("s", "Go"), &Asked::default(), mind));
    until("over", || room.crews.budgeted("s").is_none());
    assert_eq!(held(&room.desk.confirmed).len(), 1, "asked once, at most of it");
    assert_eq!(why(&room, "s").as_deref(), Some(crew_carry_on::SPENT));
    let spent = room.crews.of("s").snapshot().spent.cost_usd;
    assert!(spent.is_some_and(|cost| cost >= 0.9), "{spent:?}");
    assert!(room.crews.of("s").entries().iter().any(|e| e.kind == crew_log::SPENT && e.from == ROOT));
}

/// One that was refused a tool for its budget is not cued again, though that is not known to be spent: it could only not be read.
#[test]
fn a_root_refused_for_its_budget_is_not_cued() {
    for refused in [true, false] {
        let room = Room::new();
        room.crews.begin("s", &free(&["Part one"])).expect("begun");
        let crews = room.crews.clone();
        let mind = move |_: &TurnRequest| {
            if refused {
                crews.root_refused("s", "It is spent.");
            }
            words("What I have.")
        };
        let _ = to_the_end(&room, run(&room, &asking("s", "Go"), &Asked::default(), mind));
        until("over, or cued", || room.crews.budgeted("s").is_none() || !held(&room.desk.cues).is_empty());
        assert_eq!(held(&room.desk.cues).is_empty(), refused);
        assert_eq!(why(&room, "s").as_deref(), refused.then_some(crew_carry_on::SPENT));
        room.crews.stop("s");
    }
}

/// A crew's root is offered what its profile lets it reach, and no more; without one, as before.
#[test]
fn the_root_is_offered_what_its_profile_lets_it_reach() {
    let room = Room::new();
    let offered = |id: &str, profile: Option<RunProfile>| {
        if let Some(profile) = profile {
            room.crews.begin(id, &profile).expect("begun");
        }
        let asked = Asked::default();
        let _ = to_the_end(&room, run(&room, &asking(id, "Go"), &asked, |_| words("Done.")));
        let request = held(&asked)[0].clone();
        (request.tools.iter().map(|t| t.name.clone()).collect::<Vec<_>>(), request.server_web)
    };
    let look = |inside: bool| {
        let own = run_profile::preset(run_profile::LOOK_ONLY, ASK, None, None);
        Some(RunProfile { inside_only: inside, ..own })
    };
    let (every, web) = offered("s-none", None);
    assert!(web && every.iter().any(|t| t == "web_search"));
    for (id, profile) in [("s-look", look(false)), ("s-inside", look(true))] {
        let (tools, web) = offered(id, profile);
        assert!(!web && !tools.iter().any(|t| t == "web_search" || t == "web_fetch"), "{id}");
        assert!(tools.iter().any(|t| t == "agent_spawn") && tools.len() < every.len(), "{id}");
    }
    let (inside, web) = offered("s-free", Some(RunProfile { inside_only: true, ..free(&[]) }));
    assert!(!web && !inside.iter().any(|t| neue_core::ai::crew::taint::reads_outside(t)));
}

/// A provider's own web, run on its side, taints the root that ran it; what the app's own tools read is the host's to say.
#[test]
fn a_provider_that_reads_the_web_itself_taints_the_root() {
    let room = Room::new();
    let asked = Asked::default();
    let seen = Mutex::new(vec!["WebSearch", "todo_write"]);
    let model: Round = Box::new(move |_, _, emit| {
        for name in seen.lock().expect("held").drain(..) {
            emit(BackendEvent::ToolSeen { name: name.into(), summary: "\u{201c}a made-up\n query\u{201d}".into() })?;
        }
        emit(words("Done."))
    });
    let stop = Stop::new();
    let model = Model { rounds: vec![model].into(), asked, stop: stop.clone(), own_loop: true };
    let talker = Talker::new(Talks::new(room.root.clone()), Traces::new(room.root.clone(), room.time.clone()))
        .with_crews((*room.crews).clone());
    let prefs: AiPrefs = plain("{}");
    let (woken, wakes) = mpsc::channel();
    let woken = Mutex::new(woken);
    let begun = talker.begin(Begin {
        session: asking("s", "Go"),
        connection: connection("c"),
        prefs,
        model: Box::new(model),
        stop,
        tools: Vec::new(),
        runner: Box::new(scripted::two()),
        desk: Box::new(Nothing),
        inbox: Arc::new(Nothing),
        wake: Arc::new(move || {
            let _ = held(&woken).send(());
        }),
        strength: String::new(),
        rounds: None,
        work: Work::Answer,
        tells_claude: false,
    });
    let _ = to_the_end(&room, (begun.expect("begun"), wakes));
    let read = room.crews.reviews().outside().of("s", ROOT);
    assert_eq!(read.len(), 1, "{read:?}");
    assert!(read[0].starts_with("the provider's own web search: WebSearch") && !read[0].contains('\n'), "{read:?}");
}

/// A model that searches by itself says nothing of it, so the root on it is marked from its start; another is not.
#[test]
fn a_root_on_a_model_that_searches_by_itself_is_marked() {
    for (model, marks) in [("made-up/compound", 1), ("made-up/lamp", 0)] {
        let room = Room::new();
        held(&room.desk.prefs).connections[0].model = model.into();
        let _ = to_the_end(&room, run(&room, &asking("s", "Go"), &Asked::default(), |_| words("Done.")));
        assert_eq!(room.crews.reviews().outside().of("s", ROOT).len(), marks, "{model}");
    }
}

/// A self-study as a crew holds its deck while it runs and lets go of it after; while another writes the deck, it waits, said.
#[test]
fn a_self_study_as_a_crew_holds_its_deck() {
    let room = Room::new();
    held(&room.desk.prefs).study_as_crew = true;
    let mut session = asking("s", "Study it");
    session.mode = chat::MODE_STUDY.into();
    session.deck_id = Some("d-1".into());
    let crews = room.crews.clone();
    let holder = move || crews.board().lock().expect("held").holders().first().map(|(who, _)| who.clone());
    let within = holder.clone();
    let mind = move |_: &TurnRequest| words(&within().unwrap_or_default());
    let (kept, problem) = to_the_end(&room, run(&room, &session, &Asked::default(), mind));
    assert_eq!(problem, None);
    let said = kept.expect("kept").turns.last().expect("an answer").text();
    assert!(said.starts_with(&study_claims::tune_holder("s")), "{said}");
    assert_eq!(holder(), None);
    assert_eq!(room.crews.profile_of("s").expect("Study's").scope, ["deck:d-1"]);

    room.crews.job_began("sleep/d-1#1");
    let sleeps = [neue_core::ai::crew::claim_board::Claim::new("brain:d-1", true)];
    room.crews.board().lock().expect("held").look("sleep/d-1#1", &sleeps, &[]).expect("free");
    let asked = Asked::default();
    let (_, problem) = to_the_end(&room, run(&room, &session, &asked, |_| words("never")));
    assert!(problem.is_some_and(|why| why.starts_with("The study waits: ") && why.contains("sleep/d-1#1")));
    assert!(held(&asked).is_empty());
}

/// What the root of a crew the person started is told of it.
#[test]
fn a_crew_begins_with_what_it_is() {
    let named = |deck: &str| (deck == "d-1").then(|| "Pond Newts".to_string());
    let profile = free(&["Part one", "Part two"]);
    let said = opening(" Write it. ", &profile, None, &named);
    assert!(said.starts_with("Write it.\n\n(A swarm run the person started, under '"), "{said}");
    assert!(said.contains(" Its parts: 1. Part one 2. Part two Keep your plan with todo_write"), "{said}");
    assert!(!said.contains("reads nothing from outside"));
    let inside = RunProfile { inside_only: true, ..free(&[]) };
    let said = opening("x", &inside, Some("operator:claude"), &named);
    assert!(said.contains("A swarm run Claude started for the person (operator:claude), under"), "{said}");
    assert!(said.contains(" It reads nothing from outside the app:") && !said.contains("Its parts"), "{said}");
}
