//! What a Deep sleep that was cut off keeps of its answers (LATER 57): where it lies, that it comes back as it was written, and which answer
//! still stands.

use neue_core::ai::brain::sleep::sleep;
use neue_core::ai::brain::sleep::sleep_half::{self, Half, Told};
use neue_core::ai::chat::Usage;
use neue_core::sync::sha256;

fn half() -> Half {
    let used = Usage { input: 100, output: 7, cost_usd: Some(0.25), ..Usage::default() };
    let told = Told { ask: "q1/before/1".into(), of: sha256::hex(b"What now?"), said: "Card 3".into(), used };
    Half { n: 4, on: "c-made made-up".into(), told: vec![told] }
}

#[test]
fn it_comes_back_as_it_was_written() {
    assert_eq!(sleep_half::read(&sleep_half::write(&half()).expect("written")), Some(half()));
    assert_eq!(sleep_half::read("{\"n\":"), None);
}

/// A name in the sleeps' own folder is a sleep's to whoever reads that folder, and a check of the data would call this one damaged.
#[test]
fn it_lies_beside_the_sleeps_and_not_among_them() {
    let path = sleep_half::path("deck-1");
    assert_eq!(path, "brain/deck-1/deep.json");
    assert!(!path.starts_with(&sleep::sleeps_path("deck-1")));
}

#[test]
fn an_answer_stands_for_the_message_it_was_given_to_alone() {
    let ask = |key: &str, message: &str| (key.to_string(), message.to_string());
    let half = half();
    assert_eq!(half.of(&ask("q1/before/1", "What now?")).map(|told| told.said.as_str()), Some("Card 3"));
    assert_eq!(half.of(&ask("q1/before/1", "What then?")), None);
    assert_eq!(half.of(&ask("q1/after/1", "What now?")), None);
}
