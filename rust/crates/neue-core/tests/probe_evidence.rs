//! The critic's probe for entry 5: numbers a tool computed, written as a person writes them. Prints, asserts nothing.
#![allow(missing_docs)]
use neue_core::ai::evidence::evidence::{Source, Verdict, judge};
#[test]
fn what_is_refused_today() {
    let odds = Source::new("hand_odds", "{}", "\u{201c}Made-up\u{201d}, 40 cards, Lamps \u{2265} 1:\ngoing first (5 cards): 74.2%\ngoing second (6 cards): 80.8%");
    let calc = Source::new("calculate", "{}", "0.7418*0.5 = 0.3709 (37.09%)");
    let small = Source::new("calculate", "{}", "3/40 = 0.075 (7.5%)");
    let spawn = Source::new("agent_inbox", "{}", "Lamps in the opening hand: 74.2%");
    for (what, text, s) in [
        ("as printed", "You see a Lamp 74.2% of the time.", &odds),
        ("rounded", "You see a Lamp 74% of the time.", &odds),
        ("rounded to a half", "You see a Lamp about 75% of the time.", &odds),
        ("three in four", "You see a Lamp about 3 in 4 games.", &odds),
        ("four in five", "Going second you see a Lamp 4 in 5 games.", &odds),
        ("the rest", "You miss a Lamp 25.8% of the time.", &odds),
        ("the difference", "Going second adds 6.6% to it.", &odds),
        ("a finer digit", "You see a Lamp 74.18% of the time.", &odds),
        ("in words", "You see a Lamp 74.2 percent of the time.", &odds),
        ("1 in 13", "One Kettle is there 1 in 13 hands.", &small),
        ("a calculation", "Both are there 37.1% of the time.", &calc),
        ("a line, by hand_odds", "This line goes off 74.2% of the time.", &odds),
        ("the opening of a line", "The line starts with a Lamp, which the opening hand holds 74.2% of the time.", &odds),
        ("a line, by calculate", "The combo reaches the board 37.1% of the time.", &calc),
        ("a spawn's answer", "You see a Lamp 74.2% of the time.", &spawn),
    ] {
        let v = judge(text, std::slice::from_ref(s), "p", 0, &[], &|_| false);
        let said = match v { Verdict::Words => "NOT READ AS A NUMBER".into(), Verdict::Proved(_) => "proved".to_string(), Verdict::Refused(w) => format!("REFUSED {}", w.chars().take(95).collect::<String>()) };
        println!("{what:24} {said}");
    }
}
