//! The app ended by force in every state a night's work can be in, and opened again: as each file it writes is put in its place, just before and
//! right after. Whatever the moment, nothing is done twice, nothing that Ai was told is there is lost, and the morning's report tells of all of it.

use neue_core::ai::crew::crew_fold;

use super::morning::{Found, Wrong};
use super::*;

/// How long the small night may take, in minutes.
const LONG: i32 = 150;

/// One thing of each kind that a night leaves behind.
fn small(deck: &str) -> VecDeque<Act> {
    let study = json!({ "ref": "Ai's own study" });
    let pawn = name(PAWN);
    VecDeque::from([
        measured(deck),
        Act {
            name: "a line",
            minutes: 2,
            goes: Goes::Well,
            rounds: vec![
                round(vec![added(&line("Scout and trap", "The scout is summoned, and the trap waits.", SCOUT, SNARE))]),
                with_last("line", |id| call("playbook_check", json!({ "ids": [id] }))),
            ],
        },
        act(
            "an agent writes",
            2,
            vec![
                vec![call(
                    "agent_spawn",
                    json!({ "role": "worker", "brief": "Write down this wisdom: bells are held", "claims": [format!("write playbook:{deck}")] }),
                )],
                vec![call("agent_wait", json!({ "seconds": 60 }))],
                vec![principle(
                    "Two at once",
                    "Two cards are set at once where one alone would tell what it is.",
                    &study,
                )],
            ],
        ),
        act(
            "asks",
            2,
            vec![vec![call(
                "hold_question",
                json!({ "claim": "The second game is played slower by most who bring Bells", "why": "It is too slow.", "changes": "The plan against them." }),
            )]],
        ),
        act(
            "proposes",
            2,
            vec![vec![call(
                "deck_propose",
                json!({ "deck_id": deck, "title": "One less", "ops": [{ "op": "remove", "card": pawn, "count": 1 }], "why": "It is too slow. (judgment)" }),
            )]],
        ),
        act(
            "notes it down",
            2,
            vec![vec![call(
                "memory",
                json!({ "action": "add", "scope": "guide", "text": "The hall is loud after four, and the clock is seen from the left side alone." }),
            )]],
        ),
        // The provider refuses until it was waited for; a page is read, and what is written after it is the app's to ask about.
        Act { goes: Goes::Limited, ..act("meets a limit", 2, vec![vec![words("This took a while.")]]) },
        act(
            "reads a page",
            2,
            vec![
                vec![call("web_fetch", json!({ "url": PAGE }))],
                vec![principle(
                    "What everybody plays",
                    "Everybody holds the first bell until the second monster, on every list.",
                    &study,
                )],
            ],
        ),
        Act {
            name: "a plan that can be played",
            minutes: 2,
            goes: Goes::Well,
            rounds: vec![round(vec![sided(deck, "Drums", &[&name(KNIGHT)], &[&name(TINKER)], DRUMS)])],
        },
    ])
}

/// The small night, the app ended at each of `ends` in turn. None where there is no C compiler.
fn ended_at(ends: &[String]) -> Option<Night> {
    let mut night = Night::evening(25, 0, |_, deck| (small(deck), 0))?;
    night.minutes = Some(LONG);
    night.cut.store(true, Ordering::SeqCst);
    night.script.lock().expect("script").rests = 30;
    night.before = Some(Found::of(&night));
    night.ends.lock().expect("held").extend(ends.iter().cloned());
    night.plays();
    Some(night)
}

/// Every file that is put in its place in the small night, in order.
fn names(night: &Night) -> Vec<String> {
    let told = std::fs::read_to_string(night.clock.of("names")).expect("the names");
    told.lines().filter(|line| !line.starts_with('+')).map(str::to_string).collect()
}

