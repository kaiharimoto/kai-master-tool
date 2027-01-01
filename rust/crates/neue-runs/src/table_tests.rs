//! Ai in its seat at the person's own table, the window whole over a model of the test's own on this machine: what a cue
//! tells it and what it never does, its watches and the person's moves that wait on them, a phase held, its own turns, and
//! that the person can always go on.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use neue_core::ai::brain::brain_checks::{self, BrainCheck};
use neue_core::ai::brain::brain_items::BrainState;
use neue_core::ai::chat::{Role, ToolUse};
use neue_core::ai::evidence::ledger;
use neue_core::ai::playbook::playbook::{self, Kind, Play, Playbook};
use neue_core::board::board_card::{CardPosition, DuelPhase};
use neue_core::duel::action::{self, DuelAction, Place, Zone};
use neue_core::duel::ai::cue;
use neue_core::duel::log::{DuelHeader, SeatSetup};
use neue_core::duel::provenance::Provenance;
use neue_core::duel::state::ZoneKind;
use neue_core::input::desk_menu_bar::ECHO_MS;
use neue_core::json::Object;
use neue_core::model::card::{Card, CardId};
use neue_core::model::deck::Deck;
use neue_core::search::card_index::CardIndex;
use neue_pages::ai::AiState;
use neue_pages::desk::Input;
use neue_pages::pages::duel::duels::Duels;
use neue_pages::pages::duel::matches::Connections;
use neue_pages::shell::PageId;
use neue_pages::tools::{Caller, Host as Tools, Study};
use neue_store::secrets::Secrets;

use crate::crews::tests::{Room, Says};
use crate::tools_tests::{heard, press, results, waits};

const MINE: &str = "Paper Lantern";
const ITS: &str = "Tin Whistle";

pub fn code(seat: i32, i: i32) -> i32 {
    900_000_100 + 100 * seat + i
}

pub fn cards() -> Vec<Card> {
    let of = |(seat, name): (i32, &'static str)| {
        (1..=8).map(move |i| Card {
            id: CardId(code(seat, i)),
            name: format!("{name} {i}"),
            type_name: "Normal Monster".into(),
            frame_type: "normal".into(),
            description: "A made-up card.".into(),
            atk: Some(1_500),
            def: Some(1_000),
            level: Some(4),
            ..Card::default()
        })
    };
    [(0, MINE), (1, ITS)].into_iter().flat_map(of).collect()
}

/// The window on the Duel page, a duel dealt, Ai in the seat across and none of its turns its own to take.
pub fn table(mind: impl Fn(&str) -> Says + Send + Sync + 'static) -> (Room, Arc<Mutex<Vec<String>>>) {
    let (mut room, asked) = Room::new(mind);
    let app = &mut room.host.app;
    app.builder.renew_pool(CardIndex::build(cards()));
    app.update_settings(|s| {
        s.ai.panel_open = false;
        (s.duel.ai_seat, s.duel.ai_plays, s.duel.ai_pace) = (1, false, 0);
        (s.duel.ai_knowledge, s.duel.ai_triggers, s.duel.log_shown) = ("self".into(), true, true);
        s.duel.knowledge = "seat".into();
    });
    app.go(PageId::Duel, None);
    room.host.dispatch(Input::Tick);
    let seat = |seat: i32, name: &str| SeatSetup {
        name: name.into(),
        deck_id: Some(format!("deck-{seat}")),
        deck_name: format!("Deck {seat}"),
        main: (1..=8).flat_map(|i| [code(seat, i); 5]).collect(),
        ..SeatSetup::default()
    };
    let header = DuelHeader {
        id: "made-up".into(),
        seed: 21,
        seats: vec![seat(0, "Person"), seat(1, "Lamp")],
        opening_roll: false,
        ..DuelHeader::default()
    };
    room.host.app.with(|d: &mut Duels, app| d.start(app, &header));
    room.host.dispatch(Input::Tick);
    (room, asked)
}

fn duels(room: &Room) -> &Duels {
    room.host.app.held::<Duels>().expect("the table")
}

/// The person's own move, as their hands make it. Whether the table took it.
fn moves(room: &mut Room, actions: &[DuelAction]) -> bool {
    let did = room.host.app.with(|d: &mut Duels, app| d.act(app, actions, Some(0)));
    room.host.dispatch(Input::Tick);
    did
}

fn phase(to: DuelPhase) -> DuelAction {
    DuelAction::Phase(action::Phase { phase: to })
}

/// The first card of a hand, and it Summoned to the middle.
fn summons(room: &Room, seat: i32) -> DuelAction {
    let uid = duels(room).state().expect("a duel").seat(seat).expect("a seat").hand[0];
    DuelAction::Move(action::Move {
        uid,
        to: Place::Zone(Zone { seat, kind: ZoneKind::Monster, index: 2 }),
        pos: Some(CardPosition::FaceUpAtk),
        how: Some("ns".into()),
        over: false,
    })
}

/// A key pressed as a person presses one: the same twice within a fraction of a second is one press to the window (`ActionEcho`), and
/// a scripted model answers faster.
pub fn key(room: &mut Room, name: &str, shift: bool) {
    // Two of one key's asks this close are one press, that the system's menu heard too (`ActionEcho`): a person is slower.
    thread::sleep(Duration::from_millis(ECHO_MS.unsigned_abs()));
    room.host.dispatch(Input::Key(name, false, shift, false));
}

