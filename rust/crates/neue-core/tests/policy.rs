//! What `prep/policy.rs` says that no Kotlin app said: what a player may hold and read at the table, by the KDE-US Tournament Policy v2.5.
//! The lane `prep-day` holds the rest.

use neue_core::prep::policy::{NO_NOTES, ON_PAPER, RULES};

#[test]
fn a_phone_is_for_neuron_and_life_points_are_on_paper() {
    for (words, section) in [
        ("for NEURON, Konami's own app, and for nothing else", "(\u{a7}II.H)"),
        ("Life Points are kept on paper", "(\u{a7}IV.H)"),
        ("No notes may be read during a match, between games included", ""),
    ] {
        let says = RULES.iter().filter(|rule| rule.contains(words) && rule.contains(section)).count();
        assert_eq!(says, 1, "{words}");
    }
    // Calculators and silenced watches are allowed by the same section: nothing here says that no other device is.
    assert!(RULES.iter().all(|rule| !rule.contains("other device")));
    assert!(ON_PAPER.contains("on paper") && ON_PAPER.contains("NEURON"));
    assert!(NO_NOTES.contains("no notes may be read during it") && NO_NOTES.contains("\u{a7}IV.J"));
}
