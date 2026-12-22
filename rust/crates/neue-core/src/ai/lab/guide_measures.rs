//! `core/ai/lab/GuideMeasures.kt`: what a guide run produced, as it is kept (`measures.json`) and read beside another's.
//! Measuring a book (`GuideMeasures.of`) waits for the book, R6.2's.
//!
//! Parity lane: `harness-lab`.

use crate::ai::tune_intensity::TuneIntensity;
use crate::kotlinx_class;

kotlinx_class! {
    /// `GuideMeasures`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct GuideMeasures {
        /// `chaptersPlanned`.
        "chaptersPlanned" => pub chapters_planned: i32 = 0,
        /// `chaptersWritten`.
        "chaptersWritten" => pub chapters_written: i32 = 0,
        /// `sections`.
        "sections" => pub sections: i32 = 0,
        /// `blocks`.
        "blocks" => pub blocks: i32 = 0,
        /// `writes`.
        "writes" => pub writes: i32 = 0,
        /// `writesRefused`.
        "writesRefused" => pub writes_refused: i32 = 0,
        /// `refusedNumbers`.
        "refusedNumbers" => pub refused_numbers: i32 = 0,
        /// `refusedChecks`.
        "refusedChecks" => pub refused_checks: i32 = 0,
        /// `cardsNamed`.
        "cardsNamed" => pub cards_named: i32 = 0,
        /// `playedNotInDeck`.
        "playedNotInDeck" => pub played_not_in_deck: i32 = 0,
        /// `playedNotInDeckNames`.
        "playedNotInDeckNames" => pub played_not_in_deck_names: Vec<String> = Vec::new(),
        /// `stepClaims`.
        "stepClaims" => pub step_claims: i32 = 0,
        /// `stepClaimsSupported`.
        "stepClaimsSupported" => pub step_claims_supported: i32 = 0,
        /// `stepClaimsNotInText`.
        "stepClaimsNotInText" => pub step_claims_not_in_text: i32 = 0,
        /// `stepClaimsUncheckable`.
        "stepClaimsUncheckable" => pub step_claims_uncheckable: i32 = 0,
        /// `numbers`.
        "numbers" => pub numbers: i32 = 0,
        /// `numbersProven`.
        "numbersProven" => pub numbers_proven: i32 = 0,
        /// `numbersEstimate`.
        "numbersEstimate" => pub numbers_estimate: i32 = 0,
        /// `numbersUnproven`.
        "numbersUnproven" => pub numbers_unproven: i32 = 0,
        /// `deckCards`.
        "deckCards" => pub deck_cards: i32 = 0,
        /// `deckCardsCovered`.
        "deckCardsCovered" => pub deck_cards_covered: i32 = 0,
        /// `mainCards`.
        "mainCards" => pub main_cards: i32 = 0,
        /// `mainInRoles`.
        "mainInRoles" => pub main_in_roles: i32 = 0,
        /// `lines`.
        "lines" => pub lines: i32 = 0,
        /// `lineStarts`.
        "lineStarts" => pub line_starts: i32 = 0,
        /// `fieldDecks`.
        "fieldDecks" => pub field_decks: i32 = 0,
        /// `matchupsCovered`.
        "matchupsCovered" => pub matchups_covered: i32 = 0,
        /// `ledgers`.
        "ledgers" => pub ledgers: i32 = 0,
        /// `words`.
        "words" => pub words: i32 = 0,
        /// `tokens`.
        "tokens" => pub tokens: i64 = 0,
        /// `input`.
        "input" => pub input: i64 = 0,
        /// `output`.
        "output" => pub output: i64 = 0,
        /// `cacheRead`.
        "cacheRead" => pub cache_read: i64 = 0,
        /// `rounds`.
        "rounds" => pub rounds: i32 = 0,
        /// `toolErrors`.
        "toolErrors" => pub tool_errors: i32 = 0,
        /// `notHere`.
        "notHere" => pub not_here: i32 = 0,
        /// `ms`.
        "ms" => pub ms: i64 = 0,
        /// `cents`.
        "cents" => pub cents: Option<f64> = None,
        /// `chaptersTarget`.
        "chaptersTarget" => pub chapters_target: i32 = 0,
        /// `completed`.
        "completed" => pub completed: bool = false,
        /// `firstChapterRound`.
        "firstChapterRound" => pub first_chapter_round: i32 = 0,
        /// `claims`.
        "claims" => pub claims: i32 = 0,
        /// `claimsWhole`.
        "claimsWhole" => pub claims_whole: i32 = 0,
        /// `claimsEvidenced`.
        "claimsEvidenced" => pub claims_evidenced: i32 = 0,
        /// `choices`.
        "choices" => pub choices: i32 = 0,
        /// `choicesReasoned`.
        "choicesReasoned" => pub choices_reasoned: i32 = 0,
        /// `mainExplained`.
        "mainExplained" => pub main_explained: i32 = 0,
        /// `worked`.
        "worked" => pub worked: i32 = 0,
        /// `terms`.
        "terms" => pub terms: i32 = 0,
        /// `termsBeforeUse`.
        "termsBeforeUse" => pub terms_before_use: i32 = 0,
        /// `styleVersion`.
        "styleVersion" => pub style_version: i32 = 0,
        /// `styleSpread`.
        "styleSpread" => pub style_spread: f64 = 0.0,
        /// `styleFlatRun`.
        "styleFlatRun" => pub style_flat_run: i32 = 0,
        /// `styleStockPerK`.
        "styleStockPerK" => pub style_stock_per_k: f64 = 0.0,
        /// `styleFillerPerK`.
        "styleFillerPerK" => pub style_filler_per_k: f64 = 0.0,
        /// `styleDashesPerK`.
        "styleDashesPerK" => pub style_dashes_per_k: f64 = 0.0,
        /// `styleOpenerRepeat`.
        "styleOpenerRepeat" => pub style_opener_repeat: f64 = 0.0,
    }
}

