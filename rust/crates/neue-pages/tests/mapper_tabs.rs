//! The Mapper's other tabs and its dialogs pressed as a window presses them (`StressTab.kt`, `PuzzleTab.kt`,
//! `MapperPuzzles.kt`, `MapperCompare.kt`, `RatioPanel.kt`, `SeriesPanel.kt`): the suite and what is kept through it, puzzles
//! saved from the duel's page and solved, a change compared, the ratios searched, and a series begun and stopped.

use neue_pages_common as common;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use common::ai::called;
use common::mapper::{
    CALL, KNIGHT, SCOUT, WARD, WRITTEN, app, asked, desk, folder, mapped, mapper, never, on, opened, over, over_with,
    page, phone, said, says, until,
};
use common::quick::quick;
use common::window::Window;
use neue_core::duel::action::{Concede, DuelAction};
use neue_core::duel::effects::fx_ref;
use neue_core::duel::effects::goldfish::kit::GoldfishKit;
use neue_core::duel::log::DuelCodec;
use neue_core::duel::mapper::puzzle::map_puzzle;
use neue_core::duel::mapper::stress::stress_suite::{self, StressSet};
use neue_core::duel::matches::series::match_series::SeriesDeck;
use neue_core::duel::matches::series::series_compare;
use neue_core::model::card::CardId;
use neue_core::siding::deck_siding::SidePlan;
use neue_pages::builder::Form;
use neue_pages::effects::Effects;
use neue_pages::field::Field;
use neue_pages::mapper::puzzles::Puzzles;
use neue_pages::mapper::runs::Ask;
use neue_pages::mapper::series::{self, Series};
use neue_pages::mapper::{Mappers, Tab};
use neue_pages::pages::duel::duels::Duels;
use neue_pages::shell::PageId;
use neue_pages::webs::Webs;

fn data(w: &Window) -> PathBuf {
    w.dir.path().join("data")
}

fn suite(w: &Window) -> Vec<String> {
    let text = std::fs::read_to_string(folder(w).join("suite.json")).unwrap_or_default();
    stress_suite::decode(&text).map(|s| s.sets.iter().map(StressSet::key).collect()).unwrap_or_default()
}

fn key(cards: &[i32]) -> String {
    stress_suite::key_of(cards)
}

// ---- the Stress tab -------------------------------------------------------------------------------------------------

#[test]
fn a_set_is_added_by_its_name_tested_and_weighed() {
    let mut w = desk();
    w.key("t");
    says(&w, "No interruptions to test against yet.");
    says(&w, "Read the field on the Prep page, and its most played answers are offered here.");
    w.click("mapper:in:card");
    w.typed("e");
    never(&w, "No card by that name.");
    w.typed("xample zzz");
    says(&w, "No card by that name.");
    for _ in 0..3 {
        w.key("backspace");
    }
    w.typed("ward");
    assert_eq!(w.hands.app.held::<Mappers>().expect("the page").adding, "example ward");
    // The first card of that name is another; its whole name finds it.
    let ward = app(&mut w).builder.cards.by_id(CardId(WARD)).expect("the ward").name.clone();
    for _ in 0..12 {
        w.key("backspace");
    }
    w.typed(&ward);
    w.key("enter");
    assert_eq!(suite(&w), [key(&[WARD])]);
    assert!(mapper(&w).adding.is_empty());
    says(&w, &format!("Through {ward}"));
    says(&w, "No board is tested through it yet: the run tests the first 60 of the library, in its order on screen.");
    // A card with no effect written cannot answer: it is said, and nothing is tested.
    let knight = app(&mut w).builder.cards.by_id(CardId(KNIGHT)).expect("the knight").name.clone();
    w.click("mapper:in:card");
    w.typed(&knight);
    w.click("mapper:stress:with");
    assert_eq!(suite(&w), [key(&[WARD, KNIGHT])], "the set on show took the card");
    says(&w, &format!("Not written yet: {knight}."));
    assert_eq!(w.why_not("mapper:stress:run").as_deref(), Some("Write its effects first"));
    let write = called(&w, &format!("fx:write:stress:{KNIGHT}:the stress suite: "));
    assert_eq!(write.len(), 1);
    w.click("mapper:in:card");
    w.typed(&ward);
    w.click("mapper:stress:alone");
    assert_eq!(suite(&w), [key(&[WARD, KNIGHT]), key(&[WARD])]);
    w.click(&format!("mapper:stress:set:{}", key(&[WARD, KNIGHT])));
    says(&w, "Not written yet: ");
    w.click("mapper:stress:remove");
    assert_eq!(suite(&w), [key(&[WARD])]);
    never(&w, "Not written yet: ");
    says(&w, "Stress test to see each starter's guarantee and the line that keeps it.");
    w.click("mapper:stress:run");
    assert_eq!(w.why_not("mapper:stress:run").as_deref(), Some("A run is going"));
    says(&w, "Stress testing");
    over_with(&mut w);
    assert!(said(&w).starts_with("Stress tested "), "{}", said(&w));
    // What each starter keeps, and its line beside.
    let hands = mapper(&w).stress_report(&key(&[WARD])).expect("a report").hands.clone();
    let answered = hands.iter().find(|h| !h.result.chokes().is_empty());
    let hand = answered.or(hands.first()).expect("a starter");
    let named: Vec<String> = hand.starter.iter().map(i32::to_string).collect();
    let row = format!("mapper:stress:hand:{}", named.join(","));
    assert!(w.has(&row), "{row}");
    w.click(&row);
    if answered.is_some() {
        says(&w, &format!("They answer with {ward}"));
    }
    says(&w, "The board it keeps");
    let r = &hand.result;
    says(&w, &format!("{}{} / {}", if r.complete { "" } else { "≥" }, r.guarantee, r.unopposed.expect("measured")));
    let tested = mapper(&w).side().library.boards.iter().filter(|b| b.traits.through.contains_key(&key(&[WARD])));
    let (tested, all) = (tested.count(), mapper(&w).side().library.live().len());
    says(&w, &format!("{tested} of {all} boards tested. "));
    // Another set's line is another's.
    w.click(&format!("mapper:stress:set:{}", key(&[WARD])));
    assert!(mapper(&w).stress_starter.is_none());
    w.click("mapper:stress:weigh");
    assert_eq!(mapper(&w).tab, Tab::Library);
    let weight = mapper(&w).query().weights.0.iter().find(|(head, _)| *head == format!("through:{WARD}")).cloned();
    assert_eq!(weight.map(|(_, w)| w), Some(1.0));
}

