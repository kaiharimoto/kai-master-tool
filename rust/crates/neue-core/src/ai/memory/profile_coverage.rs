//! `core/ai/memory/ProfileCoverage.kt`: how much of the person's profile is known, section by section, so each
//! interview starts where the profile is thinnest.
//!
//! Parity lane: `ai-memory`.

use crate::ai::report::session_report;

/// `ProfileCoverage.Depth`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Depth {
    /// `EMPTY`.
    Empty,
    /// `THIN`.
    Thin,
    /// `COVERED`.
    Covered,
}

impl Depth {
    /// `word`.
    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Empty => "nothing yet",
            Self::Thin => "thin",
            Self::Covered => "covered",
        }
    }
}

/// `ProfileCoverage.Line`: a section, its entries and how well it is known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    /// The section.
    pub section: String,
    /// Its entries.
    pub entries: usize,
    /// How well it is known.
    pub depth: Depth,
}

/// `ProfileCoverage.SECTIONS`: the sections an interview fills, the profile's own but Notes.
#[must_use]
pub fn sections() -> Vec<&'static str> {
    session_report::PROFILE.iter().copied().filter(|s| *s != "Notes").collect()
}

/// `ProfileCoverage.of(userMemory)`: each section's entries in USER.md, and how well it is known.
#[must_use]
pub fn of(user_memory: Option<&str>) -> Vec<Line> {
    let doc = session_report::profile(user_memory);
    sections()
        .into_iter()
        .map(|name| {
            let n = doc.sections.iter().find(|s| s.name == name).map_or(0, |s| s.entries.len());
            let depth = if n == 0 {
                Depth::Empty
            } else if n < 3 {
                Depth::Thin
            } else {
                Depth::Covered
            };
            Line { section: name.to_string(), entries: n, depth }
        })
        .collect()
}

/// `ProfileCoverage.thinnest(lines)`: the sections to start with, empty ones first, then thin, in the profile's order.
#[must_use]
pub fn thinnest(lines: &[Line]) -> Vec<String> {
    let mut open: Vec<&Line> = lines.iter().filter(|l| l.depth != Depth::Covered).collect();
    open.sort_by_key(|l| l.depth);
    open.into_iter().map(|l| l.section.clone()).collect()
}

/// `ProfileCoverage.brief(lines)`: the line the interview opens on.
#[must_use]
pub fn brief(lines: &[Line]) -> String {
    let known = lines
        .iter()
        .map(|l| format!("{}: {} ({})", l.section, l.entries, l.depth.word()))
        .collect::<Vec<_>>()
        .join(", ");
    let start = thinnest(lines);
    let then = if start.is_empty() {
        "Everything has something: deepen what is out of date, and ask about what changed since.".to_string()
    } else {
        format!("Start with {}.", start.iter().take(2).cloned().collect::<Vec<_>>().join(" and "))
    };
    format!("What my profile already covers \u{2014} {known}. {then}")
}
