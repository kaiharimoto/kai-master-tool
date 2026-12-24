//! What no lane can put to `HandGoals`: a file written by hand that holds two questions of one id.

use neue_core::hand::hand_goal::{HandGoal, upsert};

#[test]
fn every_question_with_the_id_is_replaced_as_kotlin_s_map_does() {
    let named = |id: &str, name: &str| HandGoal { name: name.into(), ..HandGoal::blank(id) };
    let two = [named("a", "one"), named("b", "between"), named("a", "two")];
    let said: Vec<String> = upsert(&two, &named("a", "new")).into_iter().map(|goal| goal.name).collect();
    assert_eq!(said, ["new", "between", "new"]);
}