#[test]
fn the_fields_answers_are_offered_once_it_has_been_read() {
    let mut w = desk();
    let trap = "(Quick Effect): You can discard this card from your hand; negate that effect.";
    let mut cards: Vec<_> = fx_ref::cards();
    for (at, id) in [WARD, KNIGHT].into_iter().enumerate() {
        let card = cards.iter_mut().find(|c| c.id.0 == id).expect("a card");
        card.description = trap.into();
        // The second is played by one list fewer.
        assert!(at < 2);
    }
    app(&mut w).builder.cards = std::sync::Arc::new(neue_core::search::card_index::CardIndex::build(cards));
    let list = |n: i32, main: Vec<i32>| {
        let main: Vec<String> = main.iter().map(i32::to_string).collect();
        format!(
            r#"{{"number":{n},"name":"Example Field","event":"Example Regional","placement":"Winner","players":96,"daysAgo":3,"main":[{}],"extra":[],"side":[]}}"#,
            main.join(",")
        )
    };
    let main = |second: bool| {
        let mut main = vec![SCOUT, SCOUT, SCOUT, CALL, CALL, CALL, WARD, WARD, WARD];
        main.extend(second.then_some(KNIGHT));
        main
    };
    let lists = [list(1, main(true)), list(2, main(true)), list(3, main(true)), list(4, main(false))];
    let text = format!(r#"{{"readAt":1,"format":"TCG","tier":2,"days":45,"lists":[{}]}}"#, lists.join(","));
    std::fs::create_dir_all(data(&w).join("field")).expect("a folder");
    std::fs::write(data(&w).join("field").join("latest.json"), text).expect("written");
    w.key("t");
    until(&mut w, "the field", |w| w.hands.app.held::<Field>().is_some_and(|f| f.read().is_some()));
    let answers = w.hands.app.held::<Field>().expect("read").read().expect("read").profile.interaction();
    assert_eq!(answers.iter().map(|c| c.card.0).collect::<Vec<_>>(), [WARD, KNIGHT], "{answers:?}");
    says(&w, "Add the field's 3");
    says(&w, "What the field plays most, alone and the top two together: ");
    w.click("mapper:stress:proposed");
    let mut both = [WARD, KNIGHT];
    both.sort_unstable();
    assert_eq!(suite(&w), [key(&[WARD]), key(&[KNIGHT]), key(&both)]);
    never(&w, "Add the field's");
    says(&w, "played by 100 % of the field");
}

#[test]
fn on_a_phone_a_starters_line_opens_over_the_list() {
    let mut w = phone();
    let set = StressSet::new(vec![WARD]);
    on(&mut w, |m, app, deck| {
        m.tab = Tab::Stress;
        m.demo_stress(app, deck, &[set.clone(), StressSet::new(vec![WARD, SCOUT])], 2_000);
    });
    w.settled();
    let hand = mapper(&w).stress_report(&set.key()).expect("a report").hands[0].starter.clone();
    let hand: Vec<String> = hand.iter().map(i32::to_string).collect();
    let row = format!("mapper:stress:hand:{}", hand.join(","));
    while w.at(&row).1 > 2200.0 {
        let at = w.hands.app.scrolled("scroll:mapper");
        w.hands.app.scrolls.insert("scroll:mapper".into(), at as f32 + 400.0);
        w.hands.lay_out();
    }
    w.tap(&row);
    assert!(w.hands.app.dialog_open());
    says(&w, "The line");
    w.key("escape");
    assert!(!w.hands.app.dialog_open() && mapper(&w).stress_starter.is_none());
    w.tap(&format!("mapper:stress:set:{}", key(&[WARD, SCOUT])));
    assert_eq!(mapper(&w).shown_set().map(StressSet::key), Some(key(&[WARD, SCOUT])));
}

/// A tablet held upright has no room for a pane: a starter opens over the list, and a line open beside it as the tablet is
/// turned is over it, unless what was found of it is gone (B956).
#[test]
fn a_starter_and_a_stress_line_open_over_the_list_on_an_upright_tablet() {
    let mut w = page(Form::Tablet, (800, 1280), 1.0, |_| ());
    w.click("mapper:tab:1");
    let named = |cards: &[i32]| cards.iter().map(i32::to_string).collect::<Vec<_>>().join(",");
    let row = mapper(&w).starter_rows()[0].cards.clone();
    w.tap(&format!("mapper:starter:{}", named(&row)));
    assert!(w.hands.app.dialog_open());
    says(&w, "The starter");
    w.key("escape");
    let set = StressSet::new(vec![WARD]);
    on(&mut w, |m, app, deck| {
        m.tab = Tab::Stress;
        m.demo_stress(app, deck, std::slice::from_ref(&set), 2_000);
        m.stress_starter = m.stress_report(&set.key()).map(|report| report.hands[0].starter.clone());
    });
    let turn = |w: &mut Window, size: (i32, i32)| {
        w.hands.size = size;
        w.settled();
    };
    turn(&mut w, (1280, 800));
    assert!(!w.hands.app.dialog_open());
    says(&w, "The line");
    turn(&mut w, (800, 1280));
    assert!(w.hands.app.dialog_open());
    says(&w, "The line");
    turn(&mut w, (1280, 800));
    // A starter the last run has nothing of: there is no line to bring over.
    on(&mut w, |m, _, _| m.stress_starter = Some(vec![-1]));
    turn(&mut w, (800, 1280));
    assert!(!w.hands.app.dialog_open(), "{:?}", w.said());
}

// ---- puzzles --------------------------------------------------------------------------------------------------------

/// The duel's page over the bench's first deck, its cards written.
fn at_the_table() -> Window {
    common::bench::desk(7).window
}

fn puzzle_files(w: &Window) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(data(w).join("duel").join("puzzles"))
        .map(|dir| dir.flatten().map(|f| f.file_name().into_string().expect("a name")).collect())
        .unwrap_or_default();
    names.sort_unstable();
    names
}

fn puzzles(w: &Window) -> &Puzzles {
    w.hands.app.held::<Puzzles>().expect("asked for")
}

fn save(w: &mut Window, goal: &str, name: &str) {
    let row = "Save as puzzle\u{2026}";
    w.click("duel:bar:table");
    assert!(w.menu().iter().any(|r| r.starts_with(row)), "{:?}", w.menu());
    w.click("menu:dueltable:puzzle");
    says(w, "The goal, by the end of the turn");
    if !name.is_empty() {
        w.click("puzzle:in:name");
        w.typed(name);
    }
    w.click(&format!("puzzle:kind:{goal}"));
}

