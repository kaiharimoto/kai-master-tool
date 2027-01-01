//! `core/ai/report/book/BookSuggestions.kt`: Editor Suggestions, the person's markup of a guide as its editor, kept at
//! `guides/<deck>.suggestions.json`.
//!
//! **A suggestion is never an edit**: nothing here changes the book. Who writes what is kept apart as Kotlin keeps it:
//! [`editor`] is the person's own controls and nothing else's, [`writer`] only appends an answer or a comment signed by
//! code, and a suggestion is cleared only when [`change`] sees its change in the guide, never on the writer's word.
//!
//! The file is a person's data: a suggestion that does not read is kept apart and written back, and a file that does not
//! read at all is kept whole and never merged into.
//!
//! Parity lane: `guide-suggestions`.

use std::collections::HashSet;

use super::book_notes::as_list;
use super::guide_book::{Block, GuideBook};
use crate::ai::memory::ai_memory;
use crate::json::{self, Element, Object};
use crate::kotlin;
use crate::kotlinx::{self, Config, Failure, Typed};
use crate::kotlinx_class;
use crate::sync::sync_merges::takes_theirs;

/// `BookSuggestions.RETITLE`.
pub const RETITLE: &str = "retitle";
/// `BookSuggestions.MOVE`.
pub const MOVE: &str = "move";
/// `BookSuggestions.DELETE`.
pub const DELETE: &str = "delete";
/// `BookSuggestions.CHANGE`.
pub const CHANGE: &str = "change";
/// `BookSuggestions.KINDS`.
pub const KINDS: &[&str] = &[RETITLE, "comment", MOVE, DELETE, CHANGE];

/// `BookSuggestions.OPEN`.
pub const OPEN: &str = "OPEN";
/// `BookSuggestions.CLEARED`.
pub const CLEARED: &str = "CLEARED";
/// `BookSuggestions.WITHDRAWN`.
pub const WITHDRAWN: &str = "WITHDRAWN";

/// `BookSuggestions.SAID`: a comment.
pub(crate) const SAID: &str = "said";
/// `BookSuggestions.DONE`: the writer's answer that the change is made.
pub const DONE: &str = "done";
/// `BookSuggestions.DECLINED`: the writer's answer that it will not be.
pub const DECLINED: &str = "declined";
/// `BookSuggestions.REOPENED`.
pub const REOPENED: &str = "reopened";
/// `BookSuggestions.WITHDREW`.
pub const WITHDREW: &str = "withdrawn";

/// `BookSuggestions.PERSON`: who wrote a thread's entry when it was the person.
pub(crate) const PERSON: &str = "person";

/// `BookSuggestions.TEXT_MAX`.
pub const TEXT_MAX: usize = 4_000;
/// `BookSuggestions.TITLE_MAX`.
pub const TITLE_MAX: usize = 200;
/// `BookSuggestions.QUOTE_MAX`.
const QUOTE_MAX: usize = 1_000;

/// `BookSuggestions.JSON`.
const JSON: Config = Config { ignore_unknown_keys: true, pretty_print: true, ..Config::DEFAULT };

kotlinx_class! {
    /// `BookSuggestions.Pass`: a named, saved set of suggestions.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Pass {
        /// Its id.
        "id" => pub id: String,
        /// Its name.
        "name" => pub name: String,
        /// When it was made.
        "at" => pub at: i64 = 0,
        /// When it was last saved.
        "savedAt" => pub saved_at: i64 = 0,
        /// Whether the person marked it done, for their own record.
        "done" => pub done: bool = false,
        /// When.
        "doneAt" => pub done_at: i64 = 0,
    }
}

impl Pass {
    /// `touched`: when the person last touched the pass itself.
    #[must_use]
    pub fn touched(&self) -> i64 {
        self.at.max(self.saved_at).max(self.done_at)
    }
}

kotlinx_class! {
    /// `BookSuggestions.Target`: a chapter, a section of it or a block of that, by id; none for the whole book.
    #[derive(Debug, Clone, PartialEq, Default)]
    pub struct Target {
        /// The chapter.
        "chapter" => pub chapter: String = String::new(),
        /// The section.
        "section" => pub section: String = String::new(),
        /// The block.
        "block" => pub block: String = String::new(),
    }
}

impl Target {
    /// `id`: the block's, else the section's, else the chapter's; blank for the book.
    #[must_use]
    pub fn id(&self) -> &str {
        [&self.block, &self.section].into_iter().find(|id| !id.is_empty()).unwrap_or(&self.chapter)
    }

