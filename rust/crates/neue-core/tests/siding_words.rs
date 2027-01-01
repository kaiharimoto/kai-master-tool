//! What a matchup's words are held to beyond the form a plan is written in (LATER 68): other wordings of a plan are not let past unread, true
//! words are not sent back, and a source that was never read is told for what it is.

use neue_core::ai::playbook::matchup_words::{self, Held};
use neue_core::ai::playbook::playbook::{Kind, Play, Source};

const MAIN: [&str; 3] = ["Made-up Lantern", "Made-up Loom", "Ferry"];
const SIDE: [&str; 2] = ["Made-up Bell", "Tide, the Made-up Gate"];

fn all(names: &[&str]) -> Vec<String> {
    names.iter().map(|n| (*n).to_string()).collect()
}

/// A made-up judge: as many in as out, no more than three of a card.
fn sided(out: &[String], into: &[String]) -> Vec<String> {
    let n = |list: &[String]| -> i32 {
        list.iter().map(|c| c.split(' ').next().and_then(|n| n.parse().ok()).unwrap_or(1)).sum()
    };
    let (out, into) = (n(out), n(into));
    if out == into { Vec::new() } else { vec![format!("{out} out and {into} in")] }
}

fn why(body: &str) -> Option<String> {
    let (main, side) = (all(&MAIN), all(&SIDE));
    let names: Vec<String> = main.iter().chain(&side).cloned().collect();
    let held = Held { sided: &sided, names: &names, main: &main, side: &side, is_card: None };
    let play = Play { body: body.into(), ..Play::new("m", Kind::Matchup, "Against Bells") };
    matchup_words::missided(&play, &held)
}

/// Each is a plan nobody judges: sent back once, with the form to write it in.
#[test]
fn a_plan_in_another_wording_is_not_let_past() {
    for body in [
        "-3 Made-up Lantern +1 Made-up Bell",
        "They open slow. \u{2212}2 Ferry, +2 Made-up Bell.",
        "Cut 3 Made-up Lantern for 1 Made-up Bell",
        "Bring in 5 Made-up Bell",
        "Bring in the Made-up Bells: bring in all 3 Made-up Bell.",
        "side out x3 Unheard Of",
        "Side out 3x Unheard Of",
        "Side out all 3 Unheard Of",
        "Side in up to 3 Unheard Of",
        "Side out three Unheard Of",
        "Side out four Unheard Of",
        "Side out five Unheard Of",
        "Cut your 3 Ferry",
        "Cut the 3 Ferry",
        "Cut another 2 Ferry",
        "Cut every copy of Ferry",
        "Side out 3 copies of the Unheard Of",
        "Side out 1 copy of your Unheard Of",
        "| Out | In |\n| 3 Made-up Lantern | 1 Made-up Bell |",
        "|Side out|Side in|\n|three Ferry|three Made-up Bell|",
        "Keep it slow (-3 Made-up Lantern, +1 Made-up Bell)",
        "-3 Made-up Lantern\n+1 Made-up Bell",
        "\u{2013}2 Ferry +2 Made-up Bell",
        "It is slow! Cut 2 Ferry",
        "Is it slow? Cut 2 Ferry",
        "It is slow; cut 2 Ferry",
        "It is slow. Cut 2 Ferry",
        "Swap two copies of Ferry for the Bells",
        "Board in both Made-up Bell",
        "Take out one Made-up Loom",
        "Going second, you take out 2 Made-up Loom",
        "Against the fast build, swap 2 Ferry for 2 Made-up Bell",
        "Here take out both Made-up Looms for the Made-up Bell",
        "Going first, siding in 2 Unheard Of",
        "| Out | In |\n| --- | --- |\n| 3 Made-up Lantern | 1 Made-up Bell |",
        "| Card | Side out | Side in |\n|---|---|---|\n| Made-up Lantern | 3 | |",
        "Going first, out 3 Made-up Lantern",
        "Going second, side in 2 Made-up Bell and hope",
        "Bring in 2 Made-up Bell before game 2",
        "Take out 2 Made-up Loom before siding ends",
        "Cut 2 Ferry with the slow build across",
        "Take out 2 Made-up Loom with the slow build across, for 2 Made-up Bell",
        "Swap 2 Ferry for 2 Made-up Bell before the next round",
        "Cut 2 Ferry since your graveyard is empty",
        "Cut 2 Ferry in the graveyard mirror",
        "Take out 2 Made-up Loom because the graveyard is empty",
        "Board out 3 Ferry, the graveyard is shut off",
        "Bring in 2 Made-up Bell to shut the graveyard",
    ] {
        let said = why(body);
        assert!(said.as_ref().is_some_and(|w| w.contains("Going first, out: 2 Card Name")), "{body}: {said:?}");
    }
}

