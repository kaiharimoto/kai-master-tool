//! The misplay finder on the duel page: a replay's decisions weighed off the frame's thread, marked on its timeline and said where
//! it stands; what a seat has not seen kept from it; the chart of the months; and Ai's own mistakes taught to its playbook.

mod common;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use common::bench::{self, until};
use common::table::{MOMENT, Table, zone};
use neue_core::board::board_card::DuelPhase;
use neue_core::duel::action::{self, DuelAction};
use neue_core::duel::coach::decisions;
use neue_core::duel::coach::review::{self, ReviewBook};
use neue_core::duel::state::ZoneKind;
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::shell::PageId;

fn data(t: &Table) -> PathBuf {
    t.window.dir.path().join("data")
}

fn book_file(t: &Table) -> PathBuf {
    data(t).join("duel").join("coach").join(format!("r{MOMENT}.json"))
}

fn on_disk(t: &Table) -> ReviewBook {
    review::decode(&std::fs::read_to_string(book_file(t)).expect("the review's file")).expect("a review")
}

/// The replay kept and on the table, standing at its end.
fn watched(t: &mut Table) {
    t.duels(|d, app| assert!(d.save_replay(app, "Reviewed")));
    t.duels(|d, app| assert!(d.open_replay(app, &format!("r{MOMENT}"), Some(usize::MAX))));
}

/// A turn ended at once on the ladder's cards. The end is among the ways the search weighs where nothing in the hand would be
/// Set at it: so on the deal of seed 8, and not on seed 7's, which is judged the sooner.
fn short(seed: i64) -> Table {
    let mut t = bench::desk(seed);
    t.duels(|d, app| d.act(app, &[DuelAction::EndTurn], Some(0)));
    watched(&mut t);
    t
}

#[test]
fn every_decision_is_weighed_marked_and_kept() {
    let mut t = short(8);
    assert!(t.window.says("Review") && t.duel().review_of("none").is_none());
    let log = t.log();
    t.click("duel:replay:review");
    assert!(t.window.says("Reviewing") && t.window.has("duel:replay:review-stop"), "{:?}", t.window.said());
    until(&mut t, "the review", |t| !t.duel().reviewing());
    let book = on_disk(&t);
    let game = t.duel().replay.as_ref().expect("a replay").game().clone();
    let asked = decisions::of(&game);
    assert_eq!(
        book.decisions.iter().map(|j| j.at).collect::<Vec<_>>(),
        asked.iter().map(|d| d.at as i32).collect::<Vec<_>>()
    );
    assert!(book.complete && !book.decisions.is_empty());
    let steps = i32::try_from(game.entries.len()).expect("a few");
    assert_eq!((book.steps, book.version.as_str(), book.strength.as_str()), (steps, "search-v0", "Fast"));
    assert_eq!((book.at, book.prior.as_str(), book.prior_day.as_deref()), (MOMENT, "blank", None));
    let one = book.decisions.last().expect("the turn ended");
    assert_eq!(one.why, None, "it was judged");
    assert!(one.played == "End the turn" && one.worlds > 0, "{one:?}");
    assert_eq!(one.mark.as_deref(), Some("BLUNDER"), "a hand that could do much, and did nothing");
    assert!(one.ways.len() > 1, "among the ways the written effects allow: {one:?}");
    assert!(t.window.says("Review again"));
    assert!(t.window.mentions(&format!("played {}", one.played)), "{:?}", t.window.said());
    assert_eq!(t.log(), log, "the duel in play is not touched");
    // The felt gave the words their room; once the cards stand in it, nothing moves.
    t.pass(2_000);
    let wakes = t.window.hands.shell.wakes(&t.window.hands.app, t.window.hands.clock);
    assert_eq!(wakes, None, "a review that is done asks for no frame");
    // The library and Prep read it as this very replay's.
    t.window.hands.app.go(PageId::Duel, Some("replays".into()));
    t.window.settled();
    assert!(t.window.mentions("Reviewed: ") && !t.window.mentions("edited since"), "{:?}", t.window.said());
}

/// A review begun from here on waits at its first word, no decision weighed yet, until what is given back is true: a fast
/// computer is else done before anything is pressed.
fn held(t: &mut Table) -> Arc<AtomicBool> {
    let go = Arc::new(AtomicBool::new(false));
    let gate = Arc::clone(&go);
    t.window.hands.app.waker.bind(move || {
        while std::thread::current().name() == Some("a review") && !gate.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(1));
        }
    });
    t.window.hands.dispatch(Input::Tick);
    go
}

