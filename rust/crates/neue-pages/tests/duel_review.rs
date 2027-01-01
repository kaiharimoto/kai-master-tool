//! The misplay finder on the duel page: a replay's decisions weighed off the frame's thread, marked on its timeline and said where
//! it stands; what a seat has not seen kept from it; the chart of the months; and Ai's own mistakes taught to its playbook.

use neue_pages_common as common;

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
use neue_core::duel::matches::match_table::PAIRING;
use neue_core::duel::state::{PileKind, ZoneKind};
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
    t.duels(|d, _| assert!(d.open_replay(&format!("r{MOMENT}"), Some(usize::MAX))));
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
    // Another thread's word a moment before lets the review by the gate, which is asked of no word while a tick is owed: then it was done
    // before Stop was pressed, and is begun anew. A Stop that is not heeded is done every time.
    for time in 1..=5 {
        t.click("duel:replay:review");
        t.click("duel:replay:review-stop");
        go.store(true, Ordering::SeqCst);
        until(&mut t, "the review's end", |t| !t.duel().reviewing());
        if !on_disk(&t).complete {
            break;
        }
        assert!(time < 5, "a review that was stopped went to its end, five times");
        std::fs::remove_file(book_file(&t)).expect("removed");
        go.store(false, Ordering::SeqCst);
        t.duels(|d, _| d.close_replay());
        t.duels(|d, _| assert!(d.open_replay(&format!("r{MOMENT}"), Some(usize::MAX))));
        t.window.hands.dispatch(Input::Tick);
    }
    t.click("duel:replay:close");
    t.click("duel:bar:replays");
    assert!(t.window.mentions("Reviewed: nothing judged"), "{:?}", t.window.said());
    t.key("escape");
    std::fs::remove_file(book_file(&t)).expect("removed");
    t.duels(|d, _| d.open_replay(&format!("r{MOMENT}"), None));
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
    let note = format!(r#"{{"n": 7, "parent": 0, "source": "tuned", "verdict": {}}}"#, verdict(true));
    std::fs::write(dir.join("note-7.json"), note).expect("a file that is no version's");
    t.click("duel:replay:review");
    until(&mut t, "the review", |t| !t.duel().reviewing());
    assert_eq!(on_disk(&t).version, "search-v3");
}

// ---- a review as it is read

/// Two turns of a table whose cards nobody wrote, with a review of it on the disk: `decisions` as JSON.
fn kept(form: Form, size: (i32, i32), density: f32, decisions: &str, steps: i32) -> Table {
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
    t
}