/// A line like that beside a plan that reads is not hidden by it.
#[test]
fn a_line_beside_a_good_plan_is_found_too() {
    let good = "Going second, out: 2 Ferry\nGoing second, in: 2 Made-up Bell\n";
    assert_eq!(why(good), None);
    let said = why(&format!("{good}Going first, side in 2 Unheard Of")).expect("nobody judged it");
    assert!(said.contains("Going first, side in 2 Unheard Of"), "{said}");
}

/// On the play is going first: such a line is read and judged like the form's own.
#[test]
fn on_the_play_and_on_the_draw_are_turns() {
    assert_eq!(why("On the play, out: 2 Ferry\nOn the play, in: 2 Made-up Bell"), None);
    assert_eq!(why("On the draw:\nOut: 1 Ferry\nIn: 1 Made-up Bell"), None);
    let said = why("On the play, out: 3 Ferry\nOn the play, in: 1 Made-up Bell").expect("it cannot be played");
    assert!(said.contains("its plan going first cannot be played: 3 out and 1 in"), "{said}");
    let said = why("On the draw, out: 3 Ferry\nOn the draw, in: 1 Made-up Bell").expect("it cannot be played");
    assert!(said.contains("going second"), "{said}");
}

/// True words that tell the reader to side nothing.
#[test]
fn what_is_true_is_not_sent_back() {
    for body in [
        "Going second, watch out: Made-up Bell",
        "Going first, their ways out: 1 Made-up Bell",
        "Going first, ways out: 1 Made-up Loom",
        "Side out the 3 slow cards.",
        "Most lists side out 3 Made-up Lantern",
        "Many players side in Made-up Bell",
        "I side in 3 of four rounds",
        "You side in 2 games of 3",
        "They cut 3 Made-up Lantern",
        "Never cut 3 Made-up Lantern",
        "Made-up Loom can bring in 1 Ferry from the deck",
        "Take out 1 Unheard Of before it resolves",
        "The author cuts Ferry",
        "Going first, in 3 games they lost",
        "It is +1 Made-up Bell once it resolves",
        "It leaves you at -1 Ferry until the next turn",
        "| What they do | Out | In |\n|---|---|---|\n| Slow build | 3 Made-up Bell | 1 Ferry |",
        "| Their out | Their in |\n|---|---|\n| 3 Made-up Bell | 1 Ferry |",
        "| Turn | Play |\n|---|---|\n| 1 | 2 Made-up Bell |",
        "Keep 2 Ferry and a Made-up Loom; the cut is deep.",
        "Going second you see it in 60% of hands.",
        "Going first you open it in 34% of hands",
        "Going first is worth it in 2 matchups",
        "Going first, you side in 10% of hands",
        "Going second, the Loom comes out 1 card up",
        "Going first, Ferry comes in 2 of the three lines",
        "In the mirror, take out 1 Made-up Loom with the Bell before it resolves",
        "Use the Bell to take out both Made-up Looms",
        "Made-up Loom lets you swap 1 Ferry for a card in the graveyard",
        "You cannot cut 2 Ferry here",
        "You can\u{2019}t cut 2 Ferry here",
        "We tried to cut 2 Ferry and lost",
        "Bring in 1 Made-up Bell from the graveyard",
        "Bring in 2 Tide, the Made-up Gate from the GY",
        "Then bring in 1 Made-up Bell with the Loom",
        "Take out 1 Made-up Loom with the Ferry",
        "Take out both Made-up Looms before the Battle Phase",
        "Swap 1 Ferry for the Made-up Bell in the graveyard",
        "Swap 1 Ferry in your graveyard for the Made-up Bell",
        "Take out 1 Ferry in the GY",
        "Bring in 1 Made-up Bell from their graveyards",
        "Bring in 1 Made-up Bell from graveyards",
        "Cut 123 Ferry",
        "It is 5-3 Made-up Lantern +1 Made-up Bell",
        "-2 Tide, the Made-up Gate +1 Ferry",
        "| Out | In |\nNext:\n| 3 Made-up Lantern | 1 Made-up Bell |",
        "| Out | In |\n|---|---|\n| the slow cards | the fast ones |",
        "Going first, look out 2 Ferry",
        "Going first, no way out 2 Ferry",
    ] {
        assert_eq!(why(body), None, "{body}");
    }
}

