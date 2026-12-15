//! `core/duel/effects/CardScript.kt`'s [`FxTag`], which written effect or procedure made a log entry, and the memo it
//! carries (`FxMemo.kt`, `FxState.kt`'s pieces of it): what a duel file holds of the effects.
//!
//! A memo's two filters (`grant`, and a restriction's `except`) reach the effects' whole vocabulary of filters, a later
//! slice, so each is kept here as the JSON it was written as. Kotlin reads a filter it knows into its own shape and
//! writes that back (its defaults left out, a key it does not know dropped); one it does not know it keeps as written,
//! as this does every filter. What Kotlin keeps of a filter it cannot read, this keeps the same way ([`KeptFilter`]).

use crate::json::{Element, Object};
use crate::kotlinx::{Config, Failure, Map, Typed};
use crate::{kotlinx_class, kotlinx_enum};

use super::super::state::UNTIL_TURN;

kotlinx_class! {
    /// `FxTag`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct FxTag {
        /// `uid`: the card whose effect or procedure it is; 0 for a move of the turn's own.
        "uid" => pub uid: i32,
        /// `effect`: "e1"…, `proc` or `rule`.
        "effect" => pub effect: String,
        /// `part`: cost, activate, resolve, proc, rule or skip.
        "part" => pub part: String,
        /// `link`: its chain link, 1-based.
        "link" => pub link: Option<i32> = None,
        /// `script`: the first 12 hex digits of the compiled script's hash.
        "script" => pub script: String = String::new(),
        /// `verified`.
        "verified" => pub verified: bool = false,
        /// `memo`: what the engine knew that the action does not say.
        "memo" => pub memo: Option<FxMemo> = None,
    }
}

kotlinx_class! {
    /// `FxMemo`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct FxMemo {
        /// `batch`.
        "batch" => pub batch: Option<i32> = None,
        /// `bound`.
        "bound" => pub bound: Map<String, Vec<i32>> = Map::default(),
        /// `declared`.
        "declared" => pub declared: Map<String, Declared> = Map::default(),
        /// `level`.
        "level" => pub level: Option<LevelChange> = None,
        /// `grant`: a filter, kept as written.
        "grant" => pub grant: Option<KeptFilter> = None,
        /// `restriction`.
        "restriction" => pub restriction: Option<Restriction> = None,
        /// `effectOnly`.
        "effectOnly" => pub effect_only: bool = false,
        /// `token`.
        "token" => pub token: Option<FxToken> = None,
        /// `summon`.
        "summon" => pub summon: Option<ProcKind> = None,
        /// `negated`.
        "negated" => pub negated: Option<Negation> = None,
    }
}

kotlinx_enum! {
    /// `DeclareKind`.
    pub enum DeclareKind {
        /// `NAME`.
        Name = "NAME",
        /// `TYPE`.
        Type = "TYPE",
        /// `ATTRIBUTE`.
        Attribute = "ATTRIBUTE",
        /// `LEVEL`.
        Level = "LEVEL",
    }
}

kotlinx_class! {
    /// `Declared`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Declared {
        /// `kind`.
        "kind" => pub kind: DeclareKind,
        /// `value`.
        "value" => pub value: i32 = 0,
        /// `word`.
        "word" => pub word: String = String::new(),
    }
}

kotlinx_class! {
    /// `LevelChange`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct LevelChange {
        /// `uid`.
        "uid" => pub uid: i32,
        /// `life`.
        "life" => pub life: i32,
        /// `to`.
        "to" => pub to: Option<i32> = None,
        /// `by`.
        "by" => pub by: Option<i32> = None,
        /// `until`.
        "until" => pub until: String = UNTIL_TURN.to_string(),
    }
}

kotlinx_enum! {
    /// `Ban`.
    pub enum Ban {
        /// `SPECIAL_SUMMON`.
        SpecialSummon = "SPECIAL_SUMMON",
        /// `SPECIAL_SUMMON_FROM_EXTRA`.
        SpecialSummonFromExtra = "SPECIAL_SUMMON_FROM_EXTRA",
        /// `NORMAL_SUMMON`.
        NormalSummon = "NORMAL_SUMMON",
        /// `ACTIVATE`.
        Activate = "ACTIVATE",
    }
}

