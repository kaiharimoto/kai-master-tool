//! Gameplay Mapper pressed as a window presses it (`MapperPage.kt`): the moments, the library at its densities and as a map, the
//! weights, bounds, cards and presets, the board chosen and its lines, the starters, the keys and the ways back, on the desk
//! and on a phone, at the window's edges too.

use neue_pages_common as common;

use common::ai::called;
use common::mapper::{
    DECK, KNIGHT, LAMP, SCOUT, WARD, WRITTEN, app, desk, folder, mapper, never, on, over, over_with, page, phone, said,
    says, until,
};
use common::window::Window;
use neue_core::ai::playbook::playbook;
use neue_core::duel::mapper::board_library::BoardEntry;
use neue_core::duel::mapper::board_query::{BoardFilter, BoardPreset};
use neue_core::duel::mapper::board_read::BoardCards;
use neue_core::duel::mapper::mapper_lines;
use neue_core::duel::mapper::mapper_view::Order;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_core::model::card::CardId;
use neue_kit::reader::{Does, What};
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input, Wheel, WheelSystem};
use neue_pages::effects::goldfish_deck;
use neue_pages::fingers::FingerPhase;
use neue_pages::mapper::{Mappers, Show, Tab};
use neue_pages::pages::duel::duels::Duels;
use neue_pages::shell::PageId;

/// The keys of the boards in the order on show.
fn order(w: &Window) -> Vec<String> {
    mapper(w).ordered().iter().map(|r| r.entry.key.clone()).collect()
}

fn board(key: &str) -> String {
    format!("mapper:board:{key}")
}

#[test]
fn before_any_board_the_page_is_the_two_runs() {
    let mut w = over(Form::Desk, (1920, 1080), 1.0, PageId::Mapper, &WRITTEN);
    until(&mut w, "the deck's boards", |w| mapper(w).loaded());
    says(&w, "What can this deck make going first?");
    says(&w, "Map the starters");
    assert!(w.has("mapper:starters") && w.has("mapper:run") && w.why_not("mapper:run").is_none());
    w.click("mapper:side:1");
    says(&w, "What can this deck make going second?");
    w.key("g");
    says(&w, "What can this deck make going first?");
    // The hands and the seed are typed where the run is, digits only.
    w.click("mapper:in:hands");
    w.typed("4x");
    assert_eq!(mapper(&w).hands_text.as_deref(), Some("5004"));
    for _ in 0..4 {
        w.key("backspace");
    }
    w.typed("6");
    w.click("mapper:in:seed");
    w.typed("7");
    assert_eq!((mapper(&w).hands(500), mapper(&w).seed()), (6, 17));
    w.click("mapper:run");
    assert!(mapper(&w).busy());
    says(&w, "Mapping dealt hands: ");
    over_with(&mut w);
    let run = mapper(&w).counted().expect("counted").clone();
    assert_eq!((run.hands, run.seed), (6, 17));
    says(&w, "Counted from 6 hands dealt with seed 17");
    assert!(w.has("mapper:dismiss") && !said(&w).is_empty());
    w.click("mapper:dismiss");
    assert!(!w.has("mapper:dismiss"));
}

#[test]
fn a_deck_that_is_not_saved_or_does_not_read_says_so() {
    let mut w = over(Form::Desk, (1920, 1080), 1.0, PageId::Mapper, &WRITTEN);
    app(&mut w).builder.deck_id = None;
    w.settled();
    says(&w, "Nothing to map yet.");
    let (x, y) = w.at("mapper:save-deck");
    w.hands.dispatch(Input::Pressed(x, y, Button::Primary, false));
    assert!(w.hands.dispatch(Input::Released(x, y, Button::Primary)).save, "the window saves the deck");
    neue_pages::library::save_builder(app(&mut w)).expect("saved");
    w.settled();
    until(&mut w, "the deck's boards", |w| mapper(w).loaded());
    assert_eq!(mapper(&w).deck_id(), w.hands.app.builder.deck_id.as_deref());
    says(&w, "What can this deck make going first?");

    let mut w = over(Form::Desk, (1920, 1080), 1.0, PageId::Builder, &WRITTEN);
    std::fs::create_dir_all(folder(&w)).expect("a folder");
    std::fs::write(folder(&w).join("library.json"), "{").expect("written");
    w.go(PageId::Mapper);
    until(&mut w, "the deck's boards", |w| mapper(w).loaded());
    says(&w, "This deck's boards could not be read.");
    says(&w, "library.json was written by a newer version: update the app to read it. Nothing is written over it.");
    assert!(!w.has("mapper:run"));
}