/// What Ai was told is kept is there.
fn of_the_talks(night: &Night, now: &Found, notes: &str, wrong: &mut Wrong) {
    let root = night.home.root();
    let mut kept = 0;
    for f in root.files("ai/sessions").expect("listed") {
        let talk: AiSession = kotlinx::constant(&read(&root, &f));
        let results: BTreeMap<String, String> = talk
            .turns
            .iter()
            .flat_map(ChatTurn::tool_results)
            .filter(|r| !r.is_error)
            .map(|r| (r.id.clone(), r.content.clone()))
            .collect();
        for call in talk.turns.iter().flat_map(ChatTurn::tool_uses) {
            let Some(said) = results.get(&call.id) else { continue };
            let text = |key: &str| {
                call.input.get(key).and_then(neue_core::json::Element::content).unwrap_or_default().to_string()
            };
            let there = match call.name.as_str() {
                "playbook_write" => {
                    let id = said.strip_prefix("Kept ").and_then(|rest| rest.split(':').next()).unwrap_or_default();
                    now.plays.contains_key(id)
                }
                "reader_guide" => said
                    .split('"')
                    .nth(1)
                    .is_some_and(|title| now.chapters.values().any(|c| c.contains(&format!("title: {title:?}")))),
                "hold_question" => now.tray.all().any(|q| q.claim == text("claim")),
                "deck_propose" => now.proposals.proposals.iter().any(|p| p.title == text("title")),
                "memory" => notes.contains(&text("text")),
                "set_siding_plan" => now.sided.contains_key("Drums"),
                _ => continue,
            };
            kept += usize::from(there);
            wrong.unless(there, format!("Ai was told {:?}, and it is not there", take(said, 120)));
        }
    }
    println!("{kept} things kept and told");
}

/// What is wrong in the morning after so many nights, whatever the app was ended in.
pub(super) fn wrong_in(night: &Night, nights: usize) -> Vec<String> {
    let minutes = i64::from(night.minutes.expect("how long it may take"));
    let (was, now) = (night.before.as_ref().expect("the evening"), Found::of(night));
    let (page, words) = morning::page(&now, &BTreeSet::new());
    let mut wrong = Wrong::default();
    let root = night.home.root();
    let begun = |crew: &&neue_core::ai::report::night::taking::Crew| {
        crew.logs.iter().any(|(_, log)| log.as_ref().is_none_or(|log| !log.is_empty()))
    };
    let crews: Vec<_> = now.told.records.crews.iter().filter(begun).collect();
    wrong.unless(crews.len() == nights, format!("{} swarms were begun", crews.len()));
    let mut briefs: BTreeMap<String, usize> = BTreeMap::new();
    let mut logged = 0.0;
    let mut of_write: BTreeSet<String> = BTreeSet::new();
    for crew in crews {
        let log: Vec<_> = crew.logs.iter().flat_map(|(_, log)| log.clone().expect("it reads")).collect();
        let snapshot = crew_fold::fold(&log, false);
        wrong.unless(snapshot.over, "its run is not over");
        wrong.unless(snapshot.active().count() == 0, "somebody is at work still");
        snapshot.tasks.iter().for_each(|t| *briefs.entry(t.brief.clone()).or_default() += 1);
        logged += log.iter().filter(|e| e.kind == crew_log::SPENT).filter_map(|e| e.cost_usd).sum::<f64>();
        let worked = neue_core::ai::crew::crew_clock::worked(&log, i64::MAX, false) / 60_000;
        println!("it worked {worked} minutes of {minutes}");
        wrong.unless(worked <= minutes + 2 * night.longest + 30, format!("it worked {worked} minutes of {minutes}"));
        // What an agent wrote is in its review, and so is the orchestrator's.
        let writes = crew.writes.clone().expect("they read");
        of_write.extend(writes.iter().flat_map(|w| &w.entries).map(|e| e.id.clone()));
    }
    let loose: Vec<_> = now.plays.keys().filter(|id| !was.plays.contains_key(*id) && !of_write.contains(*id)).collect();
    wrong.unless(loose.is_empty(), format!("{loose:?} are in no review"));
    let once = |what: &str, of: Vec<String>, wrong: &mut Wrong| {
        let mut many: BTreeMap<String, usize> = BTreeMap::new();
        for one in of {
            *many.entry(one).or_default() += 1;
        }
        let twice: Vec<_> = many.iter().filter(|(_, n)| **n > 1).collect();
        wrong.unless(twice.is_empty(), format!("{what} twice: {twice:?}"));
    };
    wrong.unless(briefs.values().all(|n| *n == 1), format!("an agent was sent twice: {briefs:?}"));
    once("in the playbook", now.plays.values().map(|p| p.title.clone()).collect(), &mut wrong);
    once("asked", now.tray.all().map(|q| q.claim.clone()).collect(), &mut wrong);
    once("proposed", now.proposals.proposals.iter().map(|p| p.title.clone()).collect(), &mut wrong);
    let notes = read(&root, &format!("ai/guides/{}.md", night.deck));
    once("noted", notes.lines().filter(|l| l.starts_with("- ")).map(str::to_string).collect(), &mut wrong);

    of_the_talks(night, &now, &notes, &mut wrong);

    // The report: one tells of each change, all of them together tell of every one, and the money is the log's.
    let mut told: BTreeMap<String, usize> = BTreeMap::new();
    for (.., report) in &now.told.reports {
        for line in
            report.lines.iter().filter(|l| l.part == neue_core::ai::report::night::report::CHANGED && l.from.n > 0)
        {
            line.items
                .iter()
                .for_each(|i| *told.entry(format!("{} {} {}", line.from.of, line.from.n, i.id)).or_default() += 1);
        }
    }
    wrong.unless(told.values().all(|n| *n == 1), format!("told of twice: {told:?}"));
    let new = now.plays.keys().filter(|id| !was.plays.contains_key(*id)).chain(now.chapters.keys());
    for id in new {
        wrong.unless(told.keys().any(|k| k.ends_with(&format!(" {id}"))), format!("no report tells of {id}"));
    }
    wrong
        .unless((page.cost.dollars - logged).abs() < 0.005, format!("the page says {:?}, the log {logged}", page.cost));
    wrong.unless(words.contains("swarm"), "the page says nothing of the run");
    // Nothing else is another.
    wrong.unless(was.cards == now.cards && was.decks == now.decks, "the decks are others");
    wrong.unless(was.settings == now.settings, "the settings are others");
    wrong.unless(was.schedules == now.schedules, "a run is set for later");
    // Nobody is paid for the same twice but for what the app was ended under. The six that were refused cost nothing.
    let mut asked: BTreeMap<String, usize> = BTreeMap::new();
    night.models.asked.lock().expect("asked").iter().for_each(|body| *asked.entry(body.clone()).or_default() += 1);
    let again: usize = asked.values().map(|n| n - 1).sum();
    let turned_away = usize::try_from(night.models.turned_away.load(Ordering::SeqCst)).expect("few");
    wrong.unless(again <= 8 + turned_away, format!("{again} requests were sent again word for word"));
    wrong.0
}

