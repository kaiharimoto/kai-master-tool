//! What the person said no to in the list of questions, asked before a write is kept by anybody but them. A no is carried out as it is said; where that
//! could not be, the write waits on in the review, and the no stands.

use std::path::Path;

use neue_core::ai::crew::crew_review::CrewWrite;
use neue_core::ai::crew::proven_alone;
use neue_core::ai::questions::tray::{self, Tray};

use super::Reviews;
use crate::remote::kept;

/// Said of a write they said no to.
const NO: &str = "The person said no to this write in the list of questions. It waits only because that could not be carried out yet: nobody else keeps it, unless they take their no back.";
/// Said of another that says the same.
const SAME: &str =
    "The person said no to the same in another write, in the list of questions: this one is theirs to decide.";

impl Reviews {
    /// Every list of questions, whichever deck's.
    fn questions(&self) -> Result<Vec<Tray>, String> {
        let read = |name: String| {
            let path = format!("{}/{name}", tray::FOLDER);
            let unread = || {
                format!(
                    "Whether the person said no to this write is not known: {path} is there and could not be read. Nothing was kept."
                )
            };
            let text = kept(&*self.files, &path).map_err(|_| unread())?;
            text.map(|text| tray::read(&text).ok_or_else(unread)).transpose()
        };
        let is_one = |name: &String| Path::new(name).extension().is_some_and(|end| end.eq_ignore_ascii_case("json"));
        let all = self.files.list(tray::FOLDER).into_iter().filter(is_one);
        all.filter_map(|name| read(name).transpose()).collect()
    }

    /// Nothing where the person said no to the write `n` of `conversation` in none of them.
    pub(super) fn no_stands(&self, conversation: &str, n: i32) -> Result<(), String> {
        let no = self.questions()?.iter().any(|tray| proven_alone::no_to(tray, conversation, n).is_some());
        if no { Err(NO.to_string()) } else { Ok(()) }
    }

    /// Whether somebody who is not the person may keep `w` of `conversation`, by what the person said no to: that write, or the same in another.
    ///
    /// # Errors
    ///
    /// They may not, or a list of questions does not read.
    pub fn may_keep(&self, conversation: &str, w: &CrewWrite) -> Result<(), String> {
        self.no_stands(conversation, w.n)?;
        let same = self.questions()?.iter().any(|tray| proven_alone::no_to_the_same(tray, w).is_some());
        if same { Err(SAME.to_string()) } else { Ok(()) }
    }
}
