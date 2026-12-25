//! What a damaged file comes to where no lane asks: an answer, never a throw (Kotlin's `OddValuesTest`).

use std::rc::Rc;

use neue_core::duel::mapper::board_read::BoardTraits;
use neue_core::duel::mapper::compare::paired::HandAnswer;
use neue_core::duel::mapper::compare::version_compare::{self, CompareAsk};
use neue_core::duel::mapper::mapper::{MapperRun, RunPart};

/// B644: a run that names a board, or a hand, it does not hold.
#[test]
fn a_damaged_mapper_run_is_read_for_what_it_holds() {
    let part =
        |ends: Vec<i32>| RunPart { cards: vec![1], fodder: Vec::new(), hands: 1, ends, complete: true, moves: 0 };
    let run = MapperRun {
        hands: 3,
        traits: vec![BoardTraits::default()],
        parts: vec![part(vec![7, -1, 0]), part(vec![9])],
        dealt: vec![0, 1, 5, -1],
        ..MapperRun::default()
    };
    assert_eq!(run.reaching(&|_| true), 1);
    let any = CompareAsk { name: "any".to_string(), at_least: None, passes: Rc::new(|_| true) };
    assert_eq!(version_compare::answers(&run, &any), [Some(HandAnswer::Yes), Some(HandAnswer::No), None, None]);
}