#[test]
fn a_position_is_saved_from_the_table_solved_and_its_line_played() {
    let mut w = at_the_table();
    save(&mut w, "bodies", "Example puzzle");
    says(&w, "End with at least 2 face-up monsters");
    w.click("puzzle:count:1");
    says(&w, "End with at least 1 face-up monsters");
    w.click("puzzle:save");
    assert_eq!((w.hands.shell.page(), mapper(&w).tab), (PageId::Mapper, Tab::Puzzles));
    says(&w, "Example puzzle");
    says(&w, "The duel in play · ");
    says(&w, "1 puzzle");
    says(&w, "Not solved yet");
    let id = puzzles(&w).chosen().expect("one").id.clone();
    assert_eq!(puzzle_files(&w), [format!("{id}.json")]);
    until(&mut w, "the effects", |w| w.hands.app.held::<neue_pages::effects::Effects>().is_some_and(|e| e.loaded));
    assert!(!w.has("mapper:puzzle:line"));
    w.click("mapper:puzzle:solve");
    says(&w, "Solving\u{2026}");
    assert!(w.has("mapper:puzzle:stop") && !w.has("mapper:puzzle:solve"));
    until(&mut w, "an answer", |w| puzzles(w).solving().is_none());
    assert!(puzzles(&w).problem.is_none(), "{:?}", puzzles(&w).problem);
    says(&w, "Solved in ");
    says(&w, "moves · ");
    // Its answer is on the file, and stands for the effects as they are.
    let text = std::fs::read_to_string(data(&w).join("duel").join("puzzles").join(format!("{id}.json"))).expect("kept");
    let kept = map_puzzle::decode(&text).expect("reads");
    assert_eq!(kept.answer.as_ref().map(|a| a.verdict.as_str()), Some("SOLVED"));
    never(&w, "effects changed");
    w.click("mapper:puzzle:line");
    let replay = |w: &Window| {
        let replay = w.hands.app.held::<Duels>().expect("held").replay.as_ref().expect("a replay");
        (replay.record.clone(), replay.kept)
    };
    assert_eq!(w.hands.shell.page(), PageId::Duel);
    let (line, kept) = replay(&w);
    assert_eq!((line.name.as_str(), kept), ("Solved: Example puzzle", false));
    w.go(PageId::Mapper);
    w.click("mapper:puzzle:position");
    let (position, _) = replay(&w);
    assert_eq!(position.name, "Puzzle: Example puzzle");
    assert!(position.entries.len() < line.entries.len(), "the position has none of the line");
}

#[test]
fn a_puzzle_is_renamed_and_deleted_and_one_of_a_newer_version_is_left() {
    let mut w = at_the_table();
    let dir = data(&w).join("duel").join("puzzles");
    std::fs::create_dir_all(&dir).expect("a folder");
    let newer = r#"{"version":9,"goal":{"type":"later"},"seat":0}"#;
    std::fs::write(dir.join("p1.json"), newer).expect("written");
    save(&mut w, "lethal", "");
    // Typing in the name's field goes to it, never to the page's keys.
    w.click("puzzle:in:name");
    w.typed("t");
    w.key("backspace");
    w.click("puzzle:save");
    says(&w, "Turn 1");
    says(&w, "1 written by a newer version, left as they are.");
    w.click("mapper:puzzle:rename");
    w.key("backspace");
    w.typed("2");
    w.click("mapper:puzzle:as-it-was");
    assert_eq!(puzzles(&w).all()[0].title, "Turn 1");
    w.click("mapper:puzzle:rename");
    w.key("backspace");
    w.typed("2");
    w.key("enter");
    let renamed = puzzles(&w).all()[0].clone();
    assert_eq!((renamed.title.as_str(), renamed.record.name.as_str()), ("Turn 2", "Turn 2"));
    let kept = std::fs::read_to_string(dir.join(format!("{}.json", renamed.id))).expect("kept");
    assert_eq!(map_puzzle::decode(&kept).expect("reads").title, "Turn 2");
    w.click("mapper:puzzle:delete");
    says(&w, "No puzzles yet.");
    says(&w, "1 puzzle file was written by a newer version: update the app to read them.");
    assert_eq!(puzzle_files(&w), ["p1.json"]);
    assert_eq!(std::fs::read_to_string(dir.join("p1.json")).expect("there"), newer);
    w.click("mapper:puzzle:duel");
    assert_eq!(w.hands.shell.page(), PageId::Duel);
}

#[test]
fn a_solve_stops_when_asked_and_keeps_what_it_found() {
    quick(Duration::from_secs(1), stopped_solve);
}

fn stopped_solve() -> Duration {
    let mut w = at_the_table();
    save(&mut w, "no-answers", "Example stop");
    w.click("puzzle:save");
    until(&mut w, "the effects", |w| w.hands.app.held::<neue_pages::effects::Effects>().is_some_and(|e| e.loaded));
    w.click("mapper:puzzle:solve");
    let begun = Instant::now();
    w.click("mapper:puzzle:stop");
    until(&mut w, "the end", |w| puzzles(w).solving().is_none());
    let took = begun.elapsed();
    assert!(puzzles(&w).chosen().expect("one").answer.is_some());
    took
}

#[test]
fn what_cannot_be_saved_as_a_puzzle_says_why() {
    let mut w = over(Form::Desk, (1920, 1080), 1.0, PageId::Duel, &WRITTEN);
    assert_eq!(neue_pages::mapper::puzzles::save_refusal(&w.hands.app).as_deref(), Some("No duel is on the table."));
    neue_pages::pages::save_puzzle(app(&mut w));
    w.settled();
    says(&w, "No duel is on the table.");
    assert_eq!(w.why_not("puzzle:save").as_deref(), Some("No duel is on the table."));
    w.click("puzzle:cancel");
    assert!(!w.hands.app.dialog_open() && puzzle_files(&w).is_empty());
}

/// The hand of a seat the person does not see is not kept by a puzzle: the seat that Ai or the search plays, and one whose
/// cards are face down on this screen.
#[test]
fn a_seat_that_is_not_the_person_s_is_not_saved_from() {
    let mut w = at_the_table();
    let refusal = |w: &Window| neue_pages::mapper::puzzles::save_refusal(&w.hands.app);
    assert_eq!(refusal(&w), None);
    let turn = |w: &mut Window| {
        app(w).with(|d: &mut Duels, app| {
            let seat = Some(d.shown().expect("a duel").state.active);
            assert!(d.act(app, &[DuelAction::EndTurn], seat));
        });
    };
    app(&mut w).update_settings(|s| {
        s.ai.enabled = true;
        s.duel.ai_plays = true;
        s.duel.ai_player = "search".into();
        s.duel.ai_seat = 1;
    });
    turn(&mut w);
    let ai = w.hands.app.settings().ai.name.clone();
    assert_eq!(refusal(&w), Some(format!("It is {ai}'s turn, and its hand is its own.")));
    let goal = map_puzzle::decode(&puzzle_text()).expect("a puzzle").goal;
    assert!(!neue_pages::mapper::puzzles::save(app(&mut w), goal, "Example"), "the way in is the same door");
    assert!(puzzle_files(&w).is_empty());
    app(&mut w).update_settings(|s| s.duel.ai_seat = 0);
    assert!(refusal(&w).is_none_or(|why| !why.contains(&ai)), "the seat across is the person's now");
}

