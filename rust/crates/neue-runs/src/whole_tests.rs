//! The app ended by force in the middle of each thing Ai does with the person, and opened again: nothing of theirs is lost, nothing
//! is asked of a model that nobody asked for, and nothing stands still.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use neue_core::ai::chat::{AiSession, ChatTurn, MODE_SEMINAR, Usage};
use neue_core::ai::compaction::SUMMARY_ASK;
use neue_core::ai::crew::crew_carry_on::{self, BY, SPENT};
use neue_core::ai::crew::crew_fold::TaskState;
use neue_core::ai::crew::run_profile::{self, RunBudget, RunProfile};
use neue_core::ai::operator_words;
use neue_core::board::board_card::DuelPhase;
use neue_core::duel::action::DuelAction;
use neue_core::kotlinx;
use neue_core::model::deck::{Deck, DeckEntry};
use neue_core::search::card_index::CardIndex;
use neue_net::live::Stop;
use neue_pages::ai::crews::Engine as _;
use neue_pages::ai::{AiState, hands};
use neue_pages::desk::Input;
use neue_pages::library;
use neue_pages::pages::duel::duels::Duels;
use neue_pages::shell::PageId;
use neue_profile::DataRoot;
use neue_store::decks::{self, StoredDeck};

use crate::crews::tests::{Room, Says, form};
use crate::table_tests::{cards, table};
use crate::tools_tests::heard;

/// How often a model was asked.
fn count(asked: &Mutex<Vec<String>>) -> usize {
    asked.lock().expect("held").len()
}

/// A door the model waits behind until it is opened.
pub fn door() -> (Arc<AtomicBool>, impl Fn() + Send + Sync + 'static) {
    let open = Arc::new(AtomicBool::new(false));
    let seen = open.clone();
    (open, move || {
        for _ in 0..36_000 {
            if seen.load(Ordering::SeqCst) {
                return;
            }
            thread::sleep(Duration::from_millis(5));
        }
    })
}

fn ticks(room: &mut Room, ms: u64) {
    for _ in 0..ms / 5 {
        room.host.dispatch(Input::Tick);
        thread::sleep(Duration::from_millis(5));
    }
}

/// The app ended by force, once the disk has what the screen says of the conversation: each save has a thread of its own to wait for.
fn ends(room: &mut Room) -> Room {
    room.until("its conversation kept", |room| {
        let shown = room.talk()?;
        let text = String::from_utf8(room.root.read(&format!("ai/sessions/{}.json", shown.id)).ok()?).ok()?;
        (kotlinx::constant::<AiSession>(&text).turns.len() >= shown.turns.len()).then_some(())
    });
    room.cut()
}

/// The one conversation kept, opened by the person.
fn opens_the_one(room: &mut Room) {
    let kept = room.root.files("ai/sessions").expect("its folder");
    let [file] = &kept[..] else { panic!("{kept:?}") };
    let id = file.rsplit('/').next().expect("a name").trim_end_matches(".json").to_string();
    hands::open_kept(&mut room.host.app, &id);
}

