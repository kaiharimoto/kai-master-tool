//! Gameplay Mapper's holder: its runs off the frame's thread, what they keep when they are stopped, and the files that are left
//! alone.

use neue_pages_common as common;

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::mapper::{
    DECK, KNIGHT, LAMP, SCOUT, SNARE, WARD, WRITTEN, app, asked, asking, came, folder, mapper, on, opened, over,
    over_with, said, until,
};
use common::place::{meets, synced};
use common::quick::quick;
use common::window::Window;
use neue_core::ai::lint::claim;
use neue_core::ai::lint::rule::{self, Mistake, Rule, Rules, Says};
use neue_core::ai::playbook::playbook::{self, Playbook, line_print};
use neue_core::duel::effects::fx_ref;
use neue_core::duel::effects::goldfish::kit;
use neue_core::duel::mapper::board_library::{self, BoardEntry, BoardLibrary};
use neue_core::duel::mapper::board_query::BoardPreset;
use neue_core::duel::mapper::board_read::BoardTraits;
use neue_core::duel::mapper::compare::ablation::{self, Copies};
use neue_core::duel::mapper::compare::version_compare::MapCache;
use neue_core::duel::mapper::map_work::Crew;
use neue_core::duel::mapper::mapper::{self as core, MapperSetup};
use neue_core::duel::mapper::mapper_files::{self, MapperPresets};
use neue_core::duel::mapper::starter_table;
use neue_core::duel::mapper::stress::stress_suite::{self, StressSet, StressSuite};
use neue_core::duel::mapper::{board_query, mapper_report};
use neue_pages::builder::Form;
use neue_pages::desk::Input;
use neue_pages::effects::goldfish_deck;
use neue_pages::mapper::runs::{Ask, Kind, RUN_BUDGET};
use neue_pages::pages::duel::duels::Duels;
use neue_pages::shell::PageId;
use neue_pages::tools::Waiting;
use serde_json::{Value, json};

const FIRST: &str = "library.json";

fn desk() -> Window {
    let mut w = over(Form::Desk, (1920, 1080), 1.0, PageId::Builder, &WRITTEN);
    opened(&mut w);
    w
}

fn starters(w: &mut Window) {
    assert!(on(w, |m, app, deck| m.start_starters(app, deck, true)), "{}", said(w));
    over_with(w);
}

fn hands(w: &mut Window, n: i32) {
    assert!(on(w, |m, app, deck| m.start_hands(app, deck, n, true)), "{}", said(w));
    over_with(w);
}

fn kept(w: &Window, name: &str) -> String {
    std::fs::read_to_string(folder(w).join(name)).unwrap_or_default()
}

fn library(w: &Window) -> BoardLibrary {
    board_library::decode(&kept(w, FIRST)).expect("a library")
}

#[test]
fn the_starter_table_and_dealt_hands_are_the_core_s_own_written_and_read_back() {
    let mut w = desk();
    starters(&mut w);
    let own = {
        let deck = goldfish_deck(app(&mut w));
        let set = starter_table::Settings::default();
        let from = BoardLibrary { deck_id: DECK.into(), ..BoardLibrary::default() };
        let kit = w.hands.app.held::<neue_pages::effects::Effects>().expect("read").kit(&w.hands.app);
        let from = from.rebased(&deck.fingerprint, &core::scripts(&deck, &kit));
        let table = starter_table::run(&deck.main, &deck.extra, &kit, &from, &set).expect("mapped");
        let setup = MapperSetup { hands: 8, budget: RUN_BUDGET, ..MapperSetup::new(deck) };
        let (run, library) = core::run_here(&setup, &kit, &table.library, 0).expect("mapped");
        (table, run, library)
    };
    let boards = |l: &BoardLibrary| l.boards.iter().map(|b| (b.key.clone(), b.stale)).collect::<Vec<_>>();
    assert_eq!(boards(&mapper(&w).side().library), boards(&own.0.library));
    assert_eq!(
        said(&w),
        format!("Mapped {0} of {0} starters: {1} boards in the library.", own.0.rows.len(), own.0.library.boards.len())
    );
    let rows = &mapper(&w).side().starters.as_ref().expect("a table").rows;
    assert_eq!(*rows, own.0.rows);
    let most: Vec<usize> = mapper(&w).starter_rows().iter().map(|r| r.ends.len()).collect();
    assert!(most.windows(2).all(|p| p[0] >= p[1]) && most[0] > 0, "{most:?}");
    assert!(mapper(&w).counted().is_none(), "no hands are counted yet");

    hands(&mut w, 8);
    let run = mapper(&w).counted().expect("counted on this library").clone();
    assert_eq!((run.hands, &run.parts, &run.traits), (8, &own.1.parts, &own.1.traits));
    assert_eq!(boards(&mapper(&w).side().library), boards(&own.2));
    assert_eq!(said(&w), mapper_report::run(&run));
    let every = BoardEntry { traits: BoardTraits::default(), ..mapper(&w).side().library.boards[0].clone() };
    assert_eq!(mapper(&w).share_of(&every), Some(1.0), "every hand makes at least nothing");

    // The next launch reads the same.
    let side = mapper(&w).side().clone();
    let mut again = over(Form::Desk, (1920, 1080), 1.0, PageId::Builder, &WRITTEN);
    std::fs::create_dir_all(folder(&again)).expect("a folder");
    for name in [FIRST, "run.json", "starters.json"] {
        std::fs::write(folder(&again).join(name), kept(&w, name)).expect("written");
    }
    opened(&mut again);
    let read = mapper(&again).side();
    assert_eq!((&read.library, &read.run, &read.starters), (&side.library, &side.run, &side.starters));
    assert!(read.unreadable.is_empty());
}

#[test]
fn a_run_stopped_half_way_keeps_what_it_mapped_and_says_how_far_it_got() {
    quick(Duration::from_secs(5), || {
        // Every card written: a run of many seconds.
        let all: Vec<i32> = fx_ref::all_scripts().iter().map(|s| s.card).collect();
        let mut w = over(Form::Desk, (1920, 1080), 1.0, PageId::Builder, &all);
        opened(&mut w);
        assert!(on(&mut w, |m, app, deck| m.start_starters(app, deck, true)), "{}", said(&w));
        assert_eq!(mapper(&w).running().map(|r| r.kind), Some(Kind::Starters));
        assert!(neue_pages::mapper::runs_now(app(&mut w)), "a Keep that needs the engine waits");
        // Another cannot begin meanwhile, and says why.
        assert!(!on(&mut w, |m, app, deck| m.start_hands(app, deck, 5, true)));
        assert_eq!(said(&w), "Mapping the starters already.");
        until(&mut w, "a starter mapped", |w| mapper(w).progress().is_some_and(|p| p.done > 0));
        let asked = Instant::now();
        on(&mut w, |m, _, _| m.stop());
        assert!(mapper(&w).stopping());
        over_with(&mut w);
        // It stops between two engine moves.
        let took = asked.elapsed();
        let table = mapper(&w).side().starters.clone().expect("what was mapped is kept");
        let progress = mapper(&w).progress().expect("how far it got");
        assert!(table.stopped && !table.rows.is_empty() && table.rows.len() < progress.total);
        let begins = format!("Mapped {} of {} starters: ", table.rows.len(), progress.total);
        assert!(said(&w).starts_with(&begins), "{}", said(&w));
        assert!(said(&w).ends_with(" Stopped before the end; what was mapped is kept."), "{}", said(&w));
        assert_eq!(library(&w), mapper(&w).side().library);
        assert_eq!(mapper_files::decode_starters(&kept(&w, "starters.json")), Some(table));
        took
    });
}

