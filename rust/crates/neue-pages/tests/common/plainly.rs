//! No note and no dialog of the app speaks with the system's words (B1750). Asked of every screen that any test lays out.

use neue_kit::layout::Placed;
use neue_kit::reader::{Said, What};
use neue_profile::plain;

use super::alike::Asked;

/// What a terminal may answer, which the setup of a plan's program explains by those very words.
const QUOTED: [&str; 1] = ["Permission denied"];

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