/// Ended while a question of Ai's stood in the chat: what the person says next is answered, each word there once.
#[test]
fn a_question_that_waited_is_gone_on_from() {
    let (mut room, asked) = Room::new(|body| match heard(body) {
        0 if !body.contains("Paper it is") && !body.contains("Paper, please") => {
            Says::Calls("ask_user", r#"{"question":"Which lantern?","options":["Paper","Glass"]}"#)
        }
        _ => Says::Words("Paper it is."),
    });
    room.says("Pick one for me.");
    room.until("it asks", |room| {
        let turns = room.talk()?.turns.len();
        (turns == 2 && room.host.app.held::<AiState>()?.running()).then_some(())
    });
    ticks(&mut room, 400);
    let mut after = ends(&mut room);
    opens_the_one(&mut after);
    ticks(&mut after, 200);
    assert_eq!(count(&asked), 1, "nobody is asked for having opened it");
    after.says("Paper, please");
    let talk = after.answered();
    let said: Vec<String> = talk.turns.iter().flat_map(ChatTurn::person_words).collect();
    assert_eq!(said, ["Pick one for me.", "Paper, please"]);
    assert_eq!(talk.turns.last().map(ChatTurn::text).as_deref(), Some("Paper it is."));
}

/// Ended before a word of the answer: one press asks the question again, as it was written and once (LATER 36).
#[test]
fn a_question_nobody_answered_is_asked_again_by_one_press() {
    let (open, waits) = door();
    let asks = Arc::new(AtomicUsize::new(0));
    let (own, count) = (asks.clone(), || asks.load(Ordering::SeqCst));
    let (mut room, _) = Room::new(move |_| {
        own.fetch_add(1, Ordering::SeqCst);
        waits();
        Says::Words("Paper it is.")
    });
    room.says("Pick one for me.");
    room.until("it is asked", |_| (count() == 1).then_some(()));
    let mut after = ends(&mut room);
    open.store(true, Ordering::SeqCst);
    opens_the_one(&mut after);
    ticks(&mut after, 200);
    assert_eq!(count(), 1, "nobody is asked for having opened it");
    after.press("ai:ask-again");
    let talk = after.answered();
    assert_eq!(count(), 2);
    let said: Vec<String> = talk.turns.iter().flat_map(ChatTurn::person_words).collect();
    assert_eq!((said, talk.turns.len()), (vec!["Pick one for me.".to_string()], 2));
}

const SEMINAR: &str = "s1800000000000";

/// A deck of made-up cards, open in the builder, and a seminar of it that was written out.
fn taught(room: &mut Room) {
    let app = &mut room.host.app;
    app.builder.renew_pool(CardIndex::build(cards()));
    let deck = Deck { main: cards().iter().take(4).map(|card| card.id).collect(), ..Deck::default() };
    let (id, name) = ("lanterns".to_string(), "Lanterns".to_string());
    let entry = DeckEntry { id, name, deck, created_at: 1, updated_at: 1, notes: String::new() };
    decks::put(app.library.as_deref().expect("a library"), &StoredDeck { entry, extended: None }).expect("kept");
    assert!(library::load(app, "lanterns"));
    let said = r#"{"from":1000,"to":4000,"text":"Three lanterns, because two burn out."}"#;
    let text = format!(
        r#"{{"id":"{SEMINAR}","deck":"lanterns","deckName":"Lanterns","durationMs":60000,"speech":[{said}],"transcription":{{"state":"done","upToMs":60000}}}}"#
    );
    if room.root.is_none(&format!("ai/seminars/lanterns/{SEMINAR}.json")) {
        room.root.create_dir("ai/seminars/lanterns").expect("made");
        room.root.write(&format!("ai/seminars/lanterns/{SEMINAR}.json"), text.as_bytes()).expect("kept");
    }
}

/// Ended at each request of a lesson from a seminar: what it learned is in the guide once, and no more is asked again than the step
/// that was under way.
#[test]
fn a_lesson_from_a_seminar_is_gone_on_from_wherever_the_app_was_ended() {
    const STEPS: usize = 5;
    for ends_at in 1..=STEPS {
        // The one that was ended hears no more of its model.
        let (_shut, waits) = door();
        let count = Arc::new(AtomicUsize::new(0));
        let own = count.clone();
        let (mut room, _) = Room::new(move |body| {
            // The made-up model has little room, and is asked to shorten what was said before the person's next word.
            if body.contains(SUMMARY_ASK.lines().next().expect("words")) {
                return Says::Words("A lesson from a seminar.");
            }
            if own.fetch_add(1, Ordering::SeqCst) + 1 == ends_at {
                waits();
            }
            match heard(body) {
                0 => Says::Calls("seminar_read", r#"{"id":"s1800000000000"}"#),
                1 => Says::Calls(
                    "memory",
                    r#"{"action":"add","scope":"guide","text":"Three lanterns: two burn out (per seminar:s1800000000000@00:01)."}"#,
                ),
                2 => Says::Calls("seminar_read", r#"{"id":"s1800000000000","from":"0:30"}"#),
                3 => Says::Calls(
                    "memory",
                    r#"{"action":"add","scope":"guide","text":"Hang the third one last (per seminar:s1800000000000@00:30)."}"#,
                ),
                _ => Says::Words("That is what you taught me."),
            }
        });
        taught(&mut room);
        hands::teach(&mut room.host.app, Some(MODE_SEMINAR));
        room.press("ai:tune:start");
        room.until("the step", |_| (count.load(Ordering::SeqCst) == ends_at).then_some(()));
        ticks(&mut room, 100);
        let mut after = ends(&mut room);
        taught(&mut after);
        // What it had written by then is put before the person first.
        if ends_at > 2 {
            after.press("ai:review:keep");
        }
        opens_the_one(&mut after);
        ticks(&mut after, 100);
        after.says("Go on, please.");
        after.answered();
        let guide = String::from_utf8(after.root.read("ai/guides/lanterns.md").expect("the guide")).expect("text");
        for line in ["Three lanterns: two", "Hang the third one"] {
            assert_eq!(guide.matches(line).count(), 1, "ended at {ends_at}: {guide}");
        }
        assert!(count.load(Ordering::SeqCst) <= STEPS + 1, "ended at {ends_at}");
    }
}

/// Before the lesson's second tool, as the model thinks, a line of another device's comes into the guide, as a sync puts it there.
fn meanwhile(root: &Mutex<Option<DataRoot>>, heard: usize) -> usize {
    if heard == 1 {
        let root = root.lock().expect("held").clone().expect("a folder");
        let guide = String::from_utf8(root.read("ai/guides/lanterns.md").expect("the guide")).expect("text");
        root.write("ai/guides/lanterns.md", format!("{guide}- From the other desk\n").as_bytes()).expect("kept");
    }
    heard
}

/// A lesson open as the app ended: what it wrote is put before the person by the next app, until they have answered,
/// and its Undo takes back that and no more.
#[test]
fn what_a_lesson_wrote_before_the_app_ended_is_reviewed_by_the_next() {
    let guide = |room: &Room| {
        let read = room.root.read("ai/guides/lanterns.md").expect("the guide");
        String::from_utf8(read).expect("text")
    };
    let played = |room: &Room| {
        let read = room.root.read("ai/playbooks/lanterns.json").expect("the playbook");
        String::from_utf8(read).expect("text").contains("Hang the third one last")
    };
    for (chosen, stays, changes) in
        [("ai:review:keep", true, false), ("ai:review:undo-all", false, false), ("ai:review:undo-all", false, true)]
    {
        let (_shut, waits) = door();
        let here: Arc<Mutex<Option<DataRoot>>> = Arc::default();
        let its = here.clone();
        let (mut room, asked) = Room::new(move |body| match meanwhile(&its, heard(body)) {
            0 => Says::Calls(
                "memory",
                r#"{"action":"add","scope":"guide","text":"Three lanterns: two burn out (per seminar:s1800000000000@00:01)."}"#,
            ),
            1 => Says::Calls(
                "memory",
                r#"{"action":"add","scope":"guide","text":"Never hang four (per seminar:s1800000000000@00:20)."}"#,
            ),
            2 => Says::Calls(
                "playbook_write",
                r#"{"op":"add","entries":[{"kind":"principle","title":"Hang the third one last","body":"It burns the longest.","sources":[{"ref":"seminar:s1800000000000@00:30"}]}]}"#,
            ),
            _ => {
                waits();
                Says::Words("That is what you taught me.")
            }
        });
        *here.lock().expect("held") = Some(room.root.clone());
        taught(&mut room);
        room.root.create_dir("ai/guides").expect("made");
        room.root.write("ai/guides/lanterns.md", b"# Guide\n\n- Plan: Light the red lamp first\n").expect("kept");
        hands::teach(&mut room.host.app, Some(MODE_SEMINAR));
        room.press("ai:tune:start");
        room.until("both written", |_| (count(&asked) == 3).then_some(()));
        ticks(&mut room, 200);
        assert!(guide(&room).contains("Three lanterns") && played(&room));
        room.host.app.update_settings(|s| s.ai.enabled = false);
        let mut after = ends(&mut room);
        taught(&mut after);
        // With Ai off nothing of Ai's is asked about, and nothing is let go of.
        let asks = |room: &mut Room| {
            room.host.lay_out().is_some_and(|drawn| drawn.placed.press_at("ai:review:keep").is_some())
        };
        ticks(&mut after, 100);
        assert!(!asks(&mut after) && !after.root.is_none("ai/run/lesson.json"));
        after.host.app.update_settings(|s| s.ai.enabled = true);
        if changes {
            // The person's own since, by whatever way: a line of the lesson's in their words, and one more.
            let theirs = guide(&after).replace("Never hang four (per", "Hang four in June (per") + "- Mine alone\n";
            after.root.write("ai/guides/lanterns.md", theirs.as_bytes()).expect("kept");
        }
        // Put away, by Esc or a press beside it, it is not answered: nothing is decided, and the next start asks again.
        let words = |room: &mut Room, n: usize| {
            let said: Vec<String> =
                room.host.lay_out().expect("drawn").placed.readings().into_iter().map(|r| r.value).collect();
            let said = said.join("\n");
            assert!(
                said.contains("From your seminar lesson of ") && said.contains(", which Neue was closed in."),
                "{said}"
            );
            let s = if n == 1 { "" } else { "s" };
            let more = if changes {
                "Keep them, or take them back. 1 more was changed since, and stays as it is."
            } else {
                "Keep them, or put its memory back as it was."
            };
            assert!(said.contains(&format!("{n} change{s} to its memory. {more}")), "{said}");
        };
        after.until("it is asked", |room| asks(room).then_some(()));
        words(&mut after, if changes { 2 } else { 3 });
        let was = guide(&after);
        after.click([2.0, 2.0, 4.0, 4.0]);
        ticks(&mut after, 50);
        assert!(!asks(&mut after) && guide(&after) == was && !after.root.is_none("ai/run/lesson.json"));
        let mut after = after.cut();
        taught(&mut after);
        after.until("it is asked again", |room| asks(room).then_some(()));
        if changes {
            // One taken back is no change that somebody made since.
            after.press("ai:review:undo:0:1:0");
            after.click([2.0, 2.0, 4.0, 4.0]);
            after = after.cut();
            taught(&mut after);
            after.until("the rest is asked", |room| asks(room).then_some(()));
            words(&mut after, 1);
        }
        after.press(chosen);
        ticks(&mut after, 50);
        let now = guide(&after);
        assert_eq!((now.contains("Never hang four"), now.contains("Hang four in June")), (stays, changes), "{now}");
        assert_eq!(now.contains("Mine alone"), changes, "{now}");
        assert!(now.contains("Light the red lamp first") && now.contains("From the other desk"), "{now}");
        assert_eq!((now.contains("Three lanterns"), played(&after)), (stays, stays), "{chosen}: {now}");
        // Answered, it is asked about no more.
        assert!(after.root.is_none("ai/run/lesson.json"));
        let mut again = after.cut();
        taught(&mut again);
        ticks(&mut again, 100);
        assert!(!asks(&mut again));
    }
}

/// A lesson that was over, its review still open as the app ended: what was not answered is asked again, and what was is not.
#[test]
fn a_review_that_stood_open_as_the_app_ended_is_asked_again() {
    let asks = |room: &mut Room| {
        let drawn = room.host.lay_out()?;
        drawn.placed.press_at("ai:review:keep")?;
        Some(drawn.placed.readings().into_iter().map(|r| r.value).collect::<Vec<_>>().join("\n"))
    };
    for esc in [false, true] {
        let (mut room, _) = Room::new(|body| match heard(body) {
            0 => Says::Calls("memory", r#"{"action":"add","scope":"guide","text":"Three lanterns: two burn out."}"#),
            1 => Says::Calls("memory", r#"{"action":"add","scope":"guide","text":"Never hang four."}"#),
            _ => Says::Words("That is what you taught me."),
        });
        taught(&mut room);
        // Else the app writes its own voice down as the first conversation begins.
        room.root.write("ai/SOUL.md", b"# Voice\n\n- Plain.\n").expect("kept");
        hands::teach(&mut room.host.app, Some(MODE_SEMINAR));
        room.press("ai:tune:start");
        room.answered();
        hands::new_chat(&mut room.host.app);
        let said = room.until("its review", asks);
        assert!(!said.contains("From your seminar lesson"), "it comes as it always did: {said}");
        if esc {
            // Put away as it comes, it is kept, as ever.
            room.click([2.0, 2.0, 4.0, 4.0]);
        } else {
            room.press("ai:review:undo:0:1:0");
        }
        ticks(&mut room, 50);
        let mut after = room.cut();
        taught(&mut after);
        if esc {
            ticks(&mut after, 100);
            assert!(asks(&mut after).is_none());
            continue;
        }
        let said = after.until("it is asked again", asks);
        let line = said.lines().find(|line| line.starts_with("From your seminar lesson of ")).expect("which it was");
        assert!(line.ends_with('.') && !line.contains("closed in"), "{line}");
        assert!(said.contains("1 change to its memory. Keep them, or put its memory back as it was."), "{said}");
        assert!(!said.contains("Three lanterns") && said.contains("Never hang four."), "{said}");
        after.press("ai:review:keep");
        let mut again = after.cut();
        taught(&mut again);
        ticks(&mut again, 100);
        assert!(asks(&mut again).is_none());
    }
}

/// Ended while an agent waited for the person's yes: nothing is asked of a model until they have it go on, and then it asks again.
#[test]
fn an_agent_that_waited_for_a_yes_goes_on_by_the_persons_press() {
    let (mut room, asked) = Room::new(|body| {
        if body.contains("Fetch the lanterns page") && !body.contains("agent_spawn") {
            return if heard(body) == 0 {
                Says::Calls("web_fetch", r#"{"url":"https://lanterns.example.com/three"}"#)
            } else {
                Says::Words("Three to a string.")
            };
        }
        match heard(body) {
            0 => Says::Calls("agent_spawn", r#"{"role":"scout","brief":"Fetch the lanterns page"}"#),
            1 => Says::Calls("agent_wait", r#"{"seconds":20}"#),
            _ => Says::Words("The scout found three."),
        }
    });
    room.host.app.update_settings(|s| s.ai.tiers.outward = "ask".into());
    let (runs, fields) = (room.runs.clone(), form("Count the lanterns"));
    let start = thread::Builder::new().name("a start".into()).spawn(move || runs.start(&fields)).expect("a thread");
    let row = room.until("its question", |room| room.runs.tray().into_iter().next());
    start.join().expect("ended").expect("begun");
    ticks(&mut room, 300);
    let before = count(&asked);
    let mut after = ends(&mut room);
    hands::open_kept(&mut after.host.app, &row.conversation);
    ticks(&mut after, 2_500);
    let task = |room: &Room| {
        let crew = room.runs.crews().shown(&row.conversation).expect("its crew");
        crew.tasks[0].clone()
    };
    let stopped = task(&after);
    assert_eq!((stopped.state, stopped.resumable), (TaskState::Stopped, true), "{stopped:?}");
    assert_eq!((count(&asked), after.runs.tray().len()), (before, 0), "it waits for the person");
    assert_eq!(after.runs.resume(&row.conversation, &stopped.id), None);
    after.until("its end", |room| (task(room).state == TaskState::Done).then_some(()));
    assert_eq!(task(&after).report, "Three to a string.");
}

/// Ended in the middle of Ai's own turn at the table: the duel stands as it did, nobody is asked while the person is elsewhere, and
/// Ai is asked for its turn as they come back to the table.
#[test]
fn ais_turn_at_the_table_is_asked_for_again_as_the_table_is_seen() {
    let (open, waits) = door();
    let (mut room, asked) = table(move |body| {
        if heard(body) == 0 {
            return Says::Calls("duel_act", r#"{"ops":["sp","m1"]}"#);
        }
        waits();
        Says::Words("So.")
    });
    room.host.app.update_settings(|s| s.duel.ai_plays = true);
    room.host.app.with(|d: &mut Duels, app| d.act(app, &[DuelAction::EndTurn], Some(0)));
    let stands = |room: &Room| {
        let duels = room.host.app.held::<Duels>()?;
        duels.state().map(|s| (s.turn, s.active, s.phase))
    };
    room.until("it has moved", |room| (stands(room) == Some((2, 1, DuelPhase::Main1))).then_some(()));
    ticks(&mut room, 1_500);
    let mut after = ends(&mut room);
    open.store(true, Ordering::SeqCst);
    room.until("the first is done", |room| (!room.host.app.held::<AiState>()?.running()).then_some(()));
    let before = count(&asked);
    after.host.app.builder.renew_pool(CardIndex::build(cards()));
    ticks(&mut after, 500);
    assert_eq!(count(&asked), before, "the person is not at the table");
    after.host.app.go(PageId::Duel, None);
    after.until("its turn", |_| (count(&asked) > before).then_some(()));
    after.until("its answer", |room| (!room.host.app.held::<AiState>()?.running()).then_some(()));
    assert_eq!(stands(&after), Some((2, 1, DuelPhase::Main1)));
    let first = asked.lock().expect("held")[before].clone();
    assert!(first.contains("Turn 2") && first.contains("The table now, as your seat sees it"));
}

/// What the box holds.
fn box_of(room: &Room) -> String {
    hands::field(&room.host.app).unwrap_or_default().to_string()
}

fn words_of(room: &Room) -> Vec<String> {
    room.talk().map(|t| t.turns.iter().flat_map(ChatTurn::person_words).collect()).unwrap_or_default()
}

fn works(room: &mut Room) {
    room.until("it is asked", |room| room.host.app.held::<AiState>()?.running().then_some(()));
}

/// Ended while a message waited for Ai to read it: it is in the box again, by itself after what was half written, and is sent once.
#[test]
fn a_queued_message_is_back_in_the_box() {
    let (open, waits) = door();
    let (mut room, _) = Room::new(move |_| {
        waits();
        Says::Words("There are three.")
    });
    room.says("How many lanterns?");
    works(&mut room);
    room.says("And how many paper ones?");
    room.says("And glass ones?");
    let mut after = ends(&mut room);
    open.store(true, Ordering::SeqCst);
    // As the Kotlin app reads and writes it (`UnsentTest`).
    let file = String::from_utf8(after.root.read("ai/run/unsent.json").expect("written")).expect("text");
    assert!(file.starts_with(r#"{"queued":{""#) && file.contains(r#":[{"at":"#), "{file}");
    assert!(file.contains(r#","text":"And how many paper ones?"},{"at":"#), "{file}");
    opens_the_one(&mut after);
    assert_eq!(box_of(&after), "And how many paper ones?\n\nAnd glass ones?");
    // Ended again before a word is sent, it is there still.
    let mut after = ends(&mut after);
    opens_the_one(&mut after);
    after.host.dispatch(Input::Tick);
    let words = box_of(&after);
    after.says(&words);
    after.answered();
    let mut after = ends(&mut after);
    opens_the_one(&mut after);
    assert_eq!((box_of(&after).as_str(), words_of(&after).len()), ("", 2), "{:?}", words_of(&after));
}

/// Ended once Ai had read it at a step: it is in the conversation, and not in the box as well; what was queued after that is.
#[test]
fn a_queued_message_ai_has_read_is_not_given_back() {
    let (open, waits) = door();
    let (step, steps) = door();
    let (mut room, asked) = Room::new(move |body| {
        if heard(body) == 0 {
            steps();
            return Says::Calls("get_deck", "{}");
        }
        waits();
        Says::Words("There are three.")
    });
    room.says("How many lanterns?");
    works(&mut room);
    room.says("Yes");
    step.store(true, Ordering::SeqCst);
    room.until("it is read", |room| (words_of(room).len() == 2).then_some(()));
    room.says("Yes");
    ticks(&mut room, 400);
    let mut after = ends(&mut room);
    open.store(true, Ordering::SeqCst);
    opens_the_one(&mut after);
    assert_eq!(words_of(&after), ["How many lanterns?", "Yes"]);
    assert_eq!(box_of(&after), "Yes", "the second of the same words, and not the first: {}", count(&asked));
}

/// Closed in the moment in which Ai has ended and the window has not heard of it yet: what it had read is in the conversation and
/// not in the box as well, and what it had not is in the box (B1296).
#[test]
fn a_queued_message_is_in_one_place_where_ai_ends_as_the_app_closes() {
    for read in [true, false] {
        let (open, waits) = door();
        let (step, steps) = door();
        let (mut room, _) = Room::new(move |body| {
            if heard(body) == 0 {
                steps();
                return Says::Calls("get_deck", "{}");
            }
            waits();
            Says::Words("There are three.")
        });
        room.says("How many lanterns?");
        works(&mut room);
        if read {
            room.says("And paper ones?");
        }
        // A tool is the window's to answer: it hears until then, and nothing after.
        step.store(true, Ordering::SeqCst);
        let id = room.talk().expect("it").id;
        let kept = |room: &Room| {
            let text = room.root.read(&format!("ai/sessions/{id}.json")).unwrap_or_default();
            String::from_utf8_lossy(&text).into_owned()
        };
        room.until("the tool is answered", |room| kept(room).contains("tool_result").then_some(()));
        if !read {
            room.says("And paper ones?");
        }
        open.store(true, Ordering::SeqCst);
        for _ in 0..12_000 {
            if kept(&room).contains("There are three.") {
                break;
            }
            thread::sleep(Duration::from_millis(5));
        }
        assert!(room.host.app.held::<AiState>().is_some_and(AiState::running), "the window has not heard");
        hands::shut(&mut room.host.app);
        room.host.closing();
        let mut after = room.cut();
        opens_the_one(&mut after);
        let (told, boxed) = if read { (2, "") } else { (1, "And paper ones?") };
        assert_eq!((words_of(&after).len(), box_of(&after).as_str()), (told, boxed));
    }
}

/// Stopped, what waited is in the box: ended then, it is there once; sent from there, it is nowhere else.
#[test]
fn a_stop_and_an_end_give_a_queued_message_back_once() {
    let (open, waits) = door();
    let (mut room, _) = Room::new(move |_| {
        waits();
        Says::Words("There are three.")
    });
    room.says("How many lanterns?");
    works(&mut room);
    room.says("And paper ones?");
    hands::stops(&mut room.host.app);
    room.host.dispatch(Input::Tick);
    assert_eq!(box_of(&room), "And paper ones?");
    let mut after = ends(&mut room);
    opens_the_one(&mut after);
    assert_eq!(box_of(&after), "And paper ones?");
    room.host.out_of_sight();
    let mut after = ends(&mut room);
    opens_the_one(&mut after);
    assert_eq!(box_of(&after), "And paper ones?");
    open.store(true, Ordering::SeqCst);
}

/// A message waits in each of two conversations as the app is ended: each has its own back.
#[test]
fn each_conversation_has_its_own_queued_message_back() {
    let (open, waits) = door();
    let (mut room, _) = Room::new(move |_| {
        waits();
        Says::Words("There are three.")
    });
    room.says("How many lanterns?");
    works(&mut room);
    room.says("And paper ones?");
    let first = room.talk().expect("it").id;
    // The next app, the first conversation not opened in it.
    let mut room = ends(&mut room);
    room.says("How many boats?");
    works(&mut room);
    room.says("And sails?");
    let second = room.talk().expect("it").id;
    assert_ne!(first, second);
    let mut after = ends(&mut room);
    open.store(true, Ordering::SeqCst);
    assert_eq!(box_of(&after), "");
    hands::open_kept(&mut after.host.app, &second);
    assert_eq!(box_of(&after), "And sails?");
    after.says("And sails?");
    after.answered();
    hands::open_kept(&mut after.host.app, &first);
    assert_eq!(box_of(&after), "And paper ones?");
}

/// A swarm with a dollar to spend and its one part open, its model held at its third answer until the dollar is spent, and at its fourth,
/// which it gives once it was told so, until `last` opens. It answers `fourth` then, and asks for tools for ever otherwise.
fn on_a_dollar(fourth: fn() -> Says) -> (Room, String, Arc<Mutex<Vec<String>>>, Arc<AtomicBool>) {
    let ((third, waits), (last, stands)) = (door(), door());
    let asks = || Says::Both([("get_deck", "{}"), ("app_state", "{}")]);
    let asked: Arc<Mutex<Vec<String>>> = Arc::default();
    let begun = asked.clone();
    let (mut room, _) = Room::new(move |body| {
        begun.lock().expect("held").push(body.to_string());
        match heard(body) {
            4 => {
                waits();
                asks()
            }
            6 => {
                stands();
                fourth()
            }
            _ => asks(),
        }
    });
    // A model with a price the app knows, for a budget in dollars.
    room.host.app.update_settings(|s| {
        let on = &mut s.ai.connections[0];
        (on.provider, on.model) = ("openai".into(), "o3".into());
    });
    let profile = RunProfile {
        budget: RunBudget::of_dollars(1.0),
        parts: vec!["Count the lanterns".into()],
        ..run_profile::preset(run_profile::OVERNIGHT, "ask", None, None)
    };
    let runs = room.runs.clone();
    let start = thread::Builder::new().name("a test's".into());
    let start =
        start.spawn(move || runs.starts("Count the lanterns.", &profile, operator_words::BY)).expect("a thread");
    room.until("it is begun", |_| start.is_finished().then_some(()));
    let id = start.join().expect("ended").expect("begun");
    room.until("its third round", |_| (count(&asked) == 3).then_some(()));
    let on = room.host.app.settings().ai.connections[0].clone();
    let used = Usage { cost_usd: Some(5.0), ..Usage::default() };
    room.runs.crews().root_spent(&id, &used, &on, &Stop::new()).expect("counted");
    third.store(true, Ordering::SeqCst);
    room.until("its fourth round", |_| (count(&asked) == 4).then_some(()));
    (room, id, asked, last)
}

/// An orchestrator told that its budget is spent has one round to write in. One that asks for tools again is asked no more: what it did stays,
/// the conversation says so, and it is not cued again, here or after a restart. The person may go on with it.
#[test]
fn a_swarm_told_that_its_budget_is_spent_is_asked_once_more() {
    let ended = crew_carry_on::ended_there();
    let by_the_app = |room: &Room| -> Vec<String> {
        room.talk().map_or_else(Vec::new, |t| t.turns.iter().filter(|t| t.by == BY).map(ChatTurn::text).collect())
    };
    let why = |room: &Room, id: &str| room.runs.crews().of(id).entries().iter().rev().find_map(|e| e.why.clone());
    for (fourth, said) in [
        ((|| Says::Both([("get_deck", "{}"), ("app_state", "{}")])) as fn() -> Says, vec![ended]),
        (|| Says::Words("What I have."), Vec::new()),
    ] {
        let (mut room, id, asked, last) = on_a_dollar(fourth);
        assert!(asked.lock().expect("held")[3].contains("budget of $1 is spent"), "it was told so");
        last.store(true, Ordering::SeqCst);
        room.until("its run over", |room| room.runs.crews().budgeted(&id).is_none().then_some(()));
        ticks(&mut room, 2_500);
        assert!(!room.host.app.held::<AiState>().expect("the panel").running());
        assert_eq!((count(&asked), by_the_app(&room)), (4, said.clone()));
        assert_eq!(why(&room, &id).as_deref(), Some(SPENT));

        let mut after = ends(&mut room);
        opens_the_one(&mut after);
        ticks(&mut after, 2_500);
        assert_eq!((count(&asked), by_the_app(&after)), (4, said), "nor after a restart");
        // No budget holds it any more: what the person asks is answered.
        after.says("Go on by yourself.");
        after.until("it is asked", |_| (count(&asked) > 4).then_some(()));
        after.runs.crews().stop(&id);
        hands::stops(&mut after.host.app);
    }
}

/// The app ended by force while that one round is being given: its swarm is over, and nothing more is asked for it.
#[test]
fn a_swarm_cut_off_with_its_budget_spent_is_not_carried_on() {
    let (mut room, id, asked, _last) = on_a_dollar(|| Says::Words("What I have."));
    let mut after = ends(&mut room);
    opens_the_one(&mut after);
    after.until("its run over", |room| {
        let crew = room.runs.crews().shown(&id)?;
        crew.over.then_some(())
    });
    ticks(&mut after, 2_500);
    assert_eq!(count(&asked), 4);
}

/// A share of a plan's limit that cannot be read is no budget to go on by: its first tools are refused, and the round after them is its last.
#[test]
fn a_swarm_whose_budget_cannot_be_read_is_asked_once_more() {
    let (mut room, asked) = Room::new(|_| Says::Both([("get_deck", "{}"), ("app_state", "{}")]));
    let budget = RunBudget { kind: run_profile::PLAN.into(), plan_percent: 10, ..RunBudget::default() };
    let profile = RunProfile { budget, ..run_profile::preset(run_profile::OVERNIGHT, "ask", None, None) };
    let runs = room.runs.clone();
    let start = thread::Builder::new().name("a test's".into());
    let start =
        start.spawn(move || runs.starts("Count the lanterns.", &profile, operator_words::BY)).expect("a thread");
    room.until("it is begun", |_| start.is_finished().then_some(()));
    let id = start.join().expect("ended").expect("begun");
    room.until("its run over", |room| room.runs.crews().budgeted(&id).is_none().then_some(()));
    ticks(&mut room, 2_500);
    assert_eq!(count(&asked), 2);
    assert_eq!(room.talk().and_then(|t| t.turns.last().map(ChatTurn::text)), Some(crew_carry_on::ended_there()));
}
