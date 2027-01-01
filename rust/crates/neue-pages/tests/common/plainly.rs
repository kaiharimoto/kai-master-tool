//! No note and no dialog of the app speaks with the system's words (B1750). Asked of every screen that any test lays out.

use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Mutex, PoisonError};

use neue_kit::layout::Placed;
use neue_kit::reader::{Said, What};
use neue_profile::plain;

/// What a terminal may answer, which the setup of a plan's program explains by those very words.
const QUOTED: [&str; 1] = ["Permission denied"];

/// The screens that were asked already, by what is on them: a frame that changed none of it is asked once.
#[derive(Default)]
pub struct Asked(Mutex<Option<HashSet<u64>>>);

impl Asked {
    /// None asked yet.
    pub const fn none() -> Self {
        Asked(Mutex::new(None))
    }

    /// Whether nothing of `names` has been asked before.
    pub fn is_new(&self, names: &[String]) -> bool {
        let mut hasher = DefaultHasher::new();
        names.hash(&mut hasher);
        self.0.lock().unwrap_or_else(PoisonError::into_inner).get_or_insert_default().insert(hasher.finish())
    }
}

/// # Panics
///
/// Where a note or a dialog of `page` joins a system's words to its own.
pub fn asks(page: &Placed) {
    static ASKED: Asked = Asked::none();
    if !ASKED.is_new(&page.readings().into_iter().map(|said| said.value).collect::<Vec<_>>()) {
        return;
    }
    let page = page.said();
    let speaks = |said: &&Said| matches!(said.what, What::Note | What::Dialog);
    for said in page.all().into_iter().filter(speaks).flat_map(Said::all) {
        for words in [Some(&said.name), said.more.as_ref()].into_iter().flatten() {
            let ours = QUOTED.contains(&words.as_str()) || plain(words) == *words;
            assert!(ours, "the system's own words, for `neue_profile::plain` where they are joined: {words}");
        }
    }
}
