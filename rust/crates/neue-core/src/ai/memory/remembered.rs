//! What Ai wrote into its memory by itself, once a chat was over ([`super::reflection`]): which entries, of which chat, and when, a
//! file beside each memory file. The words of the memory stay the person's to edit, so an entry is known here by its print: one that was
//! edited since is nobody's but the person's, and is marked no more. What such an entry took the place of is kept as long as it stands,
//! so that it can be put back.

use crate::kotlin;
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;
use crate::sync::sha256;

use super::memory_review::MemoryChange;

/// The folder in Ai's.
pub const FOLDER: &str = "remembered";
/// How many a file keeps: the oldest go first.
pub const MOST: usize = 40;

const JSON: Config = Config { ignore_unknown_keys: true, ..Config::DEFAULT };

kotlinx_class! {
    /// One call's change to a memory file.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Mark {
        /// Which it is: the same on every device, also once its words are gone.
        "id" => pub id: String,
        /// The chat it comes of.
        "chat" => pub chat: String,
        /// When it was written.
        "at" => pub at: i64,
        /// The prints of the entries it wrote.
        "wrote" => pub wrote: Vec<String> = Vec::new(),
        /// The entries that went, in their own words.
        "took" => pub took: Vec<String> = Vec::new(),
        /// Whether it is done with: taken back, let be, or changed by the person since. Then it holds no words, and says nothing any more
        /// on any device, whatever the file says later.
        "over" => pub over: bool = false,
    }
}

kotlinx_class! {
    /// The marks of one memory file, oldest first.
    #[derive(Debug, Clone, PartialEq, Eq, Default)]
    pub struct Marks {
        /// Each.
        "marks" => pub marks: Vec<Mark> = Vec::new(),
    }
}

/// Where the marks of the memory file at `path` are, both in Ai's folder: "decks/lamps.md" has them in "remembered/decks/lamps.json".
#[must_use]
pub fn path(path: &str) -> String {
    format!("{FOLDER}/{}.json", path.strip_suffix(".md").unwrap_or(path))
}

/// An entry's print.
pub(crate) fn print(entry: &str) -> String {
    sha256::hex_text(kotlin::trim(entry)).chars().take(24).collect()
}

/// As they are kept; none where they do not read.
#[must_use]
pub fn read(text: Option<&str>) -> Option<Marks> {
    text.map_or_else(|| Some(Marks::default()), |text| kotlinx::decode(text, &JSON).ok())
}

/// `marks` as they are kept.
///
/// # Errors
///
/// None that marks can hold.
pub fn write(marks: &Marks) -> Result<String, Failure> {
    kotlinx::encode(marks, &JSON)
}

/// The mark of `change`, written of the chat called `chat` at `at`.
#[must_use]
pub fn of(change: &MemoryChange, chat: &str, at: i64) -> Mark {
    let wrote: Vec<String> = change.added.iter().map(|entry| print(entry)).collect();
    let took: Vec<String> = change.removed.iter().map(|entry| print(entry)).collect();
    let id = print(&format!("{chat}\n{at}\n{}\n{}", wrote.join(" "), took.join(" ")));
    Mark { id, chat: chat.to_string(), at, wrote, took: change.removed.clone(), over: false }
}

impl Mark {
    /// What it changed, given what stands in its file now; none where the person changed all of it since, or put it back.
    #[must_use]
    pub fn stands(&self, path: &str, entries: &[String]) -> Option<MemoryChange> {
        if self.over {
            return None;
        }
        let added: Vec<String> = entries.iter().filter(|entry| self.wrote.contains(&print(entry))).cloned().collect();
        let removed: Vec<String> = self.took.iter().filter(|entry| !entries.contains(entry)).cloned().collect();
        let gone = if self.wrote.is_empty() { removed.is_empty() } else { added.is_empty() };
        (!gone).then(|| MemoryChange { path: path.to_string(), added, removed })
    }

    /// Done with it, and with the words it held.
    pub fn end(&mut self) {
        (self.wrote, self.took, self.over) = (Vec::new(), Vec::new(), true);
    }
}

impl Marks {
    /// With `mark` too.
    #[must_use]
    pub fn with(mut self, mark: Mark) -> Self {
        self.marks.push(mark);
        self.bounded()
    }

    /// Those of which nothing stands among `entries` are over: an entry of the same words one day is somebody else's. Not those made since the
    /// file was `written`: a sync may bring the marks before the memory they are of.
    pub fn settle(&mut self, entries: &[String], written: i64) {
        self.marks
            .iter_mut()
            .filter(|m| !m.over && m.at <= written && m.stands("", entries).is_none())
            .for_each(Mark::end);
    }

    /// Each once, one that is over anywhere being over; oldest first, and only so many.
    fn bounded(mut self) -> Self {
        self.marks.sort_by(|a, b| a.at.cmp(&b.at).then_with(|| a.id.cmp(&b.id)).then_with(|| b.over.cmp(&a.over)));
        self.marks.dedup_by(|a, b| a.id == b.id);
        let over = self.marks.len().saturating_sub(MOST);
        self.marks.drain(..over);
        self
    }
}

/// Two devices' marks of one file made one: every one of either, and one that is over on either is over. None where one side does not
/// read.
#[must_use]
pub fn joined(mine: &str, theirs: &str) -> Option<String> {
    let (mut mine, theirs) = (read(Some(mine))?, read(Some(theirs))?);
    mine.marks.extend(theirs.marks);
    write(&mine.bounded()).ok()
}
