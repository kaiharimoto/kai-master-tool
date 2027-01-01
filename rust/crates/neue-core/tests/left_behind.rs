//! Which deck is gone long enough for what it left to go, and which of its files those are.

use neue_core::kotlinx::Map;
use neue_core::sync::left_behind;
use neue_core::sync::sync::Version;

const DAY: i64 = 24 * 3_600_000;

#[test]
fn a_deck_is_long_gone_after_thirty_days_and_only_where_it_was_deleted() {
    let now = 1_800_000_000_000;
    let of = |path: &str, at: i64, deleted: bool| {
        let hash = if deleted { String::new() } else { "h".to_string() };
        (path.to_string(), Version { hash, at, device: "d".into(), deleted, guide: None })
    };
    let agreed = Map(vec![
        of("decks/long.json", now - left_behind::AFTER_MS, true),
        of("decks/late.json", now - 30 * DAY + 1, true),
        of("decks/here.json", now - 90 * DAY, false),
        of("decks/to-come.json", now + DAY, true),
        of("decks/never.json", 0, true),
        of("decks/before.json", i64::MIN, true),
        of("webs/w.json", now - 90 * DAY, true),
    ]);
    assert_eq!(left_behind::decks(&agreed, now), ["long"]);
    assert!(left_behind::long_ago(now - 30 * DAY, now) && !left_behind::long_ago(now, now));
}

#[test]
fn what_may_hold_a_persons_words_is_not_ais() {
    for path in ["ai/brain/a/chapters.json", "ai/goals/a.json", "ai/remembered/guides/a.json"] {
        assert!(left_behind::is_ais(path), "{path}");
    }
    for path in ["ai/guides/a.notes.json", "ai/decks/a.md", "duel/combos/a.json", "effects/goldfish/a.json"] {
        assert!(!left_behind::is_ais(path), "{path}");
    }
}
