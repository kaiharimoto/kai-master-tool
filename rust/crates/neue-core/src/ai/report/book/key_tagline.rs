//! `core/ai/report/book/KeyTagline.kt`: the editable line on a guide's cover, whose computed figures always read the
//! deck.
//!
//! Parity lanes: `guide-facts`, and `ai-catalogue` for the templates `reader_guide`'s schema offers.

use std::sync::LazyLock;

use super::guide_facts::{self, GuideFacts};
use crate::kotlin::{self, regex::Regex};
use crate::kotlinx_class;

/// `KeyTagline.STARTER_FIRST`.
pub(crate) const STARTER_FIRST: &str = "starter_first";
/// `KeyTagline.DECK_SIZE`: the template that says how many cards the Main Deck has.
pub const DECK_SIZE: &str = "deck_size";
/// `KeyTagline.CUSTOM`.
pub const CUSTOM: &str = "custom";
/// `KeyTagline.NONE`.
pub const NONE: &str = "none";

/// `KeyTagline.templates.keys.toList()`.
pub(crate) const TEMPLATES: &[&str] = &["starter_first", "starter_second", "deck_size", "custom", "none"];

/// `KeyTagline.templates`: each template with its words in the editor.
pub const TEMPLATE_WORDS: &[(&str, &str)] = &[
    (STARTER_FIRST, "Open a starter going first"),
    ("starter_second", "See a starter by your first draw going second"),
    (DECK_SIZE, "Main Deck size"),
    (CUSTOM, "Custom figure or text"),
    (NONE, "None"),
];

kotlinx_class! {
    /// `KeyTagline`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct KeyTagline {
        /// Which figure.
        "template" => pub template: String = STARTER_FIRST.to_string(),
        /// Its caption.
        "text" => pub text: String = String::new(),
        /// An authored figure with its unit; a computed template never reads it.
        "value" => pub value: String = String::new(),
    }
}

impl Default for KeyTagline {
    fn default() -> Self {
        Self { template: STARTER_FIRST.to_string(), text: String::new(), value: String::new() }
    }
}

/// `KeyTagline.Display`: the figure and its caption as the cover shows them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Display {
    /// The figure.
    pub value: String,
    /// Its caption.
    pub text: String,
    /// Whether the app worked it out.
    pub computed: bool,
}

static WHITESPACE: LazyLock<Regex> = LazyLock::new(|| Regex::new("\\s+", false));

impl KeyTagline {
    /// `problem()`: why it cannot be shown.
    #[must_use]
    pub fn problem(&self) -> Option<String> {
        if !TEMPLATES.contains(&self.template.as_str()) {
            Some(format!("Unknown key tagline template: {}.", self.template))
        } else if self.template == CUSTOM && kotlin::is_blank(&self.text) {
            Some("Enter a caption for the custom tagline.".to_string())
        } else if kotlin::length(kotlin::trim(&self.text)) > 220 {
            Some("Keep the cover tagline to 220 characters.".to_string())
        } else if kotlin::length(kotlin::trim(&self.value)) > 16 {
            Some("Keep the cover figure to 16 characters, including its unit.".to_string())
        } else {
            None
        }
    }

    /// `resolve(facts)`: what the cover shows, or nothing.
    #[must_use]
    pub fn resolve(&self, facts: &GuideFacts) -> Option<Display> {
        if self.problem().is_some() || self.template == NONE {
            return None;
        }
        let caption = WHITESPACE.replace(kotlin::trim(&self.text), " ");
        let shown = |value: String, otherwise: &str| Display {
            value,
            text: if caption.is_empty() { otherwise.to_string() } else { caption.clone() },
            computed: true,
        };
        if self.template == CUSTOM {
            let value = WHITESPACE.replace(kotlin::trim(&self.value), " ");
            return Some(Display { value, text: caption, computed: false });
        }
        if facts.deck_size <= 0 {
            return None;
        }
        if self.template == DECK_SIZE {
            return Some(shown(facts.deck_size.to_string(), "Cards in the Main Deck."));
        }
        // The first role named for starters, wherever it stands in the list.
        let starters = facts.roles.iter().find(|r| kotlin::contains_ignore_case(&r.name, "starter"))?.count;
        if starters <= 0 {
            return None;
        }
        let first = self.template == STARTER_FIRST;
        let odds = guide_facts::odds(starters, facts.deck_size, if first { 5 } else { 6 });
        let words = if first {
            "Chance to open a starter when going first."
        } else {
            "Chance to see a starter by your first draw when going second."
        };
        Some(shown(guide_facts::percent(odds), words))
    }
}