/// A review of a replay kept of the duel still in play names what the person holds and has Set, and so does a drill made of it.
#[test]
fn a_review_of_the_duel_ai_sits_at_is_not_read_to_it() {
    let mut w = at_the_table();
    let root = w.hands.app.folder.clone().expect("a folder");
    let (id, kept) = app(&mut w).with(|d: &mut Duels, _| {
        let g = d.shown().expect("a duel");
        (g.header.id.clone(), DuelCodec::encode(&g.record("Kept", None, None, 0)).expect("a replay"))
    });
    for dir in ["duel", "duel/replays", "duel/coach"] {
        let _there_already = root.create_dir(dir);
    }
    root.write("duel/replays/r9.json", kept.as_bytes()).expect("kept");
    let way = |words: &str, drop: f64| format!(r#"{{"words":"{words}","drop":{drop:?}}}"#);
    let book = format!(
        r#"{{"replay":"r9","duel":"{id}","version":"search-v0","decisions":[{{"at":4,"seat":0,"by":"person","played":"Set the Kettle","best":"Attack","drop":22.0,"mark":"BLUNDER","turn":1,"phase":"Main 1","line":["Attack"],"ways":[{},{}]}}]}}"#,
        way("Attack", 0.0),
        way("Set the Kettle", 22.0)
    );
    root.write("duel/coach/r9.json", book.as_bytes()).expect("kept");
    app(&mut w).update_settings(|s| (s.ai.enabled, s.duel.ai_plays, s.duel.ai_seat) = (true, true, 1));
    let review = |w: &mut Window| asked(w, "duel_review", r#"{"replay":"r9"}"#);
    let drill = |w: &mut Window| asked(w, "drill", r#"{"kind":"mistake","action":"next"}"#);
    for (failed, words) in [review(&mut w), drill(&mut w)] {
        assert!(failed && !words.contains("Kettle"), "{words}");
    }
    app(&mut w).with(|d: &mut Duels, app| {
        assert!(d.act(app, &[DuelAction::Concede(Concede { seat: 0 })], Some(0)));
    });
    for (failed, words) in [review(&mut w), drill(&mut w)] {
        assert!(!failed && words.contains("Kettle"), "{words}");
    }
}

/// Its line could name the person's hidden cards: turned off in the middle of the duel, Ai held its seat all the same.
#[test]
fn a_puzzle_of_the_duel_ai_sat_at_is_not_solved_for_it() {
    let mut w = at_the_table();
    save(&mut w, "bodies", "Example puzzle");
    w.click("puzzle:save");
    let id = puzzles(&w).chosen().expect("one").id.clone();
    app(&mut w).update_settings(|s| (s.ai.enabled, s.duel.ai_plays, s.duel.ai_seat) = (true, true, 1));
    let ask = format!(r#"{{"id":"{id}"}}"#);
    let refused = |w: &mut Window| {
        let (failed, words) = asked(w, "mapper_solve", &ask);
        failed && words.starts_with("This puzzle is from the duel in play")
    };
    assert!(refused(&mut w));
    app(&mut w).with(|d: &mut Duels, app| assert!(d.act(app, &[DuelAction::EndTurn], Some(0))));
    app(&mut w).update_settings(|s| s.duel.ai_plays = false);
    assert!(refused(&mut w));
}

/// A screen that shows one seat's hand keeps that seat's eyes in what it saves, and saves nothing on the other's turn.
#[test]
fn a_hand_the_screen_does_not_show_is_not_saved_from_and_said_as_unseen() {
    let refusal = |w: &Window| neue_pages::mapper::puzzles::save_refusal(&w.hands.app);
    let saved = |w: &mut Window| {
        let goal = map_puzzle::decode(&puzzle_text()).expect("a puzzle").goal;
        assert!(neue_pages::mapper::puzzles::save(app(w), goal, "Example"), "{:?}", refusal(w));
        puzzles(w).chosen().expect("kept").knows.clone()
    };
    let mut w = at_the_table();
    assert_eq!(saved(&mut w), "full", "both hands are on show");
    let mut w = at_the_table();
    app(&mut w).update_settings(|s| s.duel.knowledge = "seat".into());
    let (bottom, active) = {
        let duels = w.hands.app.held::<Duels>().expect("a duel");
        (duels.viewers(&w.hands.app), duels.shown().expect("a duel").state.active)
    };
    assert_eq!(bottom, [active], "the seat whose turn it is looks on");
    app(&mut w).with(|d: &mut Duels, app| assert!(d.act(app, &[DuelAction::EndTurn], Some(active))));
    assert_eq!(refusal(&w).as_deref(), Some("It is the turn of a seat whose hand you cannot see."));
    let goal = map_puzzle::decode(&puzzle_text()).expect("a puzzle").goal;
    assert!(!neue_pages::mapper::puzzles::save(app(&mut w), goal, "Example"));
    assert!(puzzle_files(&w).is_empty());
    let mut w = at_the_table();
    app(&mut w).update_settings(|s| s.duel.knowledge = "seat".into());
    assert_eq!(saved(&mut w), "self", "the other hand was not seen, and the puzzle says so");
}

/// A puzzle as the studio wrote one.
fn puzzle_text() -> String {
    let file = common::decks::folder_of("mapper").join("puzzles").join("set-p12.json");
    std::fs::read_to_string(file).expect("a puzzle")
}

#[test]
fn a_puzzle_deleted_while_it_is_solved_comes_back_from_nowhere() {
    let mut w = at_the_table();
    for name in ["  Example first ", "Example second"] {
        save(&mut w, "no-answers", name);
        w.click("puzzle:save");
        w.go(PageId::Duel);
    }
    w.go(PageId::Mapper);
    until(&mut w, "the effects", |w| w.hands.app.held::<neue_pages::effects::Effects>().is_some_and(|e| e.loaded));
    let ids: Vec<String> = puzzles(&w).all().iter().map(|p| p.id.clone()).collect();
    assert_eq!(puzzles(&w).all()[1].title, "Example first");
    let puzzles_do = |w: &mut Window, does: &dyn Fn(&mut Puzzles, &mut neue_pages::shell::App)| {
        app(w).with(|z: &mut Puzzles, app| does(z, app));
    };
    puzzles_do(&mut w, &|z, app| {
        z.selected = Some(ids[1].clone());
        z.solve(app, &ids[0]);
        assert!(!z.stopping());
        z.delete(&ids[1]);
        assert!(!z.stopping(), "another's going does not stop it");
        assert!(z.selected.is_none());
        z.selected = Some(ids[0].clone());
        z.delete(&ids[0]);
        assert!(z.stopping() && z.selected.is_none());
    });
    until(&mut w, "the end", |w| puzzles(w).solving().is_none());
    assert!(!puzzles(&w).stopping() && puzzles(&w).problem.is_none(), "{:?}", puzzles(&w).problem);
    assert!(puzzles(&w).all().is_empty() && puzzle_files(&w).is_empty(), "its answer is kept for nobody");
}

/// An answer stands for the effects it was found with: once one of them is another, it is said to be of before.
#[test]
fn an_answer_is_of_the_effects_it_was_found_with() {
    let mut w = at_the_table();
    save(&mut w, "bodies", "Example");
    w.click("puzzle:count:1");
    w.click("puzzle:save");
    until(&mut w, "the effects", |w| w.hands.app.held::<neue_pages::effects::Effects>().is_some_and(|e| e.loaded));
    w.click("mapper:puzzle:solve");
    until(&mut w, "an answer", |w| puzzles(w).solving().is_none());
    let stale = |w: &Window| {
        let z = puzzles(w);
        z.stale(&w.hands.app, z.chosen().expect("one"))
    };
    assert!(!stale(&w));
    let used = puzzles(&w).chosen().and_then(|p| p.answer.clone()).expect("answered");
    assert!(!used.effects.is_empty() && !used.verdict.is_empty());
    let folder = data(&w).join("effects");
    let scripts: Vec<PathBuf> = std::fs::read_dir(&folder).expect("a library").flatten().map(|f| f.path()).collect();
    for script in scripts.iter().filter(|f| f.extension().is_some_and(|e| e == "json")) {
        std::fs::remove_file(script).expect("gone");
    }
    app(&mut w).with(|e: &mut neue_pages::effects::Effects, app| e.load(app));
    until(&mut w, "the library again", |w| stale(w));
    says(&w, "effects changed");
}

// ---- comparisons ----------------------------------------------------------------------------------------------------

#[test]
fn a_change_is_chosen_compared_and_its_hands_opened() {
    let mut w = over(Form::Desk, (1920, 1080), 1.0, PageId::Mapper, &[SCOUT, CALL]);
    opened(&mut w);
    let boards = mapped(&w);
    on(&mut w, |m, _, deck| m.give(deck, boards));
    // What a hand is asked may be the filters on show: here, any monster at all.
    on(&mut w, |m, _, _| m.bound("bodies", 1));
    w.settled();
    w.click("mapper:compare");
    says(&w, "The deck as it is against a change or another deck, going first, on the same hands");
    assert_eq!(w.why_not("compare:run").as_deref(), Some("Choose the change, or the deck"));
    w.click(&format!("compare:out:{KNIGHT}"));
    says(&w, "Cut 1 Example Knight. Going first, from seed 1.");
    w.click(&format!("compare:out:{KNIGHT}"));
    assert_eq!(
        w.why_not("compare:run").as_deref(),
        Some("Choose the change, or the deck"),
        "a second press lets it go"
    );
    w.click(&format!("compare:out:{SCOUT}"));
    w.click("compare:in:card");
    w.typed("example lamp");
    w.click("compare:into:900000002");
    w.click("compare:copies:1");
    says(&w, "Cut 2 Example Scout, add 2 Example Lamp. Going first, from seed 1.");
    // The Lamp has no effect written: nothing is compared until it has.
    says(&w, "Example Lamp");
    assert_eq!(w.why_not("compare:run").as_deref(), Some("The two versions cannot be compared fairly yet"));
    says(&w, "1 card to write, about ");
    w.click(&called(&w, "fx:write:pane:900000002:the cards a comparison of ")[0]);
    assert!(w.hands.app.dialog_open(), "with no connection nothing is asked for, and it stays");
    // Asked for all the same, as a key would, the answer is the refusal.
    w.click("compare:not-into");
    says(&w, "Cut 2 Example Scout. Going first, from seed 1.");
    assert!(w.why_not("compare:run").is_none());
    // By simulated matches it needs a field, and the deck is in no web.
    w.click("compare:by:1");
    says(&w, "Put the deck in a web with the decks you expect to face (Format), and it plays them.");
    assert!(w.why_not("compare:play").is_some_and(|why| why.starts_with("Put the deck in a web")));
    w.click("compare:by:0");
    w.click("compare:depth:3");
    w.click("compare:run");
    says(&w, "Dealing the first hands both ways");
    assert_eq!(w.why_not("compare:again").as_deref(), Some("Stop the comparison first"));
    until(&mut w, "a batch", |w| mapper(w).compared().is_some_and(|c| c.progress.is_some()) || !mapper(w).busy());
    if mapper(&w).busy() {
        w.click("compare:stop");
    }
    over_with(&mut w);
    let r = mapper(&w).compared().expect("on show").result.clone().expect("an answer");
    assert!(r.paired.hands() >= 100 && !r.changed.is_empty(), "{:?}", r.paired);
    says(&w, "With the change");
    says(&w, "The hands that changed");
    says(&w, &format!("#{}", r.changed[0].k + 1));
    assert_eq!(w.has("compare:all"), r.changed.len() > 10);
    if w.has("compare:all") {
        let eleventh = format!("compare:with:{}", r.changed[10].k);
        assert!(!w.has(&eleventh));
        w.click("compare:all");
        assert!(w.has(&eleventh));
    }
    // A hand of it is the one the comparison dealt: with the change, the card cut is a blank where a Scout was.
    w.click(&format!("compare:with:{}", r.changed[0].k));
    assert!(!w.hands.app.dialog_open());
    assert_eq!(w.hands.shell.page(), PageId::Duel);
    let replay = w.hands.app.held::<Duels>().expect("held").replay.as_ref().expect("a replay");
    let title = format!("Hand {}, with the change (Cut 2 Example Scout)", r.changed[0].k + 1);
    assert_eq!((replay.record.name.as_str(), replay.kept), (title.as_str(), false));
    let state = &replay.game().state;
    let hand: Vec<i32> = state.seats[0].hand.iter().filter_map(|uid| state.card(*uid)).map(|c| c.code).collect();
    assert_eq!(hand, r.changed[0].hand_b);
    // And as the deck is, the Scout is in it.
    w.go(PageId::Mapper);
    w.key("c");
    if r.changed.len() > 10 {
        w.click("compare:all");
    }
    w.click(&format!("compare:as-is:{}", r.changed[0].k));
    assert!(!w.hands.app.dialog_open());
    let replay = w.hands.app.held::<Duels>().expect("held").replay.as_ref().expect("a replay");
    let state = &replay.game().state;
    let hand: Vec<i32> = state.seats[0].hand.iter().filter_map(|uid| state.card(*uid)).map(|c| c.code).collect();
    assert_eq!(hand, r.changed[0].hand_a);
    // Opened again it stands on its answer.
    w.go(PageId::Mapper);
    w.key("c");
    says(&w, "With the change");
    w.click("compare:again");
    assert!(w.has("compare:run"));
    w.click("compare:close");
    assert!(!w.hands.app.dialog_open());
}

#[test]
fn another_deck_is_held_against_this_one() {
    let mut w = desk();
    let places: Vec<usize> = {
        let cards = w.hands.app.builder.cards.cards();
        let at = |id: i32| cards.iter().position(|c| c.id.0 == id).expect("a card");
        std::iter::repeat_n(at(SCOUT), 3).chain(std::iter::repeat_n(at(KNIGHT), 37)).collect()
    };
    w.keep("other", "Example Knights", &places, None);
    w.key("c");
    assert!(w.has("compare:against:1"), "{:?}", w.said());
    w.click("compare:against:1");
    says(&w, "Example Knights");
    w.click("compare:other:other");
    says(&w, "Example Knights. Going first, from seed 1.");
    w.click("compare:other:other");
    never(&w, "Example Knights. Going first");
    // By simulated matches, a card with no effect written keeps them from being played.
    w.click("compare:other:other");
    w.click("compare:by:1");
    let why = w.why_not("compare:play").expect("not to be played");
    assert!(why.starts_with("Not compared: Example Warden, "), "{why}");
    assert_eq!(called(&w, "fx:write:").len(), 1);
}

// ---- the ratios -----------------------------------------------------------------------------------------------------

/// The deck with a Scout for a Knight, so there is a swap to ask.
fn one_scout_short(w: &mut Window) {
    let main = &mut app(w).builder.deck.main;
    let at = main.iter().position(|c| c.0 == SCOUT).expect("a Scout");
    main[at] = CardId(KNIGHT);
    w.settled();
}

#[test]
fn the_ratios_are_searched_swap_by_swap_and_stop_when_asked() {
    quick(Duration::from_secs(1), stopped_ratios);
}

fn stopped_ratios() -> Duration {
    let mut w = desk();
    one_scout_short(&mut w);
    w.click("mapper:ratios");
    says(&w, "One more copy of an engine card for one fewer of another");
    says(&w, "The stress suite holds none of the field's interruptions");
    let swaps = w.said().iter().find(|s| s.starts_with("The swaps · ")).cloned().expect("counted");
    let of: Vec<usize> = swaps["The swaps · ".len()..].split(" of ").map(|n| n.parse().expect("a count")).collect();
    assert!(of[0] > 1, "{swaps}");
    for i in 1..of[0] {
        w.click(&format!("ratios:swap:{i}"));
    }
    says(&w, &format!("The swaps · 1 of {}", of[1]));
    says(&w, "1 swaps × 400 hands, each hand mapped both ways. This takes a while.");
    w.click("ratios:hands:0");
    says(&w, "1 swaps × 200 hands");
    w.click("ratios:swap:0");
    assert_eq!(w.why_not("ratios:run").as_deref(), Some("Choose a swap"));
    w.click("ratios:swap:0");
    w.click("ratios:run");
    says(&w, "Comparing");
    says(&w, "0 of 1 swaps");
    assert_eq!(mapper(&w).ratios().expect("on show").hands, 200);
    let begun = Instant::now();
    w.click("ratios:stop");
    over_with(&mut w);
    let took = begun.elapsed();
    says(&w, "Stopped before the end: only what was compared whole is called, among all 1 swaps asked.");
    w.click("ratios:again");
    assert!(w.has("ratios:run"));
    w.click("ratios:close");
    assert!(!w.hands.app.dialog_open());
    took
}

/// The swaps are held against what the field answers with when the person says so, and are then more work and another question.
#[test]
fn the_ratios_are_held_against_the_field_when_it_is_asked() {
    let mut w = desk();
    one_scout_short(&mut w);
    let ward = StressSet::new(vec![WARD]);
    on(&mut w, |m, _, _| assert!(m.put_set(&StressSet { by: "field".into(), share: Some(0.4), ..ward })));
    w.click("mapper:ratios");
    assert!(w.has("ratios:held:on") && w.has("ratios:held:off"), "{:?}", w.said());
    w.click("ratios:held:off");
    w.click("ratios:depth:2");
    w.click("ratios:hands:0");
    w.click("ratios:run");
    let shown = mapper(&w).ratios().expect("on show").clone();
    assert!(shown.held.is_none());
    assert_eq!((shown.ask, shown.hands), (Ask::Interruptions(3).name(), 200));
    w.click("ratios:stop");
    over_with(&mut w);
    w.click("ratios:again");
    w.click("ratios:held:on");
    w.click("ratios:run");
    let held = mapper(&w).ratios().expect("on show").held.clone().expect("the field's");
    assert_eq!(held.sets.len(), 1);
    w.click("ratios:stop");
    over_with(&mut w);
}

#[test]
fn a_swap_worth_a_look_opens_in_compare() {
    let mut w = desk();
    one_scout_short(&mut w);
    neue_pages::pages::show_ratios(app(&mut w), Some((1, 12, 2_000)));
    w.settled();
    let swap = mapper(&w).ratios().expect("searched").steps[0].swap;
    w.click("ratios:same:0");
    assert!(!w.has("ratios:close"), "the one gives way to the other");
    let name = |id: i32| w.hands.app.builder.cards.by_id(CardId(id)).expect("a card").name.clone();
    let words = format!("Cut 1 {}, add 1 {}. Going first, from seed 1.", name(swap.cut), name(swap.add));
    says(&w, &words);
    w.click("compare:close");
    w.click("mapper:ratios");
    w.click("ratios:play:0");
    says(&w, "Both versions play the same best-of-three matches");
}

// ---- simulated series -----------------------------------------------------------------------------------------------

/// A plain monster of the bench's.
const PAWN: i32 = 900_000_006;

/// The page over the bench's deck, everything written, in a web with another deck.
fn in_a_web(plain: bool) -> Window {
    let all: Vec<i32> = fx_ref::all_scripts().iter().map(|s| s.card).collect();
    let mut w = over(Form::Desk, (1920, 1080), 1.0, PageId::Mapper, &all);
    opened(&mut w);
    if plain {
        // Monsters with nothing to say, whose games are soon played.
        app(&mut w).builder.deck.main = std::iter::repeat_n(CardId(PAWN), 20).chain([CardId(KNIGHT); 20]).collect();
        app(&mut w).builder.deck.extra.clear();
    }
    let places = |w: &Window| -> Vec<usize> {
        let cards = w.hands.app.builder.cards.cards();
        let main = &w.hands.app.builder.deck.main;
        main.iter().map(|id| cards.iter().position(|c| c.id == *id).expect("a card")).collect()
    };
    let main = places(&w);
    w.keep(common::mapper::DECK, "Example Scouts", &main, None);
    w.keep("mirror", "Example Mirror", &main, None);
    app(&mut w).with(|webs: &mut Webs, app| {
        let web = webs.create(app, "Example Open");
        // A web keeps copies of the decks put in it: the one on the builder is the web's.
        let mine = webs.add_from_library(app, &web, common::mapper::DECK).expect("added");
        webs.add_from_library(app, &web, "mirror").expect("added");
        app.builder.deck_id = Some(mine);
    });
    w.settled();
    w
}

/// The deck a version is made of is no opponent of it, and a version the engine hardly plays is not played.
#[test]
fn a_field_leaves_out_both_versions_and_is_refused_where_few_effects_are_written() {
    let w = in_a_web(false);
    let app = &w.hands.app;
    let webs = app.held::<Webs>().expect("held");
    let web = webs.library().web_of(app.builder.deck_id.as_deref()).expect("a web");
    let mirror = web.entries.iter().find(|e| Some(&e.deck_id) != app.builder.deck_id.as_ref()).expect("the mirror");
    let deck = |id: &str| SeriesDeck {
        id: id.into(),
        name: format!("Version {id}"),
        deck: app.builder.deck.clone(),
        first: SidePlan::default(),
        second: SidePlan::default(),
    };
    let me = deck(app.builder.deck_id.as_deref().expect("saved"));
    let kit = app.held::<Effects>().expect("read").kit(app);
    let whole = series::field(app, [&me, &me], None, &kit, &[]);
    assert_eq!(whole.opponents.iter().map(|o| o.deck.id.as_str()).collect::<Vec<_>>(), [mirror.deck_id.as_str()]);
    assert_eq!(series::refusal(&whole), None);
    let without = series::field(app, [&me, &deck(&mirror.deck_id)], Some(&mirror.deck_id), &kit, &[]);
    assert!(without.opponents.is_empty(), "the deck compared with is not faced");
    let bare = GoldfishKit::of(&[], &fx_ref::cards());
    let thin = series::field(app, [&me, &me], None, &bare, &[]);
    let why = format!("The engine plays less than half of {}: write its cards' effects first.", me.name);
    assert_eq!(series::refusal(&thin), Some(why));
}

/// A deck of the web that is a name without cards lost every game to both versions at its whole share, so a real difference was
/// watered down (B1773).
#[test]
fn a_deck_that_is_a_name_without_cards_is_not_played_and_its_share_is_not_counted() {
    let mut w = in_a_web(false);
    let (web, mirror) = {
        let webs = w.hands.app.held::<Webs>().expect("held");
        let web = webs.library().web_of(w.hands.app.builder.deck_id.as_deref()).expect("a web").clone();
        let mirror = web.entries.iter().find(|e| Some(&e.deck_id) != w.hands.app.builder.deck_id.as_ref());
        (web.id.clone(), mirror.expect("the mirror").deck_id.clone())
    };
    let named = |w: &mut Window, name: &str| {
        w.keep(name, name, &[], None);
        app(w).with(|webs: &mut Webs, app| {
            let id = webs.add_from_library(app, &web, name).expect("added");
            webs.share(app, &web, &id, Some(60));
        });
        w.settled();
    };
    named(&mut w, "Example Herons");
    neue_pages::pages::show_compare(app(&mut w), None);
    w.settled();
    w.click("compare:by:1");
    w.click(&format!("compare:out:{SCOUT}"));
    says(&w, "Example Herons is a name without cards, so it is not played.");
    says(&w, "16 matches, 8 each version");
    says(&w, "100% of the field");
    assert!(!w.mentions("60% of the field") && !w.mentions("mostly blanks"), "{:?}", w.said());
    w.click("compare:play");
    says(&w, "Example Herons is a name without cards, so it was not played.");
    says(&w, "0 of 16 matches, search ");
    w.click("compare:stop-matches");
    until(&mut w, "the end", |w| w.hands.app.held::<Series>().is_some_and(|s| s.playing().is_none()));
    // With nothing but names there is nothing to play, and why is said.
    named(&mut w, "Example Moths");
    let _ = app(&mut w).with(|webs: &mut Webs, app| webs.remove(app, &web, &mirror));
    w.settled();
    w.click("compare:another");
    says(&w, "Example Herons and Example Moths are names without cards, so they are not played. Put the deck in a web");
    assert!(w.why_not("compare:play").is_some());
}

#[test]
fn a_series_is_begun_against_the_field_stopped_and_shown_as_it_stands() {
    quick(Duration::from_secs(1), stopped_series);
}

fn stopped_series() -> Duration {
    let mut w = in_a_web(false);
    let ids: Vec<(String, String)> = {
        let webs = w.hands.app.held::<Webs>().expect("held");
        webs.saved().iter().map(|d| (d.entry.id.clone(), d.entry.name.clone())).collect()
    };
    assert!(ids.len() >= 2, "{ids:?}");
    neue_pages::pages::show_compare(app(&mut w), None);
    w.settled();
    w.click("compare:by:1");
    says(&w, "Choose the change, or the deck.");
    w.click(&format!("compare:out:{SCOUT}"));
    says(&w, "The field · Example Open");
    says(&w, "100% of the field");
    says(&w, "16 matches, 8 each version");
    w.click("compare:pairs:1");
    says(&w, "32 matches, 16 each version");
    w.click("compare:pairs:0");
    assert_eq!(w.why_not("compare:play"), None);
    w.click("compare:play");
    says(&w, "No pair of matches played yet.");
    says(&w, "0 of 16 matches, search ");
    let id = w.hands.app.held::<Series>().expect("held").playing().expect("playing").to_string();
    assert!(!w.has("compare:another"));
    let begun = Instant::now();
    w.click("compare:stop-matches");
    until(&mut w, "the end", |w| w.hands.app.held::<Series>().is_some_and(|s| s.playing().is_none()));
    let took = begun.elapsed();
    assert!(w.hands.app.held::<Series>().expect("held").problem.is_none());
    says(&w, "No pair of matches played yet.");
    w.click("compare:another");
    assert!(w.has("compare:play"));
    // A match cut short is not kept.
    assert!(!data(&w).join("duel").join(series_compare::FOLDER).join(format!("{id}.json")).exists());
    took
}

/// `match_request` and `match_results`: Ai's offer stands on the page filled in and plays nothing until the person presses Play,
/// and what is played since the app opened is read back beside what is kept.
#[test]
fn ais_offer_of_a_series_waits_for_the_person() {
    let mut w = in_a_web(false);
    w.go(PageId::Builder);
    let (refused, words) = asked(&mut w, "match_request", &format!(r#"{{"cut":{SCOUT},"copies":2}}"#));
    assert!(!refused && words.contains("presses Play the matches if they want it"), "{words}");
    w.settled();
    says(&w, "The field \u{b7} Example Open");
    says(&w, "16 matches, 8 each version");
    assert!(w.has("compare:play") && w.hands.app.held::<Series>().is_none_or(|s| s.playing().is_none()));
    assert!(!data(&w).join("duel").join(series_compare::FOLDER).exists());
    w.click("compare:play");
    let playing = w.hands.app.held::<Series>().and_then(|s| s.playing().map(String::from)).expect("playing");
    let (_, list) = asked(&mut w, "match_results", "{}");
    assert!(list.starts_with(&format!("- {playing}: ")) && list.contains("(0 of "), "{list}");
    w.click("compare:stop-matches");
    until(&mut w, "the end", |w| w.hands.app.held::<Series>().is_some_and(|s| s.playing().is_none()));
    // Against another deck; the last offer's change is not left on it.
    let other = w.hands.app.held::<Webs>().and_then(|webs| {
        let own = w.hands.app.builder.deck_id.as_ref();
        webs.saved().iter().map(|d| &d.entry.id).find(|id| Some(*id) != own).cloned()
    });
    let other = other.expect("another deck");
    w.go(PageId::Builder);
    assert!(!asked(&mut w, "match_request", &format!(r#"{{"deck_id":"{other}"}}"#)).0);
    w.settled();
    assert!(w.has(&format!("compare:other:{other}")) && !w.has(&format!("compare:out:{SCOUT}")));
}

#[test]
fn every_match_of_a_series_is_kept_as_it_ends() {
    let mut w = in_a_web(true);
    neue_pages::pages::show_compare(app(&mut w), None);
    w.settled();
    w.click("compare:by:1");
    w.click(&format!("compare:out:{PAWN}"));
    assert_eq!(w.why_not("compare:play"), None);
    w.click("compare:play");
    let series = |w: &Window| w.hands.app.held::<Series>().expect("held").playing().map(String::from);
    let id = series(&w).expect("playing");
    let played =
        |w: &Window| w.hands.app.held::<Series>().and_then(|s| s.run(&id).map(series_compare::SeriesRun::played));
    until(&mut w, "two matches", |w| played(w) >= Some(2) || series(w).is_none());
    if series(&w).is_some() {
        w.click("compare:stop-matches");
        until(&mut w, "the end", |w| series(w).is_none());
    }
    let held = w.hands.app.held::<Series>().expect("held");
    assert!(held.problem.is_none(), "{:?}", held.problem);
    let run = held.run(&id).expect("on show").clone();
    let file = data(&w).join("duel").join(series_compare::FOLDER).join(format!("{id}.json"));
    let kept = series_compare::decode(&std::fs::read_to_string(file).expect("kept")).expect("reads");
    assert_eq!(kept, run);
    assert!(run.played() >= 2);
    // What it was of: both versions by name and print, the field's decks and what of each the engine plays.
    assert_eq!(id, format!("s{}", run.at));
    assert_eq!(Some(&run.deck), w.hands.app.builder.deck_id.as_ref());
    assert!(run.name_a != run.name_b && run.print_a != run.print_b && !run.print_b.is_empty());
    assert!(run.label.contains(&w.hands.app.builder.cards.by_id(CardId(PAWN)).expect("one").name), "{}", run.label);
    let of: Vec<&str> = run.coverage.iter().map(|c| c.name.as_str()).collect();
    assert_eq!(of, [run.name_a.as_str(), run.name_b.as_str(), run.opponents[0].name.as_str()]);
    assert_eq!((run.opponents.len(), run.opponents[0].share.to_bits()), (1, 1.0_f64.to_bits()));
    assert!(run.version.starts_with("search-") && !run.strength.is_empty() && run.pairs == 4);
    // Another is not begun while one plays, nor over a finished one's file.
    app(&mut w).with(|s: &mut Series, _| s.stop());
    assert!(!w.hands.app.held::<Series>().expect("held").stopping(), "nothing plays: there is nothing to stop");
    says(&w, &format!("{} of 16 matches, search ", run.played()));
    // Each is the match its seed and its opener give, whoever played it.
    let seeds = neue_core::duel::matches::series::match_series::seeds(4, 1_000_003);
    let matches = run.opponents[0].a.iter().chain(&run.opponents[0].b);
    assert!(matches.clone().all(|m| seeds.contains(&(m.seed, m.opener)) && !m.games.is_empty()));
}

// ---- the keys ---------------------------------------------------------------------------------------------------------

#[test]
fn a_puzzle_is_walked_to_solved_and_opened_by_the_keys() {
    let mut w = at_the_table();
    for name in ["Example first", "Example second"] {
        save(&mut w, "bodies", name);
        w.click("puzzle:count:1");
        w.click("puzzle:save");
        w.go(PageId::Duel);
    }
    w.go(PageId::Mapper);
    w.key("p");
    until(&mut w, "the effects", |w| w.hands.app.held::<neue_pages::effects::Effects>().is_some_and(|e| e.loaded));
    let ids: Vec<String> = puzzles(&w).all().iter().map(|p| p.id.clone()).collect();
    let chosen = |w: &Window| puzzles(w).chosen().expect("one").id.clone();
    assert_eq!(ids.len(), 2);
    w.key("up");
    assert_eq!(chosen(&w), ids[0], "it stands at the first");
    w.key("down");
    assert_eq!(chosen(&w), ids[1]);
    w.key("down");
    assert_eq!(chosen(&w), ids[1], "and at the last");
    // A press on a row chooses it, and lets go of a name being changed on another.
    w.click("mapper:puzzle:rename");
    assert!(w.has("mapper:puzzle:as-it-was"));
    w.click(&format!("mapper:puzzle:row:{}", ids[0]));
    assert!(chosen(&w) == ids[0] && !w.has("mapper:puzzle:as-it-was"));
    w.click(&format!("mapper:puzzle:row:{}", ids[1]));
    // Back puts the choice away, and the newest is on show again.
    w.key("escape");
    assert!(puzzles(&w).selected.is_none());
    w.key("down");
    w.key("r");
    assert_eq!(puzzles(&w).solving(), Some(ids[1].as_str()));
    until(&mut w, "an answer", |w| puzzles(w).solving().is_none());
    w.key("enter");
    let name =
        |w: &Window| w.hands.app.held::<Duels>().expect("held").replay.as_ref().expect("a replay").record.name.clone();
    assert!(name(&w).starts_with("Solved: "), "{}", name(&w));
    w.go(PageId::Mapper);
    w.key("up");
    w.key("enter");
    assert!(name(&w).starts_with("Puzzle: "), "one with no line opens at its position: {}", name(&w));
}

#[test]
fn a_set_is_tested_by_the_keys_and_back_puts_its_line_away() {
    let mut w = desk();
    w.key("t");
    w.key("enter");
    assert!(!mapper(&w).busy(), "there is no set to test");
    let ward = app(&mut w).builder.cards.by_id(CardId(WARD)).expect("the ward").name.clone();
    w.click("mapper:in:card");
    w.typed(&ward);
    w.key("enter");
    w.key("escape");
    w.key("enter");
    assert!(mapper(&w).busy());
    over_with(&mut w);
    let hands = mapper(&w).stress_report(&key(&[WARD])).expect("a report").hands.clone();
    let named: Vec<String> = hands[0].starter.iter().map(i32::to_string).collect();
    w.click(&format!("mapper:stress:hand:{}", named.join(",")));
    assert!(mapper(&w).stress_starter.is_some());
    w.key("escape");
    assert!(mapper(&w).stress_starter.is_none());
    assert_eq!(mapper(&w).tab, Tab::Stress);
}

/// Two versions that cannot be compared answer with why, and with the way to have what is missing written.
#[test]
fn a_comparison_that_is_refused_says_which_cards_are_missing() {
    let mut w = over(Form::Desk, (1920, 1080), 1.0, PageId::Mapper, &[SCOUT, CALL]);
    opened(&mut w);
    let lamp = 900_000_002;
    let began = on(&mut w, |m, app, deck| {
        let mut b = deck.clone();
        let at = b.main.iter().position(|c| *c == SCOUT).expect("a Scout");
        b.main[at] = lamp;
        m.start_compare(app, deck, &b, "Cut 1 Example Scout", &Ask::Any)
    });
    assert!(!began && !mapper(&w).busy());
    let r = mapper(&w).compared().expect("on show").result.clone().expect("an answer");
    assert!(r.guard.is_some_and(|guard| !guard.ok() && guard.unwritten == [lamp]));
    w.key("c");
    says(&w, "Asked: ");
    says(&w, &w.hands.app.builder.cards.by_id(CardId(lamp)).expect("one").name);
    never(&w, "With the change");
    assert!(called(&w, "fx:write:").len() == 1 && !w.has("compare:run"));
    w.click("compare:again");
    assert!(w.has("compare:run"), "it can be changed");
}