fn share(a: i32, b: i32) -> f64 {
    if b <= 0 { 0.0 } else { f64::from(a) / f64::from(b) }
}

impl GuideMeasures {
    /// `deckCoverage`.
    #[must_use]
    pub fn deck_coverage(&self) -> f64 {
        share(self.deck_cards_covered, self.deck_cards)
    }

    /// `rolesCoverage`.
    #[must_use]
    pub fn roles_coverage(&self) -> f64 {
        share(self.main_in_roles, self.main_cards)
    }

    /// `matchupCoverage`.
    #[must_use]
    pub fn matchup_coverage(&self) -> f64 {
        share(self.matchups_covered, self.field_decks)
    }

    /// `provenShare`: the numbers a tool proved, of those not said to be estimates.
    #[must_use]
    pub fn proven_share(&self) -> f64 {
        share(self.numbers_proven, self.numbers.wrapping_sub(self.numbers_estimate))
    }

    /// `stepSupport`.
    #[must_use]
    pub fn step_support(&self) -> f64 {
        share(self.step_claims_supported, self.step_claims_supported.wrapping_add(self.step_claims_not_in_text))
    }

    /// `n` per thousand of the book's words.
    fn per_thousand(&self, n: i32) -> f64 {
        if self.words == 0 { 0.0 } else { f64::from(n) * 1000.0 / f64::from(self.words) }
    }

    /// `claimsWholePerK`.
    #[must_use]
    pub fn claims_whole_per_k(&self) -> f64 {
        self.per_thousand(self.claims_whole)
    }

    /// `choicesCoverage`.
    #[must_use]
    pub fn choices_coverage(&self) -> f64 {
        share(self.main_explained, self.main_cards)
    }

    /// `workedPerK`.
    #[must_use]
    pub fn worked_per_k(&self) -> f64 {
        self.per_thousand(self.worked)
    }

    /// `termsInOrder`.
    #[must_use]
    pub fn terms_in_order(&self) -> f64 {
        share(self.terms_before_use, self.terms)
    }

    /// `coveragePerKiloword`: deck cards covered, lines and matchups per thousand words.
    #[must_use]
    pub fn coverage_per_kiloword(&self) -> f64 {
        self.per_thousand(self.deck_cards_covered.wrapping_add(self.lines).wrapping_add(self.matchups_covered))
    }
}

/// `GuideMeasures.target(intensity)`: the chapters each intensity asks for.
#[must_use]
pub fn target(intensity: &str) -> i32 {
    match TuneIntensity::of(Some(intensity)) {
        TuneIntensity::Quick => 5,
        TuneIntensity::Standard => 8,
        TuneIntensity::Deep => 11,
    }
}

/// `GuideMeasures.Deck`: the deck as the trial snapshotted it: printed names, one a copy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Deck {
    /// The Main Deck.
    pub main: Vec<String>,
    /// The Extra Deck.
    pub extra: Vec<String>,
    /// The Side Deck.
    pub side: Vec<String>,
}

impl Deck {
    /// `all`: every name of the deck in lower case, each once.
    #[must_use]
    pub fn all(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for card in self.main.iter().chain(&self.extra).chain(&self.side) {
            let card = crate::kotlin::lowercase(card);
            if !out.contains(&card) {
                out.push(card);
            }
        }
        out
    }
}
