//! The words behind an answer that is a sum: a text too long for a fixture is kept there as its SHA-256, which says that it changed
//! and not how. The Rust code makes the same text to make the same sum, so **where the sums agree its words are the kept ones**:
//! [`Words::keep`] writes them to a folder beside the build, and a later change is told against them. The folder is never committed.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::panic::{self, AssertUnwindSafe};
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::{FixtureError, diff, load_lane, read_manifest};

/// How much of a sum names its words: some answers hold no more of one. As many letters may be a number's bits, too, and are taken
/// for a sum only where words with it are known.
const NAME: usize = 16;

/// The longest words kept: what is longer is a picture or a film.
const LONGEST: usize = 4_000_000;

thread_local! {
    /// Every text summed on this thread since [`listen`], by its sum; none while nobody listens.
    static HEARD: RefCell<Option<BTreeMap<String, String>>> = const { RefCell::new(None) };
}

/// The words heard of `sum`, a sum or its first letters.
fn heard(sum: &str) -> Option<String> {
    HEARD.with_borrow(|all| all.as_ref()?.get(sum.get(..NAME)?).cloned())
}

/// From here on every text that is summed is remembered, and none from before.
pub(crate) fn listen() {
    HEARD.set(Some(BTreeMap::new()));
}

/// `bytes`, whose sum is `sum`, where somebody listens and it is words: for a lane that makes its sums by other code.
pub fn summed(sum: &str, bytes: &[u8]) {
    HEARD.with_borrow_mut(|all| {
        if let Some(all) = all.as_mut().filter(|_| bytes.len() <= LONGEST)
            && let Ok(text) = std::str::from_utf8(bytes)
        {
            all.insert(sum[..NAME].to_string(), text.to_string());
        }
    });
}

/// The sums `text` holds, whole or their first letters.
pub(crate) fn sums(text: &str) -> Vec<&str> {
    let hex = |c: char| c.is_ascii_digit() || ('a'..='f').contains(&c);
    let whole = |word: &&str| (word.len() == 64 || word.len() == NAME) && word.chars().all(hex);
    text.split(|c: char| !c.is_ascii_alphanumeric()).filter(whole).collect()
}

/// Every sum in `value`, into `found`.
fn all_sums(value: &Value, found: &mut Vec<String>) {
    match value {
        Value::String(text) => found.extend(sums(text).into_iter().map(String::from)),
        Value::Array(all) => all.iter().for_each(|value| all_sums(value, found)),
        Value::Object(all) => all.values().for_each(|value| all_sums(value, found)),
        _ => {}
    }
}

/// How many of a lane's sums have their words.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Kept {
    /// The sums its answers hold, each once.
    pub sums: usize,
    /// Those whose words are kept now.
    pub words: usize,
    /// The cases whose answer differs, of which nothing is kept.
    pub differ: usize,
}

/// A folder of words, each file named by its sum's first letters.
#[derive(Debug, Clone)]
pub struct Words(PathBuf);

impl Words {
    /// The words in `folder`, which need not be there yet.
    pub fn of(folder: impl Into<PathBuf>) -> Self {
        Self(folder.into())
    }

    /// The words of `sum`: as the code said them since [`Words::keep`] or a comparison began, or as they were kept.
    pub(crate) fn find(&self, sum: &str) -> Option<String> {
        let name = sum.get(..NAME)?;
        heard(sum).or_else(|| std::fs::read_to_string(self.0.join(name)).ok())
    }

    /// Keeps the words of every sum of the lane `name` of the folder `dir` that `answer` still answers with that sum.
    ///
    /// # Errors
    ///
    /// When the lane does not read, or the words cannot be written.
    pub fn keep(&self, dir: &Path, name: &str, answer: &dyn Fn(&Value) -> Value) -> Result<Kept, FixtureError> {
        let lane = load_lane(dir, &read_manifest(dir)?, name)?;
        let io = |error: std::io::Error| FixtureError::Io { path: self.0.clone(), error: error.to_string() };
        std::fs::create_dir_all(&self.0).map_err(io)?;
        let mut kept = Kept::default();
        let mut seen = BTreeSet::new();
        for case in &lane.cases {
            listen();
            // One it panics on differs, and is no end of it.
            let said = panic::catch_unwind(AssertUnwindSafe(|| answer(&case.input)));
            if !said.is_ok_and(|new| diff(&case.expect, &new).is_empty()) {
                kept.differ += 1;
                continue;
            }
            let mut found = Vec::new();
            all_sums(&case.expect, &mut found);
            for sum in found.into_iter().filter(|sum| seen.insert(sum[..NAME].to_string())) {
                let text = heard(&sum);
                kept.sums += usize::from(text.is_some() || sum.len() > NAME);
                if let Some(text) = text {
                    std::fs::write(self.0.join(&sum[..NAME]), text).map_err(io)?;
                    kept.words += 1;
                }
            }
        }
        HEARD.set(None);
        Ok(kept)
    }
}

/// What of `was` and `new` is not the same, with a few letters round it.
pub(crate) fn apart(was: &str, new: &str) -> (String, String) {
    const ROUND: usize = 24;
    let (a, b): (Vec<char>, Vec<char>) = (was.chars().collect(), new.chars().collect());
    let first = a.iter().zip(&b).take_while(|(a, b)| a == b).count();
    let most = a.len().min(b.len()) - first;
    let last = a.iter().rev().zip(b.iter().rev()).take(most).take_while(|(a, b)| a == b).count();
    let part =
        |all: &[char]| all[first.saturating_sub(ROUND)..(all.len() - last + ROUND).min(all.len())].iter().collect();
    (part(&a), part(&b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sum_is_found_whole_or_by_its_first_letters_and_nothing_else_is_one() {
        let whole = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
        assert_eq!(sums(&format!("sha {whole} 12")), [whole]);
        assert_eq!(sums("0123456789abcdef and 0123456789abcde, and 0123456789ABCDEF"), ["0123456789abcdef"]);
    }

    #[test]
    fn only_what_changed_is_said_of_two_texts() {
        let long = "x".repeat(60);
        let (was, new) = (format!("{long}{{\"a\":1}}{long}"), format!("{long}{{\"a\":1,\"b\":2}}{long}"));
        let (was, new) = apart(&was, &new);
        assert!(new.contains(",\"b\":2") && !was.contains('b') && new.len() < 80, "{was} {new}");
        assert_eq!(apart("aa", "aaa"), ("aa".into(), "aaa".into()));
    }

    /// A case the lane panics on differs as any other, and the words of the rest are kept.
    #[test]
    fn a_case_that_panics_differs_and_the_rest_are_kept() {
        let scratch = tempfile::tempdir().expect("a folder");
        let manifest = read_manifest(&crate::committed_dir()).expect("a manifest");
        let lane = load_lane(&crate::committed_dir(), &manifest, "base45").expect("a lane");
        let cases = lane.cases.clone();
        let answer = move |asked: &Value| {
            let at = cases.iter().position(|case| case.input == *asked).expect("a case");
            assert_ne!(at, 1, "a planted mistake");
            cases[at].expect.clone()
        };
        let kept = Words::of(scratch.path()).keep(&crate::committed_dir(), "base45", &answer).expect("kept");
        assert_eq!(kept.differ, 1);
    }
}