#[test]
fn a_deck_with_no_written_effect_says_why_nothing_runs() {
    let mut w = over(Form::Desk, (1920, 1080), 1.0, PageId::Mapper, &[]);
    until(&mut w, "the deck's boards", |w| mapper(w).loaded());
    let why =
        "None of this deck's cards has a written effect the mapper trusts yet: write some in the Effects app first.";
    says(&w, why);
    assert_eq!(w.why_not("mapper:run").as_deref(), Some(why));
    w.key("r");
    assert!(!mapper(&w).busy());
}

#[test]
fn a_board_is_read_beside_the_list_and_its_line_played() {
    let mut w = desk();
    let keys = order(&w);
    assert!(w.has(&board(&keys[0])), "{:?}", w.said());
    w.click(&board(&keys[1]));
    assert_eq!(mapper(&w).selected.as_ref(), Some(&keys[1]));
    says(&w, "Board 02");
    says(&w, "Against board 01");
    let entry = mapper(&w).ordered()[1].entry.clone();
    let share = mapper(&w).counted().expect("counted").at_least(&entry.traits);
    says(&w, &format!("{} of {} hands", share.hits, share.of));
    // The keys walk the order on show, and stop at its ends.
    w.key("up");
    w.key("up");
    assert_eq!(mapper(&w).selected.as_ref(), Some(&keys[0]));
    w.key("down");
    w.key("down");
    assert_eq!(mapper(&w).selected.as_ref(), Some(&keys[2]));
    w.key("escape");
    assert!(mapper(&w).selected.is_none() && !w.has("mapper:close"));
    w.click(&board(&keys[0]));
    w.click("mapper:close");
    assert!(mapper(&w).selected.is_none());
    w.click(&board(&keys[0]));
    w.click("mapper:play:0");
    until(&mut w, "the line", |w| w.hands.shell.page() == PageId::Duel);
    assert!(w.hands.app.held::<Duels>().is_some_and(|d| d.replay.as_ref().is_some_and(|r| !r.kept)));
}

#[test]
fn a_second_press_soon_after_the_first_plays_the_shortest_line() {
    let mut w = desk();
    // The pointer stays where it is: the list makes room for the board read beside it.
    let at = w.at(&board(&order(&w)[0]));
    w.click_at(at, Button::Primary);
    w.click_at(at, Button::Primary);
    assert!(mapper(&w).opening().is_none(), "two presses far apart are two readings");
    w.hands.clock -= 1_000 - 150;
    w.click_at(at, Button::Primary);
    assert!(mapper(&w).opening().is_some());
    until(&mut w, "the line", |w| w.hands.shell.page() == PageId::Duel);
}

#[test]
fn what_is_asked_orders_the_library_and_what_narrows_it_can_be_taken_off() {
    let mut w = desk();
    let all = order(&w).len();
    says(&w, "Lead with");
    w.click("mapper:ask:4");
    assert_eq!(mapper(&w).query().weights.0.first().map(|(h, _)| h.as_str()), Some("bodies"));
    w.click("mapper:tune");
    says(&w, "Right: more is better. Left: less is.");
    w.click("mapper:weigh:hand:-");
    assert_eq!(mapper(&w).query().weights.0.last(), Some(&("hand".to_string(), -0.5)));
    says(&w, "less ×0.5");
    says(&w, "Your own: ");
    w.click("mapper:weigh:hand:+");
    assert!(mapper(&w).query().weights.0.iter().all(|(h, _)| h != "hand"), "nothing asked is no weight");
    for _ in 0..4 {
        w.click("mapper:weigh:hand:+");
    }
    assert_eq!(w.why_not("mapper:weigh:hand:+").as_deref(), Some("At the most"));
    w.click("mapper:bound:interruptions:+");
    says(&w, "At least 1 interruption");
    let bounded = order(&w).len();
    assert!(bounded < all && bounded > 0);
    says(&w, &format!("{} left out", all - bounded));
    w.click("mapper:off:0");
    assert_eq!(order(&w).len(), all);
    assert_eq!(w.why_not("mapper:bound:interruptions:-").as_deref(), Some("None to remove"));
    w.key("w");
    never(&w, "Right: more is better.");
    // A share is a filter: the boards with at least as much.
    w.click("mapper:show:2");
    let first = mapper(&w).ordered().iter().find(|r| r.entry.traits.interruptions > 0).expect("one").entry.clone();
    on(&mut w, |m, _, _| m.selected = Some(first.key.clone()));
    w.settled();
    w.click(&format!("mapper:atleast:{}", first.key));
    let least = first.traits.interruptions;
    assert!(mapper(&w).ordered().iter().all(|r| r.entry.traits.interruptions >= least));
    assert!(mapper(&w).ordered().iter().any(|r| r.entry.key == first.key));
}

