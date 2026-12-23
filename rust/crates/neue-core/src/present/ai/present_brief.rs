//! `core/present/ai/PresentBrief.kt`: what "Build with Ai" asks it: how long the video runs, its tone, the modules and
//! whether to write the script.
//!
//! Parity lane: `present-report`.

use std::ops::RangeInclusive;

use crate::kotlin;
use crate::present::modules;
use crate::present::not_blank;
use crate::present::present_model::style_name;

/// `PresentBrief`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PresentBrief {
    /// The presentation to build in, or none when Ai makes one.
    pub presentation_id: Option<String>,
    /// The deck.
    pub deck_id: Option<String>,
    /// Its name.
    pub deck_name: String,
    /// How the deck is told.
    pub style: String,
    /// How long the video runs.
    pub length: String,
    /// Its tone.
    pub tone: String,
    /// The modules asked for.
    pub modules: Vec<String>,
    /// Whether Ai writes the script.
    pub script: bool,
    /// Anything the person typed.
    pub extra: String,
}

/// `SHORT`.
pub const SHORT: &str = "SHORT";
/// `STANDARD`.
pub const STANDARD: &str = "STANDARD";
/// `DEEP`.
pub const DEEP: &str = "DEEP";
/// `LENGTHS`.
pub const LENGTHS: [&str; 3] = [SHORT, STANDARD, DEEP];
/// `TONE_TEACHING`.
pub const TONE_TEACHING: &str = "TEACHING";
/// `TONE_HYPE`.
pub const TONE_HYPE: &str = "HYPE";
/// `TONE_CALM`.
pub const TONE_CALM: &str = "CALM";
/// `TONES`.
pub const TONES: [&str; 3] = [TONE_TEACHING, TONE_HYPE, TONE_CALM];
/// `OFFERED`: the modules offered at the start, those Ai fills from the app's own data first.
pub const OFFERED: [&str; 8] = [
    modules::SIDING,
    modules::MATCHUPS,
    modules::ODDS,
    modules::TOURNAMENT,
    modules::PERFORMERS,
    modules::TECH,
    modules::SHOUTOUTS,
    modules::GET_THE_DECK,
];

/// `minutes(length)`: of video.
#[must_use]
pub fn minutes(length: &str) -> RangeInclusive<i32> {
    match length {
        SHORT => 3..=5,
        DEEP => 15..=25,
        _ => 8..=12,
    }
}

/// `lengthName(length)`.
#[must_use]
pub fn length_name(length: &str) -> &'static str {
    match length {
        SHORT => "Short",
        DEEP => "Deep dive",
        _ => "Standard",
    }
}

/// `lengthLine(length)`.
#[must_use]
pub fn length_line(length: &str) -> String {
    let m = minutes(length);
    format!("{}\u{2013}{} minutes", m.start(), m.end())
}

/// `toneName(tone)`.
#[must_use]
pub fn tone_name(tone: &str) -> &'static str {
    match tone {
        TONE_HYPE => "Hype",
        TONE_CALM => "Calm",
        _ => "Teaching",
    }
}

/// What a tone means for the words.
fn tone_line(tone: &str) -> &'static str {
    match tone {
        TONE_HYPE => "energetic and punchy, short sentences, excitement about the plays",
        TONE_CALM => "relaxed and conversational, like talking a friend through the deck",
        _ => "clear and teaching, every choice explained so a newer player follows",
    }
}

impl Default for PresentBrief {
    fn default() -> Self {
        Self {
            presentation_id: None,
            deck_id: None,
            deck_name: String::new(),
            style: crate::present::present_model::Presentation::STYLE_SPOTLIGHT.to_string(),
            length: STANDARD.to_string(),
            tone: TONE_TEACHING.to_string(),
            modules: Vec::new(),
            script: true,
            extra: String::new(),
        }
    }
}

impl PresentBrief {
    /// `slides`: about how many fit the length.
    #[must_use]
    pub fn slides(&self) -> RangeInclusive<i32> {
        match self.length.as_str() {
            SHORT => 6..=9,
            DEEP => 18..=30,
            _ => 10..=16,
        }
    }

    /// `message()`.
    #[must_use]
    pub fn message(&self) -> String {
        let mut out = vec!["Build a deck profile for my video in Present.".to_string()];
        out.push(if let Some(id) = &self.presentation_id {
            format!(
                "Work in the open presentation (id {id}); read it with present_state first and keep what I already made."
            )
        } else {
            let deck = self.deck_id.as_deref().unwrap_or("the deck on the builder");
            let named = not_blank(&self.deck_name).map_or(String::new(), |n| format!(" (\u{201c}{n}\u{201d})"));
            let style = kotlin::lowercase(style_name(&self.style));
            format!("Make it with present_edit create, deck_id {deck}{named}, style {style}.")
        });
        let (m, slides) = (minutes(&self.length), self.slides());
        out.push(format!(
            "- Length: {} to {} minutes, about {} to {} slides.",
            m.start(),
            m.end(),
            slides.start(),
            slides.end()
        ));
        out.push(format!("- Tone: {}.", tone_line(&self.tone)));
        out.push(if self.modules.is_empty() {
            "- No modules unless the deck's data makes one obviously worth it; ask first.".to_string()
        } else {
            let names: Vec<&str> = self.modules.iter().map(|m| modules::name(m)).collect();
            format!("- Modules: {}. Ask me for the picks the app does not know.", names.join(", "))
        });
        out.push(
            if self.script {
                "- Write my script in each slide's speaker notes, fitted to the length."
            } else {
                "- Keep the speaker notes to a few cue words per slide; I talk freely."
            }
            .to_string(),
        );
        if let Some(extra) = not_blank(&self.extra) {
            out.push(format!("- Also: {}", kotlin::trim(extra)));
        }
        out.push(
            "Use the saved list for counts and the player's guide for reasons. If a source is missing, leave a private \
             question rather than attributing a guess to me."
                .to_string(),
        );
        out.push(
            "Keep one decision on each slide and put the longer reasoning in notes. An existing card-by-card profile \
             keeps every card regardless of the suggested length."
                .to_string(),
        );
        out.push(
            "Follow the deck-profile and slide-design skills. Review with present_state mode check and inspect each \
             slide with present_view."
                .to_string(),
        );
        out.join("\n")
    }
}
