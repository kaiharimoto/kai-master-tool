//! `core/model/Card.kt`: a card and its passcode.

use std::collections::BTreeSet;

use super::deck::DeckSection;
use crate::kotlin;

/// `CardId`: a Konami passcode, the number a `.ydk` file holds. An alternate artwork has its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
pub struct CardId(pub i32);

impl CardId {
    /// `CardId.parseOrNull`: a line of a `.ydk` as a passcode, or none. Trimmed the JVM's way, then every UTF-16 unit
    /// a decimal digit of any script, then read as an `Int`: `１２` is passcode 12, `2147483648` is none.
    #[must_use]
    pub fn parse_or_null(raw: &str) -> Option<Self> {
        let text = kotlin::trim(raw);
        if text.is_empty() || !text.encode_utf16().all(kotlin::is_digit) {
            return None;
        }
        kotlin::to_int_or_null(text).map(Self)
    }
}

/// `Attribute`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Attribute {
    /// DARK.
    Dark,
    /// LIGHT.
    Light,
    /// EARTH.
    Earth,
    /// WATER.
    Water,
    /// FIRE.
    Fire,
    /// WIND.
    Wind,
    /// DIVINE.
    Divine,
    /// Not one of the seven, or not said.
    #[default]
    Unknown,
}

impl Attribute {
    /// Every value, in Kotlin's order.
    const ENTRIES: [Self; 8] =
        [Self::Dark, Self::Light, Self::Earth, Self::Water, Self::Fire, Self::Wind, Self::Divine, Self::Unknown];

    /// Its Kotlin name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Dark => "DARK",
            Self::Light => "LIGHT",
            Self::Earth => "EARTH",
            Self::Water => "WATER",
            Self::Fire => "FIRE",
            Self::Wind => "WIND",
            Self::Divine => "DIVINE",
            Self::Unknown => "UNKNOWN",
        }
    }

    /// `Attribute.valueOf`: the value of exactly that name, as a stored row names it; none for any other text.
    #[must_use]
    pub fn value_of(name: &str) -> Option<Self> {
        Self::ENTRIES.into_iter().find(|a| a.name() == name)
    }

    /// `Attribute.fromApi`: the name trimmed the JVM's way, matched ignoring case Java's way, else unknown.
    #[must_use]
    pub fn from_api(raw: Option<&str>) -> Self {
        let Some(raw) = raw else { return Self::Unknown };
        let raw = kotlin::trim(raw);
        Self::ENTRIES.into_iter().find(|a| kotlin::equals_ignore_case(a.name(), raw)).unwrap_or(Self::Unknown)
    }
}

/// `CardCategory`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardCategory {
    /// A monster.
    Monster,
    /// A spell.
    Spell,
    /// A trap.
    Trap,
    /// Anything else: a token, a skill.
    Other,
}

impl CardCategory {
    /// Its Kotlin name.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Monster => "MONSTER",
            Self::Spell => "SPELL",
            Self::Trap => "TRAP",
            Self::Other => "OTHER",
        }
    }
}

crate::kotlinx_enum! {
    /// `BanStatus`: how many copies a deck may hold, across every section. Stored in the banlist cache by its name, so
    /// it is one of the stored documents' enums too (`cargo xtask stored` names it rather than declaring another).
    #[derive(Default)]
    pub enum BanStatus {
        /// None.
        Forbidden = "FORBIDDEN",
        /// One.
        Limited = "LIMITED",
        /// Two.
        SemiLimited = "SEMI_LIMITED",
        /// Three.
        #[default]
        Unlimited = "UNLIMITED",
    }
}

impl BanStatus {
    /// `BanStatus.valueOf`: the value of exactly that name, as a stored row names it; none for any other text.
    #[must_use]
    pub fn value_of(name: &str) -> Option<Self> {
        Self::ENTRIES.iter().copied().find(|s| s.name() == name)
    }

    /// Its Kotlin name.
    #[must_use]
    pub fn name(self) -> &'static str {
        self.serial_name()
    }

    /// `maxCopies`.
    #[must_use]
    pub fn max_copies(self) -> usize {
        match self {
            Self::Forbidden => 0,
            Self::Limited => 1,
            Self::SemiLimited => 2,
            Self::Unlimited => 3,
        }
    }

    /// `BanStatus.fromApi`: YGOPRODeck's words, trimmed and lowered; anything else, or nothing, is unlimited.
    #[must_use]
    pub fn from_api(raw: Option<&str>) -> Self {
        match raw.map(|raw| kotlin::trim(raw).to_lowercase()).as_deref() {
            Some("banned" | "forbidden") => Self::Forbidden,
            Some("limited") => Self::Limited,
            Some("semi-limited" | "semi limited") => Self::SemiLimited,
            _ => Self::Unlimited,
        }
    }
}