#[test]
fn a_review_stopped_is_kept_as_far_as_it_went_and_leaving_the_page_stops_it() {
    let mut t = short(7);
    let go = held(&mut t);
    t.click("duel:replay:review");
    t.click("duel:replay:review-stop");
    go.store(true, Ordering::SeqCst);
    until(&mut t, "the review's end", |t| !t.duel().reviewing());
    assert!(!on_disk(&t).complete);
    t.click("duel:replay:close");
    t.click("duel:bar:replays");
    assert!(t.window.mentions("Reviewed: nothing judged"), "{:?}", t.window.said());
    t.key("escape");
    std::fs::remove_file(book_file(&t)).expect("removed");
    t.duels(|d, app| d.open_replay(app, &format!("r{MOMENT}"), None));
    t.click("duel:replay:review");
    t.window.go(PageId::Decks);
    let begun = std::time::Instant::now();
    while !book_file(&t).exists() {
        assert!(begun.elapsed().as_secs() < 120, "the thread writes what it had, the page gone");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    t.window.go(PageId::Duel);
    until(&mut t, "the page hearing of it", |t| !t.duel().reviewing());
}

#[test]
fn the_search_in_use_is_the_newest_that_passed() {
    let mut t = short(7);
    let dir = data(&t).join("duel").join("search");
    std::fs::create_dir_all(&dir).expect("a folder");
    let verdict =
        |pass: bool| format!(r#"{{"wins": 9, "losses": 1, "ties": 0, "p": 0.01, "bar": 0.05, "pass": {pass}}}"#);
    for (n, pass) in [(2, true), (3, true), (4, false)] {
        let text = format!(r#"{{"n": {n}, "parent": 0, "source": "tuned", "verdict": {}}}"#, verdict(pass));
        std::fs::write(dir.join(format!("value-{n}.json")), text).expect("written");
    }
    std::fs::write(dir.join("value-9.json"), "torn").expect("written");
    t.click("duel:replay:review");
    until(&mut t, "the review", |t| !t.duel().reviewing());
    assert_eq!(on_disk(&t).version, "search-v3");
}

// ---- a review as it is read

/// Two turns of a table whose cards nobody wrote, watched, with a review of it on the disk: `decisions` as JSON.
fn reviewed(form: Form, size: (i32, i32), density: f32, decisions: &str, steps: i32) -> Table {
    let mut t = Table::bare(form, size, density);
    let mut header = common::table::header(&t.window);
    for (seat, (id, name)) in header.seats.iter_mut().zip([("a", "Paper Comet"), ("b", "Tin Harbour")]) {
        (seat.deck_id, seat.deck_name) = (Some(id.into()), name.into());
    }
    t.duels(|d, app| d.start(app, &header));
    for seat in 0..2 {
        let uid = t.held(seat, true, 0);
        t.put(uid, zone(seat, ZoneKind::Monster, 1));
        let to = DuelAction::Phase(action::Phase { phase: DuelPhase::Battle });
        t.duels(|d, app| d.act(app, &[to], Some(seat)));
        t.duels(|d, app| d.act(app, &[DuelAction::EndTurn], Some(seat)));
    }
    let text = format!(
        r#"{{"replay": "r{MOMENT}", "version": "search-v0", "at": {MOMENT}, "played": {MOMENT}, "steps": {steps}, "decisions": [{decisions}]}}"#
    );
    std::fs::create_dir_all(book_file(&t).parent().expect("a folder")).expect("a folder");
    std::fs::write(book_file(&t), text).expect("written");
    watched(&mut t);
    t
}

fn desk(decisions: &str) -> Table {
    reviewed(Form::Desk, (1920, 1080), 1.0, decisions, 0)
}

fn one(at: usize, seat: i32, by: &str, mark: &str, more: &str) -> String {
    let mark = if mark.is_empty() { String::new() } else { format!(r#""mark": "{mark}", "#) };
    format!(
        r#"{{"at": {at}, "seat": {seat}, "by": "{by}", {mark}"played": "End the turn", "best": "Summon the Tall One",
            "line": ["Summon the Tall One", "It attacks directly"], "drop": 12.34, "worlds": 8, "turn": 1, "phase": "Main 1",
            "ways": [{{"words": "Summon the Tall One", "drop": 0.0}}, {{"words": "End the turn", "drop": 12.34}}]{more}}}"#
    )
}

#[test]
fn the_decision_just_played_is_said_with_its_mark_and_the_better_way() {
    let fine = one(7, 0, "person", "", "").replace("Summon the Tall One", "End the turn").replacen("12.34", "2.0", 1);
    let unread = r#"{"at": 9, "seat": 0, "why": "before the first turn"}"#;
    let rough = one(11, 0, "person", "INACCURACY", r#", "complete": false"#);
    let mut t = desk(&[one(6, 0, "person", "BLUNDER", ""), fine, unread.to_string(), rough].join(", "));
    let at = |t: &mut Table, at: usize| {
        t.duels(|d, _| d.seek(at));
        t.window.said()
    };
    assert!(!at(&mut t, 6).iter().any(|w| w.contains("win chance")), "nothing before the first of them is played");
    let said = at(&mut t, 7);
    for words in [
        "?? blunder",
        "12.3 points of win chance given up \u{b7} played End the turn \u{b7} better: Summon the Tall One",
        "The search's line: Summon the Tall One \u{b7} It attacks directly",
    ] {
        assert!(said.iter().any(|s| s == words), "{words:?} in {said:?}");
    }
    let said = at(&mut t, 8);
    assert!(
        said.iter().any(|s| s == "Fine: 2 points of win chance given up at most \u{b7} played End the turn"),
        "{said:?}"
    );
    assert!(!t.window.has("duel:replay:better"));
    assert!(at(&mut t, 10).iter().any(|s| s == "Not judged: before the first turn."));
    let said = at(&mut t, 12);
    assert!(
        said.iter().any(|s| s.starts_with("?! ")) && said.iter().any(|s| s.starts_with("Not every line was searched"))
    );
    // The better line is solved from the decision's own step.
    at(&mut t, 7);
    t.click("duel:replay:better");
    assert_eq!(t.duel().replay.as_ref().map(|r| r.at), Some(6));
    assert!(t.window.says("Solve this turn"));
}

#[test]
fn the_table_gives_the_judgement_its_room_and_takes_it_back() {
    let mut t = desk(&one(6, 0, "person", "MISTAKE", ""));
    let foot = |t: &Table| t.window.hands.page.whole("duel:replay:timeline").expect("a timeline")[3];
    t.duels(|d, _| d.seek(6));
    assert!((t.felt()[1] - foot(&t)).abs() <= 1.0);
    t.duels(|d, _| d.seek(7));
    assert!(t.felt()[1] > foot(&t) + 30.0, "the words stand between them");
    let better = t.window.hands.page.press_at("duel:replay:better").expect("there");
    assert!(better[3] <= t.felt()[1]);
}

#[test]
fn an_edited_replay_says_its_review_is_of_another() {
    let mut t = reviewed(Form::Desk, (1920, 1080), 1.0, &one(6, 0, "person", "BLUNDER", ""), 99);
    t.duels(|d, _| d.seek(7));
    assert!(!t.window.mentions("win chance"), "its marks would stand over other steps");
    t.window.point(t.window.at("duel:replay:review"));
    assert!(t.everything().iter().any(|w| w.contains("The replay was edited since its review")));
}

#[test]
fn a_seats_decision_is_not_said_to_eyes_that_do_not_see_it() {
    let mut t = desk(&[one(6, 0, "person", "BLUNDER", ""), one(9, 1, "person", "BLUNDER", "")].join(", "));
    t.window.hands.app.update_settings(|s| s.duel.knowledge = "seat".into());
    t.duels(|d, _| d.seek(7));
    assert!(t.window.mentions("better: Summon the Tall One"));
    t.duels(|d, _| d.seek(10));
    assert!(t.window.says("12.3 points of win chance given up"), "{:?}", t.window.said());
    assert!(!t.everything().iter().any(|w| w.contains("Tall One")), "what they held is theirs");
    assert!(!t.window.has("duel:replay:better"));
    // From the solver's side of it too.
    t.duels(|d, _| d.bottom = 1);
    assert!(t.window.mentions("better: Summon the Tall One"));
}

#[test]
fn a_review_that_cannot_be_read_is_left_and_not_made_again_over_it() {
    let mut t = desk("");
    std::fs::write(book_file(&t), "[\"a later shape\"]").expect("written");
    let folder = t.window.hands.app.folder.clone();
    let mut hands = common::hands::Hands::new(Form::Desk, 1920, 1080, 1.0);
    hands.app.folder = folder;
    t.window.hands = hands;
    t.window.go(PageId::Duel);
    t.duels(|d, app| assert!(d.open_replay(app, &format!("r{MOMENT}"), None)));
    t.click("duel:replay:review");
    assert!(t.note().contains("cannot be read by this version"), "{}", t.note());
    assert!(!t.duel().reviewing());
    assert_eq!(std::fs::read_to_string(book_file(&t)).expect("there"), "[\"a later shape\"]");
}

#[test]
fn the_library_charts_the_persons_misplays_by_month() {
    let mine: Vec<String> = (0..8).map(|i| one(i, 0, "person", if i < 2 { "MISTAKE" } else { "" }, "")).collect();
    let ais: Vec<String> = (8..12).map(|i| one(i, 1, "ai", "BLUNDER", "")).collect();
    let mut t = desk(&[mine, ais].concat().join(", "));
    t.window.hands.app.go(PageId::Duel, Some("replays".into()));
    t.window.settled();
    for words in ["Your misplays by month", "25", "Jan 27", "2/8", "Reviewed: 4 ?? \u{b7} 2 ? in 12 decisions"] {
        assert!(t.window.says(words), "{words:?} in {:?}", t.window.said());
    }
}

// ---- Teach Ai

fn playbook(t: &Table, ends: &str) -> PathBuf {
    data(t).join("ai").join("playbooks").join(format!("b.{ends}"))
}

fn of_ais() -> String {
    let knows = r#", "knows": "self""#;
    let other = one(9, 1, "ai", "MISTAKE", knows).replace("Summon the Tall One", "Set the Quiet Door");
    [one(6, 1, "ai", "BLUNDER", knows), other, one(10, 0, "person", "BLUNDER", "")].join(", ")
}

#[test]
fn ais_own_mistakes_are_taught_to_its_playbook_by_the_persons_click_alone() {
    let mut t = desk(&of_ais());
    assert!(t.window.says("Teach Ai 2"), "{:?}", t.window.said());
    t.click("duel:replay:teach");
    assert!(t.window.says("Teach Ai from this duel") && t.window.says("Keep all 2"));
    assert!(t.window.mentions("Better: Summon the Tall One"));
    assert!(!playbook(&t, "json").exists(), "nothing is written for looking");
    t.click(&format!("duel:lessons:keep:replay:r{MOMENT}:6"));
    assert!(t.window.says("Keep all 1") && t.window.mentions("Kept decision-1"), "{:?}", t.window.said());
    let text = std::fs::read_to_string(playbook(&t, "json")).expect("the playbook");
    let book = neue_core::ai::playbook::playbook::read(Some(&text), "b").expect("a playbook");
    let [entry] = book.entries.as_slice() else { panic!("one entry") };
    assert!(entry.choice.starts_with("Summon the Tall One"), "{}", entry.choice);
    assert_eq!(entry.sources[0].ref_, format!("replay:r{MOMENT}:6"));
    assert!(entry.check.is_none(), "shown, never verified");
    let words = std::fs::read_to_string(playbook(&t, "md")).expect("in words beside it");
    assert!(words.starts_with("# Playbook \u{b7} ") && words.contains("## Decisions"), "{words}");
    t.click(&format!("duel:lessons:not:replay:r{MOMENT}:9"));
    assert!(t.window.says("Nothing left: every lesson is kept or put aside."));
    assert_eq!(t.window.why_not("duel:lessons:all").as_deref(), Some("Nothing left to keep"));
    t.click("duel:lessons:close");
    // The one kept is not offered again; the one put aside is.
    assert!(t.window.says("Teach Ai 1"), "{:?}", t.window.said());
    t.click("duel:replay:teach");
    t.click("duel:lessons:all");
    t.click("duel:lessons:close");
    assert!(!t.window.mentions("Teach Ai"));
}

#[test]
fn a_playbook_that_cannot_be_read_is_left_as_it_is() {
    let mut t = desk(&of_ais());
    std::fs::create_dir_all(playbook(&t, "json").parent().expect("a folder")).expect("a folder");
    std::fs::write(playbook(&t, "json"), "{ torn").expect("written");
    t.click("duel:replay:teach");
    t.click("duel:lessons:all");
    assert!(t.window.mentions("left as it is, never written over"), "{:?}", t.window.said());
    assert_eq!(std::fs::read_to_string(playbook(&t, "json")).expect("there"), "{ torn");
}

#[test]
fn lessons_are_offered_only_where_they_are_ais_and_may_be_read() {
    let mut t = desk(&of_ais());
    t.window.hands.app.update_settings(|s| s.duel.knowledge = "seat".into());
    t.duels(|_, _| ());
    assert!(!t.window.mentions("Teach Ai"), "what Ai held is not the eyes' that look");
    t.window.hands.app.update_settings(|s| s.duel.knowledge = "all".into());
    t.duels(|_, _| ());
    assert!(t.window.says("Teach Ai 2"));
    t.window.hands.app.update_settings(|s| s.ai.enabled = false);
    t.duels(|_, _| ());
    assert!(!t.window.mentions("Teach"), "with Ai off there is no trace of it");
    let t = desk(&of_ais().replace(r#""by": "ai""#, r#""by": "person""#));
    assert!(!t.window.mentions("Teach"));
}

#[test]
fn a_phone_has_room_for_all_of_it() {
    let judged = one(6, 1, "person", "BLUNDER", "");
    let mut t = reviewed(Form::Phone { tall: true }, (1080, 2400), 2.625, &judged, 0);
    t.duels(|d, _| d.seek(7));
    for (press, at) in t.window.hands.page.presses() {
        if press.name.starts_with("duel:replay:") {
            assert!(at[2] <= 1080.5 && at[2] > at[0] + 1.0, "{} {at:?}", press.name);
        }
    }
}