/// What `FileToChange` says of a small file of the deck that this version cannot read.
fn held(name: &str) -> String {
    format!(
        "effects/mapper/{DECK}/{name} is there but this version of Neue cannot read what it says, so nothing was written and \
         it is as it was. A newer version may have written it: update Neue. If it is damaged, put it back from a backup."
    )
}

/// A preset and a set are put with what their files hold now, not what they held as the deck was opened; and one that did not
/// read then is asked for again.
#[test]
fn a_preset_and_a_set_are_put_with_what_their_files_hold_now() {
    let mut w = over(Form::Desk, (1920, 1080), 1.0, PageId::Builder, &WRITTEN);
    std::fs::create_dir_all(folder(&w)).expect("a folder");
    std::fs::write(folder(&w).join("presets.json"), "{").expect("written");
    opened(&mut w);
    assert!(!on(&mut w, |m, _, _| m.save_preset("Mine")));
    let theirs = BoardPreset { id: "p1".into(), name: "Theirs".into(), ..BoardPreset::default_preset() };
    let presets = MapperPresets::default().put(theirs);
    std::fs::write(folder(&w).join("presets.json"), presets.encode().expect("writes")).expect("written");
    let suite = StressSuite::default().put(&StressSet::new(vec![SCOUT]));
    std::fs::write(folder(&w).join("suite.json"), suite.encode().expect("writes")).expect("written");
    assert!(on(&mut w, |m, _, _| m.save_preset("Mine")), "{}", said(&w));
    assert!(on(&mut w, |m, _, _| m.put_set(&StressSet::new(vec![WARD]))), "{}", said(&w));
    let presets = mapper_files::decode_presets(&kept(&w, "presets.json")).expect("reads");
    assert_eq!(presets.presets.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["Theirs", "Mine"]);
    let suite = stress_suite::decode(&kept(&w, "suite.json")).expect("reads");
    assert_eq!(suite.sets.iter().map(|s| s.cards.clone()).collect::<Vec<_>>(), [vec![SCOUT], vec![WARD]]);
}

#[test]
fn a_file_that_does_not_read_refuses_every_run_of_its_side_and_is_left_as_it_is() {
    let mut w = over(Form::Desk, (1920, 1080), 1.0, PageId::Builder, &WRITTEN);
    std::fs::create_dir_all(folder(&w)).expect("a folder");
    let broken = "{\"boards\": 7";
    for name in [FIRST, "presets.json", "suite.json"] {
        std::fs::write(folder(&w).join(name), broken).expect("written");
    }
    opened(&mut w);
    assert_eq!(mapper(&w).side().unreadable, [FIRST]);
    let why = "library.json could not be read by this version, so nothing is written over it. Update the app to map this deck.";
    assert!(!on(&mut w, |m, app, deck| m.start_hands(app, deck, 5, true)));
    assert_eq!(said(&w), why);
    assert!(!on(&mut w, |m, app, deck| m.start_starters(app, deck, true)));
    assert!(!on(&mut w, |m, app, deck| m.start_check(app, deck, true)));
    assert_eq!(said(&w), "library.json could not be read; nothing is written over it.");
    // Nor is a preset or a set kept over one that does not.
    assert!(!on(&mut w, |m, _, _| m.save_preset("Mine")));
    assert_eq!(said(&w), held("presets.json"));
    assert!(!on(&mut w, |m, _, _| m.put_set(&StressSet::new(vec![WARD]))));
    assert_eq!(said(&w), held("suite.json"));
    on(&mut w, |m, _, _| m.choose_preset("default"));
    assert!(!on(&mut w, |m, _, _| m.delete_preset("default")));
    // Going second is another file, and maps.
    assert!(on(&mut w, |m, app, deck| m.start_hands(app, deck, 4, false)), "{}", said(&w));
    over_with(&mut w);
    assert!(board_library::decode(&kept(&w, "library-2nd.json")).is_some_and(|l| !l.first && !l.boards.is_empty()));
    for name in [FIRST, "presets.json", "suite.json"] {
        assert_eq!(kept(&w, name), broken, "{name}");
    }
}

#[test]
fn a_preset_and_a_set_that_cannot_be_written_are_not_shown_as_kept() {
    let mut w = desk();
    assert!(on(&mut w, |m, _, _| m.save_preset("Mine")), "{}", said(&w));
    let (presets, suite) = (mapper(&w).presets().clone(), mapper(&w).suite().clone());
    // The deck's folder is gone, and a file stands where it was: nothing can be written there.
    std::fs::remove_dir_all(folder(&w)).expect("gone");
    std::fs::write(folder(&w), "in the way").expect("written");
    let why = "That could not be written just now (is the disk full?), so it was not kept. Try again in a moment.";
    assert!(!on(&mut w, |m, _, _| m.save_preset("Another")));
    assert_eq!(said(&w), why);
    on(&mut w, |m, _, _| m.said = None);
    assert!(!on(&mut w, |m, _, _| m.put_set(&StressSet::new(vec![WARD]))));
    assert_eq!(said(&w), why);
    assert_eq!((mapper(&w).presets(), mapper(&w).suite()), (&presets, &suite));
}

#[test]
fn a_library_that_changed_while_a_run_went_on_is_added_to_and_never_written_over() {
    let mut w = desk();
    starters(&mut w);
    let mine = library(&w);
    // Another device's file, brought by a sync the page has not read yet: one board of ours and one of its own.
    let own = BoardEntry { key: "zz-their-board".into(), ..mine.boards[0].clone() };
    let theirs = BoardLibrary { boards: vec![mine.boards[0].clone(), own], ..mine.clone() };
    std::fs::write(folder(&w).join(FIRST), theirs.encode().expect("writes")).expect("written");
    hands(&mut w, 5);
    let both = library(&w);
    assert!(both.by_key("zz-their-board").is_some(), "theirs stays");
    assert!(mine.boards.iter().all(|b| both.by_key(&b.key).is_some()), "ours stay");
    assert_eq!(both, mapper(&w).side().library);
    // One that stops reading meanwhile is left, and what was mapped is on the page.
    std::fs::write(folder(&w).join(FIRST), "not a library").expect("written");
    hands(&mut w, 6);
    assert_eq!(kept(&w, FIRST), "not a library");
    assert_eq!(said(&w), format!("The run failed: {}", held(FIRST)));
    assert_eq!(mapper(&w).side().run.as_ref().map(|r| r.hands), Some(6));
}

#[test]
fn files_read_again_after_a_sync_are_put_together_with_what_is_held() {
    let mut w = desk();
    starters(&mut w);
    let mine = library(&w);
    let own = BoardEntry { key: "zz-their-board".into(), ..mine.boards[0].clone() };
    let theirs = BoardLibrary { boards: vec![own], ..mine.clone() };
    std::fs::write(folder(&w).join(FIRST), theirs.encode().expect("writes")).expect("written");
    on(&mut w, |m, app, _| m.reload(app));
    until(&mut w, "both", |w| mapper(w).side().library.by_key("zz-their-board").is_some());
    assert!(mine.boards.iter().all(|b| mapper(&w).side().library.by_key(&b.key).is_some()));
    assert_eq!(library(&w), mapper(&w).side().library, "and written back");
}

