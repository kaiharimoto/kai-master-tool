//! A line that read outside the app goes in with nobody's Keep only as the app itself would write it, followed here again (IMPROVEMENTS 126).

use neue_core::ai::playbook::line_check::{self, Verdict, Verified};
use neue_core::ai::playbook::own_line::{self, Here, Judged};
use neue_core::ai::playbook::playbook::{Check, Confidence, Going, Kind, Play, Source, Step};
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

fn judged(play: &Play, kit: &GoldfishKit, refused: &[Play], stood: &[Play]) -> Judged {
    let deck = deck();
    let here = Here { deck: &deck, print: "p1", kit, by_name: &code, refused, stood, at: 7 };
    own_line::judge(play, &here, &|| false)
}

/// What the engine says of the app's own line here: it follows, by an effect that no test has looked at.
const FOLLOWS: &str =
    "The engine follows it to its board. It goes by the effects of Example Scout, which no test has looked at.";

fn asks(judged: &Judged) -> &str {
    if let Judged::Asks(why) = judged { why } else { panic!("{judged:?}") }
}

#[test]
fn the_apps_own_line_goes_in_with_the_run_made_here() {
    let kit = bench::kit();
    let mine = own(&told(), &kit).expect("the engine is asked all of it");
    assert_eq!(mine.title, "Example Scout, going first: Example Scout on the field; Example Pawn in hand");
    assert_eq!(mine.steps.iter().map(|s| s.action.as_str()).collect::<Vec<_>>(), ["Normal Summon", "Activate"]);
    assert_eq!((mine.body.as_str(), mine.end_board.as_str()), ("", "Example Scout on the field; Example Pawn in hand"));
    // Ai wrote how the Scout's effect works, and nobody has looked at that: the person is asked, and told so.
    assert_eq!(asks(&judged(&mine, &kit, &[], &[])), FOLLOWS);
    // The same run by effects that were tested goes in, with a check of its own.
    let Verdict::Verified(run) = line_check::run(&mine, &deck(), &kit, &code, 1, line_check::BUDGET, &|| false) else {
        panic!("it follows")
    };
    let deck = deck();
    let here = Here { deck: &deck, print: "p1", kit: &kit, by_name: &code, refused: &[], stood: &[], at: 7 };
    let tested = Verified { untested: Vec::new(), ..run };
    let Judged::Proven(kept) = own_line::by_run(mine.clone(), &tested, &here) else { panic!("proven") };
    let check = kept.check.as_ref().expect("its check");
    assert_eq!((check.at, check.deck.as_str(), kept.trust()), (7, "p1", Confidence::Verified));
    assert!(own_line::is_own(&kept, &mine));
    // What it used and does not name is told.
    let pawn = code("Example Pawn").expect("a card");
    let more = own_line::by_run(mine.clone(), &Verified { extra: vec![pawn], ..tested.clone() }, &here);
    assert!(asks(&more).contains("Example Pawn too"));
    let spent = own_line::by_run(mine, &Verified { spare: 1, ..tested }, &here);
    assert!(asks(&spent).contains("spends a card"));
    // The line in somebody's own words is the person's to say, whatever the engine makes of it.
    assert!(asks(&judged(&told(), &kit, &[], &[])).contains("more than the engine"));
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
        let judged = judged(&p, &kit, &[], &[]);
        assert!(asks(&judged).contains("more than the engine"), "{judged:?}: {p:?}");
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
    let mine = own(&told(), &kit).expect("the app's");
    let check: Check = neue_core::kotlinx::constant(&format!(
        r#"{{"tool":"playbook_check","at":1,"entry":"{}","deck":"p1"}}"#,
        neue_core::ai::playbook::playbook::line_print(&mine)
    ));
    let with = |p: Play| Play { check: Some(check.clone()), confidence: Confidence::Verified, ..p };
    assert_eq!(asks(&judged(&with(mine.clone()), &kit, &[], &[])), FOLLOWS);
    let board = Play { end_board: "Example Scout on the field; Example Beacon in the GY".into(), ..told() };
    let false_one = own(&board, &kit).expect("the app's");
    assert!(asks(&judged(&with(false_one), &kit, &[], &[])).contains("does not follow"));
    // One that was cut short is proven neither way, and is not said to fail.
    let deck = deck();
    let here = Here { deck: &deck, print: "p1", kit: &kit, by_name: &code, refused: &[], stood: &[], at: 7 };
    let cut = own_line::judge(&mine, &here, &|| true);
    assert!(asks(&cut).contains("did not come to the end"), "{cut:?}");
}

/// A no is to the line, whatever it is called now; what stands there already is nothing to do; and an id that stands is that entry's.
#[test]
fn a_line_refused_before_or_that_stands_does_not_go_in() {
    let kit = bench::kit();
    let mine = own(&told(), &kit).expect("the app's");
    let before = Play { id: "line-9".into(), title: "Its name then".into(), body: "b".into(), ..mine.clone() };
    assert!(asks(&judged(&mine, &kit, std::slice::from_ref(&before), &[])).contains("said no"));
    // Refused in somebody's words, it is refused in the app's.
    assert!(asks(&judged(&mine, &kit, &[told()], &[])).contains("said no"));
    let going = own(&Play { going: Going::Second, ..told() }, &kit).expect("the app's");
    assert_eq!(asks(&judged(&mine, &kit, &[going], &[])), FOLLOWS, "going second it is another line");
    assert_eq!(judged(&mine, &kit, &[], &[Play { id: "line-9".into(), ..mine.clone() }]), Judged::Stands);
    let other = Play { title: "What the person kept".into(), ..mine.clone() };
    assert!(asks(&judged(&mine, &kit, &[], &[other])).contains("change an entry"));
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