    /// `level`.
    #[must_use]
    pub fn level(&self) -> &'static str {
        if !self.block.is_empty() {
            "block"
        } else if !self.section.is_empty() {
            "section"
        } else if !self.chapter.is_empty() {
            "chapter"
        } else {
            "book"
        }
    }
}

kotlinx_class! {
    /// `BookSuggestions.Signed`: who the writer was, stamped by code and never read from a model's input.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Signed {
        /// `ai` or `claude`.
        "by" => pub by: String,
        /// The name it went by.
        "name" => pub name: String,
        /// The model, in words.
        "model" => pub model: String = String::new(),
        /// Its connection.
        "connection" => pub connection: String = String::new(),
        /// Whether the model is the one asked for, not one the provider said answered.
        "asked" => pub asked: bool = false,
        /// When.
        "at" => pub at: i64 = 0,
    }
}

impl Signed {
    /// `words`: "Ai · a model · a connection".
    #[must_use]
    pub fn words(&self) -> String {
        let model = if self.asked && !kotlin::is_blank(&self.model) {
            format!("{} (asked for)", self.model)
        } else {
            self.model.clone()
        };
        let parts = [&self.name, &model, &self.connection];
        parts.into_iter().filter(|p| !kotlin::is_blank(p)).cloned().collect::<Vec<_>>().join(" \u{b7} ")
    }
}

kotlinx_class! {
    /// `BookSuggestions.Comment`: one entry of a thread, the person's or the writer's.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Comment {
        /// Its words.
        "text" => pub text: String,
        /// When.
        "at" => pub at: i64,
        /// Who: the person unless it says so.
        "by" => pub by: String = PERSON.to_string(),
        /// What it is.
        "kind" => pub kind: String = SAID.to_string(),
        /// The writer's name.
        "name" => pub name: String = String::new(),
        /// Its model.
        "model" => pub model: String = String::new(),
        /// Its connection.
        "connection" => pub connection: String = String::new(),
        /// Whether the model is the one asked for.
        "asked" => pub asked: bool = false,
        /// What a done change was.
        "changed" => pub changed: String = String::new(),
    }
}

impl Comment {
    /// The person's own entry.
    fn person(text: &str, at: i64, kind: &str) -> Self {
        Self {
            text: words_of(text, TEXT_MAX),
            at,
            by: PERSON.to_string(),
            kind: kind.to_string(),
            name: String::new(),
            model: String::new(),
            connection: String::new(),
            asked: false,
            changed: String::new(),
        }
    }

    /// The writer's, signed.
    fn writer_says(text: &str, signed: &Signed, kind: &str, changed: &str) -> Self {
        Self {
            text: words_of(text, TEXT_MAX),
            at: signed.at,
            by: signed.by.clone(),
            kind: kind.to_string(),
            name: signed.name.clone(),
            model: signed.model.clone(),
            connection: signed.connection.clone(),
            asked: signed.asked,
            changed: words_of(changed, 200),
        }
    }

    /// `writer`: whether it is the writer's.
    #[must_use]
    pub fn writer(&self) -> bool {
        self.by != PERSON
    }

    /// `signed`: the writer who signed it, none for the person's.
    #[must_use]
    pub fn signed(&self) -> Option<Signed> {
        self.writer().then(|| Signed {
            by: self.by.clone(),
            name: self.name.clone(),
            model: self.model.clone(),
            connection: self.connection.clone(),
            asked: self.asked,
            at: self.at,
        })
    }
}

kotlinx_class! {
    /// `BookSuggestions.Suggestion`: one suggestion of the person's.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Suggestion {
        /// Its id.
        "id" => pub id: String,
        /// Its pass.
        "pass" => pub pass: String,
        /// What it asks for.
        "kind" => pub kind: String,
        /// Where.
        "target" => pub target: Target = Target::default(),
        /// The person's words.
        "text" => pub text: String = String::new(),
        /// For a retitle, the title wanted.
        "title" => pub title: String = String::new(),
        /// What the book said.
        "was" => pub was: String = String::new(),
        /// For a move, the order wanted.
        "order" => pub order: Vec<String> = Vec::new(),
        /// When the person last changed its words.
        "at" => pub at: i64 = 0,
        /// The target as it was when it was made or reopened.
        "basis" => pub basis: String = String::new(),
        /// Where it stands.
        "state" => pub state: String = OPEN.to_string(),
        /// Since when.
        "stateAt" => pub state_at: i64 = 0,
        /// Who cleared it.
        "cleared" => pub cleared: Option<Signed> = None,
        /// Its conversation.
        "thread" => pub thread: Vec<Comment> = Vec::new(),
    }
}

