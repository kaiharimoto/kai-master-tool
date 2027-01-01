//! What is said at the next start where not a byte was free as the app went (B1869): a file made beforehand, as the app opens, whose length is
//! the message. To cut a file takes no room, and nothing else that says a word can be relied on then.

use neue_profile::DataRoot;

/// Where it lies: on this device alone, as all of that folder does.
pub const PATH: &str = "operator/unkept";
/// How long it is while nothing was lost: longer than any message.
const WHOLE: u64 = 256;

/// What may be lost, by the names a person has for it. Each has its place for good: another version may read what this one left.
const KINDS: [&str; 7] = [
    "the deck",
    "the duel",
    "the World",
    "the slides",
    "what you were writing to Ai",
    "what you were writing",
    "your settings, webs or events",
];

/// Said where the file was cut for something else before, and there is no room to make it whole first: nothing is called lost that may not be.
const SOMETHING: &str = "something of yours";

/// Which of [`KINDS`] `name` is, as the last line of the log and the question at the close have it.
fn kind(name: &str) -> usize {
    match name {
        "the duel" => 1,
        "the slides" => 3,
        name if name.starts_with("the World") => 2,
        name if name.starts_with("the words typed to") || name.starts_with("what you were writing to") => 4,
        "what was being written" | "what you were writing" => 5,
        name if name.contains("settings") || name.starts_with("your ") => 6,
        _ => 0,
    }
}

/// It is there from now on, and says nothing.
pub(crate) fn is_ready(root: &DataRoot) {
    if root.size(PATH).is_ok_and(|size| size == WHOLE) {
        return;
    }
    let bytes = vec![b'.'; usize::try_from(WHOLE).unwrap_or_default()];
    let _ = root.create_dir("operator").and_then(|()| root.write(PATH, &bytes));
}

/// `what` was lost, said to the next start with no room for a word, in the place of what was said before.
pub(crate) fn says<T: AsRef<str>>(root: &DataRoot, what: &[T]) {
    let all = what.iter().fold(0_u64, |all, name| all | 1 << kind(name.as_ref()));
    if all == 0 || root.size(PATH).is_ok_and(|size| size == all) {
        return;
    }
    if root.size(PATH).is_ok_and(|size| size < all) {
        is_ready(root);
    }
    let _ = root.cut(PATH, if root.size(PATH).is_ok_and(|size| size < all) { 0 } else { all });
}

/// What the last run said was lost; nothing where it said nothing.
pub(crate) fn heard(root: &DataRoot) -> Vec<&'static str> {
    let Some(all) = root.size(PATH).ok().filter(|size| *size < WHOLE) else { return Vec::new() };
    if all == 0 {
        return vec![SOMETHING];
    }
    KINDS.iter().enumerate().filter(|(at, _)| all & (1 << at) != 0).map(|(_, name)| *name).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::last;

    #[test]
    fn the_length_of_a_file_says_what_was_lost() {
        let folder = DataRoot::scratch().expect("a folder");
        let root = folder.root();
        assert!(heard(root).is_empty(), "before there is one");
        is_ready(root);
        assert!(heard(root).is_empty());
        says(root, &[last::DECK, "your webs", last::SETTINGS]);
        assert_eq!(heard(root), ["the deck", "your settings, webs or events"]);
        is_ready(root);
        assert!(heard(root).is_empty(), "said once");
        let all = [last::DUEL, last::WORLD, last::SLIDES, last::UNSENT, last::DRAFTS];
        says(root, &all);
        assert_eq!(heard(root), KINDS[1..6]);
        is_ready(root);
        says(root, &["the World", "what you were writing to Ai", "what you were writing", "the slides", "the duel"]);
        assert_eq!(heard(root), KINDS[1..6], "by the question's names as well");
        // Said anew it is what is so now, longer or shorter; with no room to be made longer, it names nothing wrongly.
        says(root, &[last::DECK]);
        says(root, &[last::DUEL]);
        assert_eq!(heard(root), ["the duel"]);
        root.refuse_place(PATH, false);
        says(root, &[last::DECK]);
        let full = |root: &DataRoot| root.cut(PATH, 0);
        full(root).expect("cut");
        assert_eq!(heard(root), [SOMETHING]);
    }
}
