//! `core/ai/eval/DecklistPictures.kt`: decklists as pictures: each list's rows and the look it is drawn in. The app draws one
//! when it is asked for.
//!
//! Parity lane: `ai-eval-sets`.

use super::eval_texts::LISTS;

/// `DecklistPicture.Look`: how a list comes to someone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    /// Typed into a notes app: count first, a heading per section.
    Notes,
    /// A forum post: the name first, then its count.
    NameFirst,
    /// The Main Deck on the left, the others on the right.
    Columns,
    /// A phone in dark mode, long names on a second line.
    Dark,
    /// A form: a count column and a name column, ruled.
    Sheet,
    /// The notes photographed: turned, grey, specks on it.
    Photo,
    /// The notes as a thumbnail.
    Small,
}

impl Look {
    /// Every look, in Kotlin's order.
    const ENTRIES: [Self; 7] =
        [Self::Notes, Self::NameFirst, Self::Columns, Self::Dark, Self::Sheet, Self::Photo, Self::Small];

    /// Its name in words.
    #[must_use]
    pub const fn words(self) -> &'static str {
        match self {
            Self::Notes => "notes",
            Self::NameFirst => "name first",
            Self::Columns => "columns",
            Self::Dark => "dark",
            Self::Sheet => "sheet",
            Self::Photo => "photo",
            Self::Small => "small",
        }
    }
}

/// `DecklistPicture`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecklistPicture {
    /// How it is drawn.
    pub look: Look,
    /// Its title.
    pub title: &'static str,
    /// Its sections, each its rows: a count and a name.
    pub sections: &'static [(&'static str, &'static [(i32, &'static str)])],
}

impl DecklistPicture {
    /// `expected`: each card with every copy the picture lists, summed over its sections.
    #[must_use]
    pub fn expected(&self) -> Vec<(String, i32)> {
        let mut out = Vec::new();
        for (n, name) in self.sections.iter().flat_map(|(_, rows)| *rows) {
            super::tally(&mut out, (*name).to_string(), *n);
        }
        out
    }
}

/// `DecklistPictures.all`: the lists, in the looks in turn.
#[must_use]
pub fn all() -> Vec<DecklistPicture> {
    let looks = Look::ENTRIES.into_iter().cycle();
    LISTS.iter().zip(looks).map(|((title, sections), look)| DecklistPicture { look, title, sections }).collect()
}