/// The latest of some entries, the first of two at one time.
fn latest<'a, T>(items: impl Iterator<Item = &'a T>, at: impl Fn(&T) -> i64) -> Option<&'a T> {
    let mut best: Option<&T> = None;
    for x in items {
        if best.is_none_or(|b| at(x) > at(b)) {
            best = Some(x);
        }
    }
    best
}

impl Suggestion {
    /// `answer`: the writer's latest answer, done or declined.
    #[must_use]
    pub fn answer(&self) -> Option<&Comment> {
        latest(self.thread.iter().filter(|c| c.kind == DONE || c.kind == DECLINED), |c| c.at)
    }

    /// `declined`: open, but declined by the writer with no word from the person since.
    #[must_use]
    pub fn declined(&self) -> bool {
        self.state == OPEN
            && self
                .answer()
                .is_some_and(|a| a.kind == DECLINED && !self.thread.iter().any(|c| !c.writer() && c.at > a.at))
    }

    /// `newForWriter()`: the person's words since the writer last spoke on it.
    #[must_use]
    pub fn new_for_writer(&self) -> Vec<&Comment> {
        let last = self.thread.iter().filter(|c| c.writer()).map(|c| c.at).max().unwrap_or(i64::MIN);
        self.thread.iter().filter(|c| !c.writer() && c.at > last && !kotlin::is_blank(&c.text)).collect()
    }

    /// `last`: the last word in its thread.
    #[must_use]
    pub fn last(&self) -> Option<&Comment> {
        latest(self.thread.iter(), |c| c.at)
    }
}

/// `BookSuggestions`.
#[derive(Debug, Clone, PartialEq)]
pub struct BookSuggestions {
    /// The file's version.
    pub version: i32,
    /// The passes.
    pub passes: Vec<Pass>,
    /// The suggestions.
    pub items: Vec<Suggestion>,
    /// What would not read as one, as it was.
    pub unread: Vec<Element>,
}

impl Default for BookSuggestions {
    fn default() -> Self {
        Self { version: 1, passes: Vec::new(), items: Vec::new(), unread: Vec::new() }
    }
}

impl BookSuggestions {
    /// `whole`: a file this build could not read at all, never written over.
    #[must_use]
    pub fn whole(&self) -> bool {
        self.unread.iter().any(|e| matches!(e, Element::Primitive { .. } | Element::Null))
    }

    /// `of(id)`.
    #[must_use]
    pub fn of(&self, id: &str) -> Option<&Suggestion> {
        self.items.iter().find(|s| s.id == id)
    }

    /// `pass(id)`.
    #[must_use]
    pub fn pass(&self, id: &str) -> Option<&Pass> {
        self.passes.iter().find(|p| p.id == id)
    }

    /// `latest`: the pass made last.
    #[must_use]
    pub fn latest(&self) -> Option<&Pass> {
        latest(self.passes.iter(), |p| p.at)
    }

    /// `passNamed(name)`: a pass by its id or its name in any case, else the latest when none is named.
    #[must_use]
    pub fn pass_named(&self, name: Option<&str>) -> Option<&Pass> {
        let n = kotlin::trim(name.unwrap_or_default());
        if n.is_empty() {
            return self.latest();
        }
        self.pass(n).or_else(|| self.passes.iter().find(|p| kotlin::equals_ignore_case(&p.name, n)))
    }

    /// `inPass(id)`.
    #[must_use]
    pub fn in_pass(&self, id: &str) -> Vec<&Suggestion> {
        self.items.iter().filter(|s| s.pass == id).collect()
    }

    /// `open(pass)`: its open suggestions, declined ones among them, oldest first.
    #[must_use]
    pub fn open(&self, pass: &str) -> Vec<&Suggestion> {
        let mut out: Vec<&Suggestion> = self.in_pass(pass).into_iter().filter(|s| s.state == OPEN).collect();
        out.sort_by_key(|s| s.at);
        out
    }

    /// `clearedIn(pass)`.
    #[must_use]
    pub fn cleared_in(&self, pass: &str) -> Vec<&Suggestion> {
        self.in_pass(pass).into_iter().filter(|s| s.state == CLEARED).collect()
    }

    /// `finished(pass)`: nothing open in a pass that has something.
    #[must_use]
    pub fn finished(&self, pass: &str) -> bool {
        !self.in_pass(pass).is_empty() && self.open(pass).is_empty()
    }