/// The small night as it is, and how often it puts a file in its place.
#[test]
fn a_small_night() {
    let Some(night) = ended_at(&[]) else { return };
    let names = names(&night);
    let lines = std::fs::read_to_string(night.clock.of("names")).expect("the names");
    let lines = lines.lines().filter(|line| line.starts_with('+')).count();
    println!("{} files put in their places, and {lines} lines in the logs:\n{}", names.len(), names.join("\n"));
    if std::env::var_os("NEUE_NIGHT_TELLS").is_some() {
        night.tells();
    }
    let wrong = wrong_in(&night, 1);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// The app ended by force at three of the places a small night has, on both sides of the file. `NEUE_ENDS` names others: `17b` before the
/// seventeenth file is put in its place, `17a` right after, and `17b,3a` a second time as the app that was opened again puts its third; `w9t` in the middle of the ninth line put into a log.
#[test]
fn a_restart_in_any_state() {
    let asked = std::env::var("NEUE_ENDS").unwrap_or_else(|_| "19b 45a w9t".into());
    let mut all = Vec::new();
    for ends in asked.split_whitespace() {
        let Some(night) = ended_at(&ends.split(',').map(str::to_string).collect::<Vec<_>>()) else { return };
        let names = names(&night);
        let at = |end: &str| {
            end[..end.len() - 1]
                .trim_start_matches('w')
                .parse::<usize>()
                .ok()
                .and_then(|n| names.get(n - 1).cloned())
                .unwrap_or_default()
        };
        let place = format!("{ends} ({})", at(ends.split(',').next().expect("one")));
        if std::env::var_os("NEUE_NIGHT_TELLS").is_some() {
            night.tells();
        }
        all.extend(wrong_in(&night, 1).into_iter().map(|wrong| format!("{place}: {wrong}")));
    }
    assert!(all.is_empty(), "{}", all.join("\n"));
}