#[test]
fn a_card_on_a_board_asks_for_only_the_boards_with_it_or_without() {
    let mut w = desk();
    let with = mapper(&w).ordered().iter().find(|r| !r.entry.cards.hand.is_empty()).expect("one").entry.clone();
    let card = with.cards.hand[0];
    on(&mut w, |m, _, _| m.selected = Some(with.key.clone()));
    w.settled();
    w.right_click(&format!("mapper:card:{card}"));
    let name = w.hands.app.builder.cards.by_id(neue_core::model::card::CardId(card)).expect("a card").name.clone();
    assert_eq!(w.menu(), [format!("Only boards with {name}"), "Only boards without it".to_string()]);
    w.click("menu:mappercard:with");
    says(&w, &format!("With {name}"));
    let uses = order(&w).len();
    w.right_click(&format!("mapper:card:{card}"));
    w.click("menu:mappercard:without");
    never(&w, &format!("With {name}"));
    says(&w, &format!("Without {name}"));
    assert_eq!(uses + order(&w).len(), mapper(&w).side().library.boards.len());
}

#[test]
fn the_library_is_read_at_three_densities_and_as_a_map() {
    let mut w = desk();
    let boards = mapper(&w).ordered().len();
    let shown = |w: &Window| mapper(w).show(boards, false);
    w.key("equals");
    w.key("equals");
    assert_eq!(shown(&w), Show::Cards);
    w.key("minus");
    assert_eq!(shown(&w), Show::Rows);
    says(&w, "Int");
    w.key("minus");
    assert_eq!(shown(&w), Show::Overview);
    w.click("mapper:show:3");
    says(&w, "A square is every board at that point, larger where there are more; filled where one is unbeaten.");
    // A press on the map reads the first board of the nearest point.
    w.click("mapper:plot:0:0");
    let read = mapper(&w).selected.clone().expect("a board");
    let nearest = |r: &neue_core::duel::mapper::board_query::Ranked| {
        let t = &r.entry.traits;
        t.bodies * t.bodies + t.interruptions * t.interruptions
    };
    let least = mapper(&w).ordered().iter().map(nearest).min();
    assert_eq!(mapper(&w).ordered().iter().find(|r| r.entry.key == read).map(nearest), least);
    w.click("mapper:up");
    w.click("menu:mapperplot:hand");
    assert_eq!(mapper(&w).plot, ("bodies".to_string(), "hand".to_string()));
    w.key("minus");
    assert_ne!(shown(&w), Show::Map, "the map steps back into the list");
    w.key("o");
    assert_eq!(mapper(&w).order, Order::Often);
    w.click("mapper:order:2");
    assert_eq!(mapper(&w).order, Order::Shortest);
}

#[test]
fn only_the_boards_in_sight_are_drawn_and_the_one_the_keys_reach_is() {
    let mut w = desk();
    w.click("mapper:show:2");
    let keys = order(&w);
    let drawn = |w: &Window| keys.iter().filter(|key| w.has(&board(key))).count();
    assert!(drawn(&w) > 0 && drawn(&w) < keys.len(), "{} of {}", drawn(&w), keys.len());
    let last = &keys[keys.len() - 1];
    assert!(!w.has(&board(last)));
    for _ in 0..keys.len() {
        w.key("down");
    }
    w.settled();
    assert_eq!(mapper(&w).selected.as_ref(), Some(last));
    assert!(w.has(&board(last)), "the board the keys reach is brought into sight");
    // The wheel goes back to the top, and no further than the end.
    let at = w.at(&board(last));
    w.point(at);
    for _ in 0..200 {
        w.hands.dispatch(Input::Wheel(Wheel { notches: -5.0, lines: 3.0, system: WheelSystem::Windows, shift: false }));
    }
    w.hands.lay_out();
    assert!(w.has(&board(&keys[0])));
}

#[test]
fn a_preset_is_saved_under_a_name_chosen_and_deleted() {
    let mut w = desk();
    w.key("w");
    w.click("mapper:weigh:negates:+");
    w.click("mapper:name");
    assert_eq!(w.why_not("mapper:name:save").as_deref(), Some("Name it first"));
    w.typed("Lots of negates");
    w.key("enter");
    let id = mapper(&w).query().id.clone();
    assert_eq!(mapper(&w).query().name, "Lots of negates");
    w.click("mapper:preset");
    assert_eq!(w.menu(), ["Your own", "Interruptions", "Lots of negates"]);
    w.click("menu:mapperpreset:default");
    assert_eq!(mapper(&w).query().id, "default");
    assert!(!w.has("mapper:delete"), "the app's own stays");
    w.click("mapper:preset");
    w.click(&format!("menu:mapperpreset:{id}"));
    w.click("mapper:delete");
    assert!(mapper(&w).presets().by_id(&id).is_none());
    w.click("mapper:name");
    w.click("mapper:name:cancel");
    assert!(mapper(&w).naming.is_none() && !w.has("mapper:in:name"));
}