    /// `orphans(book)`: the suggestions whose part a rewrite took out. They wait, never dropped.
    #[must_use]
    pub fn orphans(&self, book: &GuideBook) -> Vec<&Suggestion> {
        // Once for all of them: the reader asks this as often as it is drawn, and a year's are many.
        let parts: HashSet<String> = (book.chapters.iter())
            .flat_map(|c| c.sections.iter().map(|s| s.id.clone()).chain(std::iter::once(c.id.clone())))
            .chain(book.blocks().map(Block::id))
            .collect();
        self.items
            .iter()
            .filter(|s| !s.target.id().is_empty() && !parts.contains(s.target.id()) && s.state != WITHDRAWN)
            .collect()
    }

    /// The document with one suggestion changed.
    fn with(&self, id: &str, change: impl Fn(&mut Suggestion)) -> Self {
        let mut next = self.clone();
        next.items.iter_mut().filter(|s| s.id == id).for_each(change);
        next
    }

    /// The document with one pass changed.
    fn with_pass(&self, id: &str, change: impl Fn(&mut Pass)) -> Self {
        let mut next = self.clone();
        next.passes.iter_mut().filter(|p| p.id == id).for_each(change);
        next
    }

    fn touch(&self, pass: &str, at: i64) -> Self {
        self.with_pass(pass, |p| p.saved_at = p.saved_at.max(at))
    }
}

/// `text.trim().take(max)`.
fn words_of(text: &str, max: usize) -> String {
    crate::ai::take(kotlin::trim(text), max)
}

/// `BookSuggestions.Change`: what a suggestion's target is in the book, and whether the change it asks for is there: the
/// code that clears a suggestion.
pub mod change {
    use super::{DELETE, MOVE, RETITLE, Suggestion, Target};
    use crate::ai::report::book::guide_book::{self, Chapter, GuideBook, Section};
    use crate::ai::report::reader_guide;
    use crate::kotlin;
    use crate::kotlinx::Failure;

    /// `Change.GONE`.
    const GONE: &str = "gone";

    fn chapter_of<'a>(book: &'a GuideBook, target: &Target) -> Option<&'a Chapter> {
        book.chapters.iter().find(|c| c.id == target.chapter)
    }

    fn section_of<'a>(c: &'a Chapter, target: &Target) -> Option<&'a Section> {
        c.sections.iter().find(|s| s.id == target.section)
    }

    /// `Change.basis(book, kind, target)`: an order for a move, else a hash of what the target holds now.
    ///
    /// # Errors
    ///
    /// A block kept as it was that kotlinx cannot write.
    pub fn basis(book: &GuideBook, kind: &str, target: &Target) -> Result<String, Failure> {
        if kind == MOVE {
            return Ok(order(book, target).join(","));
        }
        Ok(content(book, target)?.map_or_else(|| GONE.to_string(), |c| reader_guide::hash_of(&c)))
    }

    /// `Change.order(book, target)`: the book's chapters now, or a chapter's sections.
    #[must_use]
    pub fn order(book: &GuideBook, target: &Target) -> Vec<String> {
        if target.chapter.is_empty() {
            return book.chapters.iter().map(|c| c.id.clone()).collect();
        }
        chapter_of(book, target).map(|c| c.sections.iter().map(|s| s.id.clone()).collect()).unwrap_or_default()
    }

    /// `Change.title(book, target)`: a chapter's or a section's title now.
    #[must_use]
    pub fn title<'a>(book: &'a GuideBook, target: &Target) -> Option<&'a str> {
        let c = chapter_of(book, target)?;
        if !target.block.is_empty() {
            None
        } else if target.section.is_empty() {
            Some(&c.title)
        } else {
            section_of(c, target).map(|s| s.title.as_str())
        }
    }

    fn section_text(s: &Section) -> Result<String, Failure> {
        let blocks: Vec<String> = s.blocks.0.iter().map(guide_book::text_of).collect::<Result<_, _>>()?;
        Ok(format!("{}\n{}", s.title, blocks.join("\n")))
    }

    fn chapter_text(c: &Chapter) -> Result<String, Failure> {
        let sections: Vec<String> = c.sections.iter().map(section_text).collect::<Result<_, _>>()?;
        Ok(format!("{}\n{}\n{}", c.title, c.summary, sections.join("\n")))
    }

    /// `Change.content(book, target)`: every field of what the target is now; none when it is gone.
    ///
    /// # Errors
    ///
    /// As [`basis`].
    pub fn content(book: &GuideBook, target: &Target) -> Result<Option<String>, Failure> {
        if target.chapter.is_empty() {
            let all: Vec<String> = book.chapters.iter().map(chapter_text).collect::<Result<_, _>>()?;
            return Ok(Some(all.join("\n")));
        }
        let Some(c) = chapter_of(book, target) else { return Ok(None) };
        if target.section.is_empty() {
            return chapter_text(c).map(Some);
        }
        let Some(s) = section_of(c, target) else { return Ok(None) };
        if target.block.is_empty() {
            return section_text(s).map(Some);
        }
        s.blocks.0.iter().find(|b| b.id() == target.block).map(guide_book::text_of).transpose()
    }

    /// `Change.present(book, target)`.
    ///
    /// # Errors
    ///
    /// As [`basis`].
    pub fn present(book: &GuideBook, target: &Target) -> Result<bool, Failure> {
        Ok(target.id().is_empty() || content(book, target)?.is_some())
    }

    /// `Change.made(book, s)`: none when the change a suggestion asks for is in the book, else what is missing. A part gone
    /// counts for every kind but a move.
    ///
    /// # Errors
    ///
    /// As [`basis`].
    pub(crate) fn made(book: &GuideBook, s: &Suggestion) -> Result<Option<String>, Failure> {
        let there = present(book, &s.target)?;
        if s.kind != MOVE && !s.target.id().is_empty() && !there {
            return Ok(None);
        }
        let missing = |wrong: bool, why: &str| wrong.then(|| why.to_string());
        Ok(match s.kind.as_str() {
            DELETE => missing(s.target.id().is_empty() || there, "it is still in the guide"),
            RETITLE => title(book, &s.target).and_then(|now| {
                let same = kotlin::equals_ignore_case(kotlin::trim(now), kotlin::trim(&s.title));
                (!same).then(|| format!("its title is still \u{201c}{now}\u{201d}"))
            }),
            MOVE => {
                let now = order(book, &s.target);
                let wanted: Vec<&String> = s.order.iter().filter(|id| now.contains(id)).collect();
                let stands: Vec<&String> = now.iter().filter(|id| wanted.contains(id)).collect();
                missing(stands != wanted || wanted.is_empty(), "the order is not the one asked for yet")
            }
            _ => missing(basis(book, &s.kind, &s.target)? == s.basis, "nothing in it has changed since the suggestion"),
        })
    }
}

