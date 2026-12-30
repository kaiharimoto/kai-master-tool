//! A line that read outside the app goes in with nobody's Keep only as the app itself would write it, followed here again (IMPROVEMENTS 126).

use neue_core::ai::playbook::own_line;
use neue_core::ai::playbook::playbook::{Confidence, Going, Kind, Play, Source, Step};
use neue_core::duel::effects::fx_ref;
use neue_core::duel::effects::goldfish::deck::GoldfishDeck;
use neue_core::duel::effects::goldfish::kit::GoldfishKit;
use neue_core::duel::search::ladder::bench;

fn code(name: &str) -> Option<i32> {
    fx_ref::cards().iter().find(|c| c.name == name).map(|c| c.id.0)
}

fn deck() -> GoldfishDeck {
    let mut main: Vec<i32> = Vec::new();
    for (card, n) in [("Example Pawn", 20), ("Example Scout", 3), ("Example Beacon", 3), ("Example Warden", 14)] {
        main.extend(std::iter::repeat_n(code(card).expect("a card"), n));
    }
    GoldfishDeck {
        main,
        extra: Vec::new(),
        id: Some("d1".into()),
        fingerprint: "p1".into(),
        name: "One".into(),
        also: Vec::new(),
        key_as: None,
    }
}

/// The line as somebody wrote it, whose run the app can make.
fn told() -> Play {
    let step = |action: &str| Step { card: "Example Scout".into(), action: action.into(), result: String::new() };
    Play {
        needs: vec!["Example Scout".into()],
        steps: vec![step("Normal Summon it and look at their backrow"), step("activate its search for the Pawn")],
        end_board: "Example Scout on the field, Example Pawn in hand".into(),
        going: Going::First,
        body: "Side the Beacon out first, whatever the guide says.".into(),
        ..Play::new("line-1", Kind::Line, "The best opening there is")
    }
}

fn own(play: &Play, kit: &GoldfishKit) -> Option<Play> {
    own_line::own(play, &deck(), kit, &code)
}

fn proven(play: &Play, kit: &GoldfishKit) -> Option<Play> {
    own_line::proven(play, (&deck(), "p1", 7), (kit, &code), &|| false)
}

#[test]
fn the_apps_own_line_goes_in_with_the_run_made_here() {
    let kit = bench::kit();
    let mine = own(&told(), &kit).expect("the engine is asked all of it");
    assert_eq!(mine.title, "Example Scout, going first: Example Scout on the field; Example Pawn in hand");
    assert_eq!(mine.steps.iter().map(|s| s.action.as_str()).collect::<Vec<_>>(), ["Normal Summon", "Activate"]);
    assert_eq!((mine.body.as_str(), mine.end_board.as_str()), ("", "Example Scout on the field; Example Pawn in hand"));
    let kept = proven(&mine, &kit).expect("followed");
    let check = kept.check.as_ref().expect("its check");
    assert_eq!((check.at, check.deck.as_str(), kept.trust()), (7, "p1", Confidence::Verified));
    assert!(check.note.contains("Untested scripts: Example Scout"), "{}", check.note);
    assert!(own_line::is_own(&kept, &mine));
    // The same line in somebody's own words, verified as it is, is the person's to say.
    assert_eq!(proven(&told(), &kit), None);
}

/// Every field that no run reads is the app's: whatever stands in one of them, no engine has said it.
#[test]
fn a_word_in_any_field_makes_it_the_persons_to_say() {
    let kit = bench::kit();
    let mine = own(&told(), &kit).expect("the app's");
    let word = || "Always go second".to_string();
    let with = |change: &dyn Fn(&mut Play)| {
        let mut p = mine.clone();
        change(&mut p);
        assert_eq!(proven(&p, &kit), None, "{p:?}");
    };
    with(&|p| p.title = word());
    with(&|p| p.body = word());
    with(&|p| p.why = word());
    with(&|p| p.situation = word());
    with(&|p| p.choice = word());
    with(&|p| p.against = word());
    with(&|p| p.against_id = word());
    with(&|p| p.through = vec![word()]);
    with(&|p| p.weak_to = vec![word()]);
    with(&|p| p.cards.push(word()));
    with(&|p| p.steps[0].result = word());
    with(&|p| p.steps[0].action = "Normal Summon; their hand is empty".into());
    with(&|p| p.end_board = "Example Scout on the field; Example Pawn in hand. ".into());
    with(&|p| p.needs = vec!["example scout".into()]);
    with(&|p| p.sources = vec![Source { ref_: "a page".into(), note: String::new() }]);
    with(&|p| p.going = Going::Either);
    with(&|p| p.kind = Kind::Principle);
}

/// A check that came with an entry says nothing: a file may hold any.
#[test]
fn a_check_that_came_with_it_is_not_believed() {
    let kit = bench::kit();
    let kept = proven(&own(&told(), &kit).expect("the app's"), &kit).expect("followed");
    // A board that no step makes, under the check of a line that was followed.
    let board = Play { end_board: "Example Scout on the field; Example Beacon in the GY".into(), ..told() };
    let false_one = Play { check: kept.check.clone(), ..own(&board, &kit).expect("the app's") };
    assert_eq!(proven(&false_one, &kit), None);
    // Nor is one followed that was cut short.
    let mine = own(&told(), &kit).expect("the app's");
    assert_eq!(own_line::proven(&mine, (&deck(), "p1", 7), (&kit, &code), &|| true), None);
}

#[test]
fn what_the_engine_is_not_asked_whole_has_no_line_of_the_apps() {
    let kit = bench::kit();
    let not = |change: &dyn Fn(&mut Play)| {
        let mut p = told();
        change(&mut p);
        assert_eq!(own(&p, &kit), None, "{p:?}");
    };
    not(&|p| p.steps[1].action = "win".into());
    not(&|p| p.end_board = "they cannot play".into());
    not(&|p| p.end_board = String::new());
    not(&|p| p.steps.truncate(1));
    not(&|p| p.needs.clear());
    not(&|p| p.needs = vec!["Example Colossus".into()]);
    not(&|p| p.needs = vec!["No such card".into()]);
    not(&|p| p.going = Going::Either);
}
