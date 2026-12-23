//! `core/present/SpeakerCues.kt`: a slide's notes as cues, one for its arrival and one a click, set apart by lines of
//! three dashes. Notes whose cues do not match the clicks all show together, so no word is ever lost.
//!
//! Parity lane: `profile-review`.

use crate::kotlin;
use crate::present::present_model::Slide;
use crate::present::{at, not_blank, size};

/// `SpeakerCues`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpeakerCues {
    source: String,
    /// The frames, the arrival's among them.
    pub count: i32,
    blocks: Vec<String>,
}

impl SpeakerCues {
    /// `SpeakerCues.forSlide(slide, count)`: from its notes, else what its deck step says.
    #[must_use]
    pub fn for_slide(slide: &Slide, count: i32) -> Self {
        let source = not_blank(&slide.notes).or(slide.deck.as_ref().map(|d| d.note.as_str())).unwrap_or_default();
        let mut blocks = vec![Vec::new()];
        for line in kotlin::lines(source) {
            if kotlin::trim(line) == "---" {
                blocks.push(Vec::new());
            } else if let Some(open) = blocks.last_mut() {
                open.push(line);
            }
        }
        let blocks = blocks.iter().map(|b| kotlin::trim(&b.join("\n")).to_string()).collect();
        Self { source: source.to_string(), count, blocks }
    }

    /// `split`: whether there is a cue for every frame.
    #[must_use]
    pub fn split(&self) -> bool {
        self.blocks.len() > 1 && size(self.blocks.len()) == self.count
    }

    /// `warning`: why the notes show together, when they were cut into cues.
    #[must_use]
    pub fn warning(&self) -> Option<String> {
        let (cues, count) = (self.blocks.len(), self.count);
        (cues != 1 && !self.split()).then(|| {
            format!("Notes have {cues} cues for {count} frames including arrival. All notes will show together.")
        })
    }

    /// `at(step)`.
    #[must_use]
    pub fn at(&self, step: i32) -> &str {
        if self.split() { self.blocks.get(at(step)).unwrap_or(&self.source) } else { &self.source }
    }
}