/// `BookSuggestions.Editor`: the person's own controls, and nothing else's. Each returns the document as it is after, or
/// the same one when the step does not apply.
pub mod editor {
    use super::{
        BookSuggestions, Comment, Failure, GuideBook, KINDS, OPEN, Pass, QUOTE_MAX, REOPENED, SAID, Suggestion,
        TEXT_MAX, TITLE_MAX, Target, WITHDRAWN, WITHDREW, change, words_of,
    };

    /// `Editor.newPass(s, id, name, at)`: "Pass N" unless named.
    #[must_use]
    pub fn new_pass(s: &BookSuggestions, id: &str, name: &str, at: i64) -> BookSuggestions {
        let mut next = s.clone();
        if s.pass(id).is_none() {
            let n = words_of(name, TITLE_MAX);
            let name = if n.is_empty() { format!("Pass {}", s.passes.len() + 1) } else { n };
            next.passes.push(Pass { id: id.to_string(), name, at, saved_at: at, done: false, done_at: 0 });
        }
        next
    }

    /// `Editor.rename(s, pass, name, at)`.
    #[must_use]
    pub fn rename(s: &BookSuggestions, pass: &str, name: &str, at: i64) -> BookSuggestions {
        let n = words_of(name, TITLE_MAX);
        if n.is_empty() {
            return s.clone();
        }
        s.with_pass(pass, |p| {
            p.name.clone_from(&n);
            p.saved_at = at;
        })
    }

    /// `Editor.save(s, pass, at)`.
    #[must_use]
    pub fn save(s: &BookSuggestions, pass: &str, at: i64) -> BookSuggestions {
        s.with_pass(pass, |p| p.saved_at = at)
    }

    /// `Editor.markDone(s, pass, done, at)`: a record, never a notice.
    #[must_use]
    pub fn mark_done(s: &BookSuggestions, pass: &str, done: bool, at: i64) -> BookSuggestions {
        s.with_pass(pass, |p| {
            p.done = done;
            p.done_at = at;
            p.saved_at = at;
        })
    }

