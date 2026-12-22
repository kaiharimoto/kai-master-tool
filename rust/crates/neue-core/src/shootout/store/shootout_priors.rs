//! `core/shootout/store/ShootoutPriors.kt`: Ai's reading of a deck before any hand, which only sets where the ratings
//! start.

use crate::kotlin;
use crate::kotlinx::{self, Config, Failure};
use crate::kotlinx_class;

/// `VERSION`.
pub const VERSION: i32 = 1;
/// `BY_AI`.
pub const BY_AI: &str = "ai";
/// `BY_PERSON`: once they changed a line.
pub const BY_PERSON: &str = "person";
/// `STEP`: one step of lean, in log-odds of a win.
pub const STEP: f64 = 0.4;
/// `STEPS`: the leans run from minus this to it.
pub const MOST_STEPS: i32 = 2;

kotlinx_class! {
    /// `RolePick`: a card and the role Ai gave it.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct RolePick {
        /// The canonical passcode.
        "card" => pub card: i32,
        /// The role.
        "role" => pub role: String,
    }
}

kotlinx_class! {
    /// `RoleLean`: a role's lean, in steps.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct RoleLean {
        /// The role.
        "role" => pub role: String,
        /// From −2 to 2.
        "step" => pub step: i32,
        /// Why.
        "why" => pub why: String = String::new(),
        /// Off when the person turned it off.
        "on" => pub on: bool = true,
    }
}

kotlinx_class! {
    /// `PairPick`: a pair of cards to fit, and why.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct PairPick {
        /// One card.
        "a" => pub a: i32,
        /// The other.
        "b" => pub b: i32,
        /// Why.
        "why" => pub why: String = String::new(),
        /// Off when the person turned it off.
        "on" => pub on: bool = true,
    }
}

kotlinx_class! {
    /// `ShootoutPriors`.
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct ShootoutPriors {
        /// The format's.
        "version" => pub version: i32 = VERSION,
        /// Roles for a deck with no groups.
        "roles" => pub roles: Vec<RolePick> = Vec::new(),
        /// Each role's lean.
        "leans" => pub leans: Vec<RoleLean> = Vec::new(),
        /// The pairs fitted first.
        "pairs" => pub pairs: Vec<PairPick> = Vec::new(),
        /// Who wrote it.
        "by" => pub by: String = BY_AI.to_string(),
        /// The model that proposed it.
        "model" => pub model: Option<String> = None,
        /// When.
        "at" => pub at: i64 = 0,
        /// The deck's print then.
        "deckPrint" => pub deck_print: Option<String> = None,
        /// Ai's one line on the deck.
        "summary" => pub summary: String = String::new(),
    }
}

impl Default for ShootoutPriors {
    fn default() -> Self {
        Self {
            version: VERSION,
            roles: Vec::new(),
            leans: Vec::new(),
            pairs: Vec::new(),
            by: BY_AI.to_string(),
            model: None,
            at: 0,
            deck_print: None,
            summary: String::new(),
        }
    }
}

impl ShootoutPriors {
    /// `isEmpty`.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.roles.is_empty() && self.leans.is_empty() && self.pairs.is_empty()
    }

    /// `inUse`: the leans and pairs the person left on.
    #[must_use]
    pub fn in_use(&self) -> usize {
        self.leans.iter().filter(|l| l.on && l.step != 0).count() + self.pairs.iter().filter(|p| p.on).count()
    }
}

/// `stepWords(step)`.
#[must_use]
pub fn step_words(step: i32) -> &'static str {
    match step {
        ..=-2 => "hurts a lot",
        -1 => "hurts",
        0 => "neither",
        1 => "helps",
        _ => "helps a lot",
    }
}

/// `ShootoutPriorsCodec`'s settings: forgiving, every default written, pretty.
const CODEC: Config = Config {
    ignore_unknown_keys: true,
    encode_defaults: true,
    is_lenient: true,
    coerce_input_values: true,
    pretty_print: true,
    ..Config::DEFAULT
};

/// `ShootoutPriorsCodec.encode`.
///
/// # Errors
///
/// None: nothing here is a float.
pub fn encode(p: &ShootoutPriors) -> Result<String, Failure> {
    kotlinx::encode(p, &CODEC)
}

/// `ShootoutPriorsCodec.decode`: a file that will not read is none.
#[must_use]
pub fn decode(text: Option<&str>) -> Option<ShootoutPriors> {
    text.filter(|t| !kotlin::is_blank(t)).and_then(|t| kotlinx::decode(t, &CODEC).ok())
}