#[test]
fn what_is_kept_while_the_files_are_read_again_stands() {
    let mut w = desk();
    starters(&mut w);
    on(&mut w, |m, app, _| m.reload(app));
    // They are read, and nobody has taken them in yet.
    std::thread::sleep(Duration::from_millis(500));
    assert!(on(&mut w, |m, _, _| m.save_preset("Mine") && m.put_set(&StressSet::new(vec![WARD]))));
    until(&mut w, "the files", |w| !mapper(w).is_reading());
    let here = |w: &Window| (mapper(w).presets().presets.len(), mapper(w).suite().sets.len());
    assert_eq!(here(&w), (1, 1), "what was read before them does not take their place");
    // One that came for a run's deck is read once the run is over, and nothing here is kept over it.
    let theirs = BoardPreset { id: "p-theirs".into(), name: "Theirs".into(), ..BoardPreset::default_preset() };
    let both = mapper(&w).presets().put(theirs);
    assert!(on(&mut w, |m, app, deck| m.start_hands(app, deck, 5, true)), "{}", said(&w));
    std::fs::write(folder(&w).join("presets.json"), both.encode().expect("writes")).expect("written");
    on(&mut w, |m, app, _| m.reload(app));
    over_with(&mut w);
    until(&mut w, "theirs", |w| here(w) == (2, 1));
    let counted = |w: &Window| mapper(w).side().run.as_ref().map(|r| r.hands);
    assert_eq!(counted(&w), Some(5), "and the run's own stands");
    starters(&mut w);
    assert_eq!(counted(&w), Some(5), "as it does over the starters mapped again");
    // One that came and does not read is left, whatever is held here.
    std::fs::write(folder(&w).join(FIRST), "not a library").expect("written");
    on(&mut w, |m, app, _| m.reload(app));
    until(&mut w, "the files", |w| !mapper(w).is_reading());
    assert_eq!((kept(&w, FIRST).as_str(), &*mapper(&w).side().unreadable), ("not a library", &[FIRST.to_string()][..]));
}

#[test]
fn a_deck_deleted_while_its_files_are_read_again_gets_nothing_back() {
    let mut w = desk();
    starters(&mut w);
    let one = BoardLibrary { boards: Vec::new(), ..library(&w) };
    std::fs::write(folder(&w).join(FIRST), one.encode().expect("writes")).expect("written");
    on(&mut w, |m, app, _| {
        m.reload(app);
        m.forget_deck(DECK);
    });
    std::thread::sleep(Duration::from_millis(500));
    w.hands.dispatch(Input::Tick);
    assert!(!folder(&w).join(FIRST).exists());
}

#[test]
fn a_network_that_cannot_be_looked_at_leaves_the_order_written_by_hand() {
    let mut w = desk();
    on(&mut w, |m, _, _| m.priors = Some(Arc::new(|_, _| panic!("the ladder could not be read"))));
    starters(&mut w);
    assert!(said(&w).ends_with("Mapped in the hand-written order: the network could not be read."), "{}", said(&w));
    assert!(!mapper(&w).side().library.boards.is_empty());
}

#[test]
fn a_run_whose_parts_name_a_board_it_does_not_hold_is_counted_without_it() {
    let mut w = desk();
    hands(&mut w, 5);
    let mut run = mapper(&w).side().run.clone().expect("a run");
    let was = run.reaching(&|_| true);
    run.parts.iter_mut().for_each(|part| part.ends.push(9_999));
    assert_eq!((run.reaching(&|_| true), run.reaching(&|_| false)), (was, 0));
}

#[test]
fn every_refusal_is_said() {
    let mut w = over(Form::Desk, (1920, 1080), 1.0, PageId::Builder, &[]);
    assert!(!on(&mut w, |m, app, deck| m.start_hands(app, deck, 5, true)));
    assert_eq!(said(&w), "The deck's boards are still being read.");
    opened(&mut w);
    assert!(!on(&mut w, |m, app, deck| m.start_starters(app, deck, true)));
    let none =
        "None of this deck's cards has a written effect the mapper trusts yet: write some in the Effects app first.";
    assert_eq!(said(&w), none);
    assert!(!on(&mut w, |m, app, deck| m.start_without(app, deck, &Ask::Any)));
    assert_eq!(said(&w), "None of this deck's cards has a written effect the mapper trusts yet.");
    assert!(!on(&mut w, |m, app, deck| m.start_ratios(app, deck, Vec::new(), &Ask::Any, None, 400)));
    assert_eq!(said(&w), "No swap to compare: the engine has no card below its limit, or only one card.");
    assert!(!on(&mut w, |m, app, deck| m.start_check(app, deck, true)), "no board to play again");
    app(&mut w).builder.deck_id = None;
    assert!(!on(&mut w, |m, app, deck| m.start_hands(app, deck, 5, true)));
    assert_eq!(said(&w), "Save the deck first: its boards are kept with it.");
    assert!(!on(&mut w, |m, app, deck| m.start_check(app, deck, true)));
    assert_eq!(said(&w), "Save the deck first.");

    let mut w = desk();
    let set = StressSet::new(vec![WARD, KNIGHT]);
    assert!(!on(&mut w, |m, app, deck| m.start_stress(app, deck, &set, &[])));
    let name = fx_ref::cards().iter().find(|c| c.id.0 == KNIGHT).expect("a card").name.clone();
    assert_eq!(
        said(&w),
        format!("Not written yet: {name}. A card with no written effect cannot answer, so nothing was tested.")
    );
}

#[test]
fn a_set_is_held_against_the_boards_and_what_they_keep_is_written() {
    let mut w = desk();
    starters(&mut w);
    let set = StressSet::new(vec![WARD]);
    assert!(on(&mut w, |m, _, _| m.put_set(&set)));
    assert_eq!(mapper(&w).shown_set().map(StressSet::key), Some(set.key()));
    assert_eq!(stress_suite::decode(&kept(&w, "suite.json")).as_ref(), Some(mapper(&w).suite()));
    let boards: Vec<String> = mapper(&w).ordered().iter().map(|r| r.entry.key.clone()).collect();
    assert!(on(&mut w, |m, app, deck| m.start_stress(app, deck, &set, &boards)), "{}", said(&w));
    over_with(&mut w);
    let report = mapper(&w).stress_report(&set.key()).expect("a report");
    assert!(report.tested > 0 && !report.hands.is_empty() && !report.stopped);
    let begins = format!(
        "Stress tested {} boards ({} settled) and {} starters: ",
        report.tested,
        report.settled,
        report.hands.len()
    );
    assert!(said(&w).starts_with(&begins) && said(&w).ends_with(" engine moves."), "{}", said(&w));
    let measured = |l: &BoardLibrary| l.boards.iter().filter(|b| b.traits.through.contains_key(&set.key())).count();
    assert_eq!(measured(&library(&w)), report.settled as usize);
    assert_eq!(library(&w), mapper(&w).side().library);
    // A report that comes once another deck is open is not that deck's.
    assert!(on(&mut w, |m, app, deck| m.start_stress(app, deck, &set, &boards)), "{}", said(&w));
    on(&mut w, |m, app, _| m.open(app, Some("another")));
    over_with(&mut w);
    assert!(mapper(&w).stress_report(&set.key()).is_none());
    opened(&mut w);
    assert!(on(&mut w, |m, _, _| m.remove_set(&set.key())));
    assert!(mapper(&w).shown_set().is_none());
}