crate::kotlinx_enum! {
    /// `Format`: which region's list a deck is checked against. Stored in the classic settings by its name, so it is
    /// one of the stored documents' enums too (`cargo xtask stored` names it rather than declaring another).
    pub enum Format {
        /// The TCG.
        Tcg = "TCG",
        /// The OCG.
        Ocg = "OCG",
    }
}

impl Format {
    /// Its Kotlin name.
    #[must_use]
    pub fn name(self) -> &'static str {
        self.serial_name()
    }
}

/// `Card`: one card as the pool knows it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Card {
    /// Its passcode.
    pub id: CardId,
    /// Its name.
    pub name: String,
    /// The API's words for its kind, `Pendulum Effect Fusion Monster`.
    pub type_name: String,
    /// The frame, `fusion_pendulum`: more reliable than [`Card::type_name`].
    pub frame_type: String,
    /// Its text.
    pub description: String,
    /// Its type, or for a spell or trap its kind.
    pub race: Option<String>,
    /// Its attribute.
    pub attribute: Attribute,
    /// ATK.
    pub atk: Option<i32>,
    /// DEF.
    pub def: Option<i32>,
    /// Level, or Rank for an Xyz; none for a Link.
    pub level: Option<i32>,
    /// Link rating.
    pub link_value: Option<i32>,
    /// Link arrows.
    pub link_markers: Vec<String>,
    /// Pendulum scale.
    pub pendulum_scale: Option<i32>,
    /// Archetype.
    pub archetype: Option<String>,
    /// The picture.
    pub image_url: Option<String>,
    /// The small picture.
    pub image_url_small: Option<String>,
    /// On the TCG's list.
    pub tcg_ban_status: BanStatus,
    /// On the OCG's list.
    pub ocg_ban_status: BanStatus,
    /// Every passcode that names it, its alternate artworks', in the pool's order.
    pub alternate_ids: Vec<CardId>,
    /// Konami's own id.
    pub konami_id: Option<i32>,
    /// First TCG release, `yyyy-MM-dd`.
    pub tcg_date: Option<String>,
    /// First OCG release, `yyyy-MM-dd`.
    pub ocg_date: Option<String>,
    /// Where it can be played, in YGOPRODeck's words.
    pub formats: Vec<String>,
    /// Its cost in Genesys.
    pub genesys_points: Option<i32>,
    /// Regions a second source confirms it was never printed in: set in memory, never stored.
    pub absent_from: BTreeSet<String>,
}

const EXTRA_DECK_FRAMES: [&str; 4] = ["fusion", "synchro", "xyz", "link"];

impl Card {
    /// `passcodes`: its alternates' in their order, then its own when not among them.
    #[must_use]
    pub fn passcodes(&self) -> Vec<CardId> {
        let mut out: Vec<CardId> = Vec::new();
        for id in self.alternate_ids.iter().chain(std::iter::once(&self.id)) {
            if !out.contains(id) {
                out.push(*id);
            }
        }
        out
    }

    /// `category`: read off [`Card::type_name`], spells before traps before monsters.
    #[must_use]
    pub fn category(&self) -> CardCategory {
        let has = |word| kotlin::contains_ignore_case(&self.type_name, word);
        if has("Spell") {
            CardCategory::Spell
        } else if has("Trap") {
            CardCategory::Trap
        } else if has("Monster") {
            CardCategory::Monster
        } else {
            CardCategory::Other
        }
    }

    /// `isExtraDeck`: the frame names a fusion, synchro, Xyz or link, a pendulum hybrid included.
    #[must_use]
    pub fn is_extra_deck(&self) -> bool {
        EXTRA_DECK_FRAMES.iter().any(|frame| kotlin::contains_ignore_case(&self.frame_type, frame))
    }

    /// `isPlayable`: no token and no skill.
    #[must_use]
    pub fn is_playable(&self) -> bool {
        !kotlin::equals_ignore_case(&self.frame_type, "token")
            && !kotlin::equals_ignore_case(&self.frame_type, "skill")
            && !kotlin::contains_ignore_case(&self.type_name, "Token")
            && !kotlin::contains_ignore_case(&self.type_name, "Skill Card")
    }

    /// `banStatus`: its status on the region's list as the pool last read it.
    #[must_use]
    pub fn ban_status(&self, format: Format) -> BanStatus {
        match format {
            Format::Tcg => self.tcg_ban_status,
            Format::Ocg => self.ocg_ban_status,
        }
    }

    /// `requiredSection`.
    #[must_use]
    pub fn required_section(&self) -> DeckSection {
        if self.is_extra_deck() { DeckSection::Extra } else { DeckSection::Main }
    }
}
