//! The numbers of a playbook's entry (IMPROVEMENTS 5): one that was proven when it was written stays as the entry is worked on, and a refusal says
//! where a number did stand that proves nothing.

use neue_core::ai::evidence::evidence::{PERSON, Source, Verdict};
use neue_core::ai::playbook::play_numbers::judge;
use neue_core::ai::playbook::playbook::{Going, Kind, Play, Step};

fn line(body: &str) -> Play {
    Play {
        needs: vec!["Made-up Warden".into()],
        body: body.into(),
        ..Play::new("line-1", Kind::Principle, "Open on the Warden")
    }
}

fn odds() -> Source {
    Source::new("hand_odds", "{}", "going first (5 cards): 76.9231%")
}

fn refused(p: &Play, before: Option<&Play>, sources: &[Source]) -> Option<String> {
    match judge(p, before, sources, "print", 5) {
        Verdict::Refused(why) => Some(why),
        Verdict::Words | Verdict::Proved(_) => None,
    }
}

#[test]
fn a_number_that_stood_is_not_asked_for_again_as_its_entry_is_worked_on() {
    let was = line("You see it in 76.9% of hands. It is the plan.");
    assert_eq!(refused(&was, None, &[odds()]), None);
    // Another night, with nothing of it computed anew: a sentence more, one less, and what it is weak to.
    let more = Play { weak_to: vec!["The Bell.".into()], ..line("You see it in 76.9% of hands. Keep it safe!") };
    assert_eq!(refused(&more, Some(&was), &[]), None);
    assert!(refused(&more, None, &[]).is_some(), "a new entry has no number that stood");
    // A number that is new is judged, whatever stands beside it; and so is one whose sentence says another thing.
    let new = line("You see it in 76.9% of hands. It wins 88% of games.");
    let why = refused(&new, Some(&was), &[]).expect("refused");
    assert!(why.contains("\u{201c}88%\u{201d}") && !why.contains("76.9%"), "{why}");
    assert!(refused(&line("It wins 76.9% of games."), Some(&was), &[]).is_some());
    // Nor where what was said before it is another: it is a number of that then.
    let after = |lead: &str| line(&format!("{lead} You see it in 76.9% of hands."));
    for (lead, other) in
        [("The Warden opens the best hands.", "The Bell opens the best hands."), ("Going first:\n", "Going second:\n")]
    {
        assert_eq!(refused(&Play { weak_to: vec!["The Bell.".into()], ..after(lead) }, Some(&after(lead)), &[]), None);
        assert!(refused(&after(other), Some(&after(lead)), &[]).is_some(), "{other}");
    }
    // Of another line it says nothing.
    for other in [
        Play { needs: vec!["Made-up Bell".into()], ..more.clone() },
        Play { title: "Open on the Bell".into(), ..more.clone() },
        Play { against: "Bells".into(), ..more.clone() },
        Play { against_id: "bells".into(), ..more.clone() },
        Play { cards: vec!["Made-up Bell".into()], ..more.clone() },
        Play { end_board: "Made-up Bell".into(), ..more.clone() },
        Play { situation: "The Bell is up".into(), ..more.clone() },
        Play { choice: "Hold the Bell".into(), ..more.clone() },
        Play { going: Going::Second, ..more.clone() },
        Play {
            steps: vec![Step { card: "Made-up Bell".into(), action: "Normal Summon".into(), result: String::new() }],
            ..more.clone()
        },
    ] {
        assert!(refused(&other, Some(&was), &[]).is_some(), "{other:?}");
    }
}

#[test]
fn an_estimate_and_somebodys_number_stay_what_they_are() {
    let mine = line("The rates are my estimate. You see it in 76.9% of hands.");
    assert_eq!(refused(&mine, None, &[]), None);
    assert_eq!(refused(&line("The rates are my estimate. You see it in 76.9% of hands. Yes."), Some(&mine), &[]), None);
    assert!(refused(&line("You see it in 76.9% of hands."), Some(&mine), &[]).is_some());
    let theirs = line("All of it (per Somebody). You see it in 76.9% of hands.");
    let read = Source::new("web_fetch", "{}", "76.9% of hands");
    assert_eq!(refused(&theirs, None, std::slice::from_ref(&read)), None);
    assert!(refused(&line("You see it in 76.9% of hands."), Some(&theirs), &[read]).is_some());
    // Nor where the words that say so stand after the number, and it alone is left.
    for after in ["That is my estimate.", "All of it (per Somebody)."] {
        let was = line(&format!("You see it in 76.9% of hands. {after}"));
        assert!(refused(&line("You see it in 76.9% of hands."), Some(&was), &[]).is_some(), "{after}");
        assert_eq!(refused(&line(&format!("You see it in 76.9% of hands. {after} Yes.")), Some(&was), &[]), None);
    }
}

#[test]
fn what_a_line_reaches_is_held_to_its_run_whichever_sentence_says_so() {
    let was = line("It goes off.");
    let more = line("It goes off. That is 76.9% of hands.");
    assert!(refused(&more, Some(&was), &[odds()]).is_some(), "odds of a hand are no run of a line");
    let run = |item: &str| {
        Source::new(
            "line_reach",
            &format!(r#"{{"item":"{item}","hands":1000}}"#),
            "followed in 769 of 1000 hands: 76.9 %",
        )
    };
    assert_eq!(refused(&more, Some(&was), &[run("p:line-1")]), None);
    assert!(refused(&more, Some(&was), &[run("p:line-2")]).is_some(), "the rate of another line");
}

#[test]
fn a_refusal_says_where_the_number_stood_that_proves_nothing() {
    let new = line("You see it in 76.9% of hands.");
    let why = |tool: &str, said: &str| refused(&new, None, &[Source::new(tool, "{}", said)]).expect("refused");
    let (agents, code) = ("one model's word proves nothing to another", "Your own code printed it (code_run)");
    let said = why("delegate", "I worked out 76.9 %.");
    assert!(said.contains(agents) && !said.contains(code), "{said}");
    let said = why("code_run", "0.769231");
    assert!(said.contains(code) && !said.contains(agents), "{said}");
    let said = why("hand_odds", "going first (5 cards): 60.4396%");
    assert!(!said.contains(agents) && !said.contains(code), "{said}");
    assert_eq!(refused(&new, None, &[Source::new(PERSON, "", "It is 76.9%, I counted.")]), None);
}