#[test]
fn every_line_is_played_again_on_the_deck_as_it_is() {
    let mut w = desk();
    starters(&mut w);
    let all = mapper(&w).side().library.boards.len();
    // The same deck in another order plays the same; one with a starter cut does not.
    app(&mut w).builder.deck.main.retain(|c| c.0 != SCOUT);
    assert!(on(&mut w, |m, app, deck| m.start_check(app, deck, true)));
    over_with(&mut w);
    let live = mapper(&w).side().library.boards.iter().filter(|b| !b.stale).count();
    assert!(live < all, "{live} of {all}");
    assert_eq!(said(&w), format!("Played every line again: {live} of {all} boards still land on the deck as it is."));
    assert_eq!(library(&w), mapper(&w).side().library);
}

#[test]
fn a_kept_line_opens_as_a_replay_that_is_not_kept() {
    let mut w = desk();
    starters(&mut w);
    let library = &mapper(&w).side().library;
    let entry = library.boards.iter().max_by_key(|b| b.cards.monsters.len()).expect("a board").clone();
    let line = entry.lines[0].clone();
    on(&mut w, |m, app, deck| m.replay(app, &line, deck));
    assert!(mapper(&w).opening().is_some());
    until(&mut w, "the line", |w| mapper(w).opening().is_none());
    let duels = w.hands.app.held::<Duels>().expect("a duel");
    let replay = duels.replay.as_ref().expect("a replay");
    assert!(!replay.kept);
    assert!(replay.record.name.starts_with("Gameplay Mapper: ") && replay.record.name.ends_with(", going first"));
    assert!(replay.record.entries.len() > line.steps.len(), "the deal and every move");
    assert_eq!(w.hands.shell.page(), PageId::Duel);
    // On a deck without its card the hand cannot be dealt, and that is said.
    let starter = line.starter()[0];
    app(&mut w).builder.deck.main.retain(|c| c.0 != starter);
    // What the cut breaks is said as it is made.
    w.settled();
    on(&mut w, |m, app, deck| m.replay(app, &line, deck));
    until(&mut w, "the refusal", |w| mapper(w).opening().is_none());
    assert!(w.mentions("The line could not be played: The hand could not be dealt again: "), "{:?}", w.said());
}

#[test]
fn a_comparison_answers_on_the_same_hands_and_costs_nothing_twice() {
    let mut w = over(Form::Desk, (1920, 1080), 1.0, PageId::Builder, &[SCOUT]);
    opened(&mut w);
    let b = {
        let deck = goldfish_deck(app(&mut w));
        let mut main = deck.main.clone();
        let at = main.iter().position(|c| *c == SCOUT).expect("a Scout");
        main[at] = kit::BLANK;
        neue_core::duel::effects::goldfish::deck::GoldfishDeck { main, ..deck }
    };
    let compare = |w: &mut Window| {
        assert!(
            on(w, |m, app, a| m.start_compare(app, a, &b, "One copy fewer", &Ask::Interruptions(1))),
            "{}",
            said(w)
        );
        over_with(w);
        mapper(w).compared().expect("on show").clone()
    };
    let first = compare(&mut w);
    let r = first.result.expect("an answer");
    assert!(r.paired.hands() > 0 && first.progress.is_some_and(|p| p.hands == r.paired.hands()));
    assert!(r.mapped_a > 0 && !said(&w).is_empty());
    let again = compare(&mut w).result.expect("an answer");
    assert_eq!((again.mapped_a, again.mapped_b), (0, 0), "every map is remembered");
    assert_eq!(again.paired, r.paired);
}

#[test]
fn a_deck_deleted_takes_its_folder_and_its_run_with_it() {
    let all: Vec<i32> = fx_ref::all_scripts().iter().map(|s| s.card).collect();
    let mut w = over(Form::Desk, (1920, 1080), 1.0, PageId::Builder, &all);
    opened(&mut w);
    assert!(on(&mut w, |m, _, _| m.save_preset("Mine")));
    assert!(folder(&w).join("presets.json").is_file());
    assert!(on(&mut w, |m, app, deck| m.start_starters(app, deck, true)));
    until(&mut w, "a starter mapped", |w| mapper(w).progress().is_some_and(|p| p.done > 0));
    on(&mut w, |m, _, _| m.forget_deck(DECK));
    assert!(!mapper(&w).busy() && mapper(&w).deck_id().is_none());
    std::thread::sleep(Duration::from_millis(1500));
    w.settled();
    let left: Vec<_> =
        std::fs::read_dir(folder(&w)).map(|d| d.flatten().map(|f| f.path()).collect()).unwrap_or_default();
    assert!(left.is_empty(), "the run wrote nothing after: {left:?}");
}

/// A sync only takes the deck out of the library: a run of it goes on, and what it writes goes as it ends (B352).
#[test]
fn a_run_whose_deck_another_device_deleted_leaves_nothing() {
    let place = tempfile::tempdir().expect("a folder");
    let mut w = desk();
    let deck = app(&mut w).builder.deck.clone();
    let library = app(&mut w).library.as_ref().expect("a library");
    neue_store::decks::save(library, DECK, "Example Scouts", &deck, None, "", 1).expect("kept");
    meets(app(&mut w), "Desk", place.path());
    let mut other = Window::bare(Form::Desk, (1280, 800), 1.0);
    let theirs = &mut other.hands.app;
    meets(theirs, "Phone", place.path());
    assert!(on(&mut w, |m, app, deck| m.start_hands(app, deck, 60, true)));
    let library = theirs.library.as_ref().expect("a library");
    assert!(neue_store::decks::by_id(library, DECK).expect("asked").is_some(), "it came across");
    neue_store::decks::delete(library, DECK).expect("deleted");
    neue_pages::sync::sync_now(theirs);
    synced(theirs);
    neue_pages::sync::sync_now(app(&mut w));
    synced(app(&mut w));
    assert_eq!(mapper(&w).running().map(|r| r.kind), Some(Kind::Hands), "it is still at it");
    // Stopped, it writes what it has as one that came to its end does, a minute of a busy machine sooner.
    on(&mut w, |m, _, _| m.stop());
    over_with(&mut w);
    w.settled();
    let left: Vec<_> =
        std::fs::read_dir(folder(&w)).map(|d| d.flatten().map(|f| f.path()).collect()).unwrap_or_default();
    assert!(left.is_empty() && mapper(&w).deck_id().is_none(), "{left:?}");
}

#[test]
fn a_query_is_the_person_s_own_until_it_is_saved() {
    let mut w = desk();
    on(&mut w, |m, _, _| {
        m.weigh("negates", 2.0);
        m.weigh("interruptions", 0.0);
        m.bound("interruptions", 1);
        m.card(SCOUT, true);
        m.card(LAMP, false);
        m.card(SCOUT, false);
    });
    let q = mapper(&w).query().clone();
    assert!(q.id.is_empty() && q.name.is_empty());
    assert_eq!(q.weights.0, [("negates".to_string(), 2.0)]);
    assert_eq!((q.uses.as_slice(), q.avoids.as_slice()), (&[][..], &[LAMP, SCOUT][..]));
    assert!(!on(&mut w, |m, _, _| m.save_preset("  ")));
    assert!(on(&mut w, |m, _, _| m.save_preset(" Negates ")));
    let id = mapper(&w).query().id.clone();
    assert_eq!((mapper(&w).query().name.as_str(), mapper(&w).query().by.as_str()), ("Negates", board_query::PERSON));
    // The same name again is the same preset.
    on(&mut w, |m, _, _| m.bound("interruptions", 0));
    assert!(on(&mut w, |m, _, _| m.save_preset("NEGATES")));
    assert_eq!(mapper(&w).query().id, id);
    let read = mapper_files::decode_presets(&kept(&w, "presets.json")).expect("presets");
    assert_eq!((read.presets.len(), &read.chosen), (1, &id));
    assert!(read.presets[0].filters.is_empty() && read.presets[0].name == "NEGATES");
    // It is on show when the deck is opened again.
    on(&mut w, |m, app, _| {
        m.open(app, None);
        assert!(m.deck_id().is_none() && !m.loaded());
    });
    opened(&mut w);
    assert_eq!(mapper(&w).query().id, id);
    assert!(on(&mut w, |m, _, _| m.delete_preset(&id)));
    assert_eq!(mapper(&w).query().id, "default");
}

