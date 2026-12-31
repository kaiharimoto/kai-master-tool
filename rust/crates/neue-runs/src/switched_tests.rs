//! What goes on beside the panel as the person turns Ai off, or takes the connection away that it runs on (B1335): a match of Ai
//! against Ai, and Test scores. No model is asked again, what was done is kept, and nobody is given a loss or a mark for it.

use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use neue_core::ai::eval::{self, eval_sets};
use neue_core::duel::matches::match_referee::MatchRules;
use neue_core::duel::matches::match_table::MatchSeat;
use neue_core::search::card_index::CardIndex;
use neue_pages::ai::exams::{self, Exams};
use neue_pages::pages::duel::duels::Duels;
use neue_pages::pages::duel::matches::{self, MatchChoice};

use crate::crews::tests::{KEY, Room, Says};
use crate::table_tests::{cards, code};

/// What the person does to it.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Switch {
    Off,
    Removed,
}

impl Switch {
    const BOTH: [Switch; 2] = [Switch::Off, Switch::Removed];

    /// Done in the settings, and the window not heard of again for a while: what works beside it works on.
    fn thrown(self, room: &mut Room) {
        room.host.app.update_settings(|s| match self {
            Switch::Off => s.ai.enabled = false,
            Switch::Removed => s.ai.connections.clear(),
        });
    }

    fn says(self) -> &'static str {
        match self {
            Switch::Off => "Ai was turned off",
            Switch::Removed => "connection it ran on was removed",
        }
    }
}

type Asked = Arc<Mutex<Vec<String>>>;

fn count(asked: &Asked) -> usize {
    asked.lock().expect("held").len()
}

/// A model that takes a moment over a word.
fn slow(room: &str) -> Says {
    assert!(!room.is_empty());
    thread::sleep(Duration::from_millis(40));
    Says::Words("Done.")
}

/// `thrown`, and how many were asked by then: those under way are at the model already. The window is not heard of for `unheard`.
fn throws(room: &mut Room, switch: Switch, asked: &Asked, unheard: Duration) -> usize {
    let was = count(asked);
    switch.thrown(room);
    let given_up = Instant::now() + Duration::from_mins(3);
    loop {
        let by_then = count(asked);
        thread::sleep(unheard);
        // One under way is written down as it is answered, whenever that is.
        if count(asked) == by_then {
            assert!(by_then <= was + 2, "{switch:?}: {was}, and then {by_then}");
            return by_then;
        }
        assert!(Instant::now() < given_up, "{switch:?}: it goes on");
    }
}

/// How long the window is not heard of: what works beside it may come to the switch late, on a slow computer, and the window's own
/// stop then says the first word.
const UNHEARD: [Duration; 2] = [Duration::from_secs(3), Duration::from_secs(15)];

#[test]
fn a_match_of_ai_against_ai_ends_as_ai_goes() {
    for switch in Switch::BOTH {
        let mut told = Vec::new();
        for unheard in UNHEARD {
            told.push(a_match_ends(switch, unheard));
            if told.last().is_some_and(|ended| ended.contains(switch.says())) {
                break;
            }
        }
        assert!(told.last().is_some_and(|ended| ended.contains(switch.says())), "{switch:?}: {told:?}");
    }
}

/// What it says of its end.
fn a_match_ends(switch: Switch, unheard: Duration) -> String {
    let (mut room, asked) = Room::new(slow);
    crate::seats::sit(
        &mut room.host.app,
        room.root.clone(),
        neue_store::secrets::Secrets::new(room.root.clone(), None),
        true,
    );
    let app = &mut room.host.app;
    app.builder.renew_pool(CardIndex::build(cards()));
    let on = app.settings().ai.connections[0].clone();
    let seat = |seat: i32, name: &str| MatchSeat {
        name: name.into(),
        deck_name: format!("Deck {seat}"),
        main: (1..=8).flat_map(|i| [code(seat, i); 5]).collect(),
        connection: "Paper Lamp".into(),
        model: "lamp".into(),
        ..MatchSeat::default()
    };
    let rules = MatchRules { turn_cap: 200, pace_ms: 0, ..MatchRules::default() };
    let seats = [seat(0, "Lamp"), seat(1, "Tin")];
    let choice = MatchChoice { seats, connections: [on.clone(), on], seed: Some(21), rules, series: None };
    assert_eq!(matches::start(app, &choice), None);
    room.until("the match under way", |_| (count(&asked) >= 6).then_some(()));
    let by_then = throws(&mut room, switch, &asked, unheard);
    let ended = room.until("its end", |room| {
        let duels = room.host.app.held::<Duels>()?;
        (!duels.matches.running()).then(|| duels.matches.ended.clone().unwrap_or_default())
    });
    assert_eq!(count(&asked), by_then, "{switch:?}: nothing more is asked");
    assert!(!ended.contains(KEY));
    // It is nobody's loss.
    let records = room.root.files("duel/records").unwrap_or_default();
    assert_eq!(records, Vec::<String>::new(), "{switch:?}: {ended}");
    // What each of them said is kept, to be read.
    let sessions = room.host.app.held::<Duels>().expect("the page").matches.sessions.clone();
    assert_eq!(sessions.len(), 2);
    for id in sessions {
        room.until("its conversation", |room| {
            neue_ai::talks::Talks::new(room.root.clone()).stored(&id).filter(|kept| !kept.turns.is_empty())
        });
    }
    ended
}

#[test]
fn test_scores_stop_as_ai_goes_and_mark_nothing_that_was_not_answered() {
    for switch in Switch::BOTH {
        let (mut room, asked) = Room::new(slow);
        let set = eval_sets::by_id(eval_sets::RULINGS).expect("the set");
        let on = room.host.app.settings().ai.connections[0].clone();
        exams::start(&mut room.host.app, &set, &on, 1);
        let runs = |room: &Room| room.host.app.held::<Exams>().is_some_and(Exams::running);
        assert!(runs(&room), "{:?}", room.host.app.held::<Exams>().and_then(Exams::note));
        room.until("three answers", |_| (count(&asked) >= 3).then_some(()));
        let by_then = throws(&mut room, switch, &asked, UNHEARD[0]);
        room.until("its end", |room| (!runs(room)).then_some(()));
        assert_eq!(count(&asked), by_then, "{switch:?}: nothing more is asked");
        let kept = room.root.read(&format!("ai/{}", eval::path("c"))).expect("what was answered is kept");
        let kept = eval::read(Some(&String::from_utf8(kept).expect("words")));
        let [run] = &kept[..] else { panic!("{switch:?}: {} runs", kept.len()) };
        assert!(run.stopped_early, "{switch:?}: {} of {} marked", run.items.len(), set.items.len());
        assert!(run.items.len() >= 2 && run.items.len() <= by_then, "{switch:?}: {} of {by_then}", run.items.len());
        assert!(run.items.iter().all(|item| item.answer == "Done."), "{switch:?}: {:?}", run.items.last());
        let note = room.host.app.held::<Exams>().and_then(Exams::note).unwrap_or_default().to_string();
        assert!(note.contains(switch.says()), "{switch:?}: {note:?}");
    }
}
