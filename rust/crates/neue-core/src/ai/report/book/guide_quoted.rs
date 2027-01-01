//! A passage of a guide quoted outside it, in a question, a review or a list of earlier versions: its words as the reader says them, with no marks of a
//! link or of weight, and a reference to a figure, a table, a chapter or a note by the name the reader gives it. Not Kotlin's.

use super::book_refs::BookRefs;
use super::guide_book::{Block, Chapter, GuideBook};
use crate::kotlin;

/// What the references of a passage are called.
#[derive(Debug, Clone, Default)]
pub struct Quoted {
    now: Option<BookRefs>,
    /// The chapters as they were, for a place that is gone.
    was: Vec<Chapter>,
}

impl Quoted {
    /// By the names they have in `now`; and, where a place is not there any more, by the heading it stood under in one of `was`. A number it had then
    /// would be another figure's today.
    pub fn by<'a>(now: &GuideBook, was: impl IntoIterator<Item = &'a Chapter>) -> Self {
        Self { now: BookRefs::new(&now.with_ids(), false).ok(), was: was.into_iter().cloned().collect() }
    }

    /// `text` as it reads.
    #[must_use]
    pub fn said(&self, text: &str) -> String {
        let (mut out, mut rest) = (String::new(), text);
        while let Some(at) = rest.find("[[") {
            let Some(end) = rest[at..].find("]]") else { break };
            let name = &rest[at + 2..at + end];
            out.push_str(&rest[..at]);
            match name.strip_prefix(['#', '^']) {
                Some(key) => out.push_str(&self.called(name, kotlin::trim(key))),
                None => out.push_str(name),
            }
            rest = &rest[at + end + 2..];
        }
        out.push_str(rest);
        kotlin::trim(&out.replace("**", "")).to_string()
    }

    fn called(&self, name: &str, key: &str) -> String {
        if let Some((words, _)) = self.now.as_ref().and_then(|refs| refs.link(name).ok().flatten()) {
            return words;
        }
        match self.was.iter().find_map(|c| heading(c, key)).filter(|heading| !kotlin::is_blank(heading)) {
            Some(heading) => format!("\u{201c}{heading}\u{201d}, which is gone"),
            None => "a part that is gone".to_string(),
        }
    }
}

/// What `key` stands under in a chapter: its own title for a chapter and a section, the section's for a block or what is called so.
fn heading(c: &Chapter, key: &str) -> Option<String> {
    if c.id == key {
        return Some(c.title.clone());
    }
    let named = |b: &Block| match b {
        Block::Caption(b) => b.reference == key,
        Block::Formula(b) => b.reference == key,
        Block::Note(b) => b.reference == key,
        _ => false,
    };
    let s = c.sections.iter().find(|s| s.id == key || s.blocks.0.iter().any(|b| b.id() == key || named(b)))?;
    Some(if kotlin::is_blank(&s.title) { c.title.clone() } else { s.title.clone() })
}