    /// What the person writes a suggestion with.
    #[derive(Debug, Clone, Default)]
    pub struct Asked<'a> {
        /// Its id.
        pub id: &'a str,
        /// Its pass.
        pub pass: &'a str,
        /// What it asks for.
        pub kind: &'a str,
        /// Where.
        pub target: Target,
        /// Their words.
        pub text: &'a str,
        /// For a retitle, the title wanted.
        pub title: &'a str,
        /// What the book said.
        pub was: &'a str,
        /// For a move, the order wanted.
        pub order: Vec<String>,
        /// When.
        pub at: i64,
    }

    /// `Editor.suggest(s, book, …)`: its basis read off the book as it is now.
    ///
    /// # Errors
    ///
    /// A kind that is none of a suggestion's.
    pub fn suggest(s: &BookSuggestions, book: &GuideBook, a: &Asked) -> Result<BookSuggestions, Failure> {
        if !KINDS.contains(&a.kind) {
            return Err(Failure::new(format!("a suggestion is one of {}", KINDS.join(", "))));
        }
        if s.of(a.id).is_some() || s.pass(a.pass).is_none() {
            return Ok(s.clone());
        }
        let mut next = s.clone();
        next.items.push(Suggestion {
            id: a.id.to_string(),
            pass: a.pass.to_string(),
            kind: a.kind.to_string(),
            target: a.target.clone(),
            text: words_of(a.text, TEXT_MAX),
            title: words_of(a.title, TITLE_MAX),
            was: crate::ai::take(a.was, QUOTE_MAX),
            order: a.order.clone(),
            at: a.at,
            basis: change::basis(book, a.kind, &a.target)?,
            state: OPEN.to_string(),
            state_at: a.at,
            cleared: None,
            thread: Vec::new(),
        });
        Ok(next.touch(a.pass, a.at))
    }

    /// `Editor.edit(s, id, text, title, order, at)`: an open suggestion's own words, title or order.
    #[must_use]
    pub fn edit(
        s: &BookSuggestions,
        id: &str,
        text: Option<&str>,
        title: Option<&str>,
        order: Option<&[String]>,
        at: i64,
    ) -> BookSuggestions {
        let Some(old) = s.of(id).filter(|old| old.state == OPEN) else { return s.clone() };
        let mut new = old.clone();
        if let Some(text) = text {
            new.text = words_of(text, TEXT_MAX);
        }
        if let Some(title) = title {
            new.title = words_of(title, TITLE_MAX);
        }
        if let Some(order) = order {
            new.order = order.to_vec();
        }
        new.at = at;
        s.with(id, |x| *x = new.clone()).touch(&old.pass, at)
    }

    /// `Editor.remove(s, id)`: taken back, only while no writer has spoken on it.
    #[must_use]
    pub fn remove(s: &BookSuggestions, id: &str) -> BookSuggestions {
        let mut next = s.clone();
        if s.of(id).is_some_and(|old| !old.thread.iter().any(Comment::writer)) {
            next.items.retain(|x| x.id != id);
        }
        next
    }

    /// `Editor.comment(s, id, text, at)`: on any suggestion, its state unchanged.
    #[must_use]
    pub fn comment(s: &BookSuggestions, id: &str, text: &str, at: i64) -> BookSuggestions {
        let entry = Comment::person(text, at, SAID);
        match s.of(id) {
            Some(old) if !entry.text.is_empty() => s.with(id, |x| x.thread.push(entry.clone())).touch(&old.pass, at),
            _ => s.clone(),
        }
    }

    /// `Editor.reopen(s, book, id, words, at)`: open again, its basis read off the book as it is now, so the writer's next
    /// `done` needs a change made after this.
    ///
    /// # Errors
    ///
    /// A block kept as it was that kotlinx cannot write.
    pub fn reopen(
        s: &BookSuggestions,
        book: &GuideBook,
        id: &str,
        words: &str,
        at: i64,
    ) -> Result<BookSuggestions, Failure> {
        let Some(old) = s.of(id).filter(|old| old.state != OPEN || old.declined()) else { return Ok(s.clone()) };
        let mut new = old.clone();
        new.state = OPEN.to_string();
        new.state_at = at;
        new.cleared = None;
        new.basis = change::basis(book, &old.kind, &old.target)?;
        new.thread.push(Comment::person(words, at, REOPENED));
        Ok(s.with(id, |x| *x = new.clone()).touch(&old.pass, at))
    }

    /// `Editor.withdraw(s, id, why, at)`: reopenable.
    #[must_use]
    pub fn withdraw(s: &BookSuggestions, id: &str, why: &str, at: i64) -> BookSuggestions {
        let Some(old) = s.of(id).filter(|old| old.state != WITHDRAWN) else { return s.clone() };
        let mut new = old.clone();
        new.state = WITHDRAWN.to_string();
        new.state_at = at;
        new.thread.push(Comment::person(why, at, WITHDREW));
        s.with(id, |x| *x = new.clone()).touch(&old.pass, at)
    }
}