/// Plans all the same, in wordings that nothing finds today: kept here so that whoever reads them too knows which answers are to move.
#[test]
fn what_is_let_past_though_it_is_a_plan() {
    for body in ["Cut Ferry", "-3Made-up Lantern +1Made-up Bell", "- 3 Made-up Lantern + 1 Made-up Bell"] {
        assert_eq!(why(body), None, "{body}");
    }
}

/// One turn given twice, for two builds of theirs, is two plans, each judged by itself.
#[test]
fn two_builds_of_theirs_are_two_plans() {
    let two = |a: u8, b: u8| {
        format!(
            "Against the slow build:\nGoing first, out: 2 Ferry\nGoing first, in: 2 Made-up Bell\n\
             Against the fast build:\nGoing first, out: {a} Made-up Loom\nGoing first, in: {b} Made-up Bell"
        )
    };
    assert_eq!(why(&two(1, 1)), None);
    let said = why(&two(3, 1)).expect("the second cannot be played");
    assert!(said.contains("cannot be played: 3 out and 1 in"), "its own count, and not the sum of both: {said}");
    // One plan whose cards stand on more lines is one all the same.
    assert_eq!(
        why("Going first, out: 2 Ferry\nGoing first, out: 1 Made-up Loom\nGoing first, in: 3 Made-up Bell"),
        None
    );
    let split = "Going first, out: 1 Ferry\nGoing first, in: 2 Made-up Bell\nGoing first, out: 1 Made-up Loom";
    assert_eq!(why(split), None, "it was read whole before, and is");
}

#[test]
fn what_nobody_read_is_no_source() {
    for no in [
        "common sense",
        "inferred",
        "AI analysis",
        "widely known",
        "general knowledge #3",
        "Educated guess",
        "my own judgment, 2026-12-28",
        "intuition",
    ] {
        assert!(matchup_words::general(no), "{no}");
    }
    for yes in [
        "game 2",
        "duel_records",
        "course:marsh",
        "their list",
        "inferred from their list",
        "the person",
        "replay #3 of the regional",
        "a common sense column by the author",
        "first principles",
    ] {
        assert!(!matchup_words::general(yes), "{yes}");
    }
    let play = |refs: &[&str]| Play {
        sources: refs.iter().map(|r| Source { ref_: (*r).into(), note: String::new() }).collect(),
        ..Play::new("m", Kind::Matchup, "Against Bells")
    };
    assert!(matchup_words::unsourced(&play(&["common sense", "inferred"])).is_some());
    assert_eq!(matchup_words::unsourced(&play(&["common sense", "their list"])), None);
}