#[test]
fn the_starter_table_reads_a_starter_and_shows_its_boards_alone() {
    let mut w = desk();
    w.key("s");
    assert_eq!(mapper(&w).tab, Tab::Starters);
    let rows = mapper(&w).starter_rows();
    says(&w, &format!("{} starters, ", rows.len()));
    says(&w, "counted exactly over every hand. Singles and pairs only, so at least this.");
    let row = rows.iter().find(|r| r.cards.len() == 2 && !r.ends.is_empty()).expect("a pair").clone();
    let name = format!("mapper:starter:{},{}", row.cards[0], row.cards[1]);
    while !w.has(&name) {
        w.key("down");
        w.hands.app.scrolls.entry("scroll:mapper".into()).and_modify(|y| *y += 200.0).or_insert(200.0);
        w.settled();
    }
    w.click(&name);
    assert_eq!(mapper(&w).starter.as_ref(), Some(&row.cards));
    says(&w, "Its boards in the library");
    w.click("mapper:boards");
    assert_eq!(mapper(&w).tab, Tab::Library);
    assert!(mapper(&w).ordered().iter().all(|r| row.ends.contains(&r.entry.key)));
    says(&w, "Only ");
    w.key("escape");
    assert!(mapper(&w).only.is_none());
    w.key("s");
    w.key("enter");
    assert!(mapper(&w).only.is_some(), "Enter on a starter is its boards");
    w.click("mapper:only");
    assert!(mapper(&w).only.is_none());
    // The best of a starter's boards is read in the library.
    w.key("s");
    let best =
        w.hands.page.presses().iter().find(|(p, _)| p.name.starts_with("mapper:best:")).map(|(p, _)| p.name.clone());
    if let Some(best) = best {
        w.click(&best);
        assert_eq!((mapper(&w).tab, mapper(&w).selected.as_deref()), (Tab::Library, best.strip_prefix("mapper:best:")));
    }
    // The other side is another table, and what was chosen belongs to one.
    w.click("mapper:side:1");
    assert!(mapper(&w).selected.is_none() && mapper(&w).starter.is_none());
    w.key("s");
    says(&w, "What can this deck make going second?");
}

#[test]
fn what_the_engine_cannot_play_is_said_and_shown() {
    let mut w = desk();
    says(&w, "played as inert, so every share is at least what it says.");
    w.click("coverage:which");
    says(&w, "The deck, the inert cards dimmed");
    says(&w, "Most copies first: ");
    w.click(&format!("coverage:card:{SCOUT}"));
    assert_eq!(w.hands.app.desk.viewing.map(|id| id.0), Some(SCOUT));
    w.key("escape");
    assert_eq!(called(&w, "fx:write:pane:").len(), 1);
    w.click("coverage:which");
    never(&w, "The deck, the inert cards dimmed");
}

#[test]
fn a_run_is_said_as_it_goes_and_stopped_by_its_key() {
    let mut w = desk();
    assert!(on(&mut w, |m, app, deck| m.start_hands(app, deck, 2_000, true)));
    w.settled();
    says(&w, "Mapping dealt hands: ");
    assert!(w.has("mapper:stop") && !w.has("mapper:run"), "one run at a time");
    until(&mut w, "a hand", |w| mapper(w).progress().is_some_and(|p| p.done > 0));
    w.hands.dispatch(Input::Key("period", true, false, false));
    w.settled();
    assert!(mapper(&w).stopping());
    assert_eq!(w.why_not("mapper:stop").as_deref(), Some("Stopping"));
    over_with(&mut w);
    let run = mapper(&w).side().run.clone().expect("what was mapped is kept");
    assert!(run.stopped && run.hands < 2_000);
    assert_eq!(said(&w), neue_core::duel::mapper::mapper_report::run(&run));
}

#[test]
fn on_a_phone_a_board_opens_over_the_list_and_back_puts_it_away() {
    let mut w = phone();
    let key = order(&w)[0].clone();
    w.tap(&board(&key));
    says(&w, "The board");
    says(&w, "How to make it");
    assert!(mapper(&w).inspecting);
    w.key("escape");
    never(&w, "How to make it");
    assert!(!mapper(&w).inspecting);
    // The weights are a sheet of their own, with the same presses.
    w.tap("mapper:tune");
    says(&w, "Right: more is better.");
    w.tap("mapper:weigh:bodies:+");
    assert!(mapper(&w).query().weights.0.iter().any(|(h, w)| h == "bodies" && *w > 0.0));
    w.key("escape");
    assert!(!mapper(&w).tuning);
    w.tap("mapper:settings");
    says(&w, "Map again");
    w.tap("mapper:in:hands");
    w.typed("9");
    assert_eq!(mapper(&w).hands_text.as_deref(), Some("1009"));
    w.key("escape");
    w.key("escape");
    assert!(!mapper(&w).run_settings);
    w.tap("mapper:tab:1");
    let row = mapper(&w).starter_rows()[0].clone();
    w.tap(&format!("mapper:starter:{}", row.cards.iter().map(i32::to_string).collect::<Vec<_>>().join(",")));
    says(&w, "The starter");
    w.tap("mapper:boards");
    assert!(mapper(&w).only.is_some());
    never(&w, "The starter");
}

