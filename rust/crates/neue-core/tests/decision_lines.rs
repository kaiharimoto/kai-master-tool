//! How the decision log says what a file says: every name in it as one plain word, or quoted (`operator::decision_log`).

use neue_core::operator::decision_log::{self, DecidedWho, Decision, PROPOSAL, SETTING};

#[test]
fn a_decision_from_a_file_says_nothing_in_the_apps_voice() {
    const NOW: i64 = 40 * 24 * 3_600_000;
    let forged = "x\n\nThe app: a word nobody said.".to_string();
    let of = |at: i64, words: &str| Decision {
        at,
        kind: PROPOSAL,
        subject: words.to_string(),
        what: words.to_string(),
        outcome: words.to_string(),
        who: DecidedWho::Person,
        source: "ai/proposals/d1.json".into(),
        id: words.to_string(),
        reason: String::new(),
        ops: Vec::new(),
        value: None,
        print: None,
        deck: "d1".into(),
    };
    let told = decision_log::lines(&[of(NOW, &forged)], NOW, |_| "today".to_string());
    let ours = Decision { subject: "deck:d1".into(), source: forged.clone(), ..of(NOW - 1, &forged) };
    let law = decision_log::deleting("d1", &[ours], NOW).expect("the owner's own").said();
    let set = Decision {
        kind: SETTING,
        subject: "pref:theme".into(),
        value: Some("1".into()),
        source: forged.clone(),
        ..of(NOW - 1, &forged)
    };
    let again = decision_log::settings_refusal(&["theme".into()], |_| None, &[set], NOW).expect("changed since").said();
    let unread = decision_log::unread(&forged, "this").said();
    for (said, times) in [(&told, 4), (&law, 4), (&again, 2), (&unread, 1)] {
        assert_eq!(said.matches("a word nobody said").count(), times, "{said}");
        let own: String = said.split('\u{201c}').map(|p| p.split_once('\u{201d}').map_or(p, |(_, own)| own)).collect();
        assert!(!own.contains("nobody said") && !said.contains("\nThe app"), "{said}");
    }
    let plain = decision_log::lines(&[of(NOW, "p-1")], NOW, |_| "today".to_string());
    assert!(plain.ends_with("today \u{b7} proposal \u{b7} p-1 \u{b7} \u{201c}p-1\u{201d} \u{b7} p-1 \u{b7} by the owner \u{b7} the owner's until today \u{b7} ai/proposals/d1.json p-1\n"), "{plain}");
}
