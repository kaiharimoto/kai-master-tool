//! A swarm as the window, its tools and its crews hold it together: what is made here is known here, one that reads nothing from
//! outside reaches nothing there, and what its root writes after reading outside is all held for the person.

use std::thread;
use std::time::Duration;

use neue_core::ai::chat::ChatTurn;
use neue_core::ai::crew::crew_log::ROOT;
use neue_core::ai::crew::crew_review::{CrewWrite, UNDONE};
use neue_core::ai::crew::run_profile::{self, STUDY};
use neue_core::ai::tool_tiers::{ALLOW, OFF};
use neue_pages::ai::AiState;
use neue_pages::ai::crews::Engine;

use crate::crews::tests::{Room, Says, form};
use crate::told_tests::{open, put};

/// The person lets Ai write and reach outside without a question.
fn free(room: &mut Room) {
    room.host.app.update_settings(|s| {
        (s.ai.tiers.write, s.ai.tiers.outward) = (ALLOW.into(), ALLOW.into());
    });
}

/// How many of its tools have answered in a request.
fn step(body: &str) -> usize {
    body.matches("\"role\":\"tool\"").count()
}

fn results(turns: &[ChatTurn]) -> Vec<(bool, String)> {
    turns.iter().flat_map(ChatTurn::tool_results).map(|r| (r.is_error, r.content.clone())).collect()
}

/// A conversation begun in the panel and one a swarm runs in are known to be this desk's while their model still thinks of its
/// first word: whatever they start is known to be begun here.
#[test]
fn every_conversation_made_here_is_known_before_its_first_answer() {
    for swarm in [false, true] {
        let (mut room, _) = Room::new(|_| {
            thread::sleep(Duration::from_millis(400));
            Says::Words("So.")
        });
        let runs = room.runs.clone();
        let start = if swarm {
            let begins = thread::Builder::new().name("a test's".into());
            Some(begins.spawn(move || runs.start(&form("Learn the lanterns"))).expect("a thread"))
        } else {
            room.says("How many lanterns?");
            None
        };
        let id = room.until("its first word asked for", |room| {
            let ai = room.host.app.held::<AiState>()?;
            ai.running().then(|| ai.session().map(|s| s.id.clone()))?
        });
        assert_eq!(room.runs.crews().reviews().outside().unknown_of(&id), [], "swarm: {swarm}");
        room.answered();
        if let Some(start) = start {
            start.join().expect("ended").expect("begun");
        }
    }
}