#[test]
fn the_palette_and_the_keys_reach_the_page_from_elsewhere() {
    let mut w = desk();
    w.go(PageId::Builder);
    w.hands.app.run(DeskAction::MapperStarters);
    w.settled();
    assert_eq!((w.hands.shell.page(), mapper(&w).tab), (PageId::Mapper, Tab::Starters));
    w.hands.app.run(DeskAction::MapperTune);
    w.settled();
    assert!(mapper(&w).tuning && mapper(&w).tab == Tab::Library);
    // Another deck on the builder is another library.
    app(&mut w).builder.deck_id = Some("another".into());
    w.settled();
    until(&mut w, "its boards", |w| mapper(w).loaded() && mapper(w).deck_id() == Some("another"));
    says(&w, "What can this deck make going first?");
}

#[test]
fn a_press_at_the_windows_edge_is_the_pages_and_a_finger_scrolls_the_list() {
    let mut w = phone();
    let keys = order(&w);
    let (x, y) = w.at(&board(&keys[0]));
    w.hands.drag((x, y), (x, y - 900.0), 12);
    w.settled();
    assert!(!w.has(&board(&keys[0])) || w.at(&board(&keys[0])).1 < y, "the list moved under the finger");
    assert!(!mapper(&w).inspecting, "a drag reads nothing");
    w.hands.finger(1, FingerPhase::Down, (0.0, 0.0));
    w.hands.finger(1, FingerPhase::Up, (0.0, 0.0));
    let mut w = desk();
    let before = (mapper(&w).selected.clone(), mapper(&w).tab);
    for at in [(0.0, 0.0), (1919.0, 1079.0), (0.0, 1079.0), (1919.0, 540.0)] {
        w.click_at(at, Button::Primary);
        w.click_at(at, Button::Secondary);
    }
    assert_eq!((mapper(&w).selected.clone(), mapper(&w).tab), before);
    assert!(w.hands.app.held::<Mappers>().is_some());
}

#[test]
fn a_line_is_taught_only_when_it_still_plays_and_carries_its_proof() {
    let mut w = desk();
    let entry = mapper(&w).ordered()[0].entry.clone();
    w.click(&board(&entry.key));
    w.click("mapper:teach:0");
    assert!(mapper(&w).opening().is_some());
    until(&mut w, "the lesson", |w| mapper(w).opening().is_none());
    assert_eq!(w.hands.shell.page(), PageId::Mapper, "nothing is opened to watch");
    let file = w.dir.path().join("data").join("ai").join("playbooks").join(format!("{DECK}.json"));
    let read = || playbook::read(Some(&std::fs::read_to_string(&file).expect("kept")), DECK).expect("reads");
    let kept = read();
    assert_eq!(kept.entries.len(), 1, "{:?}", w.said());
    let play = &kept.entries[0];
    let line = &entry.lines[0];
    let check = play.check.as_ref().expect("proven");
    assert_eq!(check.deck, goldfish_deck(&w.hands.app).fingerprint);
    assert_eq!(check.library, mapper(&w).side().library.library);
    assert_eq!((check.tool.as_str(), check.seed, check.first), ("mapper", Some(line.deal.seed), Some(true)));
    assert_eq!(check.entry, playbook::line_print(play));
    assert!(play.end_board.contains("Field: "), "{}", play.end_board);
    // Known already, it is not made again.
    w.click("mapper:teach:0");
    assert!(mapper(&w).opening().is_none());
    says(&w, "already knows this line");
    let boards = mapper(&w).ordered();
    let rest: Vec<_> = boards.iter().map(|r| r.entry.clone()).filter(|e| e.key != entry.key).collect();
    let moves = |e: &BoardEntry| mapper_lines::draft(e, &e.lines[0], &|c| c.to_string()).is_some();
    // A board nothing was played for has nothing to teach.
    let still = rest.iter().find(|e| !moves(e)).expect("one of cards Set alone").clone();
    on(&mut w, |m, app, deck| m.teach(app, &still, &still.lines[0], deck));
    w.settled();
    says(&w, "This board cannot be taught: it is stale, or its line makes no move");
    // One that stops short is not taught, though its hand was dealt and its first moves made.
    let mut short = rest.iter().find(|e| moves(e)).expect("another").clone();
    let step = short.lines[0].steps.last().expect("a step").clone();
    short.lines[0].steps.extend([step.clone(), step]);
    on(&mut w, |m, app, deck| m.teach(app, &short, &short.lines[0], deck));
    until(&mut w, "the lesson", |w| mapper(w).opening().is_none());
    says(&w, "Not taught: the line no longer plays on the deck as it is (");
    assert!(!w.mentions("the hand could not be dealt"));
    assert_eq!(read().entries.len(), 1);
    // One on a deck that no longer holds its card is not taught.
    let other = rest.iter().find(|e| moves(e)).expect("another").clone();
    let gone = other.lines[0].starter()[0];
    app(&mut w).builder.deck.main.retain(|c| c.0 != gone);
    // What the cut breaks is said as it is made.
    w.settled();
    on(&mut w, |m, app, deck| m.teach(app, &other, &other.lines[0], deck));
    until(&mut w, "the refusal", |w| mapper(w).opening().is_none());
    says(&w, "Not taught: the line no longer plays on the deck as it is (");
    assert_eq!(read(), kept);
}

