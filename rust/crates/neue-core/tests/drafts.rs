//! What is half written in a dialog, kept on this device (B1674).

use neue_core::ai::drafts::{self, Draft, Drafts, Word};

fn word(text: &str, base: &str) -> Word {
    Word { text: text.into(), base: base.into(), about: String::new() }
}

#[test]
fn what_is_kept_is_read_again_and_what_does_not_read_is_no_draft() {
    let mut all = Drafts::default();
    all.drafts.insert("crew".into(), Draft::of("").with("brief", "Look at the field", ""));
    all.drafts.insert("text|d-1".into(), Draft::of("d-1").with("title", "New", "Old").with("summary", "Same", "Same"));
    assert_eq!(all.drafts["text|d-1"].words.len(), 1, "a field left alone is none of it");
    assert_eq!(drafts::read(&drafts::write(&all).expect("written")), Some(all));
    assert_eq!(drafts::read("{\"later\":1}"), Some(Drafts::default()), "a later build's");
    for text in ["", "{", "[]"] {
        assert_eq!(drafts::read(text), None, "{text}");
    }
    assert!(drafts::DRAFTS_PATH.starts_with("run/"), "this device's alone");
}

/// Nothing written elsewhere meanwhile is lost to an old draft, nor the draft to it.
#[test]
fn a_draft_lies_over_what_it_was_begun_on_and_after_what_changed_since() {
    for (draft, now, says) in [
        (word("Mine", "Old"), "Old", "Mine"),
        (word("", "Old"), "Old", ""),
        (word("Mine", "Old"), "Mine", "Mine"),
        (word("Mine", "Old"), "", "Mine"),
        (word("Mine", "Old"), "Theirs", "Theirs\n\nMine"),
        (word("", "Old"), "Theirs", "Theirs"),
        (word("Old", "Old"), "Theirs", "Theirs"),
    ] {
        assert_eq!(draft.over(now), says, "{draft:?} over {now:?}");
    }
    let draft = Draft::of("d-1").with("why", "Mine", "");
    assert_eq!((draft.over("why", "").as_str(), draft.over("other", "Now").as_str()), ("Mine", "Now"));
}