#[test]
fn a_run_draws_nothing_while_it_finds_nothing() {
    let mut w = desk();
    starters(&mut w);
    assert!(!w.hands.dispatch(Input::Tick).redraw, "nothing is owed once a run is over");
    assert!(mapper(&w).progress().is_some_and(|p| p.done == p.total));
}

/// A run asked for, by its name.
type Asked<'a> = (&'a str, &'a dyn Fn(&mut Window) -> bool);

/// One run at a time, whatever is asked: each says which goes on, and leaves what is on show as it was.
#[test]
fn whatever_is_asked_during_a_run_says_which_goes_on() {
    let all: Vec<i32> = fx_ref::all_scripts().iter().map(|s| s.card).collect();
    let mut w = over(Form::Desk, (1920, 1080), 1.0, PageId::Builder, &all);
    opened(&mut w);
    assert!(on(&mut w, |m, app, deck| m.start_starters(app, deck, false)), "{}", said(&w));
    let running = mapper(&w).running().cloned().expect("a run");
    assert_eq!((running.kind, running.deck_id.as_str(), running.first), (Kind::Starters, DECK, false));
    let progress = mapper(&w).progress().expect("a run");
    assert!(progress.done == 0 && progress.total > 1, "how much there is to map is known at once");
    let set = StressSet::new(vec![WARD]);
    let asks: [Asked<'_>; 4] = [
        ("hands", &|w| on(w, |m, app, deck| m.start_hands(app, deck, 5, true))),
        ("stress", &|w| on(w, |m, app, deck| m.start_stress(app, deck, &set, &[]))),
        ("compare", &|w| on(w, |m, app, deck| m.start_compare(app, deck, deck, "Nothing", &Ask::Any))),
        ("without", &|w| on(w, |m, app, deck| m.start_without(app, deck, &Ask::Any))),
    ];
    for (what, ask) in asks {
        on(&mut w, |m, _, _| m.said = None);
        assert!(!ask(&mut w), "{what}");
        assert_eq!(said(&w), "Mapping the starters already.", "{what}");
    }
    assert!(!on(&mut w, |m, app, deck| m.start_check(app, deck, true)));
    assert!(!on(&mut w, |m, app, deck| m.start_ratios(app, deck, Vec::new(), &Ask::Any, None, 400)));
    assert_eq!(said(&w), "Mapping the starters already.");
    assert!(mapper(&w).compared().is_none() && mapper(&w).without().is_none() && mapper(&w).ratios().is_none());
    // Another deck opened meanwhile has boards of its own, and what was mapped goes to the deck it was mapped for.
    until(&mut w, "a starter mapped", |w| mapper(w).progress().is_some_and(|p| p.done > 0));
    app(&mut w).builder.deck_id = Some("other".into());
    opened(&mut w);
    on(&mut w, |m, _, _| m.stop());
    over_with(&mut w);
    on(&mut w, |m, _, _| m.first = false);
    assert_eq!((mapper(&w).deck_id(), mapper(&w).side().library.boards.len()), (Some("other"), 0));
    assert!(mapper(&w).side().starters.is_none());
    app(&mut w).builder.deck_id = Some(DECK.into());
    opened(&mut w);
    let side = mapper(&w).side();
    let table = side.starters.as_ref().expect("a table");
    assert!(!side.library.first && !side.library.boards.is_empty() && !table.first && table.stopped);
    let deck = goldfish_deck(&w.hands.app);
    let kit = w.hands.app.held::<neue_pages::effects::Effects>().expect("read").kit(&w.hands.app);
    let of = (table.deck_id.as_str(), &table.deck, &table.library, table.seed, table.pairs);
    assert_eq!(of, (DECK, &deck.fingerprint, &core::scripts(&deck, &kit), 1, true));
    assert!(table.ms > 0 && table.at > 1_700_000_000_000);
    assert_eq!(table.moves, table.rows.iter().map(|row| i64::from(row.moves)).sum::<i64>());
    on(&mut w, |m, _, _| m.first = true);
    assert!(mapper(&w).side().library.boards.is_empty(), "going first was not mapped");
}

/// Each engine card is measured without a copy of it, a row as each is done.
#[test]
fn each_card_is_measured_without_a_copy_of_it() {
    let mut w = over(Form::Desk, (1920, 1080), 1.0, PageId::Builder, &[SCOUT, WARD]);
    opened(&mut w);
    let ask = Ask::Interruptions(1);
    assert!(on(&mut w, |m, app, deck| m.start_without(app, deck, &ask)), "{}", said(&w));
    let shown = mapper(&w).without().expect("on show");
    let print = goldfish_deck(&w.hands.app).fingerprint;
    assert_eq!((&shown.print, shown.first, shown.rows.len(), shown.hands), (&print, true, 0, 300));
    assert_eq!(shown.ask, ask.name());
    let total = mapper(&w).progress().expect("a run").total;
    over_with(&mut w);
    let kit = w.hands.app.held::<neue_pages::effects::Effects>().expect("read").kit(&w.hands.app);
    let set = ablation::Settings {
        first: true,
        seed: 1,
        hands: 300,
        budget: RUN_BUDGET,
        stop: Rc::new(|| false),
        crew: Crew::default(),
    };
    let deck = goldfish_deck(&w.hands.app);
    let own = ablation::engine(&deck, Copies::One, &ask.read(), &kit, &mut MapCache::default(), &set);
    let rows = &mapper(&w).without().expect("on show").rows;
    assert_eq!((rows.len(), own.len()), (total, total));
    for (row, own) in rows.iter().zip(&own) {
        assert_eq!((row.card, row.worth().to_bits()), (own.card, own.worth().to_bits()));
    }
    assert_eq!(said(&w), format!("Measured {total} of {total} cards without them, on 300 hands each."));
}

