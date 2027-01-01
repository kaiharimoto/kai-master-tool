//! What Ai is told of siding and of the playbook is what the app does: a plan shown as an example is one the app reads, and no text says that a
//! plan is written over, which it never is (`neue-pages/tests/siding_questions.rs` holds that the person is asked).

use neue_core::ai::ai_tools;
use neue_core::ai::playbook::matchup_words::{self, FORM, Written};
use neue_core::ai::skills::{built_in_skills, course_skills, deck_skills};
use neue_core::json::{Element, to_text};
use neue_core::siding::deck_siding::Turn;

/// A tool as Ai is shown it: its words and its fields'.
fn tool(name: &str) -> String {
    let all = ai_tools::all();
    let tool = all.iter().find(|t| t.name == name).unwrap_or_else(|| panic!("no tool {name}"));
    format!("{}\n{}", tool.description, to_text(&Element::Object(tool.schema.clone())))
}

/// The lines `text` shows in quotes of a plan that goes first.
fn shown(text: &str) -> Vec<&str> {
    let quoted = text.split('\u{201c}').skip(1).filter_map(|rest| rest.split('\u{201d}').next());
    quoted.filter(|q| q.starts_with("Going first, ")).collect()
}

#[test]
fn a_plan_ai_is_shown_is_one_the_app_reads() {
    let texts = [
        ("the form", FORM.to_string()),
        ("playbook_write", tool("playbook_write")),
        ("a matchup's step", deck_skills::MATCHUP_STEP.to_string()),
        ("a chapter's study", course_skills::STUDY.to_string()),
    ];
    let meant = Written {
        turn: Some(Turn::First),
        out: vec!["2 Card Name".to_string(), "1 Card Name".to_string()],
        into: vec!["3 Card Name".to_string()],
    };
    for (of, text) in texts {
        let lines = shown(&text);
        assert_eq!(lines.len(), 2, "{of} shows a plan's two lines: {lines:?}");
        assert_eq!(matchup_words::plans(&lines.join("\n")), std::slice::from_ref(&meant), "{of}");
    }
}

#[test]
fn no_text_says_that_a_plan_is_written_over() {
    let mut all: Vec<(String, String)> = ai_tools::all().iter().map(|t| (t.name.clone(), tool(&t.name))).collect();
    all.extend(built_in_skills::all().into_iter().map(|s| (s.name.clone(), s.body)));
    assert!(all.iter().any(|(_, text)| text.contains("set_siding_plan")));
    for (of, text) in &all {
        for wrong in ["Replaces that turn", "replaces one turn", "replaces that turn", "should balance"] {
            assert!(!text.contains(wrong), "{of} says \u{201c}{wrong}\u{201d}");
        }
    }
    let plan = tool("set_siding_plan");
    assert!(plan.contains("the person is asked") && plan.contains("not saved, in no part"), "{plan}");
}

#[test]
fn what_stops_a_whole_call_is_said_before_it_is_made() {
    let write = tool("playbook_write");
    for needed in
        ["general knowledge is none", "(estimate)", "(per <author>)", "as many in as out", "nothing of it is written"]
    {
        assert!(write.contains(needed), "playbook_write does not say \u{201c}{needed}\u{201d}");
    }
}
