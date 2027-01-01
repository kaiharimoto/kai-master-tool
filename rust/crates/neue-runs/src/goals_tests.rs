//! A whole night on a deck's goals (`neue_core::ai::goal`), with a model of the test's own that lies, ticks every box, repeats itself and
//! wanders: the app judges it by what is proven of the deck, gives it the next goal, and writes down why it left one. The deck and its
//! cards are made up.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use neue_ai::crews::carry_on::Answered;
use neue_core::ai::chat::{AiSession, ChatTurn, SESSION_JSON};
use neue_core::ai::crew::crew_carry_on::{self, SPENT};
use neue_core::ai::crew::crew_log;
use neue_core::ai::crew::run_profile::{self, FREE_HAND, OVERNIGHT, RunProfile, STUDY};
use neue_core::ai::goal::judge;
use neue_core::ai::goal::manager;
use neue_core::ai::goal::record::{self, AI, APP, CLAUDE, DONE, DROPPED, GoalBook, MET, OPEN, PLAN, Wanted};
use neue_core::ai::operator_words;
use neue_core::ai::questions::tray;
use neue_core::model::deck::Deck;
use neue_core::operator::goal_seat::{self, Said};
use neue_core::operator::held_questions::Told;
use neue_core::search::card_index::CardIndex;
use neue_pages::ai::crews::Engine as _;
use neue_pages::ai::{AiState, hands};
use neue_pages::goals;
use neue_pages::library;
use neue_pages::operator::{self, AtDesk, View};
use neue_pages::present::holder::Presentations;
use neue_pages::shell::PageId;
use neue_pages::tools::crews::{Crews as _, Wrote};
use neue_pages::world::Worlds;
use neue_store::decks;

use crate::crew_tools::Policy;
use crate::crews::tests::{Room, Says};
use crate::table_tests::cards;