/// `BookSuggestions.Writer`: the writer's side. It only appends, signed by code, and never edits the person's words.
pub mod writer {
    use super::{BookSuggestions, CLEARED, Comment, DECLINED, DONE, Failure, GuideBook, OPEN, SAID, Signed, change};
    use crate::kotlin;

    /// The document after, or why it is refused.
    pub type Told = Result<BookSuggestions, String>;

    /// What the writer answers with.
    #[derive(Debug, Clone, Copy)]
    pub struct Given<'a> {
        /// The suggestion.
        pub id: &'a str,
        /// `done` or `declined`.
        pub kind: &'a str,
        /// Why.
        pub why: &'a str,
        /// What a done change was.
        pub changed: &'a str,
    }

    /// `Writer.answer(s, book, id, kind, why, changed, signed)`: `done` only when the change is in the book, which clears
    /// it; `declined` with a reason, which leaves it open for the person.
    ///
    /// # Errors
    ///
    /// A block kept as it was that kotlinx cannot write.
    pub fn answer(s: &BookSuggestions, book: &GuideBook, g: Given, signed: &Signed) -> Result<Told, Failure> {
        let Given { id, kind, why, changed } = g;
        let Some(old) = s.of(id) else { return Ok(Err(format!("no suggestion {id}."))) };
        if old.state != OPEN {
            return Ok(Err(format!("suggestion {id} is {}, not open.", kotlin::lowercase(&old.state))));
        }
        if kind != DONE && kind != DECLINED {
            return Ok(Err(format!("an answer is {DONE} or {DECLINED}.")));
        }
        let entry = Comment::writer_says(why, signed, kind, changed);
        if kind == DECLINED {
            if kotlin::is_blank(why) {
                return Ok(Err("a declined suggestion needs the reason, in words.".to_string()));
            }
            if old.declined() {
                return Ok(Err(format!("suggestion {id} is already declined and waits for the person.")));
            }
            return Ok(Ok(s.with(id, |x| x.thread.push(entry.clone()))));
        }
        if let Some(missing) = change::made(book, old)? {
            return Ok(Err(format!("not changed yet: {missing}. Change the guide first, then answer done.")));
        }
        let mut new = old.clone();
        new.state = CLEARED.to_string();
        new.state_at = signed.at;
        new.cleared = Some(signed.clone());
        new.thread.push(entry);
        Ok(Ok(s.with(id, |x| *x = new.clone())))
    }

    /// `Writer.comment(s, id, text, signed)`: the state unchanged.
    ///
    /// # Errors
    ///
    /// Why it is refused.
    pub fn comment(s: &BookSuggestions, id: &str, text: &str, signed: &Signed) -> Told {
        if s.of(id).is_none() {
            return Err(format!("no suggestion {id}."));
        }
        let entry = Comment::writer_says(text, signed, SAID, "");
        if entry.text.is_empty() {
            return Err("a comment needs words.".to_string());
        }
        Ok(s.with(id, |x| x.thread.push(entry.clone())))
    }
}

/// `BookSuggestions.path(deckId)`.
#[must_use]
pub fn path(deck_id: &str) -> String {
    format!("guides/{}.suggestions.json", ai_memory::safe_id(deck_id))
}

/// `BookSuggestions.write(s)`: the passes in the order they were made, the suggestions, then what would not read.
///
/// # Errors
///
/// A number kept as it was that is not finite.
pub fn write(s: &BookSuggestions) -> Result<String, Failure> {
    let mut passes: Vec<&Pass> = s.passes.iter().collect();
    passes.sort_by_key(|p| p.at);
    let passes = passes.into_iter().map(|p| p.write(&JSON)).collect::<Result<Vec<_>, _>>()?;
    let mut items = s.items.iter().map(|i| i.write(&JSON)).collect::<Result<Vec<_>, _>>()?;
    items.extend(s.unread.iter().cloned());
    let mut root = Object::default();
    root.put("version", Element::literal(s.version.to_string()));
    root.put("passes", Element::Array(passes));
    root.put("items", Element::Array(items));
    json::write_pretty(&Element::Object(root)).map_err(|e| Failure::new(e.to_string()))
}