/// What the library is asked: a bound in the place of the one there was, a card on one list or none, and whose question it is.
#[test]
fn a_question_takes_the_place_of_the_last() {
    let mut w = desk();
    starters(&mut w);
    let best = mapper(&w).side().library.boards.iter().max_by(|a, b| {
        let of = |e: &BoardEntry| e.traits.get("interruptions").unwrap_or(0.0);
        of(a).total_cmp(&of(b))
    });
    let best = best.expect("a board").clone();
    on(&mut w, |m, _, _| {
        m.bound("interruptions", 9);
        m.bound("removal", 9);
        m.bound("height", 3);
        m.at_least(&best);
    });
    let heads: Vec<String> = mapper(&w).query().filters.iter().map(|f| f.head.clone()).collect();
    let once: std::collections::BTreeSet<&String> = heads.iter().collect();
    assert_eq!(once.len(), heads.len(), "one bound a trait: {heads:?}");
    assert!(heads.contains(&"height".to_string()), "what it says nothing of stands");
    let of = mapper(&w).query().filters.iter().find(|f| f.head == "interruptions").and_then(|f| f.min);
    assert_eq!(of, best.traits.get("interruptions").filter(|v| *v > 0.0).or(Some(9.0)));
    on(&mut w, |m, _, _| {
        m.card(SCOUT, true);
        m.card(LAMP, false);
        m.neither(SCOUT);
        m.neither(LAMP);
        m.card(WARD, true);
    });
    assert_eq!((mapper(&w).query().uses.as_slice(), mapper(&w).query().avoids.len()), (&[WARD][..], 0));
    // Ai's preset, asked again by the person, is theirs, and says no more why.
    let ais = BoardPreset {
        id: "p1".into(),
        name: "Ai's".into(),
        by: "ai".into(),
        why: "because".into(),
        ..BoardPreset::default_preset()
    };
    on(&mut w, |m, _, _| {
        m.set_query(ais.clone());
        m.ask(&ais);
    });
    let q = mapper(&w).query();
    assert_eq!((q.id.as_str(), q.name.as_str(), q.by.as_str(), q.why.as_str()), ("", "", board_query::PERSON, ""));
    assert_eq!(q.weights, ais.weights);
}

/// The preset put on screen is the one the deck opens with, another day; one deleted leaves a question of the person's own be.
#[test]
fn the_preset_last_chosen_is_the_one_a_deck_opens_with() {
    let mut w = desk();
    for (name, head) in [("One", "negates"), ("Two", "removal")] {
        on(&mut w, |m, _, _| m.weigh(head, 3.0));
        assert!(on(&mut w, |m, _, _| m.save_preset(name)));
        std::thread::sleep(Duration::from_millis(3));
    }
    let ids: Vec<String> = mapper(&w).presets().presets.iter().map(|p| p.id.clone()).collect();
    let chosen = |w: &Window| mapper_files::decode_presets(&kept(w, "presets.json")).expect("presets").chosen;
    assert_eq!(chosen(&w), ids[1]);
    on(&mut w, |m, _, _| m.choose_preset(&ids[0]));
    assert_eq!((mapper(&w).query().name.as_str(), chosen(&w)), ("One", ids[0].clone()));
    on(&mut w, |m, _, _| m.choose_preset("nobody's"));
    assert_eq!(mapper(&w).query().id, ids[0]);
    on(&mut w, |m, app, _| m.open(app, None));
    opened(&mut w);
    assert_eq!(mapper(&w).query().id, ids[0]);
    assert!(on(&mut w, |m, _, _| m.delete_preset(&ids[1])));
    assert_eq!(mapper(&w).query().id, ids[0], "another's going changes nothing");
    // Read again after a sync, what is being asked stands.
    on(&mut w, |m, app, _| {
        m.weigh("negates", 7.0);
        m.reload(app);
    });
    until(&mut w, "the files again", |w| !mapper(w).is_reading());
    assert_eq!(mapper(&w).query().weights.0.iter().find(|(h, _)| h == "negates").map(|(_, v)| *v), Some(7.0));
}

/// The set shown is the one last put there, the first when it is taken out; a set another is shown beside goes and changes nothing.
#[test]
fn a_set_taken_out_leaves_the_one_on_show() {
    let mut w = desk();
    let (ward, lamp) = (StressSet::new(vec![WARD]), StressSet::new(vec![LAMP]));
    on(&mut w, |m, _, _| {
        assert!(m.put_set(&ward) && m.put_set(&lamp));
        assert_eq!(m.shown_set().map(StressSet::key), Some(lamp.key()));
        assert!(m.remove_set(&ward.key()));
        assert_eq!(m.stress_set.as_deref(), Some(&*lamp.key()));
        assert!(m.put_set(&ward));
        assert!(m.remove_set(&ward.key()));
        assert!(m.stress_set.is_none());
        assert_eq!(m.shown_set().map(StressSet::key), Some(lamp.key()));
    });
    // With no deck open there is nowhere to keep one.
    on(&mut w, |m, app, _| m.open(app, None));
    assert!(!on(&mut w, |m, _, _| m.put_set(&ward) || m.remove_set(&lamp.key()) || m.save_preset("Mine")));
}

/// The builder on another deck, with nothing kept of its boards, while a run goes on.
fn another_deck(w: &mut Window) {
    until(w, "a run under way", |w| mapper(w).running().is_some());
    app(w).builder.deck_id = Some("another".into());
    on(w, |m, app, _| m.open(app, Some("another")));
}