/// Whatever narrows the library stands over it in words, and is taken off by itself.
#[test]
fn each_thing_that_narrows_the_library_is_taken_off_alone() {
    let mut w = desk();
    on(&mut w, |m, _, _| {
        let head = |h: &str, min: Option<f64>, max: Option<f64>| BoardFilter { head: h.into(), min, max };
        m.set_query(BoardPreset {
            filters: vec![
                head("interruptions", Some(0.0), Some(4.0)),
                head("hand", None, Some(5.0)),
                head("bodies", Some(1.0), None),
            ],
            uses: vec![SCOUT, LAMP],
            avoids: vec![KNIGHT, WARD],
            stale: true,
            ..BoardPreset::default_preset()
        });
    });
    w.settled();
    let name = |w: &Window, card: i32| w.hands.app.builder.cards.by_id(CardId(card)).expect("one").name.clone();
    says(&w, ", at most 4");
    says(&w, "At most 5 ");
    for words in [
        "Stale shown".to_string(),
        format!("Without {}", name(&w, KNIGHT)),
        format!("Without {}", name(&w, WARD)),
        format!("With {}", name(&w, SCOUT)),
    ] {
        says(&w, &words);
    }
    let left = |w: &Window| {
        let q = mapper(w).query();
        let heads: Vec<&str> = q.filters.iter().map(|f| f.head.as_str()).collect();
        (heads.join(" "), q.uses.clone(), q.avoids.clone(), q.stale)
    };
    let all = "interruptions hand bodies".to_string();
    w.click("mapper:off:7");
    assert_eq!(left(&w), (all.clone(), vec![SCOUT, LAMP], vec![KNIGHT, WARD], false));
    w.click("mapper:off:6");
    assert_eq!(left(&w), (all.clone(), vec![SCOUT, LAMP], vec![KNIGHT], false));
    w.click("mapper:off:3");
    assert_eq!(left(&w), (all, vec![LAMP], vec![KNIGHT], false));
    w.click("mapper:off:1");
    assert_eq!(left(&w), ("interruptions bodies".into(), vec![LAMP], vec![KNIGHT], false));
    w.click("mapper:off:3");
    w.click("mapper:off:2");
    assert_eq!(left(&w), ("interruptions bodies".into(), vec![], vec![], false));
    // Ai's own question says why it is asked, in the weights, until the person asks another.
    on(&mut w, |m, _, _| {
        let by = "ai".to_string();
        m.set_query(BoardPreset { by, why: "It asks for bodies first.".into(), ..BoardPreset::default_preset() });
    });
    w.settled();
    w.click("mapper:tune");
    says(&w, "It asks for bodies first.");
    w.click("mapper:ask:0");
    never(&w, "It asks for bodies first.");
}

