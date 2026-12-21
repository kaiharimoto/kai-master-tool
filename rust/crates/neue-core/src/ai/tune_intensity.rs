//! `core/ai/TuneIntensity.kt`: how long and how hard Fine Tuning goes, one setting for teaching and for studying.
//!
//! Parity lane: `ai-memory`.

/// `TuneIntensity`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TuneIntensity {
    /// `QUICK`.
    Quick,
    /// `STANDARD`.
    Standard,
    /// `DEEP`.
    Deep,
}

impl TuneIntensity {
    /// Every intensity, in Kotlin's order.
    pub const ENTRIES: [Self; 3] = [Self::Quick, Self::Standard, Self::Deep];

    /// `id`.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Quick => "quick",
            Self::Standard => "standard",
            Self::Deep => "deep",
        }
    }

    /// `label`.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Quick => "Quick",
            Self::Standard => "Standard",
            Self::Deep => "Deep",
        }
    }

    /// `questions`: about how many questions Ai asks when the person teaches it.
    #[must_use]
    pub fn questions(self) -> i32 {
        match self {
            Self::Quick => 6,
            Self::Standard => 12,
            Self::Deep => 20,
        }
    }

    /// `steps`: the most rounds of tools a study may take.
    #[must_use]
    pub fn steps(self) -> i32 {
        match self {
            Self::Quick => 20,
            Self::Standard => 60,
            Self::Deep => 120,
        }
    }

    /// `effort`: how hard the model thinks.
    #[must_use]
    pub fn effort(self) -> &'static str {
        match self {
            Self::Quick => "medium",
            Self::Standard => "high",
            Self::Deep => "xhigh",
        }
    }

    /// `teachTime`.
    #[must_use]
    pub fn teach_time(self) -> &'static str {
        match self {
            Self::Quick => "About five minutes",
            Self::Standard => "About fifteen minutes",
            Self::Deep => "Half an hour or more",
        }
    }

    /// `studyTime`.
    #[must_use]
    pub fn study_time(self) -> &'static str {
        match self {
            Self::Quick => "A few minutes",
            Self::Standard => "Ten minutes or so",
            Self::Deep => "Half an hour or more",
        }
    }

    /// `studies`: what a study reads at this intensity, in the person's words.
    #[must_use]
    pub fn studies(self) -> &'static str {
        match self {
            Self::Quick => "Every card's text and the archetype's page on Yugipedia.",
            Self::Standard => "Adds the key cards' rulings and how recent tournament lists build it.",
            Self::Deep => {
                "Adds up to twenty tournament lists read by a helper, recent guides from the web, and a second pass checking its own guide against the cards."
            }
        }
    }

    /// `guideBudget`: how many characters one run may add to the deck's guide.
    #[must_use]
    pub fn guide_budget(self) -> i32 {
        match self {
            Self::Quick => 8_000,
            Self::Standard => 20_000,
            Self::Deep => 60_000,
        }
    }

    /// `TuneIntensity.of(id)`: by its id, Standard for any other.
    #[must_use]
    pub fn of(id: Option<&str>) -> Self {
        Self::ENTRIES.into_iter().find(|t| Some(t.id()) == id).unwrap_or(Self::Standard)
    }
}