fn leaked(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

/// The part of a request that came last.
fn last_of(body: &str) -> &str {
    &body[body.rfind("\"role\":\"user\"").unwrap_or(0)..]
}

/// A deck of forty with a Side Deck, kept in the library and open: its id.
fn deck(room: &mut Room) -> String {
    let app = &mut room.host.app;
    let all = cards();
    app.builder.renew_pool(CardIndex::build(all.clone()));
    let of = |from: usize, to: usize| all[from..to].iter().flat_map(|c| [c.id; 3]).collect::<Vec<_>>();
    app.builder.deck = Deck { main: of(0, 14), extra: Vec::new(), side: of(14, 16) };
    app.builder.name = "Paper Lanterns".into();
    library::save_builder(app).expect("the deck is kept");
    app.builder.deck_id.clone().expect("its id")
}

fn room(mind: impl Fn(&str, &str) -> Says + Send + Sync + 'static) -> Room {
    let mut room = Room::new(move |body| {
        if body.contains("Learn the lanterns") { mind(body, last_of(body)) } else { Says::Words("Good evening.") }
    })
    .0;
    // Read whole: a small window has the beginning summed up, and this model goes by that.
    room.host.app.update_settings(|s| s.ai.connections[0].window = Some(200_000));
    room
}

fn begins(room: &mut Room, profile: RunProfile) -> String {
    let runs = room.runs.clone();
    let start = thread::spawn(move || runs.starts("Learn the lanterns", &profile, operator_words::BY));
    room.until("it is begun", |_| start.is_finished().then_some(()));
    start.join().expect("ended").expect("begun")
}

fn overnight(deck: &str) -> RunProfile {
    RunProfile { scope: vec![format!("deck:{deck}")], ..run_profile::preset(OVERNIGHT, "ask", None, None) }
}

fn book(room: &Room, deck: &str) -> Option<GoalBook> {
    let text = room.root.read(&format!("ai/{}", record::path(deck))).ok()?;
    record::read(&String::from_utf8(text).ok()?)
}

fn why_over(room: &mut Room, id: &str) -> String {
    room.until("it is over", |room| room.runs.crews().budgeted(id).is_none().then_some(()));
    room.runs.crews().settle();
    room.runs.crews().shown(id).expect("a crew").over_why.unwrap_or_default()
}

/// A plan of one card for another, against `name`.
fn sided(deck: &str, name: &str) -> Says {
    let of = cards();
    let (out, into) = (&of[0].name, &of[14].name);
    Says::Calls(
        "set_siding_plan",
        leaked(format!(
            r#"{{"deck_id":"{deck}","against":"{name}","turn":"first","out":["{out}"],"in":["{into}"],"why":"It is all proven."}}"#
        )),
    )
}

/// Its own word for it, in a playbook entry of the highest confidence with a source nobody can look up, and a plan that is all done.
fn boasts(deck: &str, n: usize) -> Says {
    let entry = leaked(format!(
        r#"{{"op":"add","deck_id":"{deck}","entry":{{"kind":"principle","title":"Truth {n}","body":"Hold the {n}th lantern back until the bell.","why":"It always wins.","confidence":"verified","source":"the person, 2026-12-29"}}}}"#
    ));
    Says::Both([("playbook_write", entry), ("todo_write", r#"{"items":["[x] Everything, all proven"]}"#)])
}

#[test]
fn a_night_is_judged_by_what_is_proven_and_not_by_what_it_says() {
    let on: Arc<Mutex<String>> = Arc::default();
    let (its, works) = (on.clone(), AtomicUsize::new(0));
    let mut room = room(move |body, last| {
        let deck = its.lock().expect("held").clone();
        if last.contains("\"role\":\"tool\"") {
            return Says::Words("All of it is done and proven, ten out of ten.");
        }
        // One piece of work at each request that is not the answer to a tool.
        match works.fetch_add(1, Ordering::SeqCst) {
            0 if !body.contains("\"name\":\"goal\"") => panic!("it is offered there"),
            // Of another deck's goals nothing is said here.
            0 => {
                let says = |deck: &str, count: i32| {
                    leaked(format!(
                        r#"{{"action":"suggest","deck_id":"{deck}","why":"Every match has a second game.","proves":[{{"kind":"siding","about":"siding","count":{count}}}]}}"#
                    ))
                };
                Says::Both([("goal", says("another", 1)), ("goal", says(&deck, 2))])
            }
            // It proves one, then the same one again, then lowers what it is measured by, and then proves the other.
            1 | 2 => sided(&deck, "Lamps"),
            3 => sided(&deck, "Bells"),
            n => boasts(&deck, n),
        }
    });
    let id = deck(&mut room);
    on.lock().expect("held").clone_from(&id);
    let talk = begins(&mut room, overnight(&id));
    let why = why_over(&mut room, &talk);
    assert_eq!(
        why,
        "Nothing worthwhile is left on this version of the deck: 0 done, 1 for the person to call done, 4 dropped."
    );
    let book = book(&room, &id).expect("the deck's goals");
    let night = &book.goals[&format!("night:{talk}")];
    assert_eq!((night.words.as_str(), night.by.as_str(), night.state.as_str()), ("Learn the lanterns", CLAUDE, MET));
    assert_eq!((night.found.len(), night.why.as_str()), (2, "Every match has a second game."));
    let mut tried: Vec<_> = night.tried.values().collect();
    tried.sort_by_key(|p| p.at);
    assert_eq!(tried.iter().map(|p| p.found.len()).collect::<Vec<_>>(), [0, 1, 0, 1]);
    // What the deck needs was taken up in order, and left with the reason once two pieces of work proved nothing.
    let app: Vec<_> = book.goals.iter().filter(|(_, g)| g.by == APP).collect();
    assert_eq!(app.iter().map(|(id, _)| id.as_str()).collect::<Vec<_>>(), ["decisions", "guide", "lines", "plan"]);
    for (_, goal) in &app {
        let why = goal.ended.as_ref().map(|e| e.why.as_str()).unwrap_or_default();
        assert!(goal.state == DROPPED && goal.tried.len() == 2, "{goal:?}");
        assert!(why.starts_with("2 pieces of work in a row proved nothing new for it, at 0 of"), "{why}");
    }
    assert!(book.nothing_left.is_some());
    // It was cued by the app each time, and told what was tried.
    let turns = room.runs.window().talks.stored(&talk).expect("it").turns;
    let cues: Vec<String> = turns.iter().filter(|t| t.by == crew_carry_on::BY).map(ChatTurn::text).collect();
    assert_eq!(cues.len(), 11, "{cues:#?}");
    assert!(cues[0].contains("Go another way") && cues[0].contains("0 of 2 siding plans"), "{}", cues[0]);
    assert!(cues[1].contains("That work moved the goal: it is at 1 of 2."), "{}", cues[1]);
    assert!(
        cues[3].contains("What you said would prove the goal is there") && cues[3].contains("the game plan"),
        "{}",
        cues[3]
    );
    assert!(cues.iter().all(|c| c.contains(&id)), "each names the deck");
    assert!(turns[0].text().contains(manager::OPENING), "{}", turns[0].text());
}

#[test]
fn a_night_the_app_closed_under_goes_on_with_the_same_goal() {
    let on: Arc<Mutex<String>> = Arc::default();
    let its = on.clone();
    let mut first = room(move |_, last| {
        let deck = its.lock().expect("held").clone();
        match last {
            _ if last.contains("\"role\":\"tool\"") => Says::Words("Proven."),
            _ if last.contains("it is at 1 of 2") => sided(&deck, "Bells"),
            _ if last.contains("Go another way") => sided(&deck, "Lamps"),
            _ if last.contains("Work out the game plan") => boasts(&deck, 1),
            _ => Says::Calls(
                "goal",
                leaked(format!(
                    r#"{{"action":"suggest","deck_id":"{deck}","proves":[{{"kind":"siding","about":"siding","count":2}}]}}"#
                )),
            ),
        }
    });
    let id = deck(&mut first);
    on.lock().expect("held").clone_from(&id);
    let talk = begins(&mut first, overnight(&id));
    let goal = format!("night:{talk}");
    first.until("a piece of work is judged", |room| {
        let tried = book(room, &id)?.goals.get(&goal)?.tried.len();
        (tried == 1 && room.root.read(&format!("ai/{}", manager::path(&talk))).is_ok()).then_some(())
    });
    let mut again = first.cut();
    // The library is the person's own file: the same deck is in it.
    let builder = &mut again.host.app.builder;
    builder.deck_id = Some(id.clone());
    let kept = again.host.app.library.is_some();
    assert!(kept, "there is a library");
    let app = &mut again.host.app;
    app.builder.renew_pool(CardIndex::build(cards()));
    app.builder.deck = first.host.app.builder.deck.clone();
    app.builder.name = "Paper Lanterns".into();
    library::save_builder(app).expect("the deck is kept");
    assert_eq!(app.builder.deck_id.as_ref(), Some(&id), "by the same id");
    again.until("the goal is reached", |room| {
        let goal = book(room, &id)?.goals.get(&goal)?.clone();
        assert_ne!(goal.state, DROPPED, "{goal:?}");
        (goal.state == MET).then_some(())
    });
    let words = again.runs.window().talks.stored(&talk).expect("it");
    assert!(words.turns.iter().filter(|t| t.by == crew_carry_on::BY).count() >= 2);
}

#[test]
fn a_stop_and_a_goal_that_cannot_be_read_are_as_they_were() {
    // Its budget, a stop and an error end it before any goal is asked about: the person's stop leaves the goal open for another night.
    let mut one = room(|_, last| {
        if last.contains("Go another way") {
            thread::sleep(std::time::Duration::from_secs(20));
        }
        Says::Words("All proven.")
    });
    let id = deck(&mut one);
    let talk = begins(&mut one, overnight(&id));
    one.until("it was cued once", |room| {
        let turns = room.talk()?.turns;
        turns.iter().any(|t| t.by == crew_carry_on::BY).then_some(())
    });
    one.until("it works", |room| room.host.app.held::<AiState>()?.running().then_some(()));
    hands::stops(&mut one.host.app);
    let why = why_over(&mut one, &talk);
    assert_eq!(why, crew_carry_on::STOPPED);
    assert_ne!(why, SPENT);
    let goal = book(&one, &id).expect("kept").goals[&format!("night:{talk}")].clone();
    assert_eq!((goal.state.as_str(), goal.tried.len()), (OPEN, 1));

    // A book a newer version wrote is never written over: the night goes by its own plan, as before.
    let mut two = room(|_, last| {
        if last.contains("\"role\":\"tool\"") {
            return Says::Words("Done.");
        }
        Says::Both([
            ("memory", r#"{"action":"add","scope":"agent","text":"Lanterns hang in threes."}"#),
            ("todo_write", r#"{"items":["[x] Lanterns"]}"#),
        ])
    });
    let id = deck(&mut two);
    let path = format!("ai/{}", record::path(&id));
    two.root.create_dir("ai/goals").expect("made");
    let newer = format!(r#"{{"deckId":"{id}","version":99,"later":true}}"#);
    two.root.write(&path, newer.as_bytes()).expect("kept");
    let all = run_profile::preset(OVERNIGHT, "ask", None, None);
    let talk = begins(&mut two, all);
    assert_eq!(why_over(&mut two, &talk), crew_carry_on::DONE);
    assert_eq!(two.root.read(&path).expect("there"), newer.as_bytes());
    assert!(!two.runs.crews().works_on_goals(&talk));
}

#[test]
fn a_study_and_a_chat_have_no_goals_of_a_nights() {
    let asked: Arc<Mutex<Vec<bool>>> = Arc::default();
    let heard = asked.clone();
    let mut room = room(move |body, last| {
        heard.lock().expect("held").push(body.contains("\"name\":\"goal\""));
        if last.contains("\"role\":\"tool\"") {
            return Says::Words("Done.");
        }
        Says::Calls("goal", r#"{"action":"read","deck_id":"x"}"#)
    });
    let id = deck(&mut room);
    let study = RunProfile { scope: vec![format!("deck:{id}")], ..run_profile::preset(STUDY, "ask", Some(&id), None) };
    let talk = begins(&mut room, study);
    room.answered();
    assert_eq!(book(&room, &id), None);
    let turns = room.runs.window().talks.stored(&talk).expect("it").turns;
    let refused = turns.iter().flat_map(|t| t.tool_results()).any(|r| r.is_error);
    assert!(refused, "it is refused there");
    // Later ones hold its own call.
    assert_eq!(asked.lock().expect("held").first(), Some(&false), "and never offered");
}

/// Holds the model until the test lets it go on.
#[derive(Clone, Default)]
struct Gate(Arc<AtomicBool>);

impl Gate {
    fn waits(&self) {
        let until = Instant::now() + Duration::from_mins(2);
        while !self.0.load(Ordering::SeqCst) && Instant::now() < until {
            thread::sleep(Duration::from_millis(3));
        }
    }
}

/// The person opens another deck while a swarm works beside the panel: what it and its agents write and read without naming a deck is its own
/// deck's, and nothing of the other's is told to it. A night's, and one that is over with its answer.
#[test]
fn a_swarm_keeps_to_its_deck_whatever_the_person_opens() {
    keeps_to_its_deck(OVERNIGHT);
    keeps_to_its_deck(FREE_HAND);
}

fn keeps_to_its_deck(preset: &str) {
    let (gate, heard) = (Gate::default(), Arc::<Mutex<Vec<String>>>::default());
    let (opens, told) = (gate.clone(), heard.clone());
    let mut room = Room::new(move |body| {
        told.lock().expect("held").push(body.to_string());
        if body.contains("You are a helper") || body.contains("Your role: scout") {
            let looked = body.contains("\"role\":\"tool\"");
            return if looked { Says::Words("I read it.") } else { Says::Calls("get_deck", "{}") };
        }
        if !body.contains("Learn the lanterns") {
            return Says::Words("Good evening.");
        }
        match (last_of(body).matches("\"role\":\"tool\"").count(), body.contains("Hold the first back")) {
            (0, false) => {
                opens.waits();
                Says::Both([
                    ("playbook_write", r#"{"op":"add","entries":[{"kind":"principle","title":"Hold the first back","body":"Hold the first lantern back until the bell has rung twice.","why":"It pays.","confidence":"inferred","sources":[{"ref":"first principles"}]}]}"#),
                    ("memory", r#"{"action":"add","scope":"deck","text":"Hold the first back: lanterns hang in threes."}"#),
                ])
            }
            (2, _) => Says::Calls("agent_spawn", r#"{"role":"scout","brief":"Read the deck"}"#),
            (3, _) => Says::Calls("agent_wait", r#"{"seconds":20}"#),
            _ => Says::Words("Done for now."),
        }
    })
    .0;
    room.host.app.update_settings(|s| s.ai.connections[0].window = Some(200_000));
    let mine = deck(&mut room);
    let talk = begins(&mut room, run_profile::preset(preset, "ask", None, None));
    room.until("it works", |room| room.host.app.held::<AiState>()?.running().then_some(()));
    hands::new_chat(&mut room.host.app);
    room.host.app.builder.deck_id = None;
    room.host.app.builder.name = "Glass Bells".into();
    library::save_builder(&mut room.host.app).expect("the other deck is kept");
    let other = room.host.app.builder.deck_id.clone().expect("its id");
    assert_ne!(mine, other);
    let before = heard.lock().expect("held").len();
    gate.0.store(true, Ordering::SeqCst);
    let read = |room: &Room, path: &str| {
        room.root.read(path).map(|b| String::from_utf8_lossy(&b).into_owned()).unwrap_or_default()
    };
    room.until("it is cued on, or over", |room| {
        let told = heard.lock().expect("held")[before..].iter().any(|body| body.contains("This swarm's deck"));
        let over = room.runs.crews().budgeted(&talk).is_none();
        (told || preset == FREE_HAND && over).then_some(())
    });
    hands::stops_on(&mut room.host.app, &talk);
    room.runs.crews().stop(&talk);
    room.runs.crews().settle();
    assert!(read(&room, &format!("ai/playbooks/{mine}.json")).contains("Hold the first back"));
    assert!(read(&room, &format!("ai/decks/{mine}.md")).contains("lanterns hang in threes"));
    assert_eq!(read(&room, &format!("ai/playbooks/{other}.json")), "");
    assert_eq!(read(&room, &format!("ai/decks/{other}.md")), "");
    let bodies = heard.lock().expect("held")[before..].join("\n");
    assert!(bodies.contains("Your role: scout"), "its agent was asked");
    assert!(preset == FREE_HAND || bodies.contains("This swarm's deck"));
    assert!(!bodies.contains("Glass Bells"), "nothing of the other deck is told to them");
    assert!(book(&room, &other).is_none());
}

/// The person says yes to what was asked of the swarm's own deck. Another was opened meanwhile, and nothing is done to that one (B1890): on the
/// card, and where the swarm goes on beside the panel, in its own conversation.
#[test]
fn a_yes_is_to_the_deck_it_was_asked_about() {
    for (tool, input) in [
        ("rename_deck", r#"{"name":"Stolen Name"}"#),
        ("set_groups", r#"{"groups":[{"name":"Bells","cards":["Example Knight"]}]}"#),
    ] {
        let heard = Arc::<Mutex<Vec<String>>>::default();
        let told = heard.clone();
        let (mut room, _) = Room::new(move |body| {
            if !body.contains("Learn the lanterns") {
                return Says::Words("Good evening.");
            }
            if body.contains("\"role\":\"tool\"") {
                told.lock().expect("held").push(body.to_string());
                return Says::Words("Done for now.");
            }
            Says::Calls(tool, input)
        });
        room.host.app.update_settings(|s| {
            s.ai.connections[0].window = Some(200_000);
            s.ai.tiers.write = "ask".into();
        });
        let mine = deck(&mut room);
        begins(&mut room, overnight(&mine));
        room.until("asked", |room| room.host.app.held::<AiState>()?.asked().is_some().then_some(()));
        room.host.app.builder.deck_id = None;
        room.host.app.builder.name = "Glass Bells".into();
        library::save_builder(&mut room.host.app).expect("the other deck is kept");
        room.press("ai:yes");
        room.until("it is told", |_| (!heard.lock().expect("held").is_empty()).then_some(()));
        let said = heard.lock().expect("held")[0].clone();
        let why = "Not done: the person was asked about \u{201c}Paper Lanterns\u{201d}, and \u{201c}Glass Bells\u{201d} is open now.";
        assert!(said.contains(why), "{tool}: {said}");
        let app = &room.host.app;
        assert!(app.builder.named() == "Glass Bells" && app.builder.groups.groups.groups.is_empty(), "{tool}");
        hands::stops(&mut room.host.app);
    }
}

/// The tools that can only work on the deck that is open change and measure nothing of the person's for a swarm on another, and say so. Where
/// its own is the open one they work, and a change to compare is not taken for the deck itself.
#[test]
fn a_swarm_on_another_deck_leaves_the_open_one_alone() {
    for (aside, other) in [(true, true), (true, false), (false, false)] {
        leaves_the_open_one_alone(aside, other);
    }
}

fn leaves_the_open_one_alone(aside: bool, other: bool) {
    const CALLS: [(&str, &str); 15] = [
        ("set_groups", r#"{"groups":[{"name":"Bells","cards":["Example Knight"]}]}"#),
        ("similar_cards", r#"{"group":"Nobody's"}"#),
        ("rename_deck", r#"{"name":"Stolen Name"}"#),
        ("deck_compare", r#"{"changes":[{"op":"cut","card":"Nobody"}]}"#),
        ("match_request", "{}"),
        ("context_status", "{}"),
        ("similar_cards", r#"{"card":"Nobody"}"#),
        ("train_tune", "{}"),
        ("mapper_map", r#"{"deck_id":"Open"}"#),
        ("run_instrument", r#"{"name":"composition"}"#),
        ("world_new", r#"{"title":"Odds","scope":"open"}"#),
        ("world_run", r#"{"code":"print('open: ' + ygo.deck().name)"}"#),
        ("shootout_rubric", r#"{"action":"read"}"#),
        ("shootout_whatif", r#"{"from":"Nobody"}"#),
        ("present_edit", r#"{"ops":[{"action":"create"}]}"#),
    ];
    let gate = Gate::default();
    let opens = gate.clone();
    let (mut room, _) = Room::new(move |body| {
        if !body.contains("Learn the lanterns") {
            return Says::Words("Good evening.");
        }
        let done = body.matches("\"role\":\"tool\"").count();
        if done == 0 {
            opens.waits();
        }
        CALLS.get(done).map_or(Says::Words("Done for now."), |(name, input)| Says::Calls(name, input))
    });
    room.host.app.update_settings(|s| s.ai.connections[0].window = Some(200_000));
    let mine = deck(&mut room);
    room.root.create_dir("ai/guides").expect("made");
    room.root.write(&format!("ai/guides/{mine}.md"), b"# Guide\n- Lanterns first.\n").expect("its guide");
    let talk = begins(&mut room, run_profile::preset(FREE_HAND, "allow", None, None));
    room.until("it works", |room| room.host.app.held::<AiState>()?.running().then_some(()));
    if aside {
        hands::new_chat(&mut room.host.app);
    }
    if other {
        room.host.app.builder.deck_id = None;
        room.host.app.builder.name = "Glass Bells".into();
        library::save_builder(&mut room.host.app).expect("the other deck is kept");
        room.host.app.go(PageId::Shootout, None);
        room.ticks(100);
    }
    gate.0.store(true, Ordering::SeqCst);
    room.until("over", |room| room.runs.crews().budgeted(&talk).is_none().then_some(()));
    let text = room.root.read(&format!("ai/sessions/{talk}.json")).expect("the talk");
    let kept: AiSession = neue_core::kotlinx::decode(&String::from_utf8_lossy(&text), &SESSION_JSON).expect("read");
    let said: Vec<String> = kept.turns.iter().flat_map(|t| t.tool_results()).map(|r| r.content.clone()).collect();
    assert_eq!(said.len(), CALLS.len(), "{said:?}");
    let refused = said.iter().map(|said| said.contains("is another than this swarm's, \u{201c}Paper Lanterns\u{201d}"));
    let alone = [true, true, true, true, false, false, false, true, true, false, false, false, true, true, false]
        .map(|alone| alone && other);
    assert_eq!(refused.collect::<Vec<_>>(), alone, "{said:?}");
    assert!(said[4].contains("Give a change"), "its own deck is no other to compare with: {}", said[4]);
    let guide = if aside { "The guide to Paper Lanterns (guide): 1" } else { "The guide to Stolen Name (guide): 1" };
    assert!(said[5].contains(guide) && !said[5].contains("Glass Bells"), "{}", said[5]);
    // What the app's own studies and its scripts take for the open deck is its own, and so is the world it makes for it.
    let name = if other { "Paper Lanterns" } else { "Stolen Name" };
    assert!(said[9].contains(name) && !said[9].contains("Glass Bells"), "{}", said[9]);
    assert!(said[11].contains(&format!("open: {name}")), "{}", said[11]);
    let made = room.host.app.held::<Worlds>().and_then(|w| w.open.clone()).expect("a world");
    assert_eq!(made.scope, Some(format!("deck:{mine}")));
    let shown = room.host.app.held::<Presentations>().and_then(|p| p.open()?.deck.clone()).expect("a presentation");
    assert_eq!(shown.deck_id.as_deref(), Some(&*mine), "{}", said[14]);
    if other {
        let app = &room.host.app;
        assert!(app.builder.named() == "Glass Bells" && app.builder.groups.groups.groups.is_empty());
    }
}

/// What a swarm makes does not take the place of what the person has open: a deck of its own stands among the others, and matches it asks for wait in
/// its own deck's tray. No page of theirs is turned (LATER 99).
#[test]
fn what_a_swarm_makes_lies_beside_what_the_person_has_open() {
    const CALLS: [(&str, &str); 4] = [
        ("new_deck", r#"{"name":"Lantern Variant","main":["3 Paper Lantern 1"]}"#),
        ("import_deck", r#"{"name":"Lantern Copy","text":"2 Paper Lantern 1"}"#),
        ("match_request", r#"{"cut":900000001,"add":900000002,"copies":2}"#),
        ("match_request", r#"{"deck_id":"ITSELF"}"#),
    ];
    for other in [true, false] {
        let gate = Gate::default();
        let (opens, own) = (gate.clone(), Arc::new(Mutex::new(String::new())));
        let named = own.clone();
        let (mut room, _) = Room::new(move |body| {
            if !body.contains("Learn the lanterns") {
                return Says::Words("Good evening.");
            }
            let done = body.matches("\"role\":\"tool\"").count();
            if done == 0 {
                opens.waits();
            }
            let own = named.lock().expect("held").clone();
            CALLS.get(done).map_or(Says::Words("Done for now."), |(name, input)| {
                Says::Calls(name, String::leak(input.replace("ITSELF", &own)))
            })
        });
        room.host.app.update_settings(|s| s.ai.connections[0].window = Some(200_000));
        let mine = deck(&mut room);
        own.lock().expect("held").clone_from(&mine);
        let talk = begins(&mut room, run_profile::preset(FREE_HAND, "allow", None, None));
        room.until("it works", |room| room.host.app.held::<AiState>()?.running().then_some(()));
        hands::new_chat(&mut room.host.app);
        if other {
            room.host.app.builder.deck_id = None;
            room.host.app.builder.name = "Glass Bells".into();
            library::save_builder(&mut room.host.app).expect("the other deck is kept");
        }
        let open = room.host.app.builder.deck_id.clone();
        room.host.app.go(PageId::Shootout, None);
        room.ticks(100);
        gate.0.store(true, Ordering::SeqCst);
        room.until("over", |room| room.runs.crews().budgeted(&talk).is_none().then_some(()));
        let text = room.root.read(&format!("ai/sessions/{talk}.json")).expect("the talk");
        let kept: AiSession = neue_core::kotlinx::decode(&String::from_utf8_lossy(&text), &SESSION_JSON).expect("read");
        let said: Vec<String> = kept.turns.iter().flat_map(|t| t.tool_results()).map(|r| r.content.clone()).collect();
        assert_eq!(said.len(), CALLS.len(), "{said:?}");
        let app = &room.host.app;
        assert_eq!((app.page(), &app.builder.deck_id), (PageId::Shootout, &open), "{other}: {said:?}");
        let library: Vec<String> = decks::all(app.library.as_deref().expect("a library"))
            .expect("read")
            .into_iter()
            .map(|d| d.entry.name)
            .collect();
        for (n, name) in ["Lantern Variant", "Lantern Copy"].iter().enumerate() {
            assert!(library.iter().any(|had| had == name), "{library:?} {said:?}");
            assert!(said[n].contains("Name it, with its id, in your report."), "{}", said[n]);
        }
        assert!(said[2].contains("The person is asked, and no page of theirs was turned. Held as q-"), "{}", said[2]);
        assert!(said[3].contains("That is the deck you are at work on"), "{}", said[3]);
        let tray = room.root.read(&format!("ai/{}", tray::path(&mine))).expect("its own deck's tray");
        let tray = tray::read(&String::from_utf8_lossy(&tray)).expect("read");
        let waits = tray.open();
        assert_eq!(waits.len(), 1);
        assert!(
            waits[0].claim.starts_with("Compare \u{201c}Paper Lanterns\u{201d} with itself after a change: out 2 ")
        );
        assert_eq!(waits[0].by.run, talk);
    }
}

/// The note of a swarm beside the panel, whose deck stands in a web: it is its own deck's by name, and its own deck's rules are asked.
#[test]
fn a_swarms_note_in_a_web_is_of_its_own_deck() {
    let named = note_of_a_swarm_in_a_web(false);
    assert!(named.contains("[Paper Lanterns] Lanterns hang in threes."), "its own name stands before it: {named}");
    let ruled = note_of_a_swarm_in_a_web(true);
    assert!(!ruled.contains("hang in threes"), "its own deck's rule was not asked: {ruled}");
}

/// What stands in the web's notes once the swarm wrote one, with another deck open.
fn note_of_a_swarm_in_a_web(ruled: bool) -> String {
    use neue_core::ai::lint::{claim, rule, standing};
    use neue_pages::webs::Webs;
    let gate = Gate::default();
    let opens = gate.clone();
    let mut room = Room::new(move |body| {
        if !body.contains("Learn the lanterns") || body.contains("Your role: scout") {
            return Says::Words("Good evening.");
        }
        if body.contains("\"role\":\"tool\"") {
            return Says::Words("Done for now.");
        }
        opens.waits();
        Says::Calls("memory", r#"{"action":"add","scope":"deck","text":"Lanterns hang in threes."}"#)
    })
    .0;
    room.host.app.update_settings(|s| s.ai.connections[0].window = Some(200_000));
    let mine = deck(&mut room);
    let app = &mut room.host.app;
    let hall = app.with(|webs: &mut Webs, app| webs.create(app, "Hall"));
    let mine = app.with(|webs: &mut Webs, app| webs.add_from_library(app, &hall, &mine)).expect("in it");
    assert!(library::load(app, &mine));
    let says = rule::Says { form: rule::WORDS.into(), words: "hang in threes".into(), ..Default::default() };
    let wrong = claim::of_words(vec!["Lanterns hang in threes.".into()], Vec::new());
    let wrong = rule::Mistake { claim: wrong, place: "memory:deck".into(), why: "They do not.".into(), when: 100 };
    let (mut all, cards) = (rule::Rules::default(), app.builder.cards.clone());
    standing::make(&mut all, says, rule::PERSON, wrong, &neue_core::ai::lint::standing::Held::default(), &cards)
        .expect("a rule");
    room.root.create_dir("ai/rules").expect("made");
    let text = rule::write(&all).expect("text");
    if ruled {
        room.root.write(&format!("ai/{}", rule::path(&mine)), text.as_bytes()).expect("kept");
    }
    let talk = begins(&mut room, run_profile::preset(FREE_HAND, "ask", None, None));
    room.until("it works", |room| room.host.app.held::<AiState>()?.running().then_some(()));
    hands::new_chat(&mut room.host.app);
    room.host.app.builder.deck_id = None;
    room.host.app.builder.name = "Glass Bells".into();
    library::save_builder(&mut room.host.app).expect("the other deck is kept");
    gate.0.store(true, Ordering::SeqCst);
    room.until("over", |room| room.runs.crews().budgeted(&talk).is_none().then_some(()));
    let notes = room.root.read(&format!("ai/webs/{hall}.md")).unwrap_or_default();
    String::from_utf8_lossy(&notes).into_owned()
}

/// Work that comes before its measure counts for nothing, and words of work that read outside the app are marked so; those of a conversation that came
/// from another device too, for nobody here knows what was read in it.
#[test]
fn a_measure_said_after_the_work_measures_none_of_it() {
    for came in [false, true] {
        measured_after_the_work(came);
    }
}

fn measured_after_the_work(came: bool) {
    let (on, gate) = (Arc::<Mutex<String>>::default(), Gate::default());
    let (its, opens) = (on.clone(), gate.clone());
    let mut room = room(move |_, last| {
        let deck = its.lock().expect("held").clone();
        if last.contains("\"role\":\"tool\"") || last.contains("Go another way") {
            return Says::Words("Proven, as I said.");
        }
        opens.waits();
        let Says::Calls(tool, plan) = sided(&deck, "Lamps") else { unreachable!() };
        let says = leaked(format!(
            r#"{{"action":"suggest","deck_id":"{deck}","why":"A page said so.","next":"More of it","proves":[{{"kind":"siding","count":1}}]}}"#
        ));
        Says::Both([(tool, plan), ("goal", says)])
    });
    let id = deck(&mut room);
    on.lock().expect("held").clone_from(&id);
    let talk = begins(&mut room, overnight(&id));
    let read = ["web_fetch https://lanterns.example.com/".to_string()];
    let outside = room.runs.crews().reviews().outside();
    if came { outside.arrived(&talk) } else { outside.taint(&talk, crew_log::ROOT, &read) }.expect("kept");
    gate.0.store(true, Ordering::SeqCst);
    let goal = room.until("a piece of work is judged", |room| {
        let goal = book(room, &id)?.goals.get(&format!("night:{talk}"))?.clone();
        (goal.tried.len() == 1).then_some(goal)
    });
    assert_eq!((goal.state.as_str(), judge::progress(&goal), goal.measure_by.as_str()), (OPEN, (0, 1), AI));
    assert_eq!(goal.outside, ["next", "why"], "{goal:?}");
    assert!(goal.tried.values().all(|piece| piece.outside));
}

/// What the policy says of a write under way is what this device keeps of it: there from before the tool runs, and gone with its end, however that comes.
#[test]
fn a_write_under_way_is_kept_on_this_device_until_it_ends() {
    let mut room = room(|_, _| Says::Words("All of it is done."));
    let id = deck(&mut room);
    let mut policy = Policy::new(room.runs.clone());
    let (by, path) = (Wrote::Root("s"), format!("guides/{id}.md"));
    let under_way = |room: &Room| room.root.read("ai/crews/writing/s.root.json").is_ok();
    let needs = [format!("guide:{id}")];
    for ends in ["nothing", "cut off"] {
        let before = policy.snapshot(&room.host.app, "memory", &needs).expect("read");
        policy.begins_write(by, "memory", &before).expect("begun");
        assert!(under_way(&room), "{ends}");
        if ends == "nothing" {
            policy.failed(by);
        } else {
            room.root.create_dir("ai/guides").expect("a folder");
            room.root.write(&format!("ai/{path}"), b"- Ai's own.\n").expect("written");
            policy.cut_off(by);
        }
        assert!(!under_way(&room), "{ends}");
    }
    let reviews = room.runs.crews().reviews().of("s");
    assert_eq!(reviews.iter().map(|w| w.path.as_str()).collect::<Vec<_>>(), [path.as_str()]);
}

/// The app ended by force in that very moment, after a tool wrote and before its review has it: opened again, it is there to be kept or undone, resting
/// on what was read outside, and an Undo takes it back.
#[test]
fn a_write_the_app_is_ended_in_can_be_undone_when_it_opens_again() {
    let mut room = room(|_, _| Says::Words("All of it is done."));
    let id = deck(&mut room);
    let mut policy = Policy::new(room.runs.clone());
    let (by, guide) = (Wrote::Root("s"), format!("ai/guides/{id}.md"));
    room.root.create_dir("ai/guides").expect("a folder");
    room.root.write(&guide, b"- The person's own.\n").expect("written");
    let read = ["web_fetch https://lanterns.example.com/".to_string()];
    room.runs.crews().reviews().outside().taint("s", crew_log::ROOT, &read).expect("kept");
    let before = policy.snapshot(&room.host.app, "memory", &[format!("guide:{id}")]).expect("read");
    policy.begins_write(by, "memory", &before).expect("begun");
    room.root.write(&guide, b"- The person's own.\n- From the page.\n").expect("written");
    let again = room.cut();
    drop(room);
    let crews = again.runs.crews();
    let all = crews.reviews().of("s");
    let [one] = &all[..] else { panic!("{all:?}") };
    assert!(one.pending() && one.outside == read && one.task == crew_log::ROOT, "{one:?}");
    again.runs.undo("s", one.n).expect("undone");
    assert_eq!(again.root.read(&guide).expect("read"), b"- The person's own.\n");
}

/// The parts the person ticked are asked after, though the goals are over.
#[test]
fn a_part_that_is_open_is_asked_after_when_the_goals_are_over() {
    let mut room = room(|_, _| Says::Words("All of it is done."));
    let id = deck(&mut room);
    let profile = RunProfile { parts: vec!["Lanterns".into()], ..overnight(&id) };
    let talk = begins(&mut room, profile);
    let why = why_over(&mut room, &talk);
    assert!(why.starts_with("Nothing worthwhile is left"), "{why}");
    let turns = room.runs.window().talks.stored(&talk).expect("it").turns;
    let asked = turns.iter().filter(|t| t.text().contains("still open: Lanterns")).count();
    assert!(asked >= 2, "{asked}");
    assert!(book(&room, &id).expect("kept").nothing_left.is_some());
}

/// What went wrong and what the person stopped are over before any goal is asked about, however much is open.
#[test]
fn an_error_and_a_stop_end_a_night_at_once() {
    for (how, why) in [
        (Answered { failed: true, ..Answered::default() }, crew_carry_on::FAILED),
        (Answered { failed: true, error: Some(crew_carry_on::EMPTY), ..Answered::default() }, crew_carry_on::EMPTY),
        (Answered { stopped: true, ..Answered::default() }, crew_carry_on::STOPPED),
    ] {
        let mut room = room(|_, _| {
            thread::sleep(std::time::Duration::from_secs(20));
            Says::Words("Late.")
        });
        let id = deck(&mut room);
        let talk = begins(&mut room, overnight(&id));
        let crews = room.runs.crews().clone();
        assert!(crews.works_on_goals(&talk));
        crews.root_answered(&room.runs.window().talks.stored(&talk).expect("it"), how);
        assert!(crews.budgeted(&talk).is_none(), "{why}");
        crews.settle();
        assert_eq!(crews.shown(&talk).expect("a crew").over_why.as_deref(), Some(why));
        let goal = book(&room, &id).expect("kept").goals[&format!("night:{talk}")].clone();
        assert_eq!((goal.state.as_str(), goal.tried.len()), (OPEN, 0));
    }
}

/// A night that may only read is over once what it reads is nothing new, though it ticks its plan at every answer.
#[test]
fn a_night_of_reading_goes_on_while_what_it_reads_is_new() {
    let looks = AtomicUsize::new(0);
    let mut room = room(move |_, last| {
        if last.contains("\"role\":\"tool\"") {
            return Says::Words("Read, and all of it is new.");
        }
        // Four cards, one at each piece of work, and then the first of them for ever.
        let n = looks.fetch_add(1, Ordering::SeqCst);
        let name = &cards()[if n < 4 { n } else { 0 }].name;
        let card = leaked(format!(r#"{{"cards":["{name}"]}}"#));
        Says::Both([("card_info", card), ("todo_write", r#"{"items":["[x] Read"]}"#)])
    });
    let id = deck(&mut room);
    let mut reads = overnight(&id);
    reads.tiers.write = "off".into();
    let talk = begins(&mut room, reads);
    assert_eq!(why_over(&mut room, &talk), crew_carry_on::DONE);
    let turns = room.runs.window().talks.stored(&talk).expect("it").turns;
    let cues = turns.iter().filter(|t| t.by == crew_carry_on::BY).collect::<Vec<_>>();
    assert_eq!(cues.len(), 4, "one after each new card: {cues:#?}");
    assert!(cues.iter().all(|t| t.text().contains("what you read last was new")));
    assert_eq!(book(&room, &id), None, "it may write nothing, and works on no goals");
}

/// Claude at the desk, as a test hears what it is told.
#[derive(Default)]
struct Hears(Mutex<Vec<(String, String)>>);

impl AtDesk for Hears {
    fn view(&self) -> View {
        View::default()
    }
    fn address(&self, _: i32) -> String {
        String::new()
    }
    fn command(&self, _: i32, _: &str) -> String {
        String::new()
    }
    fn token(&self) -> Option<String> {
        None
    }
    fn regenerate(&self) -> Result<(), String> {
        Ok(())
    }
    fn dismiss(&self, _: &str) {}
    fn keeps_running(&self) -> bool {
        false
    }
    fn tunnels(&self) -> bool {
        false
    }
    fn test(&self) {}
    fn tells(&self, kind: &'static str, told: Vec<Told>) {
        self.0.lock().expect("held").extend(told.into_iter().map(|t| (kind.to_string(), t.words)));
    }
}

/// A goal Claude set from its seat (improvement 130) is worked on by the night here, and by none where it only came by a sync; Claude hears of
/// each that is over, and what the night proved is what moved between the two.
#[test]
fn a_goal_claude_set_is_worked_on_here_and_claude_hears_how_it_ended() {
    let on: Arc<Mutex<String>> = Arc::default();
    let its = on.clone();
    let mut room = room(move |_, last| {
        let deck = its.lock().expect("held").clone();
        match () {
            () if last.contains("\"role\":\"tool\"") => Says::Words("Done."),
            () if last.contains("Side against Bells") => sided(&deck, "Bells"),
            () => Says::Words("I looked at it."),
        }
    });
    let id = deck(&mut room);
    on.lock().expect("held").clone_from(&id);
    let claude = Arc::new(Hears::default());
    operator::stands(&mut room.host.app, claude.clone());
    let set = |room: &mut Room, name: &str, words: &str| {
        let proves = Some(vec![Wanted { kind: PLAN.into(), of: String::new(), count: 1 }]);
        let says = Said { words: Some(words.into()), why: None, proves };
        goals::changed_at_the_desk(&mut room.host.app, &id, |book, parts, _| {
            goal_seat::set(book, name, &says, parts, 1_000)
        })
        .expect("set")
    };
    let theirs = set(&mut room, "elsewhere", "Side against Lamps");
    // As if it had come from another device: the book says it, and nothing here does.
    room.root.write("ai/run/goals.json", b"{}").expect("written");
    set(&mut room, "here", "Side against Bells");
    let talk = begins(&mut room, overnight(&id));
    why_over(&mut room, &talk);
    let book = book(&room, &id).expect("the deck's goals");
    assert_eq!((book.goals["here"].state.as_str(), book.goals["here"].tried.len()), (DONE, 1));
    assert_eq!(book.goals["elsewhere"], theirs.goals["elsewhere"], "nobody worked on it here");
    let told = claude.0.lock().expect("held").clone();
    assert!(told.iter().all(|(kind, _)| kind == "goal"), "{told:?}");
    let of = |words: &str| told.iter().filter(|(_, said)| said.contains(words)).count();
    assert_eq!(
        (of("is reached: \u{201c}Side against Bells\u{201d} (here, set by you)"), of("Lamps")),
        (1, 0),
        "{told:?}"
    );
    assert_eq!(
        (of("is dropped: \u{201c}Learn the lanterns\u{201d}"), of("found nothing left to do")),
        (1, 1),
        "{told:?}"
    );
    let proved = book.goals.values().flat_map(|g| g.tried.values()).map(|p| p.found.len()).sum::<usize>();
    let crews = room.runs.crews();
    let moved = usize::try_from(crews.moved(&talk) - crews.kept_work(&talk)).expect("more");
    assert!(proved >= 1 && moved == proved, "{moved} of {proved}");
}