/// A run's answer is of the deck it was asked about, whichever is open when it ends; and one that could not be kept says so.
#[test]
fn a_run_is_told_of_its_own_deck() {
    let mut w = desk();
    let waiting = asking(&mut w, "mapper_map", r#"{"hands":8,"seed":3}"#);
    another_deck(&mut w);
    let (refused, said) = came(&mut w, "mapper_map", &waiting);
    assert!(!refused && said.starts_with("Dealt 8 hands"), "{said}");
    until(&mut w, "the other deck's files", |w| mapper(w).loaded());
    assert!(mapper(&w).side().run.is_none(), "the other deck was not mapped");
    let mut w = desk();
    let waiting = asking(&mut w, "mapper_map", r#"{"hands":8}"#);
    until(&mut w, "a run under way", |w| mapper(w).running().is_some());
    std::fs::create_dir_all(folder(&w)).expect("a folder");
    std::fs::write(folder(&w).join(FIRST), "not a library").expect("spoiled");
    let (refused, said) = came(&mut w, "mapper_map", &waiting);
    assert!(!refused && said.starts_with("Dealt 8 hands") && said.contains("nothing was written"), "{said}");
}

/// What a set left standing is the deck's it was held against.
#[test]
fn a_stress_test_is_shown_with_its_own_deck() {
    let mut w = desk();
    starters(&mut w);
    let set = StressSet::new(vec![WARD]);
    let boards: Vec<String> = mapper(&w).ordered().iter().map(|r| r.entry.key.clone()).collect();
    assert!(on(&mut w, |m, app, deck| m.start_stress(app, deck, &set, &boards)), "{}", said(&w));
    another_deck(&mut w);
    over_with(&mut w);
    assert!(mapper(&w).stress_report(&set.key()).is_none());
    let mut w = desk();
    starters(&mut w);
    let name = fx_ref::cards().iter().find(|c| c.id.0 == WARD).expect("a card").name.clone();
    let waiting = asking(&mut w, "mapper_stress", &format!(r#"{{"cards":["{name}"]}}"#));
    another_deck(&mut w);
    let (refused, said) = came(&mut w, "mapper_stress", &waiting);
    assert!(refused && said.starts_with("Another deck was opened while it ran"), "{said}");
}

/// Lines are not checked while the Mapper runs: both would take every core.
#[test]
fn no_line_is_checked_while_the_mapper_runs() {
    let mut w = desk();
    let waiting = asking(&mut w, "mapper_map", r#"{"hands":20}"#);
    until(&mut w, "a run under way", |w| mapper(w).running().is_some());
    let (refused, said) = asked(&mut w, "playbook_check", r#"{"ids":["line-1"]}"#);
    let busy =
        "The Mapper is busy on page 10 (mapping dealt hands): check the lines once it is done, or the person stops it.";
    assert_eq!((refused, said.as_str()), (true, busy));
    on(&mut w, |m, _, _| m.stop());
    came(&mut w, "mapper_map", &waiting);
    assert_ne!(asked(&mut w, "playbook_check", r#"{"ids":["line-1"]}"#).1, busy);
}

/// A line is checked on the deck it was asked about: changed while the engine ran, it keeps nothing of the check, and says so.
#[test]
fn a_check_of_a_deck_that_changed_meanwhile_is_not_kept() {
    let mut w = desk();
    let book = w.dir.path().join("data/ai/playbooks").join(format!("{DECK}.json"));
    std::fs::create_dir_all(book.parent().expect("a folder")).expect("made");
    let scout = fx_ref::cards().iter().find(|c| c.id.0 == SCOUT).expect("a card").name.clone();
    let line = format!(
        r#"{{"id":"line-1","kind":"LINE","title":"A scout alone","needs":["{scout}"],"steps":[{{"card":"{scout}","action":"Normal Summon"}}],"endBoard":"{scout} on the field"}}"#
    );
    std::fs::write(&book, format!(r#"{{"deckId":"{DECK}","entries":[{line}]}}"#)).expect("written");
    let kept = std::fs::read_to_string(&book).expect("there");
    let moved = "The deck changed while they ran: nothing was kept";
    // Begun on the deck as it is, and answered at a later tick than that one. A machine with much to do may be so slow that the
    // engine is done within it: then nothing changed meanwhile, and it is asked again.
    let waiting = (0..200).find_map(|_| {
        std::fs::write(&book, &kept).expect("written");
        let waiting = asking(&mut w, "playbook_check", r#"{"ids":["line-1"]}"#);
        w.hands.dispatch(Input::Tick);
        waiting.now().is_none().then_some(waiting)
    });
    let waiting = waiting.expect("a check still under way after the tick it began at");
    w.hands.app.builder.deck.main.pop();
    let (_, said) = came(&mut w, "playbook_check", &waiting);
    assert!(said.contains(moved), "{said}");
    assert_eq!(std::fs::read_to_string(&book).expect("there"), kept);
    // Left alone, the same line is told what the engine made of it.
    let (_, said) = asked(&mut w, "playbook_check", r#"{"ids":["line-1"]}"#);
    assert!(!said.contains(moved), "{said}");
    assert_ne!(std::fs::read_to_string(&book).expect("there"), kept, "{said}");
}

/// `mapper.running != null`, as a campaign of Heavy Swarm's asks it before it keeps what a check must prove.
#[test]
fn nothing_runs_the_engine_until_the_mapper_does() {
    let mut w = over(Form::Desk, (1920, 1080), 1.0, PageId::Builder, &WRITTEN);
    assert!(!neue_pages::mapper::runs_now(app(&mut w)));
}

/// A line of Ai's that had stood and cannot be played leaves a rule that watches, made by the app, and once; what the person said
/// themselves leaves none.
#[test]
fn a_line_the_engine_disproves_becomes_a_rule_that_waits() {
    let mut w = desk();
    let root = w.dir.path().join("data/ai");
    let name = |id: i32| fx_ref::cards().iter().find(|c| c.id.0 == id).expect("a card").name.clone();
    let (scout, ward) = (name(SCOUT), name(WARD));
    let put = |source: &str| {
        let line = format!(
            r#"{{"id":"line-1","kind":"LINE","title":"Both at once","needs":["{scout}","{ward}"],"steps":[{{"card":"{scout}","action":"Normal Summon"}},{{"card":"{ward}","action":"Normal Summon"}}],"endBoard":"{scout} on the field","sources":[{{"ref":"{source}"}}]}}"#
        );
        std::fs::create_dir_all(root.join("playbooks")).expect("made");
        let book = format!(r#"{{"deckId":"{DECK}","entries":[{line}]}}"#);
        std::fs::write(root.join(format!("playbooks/{DECK}.json")), book).expect("written");
    };
    let rules = || {
        let text = std::fs::read_to_string(root.join(format!("rules/{DECK}.json"))).ok();
        rule::read(text.as_deref()).expect("they read")
    };
    put("the person, 2026-12-30");
    let (_, said) = asked(&mut w, "playbook_check", r#"{"ids":["line-1"]}"#);
    assert!(said.contains("it stops at step 2"), "{said}");
    assert!(rules().rules.is_empty(), "what the person said is no mistake of Ai's");
    put("a made-up study");
    let (_, said) = asked(&mut w, "playbook_check", r#"{"ids":["line-1"]}"#);
    assert!(said.contains("A mistake was noticed. A rule waits for your yes"), "{said}");
    let made = rules();
    let [(_, one)] = made.rules.as_slice() else { panic!("{made:?}") };
    assert_eq!((one.from.as_str(), one.yes, one.hand.as_str()), (rule::NOTICED, 0, ""));
    assert_eq!((one.says.form.as_str(), &one.says.cards), (rule::PROOF, &vec![scout.clone(), ward.clone()]));
    assert!(one.mistakes[0].why.contains("Every way was searched"), "{:?}", one.mistakes);
    let (_, said) = asked(&mut w, "playbook_check", r#"{"ids":["line-1"]}"#);
    assert!(!said.contains("noticed"), "{said}");
    assert_eq!(rules().rules[0].1.mistakes.len(), 1, "checked again as it was, it is no second mistake");
}

// ---- a line run before it is written ---------------------------------------------------------------------------------------

/// A playbook and the rules of [`DECK`], as they are kept.
struct Shelf {
    root: PathBuf,
    scout: String,
    ward: String,
    snare: String,
}

impl Shelf {
    fn new(w: &mut Window) -> Self {
        // In the library: nothing is written for a deck that is not. What is open in the builder is the deck as it is.
        w.keep(DECK, "Example Scouts", &[0, 1], None);
        let name = |id: i32| fx_ref::cards().iter().find(|c| c.id.0 == id).expect("a card").name.clone();
        let root = w.dir.path().join("data/ai");
        for folder in ["playbooks", "rules"] {
            std::fs::create_dir_all(root.join(folder)).expect("made");
        }
        Self { root, scout: name(SCOUT), ward: name(WARD), snare: name(SNARE) }
    }

    fn book(&self) -> Playbook {
        let text = std::fs::read_to_string(self.root.join(format!("playbooks/{DECK}.json"))).ok();
        playbook::read(text.as_deref(), DECK).expect("it reads")
    }

    fn titles(&self) -> Vec<(String, bool)> {
        self.book().entries.iter().map(|p| (p.title.clone(), p.checked())).collect()
    }

    /// A rule of the person's, on the first card.
    fn rule(&self, form: &str, words: &str, proof: &str) {
        let cards = vec![self.scout.clone()];
        let says = Says { form: form.into(), cards, words: words.into(), proof: proof.into(), ..Says::default() };
        let claim = claim::of_words(vec![format!("{} {words}.", self.scout)], Vec::new());
        let mistakes = vec![Mistake { claim, ..Mistake::default() }];
        let mut rules = Rules::default();
        rules.put(&rule::id(&says), Rule { says, from: rule::PERSON.into(), mistakes, ..Rule::default() });
        let path = self.root.join(format!("rules/{DECK}.json"));
        std::fs::write(path, rule::write(&rules).expect("written")).expect("written");
    }

    /// The first card summoned and a Trap set, which can be played.
    fn alone(&self, title: &str, body: &str) -> Value {
        json!({ "kind": "line", "title": title, "body": body, "needs": [self.scout, self.snare],
            "end_board": format!("{} on the field; set {}", self.scout, self.snare),
            "steps": [{ "card": self.scout, "action": "Normal Summon" }, { "card": self.snare, "action": "Set" }],
            "sources": [{ "ref": "a made-up study" }] })
    }

    /// Two Normal Summons of one turn, which cannot.
    fn both(&self) -> Value {
        let mut line = self.alone("Both at once", "");
        line["needs"] = json!([self.scout, self.ward]);
        line["end_board"] = json!(format!("{} on the field", self.scout));
        line["steps"] = json!([{ "card": self.scout, "action": "Normal Summon" }, { "card": self.ward, "action": "Normal Summon" }]);
        line
    }
}

fn adds(run: bool, entries: &[Value]) -> String {
    json!({ "op": "add", "run": run, "entries": entries }).to_string()
}

/// A rule that wants a run refuses a line that has none and says how it gets one: run first, written with the check on it where it passes, and
/// not at all where it does not.
#[test]
fn a_line_is_run_before_it_is_written() {
    let mut w = desk();
    let shelf = Shelf::new(&mut w);
    shelf.rule(rule::PROOF, "", "engine");
    let (alone, both) = (shelf.alone("The scout alone", ""), shelf.both());
    let (refused, said) = asked(&mut w, "playbook_write", &adds(false, std::slice::from_ref(&alone)));
    assert!(refused && said.contains("needs a run of the engine") && said.contains("run: true"), "{said}");
    let (refused, said) = asked(&mut w, "playbook_write", &adds(true, std::slice::from_ref(&both)));
    assert!(refused && said.starts_with("Not written \u{2014} \u{201c}Both at once\u{201d}: not verified"), "{said}");
    assert!(said.contains("it stops at step 2") && shelf.titles().is_empty(), "{said}");
    let (refused, said) = asked(&mut w, "playbook_write", &adds(true, &[both, alone]));
    assert!(!refused && said.contains("\u{201c}The scout alone\u{201d}: its steps and end board verified"), "{said}");
    assert!(said.contains("Not written \u{2014} \u{201c}Both at once\u{201d}"), "{said}");
    assert_eq!(shelf.titles(), [("The scout alone".to_string(), true)]);
    let book = shelf.book();
    assert_eq!(book.entries[0].check.as_ref().expect("checked").entry, line_print(&book.entries[0]));
    // Changed, it is another line: refused as it is, and run again with it.
    let to = |run: bool| {
        json!({ "op": "update", "id": book.entries[0].id, "run": run, "entry": { "needs": [shelf.scout, shelf.snare, shelf.ward] } })
            .to_string()
    };
    let (refused, said) = asked(&mut w, "playbook_write", &to(false));
    assert!(refused && said.contains("run: true"), "{said}");
    let (refused, said) = asked(&mut w, "playbook_write", &to(true));
    assert!(!refused, "{said}");
    let now = shelf.book();
    assert!(now.entries[0].needs.len() == 3 && now.entries[0].checked(), "{now:?}");
}

/// What no run can mend is refused before one, and a run that passes speaks for nothing but what it ran.
#[test]
fn a_run_mends_nothing_but_the_want_of_one() {
    let mut w = desk();
    let shelf = Shelf::new(&mut w);
    let told = format!("{} can be used twice.", shelf.scout);
    let line = shelf.alone("The scout alone", &told);
    shelf.rule(rule::UNTRUE, "can be used twice", "");
    let (refused, said) = asked(&mut w, "playbook_write", &adds(true, std::slice::from_ref(&line)));
    assert!(refused && said.contains("Not true of") && said.contains("\nNothing was run or written:"), "{said}");
    // The words beside the moves want a proof of their own.
    shelf.rule(rule::PROOF, "", "engine");
    let (refused, said) = asked(&mut w, "playbook_write", &adds(true, std::slice::from_ref(&line)));
    assert!(refused && said.contains("\nNothing was run or written:") && !said.contains("run: true"), "{said}");
    let (refused, said) = asked(&mut w, "playbook_write", &adds(false, std::slice::from_ref(&line)));
    assert!(refused && !said.contains("run: true"), "a run is not all it lacks: {said}");
    // Only a line can be run.
    let card = json!({ "kind": "card", "title": "The ward", "body": "Kept for later.", "cards": [shelf.ward], "sources": [{ "ref": "a made-up study" }] });
    let (refused, said) = asked(&mut w, "playbook_write", &adds(true, &[shelf.alone("Alone", ""), card]));
    assert!(refused && said.contains("\u{201c}The ward\u{201d} is none"), "{said}");
    // Each a line of its own, or they were refused as one.
    let own = |n: i32| {
        let mut line = shelf.alone(&format!("Line {n}"), "");
        line["steps"][0]["action"] = json!(format!("Normal Summon it, way {n}"));
        line
    };
    let (refused, said) = asked(&mut w, "playbook_write", &adds(true, &(0..40).map(own).collect::<Vec<_>>()));
    assert!(refused && said.contains("lines are run a call"), "{said}");
    let (refused, said) = asked(&mut w, "playbook_write", r#"{"op":"remove","id":"line-1","run":true}"#);
    assert!(refused && said == "run goes with op add and update alone." && shelf.titles().is_empty(), "{said}");
}

/// What moved while it ran is read again: the deck, or the line that was to be changed. Then nothing is written.
#[test]
fn a_line_run_on_what_moved_meanwhile_is_not_written() {
    let mut w = desk();
    let shelf = Shelf::new(&mut w);
    let line = shelf.alone("The scout alone", "");
    let waiting = begun(&mut w, &shelf, &adds(true, std::slice::from_ref(&line)));
    w.hands.app.builder.deck.main.pop();
    let (refused, said) = came(&mut w, "playbook_write", &waiting);
    assert!(refused && said.contains("The deck changed while they ran") && shelf.titles().is_empty(), "{said}");
    assert!(!asked(&mut w, "playbook_write", &adds(false, &[line])).0);
    let book = shelf.root.join(format!("playbooks/{DECK}.json"));
    let as_it_was = std::fs::read_to_string(&book).expect("there");
    let id = shelf.book().entries[0].id.clone();
    let change = json!({ "op": "update", "id": id, "run": true, "entry": { "title": "Alone" } }).to_string();
    let waiting = begun(&mut w, &shelf, &change);
    let moved = as_it_was.replace("on the field", "in the GY");
    assert_ne!(moved, as_it_was);
    std::fs::write(&book, &moved).expect("written");
    let (refused, said) = came(&mut w, "playbook_write", &waiting);
    assert!(refused && said.contains("The playbook changed while they ran"), "{said}");
    assert_eq!(std::fs::read_to_string(&book).expect("there"), moved);
}

/// A call that runs still after the tick it began at. A machine with much to do may be done within it: it is asked again then.
fn begun(w: &mut Window, shelf: &Shelf, input: &str) -> Waiting {
    let book = shelf.root.join(format!("playbooks/{DECK}.json"));
    let was = std::fs::read(&book).ok();
    let waiting = (0..200).find_map(|_| {
        match &was {
            Some(was) => std::fs::write(&book, was).expect("written"),
            None => drop(std::fs::remove_file(&book)),
        }
        let waiting = asking(w, "playbook_write", input);
        w.hands.dispatch(Input::Tick);
        waiting.now().is_none().then_some(waiting)
    });
    waiting.expect("a run still under way after the tick it began at")
}
