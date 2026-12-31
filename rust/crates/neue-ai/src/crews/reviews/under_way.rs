//! A write of a crew's from the moment before its tool runs until it is in the review. The app ended by force between the two would
//! leave what was written with no Keep and no Undo, and nobody told of it: so what stood is written down first, on this device alone,
//! and what is still there when the app opens again is put in the review then.

use neue_core::ai::crew::crew_log::FOLDER;
use neue_core::ai::crew::crew_review::{BOOK, CrewWrite};
use neue_core::ai::crew::review_targets;
use neue_core::ai::memory::ai_memory::safe_id;
use neue_core::kotlinx::{self, Config};
use neue_core::kotlinx_class;

use super::{Before, BookWrite, Reviews, Writer};
use crate::remote::kept;

/// What the review says of one whose tool never answered: the app was ended, or whoever wrote was stopped.
const CLOSED: &str = "Written as the app closed.";
const STOPPED: &str = "Written as it was stopped.";
const FAILED: &str = "Written by a call that failed.";
const LATE: &str = "Written earlier: it could not be put here then.";

/// Where they are kept, under the crews' own folder: no conversation is called this.
fn folder() -> String {
    format!("{FOLDER}/writing")
}

kotlinx_class! {
    /// A resource, and its file's text before.
    #[derive(Debug, Clone, PartialEq, Eq)]
    struct Stood {
        "resource" => resource: String,
        "text" => text: Option<String> = None,
    }
}

kotlinx_class! {
    /// One write under way.
    #[derive(Debug, Clone, PartialEq, Eq)]
    struct UnderWay {
        "crew" => crew: String,
        "task" => task: String,
        "role" => role: String,
        "tool" => tool: String,
        /// The number of the crew's last write then: one of this task's after it is this one, in the review already.
        "after" => after: i32,
        "at" => at: i64,
        "stood" => stood: Vec<Stood>,
    }
}

fn path(by: Writer<'_>) -> String {
    format!("{}/{}.{}.json", folder(), safe_id(by.crew), safe_id(by.task))
}

impl Reviews {
    /// `by`'s `tool` is about to run, and `before` is what it may change, as it stands. A note of `by`'s that is there still is of a write that could
    /// not be put in the review: it is now, first, or it would be lost.
    ///
    /// # Errors
    ///
    /// It could not be written down, or the one before it still cannot: the tool must not run.
    pub fn begins(&self, by: Writer<'_>, tool: &str, before: &Before, now: i64) -> Result<(), String> {
        self.unanswered(by, LATE)?;
        self.stands_now(by, tool, before, now)
    }

    /// The same call of `by`'s is about to write only now, and `before` is what stands by now: what changed since it began is no write of its.
    ///
    /// # Errors
    ///
    /// It could not be written down: the tool must not write.
    pub fn stands_now(&self, by: Writer<'_>, tool: &str, before: &Before, now: i64) -> Result<(), String> {
        let _turn = self.turn();
        let one = UnderWay {
            crew: by.crew.to_string(),
            task: by.task.to_string(),
            role: by.role.to_string(),
            tool: tool.to_string(),
            after: self.known(by.crew)?.iter().map(|w| w.n).max().unwrap_or(0),
            at: now,
            stood: before.iter().map(|(of, was)| Stood { resource: of.clone(), text: was.clone() }).collect(),
        };
        let text = kotlinx::encode(&one, &Config::DEFAULT).map_err(|why| why.what)?;
        self.files.write(&path(by), Some(&text))
    }

    /// What `by` was about to write is in the review, or was not written.
    pub(super) fn ends(&self, by: Writer<'_>) {
        let path = path(by);
        if !self.files.is_none(&path) {
            // One that stays is known by its number when it is found again.
            let _ = self.files.write(&path, None);
        }
    }

    /// As the app opens, before anyone else writes: each that was under way as it closed is put in the review where it was written after
    /// all. What could not be, in words; it is tried again the next time.
    pub fn finishes(&self) -> Vec<String> {
        let mut wrong = Vec::new();
        for name in self.files.list(&folder()) {
            let done = self.finish_at(&format!("{}/{name}", folder()), CLOSED);
            wrong.extend(done.err().map(|why| format!("{name}: {why}")));
        }
        wrong
    }

    /// `by` was stopped in the middle of a write: what it had written by then is put in the review, as [`Self::finishes`] does.
    ///
    /// # Errors
    ///
    /// It could not be: it is tried again as the app opens.
    pub fn cut_off(&self, by: Writer<'_>) -> Result<(), String> {
        self.unanswered(by, STOPPED)
    }

    /// `by`'s tool answered with an error. It may have written before it failed: that is in the review then, and one that did not is let go of.
    ///
    /// # Errors
    ///
    /// It could not be: it is tried again before `by` writes next, and as the app opens.
    pub fn failed(&self, by: Writer<'_>) -> Result<(), String> {
        self.unanswered(by, FAILED)
    }

    fn unanswered(&self, by: Writer<'_>, says: &str) -> Result<(), String> {
        let path = path(by);
        if self.files.is_none(&path) { Ok(()) } else { self.finish_at(&path, says) }
    }

    fn finish_at(&self, path: &str, says: &str) -> Result<(), String> {
        let json = Config { ignore_unknown_keys: true, ..Config::DEFAULT };
        let text = kept(&*self.files, path)?.unwrap_or_default();
        let one: UnderWay = match kotlinx::decode(&text, &json) {
            Ok(one) => one,
            // One that is there and is no note says nothing, now or later: it is said once, and stands in nobody's way.
            Err(why) => return self.files.write(path, None).and(Err(why.what)),
        };
        self.finish(&one, says)?;
        self.files.write(path, None)
    }

    fn finish(&self, one: &UnderWay, says: &str) -> Result<(), String> {
        let by = Writer { crew: &one.crew, task: &one.task, role: &one.role };
        let known = self.known(by.crew)?;
        let there =
            |w: &CrewWrite, of: &str| w.n > one.after && w.task == one.task && w.tool == one.tool && w.resource == of;
        let (mut before, mut book) = (Before::new(), None);
        for Stood { resource, text } in &one.stood {
            let Some((file, kind)) = review_targets::target(&one.tool, resource) else { continue };
            let is = kept(&*self.files, &file)?;
            if is == *text || known.iter().any(|w| there(w, resource)) {
                continue;
            }
            if kind == BOOK {
                book = Some(BookWrite { before: text.clone(), after: is });
            }
            before.push((resource.clone(), text.clone()));
        }
        if before.is_empty() {
            return Ok(());
        }
        let outside = self.outside.of(by.crew, by.task);
        self.put_in(by, (&one.tool, says), (&before, book.as_ref()), &outside, one.at)
    }
}