/// A board of before the deck changed says so, and what stands on it is read whole: its zones, what is under a card, its life.
#[test]
fn a_stale_board_says_what_it_is_and_every_zone_is_read() {
    let mut w = page(Form::Desk, (1920, 3000), 1.0, |_| ());
    let mut side = mapper(&w).side().clone();
    let best = mapper(&w).ordered()[0].entry.key.clone();
    let entry = side.library.boards.iter_mut().find(|b| b.key == best).expect("one");
    entry.stale = true;
    entry.lines.clear();
    entry.starters = (0..9).map(|k| vec![SCOUT, k]).collect();
    entry.cards = BoardCards {
        monsters: vec![SCOUT, 0],
        set_monsters: vec![KNIGHT],
        spells: vec![LAMP],
        set: vec![WARD, WARD],
        hand: vec![LAMP],
        gy: vec![SCOUT, SCOUT, SCOUT],
        banished: vec![KNIGHT],
        under: vec![format!("{SCOUT}:{LAMP}+{WARD}"), "none:1".into(), format!("{KNIGHT}:")],
        lp: 7_500,
        tokens: vec!["Example Token".into()],
    };
    on(&mut w, |m, _, deck| m.give(deck, side));
    w.settled();
    assert!(!order(&w).contains(&best), "one of before is not listed");
    w.click("mapper:tune");
    w.click("mapper:stale");
    let deck = goldfish_deck(&w.hands.app).main;
    assert!(w.has("mapper:check") && !deck.is_empty(), "and every line can be played again");
    on(&mut w, |m, _, _| m.selected = Some(best.clone()));
    w.settled();
    says(&w, "The deck or its effects changed since a run reached this board.");
    says(&w, "No line found on the deck as it is: it was found on another version of the deck.");
    assert!(!w.has("mapper:play:0") && !w.has("mapper:teach:0"));
    let name = |card: i32| w.hands.app.builder.cards.by_id(CardId(card)).expect("one").name.clone();
    for words in [
        "Monsters \u{b7} 3".to_string(),
        "Spells and Traps \u{b7} 3".into(),
        "Hand \u{b7} 1".into(),
        "GY \u{b7} 3".into(),
        "Banished \u{b7} 1".into(),
        format!("Under {}: {}, {}", name(SCOUT), name(LAMP), name(WARD)),
        "7500 LP left".into(),
        "Starters that reach it".into(),
    ] {
        says(&w, &words);
    }
    never(&w, &format!("Under {}: ", name(KNIGHT)));
    assert!(w.said().iter().any(|s| s.starts_with("and ") && s.ends_with(" more")), "{:?}", w.said());
}

/// Another seed at a press, the order from its menu on a phone, a name kept by its press, and the ways back out of each.
#[test]
fn the_rest_of_the_page_s_presses_do_what_they_say() {
    let mut w = over(Form::Desk, (1920, 1080), 1.0, PageId::Mapper, &WRITTEN);
    until(&mut w, "the deck's boards", |w| mapper(w).loaded());
    let seed = mapper(&w).seed();
    w.click("mapper:reroll");
    assert!(mapper(&w).seed() != seed && mapper(&w).seed() > 0);

    let mut w = desk();
    w.key("w");
    assert!(mapper(&w).tuning);
    w.click("mapper:name");
    w.typed(&"n".repeat(70));
    assert_eq!(mapper(&w).naming.as_ref().map(String::len), Some(60));
    w.click("mapper:name:save");
    let kept = mapper(&w).query().clone();
    assert_eq!((kept.name.len(), mapper(&w).naming.is_none()), (60, true));
    // Its own name is there to be changed, and showing boards of before is a question of the person's own.
    w.click("mapper:name");
    assert_eq!(mapper(&w).naming.as_deref(), Some(&*kept.name));
    w.click("mapper:name:cancel");
    w.click("mapper:stale");
    assert!(mapper(&w).query().stale && mapper(&w).query().id.is_empty() && mapper(&w).query().name.is_empty());
    w.click("mapper:stale");
    assert!(!mapper(&w).query().stale);
    w.key("escape");
    assert!(!mapper(&w).tuning, "Back folds the weights away");
    // A starter is put away by Back too, on its own tab alone.
    w.key("s");
    w.key("down");
    assert!(mapper(&w).starter.is_some());
    w.key("l");
    w.key("escape");
    assert!(mapper(&w).starter.is_some(), "it is another tab's");
    w.key("s");
    w.key("escape");
    assert!(mapper(&w).starter.is_none() && mapper(&w).tab == Tab::Starters);
    // Measured without: what it asks is what the library asks for first.
    w.click("mapper:measure");
    let without = mapper(&w).without().expect("on show").clone();
    assert!(mapper(&w).busy() && without.rows.is_empty() && !without.ask.is_empty());
    on(&mut w, |m, _, _| m.stop());
    over_with(&mut w);
    says(&w, "Measured ");

    let mut w = phone();
    let was = mapper(&w).order;
    let pressed: Vec<String> = w.hands.page.presses().iter().map(|(p, _)| p.name.clone()).collect();
    assert!(pressed.iter().any(|p| p == "mapper:order:"), "{pressed:?}");
    w.tap("mapper:order:");
    let rows = w.menu();
    assert_eq!(rows.len(), Order::ENTRIES.len());
    let other = Order::ENTRIES.iter().find(|o| **o != was).expect("another");
    assert_eq!(w.chosen(), [was.words()]);
    w.tap(&format!("menu:mapperorder:{}", other.words()));
    assert_eq!(mapper(&w).order, *other);
}