kotlinx_enum! {
    /// `Rel`.
    pub enum Rel {
        /// `YOU`.
        You = "YOU",
        /// `THEM`.
        Them = "THEM",
        /// `ANY`.
        Any = "ANY",
    }
}

kotlinx_class! {
    /// `Restriction`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Restriction {
        /// `ban`.
        "ban" => pub ban: Ban,
        /// `except`: a filter, kept as written.
        "except" => pub except: Option<KeptFilter> = None,
        /// `seat`.
        "seat" => pub seat: Rel = Rel::You,
        /// `until`.
        "until" => pub until: String = UNTIL_TURN.to_string(),
    }
}

kotlinx_enum! {
    /// `core/model/Attribute`, as a token's facts name it.
    pub enum CardAttribute {
        /// `DARK`.
        Dark = "DARK",
        /// `LIGHT`.
        Light = "LIGHT",
        /// `EARTH`.
        Earth = "EARTH",
        /// `WATER`.
        Water = "WATER",
        /// `FIRE`.
        Fire = "FIRE",
        /// `WIND`.
        Wind = "WIND",
        /// `DIVINE`.
        Divine = "DIVINE",
        /// `UNKNOWN`.
        Unknown = "UNKNOWN",
    }
}

kotlinx_class! {
    /// `FxToken`: a token's facts beyond its name, ATK and DEF.
    #[derive(Debug, Clone, PartialEq)]
    pub struct FxToken {
        /// `level`.
        "level" => pub level: Option<i32> = None,
        /// `attribute`.
        "attribute" => pub attribute: Option<CardAttribute> = None,
        /// `race`.
        "race" => pub race: Option<String> = None,
    }
}

kotlinx_enum! {
    /// `ProcKind`.
    pub enum ProcKind {
        /// `NORMAL`.
        Normal = "NORMAL",
        /// `TRIBUTE`.
        Tribute = "TRIBUTE",
        /// `FLIP`.
        Flip = "FLIP",
        /// `SPECIAL`.
        Special = "SPECIAL",
        /// `FUSION`.
        Fusion = "FUSION",
        /// `SYNCHRO`.
        Synchro = "SYNCHRO",
        /// `XYZ`.
        Xyz = "XYZ",
        /// `LINK`.
        Link = "LINK",
        /// `RITUAL`.
        Ritual = "RITUAL",
        /// `PENDULUM`.
        Pendulum = "PENDULUM",
        /// `INHERENT`.
        Inherent = "INHERENT",
    }
}

kotlinx_class! {
    /// `Negation`.
    #[derive(Debug, Clone, PartialEq)]
    pub struct Negation {
        /// `uid`.
        "uid" => pub uid: i32,
        /// `life`.
        "life" => pub life: i32,
        /// `until`.
        "until" => pub until: String = UNTIL_TURN.to_string(),
    }
}

/// `ReadFilter`, a filter read forgivingly (`LenientFilter`), kept as the JSON it is written back as: an object as it
/// was read, a key given twice once; a newer build's filter (`"?"`) as its `raw` object; anything else under `raw`.
#[derive(Debug, Clone, PartialEq)]
pub struct KeptFilter(pub Object);

impl Typed for KeptFilter {
    fn read(element: &Element, config: &Config) -> Result<Self, Failure> {
        let Element::Object(_) = element else {
            let mut kept = Object::default();
            kept.put("raw", element.clone());
            return Ok(Self(kept));
        };
        let tree = Object::read(element, config)?;
        if tree.get("t").and_then(Element::content) == Some("?") {
            return Ok(Self(match tree.get("raw") {
                None | Some(Element::Null) => Object::default(),
                Some(raw @ Element::Object(_)) => Object::read(raw, config)?,
                Some(_) => tree,
            }));
        }
        Ok(Self(tree))
    }

    fn write(&self, _: &Config) -> Result<Element, Failure> {
        Ok(Element::Object(self.0.clone()))
    }

    fn same(&self, other: &Self) -> bool {
        self == other
    }
}