/// The same, watched.
fn reviewed(form: Form, size: (i32, i32), density: f32, decisions: &str, steps: i32) -> Table {
    let mut t = kept(form, size, density, decisions, steps);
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

/// As many steps with others among them are not the ones reviewed.
#[test]
fn a_step_cut_and_words_put_in_leave_the_review_behind() {
    let mut t = short(8);
    t.click("duel:replay:review");
    until(&mut t, "the review", |t| !t.duel().reviewing());
    let steps = |t: &Table| t.duel().replay.as_ref().expect("a replay").record.entries.len();
    let had = steps(&t);
    assert!(t.window.mentions("win chance"), "{:?}", t.window.said());
    t.duels(|d, _| d.delete_step());
    assert!(steps(&t) < had);
    while steps(&t) < had {
        t.duels(|d, _| d.annotate("a word"));
    }
    assert_eq!(steps(&t), had, "as many");
    t.duels(|d, _| d.seek(had));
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
    t.duels(|d, _| assert!(d.open_replay(&format!("r{MOMENT}"), None)));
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

/// B1756: a review of before the search was mended judges otherwise than one made since. Where the chart counts both it says so,
/// and the replay to review again says it too; while all it counts are of one kind there is nothing to say.
#[test]
fn a_chart_of_reviews_from_before_and_after_the_mends_says_they_do_not_compare() {
    for (since, both) in [(2, false), (PAIRING, true)] {
        let mut t = kept(Form::Desk, (1920, 1080), 1.0, &one(6, 0, "person", "BLUNDER", ""), 0);
        let other = ReviewBook { replay: "another".into(), pairing: since, ..on_disk(&t) };
        let file = book_file(&t).with_file_name("another.json");
        std::fs::write(file, review::encode(&other).expect("written")).expect("written");
        watched(&mut t);
        t.window.hands.app.go(PageId::Duel, Some("replays".into()));
        t.window.settled();
        assert!(t.window.says("2/2"), "{:?}", t.window.said());
        for words in
            ["1 review is from before the app's search", "(from before the search was mended: review it again)"]
        {
            assert_eq!(t.window.mentions(words), both, "{words:?} in {:?}", t.window.said());
        }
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
    assert!(t.window.says("Keep all 1") && t.window.mentions("Kept decision-trft8-1"), "{:?}", t.window.said());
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
    // 411 and 360 dp, the letters their own size and a third larger; Teach Ai is there with what Ai did wrong.
    for (wide, letters) in [(1_080, 1.0), (1_080, 1.3), (945, 1.0), (945, 1.3)] {
        let mut t = reviewed(Form::Phone { tall: true }, (wide, 2400), 2.625, &of_ais(), 0);
        t.duels(|d, app| {
            app.font_scale = letters;
            d.seek(7);
        });
        let presses = t.window.hands.page.presses();
        let bar: Vec<_> = presses.iter().filter(|(p, _)| p.name.starts_with("duel:replay:")).collect();
        assert!(bar.iter().any(|(p, _)| p.name == "duel:replay:solve") && bar.len() > 10, "{}", bar.len());
        for (press, at) in bar {
            let room = at[2] <= wide as f32 + 0.5 && at[2] - at[0] > 40.0;
            assert!(room, "{wide}, letters {letters}: {} {at:?}", press.name);
        }
    }
}

/// Close was the last of a row that held too much: nothing else on the page closes a replay (B237).
#[test]
fn every_control_of_the_bar_is_whole_in_a_small_window() {
    let across = |wide: i32, letters: f32| -> Vec<(String, f32, f32)> {
        let mut t = reviewed(Form::Desk, (wide, 720), 1.0, &of_ais(), 0);
        t.duels(|d, app| {
            app.font_scale = letters;
            d.seek(7);
        });
        let presses = t.window.hands.page.presses();
        let of_bar = presses.into_iter().filter(|(p, _)| p.name.starts_with("duel:replay:"));
        of_bar.map(|(p, at)| (p.name.clone(), at[2] - at[0], at[2])).collect()
    };
    let large = across(1_920, 1.0);
    assert!(large.len() > 14, "{large:?}");
    for (wide, letters) in [(1_024, 1.0), (1_100, 1.0), (1_300, 1.0), (1_024, 1.3), (1_300, 1.3), (1_700, 1.3)] {
        for ((name, now, right), (_, whole, _)) in across(wide, letters).iter().zip(&large) {
            let timeline = name == "duel:replay:timeline";
            assert!(timeline || now + 1.0 >= *whole, "{wide} dp, letters {letters}: {name} is {now} of {whole}");
            assert!(*right <= wide as f32, "{wide} dp, letters {letters}: {name} ends at {right}");
        }
    }
}

// ---- what a review is kept with

/// The field as it was last read, of lists like the second seat's deck.
fn field_read(t: &mut Table) {
    use neue_core::ai::meta::field_store::{self, FieldSnapshot, StoredList};
    let deck = &neue_core::duel::search::ladder::bench::decks()[1];
    let one: StoredList =
        neue_core::kotlinx::constant(r#"{"number":1,"name":"Tin Harbour","event":"Demo","placement":"1st"}"#);
    let lists =
        (0..4).map(|n| StoredList { number: n, main: deck.main.clone(), extra: deck.extra.clone(), ..one.clone() });
    let snapshot =
        FieldSnapshot { read_at: MOMENT, format: "TCG".into(), tier: 2, days: 45, as_of: None, lists: lists.collect() };
    std::fs::create_dir_all(data(t).join("field")).expect("a folder");
    std::fs::write(data(t).join("field").join("latest.json"), field_store::encode(&snapshot).expect("text"))
        .expect("written");
    neue_pages::field::load(&mut t.window.hands.app);
}

#[test]
fn a_review_says_what_it_was_made_of() {
    let mut t = short(8);
    field_read(&mut t);
    // An older review of the same replay gives its place up, and another replay's keeps its own.
    let other = r#"{"replay": "another", "version": "search-v0", "decisions": [{"at": 1, "seat": 0}]}"#;
    let old = format!(r#"{{"replay": "r{MOMENT}", "version": "search-v0", "steps": 1, "decisions": []}}"#);
    std::fs::create_dir_all(book_file(&t).parent().expect("a folder")).expect("a folder");
    std::fs::write(book_file(&t).with_file_name("another.json"), other).expect("written");
    std::fs::write(book_file(&t), old).expect("written");
    let folder = t.window.hands.app.folder.clone();
    let cards = std::mem::take(&mut t.window.hands.app.builder.cards);
    let mut hands = common::hands::Hands::new(Form::Desk, 1920, 1080, 1.0);
    hands.app.folder = folder;
    hands.app.builder.cards = cards;
    t.window.hands = hands;
    neue_pages::field::load(&mut t.window.hands.app);
    t.window.go(PageId::Duel);
    t.duels(|d, _| d.clock = || MOMENT + 5);
    t.duels(|d, _| assert!(d.open_replay(&format!("r{MOMENT}"), Some(usize::MAX))));
    assert!(t.window.says("Review again"), "{:?}", t.window.said());
    t.click("duel:replay:review");
    let begun = t.window.said().iter().any(|w| w == "Reviewing");
    assert!(begun);
    until(&mut t, "the review", |t| !t.duel().reviewing());
    let book = on_disk(&t);
    let record = t.duel().replay.as_ref().expect("a replay").record.clone();
    assert_eq!((book.duel.as_str(), book.played, book.at), ("bench", record.header.created, MOMENT + 5));
    assert_eq!(t.duel().reviews.books.len(), 2, "one a replay");
    assert_eq!(t.duel().review_of(&format!("r{MOMENT}")), Some(&book));
    assert!(t.duel().review_of("another").is_some());
    assert!(!t.window.mentions("Reviewing"));
    if book.prior == "blank" {
        assert_eq!((book.prior_print.as_str(), book.prior_day), ("", None));
    } else {
        assert_eq!((book.prior.as_str(), book.prior_day.as_deref()), ("interaction", Some("2027-01-15")));
        assert!(!book.prior_print.is_empty());
    }
}

/// How far a review is, as it goes, and its words cut where they grow long.
#[test]
fn a_review_says_how_far_it_is() {
    let mut t = bench::desk(8);
    t.duels(|d, app| d.act(app, &[DuelAction::EndTurn], Some(0)));
    t.duels(|d, app| d.act(app, &[DuelAction::EndTurn], Some(1)));
    t.duels(|d, app| d.act(app, &[DuelAction::EndTurn], Some(0)));
    watched(&mut t);
    let of = decisions::of(t.duel().replay.as_ref().expect("a replay").game()).len();
    assert!(of >= 3);
    let mut seen: Vec<String> = Vec::new();
    // On a busy computer a review may be over, or all but over, before the window is looked at: it is asked for again.
    for _ in 0..5 {
        t.click("duel:replay:review");
        while t.duel().reviewing() {
            t.window.settled();
            let said = t.window.said().into_iter().find(|w| w.ends_with(&format!(" of {of}")));
            if let Some(said) = said.filter(|s| seen.last() != Some(s)) {
                seen.push(said);
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        if seen.first().is_some_and(|s| *s != format!("{of} of {of}")) {
            break;
        }
        seen.clear();
    }
    let figures: Vec<usize> = seen.iter().filter_map(|s| s.split(' ').next()?.parse().ok()).collect();
    assert!(figures.first().is_some_and(|n| *n < of) && figures.is_sorted(), "{seen:?}");
    let book = on_disk(&t);
    assert!(book.complete && book.decisions.iter().all(|j| j.line.len() <= 8), "{book:?}");
    // The month is the zone's own, and one with nothing judged is none.
    assert!(t.duel().misplays(&t.window.hands.app).iter().all(|m| m.decisions > 0));
}

#[test]
fn a_month_is_the_persons_own_and_empty_ones_are_none() {
    let edge = 1_801_440_000_000_i64; // 2027-02-01T00:00Z
    let book = |id: &str, played: i64, more: &str| {
        format!(r#"{{"replay": "{id}", "version": "search-v0", "played": {played}, "decisions": [{more}]}}"#)
    };
    let one = r#"{"at": 1, "seat": 0, "by": "person", "mark": "MISTAKE"}"#;
    let ais = r#"{"at": 1, "seat": 0, "by": "ai", "mark": "MISTAKE"}"#;
    let mut t = Table::bare(Form::Desk, (1920, 1080), 1.0);
    std::fs::create_dir_all(book_file(&t).parent().expect("a folder")).expect("a folder");
    for (id, at, more) in [("a", edge - 1, one), ("b", edge, one), ("c", 1_790_000_000_000, ais)] {
        std::fs::write(book_file(&t).with_file_name(format!("{id}.json")), book(id, at, more)).expect("written");
    }
    t.duels(|d, _| d.load_reviews());
    let months = |t: &Table| {
        t.duel().misplays(&t.window.hands.app).iter().map(|m| (m.month.clone(), m.decisions)).collect::<Vec<_>>()
    };
    t.window.hands.app.zone = |_| 0;
    assert_eq!(months(&t), [("2027-01".to_string(), 1), ("2027-02".to_string(), 1)]);
    t.window.hands.app.zone = |_| -3_600_000;
    assert_eq!(months(&t), [("2027-01".to_string(), 2)]);
    t.window.hands.app.zone = |_| 3_600_000;
    assert_eq!(months(&t), [("2027-02".to_string(), 2)]);
}

/// A review the folder does not take is said, and read for as long as the app is open.
#[test]
fn a_review_that_cannot_be_kept_is_said() {
    let mut t = short(8);
    std::fs::write(data(&t).join("duel").join("coach"), "a file where the folder goes").expect("written");
    t.click("duel:replay:review");
    until(&mut t, "the review", |t| !t.duel().reviewing());
    assert!(t.note().starts_with("The review could not be kept: "), "{}", t.note());
    assert!(t.window.says("Review again"));
}

/// The marks stand over their own steps on the timeline, and a decision of no mark has none.
#[test]
fn each_mark_stands_over_its_step() {
    let marks = [(6, "BLUNDER"), (7, ""), (9, "MISTAKE"), (11, "INACCURACY")];
    let all: Vec<String> = marks.iter().map(|(at, mark)| one(*at, 0, "person", mark, "")).collect();
    let mut t = desk(&all.join(", "));
    t.duels(|d, _| d.seek(0));
    let n = t.duel().replay.as_ref().expect("a replay").record.entries.len();
    let [left, top, right, _] = t.window.hands.page.whole("duel:replay:timeline").expect("a timeline");
    let step = (right - left) / n as f32;
    let (drawn, width) = (t.window.picture(), t.window.hands.size.0);
    let dark = |x: f32, y: f32| drawn[((y.round() as i32 * width + x.round() as i32) * 4) as usize] < 200;
    let turns: Vec<usize> = t.duel().replay.as_ref().expect("a replay").marks.iter().map(|m| m.at).collect();
    for i in 1..n {
        let x = left + (i as f32 + 0.5) * step;
        let mark = marks.iter().find(|(at, _)| *at == i).map_or("", |(_, mark)| mark);
        let (middle, edge) = (dark(x, top + 3.0), [-3.0, -2.5, -2.0].iter().any(|by| dark(x + by, top + 3.0)));
        let want = match mark {
            "BLUNDER" => (true, true),
            "MISTAKE" => (false, true),
            "INACCURACY" => (true, false),
            _ => (false, false),
        };
        assert_eq!((middle, edge), want, "step {i}, {mark:?} of marks at {turns:?}");
    }
}

/// Lessons are of the replay on the table alone, and of the deck Ai played.
#[test]
fn a_lesson_says_whose_deck_it_was_against() {
    let mut t = desk(&of_ais());
    t.click("duel:replay:teach");
    assert!(t.window.mentions("against Paper Comet"), "{:?}", t.window.said());
    t.window
        .is_set(&[("tq", &t.window.said().into_iter().find(|w| w.contains("against Paper Comet")).expect("there"))]);
    // Two kept at once are two entries, and the words beside the playbook are of them both.
    t.click("duel:lessons:all");
    assert!(
        t.window.mentions("Kept decision-trft8-1") && t.window.mentions("Kept decision-94rqk-2"),
        "{:?}",
        t.window.said()
    );
    let text = std::fs::read_to_string(playbook(&t, "json")).expect("the playbook");
    let book = neue_core::ai::playbook::playbook::read(Some(&text), "b").expect("a playbook");
    assert_eq!(book.entries.len(), 2);
    assert_eq!(book.entries[0].against_id, "a");
    let words = std::fs::read_to_string(playbook(&t, "md")).expect("in words beside it");
    assert!(words.starts_with("# Playbook \u{b7} this deck\n\n## Decisions\n\n"), "{words}");
    assert_eq!(words.matches("\n## ").count(), 1, "a heading for each kind there is, and no other");
    assert!(words.contains("Tall One") && words.contains("Quiet Door"));
    t.click("duel:lessons:close");
    t.duels(|d, _| d.close_replay());
    // The deck on the builder is named by its name.
    let mut t = desk(&of_ais());
    t.window.hands.app.builder.deck_id = Some("b".into());
    t.window.hands.app.builder.name = "Tin Harbour".into();
    t.click("duel:replay:teach");
    t.click("duel:lessons:all");
    let words = std::fs::read_to_string(playbook(&t, "md")).expect("in words beside it");
    assert!(words.starts_with("# Playbook \u{b7} Tin Harbour\n"), "{words}");
}

/// Another replay on the table has its own review, its own lessons and no part in the one under way.
#[test]
fn each_replay_has_a_review_of_its_own() {
    let mut t = desk(&of_ais());
    let fresh = |t: &Table| !t.everything().iter().any(|w| w.contains("edited since"));
    assert!(t.window.says("Teach Ai 2") && fresh(&t));
    let replays = data(&t).join("duel").join("replays");
    std::fs::copy(replays.join(format!("r{MOMENT}.json")), replays.join("two.json")).expect("copied");
    let book = format!(
        r#"{{"replay": "two", "version": "search-v0", "at": {MOMENT}, "played": {MOMENT}, "decisions": [{}]}}"#,
        one(6, 1, "ai", "BLUNDER", r#", "knows": "self""#)
    );
    std::fs::write(book_file(&t).with_file_name("two.json"), book).expect("written");
    t.duels(|d, _| d.reviews = neue_pages::pages::duel::reviews::Reviews::default());
    t.duels(|d, _| assert!(d.open_replay(&format!("r{MOMENT}"), None)));
    assert!(t.window.says("Teach Ai 2"));
    t.duels(|d, _| assert!(d.open_replay("two", None)));
    assert!(t.window.says("Teach Ai 1"), "{:?}", t.window.said());
    // One never reviewed is not said to be edited since.
    std::fs::copy(replays.join("two.json"), replays.join("three.json")).expect("copied");
    t.duels(|d, _| assert!(d.open_replay("three", None)));
    assert!(t.window.says("Review") && fresh(&t));
    t.click("duel:replay:review");
    t.duels(|d, _| assert!(d.open_replay("two", None)));
    if t.duel().reviewing() {
        assert!(!t.window.says("Reviewing"), "the review under way is the other's");
    }
    // Lessons of a replay edited since are lessons of other steps.
    let t = reviewed(Form::Desk, (1920, 1080), 1.0, &of_ais(), 99);
    assert!(!t.window.mentions("Teach"), "{:?}", t.window.said());
}

/// A lesson names the cards of the two decks it speaks of, so the playbook finds it by them.
#[test]
fn a_lesson_knows_the_cards_it_names() {
    let probe = desk("");
    let name = probe.name(probe.pile(1, PileKind::Deck)[0]);
    let book = of_ais().replace("the Tall One", &name);
    let mut t = desk(&book);
    t.click("duel:replay:teach");
    t.click("duel:lessons:all");
    let text = std::fs::read_to_string(playbook(&t, "json")).expect("the playbook");
    let book = neue_core::ai::playbook::playbook::read(Some(&text), "b").expect("a playbook");
    assert!(book.entries.iter().any(|e| e.cards.contains(&name)), "{name}: {:?}", book.entries);
}

/// The field as last read is what a review guesses the other hand from, and it says so.
#[test]
fn a_review_guesses_from_the_field_that_was_read() {
    use neue_core::duel::effects::fx_ref;
    use neue_core::search::card_index::CardIndex;
    let mut t = short(8);
    let trap = neue_core::duel::search::ladder::bench::decks()[1].main[0];
    let mut cards = fx_ref::cards();
    let card = cards.iter_mut().find(|c| c.id.0 == trap).expect("a card of the deck");
    card.description =
        format!("(Quick Effect): You can discard this card; negate the activation. {}", card.description);
    t.window.hands.app.builder.cards = CardIndex::build(cards).into();
    field_read(&mut t);
    t.click("duel:replay:review");
    until(&mut t, "the review", |t| !t.duel().reviewing());
    let book = on_disk(&t);
    assert_eq!((book.prior.as_str(), book.prior_print.is_empty()), ("interaction", false), "{:?}", book.prior_day);
    assert_eq!(book.prior_day.as_deref(), Some("2027-01-15"));
}

/// What cannot be weighed for its players is not: a duel of two people still going.
#[test]
fn a_duel_of_two_people_is_not_reviewed_while_it_goes_on() {
    let mut t = short(8);
    t.duels(|d, _| d.net.role = Some(neue_pages::pages::duel::net::Role::Host));
    t.click("duel:replay:review");
    assert!(!t.duel().reviewing() && !t.note().is_empty(), "{}", t.note());
}
