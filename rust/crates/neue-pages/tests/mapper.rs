//! Gameplay Mapper pressed as a window presses it (`MapperPage.kt`): the moments, the library at its densities and as a map, the
//! weights, bounds, cards and presets, the board chosen and its lines, the starters, the keys and the ways back, on the desk
//! and on a phone, at the window's edges too.

mod common;

use common::mapper::{DECK, SCOUT, WRITTEN, app, folder, mapper, on, opened, over, over_with, said, until};
use common::window::Window;
use neue_core::duel::mapper::board_library::BoardLibrary;
use neue_core::duel::mapper::mapper::{self as core, MapperRun, MapperSetup};
use neue_core::duel::mapper::mapper_files::{self, StarterRun};
use neue_core::duel::mapper::mapper_view::Order;
use neue_core::duel::mapper::starter_table;
use neue_core::input::desk_shortcuts::DeskAction;
use neue_pages::builder::Form;
use neue_pages::desk::{Button, Input, Wheel, WheelSystem};
use neue_pages::effects::{Effects, goldfish_deck};
use neue_pages::fingers::FingerPhase;
use neue_pages::mapper::{Mappers, Show, Side, Tab};
use neue_pages::pages::duel::duels::Duels;
use neue_pages::shell::PageId;

use std::sync::OnceLock;

/// The deck's boards going first, mapped once for every test.
fn mapped(w: &Window) -> Side {
    static MAPPED: OnceLock<Side> = OnceLock::new();
    let make = || {
        let app = &w.hands.app;
        let kit = app.held::<Effects>().expect("read").kit(app);
        let deck = goldfish_deck(app);
        let scripts = core::scripts(&deck, &kit);
        let from =
            BoardLibrary { deck_id: DECK.into(), ..BoardLibrary::default() }.rebased(&deck.fingerprint, &scripts);
        let set = starter_table::Settings::default();
        let table = starter_table::run(&deck.main, &deck.extra, &kit, &from, &set).expect("mapped");
        let setup = MapperSetup { hands: 12, budget: 5_000, ..MapperSetup::new(deck.clone()) };
        let (run, library): (MapperRun, _) = core::run_here(&setup, &kit, &table.library, 0).expect("mapped");
        let kept = mapper_files::decode_starters("{}").expect("a table");
        let starters = StarterRun { deck: deck.fingerprint, library: scripts, rows: table.rows, ..kept };
        Side { library, run: Some(run), starters: Some(starters), unreadable: Vec::new() }
    };
    MAPPED.get_or_init(make).clone()
}

/// The page over the deck's boards, or over what `change` leaves of them.
fn page(form: Form, size: (i32, i32), density: f32, change: impl FnOnce(&mut Side)) -> Window {
    let mut w = over(form, size, density, PageId::Mapper, &WRITTEN);
    opened(&mut w);
    let mut kept = mapped(&w);
    change(&mut kept);
    let text = |text: Result<String, _>| text.expect("writes");
    std::fs::create_dir_all(folder(&w)).expect("a folder");
    std::fs::write(folder(&w).join("library.json"), text(kept.library.encode())).expect("written");
    if let Some(run) = &kept.run {
        std::fs::write(folder(&w).join("run.json"), text(run.encode())).expect("written");
    }
    if let Some(table) = &kept.starters {
        std::fs::write(folder(&w).join("starters.json"), text(table.encode())).expect("written");
    }
    on(&mut w, |m, app, _| m.open(app, None));
    w.settled();
    opened(&mut w);
    w.settled();
    w
}

fn desk() -> Window {
    page(Form::Desk, (1920, 1080), 1.0, |_| ())
}

fn phone() -> Window {
    page(Form::Phone { tall: true }, (1080, 2400), 2.625, |_| ())
}

fn says(w: &Window, words: &str) {
    assert!(w.mentions(words), "{words:?} is not in {:#?}", w.said());
}

fn never(w: &Window, words: &str) {
    assert!(!w.mentions(words), "{words:?} is in {:#?}", w.said());
}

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
    w.click("coverage:write");
    says(&w, "Having an effect written is not in this version yet.");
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