/// One started with nothing from outside the app, by a person who lets the outside in: neither its root nor its agent is offered
/// anything there, a call of it all the same is refused, and what the root writes in the deck it studies rests on nothing.
#[test]
fn a_swarm_started_inside_only_reaches_nothing_outside_and_is_never_tainted() {
    let (mut room, asked) = Room::new(|body| {
        if body.contains("You are a helper") {
            return match step(body) {
                0 => Says::Calls("web_search", r#"{"query":"lanterns"}"#),
                _ => Says::Words("It reads as written."),
            };
        }
        match step(body) {
            0 => Says::Calls("rulings", r#"{"card":"A Made-up Lantern"}"#),
            1 => Says::Calls("agent_spawn", r#"{"role":"scout","brief":"Read the lanterns"}"#),
            2 => Says::Calls("agent_wait", r#"{"seconds":20}"#),
            3 => Says::Calls("memory", r#"{"action":"add","scope":"guide","text":"Hang three first."}"#),
            _ => Says::Words("Written."),
        }
    });
    free(&mut room);
    open(&mut room, "lamps");
    let mut study = form("Write my notes down");
    (study.preset, study.inside_only) = (STUDY.into(), true);
    study.deck = Some("lamps".into());
    let runs = room.runs.clone();
    let start = thread::Builder::new().name("a test's".into()).spawn(move || runs.start(&study)).expect("a thread");
    let talk = room.answered();
    start.join().expect("ended").expect("begun");
    let profile = room.runs.crews().profile_of(&talk.id).expect("its own");
    assert!(profile.inside_only && profile.tiers.outward == OFF && profile.scope == ["deck:lamps"], "{profile:?}");
    let told = talk.turns[0].text();
    assert!(told.contains("It may change the deck Paper lamps;"), "{told}");
    assert!(told.contains("It reads nothing from outside the app"), "{told}");

    let bodies = asked.lock().expect("held").clone();
    let (agents, roots): (Vec<_>, Vec<_>) = bodies.iter().partition(|body| body.contains("You are a helper"));
    for (who, bodies) in [("agent", agents), ("root", roots)] {
        assert!(!bodies.is_empty(), "{who}");
        let offered = |name: &str| bodies.iter().any(|b| b.contains(&format!("\"name\":\"{name}\",\"description\"")));
        for tool in ["web_search", "web_fetch", "rulings", "archetype_guide", "course_open", "replay_library"] {
            assert!(!offered(tool), "the {who} is offered {tool}");
        }
        assert!(offered("get_deck"), "{who}");
    }
    let answers = results(&talk.turns);
    assert_eq!(answers[0], (true, run_profile::INSIDE_ONLY_REFUSAL.to_string()));
    assert!(answers[1..].iter().all(|(failed, _)| !failed), "{answers:?}");
    assert!(
        asked.lock().expect("held").iter().any(|b| b.contains("web_search is not one of")),
        "the agent's was refused"
    );

    let outside = |task: &str| room.runs.crews().reviews().outside().of(&talk.id, task);
    assert_eq!((outside(ROOT), outside("t1")), (vec![], vec![]));
    let writes = room.runs.writes(&talk.id);
    assert_eq!(writes.iter().map(|w| (w.resource.as_str(), w.tainted())).collect::<Vec<_>>(), [("guide:lamps", false)]);
    let guide = String::from_utf8(room.root.read("ai/guides/lamps.md").expect("written")).expect("words");
    assert!(guide.contains("Hang three first."), "{guide}");
}

/// Once a root has read what came from outside, every write of its is held: a skill, what it notes of the person, a chapter. Each
/// is taken back. What has no way back it is refused, though a moment before it was not.
#[test]
fn a_root_that_read_outside_has_every_write_held_and_deletes_nothing() {
    const PAGE: &str = "web_fetch https://lantern.example/";
    let (mut room, _) = Room::new(|body| match step(body) {
        0 => Says::Calls("set_setting", r#"{"key":"limitMarks","value":false}"#),
        1 => Says::Calls("playbook_read", r#"{"deck_id":"kites","ids":["pr-1"]}"#),
        2 => Says::Calls(
            "skill_manage",
            r#"{"action":"create","name":"pond folding","description":"When to fold.","body":"Fold once."}"#,
        ),
        3 => Says::Calls("memory", r#"{"action":"add","scope":"user","text":"Prefers to go second."}"#),
        4 => Says::Calls(
            "reader_guide",
            r#"{"action":"write_chapter","chapter":{"id":"mine","title":"High water","sections":[{"title":"One","blocks":[{"type":"text","text":"Lead with the lanterns and hold the rest until they have answered."}]}]}}"#,
        ),
        5 => Says::Calls("set_setting", r#"{"key":"limitMarks","value":true}"#),
        _ => Says::Words("Written."),
    });
    free(&mut room);
    open(&mut room, "lamps");
    let book = r#"{"deckId":"kites","plays":[{"id":"pr-1","kind":"principle","title":"Fly low"}]}"#;
    put(&room, "ai/playbooks/kites.json", book);
    let waits = r#"[{"n":1,"task":"root","role":"root","tool":"playbook_write","resource":"playbook:kites","words":"","at":1,"path":"playbooks/kites.json","kind":"playbook","entries":[{"id":"pr-1"}],"outside":["web_fetch https://lantern.example/"]}]"#;
    put(&room, "ai/crews/another/wrote.json", waits);
    let runs = room.runs.clone();
    let start = thread::Builder::new()
        .name("a test's".into())
        .spawn(move || runs.start(&form("Write the lanterns down")))
        .expect("a thread");
    let talk = room.answered();
    start.join().expect("ended").expect("begun");
    let answers = results(&talk.turns);
    assert_eq!(
        answers.iter().map(|(failed, _)| *failed).collect::<Vec<_>>(),
        [false, false, false, false, false, true],
        "{answers:#?}"
    );
    assert!(answers[5].1.contains("read from outside"), "{}", answers[5].1);
    assert!(!room.host.app.settings().limit_marks, "it stays as it was set before");
    let writes = room.runs.writes(&talk.id);
    let resources: Vec<&str> = writes.iter().map(|w| w.resource.as_str()).collect();
    assert_eq!(resources, ["skill:pond-folding", "user", "deck:lamps"]);
    assert!(writes.iter().all(|w| w.pending() && w.outside == [PAGE] && w.task == ROOT), "{writes:?}");
    room.runs.crews().reviews().settle(&talk.id).expect("written");
    assert!(room.runs.writes(&talk.id).iter().all(CrewWrite::pending), "the next run keeps none of it");
    for w in writes.iter().rev() {
        room.runs.undo(&talk.id, w.n).expect("taken back");
    }
    assert!(room.runs.writes(&talk.id).iter().all(|w| w.state == UNDONE));
    let left =
        |path: &str| room.root.read(path).map(|text| String::from_utf8(text).expect("words")).unwrap_or_default();
    assert!(!left("ai/USER.md").contains("second") && !left("ai/guides/lamps.book.json").contains("High water"));
    assert!(!left("ai/skills/pond-folding/SKILL.md").contains("Fold once"));
    // The skill it wrote is among that one's versions, and that it was taken back.
    let versions = room.until("the undoing written down", |room| {
        let files = room.root.files("ai/better/skills/pond-folding").ok()?;
        let texts = files.iter().map(|at| String::from_utf8(room.root.read(at).expect("read")).expect("words"));
        Some(texts.collect::<Vec<_>>()).filter(|all| all.len() == 2)
    });
    let (wrote, back) = (|t: &&String| t.contains("Fold once."), |t: &&String| t.contains("\"how\":\"back\""));
    assert!(versions.iter().any(|t| wrote(&t)) && versions.iter().any(|t| back(&t)), "{versions:?}");
}