fn idle(room: &mut Room) {
    room.until("Ai to be done", |room| (!running(room)).then_some(()));
    room.host.dispatch(Input::Tick);
}

/// Whose each message to Ai is, and what of it the person said.
fn spoken(room: &Room) -> Vec<(String, Vec<String>)> {
    let talk = room.talk().expect("a conversation");
    let said = talk.turns.iter().filter(|t| t.role == Role::User && !t.is_tool_results());
    said.map(|t| (t.by.clone(), t.person_words().iter().map(ToString::to_string).collect())).collect()
}

fn running(room: &Room) -> bool {
    room.host.app.held::<AiState>().is_some_and(AiState::running)
}

/// The names of the cards in the person's hand.
fn hidden(room: &Room) -> Vec<String> {
    let s = duels(room).state().expect("a duel");
    let named = |uid: &i32| format!("{MINE} {}", s.card(*uid).expect("a card").code - code(0, 0));
    s.seat(0).expect("a seat").hand.iter().map(named).collect()
}

/// Only the last thing said in `body`, where a cue is told apart from those before it.
fn last(body: &str) -> &str {
    let at = body.rfind("<app_context>").expect("a context");
    &body[at..]
}

/// Y hands Ai its move: it is told the table as its seat sees it, it plays through the table's own tools, every move of its
/// says who made it, and no card of the person's that nobody showed it is in anything sent.
#[test]
fn a_cue_by_key_has_ai_play_its_seat_and_never_see_the_persons_hand() {
    let (mut room, asked) = table(|body| match heard(body) {
        0 => Says::Calls("duel_act", r#"{"ops":["summon h1 to m3"]}"#),
        _ => Says::Words("Summoned."),
    });
    let shown = summons(&room, 0);
    assert!(moves(&mut room, &[phase(DuelPhase::Main1), shown]));
    let seen = room.host.app.held::<Duels>().and_then(|d| d.state().cloned()).expect("a duel");
    let shown = seen.on_field().first().map(|uid| format!("{MINE} {}", seen.card(*uid).expect("it").code - code(0, 0)));
    let shown = shown.expect("on the table");
    let unseen: Vec<String> = hidden(&room).into_iter().filter(|name| *name != shown).collect();
    assert!(moves(&mut room, &[DuelAction::EndTurn]));
    key(&mut room, "y", false);
    room.until("a request", |_| (!asked.lock().expect("held").is_empty()).then_some(()));
    idle(&mut room);
    let bodies = asked.lock().expect("held").clone();
    assert_eq!(bodies.len(), 2, "one cue, one tool, one answer");
    let told = last(&bodies[0]);
    for words in [
        "At the duel table: you are",
        "your seat's knowledge only",
        "The table now, as your seat sees it",
        &shown,
        "Your watches: none",
    ] {
        assert!(told.contains(words), "{words} in {told}");
    }
    for name in &unseen {
        assert!(bodies.iter().all(|body| !body.contains(name.as_str())), "{name} was sent");
    }
    assert!(!bodies[0].contains("\"name\":\"memory\""), "only the table's tools are offered here");
    let g = duels(&room).game.clone().expect("a duel");
    let its: Vec<_> = g.played().iter().filter(|e| e.by.as_ref().is_some_and(|by| by.by == Provenance::AI)).collect();
    assert_eq!(its.len(), 1, "{:?}", g.played().iter().map(|e| &e.action).collect::<Vec<_>>());
    let by = its[0].by.as_ref().expect("stamped");
    assert!(its[0].seat == Some(1) && by.ai_seat == Some(1) && by.ai_knows.as_deref() == Some("self"), "{by:?}");
    assert!(room.talk().is_some_and(|talk| talk.mode == "duel" && !results(&talk)[0].is_error));

    // The next cue goes on in the same conversation, and tells only what is new.
    key(&mut room, "y", false);
    idle(&mut room);
    let bodies = asked.lock().expect("held").clone();
    let told = last(bodies.last().expect("asked"));
    assert!(told.contains("Nothing new on the table since you last read."), "{told}");
    // Moves taken back are said, and once.
    room.host.app.with(|d: &mut Duels, app| d.undo(app));
    key(&mut room, "y", false);
    idle(&mut room);
    let bodies = asked.lock().expect("held").clone();
    assert!(last(bodies.last().expect("asked")).contains("Moves were taken back since you last read"));
}

/// What the engine disproved on the deck as it is does not reach Ai where it plays, in the cue and through the playbook's tools,
/// whatever the retrieval's setting says; nor a seat of a match, or of the Lounge, whose book is read the same way (B1395).
#[test]
fn what_the_engine_disproved_is_never_told_at_a_table() {
    const RIGHT: &str = "The card that works";
    const WRONG: &str = "The card that does not";
    for (retrieval, on) in [(false, true), (true, true), (false, false)] {
        let (mut room, asked) = table(|body| match heard(body) {
            0 => Says::Calls("playbook_search", "{}"),
            1 => Says::Calls("playbook_read", r#"{"ids":["card-1","card-2"]}"#),
            _ => Says::Words("Read."),
        });
        room.host.app.update_settings(|s| s.ai.brain_retrieval = retrieval);
        let names: Vec<String> = (1..=8).map(|i| format!("{ITS} {i}")).collect();
        let entry = |id: &str, title: &str| {
            let of = Play::new(id, Kind::Card, title);
            Play { body: "What it is for.".into(), cards: names.clone(), ..of }
        };
        let entries = vec![entry("card-1", RIGHT), entry("card-2", WRONG)];
        let ids = |seat: &SeatSetup| seat.main.iter().copied().map(CardId).collect::<Vec<_>>();
        let dealt = duels(&room).game.as_ref().expect("a duel").header.seats[1].clone();
        let deck = Deck { main: ids(&dealt), extra: Vec::new(), side: Vec::new() };
        let print = if on { ledger::fingerprint(&deck, None) } else { "another version".to_string() };
        let check = BrainCheck {
            item: "p:card-2".into(),
            kind: "card".into(),
            print: playbook::line_print(&entries[1]),
            deck: print,
            state: BrainState::Contradicted.word().into(),
            why: "it reaches no board".into(),
            at: 5,
            seed: None,
            followed: None,
            decided: None,
            library: String::new(),
            cards: Vec::new(),
        };
        let folder = room.host.app.folder.clone().expect("a folder");
        let writes = |path: String, text: &str| {
            folder.create_dir(path.rsplit_once('/').expect("a folder").0).expect("made");
            folder.write(&path, text.as_bytes()).expect("written");
        };
        let book = Playbook { entries, next: 3, ..Playbook::new("deck-1") };
        writes(format!("ai/{}", playbook::path("deck-1")), &playbook::write(&book).expect("written"));
        writes(format!("ai/{}", brain_checks::path("deck-1")), &brain_checks::write(&[check]));
        key(&mut room, "y", false);
        idle(&mut room);
        let bodies = asked.lock().expect("held").clone();
        assert!(bodies.len() == 3 && bodies.iter().all(|body| body.contains(RIGHT)), "{}", bodies[0]);
        assert_eq!(bodies.iter().any(|body| body.contains(WRONG)), !on, "{}", bodies[2]);
        assert_eq!(bodies[2].contains("card-2 is not played from: a check on this deck contradicts it."), on);
        crate::seats::sit(&mut room.host.app, folder.clone(), Secrets::new(folder.clone(), None), true);
        let connect = room.host.app.held::<Connections>().and_then(|c| c.0.clone()).expect("a match's seats");
        let learned = connect.learned(&room.host.app, &dealt);
        let titles: Vec<String> = learned.playbook.expect("its book").entries.into_iter().map(|e| e.title).collect();
        assert_eq!(titles, if on { vec![RIGHT.to_string()] } else { vec![RIGHT.to_string(), WRONG.to_string()] });
        let studied = learned.studied.expect("its tools");
        let said = thread::spawn(move || studied("playbook_search", &Object::default()));
        room.until("the seat's tool", |_| said.is_finished().then_some(()));
        let said = said.join().expect("said").expect("something");
        assert!(said.contains(RIGHT) && said.contains(WRONG) != on, "{said}");
    }
}

/// A model that watches when it is first cued, and does `then` once its watch fires.
fn watches(
    input: &'static str,
    then: impl Fn(&str) -> Says + Send + Sync + 'static,
) -> impl Fn(&str) -> Says + Send + Sync {
    move |body| {
        if last(body).contains("Your watches fired:") {
            return then(last(body));
        }
        if heard(body) == 0 { Says::Calls("duel_watch", input) } else { Says::Words("Watching.") }
    }
}

const SUMMON: &str = r#"{"action":"set","on":["summon"],"note":"stop it"}"#;
const LEAVES: &str = r#"{"action":"set","on":["phase_leave"],"phase":"m1"}"#;

/// The person's move sets a watch off: Ai is woken on that alone, their next move waits, and goes on once it has answered.
#[test]
fn a_watch_wakes_ai_and_the_persons_next_move_waits_on_it() {
    let let_go = Arc::new(AtomicBool::new(false));
    let held = let_go.clone();
    let (mut room, asked) = table(watches(SUMMON, move |_| {
        let since = Instant::now();
        while !held.load(Ordering::Acquire) && since.elapsed() < Duration::from_secs(20) {
            thread::sleep(Duration::from_millis(5));
        }
        Says::Words("")
    }));
    key(&mut room, "y", false);
    idle(&mut room);
    let before = asked.lock().expect("held").len();
    assert!(moves(&mut room, &[phase(DuelPhase::Main1)]), "what it watches for is not this");
    assert!(!running(&room) && asked.lock().expect("held").len() == before, "and it was not woken");
    let summon = summons(&room, 0);
    assert!(moves(&mut room, &[summon]));
    room.until("it to be woken", |room| running(room).then_some(()));
    let cursor = duels(&room).game.as_ref().expect("a duel").cursor;
    assert!(!moves(&mut room, &[phase(DuelPhase::Battle)]), "the next move waits");
    room.host.app.with(|d: &mut Duels, app| d.undo(app));
    assert_eq!(
        duels(&room).game.as_ref().expect("a duel").cursor,
        cursor,
        "and nothing is taken back under its answer"
    );
    let_go.store(true, Ordering::Release);
    idle(&mut room);
    assert!(!duels(&room).waits_on_ai());
    assert!(moves(&mut room, &[phase(DuelPhase::Battle)]));
    let bodies = asked.lock().expect("held").clone();
    let woken = bodies.iter().find(|body| body.contains("Your watches fired:")).expect("woken");
    assert!(last(woken).contains("stop it"), "{}", last(woken));
    let spoken = spoken(&room);
    assert!(spoken.len() == 2 && spoken.iter().all(|(by, own)| by == cue::BY && own.is_empty()), "{spoken:?}");
}

/// Don't wait: the person goes on at once whatever Ai is at, and what it answers late never lands.
#[test]
fn the_person_goes_on_without_a_silent_ai() {
    let (mut room, _) = table(watches(SUMMON, |_| {
        thread::sleep(Duration::from_millis(900));
        Says::Calls("duel_act", r#"{"ops":["summon h1 to m1"]}"#)
    }));
    key(&mut room, "y", false);
    idle(&mut room);
    assert!(moves(&mut room, &[phase(DuelPhase::Main1)]));
    let summon = summons(&room, 0);
    assert!(moves(&mut room, &[summon]));
    room.until("it to be woken", |room| running(room).then_some(()));
    press(&mut room, "duel:log:cue");
    assert!(!running(&room) && !duels(&room).waits_on_ai(), "it is stopped by the press itself");
    assert!(moves(&mut room, &[phase(DuelPhase::Battle)]));
    let cursor = duels(&room).game.as_ref().expect("a duel").cursor;
    let since = Instant::now();
    while since.elapsed() < Duration::from_millis(1_300) {
        room.host.dispatch(Input::Tick);
        thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(duels(&room).game.as_ref().expect("a duel").cursor, cursor, "nothing of its landed late");
}

/// A phase Ai would answer in is not left until it has: made then, or, where it responded, left to the person to make again.
#[test]
fn a_phase_is_held_until_ai_has_answered() {
    for responds in [false, true] {
        let (mut room, _) = table(watches(LEAVES, move |told| {
            if responds && !told.contains("\"role\":\"tool\"") {
                Says::Calls("duel_act", r#"{"ops":["summon h1 to m1"]}"#)
            } else {
                Says::Words("")
            }
        }));
        key(&mut room, "y", false);
        idle(&mut room);
        assert!(moves(&mut room, &[phase(DuelPhase::Main1)]));
        assert!(moves(&mut room, &[phase(DuelPhase::Battle)]), "it is taken, and held");
        let now = |room: &Room| duels(room).state().expect("a duel").phase;
        assert_eq!(now(&room), DuelPhase::Main1, "not on the table yet");
        room.until("its answer", |room| (!duels(room).waits_on_ai() && !running(room)).then_some(()));
        assert_eq!(now(&room), if responds { DuelPhase::Main1 } else { DuelPhase::Battle }, "responds: {responds}");
        assert!(moves(&mut room, &[phase(DuelPhase::Battle)]) || !responds);
    }
}

/// Told to, Ai takes its seat's turn by itself, once a turn; a cue given while it answers waits for it.
#[test]
fn its_own_turn_begins_by_itself_and_once() {
    let (mut room, asked) = table(|body| {
        thread::sleep(Duration::from_millis(150));
        if heard(body) == 0 { Says::Calls("duel_act", r#"{"ops":["sp","m1"]}"#) } else { Says::Words("So.") }
    });
    room.host.app.update_settings(|s| s.duel.ai_plays = true);
    assert!(moves(&mut room, &[DuelAction::EndTurn]));
    room.until("its turn", |room| running(room).then_some(()));
    room.host.app.with(|d: &mut Duels, _| d.chat = String::new());
    let cues = |bodies: &[String]| bodies.iter().filter(|b| last(b).contains("play your turn with duel_act")).count();
    idle(&mut room);
    for _ in 0..30 {
        room.host.dispatch(Input::Tick);
        thread::sleep(Duration::from_millis(5));
    }
    assert!(!running(&room), "once a turn");
    let bodies = asked.lock().expect("held").clone();
    assert_eq!((bodies.len(), cues(&bodies)), (2, 2), "one turn: its call and its answer");
    assert_eq!(duels(&room).state().expect("a duel").phase, DuelPhase::Main1);
    // Nobody sits there where the person has turned Ai off.
    room.host.app.update_settings(|s| s.ai.enabled = false);
    key(&mut room, "y", false);
    room.host.dispatch(Input::Tick);
    assert!(!running(&room));
}

/// Its question stands in the log's foot and a digit answers it, whether the panel is open or not.
#[test]
fn a_question_at_the_table_is_answered_by_a_digit() {
    let (mut room, _) = table(|body| match heard(body) {
        0 => Says::Calls("ask_user", r#"{"question":"Was that its effect?","options":["Yes, it was","No"]}"#),
        _ => Says::Words("So."),
    });
    room.host.app.update_settings(|s| s.ai.panel_open = false);
    key(&mut room, "y", true);
    room.until("a question", waits);
    room.host.dispatch(Input::Tick);
    assert!(!room.host.app.settings().ai.panel_open, "it does not cover the table for it");
    key(&mut room, "1", false);
    idle(&mut room);
    let said = results(&room.talk().expect("a talk"));
    assert!(said[0].content.contains("Yes, it was"), "{said:?}");
}

/// The person's words in the log's box, as they type them and press Enter.
fn tells(room: &mut Room, words: &str) {
    press(room, "duel:say");
    room.host.dispatch(Input::Typed(words));
    key(room, "enter", false);
}

/// What is said to Ai while it answers waits for the answer, and is told it then, once and in the person's own words.
#[test]
fn words_said_while_it_answers_reach_it_when_it_has_answered() {
    let let_go = Arc::new(AtomicBool::new(false));
    let held = let_go.clone();
    let (mut room, asked) = table(move |body| {
        let since = Instant::now();
        while !body.contains("Mind the lantern") && !held.load(Ordering::Acquire) && since.elapsed().as_secs() < 20 {
            thread::sleep(Duration::from_millis(5));
        }
        Says::Words("So.")
    });
    key(&mut room, "y", false);
    room.until("it to answer", |room| running(room).then_some(()));
    tells(&mut room, "Mind the lantern");
    assert!(running(&room));
    let_go.store(true, Ordering::Release);
    let told = |bodies: &[String]| bodies.iter().filter(|body| body.contains("Mind the lantern")).count();
    room.until("its words to be told", |_| (told(&asked.lock().expect("held")) > 0).then_some(()));
    idle(&mut room);
    for _ in 0..5 {
        room.host.dispatch(Input::Tick);
    }
    idle(&mut room);
    let bodies = asked.lock().expect("held").clone();
    assert_eq!((bodies.len(), told(&bodies)), (2, 1));
    assert!(bodies[1].contains("They said this to you at the table."));
    // The key's words are the app's, and only what the person said is theirs (B62).
    assert_eq!(
        spoken(&room),
        [(cue::BY.to_string(), Vec::new()), (String::new(), vec!["Mind the lantern".to_string()])]
    );
}

/// What Ai says stands in the log, but the name of a card it holds and has shown nobody is not in it; with its thinking shown
/// the words are there as it wrote them, and a replay opened over the table gives nothing away.
#[test]
fn the_log_never_names_a_card_ai_holds() {
    let said: Arc<Mutex<&'static str>> = Arc::default();
    let its = said.clone();
    let (mut room, _) = table(move |_| Says::Words(*its.lock().expect("held")));
    let s = duels(&room).state().cloned().expect("a duel");
    let held = s.card(s.seat(1).expect("a seat").hand[0]).expect("a card").code - code(1, 0);
    let name = format!("{ITS} {held}");
    *said.lock().expect("held") = Box::leak(format!("I keep {name} for later.").into_boxed_str());
    key(&mut room, "y", false);
    room.until("its words", |room| (!running(room) && results(&room.talk()?).is_empty()).then_some(()));
    let reads = |room: &mut Room| {
        room.host.dispatch(Input::Tick);
        room.host.invalidate();
        room.host.lay_out();
        format!("{:?}", room.host.tell())
    };
    room.until("the log to say it", |room| reads(room).contains("for later.").then_some(()));
    let shown = reads(&mut room);
    let around =
        |at: usize| shown[shown.floor_char_boundary(at.saturating_sub(300))..].chars().take(420).collect::<String>();
    assert!(shown.find(&name).is_none(), "it names the card: {:?}", shown.find(&name).map(around));
    room.host.app.update_settings(|s| s.duel.ai_thinking = true);
    assert!(reads(&mut room).contains(&name), "behind Thinking it is as it was written");
}

/// `TableRedTeamTest.aiNeverSearchesFromThePersonsSeatWithoutFullKnowledge`: asked of the person's seat it is refused, in words
/// that name nothing of their hand; its own seat is never refused for being another's.
#[test]
fn ai_never_searches_from_the_persons_seat_without_full_knowledge() {
    for (seat, input) in [(0, r#"{"seat":0,"strength":"fast"}"#), (1, r#"{"seat":1,"strength":"fast"}"#)] {
        let (mut room, _) =
            table(move |body| if heard(body) == 0 { Says::Calls("duel_search", input) } else { Says::Words("So.") });
        key(&mut room, "y", false);
        idle(&mut room);
        let said = results(&room.talk().expect("a talk"));
        assert_eq!(said[0].content.contains("your own seat only"), seat == 0, "{said:?}");
        assert!(seat == 1 || said[0].is_error, "{said:?}");
        for name in hidden(&room) {
            assert!(!said[0].content.contains(&name), "it names {name}");
        }
    }
}

/// The guide of the deck Ai plays is told once a conversation, never the person's, and stands again beside a summary of the
/// turns that held it.
#[test]
fn its_decks_guide_is_told_once_and_outlives_a_summary() {
    let (mut room, asked) = table(|body| {
        let sums = body.contains(&neue_core::ai::compaction::SUMMARY_ASK[..24]);
        Says::Words(if sums { "They spoke of turns." } else { "So." })
    });
    room.root.create_dir("ai/guides").expect("a folder");
    room.root.write("ai/guides/deck-1.md", b"# Guide\n\n- Blow the low note first.\n").expect("kept");
    room.root.write("ai/guides/deck-0.md", b"# Guide\n\n- Light the red one last.\n").expect("kept");
    for _ in 0..2 {
        key(&mut room, "y", false);
        idle(&mut room);
    }
    let bodies = asked.lock().expect("held").clone();
    assert!(last(&bodies[0]).contains("Blow the low note first."), "{}", last(&bodies[0]));
    assert!(!last(&bodies[1]).contains("Blow the low note first."), "once a conversation");
    for _ in 0..2 {
        key(&mut room, "y", false);
        idle(&mut room);
    }
    room.host.app.update_settings(|s| s.ai.panel_open = true);
    room.host.set_window(1900, 1000, 1.0);
    press(&mut room, "ai:context");
    press(&mut room, "ai:context:whole");
    press(&mut room, "ai:context:compact");
    let summary = room.until("a summary", |room| {
        let talk = room.talk().filter(|talk| !running(room) && !talk.summary.is_empty())?;
        Some(talk.summary)
    });
    assert!(summary.contains("They spoke of turns.") && summary.contains("Blow the low note first."), "{summary}");
    assert!(
        asked.lock().expect("held").iter().all(|body| !body.contains("Light the red one last.")),
        "never the person's"
    );
}

/// How strongly Ai plays at the table is the cue's: a fast one stops asking sooner than the strongest.
#[test]
fn its_strength_is_the_cues() {
    let rounds = ["fast", "max"].map(|strength| {
        let (mut room, asked) = table(|_| Says::Calls("duel_state", "{}"));
        room.host.app.update_settings(|s| s.duel.ai_strength = strength.into());
        key(&mut room, "y", false);
        room.until("a request", |_| (!asked.lock().expect("held").is_empty()).then_some(()));
        idle(&mut room);
        asked.lock().expect("held").len()
    });
    assert!(rounds[0] > 1 && rounds[1] > 2 * rounds[0], "{rounds:?}");
}

/// Another duel of the same decks.
fn another(id: &str) -> DuelHeader {
    let seat = |seat: i32, name: &str| SeatSetup {
        name: name.into(),
        deck_id: Some(format!("deck-{seat}")),
        deck_name: format!("Deck {seat}"),
        main: (1..=8).flat_map(|i| [code(seat, i); 5]).collect(),
        ..SeatSetup::default()
    };
    DuelHeader { id: id.into(), seed: 22, seats: vec![seat(0, "Person"), seat(1, "Lamp")], ..DuelHeader::default() }
}

/// `AiOnItsOwnDuelTest`: a new duel, a "what if" and a backup restored each end Ai's answer to the last one: no late move of it
/// lands, the cue kept for it is dropped, and the turn is asked for again though its number is the same.
#[test]
fn another_duel_gets_nothing_of_an_answer_to_the_last() {
    for how in ["new", "what if", "restored"] {
        let (let_go, reached) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
        let (held, there) = (let_go.clone(), reached.clone());
        let (mut room, asked) = table(move |body| {
            there.store(true, Ordering::Release);
            let since = Instant::now();
            while !held.load(Ordering::Acquire) && since.elapsed() < Duration::from_secs(20) {
                thread::sleep(Duration::from_millis(5));
            }
            if heard(body) == 0 { Says::Calls("duel_act", r#"{"ops":["lp me -1000"]}"#) } else { Says::Words("So.") }
        });
        let session = |room: &Room| room.talk().map(|talk| talk.id);
        key(&mut room, "y", false);
        room.until("it to answer", |room| running(room).then_some(()));
        tells(&mut room, "Mind the lantern");
        // One request is out, whenever the server writes it down.
        room.until("the model to be asked", |_| reached.load(Ordering::Acquire).then_some(()));
        let (first, before) = (session(&room), 1);
        room.host.app.with(|d: &mut Duels, app| match how {
            "new" => d.start(app, &another("second")),
            "restored" => d.reload(app),
            _ => {
                d.save_replay(app, "Kept");
                let id = d.library.replays.first().expect("a replay").id.clone();
                assert!(d.open_replay(&id, None));
                d.branch(app);
            }
        });
        room.host.dispatch(Input::Tick);
        let_go.store(true, Ordering::Release);
        idle(&mut room);
        room.until("it written down", |_| (asked.lock().expect("held").len() >= before).then_some(()));
        for _ in 0..10 {
            room.host.dispatch(Input::Tick);
            thread::sleep(Duration::from_millis(3));
        }
        let lives = |room: &Room| duels(room).state().map(|s| s.seats.iter().map(|s| s.lp).collect::<Vec<_>>());
        assert!(lives(&room).is_none_or(|lives| lives == [8_000, 8_000]), "{how}: a late move landed");
        assert_eq!(asked.lock().expect("held").len(), before, "{how}: its words were for the other duel");
        if how != "restored" {
            // The keys are the log's box's until it is left.
            key(&mut room, "escape", false);
            key(&mut room, "y", false);
            room.until("a cue of the new duel", |_| (asked.lock().expect("held").len() > before).then_some(()));
            idle(&mut room);
            assert_ne!(session(&room), first, "{how}: it reads the new duel in a conversation of its own");
        }
    }
}

/// `anAnswerInThePanelGoesOn`: only the table's own conversation ends with its duel; and the answer that deals the new one, with
/// `duel_setup`, goes on to its end.
#[test]
fn an_answer_that_is_not_the_old_duels_goes_on() {
    let (mut room, _) =
        table(
            |body| {
                if heard(body) == 0 { Says::Calls("duel_setup", r#"{"solo":true}"#) } else { Says::Words("Dealt.") }
            },
        );
    room.says("Deal us another");
    room.until("it to answer", |room| running(room).then_some(()));
    room.host.app.with(|d: &mut Duels, app| d.start(app, &another("second")));
    room.host.dispatch(Input::Tick);
    assert_eq!(room.answered().turns.last().expect("a turn").text(), "Dealt.");
}

/// `AiAcrossTheTableTest.aCueNamesNothingOfTheBuilders`: across the table the builder's deck and the card chosen there are the
/// person's, and no cue names them, nor do words typed in the duel's conversation; with full knowledge both do.
#[test]
fn a_cue_names_nothing_of_the_builders() {
    for full in [false, true] {
        let (mut room, asked) = table(|_| Says::Words("So."));
        room.root.create_dir("ai/guides").expect("a folder");
        room.root.write("ai/guides/deck-0.md", b"# Guide\n\n- Light the red one last.\n").expect("kept");
        room.host.app.update_settings(|s| s.duel.ai_knowledge = if full { "full" } else { "self" }.into());
        room.host.app.builder.deck_id = Some("deck-0".into());
        room.host.app.builder.name = "The person's lamps".into();
        key(&mut room, "y", false);
        idle(&mut room);
        room.says("And now?");
        idle(&mut room);
        let bodies = asked.lock().expect("held").clone();
        assert_eq!(bodies.len(), 2);
        for (i, body) in bodies.iter().enumerate() {
            assert_eq!(last(body).contains("The person's lamps"), full, "{i}: {}", last(body));
            assert!(last(body).contains("Page: Duel"));
        }
        if !full {
            assert!(!bodies[1].contains("Light the red one last."), "the person's guide");
        }
    }
}

/// A line of Ai's still being played as another duel comes to the table is played there no further.
#[test]
fn a_line_of_ais_never_goes_on_into_another_duel() {
    let (mut room, _) = table(|body| {
        let line = Says::Calls("duel_act", r#"{"ops":["lp me -100","lp me -100","lp me -100"]}"#);
        if heard(body) == 0 { line } else { Says::Words("So.") }
    });
    room.host.app.update_settings(|s| s.duel.ai_pace = 150);
    // In the panel, whose answer goes on: the line alone is what stops.
    room.says("Lose some");
    let lost = |room: &Room| 16_000 - duels(room).state().expect("a duel").seats.iter().map(|s| s.lp).sum::<i32>();
    room.until("the first step", |room| (lost(room) > 0).then_some(()));
    room.host.app.with(|d: &mut Duels, app| d.start(app, &another("second")));
    let talk = room.answered();
    assert_eq!(lost(&room), 0);
    let said = results(&talk);
    assert!(said[0].content.contains("another table was opened meanwhile"), "{said:?}");
}

/// `AiAcrossTheTableTest` (B453): across the table what is kept of a deck is read of Ai's own seat's alone. Another's id is
/// refused in one sentence, whichever it is, and with none said its own is read and never the builder's.
#[test]
fn what_is_kept_of_a_deck_is_its_own_seats_alone() {
    let refused = "At this table you read your own seat's deck alone: omit deck_id.";
    let cases: [(&str, &str, &str); 8] = [
        ("playbook_search", r#"{"query":"lantern","deck_id":"deck-0"}"#, refused),
        ("playbook_read", r#"{"ids":["l1"],"deck_id":"none-such"}"#, refused),
        ("course_search", r#"{"query":"lantern","deck_id":"deck-0"}"#, refused),
        ("hand_odds", r#"{"group":"Openers","deck_id":"deck-0"}"#, refused),
        ("playbook_search", r#"{"query":"kept"}"#, "Kept of the whistle"),
        ("playbook_search", r#"{"query":"kept","deck_id":" deck-1 "}"#, "Kept of the whistle"),
        ("playbook_gaps", "{}", ""),
        // Its deck is in no library here, and what says so names it: the builder's would have been read.
        ("hand_odds", r#"{"group":"Openers"}"#, "deck-1"),
    ];
    for (tool, input, says) in cases {
        let (mut room, _) =
            table(move |body| if heard(body) == 0 { Says::Calls(tool, input) } else { Says::Words("So.") });
        room.root.create_dir("ai/playbooks").expect("a folder");
        for (deck, title) in [("deck-0", "Kept of the lantern"), ("deck-1", "Kept of the whistle")] {
            let book = format!(r#"{{"deckId":"{deck}","entries":[{{"id":"l1","kind":"LINE","title":"{title}"}}]}}"#);
            room.root.write(&format!("ai/playbooks/{deck}.json"), book.as_bytes()).expect("kept");
        }
        room.host.app.builder.deck_id = Some("deck-0".into());
        key(&mut room, "y", false);
        idle(&mut room);
        let said = results(&room.talk().expect("a talk"));
        assert!(
            said[0].content.contains(says) && !said[0].content.contains("Kept of the lantern"),
            "{tool} {input}: {said:?}"
        );
    }
    // With full knowledge the person has let it read any.
    let (mut room, _) = table(|body| {
        let asks = Says::Calls("playbook_search", r#"{"query":"kept","deck_id":"deck-0"}"#);
        if heard(body) == 0 { asks } else { Says::Words("So.") }
    });
    room.host.app.update_settings(|s| s.duel.ai_knowledge = "full".into());
    key(&mut room, "y", false);
    idle(&mut room);
    assert!(!results(&room.talk().expect("a talk"))[0].content.contains(refused));
}

/// With full knowledge a deck not named is still the one Ai plays there: a write of it that waits is told of, whatever the builder
/// shows.
#[test]
fn a_write_that_waits_in_the_deck_ai_plays_is_told_of() {
    let (mut room, _) = table(|body| {
        if heard(body) == 0 { Says::Calls("playbook_search", r#"{"query":"kept"}"#) } else { Says::Words("So.") }
    });
    room.host.app.update_settings(|s| s.duel.ai_knowledge = "full".into());
    room.host.app.builder.deck_id = Some("deck-other".into());
    for (path, text) in [
        (
            "ai/playbooks/deck-1.json",
            r#"{"deckId":"deck-1","entries":[{"id":"l1","kind":"LINE","title":"Kept here"}]}"#,
        ),
        (
            "ai/crews/first/wrote.json",
            r#"[{"n":1,"task":"root","role":"root","tool":"playbook_write","resource":"playbook:deck-1","words":"","at":1,"path":"playbooks/deck-1.json","kind":"playbook","entries":[{"id":"l1"}],"outside":["a made-up page"]}]"#,
        ),
    ] {
        room.root.create_dir(path.rsplit_once('/').expect("a folder").0).expect("a folder");
        room.root.write(path, text.as_bytes()).expect("kept");
    }
    key(&mut room, "y", false);
    idle(&mut room);
    let said = results(&room.talk().expect("a talk"))[0].content.clone();
    assert!(
        said.starts_with("(Part of what follows waits") && said.contains("playbook l1") && said.contains("Kept here"),
        "{said}"
    );
}

/// A seat that plays no saved deck reads nothing kept of any, and is not given the builder's instead.
#[test]
fn a_seat_with_no_saved_deck_reads_nothing_kept() {
    let (mut room, _) = table(|body| {
        if heard(body) == 0 { Says::Calls("playbook_search", r#"{"query":"kept"}"#) } else { Says::Words("So.") }
    });
    room.host.app.builder.deck_id = Some("deck-0".into());
    let mut header = another("second");
    header.seats[1].deck_id = None;
    room.host.app.with(|d: &mut Duels, app| d.start(app, &header));
    key(&mut room, "y", false);
    idle(&mut room);
    let said = results(&room.talk().expect("a talk"));
    assert_eq!(said[0].content, "Your seat plays no saved deck, so there is nothing kept of it to read.");
}

/// B728: what is kept out of Ai's words in the log is what it holds in the duel in play, and not in a replay opened over it,
/// where the same words would name the card.
#[test]
fn a_replay_opened_over_the_table_gives_away_no_card_ai_holds() {
    let said: Arc<Mutex<&'static str>> = Arc::default();
    let its = said.clone();
    let (mut room, _) = table(move |_| Says::Words(*its.lock().expect("held")));
    // A duel in which none of its cards is anybody's, kept; then the one it sits at.
    let mut header = another("kept");
    header.seats[1].main = header.seats[0].main.clone();
    room.host.app.with(|d: &mut Duels, app| {
        d.start(app, &header);
        d.save_replay(app, "Kept");
        d.start(app, &another("second"));
    });
    let s = duels(&room).state().cloned().expect("a duel");
    let held = s.card(s.seat(1).expect("a seat").hand[0]).expect("a card").code - code(1, 0);
    let name = format!("{ITS} {held}");
    *said.lock().expect("held") = Box::leak(format!("I keep {name} for later.").into_boxed_str());
    key(&mut room, "y", false);
    idle(&mut room);
    room.host.app.with(|d: &mut Duels, _| {
        let id = d.library.replays.first().expect("a replay").id.clone();
        assert!(d.open_replay(&id, None));
    });
    let shown = room.until("the log to say it", |room| {
        room.host.dispatch(Input::Tick);
        room.host.invalidate();
        room.host.lay_out();
        Some(format!("{:?}", room.host.tell())).filter(|shown| shown.contains("for later."))
    });
    assert!(!shown.contains(&name), "it names the card");
}

/// B454: a course studied while the panel is on the duel's conversation keeps the tools of a study, and the table its own.
#[test]
fn a_study_keeps_its_tools_while_the_panel_is_on_the_duel() {
    let (mut room, _) = table(|_| Says::Words("So."));
    key(&mut room, "y", false);
    idle(&mut room);
    assert!(room.talk().is_some_and(|talk| talk.mode == "duel"));
    let calls = room.host.app.with(|tools: &mut Tools, _| tools.calls());
    let asks = |room: &mut Room, study: Option<Study>| {
        let call = ToolUse {
            id: "one".into(),
            name: "get_deck".into(),
            input: Object::default(),
            extra: None,
            extra_from: String::new(),
        };
        let waiting = calls.ask(call, move || Caller { study, ..Caller::default() });
        room.until("an answer", |_| waiting.now()).content
    };
    let study = Study { course: "made-up".into(), deck: "deck-1".into(), ..Study::default() };
    let refused = "get_deck is not used at the duel table.";
    assert_ne!(asks(&mut room, Some(study)), refused);
    assert_eq!(asks(&mut room, None), refused);
}