/// From another page the palette's rows turn to this one and do what they say; Stop is among them only while a run goes on.
#[test]
fn the_palette_s_rows_begin_and_end_a_run() {
    let mut w = over(Form::Desk, (1920, 1080), 1.0, PageId::Mapper, &WRITTEN);
    until(&mut w, "the deck's boards", |w| mapper(w).loaded());
    let asks = |w: &mut Window, words: &str| {
        w.go(PageId::Builder);
        w.hands.dispatch(Input::Key("k", true, false, false));
        w.typed(words);
        w.key("enter");
        w.settled();
        if w.hands.app.palette.is_some() {
            w.key("escape");
        }
    };
    asks(&mut w, "Stop the run, what it mapped kept");
    assert_eq!(w.hands.shell.page(), PageId::Builder, "nothing runs: there is no such row");
    asks(&mut w, "Going first, or going second");
    assert!(!mapper(&w).first);
    asks(&mut w, "Map the starter table");
    assert!(mapper(&w).busy() && w.hands.shell.page() == PageId::Mapper);
    asks(&mut w, "Stop the run, what it mapped kept");
    assert!(mapper(&w).stopping() || !mapper(&w).busy());
    over_with(&mut w);
    asks(&mut w, "Deal hands and map them");
    assert!(mapper(&w).busy());
    w.click("mapper:stop");
    over_with(&mut w);
    // With a board of before in it, every line can be played again.
    let mut w = desk();
    let mut side = mapper(&w).side().clone();
    side.library.boards[0].stale = true;
    on(&mut w, |m, _, deck| m.give(deck, side));
    w.settled();
    w.click("mapper:tune");
    w.click("mapper:check");
    assert!(mapper(&w).busy());
    over_with(&mut w);
    assert!(said(&w).starts_with("Played every line again: "), "{}", said(&w));
}

/// Turned upright, what was open beside the list is over it, and turned back it is beside it again, once each (B956).
#[test]
fn a_tablet_turned_keeps_what_was_open_once() {
    let mut w = page(Form::Tablet, (1280, 800), 1.0, |_| ());
    let shown = |w: &Window| called(w, "mapper:weigh:bodies:+").len();
    let turn = |w: &mut Window, size: (i32, i32)| {
        w.hands.size = size;
        w.settled();
    };
    w.click("mapper:tab:0");
    w.click("mapper:tune");
    assert_eq!((shown(&w), w.hands.app.dialog_open()), (1, false), "beside");
    turn(&mut w, (800, 1280));
    assert_eq!((shown(&w), w.hands.app.dialog_open()), (1, true), "over");
    w.key("escape");
    assert_eq!((shown(&w), mapper(&w).tuning, w.hands.app.dialog_open()), (0, false, false), "put away");
    w.click("mapper:tune");
    assert_eq!((shown(&w), w.hands.app.dialog_open()), (1, true), "at the first press");
    turn(&mut w, (1280, 800));
    assert_eq!((shown(&w), w.hands.app.dialog_open(), mapper(&w).tuning), (1, false, true), "beside again");
    w.click("mapper:tune");
    w.click("mapper:settings");
    turn(&mut w, (800, 1280));
    assert!(w.hands.app.dialog_open() && called(&w, "mapper:in:hands").len() == 1);
    turn(&mut w, (1280, 800));
    assert!(!w.hands.app.dialog_open() && called(&w, "mapper:in:hands").len() == 1);
    w.click("mapper:settings");
    // A board's own pane, too.
    turn(&mut w, (800, 1280));
    let key = order(&w)[0].clone();
    w.click(&board(&key));
    assert!(w.hands.app.dialog_open());
    turn(&mut w, (1280, 800));
    assert!(!w.hands.app.dialog_open() && mapper(&w).selected.is_some());
    says(&w, "How to make it");
}

/// Each board is one button to somebody who hears the page, the word on an unbeaten one a part of it.
#[test]
fn every_board_is_a_button_to_a_screen_reader() {
    let w = desk();
    says(&w, "Unbeaten");
    let page = w.hands.page.said();
    let shown: Vec<String> =
        order(&w).iter().map(|key| board(key)).filter(|name| called(&w, name).len() == 1).collect();
    assert!(!shown.is_empty());
    for name in shown {
        let told = page.all().into_iter().find(|said| said.does == Does::Press(name.clone()));
        assert!(told.is_some_and(|said| said.what == What::Button && !said.name.is_empty()), "{name} is not told");
    }
}
