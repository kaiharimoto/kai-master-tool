//! `core/present/ai/RestyleBrief.kt`: what "Restyle" asks Ai: the look the person described, and nothing but the look.
//!
//! Parity lane: `present-report`.

use crate::kotlin;
use crate::present::not_blank;

/// `RestyleBrief`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestyleBrief {
    /// The presentation.
    pub presentation_id: String,
    /// What the person asked for, in their words.
    pub ask: String,
    /// One slide, or the whole presentation.
    pub slide_id: Option<String>,
    /// The slide's number, for the words.
    pub slide_number: i32,
    /// Every word held to a contrast that reads.
    pub readable: bool,
    /// A picture is attached to take the colours from.
    pub picture: bool,
}

/// `SUGGESTIONS`: what the field is filled with at a click.
pub const SUGGESTIONS: [&str; 5] =
    ["Match my channel's colors", "Dark and punchy", "Bright and clean", "Esports broadcast", "Calm and minimal"];

impl RestyleBrief {
    /// `message()`.
    #[must_use]
    pub fn message(&self) -> String {
        let (id, ask) = (&self.presentation_id, not_blank(&self.ask).map(kotlin::trim));
        let what = match &self.slide_id {
            Some(slide) => format!("slide {} (id {slide})", self.slide_number),
            None => "the whole presentation".to_string(),
        };
        let mut lines = vec![
            format!("Restyle {what} in Present (presentation id {id})."),
            format!("The look I want: {}", ask.unwrap_or("your best idea for this deck")),
        ];
        let mut say = |line: &str| lines.push(line.to_string());
        if self.picture {
            say("- Take the colors from the picture I attached; keep the cards the hero.");
        }
        if self.slide_id.is_some() {
            say("- Change only that slide: its background and its elements' colors, faces and fills. Leave the theme \
                 alone.");
        }
        say(if self.readable {
            "- Keep every word easy to read: at least 4.5 to 1 against what is behind it."
        } else {
            "- Readability is my call; still tell me when words get hard to read."
        });
        say("- Change the look only: never the words, the cards, the order of the slides or the speaker notes.");
        say("Follow the restyle skill, and check every slide you change with present_view before you finish.");
        lines.join("\n")
    }
}