/// `BookSuggestions.read(text)`: read forgivingly, a suggestion at a time.
#[must_use]
pub fn read(text: Option<&str>) -> BookSuggestions {
    let Some(text) = text.filter(|t| !kotlin::is_blank(t)) else { return BookSuggestions::default() };
    let Ok(Element::Object(root)) = json::parse_strict(text) else {
        return BookSuggestions { unread: vec![Element::string(text)], ..BookSuggestions::default() };
    };
    let mut out = BookSuggestions {
        version: root.get("version").and_then(Element::int_or_null).unwrap_or(1),
        passes: as_list(root.get("passes")).iter().filter_map(|e| kotlinx::from_tree(e, &JSON).ok()).collect(),
        ..BookSuggestions::default()
    };
    for e in as_list(root.get("items")) {
        match kotlinx::from_tree::<Suggestion>(&e, &JSON) {
            Ok(item) => out.items.push(item),
            Err(_) => out.unread.push(e),
        }
    }
    out
}

/// Of a suggestion both sides hold: the words and the state of whoever alone changed them since `was`, or of the newer, and every
/// entry of either thread once.
fn merged(was: Option<&Suggestion>, x: &Suggestion, y: &Suggestion) -> Suggestion {
    let said = |s: &Suggestion| Suggestion {
        basis: String::new(),
        state: String::new(),
        state_at: 0,
        cleared: None,
        thread: Vec::new(),
        ..s.clone()
    };
    let stands = |s: &Suggestion| (s.basis.clone(), s.state.clone(), s.state_at, s.cleared.clone());
    let words = takes_theirs(was.map(said).as_ref(), &said(x), &said(y)).unwrap_or(y.at > x.at);
    let mut out = if words { y.clone() } else { x.clone() };
    let state = takes_theirs(was.map(stands).as_ref(), &stands(x), &stands(y)).unwrap_or(y.state_at > x.state_at);
    let state = if state { y } else { x };
    out.state.clone_from(&state.state);
    out.state_at = state.state_at;
    out.cleared.clone_from(&state.cleared);
    out.basis.clone_from(&state.basis);
    let mut thread: Vec<Comment> = Vec::new();
    for c in x.thread.iter().chain(&y.thread) {
        if !thread.contains(c) {
            thread.push(c.clone());
        }
    }
    thread.sort_by_key(|c| c.at);
    out.thread = thread;
    out
}

/// `BookSuggestions.merge(base, mine, theirs)`, sync's `ConflictRule.SUGGESTIONS`: two devices' documents three ways,
/// entry by entry. Made on either side since the base, kept; taken back on either, gone. None when a side does not read:
/// never merged into.
///
/// # Errors
///
/// As [`write`].
pub fn merge(base: Option<&str>, mine: &str, theirs: &str) -> Result<Option<String>, Failure> {
    let (m, t) = (read(Some(mine)), read(Some(theirs)));
    if m.whole() || t.whole() {
        return Ok(None);
    }
    let base = base.map(|b| read(Some(b))).unwrap_or_default();
    let mut ids: Vec<&String> = Vec::new();
    for s in m.items.iter().chain(&t.items) {
        if !ids.contains(&&s.id) {
            ids.push(&s.id);
        }
    }
    // Of an id used twice on one side, the last, as a map by id keeps it.
    let last = |s: &'_ BookSuggestions, id: &str| s.items.iter().rev().find(|x| x.id == id).cloned();
    let items = ids
        .into_iter()
        .filter_map(|id| match (last(&m, id), last(&t, id)) {
            (Some(x), Some(y)) => Some(merged(last(&base, id).as_ref(), &x, &y)),
            (one, other) => one.or(other).filter(|_| base.of(id).is_none()),
        })
        .collect();
    // Whether the other side's stands, where one side alone changed it.
    let pass = |of: &'_ BookSuggestions, id: &str| of.passes.iter().rev().find(|p| p.id == id).cloned();
    let alone = |p: &Pass| {
        let (x, y) = (pass(&m, &p.id)?, pass(&t, &p.id)?);
        takes_theirs(pass(&base, &p.id).as_ref(), &x, &y)
    };
    let mut passes: Vec<Pass> = Vec::new();
    for p in m.passes.iter().chain(&t.passes) {
        match passes.iter_mut().find(|q| q.id == p.id) {
            Some(q) if p.touched() > q.touched() => *q = p.clone(),
            Some(_) => {}
            None => passes.push(p.clone()),
        }
    }
    for p in &mut passes {
        if let Some(theirs) = alone(p) {
            *p = pass(if theirs { &t } else { &m }, &p.id).unwrap_or_else(|| p.clone());
        }
    }
    passes.sort_by_key(|p| p.at);
    let mut unread: Vec<Element> = Vec::new();
    for e in m.unread.iter().chain(&t.unread) {
        if !unread.contains(e) {
            unread.push(e.clone());
        }
    }
    write(&BookSuggestions { version: m.version.max(t.version), passes, items, unread }).map(Some)
}
